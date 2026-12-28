//! The finance ministry's six workbooks, read by the rules of MCP-11 § 3 (#576).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use tn_html_crawl::publications::{Gap, GapReason, Series, SeriesRow, Status, read_series};
use tn_tabular::{Cell, IngestLimits, SheetGrid, TabularFormat, column_letters, read_grid};

const FILES: [&str; 6] = [
    "indicateurs-2026-09-01.xls",
    "recettes-fiscales-2026-07-31.xls",
    "recettes-non-fiscales-2026-07-31.xls",
    "emprunts-2026-07-31.xls",
    "depenses-2026-08-04.xls",
    "service-dette-2026-07-31.xls",
];

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/publications")
}

fn grid(file: &str) -> SheetGrid {
    let bytes = std::fs::read(fixtures().join("finances").join(file)).expect(file);
    read_grid(&bytes, TabularFormat::Xls, &IngestLimits::default(), None).expect(file)
}

fn series(file: &str) -> Series {
    read_series(&grid(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn row(series: &Series, at: usize) -> &SeriesRow {
    series
        .rows
        .iter()
        .find(|row| row.at == at)
        .unwrap_or_else(|| panic!("no row {at}"))
}

fn value(series: &Series, row_at: usize, column_at: &str) -> Option<f64> {
    let column = series
        .columns
        .iter()
        .position(|c| c.at == column_at)
        .unwrap_or_else(|| panic!("no column {column_at}"));
    row(series, row_at).values[column]
}

/// MCP-11 § 5, one call per publication: the 2025 budget law, the 2025 result, the 2026 law.
#[test]
fn the_worked_examples_of_the_specification() {
    for (file, at, label, law, result, next) in [
        (
            FILES[0],
            8,
            "Déficit Budgétaire (*)",
            -10_150.0,
            -9_249.06,
            -11_365.0,
        ),
        (FILES[1], 45, "Total", 45_249.0, 44_749.8, 47_773.0),
        (FILES[2], 28, "Total", 4_979.0, 5_158.3, 4_987.0),
        (FILES[3], 32, "Total", 28_003.0, 25_644.5, 25_864.0),
        (FILES[4], 50, "Total", 53_541.0, 52_494.96, 56_567.0),
        (
            FILES[5],
            12,
            "Service de la Dette Publique",
            24_690.0,
            24_441.5,
            23_057.0,
        ),
    ] {
        let series = series(file);
        assert_eq!(row(&series, at).label, label, "{file}");
        for (column, year, status, expected) in [
            ("BK", 2025, Status::BudgetLaw, law),
            ("BL", 2025, Status::Result, result),
            ("BM", 2026, Status::BudgetLaw, next),
        ] {
            let found = series.columns.iter().find(|c| c.at == column).unwrap();
            assert_eq!(
                (found.year, found.status),
                (year, status),
                "{file} {column}"
            );
            // Within the rounding the specification prints.
            let read = value(&series, at, column).unwrap();
            assert!(
                (read - expected).abs() < 0.05,
                "{file} {column}{at}: {read}"
            );
        }
    }
}

/// Nothing is lost in silence: each number under the header is served, is the row's own number,
/// or is listed as not served. And what is served is what a second program read there.
#[test]
fn every_number_is_served_or_named_as_not_served() {
    let second = std::fs::read_to_string(fixtures().join("second-reader.tsv")).unwrap();
    let (mut served, mut unlabelled) = (0, 0);
    for file in FILES {
        let series = series(file);
        let first_row = series.rows.iter().map(|r| r.at).min().unwrap();
        let columns: Vec<&str> = series.columns.iter().map(|c| c.at.as_str()).collect();
        let mut not_served = BTreeSet::new();
        for line in second.lines().filter(|l| l.starts_with(file)) {
            let mut fields = line.split('\t').skip(1);
            let at: usize = fields.next().unwrap().parse().unwrap();
            for field in fields {
                let (column, number) = field.split_once('=').unwrap();
                // The header above the first row, and the numbering in columns A and B.
                if at < first_row || !columns.contains(&column) {
                    assert!(at < first_row || column == "A", "{file} {column}{at}");
                    continue;
                }
                if series.rows.iter().any(|r| r.at == at) {
                    let ours = value(&series, at, column).unwrap();
                    let theirs: f64 = number.parse().unwrap();
                    assert_eq!(ours.to_bits(), theirs.to_bits(), "{file} {column}{at}");
                    served += 1;
                } else if series.left_out.unlabelled_rows.contains(&at) {
                    unlabelled += 1;
                } else {
                    not_served.insert(format!("{column}{at}"));
                }
            }
        }
        let listed: BTreeSet<String> = series.left_out.cells.iter().cloned().collect();
        assert_eq!(listed, not_served, "{file}");
    }
    assert_eq!((served, unlabelled), (4_318, 1_688));
}

/// The working figures the ministry left in two of its sheets.
#[test]
fn numbers_without_a_label_are_not_figures() {
    assert_eq!(series(FILES[4]).left_out.cells, ["AS49", "AU49"]);
    let non_tax = series(FILES[2]);
    assert_eq!(
        non_tax.left_out.cells.first().map(String::as_str),
        Some("AX30")
    );
    assert!(non_tax.left_out.cells.contains(&"S48".to_owned()));
    assert_eq!(non_tax.left_out.cells.len(), 9);
    for file in [FILES[0], FILES[1], FILES[3], FILES[5]] {
        assert!(series(file).left_out.cells.is_empty(), "{file}");
    }
}

#[test]
fn sixty_three_columns_from_1986_to_the_budget_law_of_2026() {
    for file in FILES {
        let series = series(file);
        assert_eq!(series.columns.len(), 63, "{file}");
        assert_eq!(
            (series.columns[0].at.as_str(), series.columns[0].year),
            ("C", 1986)
        );
        let count = |status| series.columns.iter().filter(|c| c.status == status).count();
        assert_eq!(count(Status::BudgetLaw), 13, "{file}");
        assert_eq!(count(Status::AmendedBudgetLaw), 10, "{file}");
        // One file marks 2012 `Act` and does not say what that means.
        let unexplained: Vec<(&str, u16)> = series
            .columns
            .iter()
            .filter(|c| c.status == Status::NotStated)
            .map(|c| (c.at.as_str(), c.year))
            .collect();
        if file == FILES[0] {
            assert_eq!(unexplained, [("AC", 2012)]);
        } else {
            assert!(unexplained.is_empty(), "{file}");
        }
        // No year and status twice, so a question has one answer.
        let distinct: BTreeSet<_> = series.columns.iter().map(|c| (c.year, c.status)).collect();
        assert_eq!(distinct.len(), 63, "{file}");
    }
}

#[test]
fn units_come_from_the_sheet() {
    for file in [FILES[1], FILES[2], FILES[3], FILES[4], FILES[5]] {
        assert_eq!(series(file).unit.as_deref(), Some("million TND"), "{file}");
    }
    let indicators = series(FILES[0]);
    assert_eq!(indicators.unit, None);
    let units: Vec<(usize, &str, Option<usize>)> = indicators
        .rows
        .iter()
        .map(|r| (r.at, r.unit.as_deref().unwrap(), r.of))
        .collect();
    assert_eq!(
        units,
        [
            (8, "million TND", None),
            (10, "fraction of GDP", Some(8)),
            (12, "fraction of GDP", None),
            (14, "million TND", None),
            (16, "fraction of GDP", Some(14)),
        ]
    );
    assert_eq!(
        value(&indicators, 10, "BL"),
        Some(-0.053_582_328_200_493_53)
    );
}

/// The row under a value has no label. It holds a rate of change, and what it is measured
/// against differs from column to column, so a label of ours would be wrong for some of them.
#[test]
fn a_row_the_file_does_not_name_is_left_out_and_said_so() {
    let spending = series(FILES[4]);
    assert!(spending.rows.iter().all(|row| !row.label.is_empty()));
    assert_eq!(spending.left_out.unlabelled_rows.first(), Some(&13));
    assert!(spending.left_out.unlabelled_rows.contains(&51));

    let debt = grid(FILES[5]);
    let number = |at: &str| debt.at(at).and_then(Cell::as_f64).unwrap();
    let rate = |of: &str, against: &str| number(of) / number(against) - 1.0;
    // Row 25 is the rate of row 24. For the result of 2025 it is against the result of 2024.
    assert!((number("BL25") - rate("BL24", "BJ24")).abs() < 1e-9);
    // For the budget law of 2023 it is against the amended law of 2022, and for the result of
    // 2020 against the plan of 2020.
    assert!((number("BF25") - rate("BF24", "BD24")).abs() < 1e-9);
    assert!((number("AY25") - rate("AY24", "AW24")).abs() < 1e-9);
}

/// A share says which row it is a share of.
#[test]
fn a_share_names_the_row_above_it() {
    let debt = series(FILES[5]);
    let share = row(&debt, 44);
    assert_eq!(share.label, "En %");
    assert_eq!(
        (share.unit.as_deref(), share.of),
        (Some("fraction"), Some(43))
    );
    // The sheet's own arithmetic: domestic debt over the total, in every column.
    for (index, column) in debt.columns.iter().enumerate() {
        let at = |place| row(&debt, place).values[index];
        if let (Some(part), Some(total), Some(share)) = (at(43), at(39), at(44)) {
            assert!((part / total - share).abs() < 1e-4, "{}", column.at);
        }
    }
}

#[test]
fn headings_and_notes_are_kept() {
    let borrowing = series(FILES[3]);
    let heading = row(&borrowing, 7);
    assert_eq!(heading.label, "Dont :");
    assert!(heading.values.is_empty());
    assert_eq!(row(&borrowing, 8).number.as_deref(), Some("1.1"));

    let notes = &borrowing.notes;
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].mark, "(1)");
    assert!(
        notes[0]
            .text
            .starts_with("Y compris le prêt de la Banque Mondiale 827 MD")
    );
    // The mark stands under the figure it is about.
    assert_eq!(notes[0].cells, ["AE22"]);
    assert_eq!(notes[1].cells, ["AK22"]);

    let non_tax = series(FILES[2]);
    let marks: Vec<&str> = non_tax.notes.iter().map(|n| n.mark.as_str()).collect();
    assert_eq!(marks, ["(*)", "(**)"]);
    assert!(
        series(FILES[0]).notes[0]
            .text
            .starts_with("Déficit selon les normes")
    );
}

/// Next year's budget law adds a column. It is read with no change here.
#[test]
fn a_new_year_is_read_and_an_unknown_header_is_refused() {
    let mut next = grid(FILES[4]);
    let (top, second) = (8 - next.first_row, 9 - next.first_row);
    for (index, cells) in next.rows.iter_mut().enumerate() {
        cells.push(match index {
            i if i == top => Cell::Text("LF".into()),
            i if i == second => Cell::Text("2027".into()),
            _ => Cell::Float(1.5),
        });
    }
    // The pushed column fills every row, so blank rows gain a number no label explains.
    let read = read_series(&next).unwrap();
    let last = read.columns.last().unwrap();
    assert_eq!(
        (last.at.as_str(), last.year, last.status),
        ("BN", 2027, Status::BudgetLaw)
    );
    assert_eq!(value(&read, 50, "BN"), Some(1.5));

    for (first, below, why) in [
        ("Projet", "2027", "a status nobody has seen"),
        ("LF", "", "a budget law without its year"),
        ("LF", "2026", "a year and status twice"),
        ("LF", "1999", "a year out of order"),
        ("", "", "figures under no header"),
    ] {
        let mut odd = next.clone();
        for (index, text) in [(top, first), (second, below)] {
            *odd.rows[index].last_mut().unwrap() = if text.is_empty() {
                Cell::Null
            } else {
                Cell::Text(text.into())
            };
        }
        let refused = read_series(&odd).expect_err(why);
        assert!(refused.at.starts_with("BN"), "{why}: {refused}");
    }
}

#[test]
fn a_sheet_without_years_or_without_a_unit_is_refused() {
    let mut no_years = grid(FILES[4]);
    no_years.rows.truncate(1);
    assert!(
        read_series(&no_years)
            .unwrap_err()
            .what
            .contains("no header")
    );

    let mut no_unit = grid(FILES[4]);
    for cell in no_unit.rows.iter_mut().flatten() {
        if matches!(cell, Cell::Text(t) if t.trim() == "En MD") {
            *cell = Cell::Null;
        }
    }
    assert!(read_series(&no_unit).unwrap_err().what.contains("unit"));
}

#[test]
fn the_letters_of_a_column_are_a_spreadsheets() {
    assert_eq!(column_letters(63), "BL");
}

/// No recorded workbook has such a cell today. The bulletins do, and a year is added by hand.
#[test]
fn a_cell_that_is_not_a_number_is_a_gap_and_not_a_zero() {
    let mut odd = grid(FILES[4]);
    let total = 49 - odd.first_row;
    let first = odd.first_column;
    odd.rows[total][62 - first] = Cell::Text("#ERROR:Div0".into());
    odd.rows[total][63 - first] = Cell::Text("n.d.".into());
    odd.rows[total][64 - first] = Cell::Text("14 390,5".into());
    odd.rows[total][61 - first] = Cell::Null;
    let read = read_series(&odd).unwrap();
    assert_eq!(value(&read, 50, "BJ"), None);
    assert_eq!(value(&read, 50, "BK"), None);
    assert_eq!(value(&read, 50, "BL"), None);
    // A number typed as text, in the French way.
    assert_eq!(value(&read, 50, "BM"), Some(14_390.5));
    let gap = |at: &str, reason| Gap {
        at: at.to_owned(),
        reason,
    };
    assert_eq!(
        read.gaps,
        [
            gap("BK50", GapReason::SourceError),
            gap("BL50", GapReason::Unreadable),
        ]
    );
}

/// #572: a file cut short, or with bytes changed on the way, is an error or a table. It never
/// stops the program. `fuzz/fuzz_targets/finances_workbook.rs` looks further.
#[test]
fn a_damaged_workbook_is_an_error_or_a_table() {
    let (mut read, mut refused) = (0, 0);
    for file in FILES {
        let whole = std::fs::read(fixtures().join("finances").join(file)).expect(file);
        let step = whole.len() / 24;
        for n in 0..24 {
            let cut = whole[..n * step].to_vec();
            let mut changed = whole.clone();
            for byte in changed.iter_mut().skip(n * step).take(16) {
                *byte = !*byte;
            }
            for bytes in [cut, changed] {
                match read_grid(&bytes, TabularFormat::Xls, &IngestLimits::default(), None)
                    .map(|grid| read_series(&grid).is_ok())
                {
                    Ok(true) => read += 1,
                    _ => refused += 1,
                }
            }
        }
    }
    assert_eq!(read + refused, 6 * 24 * 2);
    assert!(refused > 100, "{refused} of 288 were refused");
}
