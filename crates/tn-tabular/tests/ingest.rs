//! Ingestion tests against real portal files and deliberately hostile input.
//!
//! The fixtures are genuine downloads, not synthesised:
//!
//! - `inventaire_ANGED.xlsx` — one of the seven workbooks the environment ministry
//!   publishes, fetched from `www.environnement.gov.tn`.
//! - `agridata_sample.csv` — the head of a real agridata climate resource, complete with
//!   its UTF-8 BOM and its everything-is-text typing.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Write as _;

use tn_tabular::{
    Cell, HeaderConfidence, IngestLimits, TabularError, TabularFormat, TabularTable, parse,
};

const ANGED_XLSX: &[u8] = include_bytes!("../../../fixtures/xlsx/inventaire_ANGED.xlsx");
const AGRIDATA_CSV: &[u8] = include_bytes!("../../../fixtures/csv/agridata_sample.csv");

// ---------------------------------------------------------------- real files

#[test]
fn parses_a_real_ministry_workbook() {
    let table = parse(ANGED_XLSX, TabularFormat::Xlsx, &IngestLimits::default())
        .expect("a real ministry workbook should parse");

    assert!(!table.columns.is_empty(), "expected columns");
    assert!(table.row_count() > 0, "expected rows");
    assert!(
        table.sheet_name.is_some(),
        "workbook results should name their sheet"
    );
    assert!(
        !table.truncated,
        "the default limits should not truncate 23 KB"
    );
}

#[test]
fn parses_a_real_portal_csv_and_strips_the_bom() {
    let table = parse(AGRIDATA_CSV, TabularFormat::Csv, &IngestLimits::default())
        .expect("a real agridata CSV should parse");

    // The file genuinely begins with a UTF-8 BOM. A naive parser yields a first column
    // literally named "\u{feff}Date", which then fails every lookup by name.
    let first = table.columns.first().expect("at least one column");
    assert_eq!(
        first.name, "Date",
        "BOM was not stripped; got {:?}",
        first.name
    );
    assert!(
        table.column_index("valeur").is_some(),
        "expected the long-format `valeur` column, got {:?}",
        table.column_names().collect::<Vec<_>>()
    );
}

#[test]
fn agridata_numeric_readings_survive_being_typed_as_text() {
    let table = parse(AGRIDATA_CSV, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    let idx = table.column_index("valeur").expect("valeur column");

    let parsed = table
        .rows
        .iter()
        .filter_map(|r| r.get(idx))
        .filter_map(Cell::as_f64)
        .count();

    assert!(
        parsed > 10,
        "expected numeric readings to parse from text, only {parsed} did"
    );
}

// ------------------------------------------------------------------- limits

#[test]
fn row_caps_truncate_and_say_so() {
    let table = parse(
        AGRIDATA_CSV,
        TabularFormat::Csv,
        &IngestLimits::default().with_max_rows(10),
    )
    .unwrap();

    assert_eq!(table.row_count(), 10);
    assert!(table.truncated, "a truncated table must admit it");
    assert!(table.needs_caveat(), "callers must be warned");
}

#[test]
fn oversized_input_is_refused_before_parsing() {
    let limits = IngestLimits {
        max_input_bytes: 128,
        ..IngestLimits::default()
    };
    let err = parse(AGRIDATA_CSV, TabularFormat::Csv, &limits).unwrap_err();
    assert!(
        matches!(err, TabularError::InputTooLarge { .. }),
        "got {err}"
    );
}

// ------------------------------------------------------------ hostile input

/// Build a zip whose declared uncompressed size dwarfs its compressed size.
fn zip_bomb() -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        w.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        // 8 MiB of a single repeated byte compresses to almost nothing.
        let chunk = vec![b'A'; 1024 * 1024];
        for _ in 0..8 {
            w.write_all(&chunk).unwrap();
        }
        w.finish().unwrap();
    }
    buf
}

#[test]
fn a_zip_bomb_is_refused_without_being_expanded() {
    let bomb = zip_bomb();
    let limits = IngestLimits {
        max_compression_ratio: 50,
        ..IngestLimits::default()
    };

    let err = parse(&bomb, TabularFormat::Xlsx, &limits).unwrap_err();
    match err {
        TabularError::DecompressionBomb { ratio, .. } => {
            assert!(ratio > 50, "expected a high ratio, got {ratio}");
        }
        other => panic!("expected DecompressionBomb, got {other}"),
    }
}

