//! An HTML table as rows whose cells know their column (#569).
//!
//! A table that a report program writes has cells that reach over several columns and rows, and
//! many that only make room. Counting the cells of a row then says nothing about the heading a
//! number stands under. Here each cell gets the place a browser gives it.

use scraper::node::Node;
use scraper::{ElementRef, Html, Selector};

use crate::error::CrawlError;

/// The most columns a table may have. The widest seen, on 2026-12-28, has 24.
const MAX_COLUMNS: usize = 512;

/// The most rows a cell may reach over: the HTML standard's own limit.
const MAX_ROWSPAN: usize = 65_534;

/// A cell with text, in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Its first column, counted from 0.
    pub column: usize,
    /// How many columns it covers.
    pub span: usize,
    /// What a reader sees in it, a table inside it included, with single spaces.
    pub text: String,
}

impl Cell {
    /// Whether it shares a column with another.
    #[must_use]
    pub const fn is_over(&self, other: &Self) -> bool {
        self.column < other.column + other.span && other.column < self.column + self.span
    }
}

/// A table, row by row. A cell without text is left out; its place is kept.
pub type Table = Vec<Vec<Cell>>;

/// Read the tables that `selector` names, in the order of the page. One that stands inside
/// another of them is part of that one's cell.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`], naming what is `describing`, for a table of more than 512
/// columns, and [`CrawlError::BadSelector`].
pub fn read_tables(
    html: &str,
    selector: &str,
    describing: &'static str,
) -> Result<Vec<Table>, CrawlError> {
    let wanted = Selector::parse(selector).map_err(|error| CrawlError::BadSelector {
        selector: selector.to_owned(),
        detail: error.to_string(),
    })?;
    let document = Html::parse_document(html);
    let mut tables = Vec::new();
    // One walk over the page in its order, past everything inside a table that was read.
    let mut nodes = document.tree.root().descendants();
    while let Some(node) = nodes.next() {
        let table = ElementRef::wrap(node).filter(|element| wanted.matches(element));
        if let Some(table) = table {
            tables.push(rows(table, selector, describing)?);
            if let Some(last) = table.descendants().count().checked_sub(2) {
                nodes.nth(last);
            }
        }
    }
    Ok(tables)
}

fn rows(
    table: ElementRef<'_>,
    selector: &str,
    describing: &'static str,
) -> Result<Table, CrawlError> {
    // Rows stand in the parts of a table. The parser puts them there when the page does not.
    let rows = table
        .child_elements()
        .filter(|part| matches!(part.value().name(), "thead" | "tbody" | "tfoot"))
        .flat_map(|part| part.child_elements())
        .filter(|row| row.value().name() == "tr");
    // For each column, how many more rows a cell from above reaches into.
    let mut taken: Vec<usize> = Vec::new();
    let mut read = Table::new();
    for row in rows {
        let mut cells = Vec::new();
        let mut column = 0;
        // A cell of this row does not reach into this row again.
        let mut starting: Vec<(usize, usize, usize)> = Vec::new();
        for cell in row.child_elements() {
            if !matches!(cell.value().name(), "td" | "th") {
                continue;
            }
            while taken.get(column).is_some_and(|rows| *rows > 0) {
                column += 1;
            }
            let span = number(cell, "colspan").unwrap_or(1).max(1);
            let end = column.saturating_add(span);
            if end > MAX_COLUMNS {
                return Err(CrawlError::ShapeChanged {
                    describing,
                    selector: format!("{selector}: a table of at most {MAX_COLUMNS} columns"),
                    found: end,
                    expected: MAX_COLUMNS,
                });
            }
            // 0 is "to the end of the table".
            let down = match number(cell, "rowspan") {
                Some(0) => MAX_ROWSPAN,
                rows => rows.unwrap_or(1).min(MAX_ROWSPAN),
            };
            if down > 1 {
                starting.push((column, end, down - 1));
            }
            let text = seen(cell);
            if !text.is_empty() {
                cells.push(Cell { column, span, text });
            }
            column = end;
        }
        for rows in &mut taken {
            *rows = rows.saturating_sub(1);
        }
        for (from, end, rows) in starting {
            if taken.len() < end {
                taken.resize(end, 0);
            }
            for column in taken.iter_mut().take(end).skip(from) {
                *column = rows.max(*column);
            }
        }
        read.push(cells);
    }
    Ok(read)
}

fn number(cell: ElementRef<'_>, attribute: &str) -> Option<usize> {
    cell.value().attr(attribute)?.trim().parse().ok()
}

/// The words a reader sees in an element.
fn seen(element: ElementRef<'_>) -> String {
    let mut text = String::new();
    for node in element.descendants() {
        match node.value() {
            Node::Text(words) => {
                let hidden = node
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|parent| matches!(parent.value().name(), "script" | "style"));
                if !hidden {
                    text.push_str(words);
                }
            }
            // A new line or a new cell ends a word.
            Node::Element(element)
                if matches!(element.name(), "br" | "p" | "div" | "td" | "th") =>
            {
                text.push(' ');
            }
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
