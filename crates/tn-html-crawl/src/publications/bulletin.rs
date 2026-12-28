//! The finance ministry's monthly bulletin: the budget from January to a month (#577).
//!
//! `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` states the rules. A page is read when its
//! heading, its columns and its rows are those of [`super::bulletin_layouts`]; its amounts are then
//! compared with the totals, the shares and the growth rates printed with them (ADR-0026).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tn_mcp_common::fold;
use tn_tabular::pdf_table::{
    Columns, PageLine, PrintedNumber, RowFault, adds_up, is_growth, is_share, lines,
};
use tn_tabular::{PlacedPages, PlacedText};

use super::bulletin_layouts::{IMF_PRESENTATION, Layout, Of, Row, TABLES, Table};
use super::issues::name;
use super::table::{LeftOut, LeftOutRow, LeftOutValue, Series, SeriesColumn, SeriesRow, Status};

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

/// A month of a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Month {
    /// The year.
    pub year: u16,
    /// From 1 to 12.
    pub month: u8,
}

/// Why a table of a bulletin is not served.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    /// The page, when one was found.
    pub page: Option<u32>,
    /// What does not fit.
    pub why: Why,
}

/// The refusals of ADR-0026.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// The heading, the columns or the rows are not those pinned.
    UnknownLayout(String),
    /// More than one figure in ten does not agree with what is printed around it, or most sums of
    /// one column fail.
    FailedChecks(Vec<String>),
    /// The table was not found, and these pages, where it could be, hold no text that is read.
    Unreadable(Vec<u32>),
}

/// Every table of a bulletin, or why it is not served, by the table's id.
#[must_use]
pub fn read_bulletin(
    placed: &PlacedPages,
    issue: Month,
) -> BTreeMap<&'static str, Result<Series, Refused>> {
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
    // A page that is a picture has no text at all.
    let mut unreadable: Vec<u32> = placed
        .pages
        .iter()
        .filter(|page| page.pieces.is_empty())
        .map(|page| page.number)
        .chain(placed.failed_pages.iter().copied())
        .filter(|number| PAGES.contains(number))
        .collect();
    unreadable.sort_unstable();
    TABLES
        .iter()
        .map(|table| {
            let series = read_table(table, &read, issue).map_err(|refused| {
                if refused.page.is_none() && !unreadable.is_empty() {
                    Refused {
                        page: unreadable.first().copied(),
                        why: Why::Unreadable(unreadable.clone()),
                    }
                } else {
                    refused
                }
            });
            (table.id, series)
        })
        .collect()
}