#[test]
fn a_real_workbook_is_not_mistaken_for_a_bomb() {
    // The guard must not be so tight that legitimate ministry files trip it.
    parse(ANGED_XLSX, TabularFormat::Xlsx, &IngestLimits::default())
        .expect("a genuine workbook must pass the bomb check");
}

#[test]
fn truncated_and_garbage_input_fails_cleanly() {
    let limits = IngestLimits::default();

    // Half a workbook.
    let half = ANGED_XLSX.get(..ANGED_XLSX.len() / 2).unwrap();
    assert!(parse(half, TabularFormat::Xlsx, &limits).is_err());

    // Not a spreadsheet at all.
    assert!(parse(b"this is not a workbook", TabularFormat::Xlsx, &limits).is_err());

    // Empty input.
    assert!(parse(b"", TabularFormat::Csv, &limits).is_err());
}

#[test]
fn a_csv_claiming_to_be_a_workbook_is_refused() {
    let err = parse(AGRIDATA_CSV, TabularFormat::Xlsx, &IngestLimits::default()).unwrap_err();
    // It is not a zip, so the container check rejects it before any parsing.
    assert!(matches!(err, TabularError::Malformed { .. }), "got {err}");
}

#[test]
fn latin1_text_decodes_rather_than_failing() {
    // Windows-1252 is common in older French exports: 0xE9 is 'é'.
    let bytes = b"nom,valeur\nP\xE9riode,12\n";
    let table = parse(bytes, TabularFormat::Csv, &IngestLimits::default())
        .expect("legacy encodings must not abort the parse");
    let first = table.rows.first().expect("one row");
    assert!(
        first.first().unwrap().as_display().contains('é'),
        "expected the accented character to survive, got {:?}",
        first.first()
    );
}

// ------------------------------------------------------- header heuristics

#[test]
fn a_normal_table_reports_high_header_confidence() {
    let csv = b"station,temperature\nSfax,30.5\nTunis,28.1\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::High);
    assert_eq!(
        table.column_names().collect::<Vec<_>>(),
        ["station", "temperature"]
    );
    assert!(!table.needs_caveat());
}

/// The `taxis-collectifs` shape: a header row consumed upstream into a column name.
#[test]
fn a_header_that_is_really_a_data_row_is_flagged_low_confidence() {
    let csv = b"\"LIGNE : BORJ TOUIL-ARIANA VIA RAOUED*** and more text that runs on well past any plausible column label\"\n\"LIGNE : ARIANA-MNIHLA\"\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(
        table.header_confidence,
        HeaderConfidence::Low,
        "an implausibly long label should not be trusted as a header"
    );
    assert!(table.needs_caveat());
}

#[test]
fn a_numeric_first_row_means_there_is_no_header() {
    let csv = b"1,2.5\n3,4.5\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::None);
    // Positional names, and no data row was eaten.
    assert_eq!(
        table.column_names().collect::<Vec<_>>(),
        ["column_1", "column_2"]
    );
    assert_eq!(table.row_count(), 2);
}

#[test]
fn duplicate_labels_are_treated_as_suspicious() {
    let csv = b"a,a\n1,2\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::Low);
}

#[test]
fn ragged_rows_are_padded_into_a_rectangle() {
    let csv = b"a,b,c\n1,2\n3,4,5,6\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    let width = table.columns.len();
    assert!(
        table.rows.iter().all(|r| r.len() == width),
        "every row should be padded to the column count"
    );
}

// ------------------------------------------------- the size the file claims

/// Build a deflated zip holding one highly compressible entry.
fn compressible_archive(payload_bytes: usize) -> Vec<u8> {
    use zip::write::SimpleFileOptions;

    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer
        .start_file(
            "xl/worksheets/sheet1.xml",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )
        .expect("the entry starts");
    writer
        .write_all(&vec![b'A'; payload_bytes])
        .expect("the payload writes");
    writer.finish().expect("the archive finishes").into_inner()
}

/// Overwrite every *declared* uncompressed size, leaving the compressed data untouched.
///
/// Four bytes at offset 22 of each local file header (`PK\x03\x04`) and offset 24 of each
/// central directory entry (`PK\x01\x02`). Written out rather than hidden behind a
/// helper, because the point of the test is how little it takes.
fn overwrite_the_declared_sizes(archive: &mut [u8], claim: u32) {
    for (signature, offset) in [(b"PK\x03\x04", 22_usize), (b"PK\x01\x02", 24)] {
        let mut at = 0;
        while let Some(found) = archive
            .get(at..)
            .and_then(|rest| rest.windows(4).position(|w| w == signature))
        {
            let start = at + found + offset;
            if let Some(field) = archive.get_mut(start..start + 4) {
                field.copy_from_slice(&claim.to_le_bytes());
            }
            at += found + 4;
        }
    }
}

