//! The finance ministry's monthly bulletin: the budget from January to a month (#577).
//!
//! `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` states the rules. A page is read when its
//! heading, its columns and its rows are those of [`super::bulletin_layouts`]; its amounts are then
//! compared with the totals, the shares and the growth rates printed with them (ADR-0026).

use tn_tabular::pdf_table::{Columns, PageLine, PrintedNumber, RowFault, is_growth, lines};
use tn_tabular::{PlacedPages, PlacedText};

use super::bulletin_layouts::{IMF_PRESENTATION, TABLES};
use super::issues::name;
use super::layouts::{Layout, Table};
use super::report_table::{
    Cells, Found, Heading, Headings, Month, Tables, Why, WrongRate, beside, complete, judged,
    latin, middle, plain, says, tables_of, text_of, unreadable,
};
use super::table::{LeftOutRow, Series, Status};
use std::collections::BTreeSet;
use tn_mcp_common::fold;

/// The pages that can hold the tables: 5 to 11 in every bulletin read. The bulletin repeats some
/// of them later in the form of the International Monetary Fund, with the same headings.
pub const PAGES: std::ops::RangeInclusive<u32> = 5..=12;

/// How far apart two baselines of one row may lie, in points.
const APART: f64 = 2.6;

/// How far above the years their headings stand, in points: 8 to 24 in the 35 bulletins read. The
/// table's own title stands at 35 or more.
const HEADINGS_WITHIN: f64 = 30.0;

/// How many years in a line make it the head of a table.
const YEARS: usize = 5;

/// How far under its figures a row's French label may stand, in points: 8 to 15 in the bulletins.
const LABEL_WITHIN: f64 = 17.0;

/// How many complete rows show where the columns stand.
const COMPLETE_ROWS: usize = 4;

/// Every table of a bulletin, or why it is not served, by the table's id.
#[must_use]
pub fn read_bulletin(placed: &PlacedPages, issue: Month) -> Tables {
    let read: Vec<(u32, Vec<PageLine>)> = placed
        .pages
        .iter()
        .map(|page| (page.number, lines(page, APART)))
        .take_while(|(_, lines)| {
            !lines
                .iter()
                .take(12)
                .any(|l| says(&text_of(l), IMF_PRESENTATION))
        })
        .collect();
    let unreadable = unreadable(placed, &PAGES);
    tables_of(TABLES, &read, &unreadable, |table, layout, page, number| {
        headed(layout, page).then(|| read_page(table, layout, page, number, issue))
    })
}

/// Whether the page holds a table with the layout's heading over its years. A layout without a
/// heading is known by its rows.
fn headed(layout: &Layout, lines: &[PageLine]) -> bool {
    let Some(header) = lines.iter().position(|line| years(line).len() >= YEARS) else {
        return false;
    };
    layout.heading.is_empty()
        || lines
            .iter()
            .take(header)
            .any(|line| says(&text_of(line), layout.heading))
}

// ------------------------------------------------------------------ one page

/// The table, or how many of its rows are missing and why it is refused.
fn read_page(
    table: &'static Table,
    layout: &'static Layout,
    lines: &[PageLine],
    number: u32,
    issue: Month,
) -> Result<Series, (usize, Why)> {
    let unknown = |what: String| (layout.rows.len(), Why::UnknownLayout(what));
    let header = lines
        .iter()
        .position(|line| years(line).len() >= YEARS)
        .ok_or_else(|| unknown("no line of years".to_owned()))?;
    let (above, below) = lines.split_at(header);
    let Some((years_line, body)) = below.split_first() else {
        return Err(unknown("no line of years".to_owned()));
    };
    let (headings, edge) = read_headings(above, years_line, issue).map_err(unknown)?;

    let figures = figures(layout, body, edge);
    let columns = Columns::of_complete_rows(
        &figures,
        (f64::NEG_INFINITY, edge),
        headings.columns.len(),
        COMPLETE_ROWS,
    )
    .ok_or_else(|| unknown("the columns of figures cannot be told apart".to_owned()))?;
    for (index, heading) in headings.columns.iter().enumerate() {
        if columns.column_of(&heading.piece) != Some(index) {
            return Err(unknown(format!(
                "the year {} does not stand over a column",
                heading.piece.text
            )));
        }
    }

    let found = walk(layout, &figures, &columns, edge);
    complete(layout, &found)?;
    let rates = compare_rates(&found, &headings.columns)
        .map_err(|exchanged| (0, Why::FailedChecks(vec![exchanged])))?;
    judged(table, layout, number, &headings, &found, &rates)
}

