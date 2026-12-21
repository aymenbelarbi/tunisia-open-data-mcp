//! The value-state page names a recorded fixture for each state a source family shows, or
//! says `not observed` (#358, ADR-0002 item 8).
//!
//! `docs/07-reference/value-states.md` has one row per source family and one column per
//! state. A cell is either `not observed` or a fixture path and the text in it that shows the
//! state. This opens each fixture and finds the text, refuses a hand-built fixture as
//! evidence, requires every family to have a cell for every state, and checks that the
//! classifier in `tn_mcp_common::value_state` agrees with what the page says the code emits:
//! the two states no source documents are never produced.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::fs;

use tn_conformance::root;
use tn_mcp_common::value_state::{ValueState, classify_json, classify_table_cell, classify_text};

const PAGE: &str = "docs/07-reference/value-states.md";
const SECTION: &str = "## Observation by family";
const FAMILIES: [&str; 6] = [
    "CKAN DataStore rows",
    "Spreadsheet and CSV cells",
    "Climate readings",
    "INS statistical series",
    "Interior ministry pages",
    "Environment ministry pages",
];

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_owned())
        .collect()
}

/// `(family, per-state cell)` for each row of the observation table.
fn rows() -> Vec<(String, Vec<String>)> {
    let page = fs::read_to_string(root().join(PAGE)).expect("the page is readable");
    let body = page.split(SECTION).nth(1).expect("the section exists");
    let table: Vec<&str> = body
        .lines()
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .collect();
    let header = cells(table[0]);
    let expected: Vec<&str> = std::iter::once("Family")
        .chain(ValueState::ALL.iter().map(|s| s.as_str()))
        .collect();
    let given: Vec<&str> = header
        .iter()
        .map(String::as_str)
        .map(|h| h.trim_matches('`'))
        .collect();
    assert_eq!(
        given, expected,
        "the columns are the five states, in the ADR's order"
    );
    table[2..]
        .iter()
        .map(|line| {
            let mut c = cells(line);
            let family = c.remove(0);
            (family, c)
        })
        .collect()
}

/// Whether some cell of the named column of a recorded spreadsheet or delimited file is in
/// `state`, read the way the tools return it (a blank cell is `empty`). The name is compared
/// trimmed, because a recorded header has a trailing space the page cannot show.
fn column_has_state(path: &str, column: &str, state: ValueState) -> bool {
    use tn_tabular::{IngestLimits, TabularFormat, parse};
    let format = match path.rsplit('.').next() {
        Some("xlsx") => TabularFormat::Xlsx,
        Some("csv") => TabularFormat::Csv,
        Some("tsv") => TabularFormat::Tsv,
        other => {
            panic!("{path}: a column is read from a workbook or a delimited file, not {other:?}")
        }
    };
    let bytes = fs::read(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let table =
        parse(&bytes, format, &IngestLimits::default()).unwrap_or_else(|e| panic!("{path}: {e:?}"));
    let index = table
        .columns
        .iter()
        .position(|c| c.name.trim() == column)
        .unwrap_or_else(|| panic!("{path}: no column `{column}`"));
    table.rows.iter().any(|row| {
        let value = serde_json::to_value(&row[index]).unwrap();
        classify_table_cell(&value) == Some(state)
    })
}

#[test]
fn every_family_has_a_cell_for_every_state() {
    let rows = rows();
    let names: Vec<&str> = rows.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(names, FAMILIES, "the families the page covers");
    for (family, states) in &rows {
        assert_eq!(states.len(), 5, "{family}: one cell per state");
    }
}

#[test]
fn every_claimed_observation_is_in_its_fixture() {
    let mut observed = 0;
    for (family, states) in rows() {
        for (state, cell) in ValueState::ALL.iter().zip(&states) {
            if cell == "not observed" {
                continue;
            }
            let (path, needle) = cell.split_once(" :: ").unwrap_or_else(|| {
                panic!(
                    "{family}/{}: `{cell}` is neither `not observed` nor `path :: text`",
                    state.as_str()
                )
            });
            let path = path.trim().trim_matches('`');
            let needle = needle.trim().trim_matches('`');
            if let Some(column) = needle.strip_prefix("column ") {
                let column = column.trim().trim_matches('`');
                assert!(
                    !path.contains("handbuilt")
                        && !path.contains("synthetique")
                        && !path.starts_with("fixtures/offline/"),
                    "{family}/{}: {path} is not a recording",
                    state.as_str()
                );
                assert!(
                    column_has_state(path, column, *state),
                    "{family}/{}: no cell of column `{column}` in {path} is in that state",
                    state.as_str()
                );
                observed += 1;
                continue;
            }
            assert!(
                !path.contains("handbuilt")
                    && !path.contains("synthetique")
                    && !path.starts_with("fixtures/offline/"),
                "{family}/{}: {path} is not a recording",
                state.as_str()
            );
            let text = fs::read_to_string(root().join(path))
                .unwrap_or_else(|e| panic!("{family}/{}: {path}: {e}", state.as_str()));
            assert!(
                text.contains(needle),
                "{family}/{}: {path} does not contain `{needle}`",
                state.as_str()
            );
            observed += 1;
        }
    }
    assert!(
        observed >= 1,
        "the page claims the observations it should: {observed}"
    );
}

#[test]
fn no_family_claims_a_state_no_source_documents() {
    for (family, states) in rows() {
        for index in [2, 3] {
            assert_eq!(
                states[index],
                "not observed",
                "{family}: `{}` needs a source that documents the marker",
                ValueState::ALL[index].as_str()
            );
        }
    }
}

#[test]
fn the_classifier_agrees_with_the_page() {
    use serde_json::json;
    assert_eq!(classify_json(&json!(null)), Some(ValueState::Missing));
    assert_eq!(classify_text(""), Some(ValueState::Empty));
    for marker in ["n/a", "N/A", "null", "-"] {
        assert_eq!(classify_text(marker), Some(ValueState::Unknown), "{marker}");
    }
    for text in [
        "",
        "n/a",
        "N/A",
        "null",
        "-",
        "suppressed",
        "s",
        "x",
        "*",
        "confidentiel",
    ] {
        assert!(
            !matches!(
                classify_text(text),
                Some(ValueState::NotApplicable | ValueState::Suppressed)
            ),
            "{text}"
        );
    }
    let page = fs::read_to_string(root().join(PAGE)).unwrap();
    for state in ValueState::ALL {
        assert!(
            page.contains(&format!("`{}`", state.as_str())),
            "{}",
            state.as_str()
        );
    }
}