/// The two archives differ by eight bytes of metadata and must be refused alike.
///
/// Until 2026-08-20 the bomb check summed `entry.size()` — the uncompressed size
/// *declared* in the zip headers. Nothing verifies that number, and rewriting it costs one
/// store per entry. Measured on a 1.2 MB workbook holding 364 MB of sheet XML: refused
/// when honest, expanded in full when the declaration was changed to 4096. Same
/// compressed bytes, same expansion, opposite verdicts — decided entirely by a field the
/// hostile party writes.
///
/// So this asserts the property rather than the message: whatever the headers claim, the
/// file that expands past the budget is refused. Restoring the declared-size check makes
/// the second half fail while the first still passes, which is exactly the shape the
/// defect had.
///
/// # Two layers since zip 9
///
/// zip 9 checks each entry against its declared size while inflating and fails the read
/// the moment an entry outgrows its claim, so the lying archive is now stopped by zip
/// ("File is larger than its declared uncompressed size") before this crate's own budget
/// is reached, and it surfaces as `Malformed`. That is a second, independent defence, not
/// a replacement: the budget still measures what honest headers declare. So either refusal
/// passes, provided it is a refusal *about size*: any other error would mean the archive
/// was rejected for a reason that a cleaner bomb would not trip.
#[test]
fn an_archive_that_lies_about_its_size_is_refused_like_one_that_does_not() {
    // Small enough to be quick, far enough past the budget to be unambiguous.
    let limits = IngestLimits {
        max_uncompressed_bytes: 1024 * 1024,
        ..IngestLimits::default()
    };

    let honest = compressible_archive(8 * 1024 * 1024);
    assert!(
        honest.len() < limits.max_input_bytes as usize,
        "the archive must clear the input cap, or this tests the wrong check"
    );

    let refused_honest = parse(&honest, TabularFormat::Xlsx, &limits);
    assert!(
        matches!(refused_honest, Err(TabularError::DecompressionBomb { .. })),
        "an 8 MiB expansion under a 1 MiB budget must be refused: {refused_honest:?}"
    );

    let mut lying = honest.clone();
    overwrite_the_declared_sizes(&mut lying, 64);
    assert_ne!(lying, honest, "the rewrite changed nothing");

    let refused_lying = parse(&lying, TabularFormat::Xlsx, &limits);
    let refused_for_size = match &refused_lying {
        Err(TabularError::DecompressionBomb { .. }) => true,
        Err(TabularError::Malformed { detail, .. }) => detail.contains("declared"),
        _ => false,
    };
    assert!(
        refused_for_size,
        "the same bytes, declaring 64, were not refused for their size: {refused_lying:?}. \
         The check is reading the header's claim instead of expanding the entry."
    );
}

/// A workbook well inside the budget still opens.
///
/// The counterweight: expanding entries to check them must not become a reason to refuse
/// ordinary files, and `inventaire_ANGED.xlsx` is a real ministry workbook.
#[test]
fn expanding_the_entries_does_not_refuse_a_real_workbook() {
    parse(ANGED_XLSX, TabularFormat::Xlsx, &IngestLimits::default())
        .expect("a real ministry workbook must survive the archive check");
}

// ------------------------------------- what the caps spend, and what they say

/// A leading line of empty fields must not be mistaken for the header.
///
/// The workbook path has skipped leading blank rows since it was written. The CSV path
/// never did — and while the `csv` crate drops genuinely empty *lines*, a line of
/// separators is not empty to it. `,,` arrives as three blank fields, and that row became
/// the header: every column renamed `column_1`, `column_2`, `column_3`, and the real
/// header returned as a data row. Measured 2026-08-20; removing the skip reproduces it
/// exactly.
///
/// This is what the two read paths disagreeing looks like from outside.
#[test]
fn a_leading_row_of_empty_fields_is_not_the_header() {
    let csv = ",,\ngouvernorat,valeur,code\nSfax,1,31\n";
    let table = parse(csv.as_bytes(), TabularFormat::Csv, &IngestLimits::default())
        .expect("a CSV with a blank first line");

    assert_eq!(
        table.column_names().collect::<Vec<_>>(),
        ["gouvernorat", "valeur", "code"],
        "the separators-only first line was promoted to the header"
    );
    assert_eq!(
        table.row_count(),
        1,
        "the real header was also returned as data: {:?}",
        table.rows
    );
}

