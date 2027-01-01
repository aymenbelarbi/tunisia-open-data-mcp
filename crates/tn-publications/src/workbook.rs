//! Pages that link many files, each a subject of its own, and workbooks read as text (#594, #596).
//!
//! `docs/02-server-specs/MCP-14-ins-tn-14.md` states the rules. No layout is pinned: a sheet is given
//! row by row as it stands, with the numbers of its rows, and nothing says what a column means but
//! the rows above it.

use tn_html_crawl::{CrawlError, Expectation, harvest_links};
use tn_mcp_common::{ToolFailure, fold};
use tn_tabular::{Cell, PdfText, SheetGrid, TabularFormat};
use url::Url;

use super::issues::{Entry, Issue, ListPage, Period};
use super::publisher::PublishedFile;
use super::report_table::Month;

/// The files of a page that are listed.
const LISTED: [&str; 5] = ["xlsx", "xls", "pdf", "rar", "zip"];

/// A page of text ends after so many rows or so many letters, whichever comes first.
const ROWS_A_PAGE: usize = 50;
const LETTERS_A_PAGE: usize = 6_000;

/// The most letters of a workbook that are kept.
const MOST_LETTERS: usize = 64 * 1024 * 1024;

/// The most rows above the figures that are repeated on every page.
const MOST_HEAD_ROWS: usize = 8;

/// Read a page that links files.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when it links none.
pub(crate) fn read_page(html: &str, page: &Url) -> Result<ListPage, CrawlError> {
    let links = harvest_links(html, page, "a[href]", &Expectation::at_least(1, "links"))?;
    let mut entries: Vec<Entry> = Vec::new();
    for link in links {
        if extension(&link.url).is_none_or(|end| !LISTED.contains(&end.as_str()))
            || entries.iter().any(|entry| entry.url == link.url)
        {
            continue;
        }
        let title = link
            .text
            .unwrap_or_else(|| PublishedFile::at(link.url.clone()).name);
        entries.push(Entry {
            title,
            url: link.url,
        });
    }
    if entries.is_empty() {
        return Err(CrawlError::ShapeChanged {
            describing: "the statistics institute's page",
            selector: "links to files".to_owned(),
            found: 0,
            expected: 1,
        });
    }
    Ok(ListPage { entries, last: 0 })
}

/// How the name of a file ends, in lower case.
fn extension(url: &Url) -> Option<String> {
    let (_, end) = url.path().rsplit_once('.')?;
    Some(end.to_ascii_lowercase())
}

/// The files of a page as issues that cover a year, each named after its file.
pub(crate) fn files_of(page: &ListPage, year: u16) -> Vec<Issue> {
    let mut issues: Vec<Issue> = Vec::new();
    for entry in &page.entries {
        let name = name_of(&entry.url);
        // Two files of one name would be one issue.
        let same = issues.iter().filter(|issue| issue.id == name).count();
        let id = if same == 0 {
            name
        } else {
            format!("{name}-{}", issues.len() + 1)
        };
        issues.push(Issue {
            id,
            title: entry.title.clone(),
            url: entry.url.clone(),
            also_at: Vec::new(),
            period: Period {
                first: Month { year, month: 1 },
                last: Month { year, month: 12 },
                day: None,
            },
            replaced: false,
        });
    }
    issues
}

/// `Taux d'analphabétisme (10 ans et plus)_Final.xlsx` is `taux-d-analphabetisme-10-ans-et-plus`.
fn name_of(url: &Url) -> String {
    let name = PublishedFile::at(url.clone()).name;
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let folded = fold(stem);
    let words: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let end = words
        .iter()
        .rposition(|word| *word == "final")
        .filter(|at| words.len() - at <= 2 && *at > 0);
    words
        .get(..end.unwrap_or(words.len()))
        .unwrap_or(&words)
        .join("-")
}

/// The files someone means, by the name of one or by words that it has.
pub(crate) fn named<'a>(issues: &'a [Issue], asked: &str) -> Vec<&'a Issue> {
    let asked = fold(asked);
    let asked = asked.trim();
    if let Some(issue) = issues.iter().find(|issue| issue.id == asked) {
        return vec![issue];
    }
    let split = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let words: Vec<String> = split(asked)
        .into_iter()
        .filter(|word| word.chars().count() > 2)
        .collect();
    let has = |issue: &&Issue| {
        let own = split(&format!("{} {}", issue.id, fold(&issue.title)));
        !words.is_empty()
            && words.iter().all(|word| {
                own.iter()
                    .any(|own| own == word || (word.chars().count() > 3 && own.starts_with(word)))
            })
    };
    issues.iter().filter(has).collect()
}

