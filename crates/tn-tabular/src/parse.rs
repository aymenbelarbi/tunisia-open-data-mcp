//! Parsing, with the safety checks that make it acceptable to run on untrusted files.

use std::io::{Cursor, Read as _};

use calamine::{Data, Reader};

use crate::error::TabularError;
use crate::format::TabularFormat;
use crate::limits::IngestLimits;
use crate::table::{
    Cell, Column, HeaderConfidence, INVALID_DATE_MARK, SheetGrid, TabularTable, TextRead,
    infer_column_type,
};

/// Parse bytes into a table.
///
/// # Safety posture
///
/// - Format allowlist checked by the caller via [`TabularFormat::parse`].
/// - Input size capped before anything is decompressed.
/// - For XLSX, every entry is expanded to a byte sink under a hard budget **before** the
///   workbook is opened, so a bomb is refused rather than discovered as an
///   out-of-memory. The central directory's own declared sizes are not trusted; see
///   `check_archive_safety`.
/// - Formulas and macros are never evaluated; only cached values are read.
/// - Row, column and cell caps bound the output regardless of the input.
///
/// # Errors
///
/// See [`TabularError`].
pub fn parse(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
) -> Result<TabularTable, TabularError> {
    parse_sheet(data, format, limits, None)
}

/// [`parse`], reading the named sheet of a workbook rather than the first with rows.
///
/// The name is matched exactly, then ignoring case and surrounding space. `None` reads the
/// first sheet that has rows, as [`parse`] does. Either way the table lists every sheet
/// the workbook has, in [`TabularTable::sheet_names`].
///
/// # Errors
///
/// See [`TabularError`]; [`TabularError::NoSuchSheet`] names the sheets there are when the
/// one asked for is not among them, or when a sheet is asked of a CSV.
pub fn parse_sheet(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    sheet: Option<&str>,
) -> Result<TabularTable, TabularError> {
    check_input(data, format, limits)?;

    match (format, sheet) {
        (TabularFormat::Xlsx | TabularFormat::Xls, _) => {
            parse_workbook(data, format, limits, sheet)
        }
        (TabularFormat::Csv | TabularFormat::Tsv, None) => parse_delimited(data, format, limits),
        (TabularFormat::Csv | TabularFormat::Tsv, Some(requested)) => {
            Err(TabularError::NoSuchSheet {
                requested: Some(requested.to_owned()),
                available: Vec::new(),
            })
        }
    }
}

/// Read one sheet of a workbook as cells in their places, with no header looked for.
///
/// [`parse_sheet`] is for a file nobody has seen: it guesses a header and returns a table. This
/// is for a file whose layout is known, where each value is given with its cell. The checks and
/// caps are the same, except that `max_rows` counts every row, there being no header to except.
///
/// # Errors
///
/// As [`parse_sheet`]. A CSV or TSV has no sheet and is [`TabularError::NoSuchSheet`].
pub fn read_grid(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    sheet: Option<&str>,
) -> Result<SheetGrid, TabularError> {
    if matches!(format, TabularFormat::Csv | TabularFormat::Tsv) {
        return Err(TabularError::NoSuchSheet {
            requested: sheet.map(str::to_owned),
            available: Vec::new(),
        });
    }
    check_input(data, format, limits)?;
    let WorkbookRead {
        sheet,
        sheet_names,
        hidden_sheets,
        ..
    } = read_workbook(data, format, limits, sheet)?;
    let mut rows = sheet.rows;
    let truncated = sheet.rows_cut || sheet.dropped_columns || rows.len() > limits.max_rows;
    rows.truncate(limits.max_rows);
    Ok(SheetGrid {
        sheet_name: sheet.name,
        sheet_names,
        hidden_sheets,
        first_row: sheet.first_row,
        first_column: sheet.first_column,
        rows,
        truncated,
        cells_cut: sheet.cells_cut,
    })
}

/// The checks every read starts with: the size of the input, and what an archive expands to.
fn check_input(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
) -> Result<(), TabularError> {
    let len = data.len() as u64;
    if len > limits.max_input_bytes {
        return Err(TabularError::InputTooLarge {
            actual_bytes: len,
            limit_bytes: limits.max_input_bytes,
        });
    }
    if format.is_archive() {
        check_archive_safety(data, limits)?;
    }
    Ok(())
}

/// Refuse an archive that expands too far, before the workbook is opened.
///
/// # The declared size is the attacker's field, not ours
///
/// This used to read `entry.size()` — the uncompressed size **declared** in the zip
/// central directory — add those up, and decide. That is a number written by whoever
/// produced the file, and nothing verifies it. Rewriting it takes one 4-byte store per
/// entry.
///
/// Measured 2026-08-20 on a purpose-built file. A 1.2 MB XLSX holding 364 MB of
/// compressible sheet XML is correctly refused: *"364001523 bytes from 1237215 (ratio
/// 294:1) exceeds the configured limits"*. The **same bytes**, with each declared size
/// overwritten to 4096, passed this check and were expanded in full — 294× amplification
/// and 54 seconds of CPU, from an edit that changes no compressed data at all. Every
/// input to the decision was under the control of the party the check exists to defend
/// against.
///
/// So the entries are expanded, here, to a sink, under a running budget. Nothing is
/// retained: the peak cost is one 64 KiB buffer regardless of the archive, and the read
/// stops the moment the budget is passed rather than after discovering how far past it
/// went. The ratio is then computed from bytes that were actually produced.
///
/// # Why the double decompression is worth it
///
/// `calamine` decompresses again when it opens the workbook, so a legitimate file is
/// expanded twice. That is bounded work — the input is capped at `max_input_bytes` and
/// this pass is capped at `max_uncompressed_bytes` — and it buys the only version of this
/// check that a hostile file cannot answer for itself. A cheap check that reads a field
/// the attacker writes is not a cheaper safety check; it is a slower way of having none.
fn check_archive_safety(data: &[u8], limits: &IngestLimits) -> Result<(), TabularError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(data)).map_err(|e| TabularError::Malformed {
            format: TabularFormat::Xlsx,
            detail: format!("not a readable zip container: {e}"),
        })?;

    let compressed = (data.len() as u64).max(1);
    let budget = limits.max_uncompressed_bytes;
    let mut total: u64 = 0;
    let mut buf = vec![0_u8; 64 * 1024];

    for i in 0..archive.len() {
        // `by_index`, not `by_index_raw`: the raw reader hands back the stored bytes and
        // the header's claim about them, which is the thing being checked.
        let mut entry = archive.by_index(i).map_err(|e| TabularError::Malformed {
            format: TabularFormat::Xlsx,
            detail: format!("unreadable zip entry {i}: {e}"),
        })?;
        // Any entry calamine could take for the style table, wherever the workbook puts it.
        // A name that does not decode cannot be the path calamine looks the table up by.
        let mut styles = entry
            .name()
            .is_ok_and(|n| n.to_ascii_lowercase().ends_with("styles.xml"))
            .then(StyleScan::default);

        loop {
            let read = entry.read(&mut buf).map_err(|e| TabularError::Malformed {
                format: TabularFormat::Xlsx,
                detail: format!("zip entry {i} failed to decompress: {e}"),
            })?;
            if read == 0 {
                break;
            }
            if let (Some(scan), Some(chunk)) = (styles.as_mut(), buf.get(..read)) {
                scan.feed(chunk);
            }
            total = total.saturating_add(read as u64);
            if total > budget {
                // Stopped at the budget rather than run to the end: the answer is
                // already known, and "how enormous is it exactly" is a question worth
                // no further CPU. `total` is therefore a lower bound, and the message
                // says so by reporting the budget it passed.
                return Err(TabularError::DecompressionBomb {
                    uncompressed_bytes: total,
                    compressed_bytes: compressed,
                    ratio: total / compressed,
                });
            }
        }
        if let Some(scan) = styles {
            scan.check(budget)?;
        }
    }

    let ratio = total / compressed;
    if ratio > limits.max_compression_ratio {
        return Err(TabularError::DecompressionBomb {
            uncompressed_bytes: total,
            compressed_bytes: compressed,
            ratio,
        });
    }
    Ok(())
}