/// Dropping columns is a loss and must be reported as one.
///
/// Both read paths carried `.take(limits.max_columns)` and nothing recorded that it had
/// taken anything. A model asked what fields a dataset has was handed a
/// complete-looking list that was not the list — which is worse than a short answer,
/// because nothing in it invites a second look.
#[test]
fn columns_past_the_cap_are_reported_rather_than_dropped_in_silence() {
    let limits = IngestLimits {
        max_columns: 3,
        ..IngestLimits::default()
    };

    let wide = "a,b,c,d,e\n1,2,3,4,5\n";
    let table = parse(wide.as_bytes(), TabularFormat::Csv, &limits).expect("a wide CSV");

    assert_eq!(table.columns.len(), 3, "the cap still applies");
    assert!(
        table.dropped_columns,
        "two columns vanished and the table says nothing"
    );

    let narrow = "a,b\n1,2\n";
    let table = parse(narrow.as_bytes(), TabularFormat::Csv, &limits).expect("a narrow CSV");
    assert!(
        !table.dropped_columns,
        "a file inside the cap must not claim columns were dropped"
    );
}

/// A minimal valid XLSX whose one sheet holds `A1` and one other cell, at `far_cell`.
///
/// The audit's reproduction (SEC-01, CODE-01), kept here as the regression test.
fn two_cell_workbook(far_cell: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let sheet = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>h</t></is></c></row><row r="2"><c r="{far_cell}"><v>1</v></c></row></sheetData></worksheet>"#
        );
        let parts: [(&str, String); 5] = [
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_owned(),
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned(),
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned(),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_owned(),
            ),
            ("xl/worksheets/sheet1.xml", sheet),
        ];
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

/// Two cells at opposite corners of the sheet cost two cells, not the grid between them.
///
/// `A1` and `XFD1048576` is a 1.5 KB file whose bounding box is the whole sheet:
/// 17,179,869,184 cells. Through `worksheet_range`, calamine asked for 512 GiB and the
/// process aborted (exit 134), on 0.36.1 and on 0.38.0 alike. Restoring that path makes this
/// test abort the test binary, which is the failure it exists to catch.
#[test]
fn a_far_cell_is_dropped_without_allocating() {
    let file = two_cell_workbook("XFD1048576");
    assert!(
        file.len() < 4096,
        "the reproduction is {} bytes",
        file.len()
    );
    let result = parse(&file, TabularFormat::Xlsx, &IngestLimits::default());
    // XFD is column 16,384, past the column cap, so that cell is dropped rather than
    // spanned; what is left is A1 alone, which parses.
    let table = match result {
        Ok(table) => table,
        Err(e) => panic!("with the far column dropped, A1 alone remains; got {e}"),
    };
    assert!(
        table.dropped_columns,
        "the dropped far column must be reported"
    );
}

/// A sheet whose few cells span a large grid inside the caps is refused, cheaply.
///
/// `A1` and `SR100000` sit inside both caps (column 512, row 100,000), so neither cap drops
/// anything and the span is 100,000 by 512: 51 million cells, which cost 2.7 GB and three
/// seconds through `worksheet_range`. Two cells should cost what two cells cost.
#[test]
fn a_sparse_sheet_costs_what_it_contains() {
    let file = two_cell_workbook("SR100000");
    let started = std::time::Instant::now();
    let result = parse(&file, TabularFormat::Xlsx, &IngestLimits::default());
    let elapsed = started.elapsed();
    match result {
        Err(TabularError::SheetTooSparse {
            cells_present,
            rows_spanned,
            columns_spanned,
            ..
        }) => {
            assert_eq!(cells_present, 2);
            assert_eq!(rows_spanned, 100_000);
            assert_eq!(columns_spanned, 512);
        }
        other => panic!("expected SheetTooSparse, got {}", outcome(&other)),
    }
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "refusing a two-cell sheet took {elapsed:?}; it is expanding the grid first"
    );
}