fn read_table(
    table: &'static Table,
    pages: &[(u32, Vec<PageLine>)],
    issue: Month,
) -> Result<Series, Refused> {
    // Of several refusals, the one of the layout that came nearest says best what is wrong.
    let mut nearest: Option<(usize, Refused)> = None;
    for (number, lines) in pages {
        for layout in table.layouts {
            if !headed(layout, lines) {
                continue;
            }
            match read_page(table, layout, lines, *number, issue) {
                Ok(series) => return Ok(series),
                Err((missing, why)) => {
                    if nearest.as_ref().is_none_or(|(least, _)| missing < *least) {
                        let page = Some(*number);
                        nearest = Some((missing, Refused { page, why }));
                    }
                }
            }
        }
    }
    Err(nearest.map_or_else(
        || Refused {
            page: None,
            why: Why::UnknownLayout(format!("no page is headed `{}`", table.title)),
        },
        |(_, refused)| refused,
    ))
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
    let headings = read_headings(above, years_line, issue).map_err(unknown)?;

    let figures = figures(layout, body, &headings);
    let columns = Columns::of_complete_rows(
        &figures,
        (f64::NEG_INFINITY, headings.edge),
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

    let found = walk(layout, &figures, &columns, headings.edge);
    let missing: Vec<&str> = layout
        .rows
        .iter()
        .filter(|row| row.required && !found.rows.contains_key(row.key))
        .filter(|row| !found.faulty.contains_key(row.key))
        .map(|row| row.label)
        .collect();
    if !missing.is_empty() {
        let what = format!("no row `{}`", missing.join("`, `"));
        return Err((missing.len(), Why::UnknownLayout(what)));
    }

    let rates = compare_rates(&found, &headings.columns)
        .map_err(|exchanged| (0, Why::FailedChecks(vec![exchanged])))?;
    let (doubtful, astray) = disagreements(layout, &found, &rates);
    let printed = found
        .rows
        .values()
        .map(|(_, cells)| figures_of(cells))
        .sum::<usize>();
    let lost = found.faulty.len() * headings.columns.len();
    if astray || (doubtful.len() + lost) * 10 > printed + lost {
        let label = |key: &str| {
            layout
                .rows
                .iter()
                .find(|row| row.key == key)
                .map(|r| r.label)
        };
        let faults = found.faulty.iter().map(|(key, why)| (*key, why));
        let doubts = doubtful.iter().map(|((key, _), why)| (*key, why));
        // A row that fails in every column is named once.
        let mut which: Vec<String> = Vec::new();
        for (key, why) in faults.chain(doubts) {
            let Some(label) = label(key) else { continue };
            let reason = format!("{label}: {why}");
            if !which.contains(&reason) {
                which.push(reason);
            }
        }
        return Err((0, Why::FailedChecks(which)));
    }
    Ok(series(table, layout, number, &headings, &found, &doubtful))
}

fn figures_of(cells: &Cells) -> usize {
    cells.iter().flatten().filter(|n| n.value.is_some()).count()
}

/// The lines of the table, up to the first that belongs to what is printed under it.
fn figures(layout: &Layout, body: &[PageLine], headings: &Headings) -> Vec<PageLine> {
    body.iter()
        .take_while(|line| {
            let label = label_of(line, headings.edge);
            !layout.ends.iter().any(|end| says(&label, end))
        })
        .cloned()
        .collect()
}

/// What stands at the head of a table.
struct Headings {
    /// The columns, from the left of the page.
    columns: Vec<Heading>,
    /// Where the figures end and the labels begin.
    edge: f64,
}

struct Heading {
    piece: PlacedText,
    year: u16,
    /// The last month, for a column that begins in January and ends before the year does or at
    /// its end in a monthly column.
    through: Option<u8>,
    status: Status,
    label: String,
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
fn read_headings(above: &[PageLine], line: &PageLine, issue: Month) -> Result<Headings, String> {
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
                piece: piece.clone(),
                year: *year,
                through,
                status,
                label,
            }
        })
        .collect();
    plausible(&columns, issue)?;
    Ok(Headings { columns, edge })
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

type Cells = Vec<Option<PrintedNumber>>;

