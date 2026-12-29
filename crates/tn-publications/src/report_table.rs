//! What the tables of a publisher's monthly reports share: how a table is looked for on the pages,
//! how its figures are held against the totals and shares printed with them, and the answer
//! (ADR-0026).
//!
//! How the head of a table is read and how its rows are named differs from one report to the
//! other, and stands in [`super::bulletin`] and [`super::energy_report`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tn_mcp_common::fold;
use tn_tabular::pdf_table::{PageLine, PrintedNumber, adds_up, is_share};
use tn_tabular::{PlacedPages, PlacedText};

use super::layouts::{Layout, Of, Row, Table};
use super::table::{LeftOut, LeftOutRow, LeftOutValue, Series, SeriesColumn, SeriesRow, Status};

/// A month of a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Month {
    /// The year.
    pub year: u16,
    /// From 1 to 12.
    pub month: u8,
}

impl Month {
    /// The month before.
    pub(super) const fn before(self) -> Self {
        match self.month {
            1 => Self {
                year: self.year - 1,
                month: 12,
            },
            month => Self {
                month: month - 1,
                ..self
            },
        }
    }

    /// The month after.
    pub(super) const fn after(self) -> Self {
        match self.month {
            12 => Self {
                year: self.year + 1,
                month: 1,
            },
            month => Self {
                month: month + 1,
                ..self
            },
        }
    }
}

/// Why a table of a report is not served.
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
    /// The file is another document than the one that has the table, under the same title.
    AnotherDocument(String),
    /// More than one figure in ten does not agree with what is printed around it, or most sums of
    /// one column fail.
    FailedChecks(Vec<String>),
    /// The table was not found, and these pages, where it could be, hold no text that is read.
    Unreadable(Vec<u32>),
}

/// The tables of one report, each read or refused, by the table's id.
pub type Tables = BTreeMap<&'static str, Result<Series, Refused>>;

/// A page as a table, or how many of the layout's rows are missing and why it is refused.
pub(crate) type PageRead = Result<Series, (usize, Why)>;

/// The pages among `pages` that hold no text that is read: a picture has none at all.
pub(crate) fn unreadable(placed: &PlacedPages, pages: &std::ops::RangeInclusive<u32>) -> Vec<u32> {
    let mut unreadable: Vec<u32> = placed
        .pages
        .iter()
        .filter(|page| page.pieces.is_empty())
        .map(|page| page.number)
        .chain(placed.failed_pages.iter().copied())
        .filter(|number| pages.contains(number))
        .collect();
    unreadable.sort_unstable();
    unreadable
}

/// Look for each table on each page. `read` says `None` when the page is not headed as the layout
/// is.
pub(crate) fn tables_of(
    tables: &'static [Table],
    pages: &[(u32, Vec<PageLine>)],
    unreadable: &[u32],
    read: impl Fn(&'static Table, &'static Layout, &[PageLine], u32) -> Option<PageRead>,
) -> Tables {
    let one = |table: &'static Table| -> Result<Series, Refused> {
        // Of several refusals, the one of the layout that came nearest says best what is wrong.
        let mut nearest: Option<(usize, Refused)> = None;
        for (number, lines) in pages {
            for layout in table.layouts {
                match read(table, layout, lines, *number) {
                    None => {}
                    Some(Ok(series)) => return Ok(series),
                    Some(Err((missing, why))) => {
                        if nearest.as_ref().is_none_or(|(least, _)| missing < *least) {
                            let page = Some(*number);
                            nearest = Some((missing, Refused { page, why }));
                        }
                    }
                }
            }
        }
        Err(match nearest {
            Some((_, refused)) => refused,
            None if unreadable.is_empty() => Refused {
                page: None,
                why: Why::UnknownLayout(format!("no page is headed `{}`", table.title)),
            },
            None => Refused {
                page: unreadable.first().copied(),
                why: Why::Unreadable(unreadable.to_vec()),
            },
        })
    };
    tables.iter().map(|table| (table.id, one(table))).collect()
}

/// What stands at the head of a table.
pub(crate) struct Headings {
    /// The columns of amounts, from the left of the page.
    pub columns: Vec<Heading>,
    /// Those columns in the order of an answer, from the oldest.
    pub order: Vec<usize>,
}

pub(crate) struct Heading {
    pub piece: PlacedText,
    /// What the column counts, when it is not a year.
    pub name: Option<&'static str>,
    pub year: u16,
    /// The last month, for a column that begins in January and ends before the year does or at
    /// its end in a monthly column.
    pub through: Option<u8>,
    pub status: Status,
    pub label: String,
}

