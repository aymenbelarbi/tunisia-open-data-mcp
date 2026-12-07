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