/// The lines of the table, up to the first that belongs to what is printed under it.
fn figures(layout: &Layout, body: &[PageLine], edge: f64) -> Vec<PageLine> {
    body.iter()
        .take_while(|line| {
            let label = beside(line, |middle| middle >= edge);
            !layout.ends.iter().any(|end| says(&label, end))
        })
        .cloned()
        .collect()
}

/// What a word over a year says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Law,
    Amended,
    Provisional,
    /// From January to the end of this month.
    Through(u8),
}

/// The words and years over the figures.
///
/// A mark of one column stands over it, a month over two: this year's and the year before.
/// The ministry writes each in French or English and in Arabic, and one of the two is
/// sometimes missing, so both are read and may not contradict each other. A year without a mark
/// is a whole year's result.
///
/// The second value is where the figures end and the labels begin.
fn read_headings(
    above: &[PageLine],
    line: &PageLine,
    issue: Month,
) -> Result<(Headings, f64), String> {
    let years = years(line);
    let middles: Vec<f64> = years.iter().map(|(_, piece)| middle(piece)).collect();
    let columns = Columns::around(&middles).ok_or("the years do not stand side by side")?;
    let pitch = middles
        .windows(2)
        .filter_map(|pair| Some(pair.last()? - pair.first()?))
        .fold(f64::INFINITY, f64::min);
    let edge = middles.last().copied().unwrap_or_default() + pitch / 2.0;

    let mut marks: Vec<Option<(Mark, String)>> = vec![None; years.len()];
    let headings = above
        .iter()
        .filter(|over| over.up - line.up < HEADINGS_WITHIN)
        .flat_map(|over| &over.words)
        .filter(|word| middle(word) < edge);
    for piece in headings {
        let Some(mark) = mark_of(&piece.text) else {
            // A Latin word nobody knows may be a new kind of column. An Arabic one is often
            // unreadable in the older files.
            if latin(&piece.text) {
                return Err(format!("the heading `{}` is not known", piece.text));
            }
            continue;
        };
        let covered: Vec<usize> = match mark {
            Mark::Through(month) => {
                let place = middle(piece);
                let first = middles
                    .windows(2)
                    .enumerate()
                    .filter_map(|(index, pair)| match pair {
                        [a, b] => Some((index, (f64::midpoint(*a, *b) - place).abs())),
                        _ => None,
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .filter(|(_, off)| *off < pitch / 2.0)
                    .map(|(index, _)| index);
                let first =
                    first.ok_or_else(|| format!("`{}` stands over no two years", name(month)))?;
                let pair = (years.get(first), years.get(first + 1));
                let (Some((this, _)), Some((last, _))) = pair else {
                    return Err(format!("`{}` stands over no two years", name(month)));
                };
                if last + 1 != *this {
                    return Err(format!(
                        "under `{}` stand {this} and {last}, not a year and the one before",
                        name(month)
                    ));
                }
                vec![first, first + 1]
            }
            _ => columns.column_of(piece).into_iter().collect(),
        };
        for column in covered {
            let Some(known) = marks.get_mut(column) else {
                continue;
            };
            match known {
                Some((other, words)) if *other != mark => {
                    return Err(format!(
                        "one column is headed `{words}` and `{}`",
                        piece.text
                    ));
                }
                // The Latin words are the label, when there are any.
                Some((_, words)) if latin(words) || !latin(&piece.text) => {}
                _ => *known = Some((mark, piece.text.trim().to_owned())),
            }
        }
    }

    let columns: Vec<Heading> = years
        .iter()
        .zip(marks)
        .map(|((year, piece), mark)| {
            let (status, through) = match mark.as_ref().map(|(mark, _)| *mark) {
                Some(Mark::Law) => (Status::BudgetLaw, None),
                Some(Mark::Amended) => (Status::AmendedBudgetLaw, None),
                Some(Mark::Provisional) => (Status::Provisional, None),
                Some(Mark::Through(month)) => (Status::Provisional, Some(month)),
                None => (Status::Result, None),
            };
            let label = match mark {
                Some((_, words)) if latin(&words) => format!("{words} {year}"),
                _ => year.to_string(),
            };
            Heading {
                name: None,
                piece: piece.clone(),
                year: *year,
                through,
                status,
                label,
            }
        })
        .collect();
    plausible(&columns, issue)?;
    // The page runs from the newest column on the left to the oldest; an answer runs the other
    // way, as the yearly tables do.
    let order = (0..columns.len()).rev().collect();
    Ok((Headings { columns, order }, edge))
}

/// Whether the columns can be what their heads say. A head that lost its mark would pass for a
/// whole year's result; these rules catch it.
fn plausible(columns: &[Heading], issue: Month) -> Result<(), String> {
    let latest = columns.iter().map(|c| c.year).max().unwrap_or_default();
    let results: Vec<u16> = columns
        .iter()
        .filter(|c| c.status == Status::Result)
        .map(|c| c.year)
        .collect();
    if results
        .windows(2)
        .any(|pair| matches!(pair, [this, last] if last + 1 != *this))
    {
        return Err("the years without a heading do not follow each other".to_owned());
    }
    if results.first().is_some_and(|first| *first >= latest) {
        return Err(format!("nothing says what the column of {latest} holds"));
    }
    let mut seen = BTreeSet::new();
    for column in columns {
        let kind = match column.status {
            // Two columns of results for one year would be one too many, whatever their names.
            Status::Provisional => Status::Result,
            other => other,
        };
        if !seen.insert((column.year, column.through, kind)) {
            return Err(format!("two columns are headed `{}`", column.label));
        }
    }
    let covers = |c: &Heading| {
        c.year == issue.year
            && (c.through == Some(issue.month)
                || (issue.month == 12 && c.through.is_none() && c.status == Status::Provisional))
    };
    if !columns.iter().any(covers) {
        return Err(format!(
            "no column ends in month {} of {}, which the title announces",
            issue.month, issue.year
        ));
    }
    Ok(())
}

/// The years of a line, when it is nothing but years up to the labels.
fn years(line: &PageLine) -> Vec<(u16, PlacedText)> {
    line.words
        .iter()
        .filter(|word| word.text.len() == 4)
        .filter_map(|word| Some((word.text.parse::<u16>().ok()?, word.clone())))
        .filter(|(year, _)| (1990..2100).contains(year))
        .collect()
}

fn mark_of(text: &str) -> Option<Mark> {
    let plain = plain(text);
    match plain.trim_end_matches('.') {
        "lf" => return Some(Mark::Law),
        "lfr" | "lfc" => return Some(Mark::Amended),
        "prov" => return Some(Mark::Provisional),
        _ => {}
    }
    // The Arabic is stored as it is drawn, from its last letter to its first. `ق م` is the
    // budget law and `ق م ت` the amended one.
    let compact: String = plain.chars().filter(|c| !c.is_whitespace()).collect();
    match compact.as_str() {
        "مق" | "قم" => return Some(Mark::Law),
        "تمق" | "قمت" => return Some(Mark::Amended),
        _ => {}
    }
    month_of(&plain).map(Mark::Through)
}

/// The month a heading names, in English, French or Arabic, forwards or backwards.
fn month_of(plain: &str) -> Option<u8> {
    const LATIN: [&[&str]; 12] = [
        &["jan"],
        &["feb", "fev"],
        &["mar"],
        &["apr", "avr"],
        &["may", "mai"],
        &["jun", "juin"],
        &["jul", "juil"],
        &["aug", "aou"],
        &["sep"],
        &["oct"],
        &["nov"],
        &["dec"],
    ];
    const ARABIC: [&str; 12] = [
        "جانفي",
        "فيفري",
        "مارس",
        "افريل",
        "ماي",
        "جوان",
        "جويلية",
        "اوت",
        "سبتمبر",
        "اكتوبر",
        "نوفمبر",
        "ديسمبر",
    ];
    let word = plain.split_whitespace().last()?;
    if latin(word) {
        let first = plain.split_whitespace().next()?;
        if !(first == word || first == "end") {
            return None;
        }
        return position(
            LATIN
                .iter()
                .position(|names| names.iter().any(|n| word.starts_with(n))),
        );
    }
    let backwards: String = plain.chars().rev().collect();
    position(ARABIC.iter().position(|name| {
        let name = fold(name);
        [plain, backwards.as_str()]
            .iter()
            .any(|text| text.split_whitespace().any(|word| word == name))
    }))
}

fn position(index: Option<usize>) -> Option<u8> {
    u8::try_from(index? + 1).ok()
}

// ------------------------------------------------------------------ the rows

/// Go down the page and give each line of figures its row.
///
/// The rows come in the layout's order, so `Dette Intérieure` under the principal is not taken for
/// the one under the interest. A line is named by the words beside it, or, when those are only
/// Arabic, by the line under it, which may hold its growth rates. It is never named by the words
/// of another row.
fn walk(layout: &'static Layout, lines: &[PageLine], columns: &Columns, edge: f64) -> Found {
    let mut found = Found::default();
    let mut next = 0;
    let mut above: Option<&'static str> = None;
    let mut place = 0;
    for (index, line) in lines.iter().enumerate() {
        let cells = columns.cells(line);
        let figures = match &cells {
            Ok(cells) => cells.iter().flatten().filter(|n| n.value.is_some()).count(),
            Err(_) => 1,
        };
        if figures == 0 {
            continue;
        }
        place += 1;
        let percent = match &cells {
            Ok(cells) => cells
                .iter()
                .flatten()
                .all(|n| n.percent || n.value.is_none()),
            Err(_) => false,
        };
        let mut label = beside(line, |middle| middle >= edge);
        if !latin(&label) {
            label = lines
                .iter()
                .skip(index + 1)
                .take_while(|under| line.up - under.up < LABEL_WITHIN)
                .take_while(|under| !holds_figures(under, columns, percent))
                .map(|under| beside(under, |middle| middle >= edge))
                .find(|label| latin(label))
                .unwrap_or_default();
        }
        let named = layout
            .rows
            .iter()
            .enumerate()
            .skip(next)
            .find(|(_, row)| (row.unit.is_share()) == percent && row.is_named(&label));
        match (named, cells) {
            (Some((position, row)), cells) => {
                next = position + 1;
                match cells {
                    Ok(cells) => {
                        found.rows.insert(row.key, (place, cells));
                    }
                    Err(fault) => {
                        found.faulty.insert(row.key, said(&fault));
                    }
                }
                above = (!percent).then_some(row.key);
            }
            // The growth of the row above.
            (None, Ok(cells)) if percent => {
                if let Some(row) = above.take() {
                    found.rates.insert(row, cells);
                }
            }
            (None, _) if latin(&label) && next < layout.rows.len() => {
                above = None;
                found.unknown.push(LeftOutRow {
                    label,
                    why: "this server does not know the row".to_owned(),
                });
            }
            (None, _) => above = None,
        }
    }
    found
}

/// Whether a line holds figures of its own. The growth rates under a row of amounts belong to that
/// row; under a row of shares they would be the next row.
fn holds_figures(line: &PageLine, columns: &Columns, shares_too: bool) -> bool {
    line.words
        .iter()
        .filter(|word| columns.column_of(word).is_some())
        .filter_map(PrintedNumber::read)
        .any(|number| number.value.is_some() && (shares_too || !number.percent))
}

fn said(fault: &RowFault) -> String {
    fault.to_string()
}

/// The growth rates that do not fit, or what is wrong when they show two years exchanged.
///
/// The bulletin does not say what a rate compares with: mostly the year before, sometimes an
/// amended law. For each column the comparison is the one that most of its rates fit. When fewer
/// than half fit any, the column it compares with is not on the page, and nothing is said.
///
/// A year is never compared with a later one. If its rates fit that, the figures of the two
/// stand under each other's heading, which no sum would show.
fn compare_rates(found: &Found, columns: &[Heading]) -> Result<Vec<WrongRate>, String> {
    let Found { rows, rates, .. } = found;
    let mut wrong = Vec::new();
    for (column, heading) in columns.iter().enumerate() {
        let printed: Vec<(&'static str, &PrintedNumber, &PrintedNumber, &Cells)> = rates
            .iter()
            .filter_map(|(row, rates)| {
                let cells = &rows.get(row)?.1;
                let now = cells.get(column)?.as_ref()?;
                let rate = rates
                    .get(column)?
                    .as_ref()
                    .filter(|rate| rate.value.is_some())?;
                Some((*row, now, rate, cells))
            })
            .collect();
        let fits = |other: usize| -> Vec<Option<bool>> {
            printed
                .iter()
                .map(|(_, now, rate, cells)| is_growth(now, cells.get(other)?.as_ref()?, 1, rate))
                .collect()
        };
        let best = columns
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != column)
            .map(|(other, than)| (fits(other), than))
            .max_by_key(|(fits, _)| fits.iter().filter(|fit| **fit == Some(true)).count());
        let Some((best, than)) = best else {
            continue;
        };
        let right = best.iter().filter(|fit| **fit == Some(true)).count();
        if right < 3 || right * 2 < printed.len() {
            continue;
        }
        if than.year > heading.year {
            return Err(format!(
                "the growth printed under `{}` compares it with `{}`, a later year",
                heading.label, than.label
            ));
        }
        for ((row, _, rate, _), fit) in printed.iter().zip(best) {
            if fit == Some(false) {
                let why = format!(
                    "it does not fit the growth of {} printed under it",
                    rate.text
                );
                wrong.push((*row, column, why));
            }
        }
    }
    Ok(wrong)
}
