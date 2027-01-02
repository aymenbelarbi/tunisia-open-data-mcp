//! The data-quality page has a row for everything the geography tools answer from (#763).
//!
//! A layer that is added without a word on how far it can be trusted fails here, and so does a
//! row whose layer is gone, or whose date is not the one the table of sources states.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

const PAGE: &str = "docs/07-reference/GEO-DATA-QUALITY.md";

fn read(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join(path)).expect(path)
}

/// The names in the first cell of each row of the section `heading`, with the whole row. A name
/// with two rows fails.
fn rows(page: &str, heading: &str) -> BTreeMap<String, String> {
    let section = page
        .split("\n## ")
        .find(|section| section.starts_with(heading))
        .unwrap_or_else(|| panic!("{PAGE} has no section `{heading}`"));
    let mut rows = BTreeMap::new();
    for row in section.lines().filter(|line| line.starts_with("| `")) {
        let first = row.split('|').nth(1).expect("a first cell");
        for name in first.split('`').skip(1).step_by(2) {
            let twice = rows.insert(name.to_owned(), row.to_owned());
            assert!(twice.is_none(), "{PAGE}: `{name}` has two rows");
        }
    }
    rows
}

/// The layers of a resource table: each id with its source.
fn layers(path: &str) -> BTreeMap<String, String> {
    let mut layers = BTreeMap::new();
    let mut id = None;
    for line in read(path).lines() {
        if let Some(value) = line.strip_prefix("id = ") {
            id = Some(value.trim_matches('"').to_owned());
        } else if let Some(value) = line.strip_prefix("source = ")
            && let Some(id) = id.take()
        {
            layers.insert(id, value.trim_matches('"').to_owned());
        }
    }
    layers
}

/// The first day of an edition, or its first year where no day is stated.
fn first_date(edition: &str) -> Option<&str> {
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let word = |word: &'static str| move |c: char| !c.is_ascii_digit() && !word.contains(c);
    let day = edition
        .split(word("-"))
        .find(|w| w.len() == 10 && w.split('-').all(digits));
    day.or_else(|| {
        edition
            .split(word(""))
            .find(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")))
    })
}

fn compare(heading: &str, table: &str) {
    let page = read(PAGE);
    let rows = rows(&page, heading);
    let layers = layers(table);
    assert!(layers.len() > 10, "{table} was not read: {layers:?}");
    let missing: Vec<_> = layers.keys().filter(|id| !rows.contains_key(*id)).collect();
    let gone: Vec<_> = rows.keys().filter(|id| !layers.contains_key(*id)).collect();
    assert!(
        missing.is_empty() && gone.is_empty(),
        "{PAGE}, section `{heading}`: no row for {missing:?}; no such layer: {gone:?}"
    );
    for (id, source) in &layers {
        let source = tn_geo::catalog::source(source).expect("a source of the table");
        let Some(date) = first_date(&source.edition) else {
            continue;
        };
        assert!(
            rows[id].contains(date),
            "{PAGE}: the row of `{id}` does not say {date}, the date of its source"
        );
    }
}

#[test]
fn every_layer_of_places_has_a_row_with_its_date() {
    compare(
        "Layers of places",
        "crates/tn-geo-server/resources/features.toml",
    );
}

#[test]
fn every_grid_has_a_row_with_its_date() {
    compare("Grids", "crates/tn-geo-server/resources/grids.toml");
}

/// The tables in the program: the ones an answer is read from, and not those that only explain
/// how they were made.
#[test]
fn every_recorded_table_has_a_row() {
    let page = read(PAGE);
    let rows = rows(&page, "Recorded tables");
    let mut files: Vec<String> = Vec::new();
    for folder in ["crates/tn-geo/data", "crates/tn-geo-server/recorded"] {
        for entry in std::fs::read_dir(tn_conformance::root().join(folder)).expect(folder) {
            let name = entry.expect("an entry").file_name();
            let name = name.to_str().expect("UTF-8").to_owned();
            if name.ends_with(".tsv") {
                files.push(name);
            }
        }
    }
    const EXPLAIN: [&str; 3] = [
        "boundary-differences.tsv",
        "boundary-names.tsv",
        "divisions-notes.tsv",
    ];
    files.retain(|name| !EXPLAIN.contains(&name.as_str()));
    files.sort();
    assert_eq!(files, rows.keys().cloned().collect::<Vec<_>>());
}

#[test]
fn a_date_is_found_in_every_form_an_edition_has() {
    for (edition, date) in [
        ("file of 2024-11-04", Some("2024-11-04")),
        ("version 1.5, March 1984 to 2024", Some("1984")),
        ("release 2025A, version 1", Some("2025")),
        ("version 1-0-0, a file a month", None),
        ("as the service answers on the day", None),
    ] {
        assert_eq!(first_date(edition), date, "{edition}");
    }
}