/// What opening a workbook would copy out of its style table, measured on the bytes.
///
/// calamine's `read_styles` clones the referenced number format, font, fill and border into
/// every `xf` record when the workbook opens, so its cost is the number of records times the
/// size of what they name. That size is bounded by the longest run of bytes between two
/// `<`: an attribute value cannot contain one. A style holds at most four such values, plus
/// a fixed overhead.
#[derive(Debug, Default)]
struct StyleScan {
    /// Elements whose local name is `xf`, prefixed or not.
    styles: u64,
    /// The longest run between two `<` so far.
    longest: u64,
    /// The run since the last `<`.
    run: u64,
    /// The last three bytes seen, across chunk boundaries.
    tail: [u8; 3],
}

impl StyleScan {
    /// Bytes charged per style beyond its copied values: the record and its fields.
    const OVERHEAD: u64 = 256;

    fn feed(&mut self, chunk: &[u8]) {
        for &byte in chunk {
            let [a, b, c] = self.tail;
            // `<xf` or `<prefix:xf`, ended by whitespace, `/` or `>`.
            if (a == b'<' || a == b':')
                && b == b'x'
                && c == b'f'
                && matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>')
            {
                self.styles += 1;
            }
            if byte == b'<' {
                self.longest = self.longest.max(self.run);
                self.run = 0;
            } else {
                self.run += 1;
            }
            self.tail = [b, c, byte];
        }
    }

    fn check(&self, budget: u64) -> Result<(), TabularError> {
        let longest = self.longest.max(self.run);
        let cost = self
            .styles
            .saturating_mul(longest.saturating_mul(4).saturating_add(Self::OVERHEAD));
        if cost > budget {
            return Err(TabularError::StyleTableTooLarge {
                styles: self.styles,
                longest,
                cost,
                limit: budget,
            });
        }
        Ok(())
    }
}

/// The sheets to try, in order, and each one's visibility.
///
/// With a sheet named, only that one, whatever its visibility: asking for a hidden sheet by
/// name is a decision, and the table says it was hidden. With none named, the visible
/// sheets in workbook order, then the hidden ones, so a hidden sheet is never chosen over
/// a visible one and is still read when it holds the only data (#194).
fn candidates(
    sheets: &[calamine::Sheet],
    wanted: Option<&str>,
) -> Result<Vec<(String, bool)>, TabularError> {
    let hidden = |sheet: &calamine::Sheet| sheet.visible != calamine::SheetVisible::Visible;
    let Some(wanted) = wanted else {
        let (shown, concealed): (Vec<_>, Vec<_>) = sheets.iter().partition(|s| !hidden(s));
        return Ok(shown
            .into_iter()
            .chain(concealed)
            .map(|s| (s.name.clone(), hidden(s)))
            .collect());
    };
    let folded = wanted.trim().to_lowercase();
    sheets
        .iter()
        .find(|sheet| sheet.name == wanted)
        .or_else(|| {
            sheets
                .iter()
                .find(|sheet| sheet.name.trim().to_lowercase() == folded)
        })
        .map(|sheet| vec![(sheet.name.clone(), hidden(sheet))])
        .ok_or_else(|| TabularError::NoSuchSheet {
            requested: Some(wanted.to_owned()),
            available: sheets.iter().map(|s| s.name.clone()).collect(),
        })
}

/// The names of the sheets that are not visible.
fn hidden_names(sheets: &[calamine::Sheet]) -> Vec<String> {
    sheets
        .iter()
        .filter(|s| s.visible != calamine::SheetVisible::Visible)
        .map(|s| s.name.clone())
        .collect()
}

/// A sheet that would not open. Named, the whole read fails as a malformed file; unnamed,
/// the sheet is recorded so the table can say the read passed over it (#194).
fn open_failure(
    format: TabularFormat,
    name: &str,
    wanted: Option<&str>,
    error: &dyn std::fmt::Display,
    skipped: &mut Vec<(String, String)>,
) -> Result<(), TabularError> {
    if wanted.is_some() {
        return Err(TabularError::Malformed {
            format,
            detail: format!("sheet `{name}` could not be opened: {error}"),
        });
    }
    skipped.push((name.to_owned(), error.to_string()));
    Ok(())
}

/// A workbook opened, and one of its sheets read.
struct WorkbookRead {
    sheet: SheetRead,
    sheet_names: Vec<String>,
    hidden_sheets: Vec<String>,
    merged_regions: usize,
}

fn read_workbook(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    wanted: Option<&str>,
) -> Result<WorkbookRead, TabularError> {
    let cursor = Cursor::new(data);

    let (sheet, sheet_names, hidden_sheets, merged_regions) = match format {
        TabularFormat::Xls => {
            // `Xls` expands every sheet when it opens, before a row cap here can apply, and
            // calamine's own ceiling is 100 million cells. Passing `max_cells` down is the
            // only point at which a far-flung cell in an XLS can be refused cheaply.
            // The text its cells would be copied into is measured first: calamine copies a
            // shared string into every cell that names it, while it opens the file (#208).
            crate::xls_guard::check(data, limits.max_uncompressed_bytes)?;
            let mut options = calamine::XlsOptions::default();
            options.max_cells = limits.max_cells;
            let mut wb = calamine::Xls::new_with_options(cursor, options).map_err(|e| match e {
                calamine::XlsError::CellLimitExceeded { requested, max } => {
                    TabularError::WorkbookTooLarge {
                        cells_spanned: requested,
                        max_cells: max,
                    }
                }
                other => TabularError::Malformed {
                    format,
                    detail: other.to_string(),
                },
            })?;
            let names = wb.sheet_names().to_vec();
            let meta = wb.sheets_metadata().to_vec();
            let read = read_first_sheet(&mut wb, &meta, format, limits, wanted)?;
            let merged =
                wb.merge_cells_by_sheet_name(&read.name)
                    .map_err(|e| TabularError::Malformed {
                        format,
                        detail: format!("merged cells of sheet `{}`: {e}", read.name),
                    })?;
            (read, names, hidden_names(&meta), count_merged(&merged))
        }
        _ => {
            let mut wb = calamine::Xlsx::new(cursor).map_err(|e| TabularError::Malformed {
                format,
                detail: e.to_string(),
            })?;
            let names = wb.sheet_names().to_vec();
            let meta = wb.sheets_metadata().to_vec();
            let read = read_first_xlsx_sheet(&mut wb, &meta, format, limits, wanted)?;
            let merged =
                wb.merge_cells_by_sheet_name(&read.name)
                    .map_err(|e| TabularError::Malformed {
                        format,
                        detail: format!("merged cells of sheet `{}`: {e}", read.name),
                    })?;
            (read, names, hidden_names(&meta), count_merged(&merged))
        }
    };
    Ok(WorkbookRead {
        sheet,
        sheet_names,
        hidden_sheets,
        merged_regions,
    })
}