/// What a page holds of a layout.
#[derive(Default)]
struct Found {
    /// The rows that read, by key, with their place among the lines of figures.
    rows: BTreeMap<&'static str, (usize, Cells)>,
    /// The rows whose numbers have no sure place.
    faulty: BTreeMap<&'static str, String>,
    /// The growth rates printed under a row.
    rates: BTreeMap<&'static str, Cells>,
    /// Rows of figures that the layout does not name.
    unknown: Vec<LeftOutRow>,
}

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
        let mut label = label_of(line, edge);
        if !latin(&label) {
            label = lines
                .iter()
                .skip(index + 1)
                .take_while(|under| line.up - under.up < LABEL_WITHIN)
                .take_while(|under| !holds_figures(under, columns, percent))
                .map(|under| label_of(under, edge))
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

// ------------------------------------------------------------------ the checks

/// Figures by the key of their row and their column, each with what is wrong.
type Doubts = BTreeMap<(&'static str, usize), String>;

/// The figures that do not agree with what is printed around them, and why.
///
/// A sum that holds confirms its total and its parts. Where one does not, the total is left out,
/// or, when another sum confirms the total, the parts that nothing confirms. A growth rate is
/// not held against a figure that a sum confirms: the ministry leaves some rates of an earlier
/// issue under amounts that have changed.
///
/// The second value says that a column is astray: most of its sums fail, so nothing in it is
/// confirmed.
fn disagreements(layout: &Layout, found: &Found, wrong_rates: &[WrongRate]) -> (Doubts, bool) {
    let rows = &found.rows;
    let cell = |key: &str, column: usize| -> Option<&PrintedNumber> {
        rows.get(key)?
            .1
            .get(column)?
            .as_ref()
            .filter(|n| n.value.is_some())
    };
    let count = rows
        .values()
        .map(|(_, cells)| cells.len())
        .max()
        .unwrap_or(0);

    let mut confirmed: BTreeSet<(&'static str, usize)> = BTreeSet::new();
    let mut failed: Vec<(&'static str, Vec<&'static str>, usize)> = Vec::new();
    // By column: how many sums hold, less how many do not.
    let mut holding: BTreeMap<usize, i32> = BTreeMap::new();
    for (total, parts) in layout.sums {
        // With a part that could not be read there is nothing to compare.
        if parts.iter().any(|part| found.faulty.contains_key(part)) {
            continue;
        }
        for column in 0..count {
            let Some(sum) = cell(total, column) else {
                continue;
            };
            // A part that is not printed is none: most rows are empty in a year without them.
            let (keys, printed): (Vec<&'static str>, Vec<&PrintedNumber>) = parts
                .iter()
                .filter_map(|part| Some((*part, cell(part, column)?)))
                .unzip();
            match adds_up(sum, &printed) {
                _ if printed.is_empty() => {}
                Some(true) if printed.len() > 1 => {
                    *holding.entry(column).or_default() += 1;
                    confirmed.extend(keys.into_iter().map(|key| (key, column)));
                    confirmed.insert((*total, column));
                }
                Some(false) => {
                    *holding.entry(column).or_default() -= 1;
                    failed.push((*total, keys, column));
                }
                _ => {}
            }
        }
    }

    let astray = holding.values().any(|balance| *balance < -1);
    let mut out = Doubts::new();
    for (total, parts, column) in failed {
        let sum = cell(total, column).map_or("", |n| n.text.as_str());
        let open: Vec<&'static str> = parts
            .into_iter()
            .filter(|part| !confirmed.contains(&(*part, column)))
            .collect();
        if confirmed.contains(&(total, column)) && !open.is_empty() {
            for part in open {
                out.entry((part, column))
                    .or_insert_with(|| format!("added to the other parts, it does not give {sum}"));
            }
        } else {
            out.entry((total, column))
                .or_insert_with(|| "it is not the sum of its parts".to_owned());
        }
    }
    for row in layout.rows {
        let Of::Share { part, whole } = row.of else {
            continue;
        };
        for column in 0..count {
            let cells = (
                cell(part, column),
                cell(whole, column),
                cell(row.key, column),
            );
            if let (Some(part), Some(whole), Some(share)) = cells
                && is_share(part, whole, share) == Some(false)
            {
                out.entry((row.key, column))
                    .or_insert_with(|| "it is not the share of the row above".to_owned());
            }
        }
    }
    for (row, column, rate) in wrong_rates {
        if !confirmed.contains(&(*row, *column)) {
            out.entry((*row, *column)).or_insert_with(|| {
                format!("it does not fit the growth of {rate} printed under it")
            });
        }
    }
    (out, astray)
}

/// A growth rate that does not fit: its row, its column and how it is printed.
type WrongRate = (&'static str, usize, String);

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
                wrong.push((*row, column, rate.text.clone()));
            }
        }
    }
    Ok(wrong)
}

// ------------------------------------------------------------------ the answer

fn series(
    table: &Table,
    layout: &'static Layout,
    number: u32,
    headings: &Headings,
    found: &Found,
    doubtful: &Doubts,
) -> Series {
    // The page runs from the newest column on the left to the oldest; an answer runs the other
    // way, as the yearly tables do.
    let columns: Vec<SeriesColumn> = headings
        .columns
        .iter()
        .enumerate()
        .rev()
        .map(|(index, heading)| SeriesColumn {
            label: heading.label.clone(),
            year: heading.year,
            months: heading.through.map(super::issues::from_january),
            status: heading.status,
            at: (index + 1).to_string(),
        })
        .collect();
    let served: Vec<(&'static Row, usize, &Cells)> = layout
        .rows
        .iter()
        .filter_map(|row| {
            let (at, cells) = found.rows.get(row.key)?;
            Some((row, *at, cells))
        })
        .collect();
    let place = |key: &str| served.iter().find(|(row, ..)| row.key == key).map(|r| r.1);
    let label = |key: &str| {
        let row = layout.rows.iter().find(|row| row.key == key);
        row.map_or("", |row| row.label).to_owned()
    };
    let value = |key: &'static str, index: usize, cells: &Cells| {
        if doubtful.contains_key(&(key, index)) {
            return None;
        }
        cells.get(index)?.as_ref()?.value
    };
    Series {
        sheet: format!("page {number}"),
        unit: Some(table.unit.to_owned()),
        rows: served
            .iter()
            .map(|(row, at, cells)| SeriesRow {
                number: None,
                label: row.label.to_owned(),
                at: *at,
                unit: row.unit.name().map(str::to_owned),
                of: match row.of {
                    Of::Nothing => None,
                    Of::Row(key) | Of::Share { part: key, .. } => place(key),
                },
                values: (0..headings.columns.len())
                    .rev()
                    .map(|index| value(row.key, index, cells))
                    .collect(),
                printed: Some(printed(cells, headings.columns.len())),
            })
            .collect(),
        notes: Vec::new(),
        gaps: Vec::new(),
        left_out: LeftOut {
            rows: found
                .faulty
                .iter()
                .map(|(key, why)| LeftOutRow {
                    label: label(key),
                    why: why.clone(),
                })
                .chain(found.unknown.iter().cloned())
                .collect(),
            values: doubtful
                .iter()
                .filter_map(|((key, index), why)| {
                    let column = columns.iter().rev().nth(*index)?;
                    let (_, cells) = found.rows.get(key)?;
                    Some(LeftOutValue {
                        label: label(key),
                        column: column.key(),
                        printed: cells.get(*index)?.as_ref()?.text.clone(),
                        why: why.clone(),
                    })
                })
                .collect(),
            ..LeftOut::default()
        },
        columns,
    }
}

/// The row as it stands on the page, from left to right.
fn printed(cells: &Cells, count: usize) -> String {
    (0..count)
        .map(|index| {
            cells
                .get(index)
                .and_then(Option::as_ref)
                .map_or("", |n| n.text.as_str())
        })
        .collect::<Vec<&str>>()
        .join(" | ")
}

// ------------------------------------------------------------------ words

impl Row {
    fn is_named(&self, label: &str) -> bool {
        self.marks.iter().any(|mark| says(label, mark))
            && !self.unless.iter().any(|other| says(label, other))
    }
}

/// Whether a text, folded, holds these words.
fn says(text: &str, words: &str) -> bool {
    plain(text).contains(words)
}

/// Without accents, capitals and doubled blanks.
fn plain(text: &str) -> String {
    fold(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a text holds a word in Latin letters.
fn latin(text: &str) -> bool {
    let mut run = 0;
    text.chars().any(|c| {
        run = if c.is_ascii_alphabetic() || ('\u{c0}'..'\u{250}').contains(&c) {
            run + 1
        } else {
            0
        };
        run >= 2
    })
}

fn text_of(line: &PageLine) -> String {
    line.words
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a line that stand beside the figures.
fn label_of(line: &PageLine, edge: f64) -> String {
    line.words
        .iter()
        .filter(|word| middle(word) >= edge)
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn middle(piece: &PlacedText) -> f64 {
    f64::midpoint(piece.left, piece.right)
}
