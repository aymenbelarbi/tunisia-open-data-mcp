//! Parsing, with the safety checks that make it acceptable to run on untrusted files.

use std::io::Cursor;

use calamine::{Data, Reader};

use crate::error::TabularError;
use crate::format::TabularFormat;
use crate::limits::IngestLimits;
use crate::table::{Cell, Column, HeaderConfidence, TabularTable, infer_column_type};

/// Parse bytes into a table.
///
/// # Safety posture
///
/// - Format allowlist checked by the caller via [`TabularFormat::parse`].
/// - Input size capped before anything is decompressed.
/// - For XLSX, the zip central directory is inspected **before** decompression, so a bomb
///   is refused rather than discovered as an out-of-memory.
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

    match format {
        TabularFormat::Xlsx | TabularFormat::Xls => parse_workbook(data, format, limits),
        TabularFormat::Csv | TabularFormat::Tsv => parse_delimited(data, format, limits),
    }
}

/// Refuse an archive that expands too far, before expanding any of it.
///
/// XLSX is a zip container, so the size on disk says nothing about what it becomes in
/// memory. Reading the central directory is cheap and answers the question up front.
fn check_archive_safety(data: &[u8], limits: &IngestLimits) -> Result<(), TabularError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(data)).map_err(|e| TabularError::Malformed {
            format: TabularFormat::Xlsx,
            detail: format!("not a readable zip container: {e}"),
        })?;

    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| TabularError::Malformed {
                format: TabularFormat::Xlsx,
                detail: format!("unreadable zip entry {i}: {e}"),
            })?;
        total = total.saturating_add(entry.size());
    }

    let compressed = (data.len() as u64).max(1);
    let ratio = total / compressed;

    if total > limits.max_uncompressed_bytes || ratio > limits.max_compression_ratio {
        return Err(TabularError::DecompressionBomb {
            uncompressed_bytes: total,
            compressed_bytes: compressed,
            ratio,
        });
    }
    Ok(())
}

fn parse_workbook(
    data: &[u8],
    format: TabularFormat,
    limits: &IngestLimits,
) -> Result<TabularTable, TabularError> {
    let cursor = Cursor::new(data.to_vec());

    let (sheet_name, rows) = match format {
        TabularFormat::Xls => {
            let mut wb = calamine::Xls::new(cursor).map_err(|e| TabularError::Malformed {
                format,
                detail: e.to_string(),
            })?;
            read_first_sheet(&mut wb, format, limits)?
        }
        _ => {
            let mut wb = calamine::Xlsx::new(cursor).map_err(|e| TabularError::Malformed {
                format,
                detail: e.to_string(),
            })?;
            read_first_sheet(&mut wb, format, limits)?
        }
    };

    build_table(rows, Some(sheet_name), limits)
}

/// Read the first sheet that actually contains rows.
///
/// Ministry workbooks routinely lead with an empty or cover sheet, so taking sheet zero
/// unconditionally would return nothing for a file that plainly has data.
fn read_first_sheet<R>(
    workbook: &mut R,
    format: TabularFormat,
    limits: &IngestLimits,
) -> Result<(String, Vec<Vec<Cell>>), TabularError>
where
    R: Reader<Cursor<Vec<u8>>>,
{
    let names: Vec<String> = workbook.sheet_names().to_vec();
    if names.is_empty() {
        return Err(TabularError::NoSuchSheet { requested: None });
    }

    for name in names {
        let Ok(range) = workbook.worksheet_range(&name) else {
            continue;
        };
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        for row in range.rows().take(limits.max_rows.saturating_add(2)) {
            let cells: Vec<Cell> = row
                .iter()
                .take(limits.max_columns)
                .map(|d| convert_cell(d, limits))
                .collect();
            if cells.iter().all(Cell::is_null) && rows.is_empty() {
                // Skip leading blank rows rather than treating them as the header.
                continue;
            }
            rows.push(cells);
        }
        if !rows.is_empty() {
            return Ok((name, rows));
        }
    }

    Err(TabularError::Malformed {
        format,
        detail: "workbook contained no sheet with rows".to_owned(),
    })
}

/// Convert a calamine cell.
///
/// Formula results arrive as cached values; formulas themselves are never evaluated.
fn convert_cell(value: &Data, limits: &IngestLimits) -> Cell {
    match value {
        Data::Empty => Cell::Null,
        Data::Int(i) => Cell::Integer(*i),
        Data::Float(f) => Cell::Float(*f),
        Data::Bool(b) => Cell::Boolean(*b),
        Data::String(s) => Cell::Text(truncate(s, limits.max_cell_bytes)),
        Data::DateTime(dt) => Cell::Text(dt.to_string()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => {
            Cell::Text(truncate(s, limits.max_cell_bytes))
        }
        // An error cell in the source is data about the source, not a reason to fail.
        Data::Error(e) => Cell::Text(format!("#ERROR:{e:?}")),
    }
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
    let text = decode_text(data);
    let delimiter = format.delimiter().unwrap_or(b',');

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        // Portal CSVs are not uniformly rectangular; a ragged row should not abort the file.
        .flexible(true)
        .has_headers(false)
        .from_reader(text.as_bytes());

    let mut rows: Vec<Vec<Cell>> = Vec::new();
    for record in reader.records().take(limits.max_rows.saturating_add(2)) {
        let record = record.map_err(|e| TabularError::Malformed {
            format,
            detail: e.to_string(),
        })?;
        let cells: Vec<Cell> = record
            .iter()
            .take(limits.max_columns)
            .map(|f| {
                let t = truncate(f, limits.max_cell_bytes);
                if t.trim().is_empty() {
                    Cell::Null
                } else {
                    Cell::Text(t)
                }
            })
            .collect();
        rows.push(cells);
    }

    build_table(rows, None, limits)
}

/// Decode bytes to text, stripping a BOM and falling back for legacy encodings.
///
/// Both matter here: a real agridata CSV begins with a UTF-8 BOM, which a naive parser
/// turns into a first column literally named `\u{feff}Date`. French-language exports from
/// older systems are frequently Windows-1252.
fn decode_text(data: &[u8]) -> String {
    let (text, _, had_errors) = encoding_rs::UTF_8.decode(data);
    if had_errors {
        let (fallback, _, _) = encoding_rs::WINDOWS_1252.decode(data);
        return fallback.into_owned();
    }
    text.into_owned()
}

fn build_table(
    mut rows: Vec<Vec<Cell>>,
    sheet_name: Option<String>,
    limits: &IngestLimits,
) -> Result<TabularTable, TabularError> {
    if rows.is_empty() {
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

    let truncated = data_rows.len() > limits.max_rows;
    data_rows.truncate(limits.max_rows);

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
        header_confidence: confidence,
        sheet_name,
    })
}

/// Longest a header label can plausibly be before it is obviously data.
///
/// Transport's `taxis-collectifs` resource has a field id that is an entire line of text —
/// its header row was consumed as a column name upstream — so an implausibly long label is
/// strong evidence the header is not really a header.
const MAX_PLAUSIBLE_HEADER_LEN: usize = 80;

/// Decide how much to trust the first row as a header.
fn detect_header(first: &[Cell], rest: &[Vec<Cell>]) -> HeaderConfidence {
    if first.is_empty() {
        return HeaderConfidence::None;
    }

    // Anything numeric in row one means it is data, not labels.
    let all_textual = first
        .iter()
        .all(|c| matches!(c, Cell::Text(_) | Cell::Null) && c.as_f64().is_none());
    if !all_textual {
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