fn parse_workbook(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
    wanted: Option<&str>,
) -> Result<TabularTable, TabularError> {
    let WorkbookRead {
        sheet: read,
        sheet_names,
        hidden_sheets,
        merged_regions,
    } = read_workbook(data, format, limits, wanted)?;
    let mut table = build_table(
        read.rows,
        Some(read.name),
        limits,
        read.dropped_columns,
        read.rows_cut,
    )?;
    table.sheet_names = sheet_names;
    table.hidden_sheets = hidden_sheets;
    table.sheet_hidden = read.hidden;
    table.unreadable_sheets = read.unreadable;
    table.merged_regions = merged_regions;
    table.workbook_cells_cut = read.cells_cut;
    // Merged label cells keep their value in the top-left cell only, so the rows they cover
    // carry nothing in that column. The values are not copied across: they stay as the file
    // holds them, and the table says so, and is not trusted as a clean one (#194).
    if merged_regions > 0 && table.header_confidence == HeaderConfidence::High {
        table.header_confidence = HeaderConfidence::Low;
    }
    Ok(table)
}

/// How many merged regions span more than one cell.
fn count_merged(regions: &[calamine::Dimensions]) -> usize {
    regions.iter().filter(|r| r.start != r.end).count()
}

/// Read the first sheet that actually contains rows.
///
/// Ministry workbooks routinely lead with an empty or cover sheet, so taking sheet zero
/// unconditionally would return nothing for a file that plainly has data.
/// How many rows are read before the reader stops.
///
/// `max_rows` data rows, plus one for a header and one more so `build_table` can tell a
/// table that ends exactly at the cap from one that was cut.
///
/// # Counted on rows kept, not rows looked at
///
/// This was reported as a live defect — leading blank rows charged to a budget documented
/// as counting *data* rows, making a truncated table report `truncated: false` — and
/// **it does not reproduce.** Checked on 2026-08-20 against purpose-built workbooks: a
/// sheet with three empty leading rows, and one with a title in `A1` above a blank gap.
/// Both report `truncated: true` with the correct row count, before and after this
/// change. `calamine`'s `worksheet_range` trims empty rows off the start of the range, so
/// the `.take()` never saw them; the `csv` crate skips empty lines for the same reason.
///
/// The count is on rows *kept* anyway, because the version that did not depend on
/// somebody else's trimming was one line away and the dependency was never written down.
/// This is a latent edge removed, not a bug fixed, and saying otherwise in a changelog
/// would be the kind of claim this repository keeps having to retract.
fn row_budget(limits: &IngestLimits) -> usize {
    limits.max_rows.saturating_add(2)
}

fn read_first_sheet<'a, R>(
    workbook: &mut R,
    meta: &[calamine::Sheet],
    format: TabularFormat,
    limits: &IngestLimits,
    wanted: Option<&str>,
) -> Result<SheetRead, TabularError>
where
    R: Reader<Cursor<&'a [u8]>>,
    R::Error: std::fmt::Display,
{
    if meta.is_empty() {
        return Err(TabularError::NoSuchSheet {
            requested: wanted.map(str::to_owned),
            available: Vec::new(),
        });
    }

    let mut skipped: Vec<(String, String)> = Vec::new();
    for (name, hidden) in candidates(meta, wanted)? {
        let range = match workbook.worksheet_range(&name) {
            Ok(range) => range,
            Err(e) => {
                open_failure(format, &name, wanted, &e, &mut skipped)?;
                continue;
            }
        };
        let (top, first_column) = range.start().map_or((0, 0), |(row, column)| {
            (
                usize::try_from(row).unwrap_or(usize::MAX),
                usize::try_from(column).unwrap_or(usize::MAX),
            )
        });
        let mut blank_rows = 0_usize;
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        let mut dropped_columns = false;
        let mut cells_cut = 0_usize;
        // The text of the cells kept, counted as they are kept: every cell that names one
        // shared string holds its own copy, cut only at the cell cap (#208).
        let mut text_bytes: u64 = 0;
        for row in range.rows() {
            // Counted on rows kept; see `row_budget`, including what this is *not*.
            if rows.len() >= row_budget(limits) {
                break;
            }
            // The cap counts from column A, as in XLSX: a range starts at its first used
            // column, so `first_column` of them are already behind it (#270).
            let keep = limits.max_columns.saturating_sub(first_column);
            let mut converted: Vec<Cell> = row
                .iter()
                .enumerate()
                .map(|(at, d)| {
                    // Text past the cap is not kept, so its cut is not counted.
                    let mut sink = 0;
                    let cut = if at < keep { &mut cells_cut } else { &mut sink };
                    convert_cell(d, limits, cut)
                })
                .collect();
            dropped_columns |= converted.iter().skip(keep).any(|c| !c.is_null());
            converted.truncate(keep);
            let cells = converted;
            text_bytes = cells
                .iter()
                .fold(text_bytes, |sum, cell| sum.saturating_add(text_len(cell)));
            if text_bytes > limits.max_uncompressed_bytes {
                return Err(TabularError::TextTooLarge {
                    sheet: name,
                    limit: limits.max_uncompressed_bytes,
                });
            }
            if cells.iter().all(Cell::is_null) && rows.is_empty() {
                // Skip leading blank rows rather than treating them as the header.
                blank_rows += 1;
                continue;
            }
            rows.push(cells);
        }
        if !rows.is_empty() || dropped_columns {
            return Ok(SheetRead {
                name,
                rows,
                first_row: top.saturating_add(blank_rows),
                first_column,
                dropped_columns,
                rows_cut: false,
                cells_cut,
                hidden,
                unreadable: skipped.into_iter().map(|(name, _)| name).collect(),
            });
        }
    }

    Err(no_rows(format, wanted, &skipped))
}

/// The failure when nothing read had rows: the one sheet asked for, or all of them.
///
/// When sheets were passed over because they would not open, that is the failure, not an
/// empty workbook: the data may be in the sheets that could not be read.
fn no_rows(
    format: TabularFormat,
    wanted: Option<&str>,
    skipped: &[(String, String)],
) -> TabularError {
    if let Some((_, first)) = skipped.first() {
        let names: Vec<String> = skipped.iter().map(|(n, _)| format!("`{n}`")).collect();
        return TabularError::Malformed {
            format,
            detail: format!(
                "no sheet could be read; {} could not be opened: {first}",
                names.join(", ")
            ),
        };
    }
    TabularError::Malformed {
        format,
        detail: match wanted {
            Some(name) => format!("sheet `{name}` holds no rows"),
            None => "workbook contained no sheet with rows".to_owned(),
        },
    }
}

/// One worksheet as read: its name, its rows, and what the caps left out.
struct SheetRead {
    name: String,
    rows: Vec<Vec<Cell>>,
    /// The row of `rows[0]`, counted from 0.
    first_row: usize,
    /// The column of the first cell of each row, counted from 0.
    first_column: usize,
    /// Some cell lay past `max_columns` and was not kept.
    dropped_columns: bool,
    /// Rows past the row budget exist and were not kept.
    rows_cut: bool,
    /// Text cells cut at the cell cap.
    cells_cut: usize,
    /// The sheet is hidden in the workbook.
    hidden: bool,
    /// Sheets tried first that would not open, and so were passed over.
    unreadable: Vec<String>,
}

