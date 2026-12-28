//! The finance ministry's yearly workbooks: state budget and public debt since 1986 (#576).
//!
//! `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` § 3 states the rules, with the real
//! header of each file. The rules are strict on purpose: a header or a unit that is not in them
//! refuses the sheet, because a figure under the wrong year looks exactly like a right one.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use tn_tabular::{Cell, SheetGrid, column_letters};
use url::Url;

use super::issues::{ListPage, read_list};
use super::table::{Gap, GapReason, LeftOut, Note, Series, SeriesColumn, SeriesRow, Status};
use crate::error::CrawlError;
use crate::harvest::{Expectation, harvest_files};

/// The host, for the allowlist and the terms register.
pub const HOST: &str = "www.finances.gov.tn";

/// The site every page is a path of.
pub const SITE: &str = "https://www.finances.gov.tn/";

/// A workbook as its page links it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedFile {
    /// Its name, decoded: `indicateurs des fin pub LF2026.xls`.
    pub name: String,
    /// Where it is.
    pub url: Url,
}

impl PublishedFile {
    /// The file at an address, named as the address names it.
    pub(crate) fn at(url: Url) -> Self {
        let name = url.path_segments().and_then(Iterator::last).map(decoded);
        Self {
            name: name.unwrap_or_default(),
            url,
        }
    }
}

/// Client for the finance ministry's site.
#[derive(Debug, Clone)]
pub struct FinancesClient {
    http: PortalClient,
    /// [`SITE`], or a test's local copy of it.
    site: Url,
}

impl FinancesClient {
    /// Build a client.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`] if the client cannot be built.
    pub fn with_config(config: PortalClientConfig) -> Result<Self, CrawlError> {
        Ok(Self {
            http: PortalClient::for_host(HOST, HostAllowlist::publishers(), config)?,
            site: Url::parse(SITE)?,
        })
    }

    /// Build a client over an HTTP client and a site the caller chose, for a test that serves
    /// a copy of the pages from a local socket.
    #[must_use]
    pub fn over(http: PortalClient, site: Url) -> Self {
        Self { http, site }
    }

    /// The address of one of the ministry's pages.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Url`] when the path does not make one.
    pub fn page(&self, path: &str) -> Result<Url, CrawlError> {
        Ok(self.site.join(path)?)
    }

    /// Find the workbook whose name holds `word` on a page.
    ///
    /// A file is found by its page each time, because it is named after a budget law and will
    /// be renamed with the next one.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the page links no such file, and
    /// [`CrawlError::Ambiguous`] when it links more than one: which of the two is right is not
    /// guessed.
    pub async fn find(&self, page: &Url, word: &'static str) -> Result<PublishedFile, CrawlError> {
        let html = self.html(page).await?;
        let base = page.clone();
        let links =
            tn_mcp_common::off_the_workers_keeping("parsing the ministry's page", move || {
                let any = Expectation::at_least(0, "workbooks");
                harvest_files(&html, &base, &["xls", "xlsx"], &any)
            })
            .await
            .map_err(CrawlError::NotParsed)??;

        let mut fits: Vec<PublishedFile> = links
            .into_iter()
            // A file elsewhere is not the ministry's.
            .filter(|link| self.http.permits(&link.url))
            .filter_map(|link| {
                let name = decoded(link.file_name()?);
                tn_mcp_common::fold(&name)
                    .contains(word)
                    .then_some(PublishedFile {
                        name,
                        url: link.url,
                    })
            })
            .collect();
        match (fits.pop(), fits.is_empty()) {
            (Some(file), true) => Ok(file),
            (Some(file), false) => Err(CrawlError::Ambiguous {
                describing: "the finance ministry's page",
                names: fits
                    .into_iter()
                    .chain(std::iter::once(file))
                    .map(|file| file.name)
                    .collect(),
            }),
            (None, _) => Err(CrawlError::ShapeChanged {
                describing: "the finance ministry's page",
                selector: format!("a workbook whose name holds {word}"),
                found: 0,
                expected: 1,
            }),
        }
    }

