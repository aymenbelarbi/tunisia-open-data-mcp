//! A sheet read as cells in their places, for a file whose layout is known (#576).
//!
//! [`tn_tabular::parse`] looks for a header and returns a table, which is right for a file
//! nobody has seen. The finance ministry's workbooks are known: a title block, two header rows,
//! rows that alternate a value with its rate of change. Every figure read from them is given
//! with its cell, so the reader has to keep where each cell stood.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;

use tn_tabular::{Cell, IngestLimits, SheetGrid, TabularError, TabularFormat, read_grid};

fn publications() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/publications")
}

fn workbook(name: &str) -> SheetGrid {
    let bytes = std::fs::read(publications().join("finances").join(name)).expect(name);
    read_grid(&bytes, TabularFormat::Xls, &IngestLimits::default(), None).expect(name)
}

#[test]
fn a_cell_is_where_the_workbook_shows_it() {
    let grid = workbook("indicateurs-2026-09-01.xls");
    assert_eq!(grid.sheet_name, "indicateurs");
    assert_eq!(grid.sheet_names, ["indicateurs"]);
    // The deficit, in the budget law of 2025, the result of 2025 and the budget law of 2026.
    // The label keeps the spaces the ministry typed in front of it.
    assert_eq!(
        grid.at("A8"),
        Some(&Cell::Text("   Déficit Budgétaire (*)".into()))
    );
    assert_eq!(grid.at("BK8"), Some(&Cell::Integer(-10_150)));
    // Excel shows -9 249.06. The cell holds what a subtraction left, and that is what is read.
    assert_eq!(grid.at("BL8"), Some(&Cell::Float(-9_249.059_999_999_99)));
    assert_eq!(grid.at("BM8"), Some(&Cell::Integer(-11_365)));
    // Empty inside the sheet, and outside it.
    assert_eq!(grid.at("A9"), Some(&Cell::Null));
    assert_eq!(grid.at("A1"), None);
    assert_eq!(grid.at("BN8"), None);
    assert!(!grid.truncated);
}

#[test]
fn every_number_of_the_six_workbooks_equals_a_second_readers() {
    let expected = std::fs::read_to_string(publications().join("second-reader.tsv")).unwrap();
    let mut numbers = 0;
    let mut files = std::collections::BTreeMap::new();
    for line in expected.lines() {
        let mut fields = line.split('\t');
        let (file, row) = (fields.next().unwrap(), fields.next().unwrap());
        let (grid, seen) = files
            .entry(file)
            .or_insert_with(|| (workbook(file), 0_usize));
        for field in fields {
            let (column, value) = field.split_once('=').unwrap();
            let place = format!("{column}{row}");
            let ours = match grid.at(&place) {
                Some(Cell::Integer(i)) => *i as f64,
                Some(Cell::Float(f)) => *f,
                other => panic!("{file} {place}: {value} read as {other:?}"),
            };
            let theirs: f64 = value.parse().unwrap();
            assert!(
                ours.to_bits() == theirs.to_bits(),
                "{file} {place}: {ours} is not {theirs}"
            );
            *seen += 1;
            numbers += 1;
        }
    }
    assert_eq!(files.len(), 6);
    // And we see no number that the other reader does not.
    for (file, (grid, seen)) in &files {
        let ours = grid
            .rows
            .iter()
            .flatten()
            .filter(|c| matches!(c, Cell::Integer(_) | Cell::Float(_)))
            .count();
        assert_eq!(ours, *seen, "{file}");
    }
    assert!(numbers > 6_000, "only {numbers} numbers compared");
}

#[test]
fn rows_past_the_cap_are_reported() {
    let bytes = std::fs::read(publications().join("finances/depenses-2026-08-04.xls")).unwrap();
    let limits = IngestLimits::default().with_max_rows(5);
    let grid = read_grid(&bytes, TabularFormat::Xls, &limits, None).unwrap();
    assert!(grid.truncated);
    assert_eq!(grid.rows.len(), 5);
}

#[test]
fn a_sheet_that_is_not_there_and_a_file_without_sheets_are_refused() {
    let bytes = std::fs::read(publications().join("finances/depenses-2026-08-04.xls")).unwrap();
    let limits = IngestLimits::default();
    let missing = read_grid(&bytes, TabularFormat::Xls, &limits, Some("2027")).unwrap_err();
    assert!(
        matches!(missing, TabularError::NoSuchSheet { .. }),
        "{missing}"
    );
    let csv = read_grid(b"a,b\n1,2\n", TabularFormat::Csv, &limits, None).unwrap_err();
    assert!(matches!(csv, TabularError::NoSuchSheet { .. }), "{csv}");
}

#[test]
fn columns_are_named_as_a_spreadsheet_names_them() {
    for (index, name) in [
        (0, "A"),
        (25, "Z"),
        (26, "AA"),
        (64, "BM"),
        (701, "ZZ"),
        (702, "AAA"),
    ] {
        assert_eq!(tn_tabular::column_letters(index), name);
    }
}