/// Read the first XLSX sheet that has rows, cell by cell.
///
/// # Why not `worksheet_range`
///
/// `worksheet_range` builds a dense `Range` over the bounding box of every cell the sheet
/// names, before any row or column cap here can apply. A 1,531-byte workbook holding only
/// `A1` and `XFD1048576` made calamine ask for 512 GiB, and the process aborted (exit 134):
/// reproduced on calamine 0.36.1 and on 0.38.0, so no upgrade fixed it (SEC-01, CODE-01).
/// The bounding box is attacker-chosen; the cells present are bounded by the uncompressed
/// size the archive check already enforces.
///
/// So the cells are streamed with `worksheet_cells_reader` and kept sparse. Columns past
/// `max_columns` and rows past the row budget are never stored. Only then is the kept region
/// densified, and only if its area fits [`IngestLimits::max_cells`]: a sheet whose few cells
/// span a vast grid is refused as [`TabularError::SheetTooSparse`] instead of allocated.
fn read_first_xlsx_sheet(
    workbook: &mut calamine::Xlsx<Cursor<&[u8]>>,
    meta: &[calamine::Sheet],
    format: TabularFormat,
    limits: &IngestLimits,
    wanted: Option<&str>,
) -> Result<SheetRead, TabularError> {
    if meta.is_empty() {
        return Err(TabularError::NoSuchSheet {
            requested: wanted.map(str::to_owned),
            available: Vec::new(),
        });
    }
    let max_columns = u32::try_from(limits.max_columns).unwrap_or(u32::MAX);
    let budget = u32::try_from(row_budget(limits)).unwrap_or(u32::MAX);

    let mut skipped: Vec<(String, String)> = Vec::new();
    for (name, hidden) in candidates(meta, wanted)? {
        let mut reader = match workbook.worksheet_cells_reader(&name) {
            Ok(reader) => reader,
            Err(e) => {
                open_failure(format, &name, wanted, &e, &mut skipped)?;
                continue;
            }
        };
        // row -> column -> cell, only for cells that hold something. Keyed by position, so a
        // file that repeats an address keeps one cell, not every occurrence.
        let mut sparse: std::collections::BTreeMap<u32, std::collections::BTreeMap<u32, Cell>> =
            std::collections::BTreeMap::new();
        let mut first_row: Option<u32> = None;
        let mut dropped_columns = false;
        let mut truncated_rows = false;
        let mut cells_cut = 0_usize;
        // What is kept, counted as it is kept: a shared string costs a few bytes in the
        // file and its whole length in every cell that names it.
        let mut stored: usize = 0;
        let mut text_bytes: u64 = 0;
        let text_budget = limits.max_uncompressed_bytes;
        loop {
            let next = reader.next_cell().map_err(|e| TabularError::Malformed {
                format,
                detail: e.to_string(),
            })?;
            let Some(cell) = next else { break };
            let (row, column) = cell.get_position();
            // From the reference, not through `Data`: converting a shared string to `Data`
            // copies all of it, for every cell, before it can be cut to the cell cap.
            let mut cut_here = 0;
            let value = convert_ref(cell.get_value(), limits, &mut cut_here);
            if value.is_null() {
                continue;
            }
            if column >= max_columns {
                dropped_columns = true;
                continue;
            }
            let first = *first_row.get_or_insert(row);
            // Rows are counted from the first row that holds anything, so leading blank
            // rows are skipped as they always were, and cost nothing.
            if row.saturating_sub(first) >= budget {
                truncated_rows = true;
                continue;
            }
            let added = text_len(&value);
            match sparse.entry(row).or_default().insert(column, value) {
                Some(replaced) => text_bytes = text_bytes.saturating_sub(text_len(&replaced)),
                None => stored += 1,
            }
            cells_cut += cut_here;
            text_bytes = text_bytes.saturating_add(added);
            if text_bytes > text_budget {
                return Err(TabularError::TextTooLarge {
                    sheet: name,
                    limit: text_budget,
                });
            }
            if stored > limits.max_cells {
                return Err(TabularError::SheetTooSparse {
                    sheet: name,
                    cells_present: stored,
                    rows_spanned: row.saturating_sub(first).saturating_add(1),
                    columns_spanned: max_columns,
                    max_cells: limits.max_cells,
                });
            }
        }
        if first_row.is_none() {
            if dropped_columns {
                // Data only past the column cap: the sheet is cut short, not empty (#270).
                return Ok(SheetRead {
                    name,
                    rows: Vec::new(),
                    first_row: 0,
                    first_column: 0,
                    dropped_columns,
                    rows_cut: false,
                    cells_cut,
                    hidden,
                    unreadable: skipped.into_iter().map(|(name, _)| name).collect(),
                });
            }
            continue;
        }
        // The kept region, as `worksheet_range` framed it: from the first occupied row and
        // column, not from `A1`. A row written out of order above the first one seen is
        // inside it, not lost.
        let (Some(&first), Some(&last)) = (sparse.keys().next(), sparse.keys().next_back()) else {
            continue;
        };
        let columns = sparse.values().flat_map(|cells| cells.keys().copied());
        let left = columns.clone().min().unwrap_or(0);
        let width = columns
            .max()
            .map_or(0, |c| c.saturating_sub(left).saturating_add(1));
        let height = last.saturating_sub(first).saturating_add(1);
        let area = u64::from(height).saturating_mul(u64::from(width));
        let present: usize = sparse.values().map(std::collections::BTreeMap::len).sum();
        if area > u64::try_from(limits.max_cells).unwrap_or(u64::MAX) {
            return Err(TabularError::SheetTooSparse {
                sheet: name,
                cells_present: present,
                rows_spanned: height,
                columns_spanned: width,
                max_cells: limits.max_cells,
            });
        }
        let width = usize::try_from(width).unwrap_or(usize::MAX);
        let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(usize::try_from(height).unwrap_or(0));
        for row in first..=last {
            let mut cells = vec![Cell::Null; width];
            if let Some(present) = sparse.remove(&row) {
                for (column, value) in present {
                    let slot = usize::try_from(column.saturating_sub(left))
                        .ok()
                        .and_then(|c| cells.get_mut(c));
                    if let Some(slot) = slot {
                        *slot = value;
                    }
                }
            }
            rows.push(cells);
        }
        // Rows past the budget were never stored, so `build_table` is told the table was
        // cut rather than left to infer it from a row count padded with blank rows, which
        // would be the dense allocation over again.
        return Ok(SheetRead {
            name,
            rows,
            first_row: usize::try_from(first).unwrap_or(usize::MAX),
            first_column: usize::try_from(left).unwrap_or(usize::MAX),
            dropped_columns,
            rows_cut: truncated_rows,
            cells_cut,
            hidden,
            unreadable: skipped.into_iter().map(|(name, _)| name).collect(),
        });
    }

    Err(no_rows(format, wanted, &skipped))
}

/// The bytes of text a cell keeps.
fn text_len(cell: &Cell) -> u64 {
    match cell {
        Cell::Text(s) => u64::try_from(s.len()).unwrap_or(u64::MAX),
        _ => 0,
    }
}