    /// Read one page of the ministry's list of documents, counted from 0.
    ///
    /// # Errors
    ///
    /// As [`read_list`].
    pub async fn list(&self, first: &Url, number: usize) -> Result<ListPage, CrawlError> {
        let mut page = first.clone();
        if number > 0 {
            page.query_pairs_mut()
                .append_pair("page", &number.to_string());
        }
        let html = self.html(&page).await?;
        let mut read =
            tn_mcp_common::off_the_workers_keeping("parsing the ministry's list", move || {
                read_list(&html, &page, number)
            })
            .await
            .map_err(CrawlError::NotParsed)??;
        // A file elsewhere is not the ministry's.
        read.entries.retain(|entry| self.http.permits(&entry.url));
        Ok(read)
    }

    async fn html(&self, page: &Url) -> Result<String, CrawlError> {
        let bytes = self.http.get_bytes(page).await?;
        String::from_utf8(bytes).map_err(|_| CrawlError::NotText {
            host: HOST.to_owned(),
        })
    }

    /// Download a file.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`].
    pub async fn download(&self, url: &Url) -> Result<Vec<u8>, CrawlError> {
        Ok(self.http.get_bytes(url).await?)
    }
}

/// A file name without its percent escapes. `form_urlencoded` also reads `+`, `&` and `=`,
/// which are plain letters in a path.
fn decoded(name: &str) -> String {
    let plain = name
        .replace('+', "%2B")
        .replace('&', "%26")
        .replace('=', "%3D");
    url::form_urlencoded::parse(plain.as_bytes())
        .map(|(name, _)| name.into_owned())
        .collect()
}

/// The first column that can hold figures: A is the row's number, B its label.
const FIRST_FIGURES: usize = 2;

/// How many years or budget laws make a row the header. The sheets have 63.
const HEADER_CELLS: usize = 20;

const MILLIONS: &str = "million TND";
const SHARE_OF_GDP: &str = "fraction of GDP";
const SHARE: &str = "fraction";

/// Why a sheet was not read: it does not fit the rules, and where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what} (sheet `{sheet}`, {at})")]
pub struct LayoutError {
    /// What did not fit.
    pub what: String,
    /// The sheet.
    pub sheet: String,
    /// The cell.
    pub at: String,
}

/// Read a sheet of yearly figures.
///
/// # Errors
///
/// [`LayoutError`] when a header or a unit is not one the ministry has used. A sheet that only
/// partly fits is refused whole.
pub fn read_series(grid: &SheetGrid) -> Result<Series, LayoutError> {
    let refuse = |what: String, row: usize, column: usize| LayoutError {
        what,
        sheet: grid.sheet_name.clone(),
        at: place(column, row),
    };
    let last_row = grid.first_row + grid.rows.len();
    let width = grid.first_column + grid.rows.iter().map(Vec::len).max().unwrap_or(0);

    let Some(top) = (grid.first_row..last_row).find(|&row| {
        (FIRST_FIGURES..width)
            .filter(|&column| Mark::of(grid.cell(row, column)).starts_a_header())
            .count()
            >= HEADER_CELLS
    }) else {
        return Err(refuse(
            "no header with the years was found".to_owned(),
            grid.first_row,
            grid.first_column,
        ));
    };
    let second = completes_the_header(grid, top + 1, width).then_some(top + 1);
    let body = second.unwrap_or(top) + 1;

    let columns = read_columns(grid, top, second, body..last_row, width)?;
    let unit = (grid.first_row..body)
        .flat_map(|row| (0..FIRST_FIGURES).map(move |column| (row, column)))
        .find_map(|(row, column)| unit_of(&text(grid.cell(row, column))));

    let mut series = Series {
        sheet: grid.sheet_name.clone(),
        unit: unit.map(str::to_owned),
        columns: columns.iter().map(|(_, column)| column.clone()).collect(),
        rows: Vec::new(),
        notes: Vec::new(),
        gaps: Vec::new(),
        left_out: LeftOut::default(),
    };
    // The last row with a label and figures: what a share is a share of.
    let mut about: Option<usize> = None;
    let mut marked: Vec<(String, String)> = Vec::new();

    for row in body..last_row {
        let (first, second) = (text(grid.cell(row, 0)), text(grid.cell(row, 1)));
        let numbers: Vec<usize> = columns
            .iter()
            .map(|(column, _)| *column)
            .filter(|&column| is_number(grid.cell(row, column)))
            .collect();

        if let Some((mark, note)) = note_in(&first, &second) {
            series.notes.push(Note {
                mark,
                text: note,
                cells: Vec::new(),
            });
        }
        // The table ends at its first note. What stands below is the ministry's own working.
        let named = !first.is_empty() || !second.is_empty();
        if !series.notes.is_empty() || !named {
            let below_a_row = about.is_some_and(|above| above + 1 == row);
            if numbers.is_empty() {
                // A row of marks under the figures they are about.
                for (column, _) in &columns {
                    let mark = text(grid.cell(row, *column));
                    if is_mark(&mark) {
                        marked.push((mark, place(*column, row - 1)));
                    }
                }
            } else if series.notes.is_empty() && below_a_row {
                series.left_out.unlabelled_rows.push(row + 1);
            } else {
                let cells = numbers.iter().map(|&column| place(column, row));
                series.left_out.cells.extend(cells);
            }
            continue;
        }

        let own_unit = unit_of(&second);
        // A number and a label, or a label and its unit, or one of the two alone.
        let numbered = own_unit.is_none() && !first.is_empty() && !second.is_empty();
        let mut read = SeriesRow {
            number: numbered.then(|| first.clone()),
            label: if numbered || first.is_empty() {
                second.clone()
            } else {
                first.clone()
            },
            at: row + 1,
            unit: None,
            of: None,
            values: Vec::new(),
            printed: None,
        };

        let has_figures = columns
            .iter()
            .any(|(column, _)| !grid.cell(row, *column).is_none_or(Cell::is_null));
        if has_figures {
            match own_unit {
                Some(own) if Some(own) != unit => {
                    read.unit = Some(own.to_owned());
                    // A share with no label of its own is the share of the row above.
                    if first.is_empty() && own != MILLIONS {
                        read.of = about.map(|above| above + 1);
                    }
                }
                None if unit.is_none() => {
                    return Err(refuse(
                        "the sheet does not say in which unit this row is".to_owned(),
                        row,
                        1,
                    ));
                }
                _ => {}
            }
            for (column, _) in &columns {
                read.values.push(match figure(grid.cell(row, *column)) {
                    Ok(value) => value,
                    Err(reason) => {
                        series.gaps.push(Gap {
                            at: place(*column, row),
                            reason,
                        });
                        None
                    }
                });
            }
            about = Some(row);
        }
        series.rows.push(read);
    }

    for note in &mut series.notes {
        note.cells = marked
            .iter()
            .filter(|(mark, _)| *mark == note.mark)
            .map(|(_, cell)| cell.clone())
            .collect();
    }
    Ok(series)
}

