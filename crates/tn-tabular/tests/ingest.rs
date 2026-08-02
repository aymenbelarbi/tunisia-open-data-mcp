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

use tn_tabular::{Cell, HeaderConfidence, IngestLimits, TabularError, TabularFormat, parse};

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
        let opts: zip::write::FileOptions<'_, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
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