/// Convert a cell as the streaming XLSX reader hands it over, without copying a shared
/// string whole: it is cut to the cell cap first.
fn convert_ref(value: &calamine::DataRef<'_>, limits: &IngestLimits, cut: &mut usize) -> Cell {
    use calamine::DataRef;
    match value {
        DataRef::Empty => Cell::Null,
        DataRef::Int(i) => Cell::Integer(*i),
        DataRef::Float(f) => float_cell(*f),
        DataRef::Bool(b) => Cell::Boolean(*b),
        DataRef::String(s) | DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => {
            text_cell(s, limits, cut)
        }
        DataRef::SharedString(s) => text_cell(s, limits, cut),
        DataRef::DateTime(dt) => Cell::Text(render_excel_datetime(dt)),
        DataRef::Error(e) => Cell::Text(format!("#ERROR:{e:?}")),
    }
}

/// A text cell, cut at the cell cap; a cut is counted in `cut`, so the result can say that
/// text is missing from it (#382).
fn text_cell(s: &str, limits: &IngestLimits, cut: &mut usize) -> Cell {
    if s.len() > limits.max_cell_bytes {
        *cut += 1;
    }
    Cell::Text(truncate(s, limits.max_cell_bytes))
}

/// A spreadsheet double, as an integer when it is a whole number that survives the trip.
///
/// A workbook stores every number as a double, so a year is `2011.0`. CSV gives `2011`, and
/// the two should agree. Past 2^53 a double no longer holds every whole number, so those
/// stay floats. The workbook's number format is not consulted: a cell shown as `5.00` and
/// holding exactly 5 is returned as 5.
fn float_cell(f: f64) -> Cell {
    const SAFE: f64 = 9_007_199_254_740_992.0;
    if f.is_finite() && f.fract() == 0.0 && f.abs() < SAFE {
        // Whole, finite and below 2^53, so the cast is exact.
        #[expect(clippy::cast_possible_truncation, reason = "whole and below 2^53")]
        return Cell::Integer(f as i64);
    }
    Cell::Float(f)
}

/// Convert a calamine cell.
///
/// Formula results arrive as cached values; formulas themselves are never evaluated.
fn convert_cell(value: &Data, limits: &IngestLimits, cut: &mut usize) -> Cell {
    match value {
        Data::Empty => Cell::Null,
        Data::Int(i) => Cell::Integer(*i),
        Data::Float(f) => float_cell(*f),
        Data::Bool(b) => Cell::Boolean(*b),
        Data::String(s) => text_cell(s, limits, cut),
        Data::DateTime(dt) => Cell::Text(render_excel_datetime(dt)),
        Data::DateTimeIso(s) | Data::DurationIso(s) => text_cell(s, limits, cut),
        // An error cell in the source is data about the source, not a reason to fail.
        Data::Error(e) => Cell::Text(format!("#ERROR:{e:?}")),
    }
}

/// An Excel date or duration cell, as text a reader can act on.
///
/// # It used to be the serial number
///
/// `Data::DateTime` carries an `ExcelDateTime`, whose `Display` writes the raw serial —
/// `write!(f, "{}", self.value)` in calamine's `datatype.rs`. So a cell holding
/// 2023-03-15 became the string `45000`, and `infer_column_type`, seeing a column of
/// digits, typed it **`Integer`**. Two separate harms from one line: a date a reader
/// cannot read, and a *declared type* inviting arithmetic on a day count whose epoch is
/// nowhere in the answer.
///
/// The crate already renders `Data::DateTimeIso` as text, so this is the `DateTime`
/// variant being made to agree with its sibling rather than a new idea. Both now produce
/// an ISO 8601 string, which is what the MCP layer serialises either way.
///
/// `to_ymd_hms_milli` does the epoch arithmetic, including the 1904 date system and
/// 1900's phantom leap day — worth deferring to rather than rewriting, since both are
/// exactly the kind of detail a hand-rolled version gets subtly wrong.
fn render_excel_datetime(dt: &calamine::ExcelDateTime) -> String {
    if dt.is_duration() {
        // A duration is a fraction of a day and may exceed 24 hours, so it is rendered
        // as elapsed time rather than forced into a clock. `[h]:mm:ss` is Excel's own
        // notation for exactly this.
        let total = (dt.as_f64() * 86_400.0).round().max(0.0);
        // `as` on an f64 already clamped at zero and rounded; saturating at u64::MAX is
        // the documented behaviour for anything absurd.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped non-negative above; saturating cast is the intended behaviour"
        )]
        let seconds = total as u64;
        let (h, m, s) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
        return format!("{h}:{m:02}:{s:02}");
    }

    // A date serial runs from 0 to 2 958 465 (9999-12-31). Outside that, calamine clamps to
    // the nearest end, so a typed-in 1e15 or -5 would read as 9999-12-31 or 1899-12-31.
    let serial = dt.as_f64();
    if !serial.is_finite() || !(0.0..2_958_466.0).contains(&serial) {
        return format!("{INVALID_DATE_MARK}{serial}");
    }

    let (year, month, day, hour, minute, second, milli) = dt.to_ymd_hms_milli();
    // The 1904 date system ends 1462 days earlier (serial 2 957 003), and calamine clamps
    // there too: a serial that lands on 9999-12-31 and is not the last day of either system
    // was clamped.
    let last_day = serial.floor() == 2_958_465.0 || serial.floor() == 2_957_003.0;
    if (year, month, day) == (9999, 12, 31) && !last_day {
        return format!("{INVALID_DATE_MARK}{serial}");
    }
    if hour == 0 && minute == 0 && second == 0 && milli == 0 {
        // A date cell with no time is a date. Appending `T00:00:00` would assert a
        // precision the spreadsheet does not have.
        return format!("{year:04}-{month:02}-{day:02}");
    }
    if milli == 0 {
        return format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
    }
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}")
}

fn truncate(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s.get(..end).unwrap_or_default().to_owned()
}