/// Read what each column is for, from its one or two header cells.
fn read_columns(
    grid: &SheetGrid,
    top: usize,
    second: Option<usize>,
    body: std::ops::Range<usize>,
    width: usize,
) -> Result<Vec<(usize, SeriesColumn)>, LayoutError> {
    let refuse = |what: String, column: usize| LayoutError {
        what,
        sheet: grid.sheet_name.clone(),
        at: place(column, top),
    };
    let mut columns: Vec<(usize, SeriesColumn)> = Vec::new();
    let mut seen = BTreeSet::new();
    for column in FIRST_FIGURES..width {
        let above = grid.cell(top, column);
        let below = second.and_then(|row| grid.cell(row, column));
        let label = [text(above), text(below)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        let (year, status) = match (Mark::of(above), Mark::of(below)) {
            (Mark::Blank, Mark::Blank) => {
                if body.clone().any(|row| is_number(grid.cell(row, column))) {
                    return Err(refuse(
                        "a column of figures has no header".to_owned(),
                        column,
                    ));
                }
                continue;
            }
            (Mark::Year(year), Mark::Blank) => (year, Status::Result),
            (Mark::Year(year), Mark::Year(again)) if year == again => (year, Status::Result),
            (Mark::Year(year), Mark::Act) => (year, Status::NotStated),
            (Mark::Law(status), Mark::Year(year)) | (Mark::LawOf(status, year), Mark::Blank) => {
                (year, status)
            }
            _ => {
                return Err(refuse(
                    format!(
                        "the header `{}` is not one this reader knows",
                        label.join(" / ")
                    ),
                    column,
                ));
            }
        };
        if columns.last().is_some_and(|(_, before)| before.year > year) {
            return Err(refuse(format!("the year {year} is out of order"), column));
        }
        if !seen.insert((year, status)) {
            return Err(refuse(
                format!("the year {year} appears twice with the same status"),
                column,
            ));
        }
        // A year written twice is one label.
        let mut label = label;
        label.dedup();
        columns.push((
            column,
            SeriesColumn {
                label: label.join(" "),
                year,
                months: None,
                status,
                at: column_letters(column),
            },
        ));
    }
    Ok(columns)
}

/// Whether the row under the header is its second half: years, and nothing else.
fn completes_the_header(grid: &SheetGrid, row: usize, width: usize) -> bool {
    let mut years = 0;
    for column in FIRST_FIGURES..width {
        match Mark::of(grid.cell(row, column)) {
            Mark::Blank => {}
            Mark::Year(_) | Mark::Act => years += 1,
            _ => return false,
        }
    }
    years > 0
}

/// What a header cell says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Blank,
    Year(u16),
    Law(Status),
    LawOf(Status, u16),
    /// `Act`, on one column of one file, which does not say what it means.
    Act,
    Other,
}