/// Legacy XLS has no streaming reader, so its grid is capped where calamine builds it.
///
/// `fixtures/far-cell.xls` is 5,632 bytes: `A1`, `A2` and `IV65536`, the last cell BIFF8 can
/// address, written by xlwt 1.3.0. `Xls` expands every sheet when the file is opened, and
/// calamine's own default cap is 100 million cells, so this file used to cost the whole
/// 65,536 by 256 grid (16.7 million cells) before a row of it was read. Opening with
/// [`IngestLimits::max_cells`] passed down refuses it instead.
#[test]
fn an_xls_spanning_the_grid_is_refused_at_open() {
    let file = include_bytes!("../fixtures/far-cell.xls");
    let started = std::time::Instant::now();
    let result = parse(file, TabularFormat::Xls, &IngestLimits::default());
    let elapsed = started.elapsed();
    match result {
        Err(TabularError::WorkbookTooLarge {
            cells_spanned,
            max_cells,
        }) => {
            assert_eq!(cells_spanned, 65_536 * 256);
            assert_eq!(max_cells, IngestLimits::default().max_cells);
        }
        other => panic!("expected WorkbookTooLarge, got {}", outcome(&other)),
    }
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "refusing a three-cell XLS took {elapsed:?}; it is expanding the grid first"
    );
}

/// The same file parses when the cap admits its grid: the cap is the only thing refusing it.
#[test]
fn an_xls_within_the_cap_still_parses() {
    let file = include_bytes!("../fixtures/far-cell.xls");
    let limits = IngestLimits {
        max_cells: 65_536 * 256,
        ..IngestLimits::default()
    };
    let table = parse(file, TabularFormat::Xls, &limits).expect("within the cap it parses");
    assert_eq!(table.columns.first().map(|c| c.name.as_str()), Some("h"));
}

/// A parse result, summarised: a failing test must not print a 16-million-cell table.
fn outcome(result: &Result<TabularTable, TabularError>) -> String {
    match result {
        Ok(table) => format!(
            "Ok: {} row(s) by {} column(s)",
            table.rows.len(),
            table.columns.len()
        ),
        Err(e) => format!("Err: {e}"),
    }
}