fn parse_delimited(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
) -> Result<TabularTable, TabularError> {
    let decoded = decode_text(data);
    let text = decoded.text.as_str();
    let implied = format.delimiter().unwrap_or(b',');
    // Only a CSV is sniffed: "CSV" is what portals call every delimited export, and a
    // French-locale one separates with semicolons. A TSV says what it is.
    let (delimiter, delimiter_inferred) = if format == TabularFormat::Csv {
        sniff_delimiter(text, implied)
    } else {
        (implied, false)
    };

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        // Portal CSVs are not uniformly rectangular; a ragged row should not abort the file.
        .flexible(true)
        .has_headers(false)
        .from_reader(text.as_bytes());

    let mut rows: Vec<Vec<Cell>> = Vec::new();
    let mut dropped_columns = false;
    let mut cells_cut = 0_usize;
    let mut cut_cell_line_breaks = 0_usize;
    for record in reader.records() {
        // Same accounting as the workbook path.
        if rows.len() >= row_budget(limits) {
            break;
        }
        let record = record.map_err(|e| TabularError::Malformed {
            format,
            detail: e.to_string(),
        })?;
        // A field past the cap counts when it holds something, as in the workbook paths.
        dropped_columns |= record
            .iter()
            .skip(limits.max_columns)
            .any(|f| !f.trim().is_empty());
        let cells: Vec<Cell> = record
            .iter()
            .take(limits.max_columns)
            .map(|f| {
                if f.len() > limits.max_cell_bytes {
                    cells_cut += 1;
                    cut_cell_line_breaks = cut_cell_line_breaks.max(f.matches('\n').count());
                }
                let t = truncate(f, limits.max_cell_bytes);
                if t.trim().is_empty() {
                    Cell::Null
                } else {
                    Cell::Text(t)
                }
            })
            .collect();
        if cells.iter().all(Cell::is_null) && rows.is_empty() {
            // The workbook path has skipped leading blank rows since it was written;
            // this one never did. The `csv` crate drops genuinely empty *lines*, so the
            // gap only showed for a line of separators — `,,` is three blank fields, not
            // an empty line, and it was promoted to the header: every column renamed
            // `column_N` and the real header returned as data. Measured, and guarded by
            // `a_leading_row_of_empty_fields_is_not_the_header`.
            continue;
        }
        rows.push(cells);
    }

    let mut table = build_table(rows, None, limits, dropped_columns, false)?;
    if decoded.weak && table.header_confidence == HeaderConfidence::High {
        // Names decoded from a guess with this little to go on are not names to trust.
        table.header_confidence = HeaderConfidence::Low;
    }
    table.text_read = Some(TextRead {
        delimiter: char::from(delimiter),
        delimiter_inferred,
        encoding: decoded.encoding.to_owned(),
        encoding_guessed: decoded.guessed,
        cells_cut,
        cut_cell_line_breaks,
    });
    Ok(table)
}

/// The separator of a CSV the format does not pin down (#195).
///
/// The comma stays the answer whenever it gives the same number of fields, above one, on
/// every record of the first 64 KiB: that is every file read before this existed, read the
/// same way. Otherwise a semicolon, tab or pipe that does so wins, the widest first; a
/// French-locale export is `a;b` with `12,5` inside, which split at the commas has a
/// different count on the header line and on the rows. Counted with the `csv` reader so a
/// separator inside quotes is not one. With nothing consistent the comma is kept, as it was.
///
/// Returns the byte and whether it was inferred rather than the format's own.
fn sniff_delimiter(text: &str, implied: u8) -> (u8, bool) {
    const SAMPLE_BYTES: usize = 64 * 1024;
    const SAMPLE_RECORDS: usize = 20;

    let mut end = text.len().min(SAMPLE_BYTES);
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let sample = text.get(..end).unwrap_or_default().as_bytes();

    // The field count if every sampled record has the same count, above one.
    let width = |delimiter: u8| -> Option<usize> {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .has_headers(false)
            .from_reader(sample);
        let mut width = None;
        for record in reader.records().take(SAMPLE_RECORDS) {
            let len = record.ok()?.len();
            if *width.get_or_insert(len) != len {
                return None;
            }
        }
        width.filter(|w| *w > 1)
    };

    if width(implied).is_some() {
        return (implied, false);
    }
    let best = [b';', b'\t', b'|']
        .into_iter()
        .filter(|d| *d != implied)
        .filter_map(|d| width(d).map(|w| (w, d)))
        // The widest wins; on a tie the earlier candidate.
        .fold(None, |best: Option<(usize, u8)>, found| match best {
            Some(b) if b.0 >= found.0 => Some(b),
            _ => Some(found),
        });
    best.map_or((implied, false), |(_, d)| (d, true))
}

/// Decode bytes to text, stripping a BOM and falling back for legacy encodings, and say which
/// one was used and whether that was a guess (#195).
///
/// Both matter here: a real agridata CSV begins with a UTF-8 BOM, which a naive parser
/// turns into a first column literally named `\u{feff}Date`. French-language exports from
/// older systems are frequently Windows-1252.
///
/// # One bad byte used to condemn the whole file
///
/// The rule was `if had_errors { windows_1252 }`, and `had_errors` is true when **any**
/// byte sequence in the input is invalid. So a 10 MB Arabic CSV that is perfectly good
/// UTF-8 apart from one truncated sequence — a portal export cut mid-character, which is
/// exactly the kind of damage this family's files carry — was re-decoded end to end as
/// Windows-1252, and every Arabic character in it became mojibake. Nothing failed;
/// nothing said anything. The answer was simply wrong, in a way that reads as the
/// portal's fault.
///
/// # The multi-byte sequences are the evidence
///
/// Deciding on a percentage of failures would work and would need a number nobody can
/// justify. There is a better signal already in the data: bytes that **successfully**
/// decoded as non-ASCII UTF-8. A long run of valid multi-byte sequences does not occur
/// by accident in Windows-1252 text — in that encoding every accented byte is a lone
/// high byte, which is invalid UTF-8 and becomes a replacement character.
///
/// So the two counts are compared directly, with no threshold to tune:
///
/// | Input | Decoded non-ASCII | Replacements | Verdict |
/// |---|---|---|---|
/// | Arabic UTF-8, one byte damaged | thousands | 1 | UTF-8, damage kept visible |
/// | French Windows-1252 | 0 | one per accent | Windows-1252 |
/// | ASCII with one stray high byte | 0 | 1 | Windows-1252, and identical anyway |
///
/// When UTF-8 wins, the replacement characters stay in the output rather than being
/// papered over. A `U+FFFD` in a cell is the truthful rendering of a byte that was
/// damaged before this crate ever saw it.
///
/// # Past UTF-8 there are three guesses
///
/// A file that is not UTF-8 names no character set, so the reader scores the bytes:
///
/// - **Windows-1256** (Arabic) when the high bytes are mostly Arabic letters once decoded
///   that way, and at least three. It keeps the French accents, so a French word inside an
///   Arabic file survives; French text alone decodes to almost no Arabic letters.
/// - **IBM850** (the MS-DOS codepage) when high bytes in `0x80..=0x9F` outnumber those at
///   `0xA0` and above. In Windows-1252 that range holds only curly quotes and dashes, but
///   in CP850 it holds `é è à ç ê ô û`, the French accents; Windows-1252 puts its accents
///   at `0xC0..`. The evidence is thin, so the header confidence is lowered.
/// - **Windows-1252** otherwise.
///
/// All three are reported as guesses; only valid UTF-8 is not.
struct Decoded {
    text: String,
    /// `UTF-8`, `windows-1252`, `windows-1256` or `IBM850`.
    encoding: &'static str,
    /// The bytes were not valid UTF-8 and the character set is the reader's choice.
    guessed: bool,
    /// The guess rests on little evidence.
    weak: bool,
}