impl Mark {
    fn of(cell: Option<&Cell>) -> Self {
        let year = |text: &str| {
            text.parse::<u16>()
                .ok()
                .filter(|year| text.len() == 4 && (1950..=2100).contains(year))
        };
        let text = match cell {
            None | Some(Cell::Null) => return Self::Blank,
            Some(Cell::Integer(number)) => number.to_string(),
            Some(Cell::Text(text)) => text
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '.')
                .collect::<String>()
                .to_uppercase(),
            Some(Cell::Float(_) | Cell::Boolean(_)) => return Self::Other,
        };
        if text.is_empty() {
            return Self::Blank;
        }
        if let Some(year) = year(&text) {
            return Self::Year(year);
        }
        if text == "ACT" {
            return Self::Act;
        }
        // `LFC` before `LF`, which it starts with.
        for (prefix, status) in [("LFC", Status::AmendedBudgetLaw), ("LF", Status::BudgetLaw)] {
            if let Some(rest) = text.strip_prefix(prefix) {
                return match (rest.is_empty(), year(rest)) {
                    (true, _) => Self::Law(status),
                    (false, Some(year)) => Self::LawOf(status, year),
                    (false, None) => Self::Other,
                };
            }
        }
        Self::Other
    }

    fn starts_a_header(self) -> bool {
        matches!(self, Self::Year(_) | Self::Law(_) | Self::LawOf(..))
    }
}

/// A cell's text on one line, without the spaces the file pads it with.
fn text(cell: Option<&Cell>) -> String {
    cell.map(|cell| {
        cell.as_display()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    })
    .unwrap_or_default()
}

fn is_number(cell: Option<&Cell>) -> bool {
    matches!(cell, Some(Cell::Integer(_) | Cell::Float(_)))
}

/// The figure in a cell of a labelled row. An empty cell is no figure and no gap.
fn figure(cell: Option<&Cell>) -> Result<Option<f64>, GapReason> {
    match cell {
        None => Ok(None),
        Some(cell) if cell.is_null() => Ok(None),
        Some(Cell::Text(text)) if text.starts_with("#ERROR") => Err(GapReason::SourceError),
        Some(cell) => cell.as_f64().map(Some).ok_or(GapReason::Unreadable),
    }
}

/// `En MD`, `( en MDT )`, `(en % du PIB)`, `En %`: the units the sheets write.
fn unit_of(text: &str) -> Option<&'static str> {
    let folded: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '*'))
        .collect::<String>()
        .to_lowercase();
    match folded.as_str() {
        "enmd" | "enmdt" => Some(MILLIONS),
        "en%dupib" => Some(SHARE_OF_GDP),
        "en%" => Some(SHARE),
        _ => None,
    }
}

/// `(1)` or `(**)`: a mark, alone.
fn is_mark(text: &str) -> bool {
    text.strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|inner| {
            !inner.is_empty()
                && (inner.chars().all(|c| c == '*') || inner.chars().all(|c| c.is_ascii_digit()))
        })
}

/// A note, when the row is one: a mark in A and its text in B, or both in one cell.
fn note_in(first: &str, second: &str) -> Option<(String, String)> {
    if is_mark(first) {
        return (!second.is_empty()).then(|| (first.to_owned(), second.to_owned()));
    }
    [first, second].into_iter().find_map(|cell| {
        let (mark, note) = cell.split_at_checked(cell.find(')')? + 1)?;
        (is_mark(mark) && !note.trim().is_empty())
            .then(|| (mark.to_owned(), note.trim().to_owned()))
    })
}

/// A cell's address as a spreadsheet writes it; both counted from 0.
fn place(column: usize, row: usize) -> String {
    format!("{}{}", column_letters(column), row + 1)
}