/// A workbook from its sheet, shared strings and styles, every entry stored uncompressed so
/// the compression-ratio check stays out of the way of what a test is about.
fn workbook_with(sheet_data: &str, shared_strings: Option<&str>, styles: Option<&str>) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let sheet = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{sheet_data}</sheetData></worksheet>"#
        );
        let mut rels = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>"#,
        );
        if shared_strings.is_some() {
            rels.push_str(r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>"#);
        }
        if styles.is_some() {
            rels.push_str(r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
        }
        rels.push_str("</Relationships>");
        let mut parts: Vec<(&str, String)> = vec![
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_owned(),
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned(),
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned(),
            ),
            ("xl/_rels/workbook.xml.rels", rels),
            ("xl/worksheets/sheet1.xml", sheet),
        ];
        if let Some(sst) = shared_strings {
            parts.push((
                "xl/sharedStrings.xml",
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">{sst}</sst>"#),
            ));
        }
        if let Some(styles) = styles {
            parts.push((
                "xl/styles.xml",
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">{styles}</styleSheet>"#),
            ));
        }
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

/// The shipped limits with the byte budget cut to 8 MiB, so an amplification a test can
/// build quickly is past it.
fn eight_mib() -> IngestLimits {
    IngestLimits {
        max_uncompressed_bytes: 8 << 20,
        ..IngestLimits::default()
    }
}

/// One long shared string referenced by every cell is charged once per cell it fills.
///
/// A cell that names shared string 0 costs about 22 bytes in the file whatever the string's
/// length, and calamine hands back the string itself. Copied into each of 4,000 cells,
/// one 32 KiB string is 131 MB kept from a file of about 200 KB; at the shipped caps the
/// same shape reaches 5 million cells and 164 GB. The text a sheet keeps is now charged
/// against the byte budget as it is read.
#[test]
fn a_shared_string_in_every_cell_is_charged_for_every_copy() {
    let long = "x".repeat(32 << 10);
    let mut sheet = String::new();
    for r in 1..=80 {
        sheet.push_str(&format!("<row r=\"{r}\">"));
        for c in 0..50_u8 {
            let col = if c < 26 {
                char::from(b'A' + c).to_string()
            } else {
                format!("A{}", char::from(b'A' + c - 26))
            };
            sheet.push_str(&format!("<c r=\"{col}{r}\" t=\"s\"><v>0</v></c>"));
        }
        sheet.push_str("</row>");
    }
    let sst = format!("<si><t>{long}</t></si>");
    let file = workbook_with(&sheet, Some(&sst), None);
    assert!(file.len() < 400 << 10, "the file is {} bytes", file.len());

    match parse(&file, TabularFormat::Xlsx, &eight_mib()) {
        Err(TabularError::TextTooLarge { limit, .. }) => assert_eq!(limit, 8 << 20),
        other => panic!("expected TextTooLarge, got {}", outcome(&other)),
    }
}

/// A cell written a thousand times at one address is kept once.
///
/// The streaming reader pushed every occurrence, so a file repeating `A1` held each copy
/// until the sheet ended. Replacing by position keeps one, which is also what the old dense
/// read showed: the last value wins.
#[test]
fn a_cell_repeated_at_one_address_is_kept_once() {
    let long = "y".repeat(32 << 10);
    let mut sheet = String::from("<row r=\"1\">");
    for _ in 0..1_000 {
        sheet.push_str("<c r=\"A1\" t=\"s\"><v>0</v></c>");
    }
    sheet.push_str("</row><row r=\"2\"><c r=\"A2\"><v>1</v></c></row>");
    let sst = format!("<si><t>{long}</t></si>");
    let file = workbook_with(&sheet, Some(&sst), None);

    // 1,000 copies of 32 KiB would be 32 MiB, four times the budget; one copy is not.
    let table = match parse(&file, TabularFormat::Xlsx, &eight_mib()) {
        Ok(table) => table,
        Err(e) => panic!("a repeated cell is one cell; got {e}"),
    };
    assert_eq!(table.columns.len(), 1);
}

/// A style table that copies one long format into every style is refused before opening.
///
/// calamine reads `styles.xml` when the workbook opens and clones each style's number
/// format, font, fill and border into it. 10,000 styles naming one 64 KiB format is 655 MB
/// from a 700 KB file, before a cell is read; 100,000 naming 1 MiB would be 100 GB. Excel
/// itself allows a format code of 255 characters.
#[test]
fn a_style_table_that_multiplies_a_long_format_is_refused_before_opening() {
    let code = "0".repeat(64 << 10);
    let mut styles = format!(
        "<numFmts count=\"1\"><numFmt numFmtId=\"200\" formatCode=\"{code}\"/></numFmts><cellXfs count=\"10000\">"
    );
    for _ in 0..10_000 {
        styles.push_str("<xf numFmtId=\"200\"/>");
    }
    styles.push_str("</cellXfs>");
    let sheet = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    let file = workbook_with(sheet, None, Some(&styles));

    match parse(&file, TabularFormat::Xlsx, &eight_mib()) {
        Err(TabularError::StyleTableTooLarge { styles, .. }) => assert_eq!(styles, 10_000),
        other => panic!("expected StyleTableTooLarge, got {}", outcome(&other)),
    }
}

/// A table that starts at column D starts at its first column, as it did before streaming.
///
/// `worksheet_range` framed a sheet from its first occupied cell. The streaming reader padded
/// every row from column A, so a table at D1 came back with three empty leading columns.
#[test]
fn a_table_that_starts_at_column_d_has_no_empty_leading_columns() {
    let sheet = r#"<row r="1"><c r="D1" t="inlineStr"><is><t>region</t></is></c><c r="E1" t="inlineStr"><is><t>count</t></is></c></row><row r="2"><c r="D2" t="inlineStr"><is><t>Sfax</t></is></c><c r="E2"><v>12</v></c></row>"#;
    let file = workbook_with(sheet, None, None);
    let table = match parse(&file, TabularFormat::Xlsx, &IngestLimits::default()) {
        Ok(table) => table,
        Err(e) => panic!("parses: {e}"),
    };
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["region", "count"]);
}

/// A row written out of order, above the first row seen, is kept in its place.
#[test]
fn a_row_written_out_of_order_is_kept_in_its_place() {
    let sheet = r#"<row r="3"><c r="A3"><v>3</v></c></row><row r="1"><c r="A1" t="inlineStr"><is><t>n</t></is></c></row><row r="2"><c r="A2"><v>2</v></c></row>"#;
    let file = workbook_with(sheet, None, None);
    let table = match parse(&file, TabularFormat::Xlsx, &IngestLimits::default()) {
        Ok(table) => table,
        Err(e) => panic!("parses: {e}"),
    };
    assert_eq!(table.columns.first().map(|c| c.name.as_str()), Some("n"));
    assert_eq!(table.row_count(), 2, "rows 2 and 3 under the header");
}