fn decode_text(data: &[u8]) -> Decoded {
    const REPLACEMENT: char = '\u{FFFD}';

    let (text, _, had_errors) = encoding_rs::UTF_8.decode(data);
    let utf8 = |text: std::borrow::Cow<'_, str>| Decoded {
        text: text.into_owned(),
        encoding: "UTF-8",
        guessed: false,
        weak: false,
    };
    if !had_errors {
        return utf8(text);
    }

    let mut replaced = 0_usize;
    let mut decoded_non_ascii = 0_usize;
    for c in text.chars() {
        if c == REPLACEMENT {
            replaced += 1;
        } else if !c.is_ascii() {
            decoded_non_ascii += 1;
        }
    }

    if decoded_non_ascii > replaced {
        // Predominantly valid UTF-8. This is a damaged UTF-8 file, not a legacy one.
        return utf8(text);
    }

    let high = data.iter().filter(|b| **b >= 0x80).count();
    let (arabic_text, _, _) = encoding_rs::WINDOWS_1256.decode(data);
    let arabic = arabic_text
        .chars()
        .filter(|c| ('\u{0621}'..='\u{064A}').contains(c))
        .count();
    if arabic >= 3 && arabic * 2 > high {
        return Decoded {
            text: arabic_text.into_owned(),
            encoding: "windows-1256",
            guessed: true,
            weak: false,
        };
    }

    let c1 = data.iter().filter(|b| (0x80..=0x9F).contains(*b)).count();
    // 0x91, 0x92 and 0x94 are curly quotes in Windows-1252 but `æ`, `Æ` and `ö` in IBM850,
    // which French text hardly uses: a file holding them is Windows-1252.
    let curly = data.iter().any(|b| matches!(*b, 0x91 | 0x92 | 0x94));
    if c1 > high - c1 && !curly {
        return Decoded {
            text: data.iter().map(|b| cp850_char(*b)).collect(),
            encoding: "IBM850",
            guessed: true,
            weak: true,
        };
    }

    let (fallback, _, _) = encoding_rs::WINDOWS_1252.decode(data);
    Decoded {
        text: fallback.into_owned(),
        encoding: "windows-1252",
        guessed: true,
        weak: false,
    }
}

/// IBM850 (MS-DOS Latin-1) from byte `0x80`; `encoding_rs` has no decoder for it. A string,
/// not a list of `char` literals: this is a decoding table, not an accent map to fold with.
const CP850_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐\
└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";

fn cp850_char(byte: u8) -> char {
    match byte.checked_sub(0x80) {
        Some(at) => CP850_HIGH
            .chars()
            .nth(usize::from(at))
            .unwrap_or('\u{FFFD}'),
        None => char::from(byte),
    }
}

/// `rows_cut` says the reader stopped before the end of the sheet. Readers that keep the
/// row budget's extra row leave it `false`, and truncation is inferred from the count; the
/// streaming XLSX reader stores no rows past the budget, so it says so instead.
fn build_table(
    mut rows: Vec<Vec<Cell>>,
    sheet_name: Option<String>,
    limits: &IngestLimits,
    dropped_columns: bool,
    rows_cut: bool,
) -> Result<TabularTable, TabularError> {
    if rows.is_empty() {
        if dropped_columns {
            // Everything the sheet holds lies past the column cap. That is a sheet cut
            // short, not an empty one: it is returned with no columns and the flag, so the
            // caveat says so, and the next sheet is not offered in its place (#270).
            return Ok(TabularTable {
                columns: Vec::new(),
                rows: Vec::new(),
                truncated: false,
                dropped_columns,
                header_confidence: HeaderConfidence::None,
                sheet_name,
                sheet_names: Vec::new(),
                hidden_sheets: Vec::new(),
                sheet_hidden: false,
                unreadable_sheets: Vec::new(),
                merged_regions: 0,
                text_read: None,
                ambiguous_numbers: 0,
                invalid_dates: 0,
                workbook_cells_cut: 0,
            });
        }
        return Err(TabularError::Empty);
    }

    let header_row = rows.first().cloned().unwrap_or_default();
    let confidence = detect_header(&header_row, rows.get(1..).unwrap_or_default());

    // `max_rows` counts *data* rows, so truncation is applied after any header is split
    // off. Counting the header would silently return one row fewer than asked for.
    let (columns_names, mut data_rows) = match confidence {
        HeaderConfidence::None => {
            let width = rows.iter().map(Vec::len).max().unwrap_or(0);
            let names = (0..width).map(|i| format!("column_{}", i + 1)).collect();
            (names, rows)
        }
        _ => {
            let names: Vec<String> = header_row
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let n = c.as_display();
                    if n.trim().is_empty() {
                        format!("column_{}", i + 1)
                    } else {
                        n
                    }
                })
                .collect();
            let body = rows.split_off(1);
            (names, body)
        }
    };

    let truncated = rows_cut || data_rows.len() > limits.max_rows;
    data_rows.truncate(limits.max_rows);

    let (mut ambiguous_numbers, mut invalid_dates) = (0, 0);
    for cell in data_rows.iter().flatten() {
        if cell.is_ambiguous_number() {
            ambiguous_numbers += 1;
        } else if matches!(cell, Cell::Text(t) if t.starts_with(INVALID_DATE_MARK)) {
            invalid_dates += 1;
        }
    }

    let width = columns_names
        .len()
        .max(data_rows.iter().map(Vec::len).max().unwrap_or(0));

    // Pad every row to a rectangle so callers can index by column safely.
    let data_rows: Vec<Vec<Cell>> = data_rows
        .into_iter()
        .map(|mut r| {
            r.resize(width, Cell::Null);
            r
        })
        .collect();

    let mut names = columns_names;
    names.resize(width, String::new());
    let columns: Vec<Column> = names
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let name = if name.trim().is_empty() {
                format!("column_{}", i + 1)
            } else {
                name
            };
            let inferred_type =
                infer_column_type(data_rows.iter().filter_map(|r| r.get(i).cloned()));
            Column {
                name,
                inferred_type,
            }
        })
        .collect();

    Ok(TabularTable {
        columns,
        rows: data_rows,
        truncated,
        dropped_columns,
        header_confidence: confidence,
        sheet_name,
        // Filled in by the workbook path, which is the only one that has sheets.
        sheet_names: Vec::new(),
        hidden_sheets: Vec::new(),
        sheet_hidden: false,
        unreadable_sheets: Vec::new(),
        merged_regions: 0,
        text_read: None,
        ambiguous_numbers,
        invalid_dates,
        workbook_cells_cut: 0,
    })
}

/// Longest a header label can plausibly be before it is obviously data.
///
/// Transport's `taxis-collectifs` resource has a field id that is an entire line of text —
/// its header row was consumed as a column name upstream — so an implausibly long label is
/// strong evidence the header is not really a header.
const MAX_PLAUSIBLE_HEADER_LEN: usize = 80;

/// A row that opens with a text label and whose other filled cells are text or four-digit
/// year labels, with at least one year.
fn is_label_then_years(first: &[Cell]) -> bool {
    let Some(Cell::Text(label)) = first.first() else {
        return false;
    };
    if label.trim().is_empty() || Cell::Text(label.clone()).as_f64().is_some() {
        return false;
    }
    let mut years = 0;
    for cell in first.iter().skip(1) {
        if cell.is_null() {
            continue;
        }
        if is_year_label(cell) {
            years += 1;
        } else if matches!(cell, Cell::Text(_)) && cell.as_f64().is_none() {
            // Another text label, as in `Gouvernorat,2019,Total`.
        } else {
            return false;
        }
    }
    years > 0
}

/// A cell that reads as a year between 1900 and 2100, whatever type the file gave it.
fn is_year_label(cell: &Cell) -> bool {
    let year = match cell {
        Cell::Integer(i) => *i,
        Cell::Float(f) if f.fract() == 0.0 && (1900.0..=2100.0).contains(f) => {
            // Checked integral and in range just above.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "integral and within 1900..=2100"
            )]
            let year = *f as i64;
            year
        }
        Cell::Text(t) => {
            let t = t.trim();
            if t.len() != 4 || !t.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            t.parse().unwrap_or(0)
        }
        _ => return false,
    };
    (1900..=2100).contains(&year)
}