pub(crate) type Cells = Vec<Option<PrintedNumber>>;

/// What a page holds of a layout.
#[derive(Default)]
pub(crate) struct Found {
    /// The rows that read, by key, with their place among the lines of figures.
    pub rows: BTreeMap<&'static str, (usize, Cells)>,
    /// The rows whose numbers have no sure place.
    pub faulty: BTreeMap<&'static str, String>,
    /// The growth rates printed with a row.
    pub rates: BTreeMap<&'static str, Cells>,
    /// Rows of figures that the layout does not name.
    pub unknown: Vec<LeftOutRow>,
}

/// Refuse a page without one of the rows it must have.
pub(crate) fn complete(layout: &Layout, found: &Found) -> Result<(), (usize, Why)> {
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
    Ok(())
}

/// The table, when enough of its figures agree with what is printed around them.
pub(crate) fn judged(
    table: &Table,
    layout: &'static Layout,
    number: u32,
    headings: &Headings,
    found: &Found,
    wrong_rates: &[WrongRate],
) -> PageRead {
    let (doubtful, astray) = disagreements(layout, found, wrong_rates);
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
    Ok(series(table, layout, number, headings, found, &doubtful))
}

fn figures_of(cells: &Cells) -> usize {
    cells.iter().flatten().filter(|n| n.value.is_some()).count()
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
        // With a part that could not be read, or that the report leaves out, there is nothing to
        // compare.
        let key = |part: &&'static str| part.trim_start_matches(['-', '?']);
        let absent = |key: &str| {
            !rows.contains_key(key) && layout.rows.iter().any(|row| row.key == key && row.left_out)
        };
        if parts
            .iter()
            .map(key)
            .any(|key| found.faulty.contains_key(key) || absent(key))
        {
            continue;
        }
        for column in 0..count {
            let Some(sum) = cell(total, column) else {
                continue;
            };
            // A part that is not printed is none: most rows are empty in a year without them.
            let read = |all: bool| -> (Vec<&'static str>, Vec<PrintedNumber>) {
                parts
                    .iter()
                    .filter(|part| all || !part.starts_with('?'))
                    .filter_map(|part| {
                        let mut number = cell(key(part), column)?.clone();
                        if part.starts_with('-') {
                            number.value = number.value.map(|value| -value);
                        }
                        Some((key(part), number))
                    })
                    .unzip()
            };
            let holds =
                |printed: &[PrintedNumber]| adds_up(sum, &printed.iter().collect::<Vec<_>>());
            let (mut keys, mut printed) = read(true);
            if holds(&printed) == Some(false) {
                let (fewer, without) = read(false);
                if holds(&without) == Some(true) {
                    (keys, printed) = (fewer, without);
                }
            }
            match holds(&printed) {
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
    for (row, column, why) in wrong_rates {
        if !confirmed.contains(&(*row, *column)) {
            out.entry((*row, *column)).or_insert_with(|| why.clone());
        }
    }
    (out, astray)
}

/// A growth rate that does not fit: the row and the column of its figure, and what is wrong.
pub(crate) type WrongRate = (&'static str, usize, String);

// ------------------------------------------------------------------ the answer

fn series(
    table: &Table,
    layout: &'static Layout,
    number: u32,
    headings: &Headings,
    found: &Found,
    doubtful: &Doubts,
) -> Series {
    let columns: Vec<SeriesColumn> = headings
        .order
        .iter()
        .filter_map(|index| Some((*index, headings.columns.get(*index)?)))
        .map(|(index, heading)| SeriesColumn {
            label: heading.label.clone(),
            name: heading.name.map(str::to_owned),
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
                values: headings
                    .order
                    .iter()
                    .map(|index| value(row.key, *index, cells))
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
                    let place = headings.order.iter().position(|column| column == index)?;
                    let column = columns.get(place)?;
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

/// Whether a text, folded, holds these words.
pub(crate) fn says(text: &str, words: &str) -> bool {
    plain(text).contains(words)
}

/// Without accents, capitals and doubled blanks.
pub(crate) fn plain(text: &str) -> String {
    fold(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a text holds a word in Latin letters.
pub(crate) fn latin(text: &str) -> bool {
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

pub(crate) fn text_of(line: &PageLine) -> String {
    line.words
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a line on one side of the figures.
pub(crate) fn beside(line: &PageLine, on_that_side: impl Fn(f64) -> bool) -> String {
    line.words
        .iter()
        .filter(|word| on_that_side(middle(word)))
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn middle(piece: &PlacedText) -> f64 {
    f64::midpoint(piece.left, piece.right)
}