/// Why a file is listed and not read.
pub(crate) fn not_read(url: &Url) -> Option<String> {
    let end = extension(url).filter(|end| matches!(end.as_str(), "rar" | "zip"))?;
    Some(format!(
        "a .{end} archive of the survey's raw answers, household by household: this server reads \
         published tables and opens no archive"
    ))
}

/// Whether a file is a workbook, and which kind.
pub(crate) fn format_of(url: &Url) -> Option<TabularFormat> {
    match extension(url)?.as_str() {
        "xlsx" => Some(TabularFormat::Xlsx),
        "xls" => Some(TabularFormat::Xls),
        _ => None,
    }
}

/// Every visible sheet of a workbook as pages of text.
///
/// # Errors
///
/// Those of `read`, which gives one sheet of the workbook, or its first.
pub(crate) fn read_text(
    read: impl Fn(Option<&str>) -> Result<SheetGrid, ToolFailure>,
) -> Result<PdfText, ToolFailure> {
    let first = read(None)?;
    // What the institute hid is working data, not a figure it publishes.
    let hidden = &first.hidden_sheets;
    let shown = first
        .sheet_names
        .iter()
        .filter(|name| !hidden.contains(name));
    let mut pages: Vec<String> = Vec::new();
    let mut letters = 0;
    let mut truncated = false;
    for name in shown {
        let grid = if *name == first.sheet_name {
            first.clone()
        } else {
            read(Some(name))?
        };
        truncated |= grid.truncated;
        for page in pages_of(&grid) {
            letters += page.len();
            if letters > MOST_LETTERS {
                truncated = true;
                break;
            }
            pages.push(page);
        }
    }
    if let Some(page) = pages.first_mut().filter(|_| !hidden.is_empty()) {
        page.push_str(&format!(
            "\n(The workbook has hidden sheets, which are not given: {}.)",
            hidden.join(", ")
        ));
    }
    Ok(text_of(pages, truncated))
}

/// Pages of text that were made here and not read from a PDF.
pub(crate) fn text_of(pages: Vec<String>, truncated: bool) -> PdfText {
    PdfText {
        first_page: 1,
        total_pages: pages.len(),
        pages_parsed: pages.len(),
        pages,
        truncated,
        skipped_pages: Vec::new(),
        failed_pages: Vec::new(),
        turned_pages: Vec::new(),
        unreadable_words: Vec::new(),
        words_with_gaps: Vec::new(),
        page_limit_bytes: 0,
    }
}

/// A sheet in pages, each with the sheet's name, the rows above its figures, and its own rows.
fn pages_of(grid: &SheetGrid) -> Vec<String> {
    let rows: Vec<String> = grid
        .rows
        .iter()
        .enumerate()
        .map(|(at, row)| row_text(grid.first_row + at + 1, row))
        .collect();
    let above = grid
        .rows
        .iter()
        .position(|row| row.iter().any(is_figure))
        .filter(|above| *above <= MOST_HEAD_ROWS)
        .unwrap_or(0);
    let (head, body) = rows.split_at(above);
    let head = head.join("\n");
    let mut pages = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let mut letters = 0;
    let mut close = |lines: &mut Vec<&str>| {
        if !lines.is_empty() || (pages.is_empty() && !head.is_empty()) {
            let mut page = format!("Sheet `{}`", grid.sheet_name.trim());
            for part in [head.as_str(), &lines.join("\n")] {
                if !part.is_empty() {
                    page.push('\n');
                    page.push_str(part);
                }
            }
            pages.push(page);
            lines.clear();
        }
    };
    for row in body.iter().filter(|row| row.contains('|')) {
        if lines.len() >= ROWS_A_PAGE || (letters + row.len() > LETTERS_A_PAGE && letters > 0) {
            close(&mut lines);
            letters = 0;
        }
        letters += row.len();
        lines.push(row);
    }
    close(&mut lines);
    pages
}

/// `4 | Tunis | 12`: the row's number and its cells, up to the last that holds anything.
fn row_text(number: usize, row: &[Cell]) -> String {
    let end = row
        .iter()
        .rposition(|cell| !matches!(cell, Cell::Null))
        .map_or(0, |last| last + 1);
    let mut text = number.to_string();
    for cell in row.iter().take(end) {
        text.push_str(" | ");
        // A cell of several lines is one cell.
        let words = cell.as_display();
        text.push_str(&words.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    text
}

/// A number that is not a year: years head columns.
fn is_figure(cell: &Cell) -> bool {
    match cell {
        Cell::Integer(number) => !(1900..=2100).contains(number),
        #[allow(clippy::float_cmp, reason = "a whole number is exact")]
        Cell::Float(number) => number.fract() != 0.0 || !(1900.0..=2100.0).contains(number),
        _ => false,
    }
}