/// Decide how much to trust the first row as a header.
fn detect_header(first: &[Cell], rest: &[Vec<Cell>]) -> HeaderConfidence {
    if first.is_empty() {
        return HeaderConfidence::None;
    }

    // Anything numeric in row one means it is data, not labels. The one exception is a
    // row that opens with a text label and whose other cells are year labels
    // (`Gouvernorat,2019,2020`): a year in a header is a name, and reading the row as data
    // threw the names away and returned the header as a row (#194).
    let all_textual = first
        .iter()
        .all(|c| matches!(c, Cell::Text(_) | Cell::Null) && c.as_f64().is_none());
    if !all_textual && !is_label_then_years(first) {
        return HeaderConfidence::None;
    }

    if first.iter().all(Cell::is_null) {
        return HeaderConfidence::None;
    }

    // A label longer than a sentence is almost certainly a row that lost its header.
    if first
        .iter()
        .any(|c| c.as_display().chars().count() > MAX_PLAUSIBLE_HEADER_LEN)
    {
        return HeaderConfidence::Low;
    }

    // Duplicate labels suggest the row is data that happens to repeat.
    let mut seen: Vec<String> = first.iter().map(Cell::as_display).collect();
    let before = seen.len();
    seen.sort();
    seen.dedup();
    if seen.len() != before {
        return HeaderConfidence::Low;
    }

    if rest.is_empty() {
        // A single row could be either. Say so rather than guessing.
        return HeaderConfidence::Low;
    }

    // If any column below holds values the header row would not, the header is doing its
    // job. If everything below is textual too, we cannot really tell.
    let body_has_non_text = rest
        .iter()
        .flat_map(|r| r.iter())
        .any(|c| !c.is_null() && c.as_f64().is_some());

    if body_has_non_text {
        HeaderConfidence::High
    } else {
        HeaderConfidence::Low
    }
}

#[cfg(test)]
mod datetime_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use calamine::{ExcelDateTime, ExcelDateTimeType};

    use super::*;

    fn date(serial: f64) -> String {
        render_excel_datetime(&ExcelDateTime::new(
            serial,
            ExcelDateTimeType::DateTime,
            false,
        ))
    }

    /// A date cell must not come back as the day count.
    ///
    /// `ExcelDateTime`'s `Display` writes the serial, so this used to produce `45000` —
    /// and a whole column of those made `infer_column_type` declare the column
    /// `Integer`, which is an invitation to average it.
    #[test]
    fn a_date_cell_reads_as_a_date_and_not_as_a_day_count() {
        // Excel's own anchors, which are checkable by hand: serial 1 is 1900-01-01 and
        // serial 45000 is 2023-03-15.
        assert_eq!(date(1.0), "1900-01-01");
        assert_eq!(date(45_000.0), "2023-03-15");

        for serial in [1.0, 45_000.0, 45_943.5] {
            let rendered = date(serial);
            assert!(
                rendered.parse::<i64>().is_err() && rendered.parse::<f64>().is_err(),
                "{serial} rendered as {rendered:?}, which still parses as a number — the \
                 column would be typed Integer or Float again"
            );
        }
    }

    /// Midnight is a date, not a date with a time of zero.
    #[test]
    fn a_time_is_shown_only_when_there_is_one() {
        assert_eq!(date(45_000.0), "2023-03-15");
        // 45943.5 is noon on 2025-10-13 — calamine's own doc example.
        assert_eq!(date(45_943.5), "2025-10-13T12:00:00");
    }

    /// The 1904 date system shifts the epoch, and the conversion has to know.
    ///
    /// Deferred to `to_ymd_hms_milli` rather than reimplemented, precisely because this
    /// and 1900's phantom leap day are what a hand-rolled version gets wrong.
    #[test]
    fn the_1904_date_system_lands_on_a_different_day() {
        let same_serial = 45_000.0;
        let in_1900 = date(same_serial);
        let in_1904 = render_excel_datetime(&ExcelDateTime::new(
            same_serial,
            ExcelDateTimeType::DateTime,
            true,
        ));
        assert_ne!(
            in_1900, in_1904,
            "the two date systems produced the same day, so `is_1904` is being ignored"
        );
    }

    /// A 1904-system serial past that system's last day is clamped by calamine to
    /// 9999-12-31, which is a real date; it must be marked like any other impossible serial.
    #[test]
    fn a_serial_past_the_end_of_the_1904_system_is_marked_not_clamped() {
        let in_1904 = |v: f64| {
            render_excel_datetime(&ExcelDateTime::new(v, ExcelDateTimeType::DateTime, true))
        };
        assert_eq!(in_1904(2_958_000.0), "#INVALID_DATE:2958000");
        assert_eq!(in_1904(2_957_003.0), "9999-12-31");
        assert_eq!(date(2_958_465.0), "9999-12-31");
    }

    /// A duration is elapsed time and may pass 24 hours.
    #[test]
    fn a_duration_is_elapsed_time_rather_than_a_clock() {
        let dur = |v: f64| {
            render_excel_datetime(&ExcelDateTime::new(v, ExcelDateTimeType::TimeDelta, false))
        };
        assert_eq!(dur(0.5), "12:00:00");
        assert_eq!(dur(1.5), "36:00:00", "a duration is not wrapped into a day");
        assert_eq!(dur(0.0), "0:00:00");
    }
}

#[cfg(test)]
mod decoding_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// One damaged byte must not re-encode the other ten megabytes.
    ///
    /// The rule was `if had_errors { windows_1252 }`, and `had_errors` means *any* byte.
    /// Half this family's data is Arabic, so the blast radius of a single truncated
    /// sequence was every character in the file.
    #[test]
    fn a_single_bad_byte_does_not_mojibake_a_whole_arabic_file() {
        let arabic = "الجمهورية التونسية,الولاية,عدد السكان\n";
        let mut data = arabic.repeat(200).into_bytes();
        // A lone continuation byte: invalid UTF-8 anywhere it appears.
        data.push(0x80);

        let decoded = decode_text(&data).text;
        assert!(
            decoded.contains("الجمهورية"),
            "the Arabic did not survive: {:?}",
            decoded.chars().take(40).collect::<String>()
        );
        // And the damage is shown rather than hidden.
        assert!(
            decoded.contains('\u{FFFD}'),
            "the damaged byte was silently dropped"
        );
    }

    /// A genuinely Windows-1252 file must still be recovered.
    ///
    /// The counterweight, and the reason the fallback exists: French exports from older
    /// systems really are Windows-1252, where `é` is the single byte `0xE9`.
    #[test]
    fn a_real_windows_1252_export_is_still_recovered() {
        // `Été,Périmètre,Coût` in Windows-1252 — every accent a lone high byte.
        let latin1: Vec<u8> = vec![
            0xC9, b't', 0xE9, b',', b'P', 0xE9, b'r', b'i', b'm', 0xE8, b't', b'r', b'e', b',',
            b'C', b'o', 0xFB, b't',
        ];
        let decoded = decode_text(&latin1).text;
        assert_eq!(decoded, "Été,Périmètre,Coût");
    }

    /// Valid UTF-8 is left exactly alone.
    #[test]
    fn undamaged_utf8_is_returned_unchanged() {
        let text = "Sfax,صفاقس,36.19";
        assert_eq!(decode_text(text.as_bytes()).text, text);
    }
}
