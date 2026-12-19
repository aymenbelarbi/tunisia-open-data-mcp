//! The architecture document lists every place a new CKAN portal touches (#207).
//!
//! `docs/01-program/ARCHITECTURE.md` used to say that everything portal-specific was a
//! value looked up by host or by `PortalId`, "never a branch copied into a server". The
//! code also had a table of tools tied to one portal, a host-to-portal match and four tool
//! modules that name their portal, and the document listed none of them. Its section
//! "Where a new CKAN portal is added" now lists every place, and this guard keeps the list
//! complete in both directions:
//!
//! - every file and every name in the table exists, so a renamed file or symbol fails here;
//! - every source file that names one of the sector portals outside its tests is in the
//!   table, so a new portal-aware module cannot be added without the document saying so.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use tn_conformance::{root, rust_sources};

const DOCUMENT: &str = "docs/01-program/ARCHITECTURE.md";
const HEADING: &str = "### Where a new CKAN portal is added";

/// What marks a file as portal-aware: a sector portal's variant, or its host as a literal.
const MARKS: &[&str] = &[
    "PortalId::Agridata",
    "PortalId::Transport",
    "PortalId::Openculture",
    "\"catalog.agridata.tn\"",
    "\"catalogue-data.transport.tn\"",
    "\"www.openculture.gov.tn\"",
];

/// Modules compiled only for tests: they name portals to drive them, and ship nowhere.
const TEST_ONLY: &[&str] = &["crates/tn-ckan-server/src/partial_answers.rs"];

/// The table rows of the section: the text of the first two cells of each.
fn rows() -> Vec<(String, String)> {
    let doc = std::fs::read_to_string(root().join(DOCUMENT)).expect(DOCUMENT);
    let section = doc
        .split(HEADING)
        .nth(1)
        .unwrap_or_else(|| panic!("{DOCUMENT} has no section `{HEADING}`"));
    let section = section.split("\n## ").next().expect("the section has text");
    section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let mut cells = line.split(" | ");
            let (Some(places), Some(holds), Some(_adds)) =
                (cells.next(), cells.next(), cells.next())
            else {
                panic!("a row of the table has fewer than three cells: {line}");
            };
            (places.trim_start_matches("| ").to_owned(), holds.to_owned())
        })
        .collect()
}

/// The texts between backticks in a table cell.
fn quoted(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// A Rust source without its test module and without comment lines.
fn shipped_code(source: &str) -> String {
    let body = source
        .split("\n#[cfg(test)]\nmod ")
        .next()
        .unwrap_or(source)
        .split("\n#[cfg(test)]\npub(crate) mod ")
        .next()
        .unwrap_or(source);
    body.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_place_in_the_table_exists() {
    let root = root();
    let rows = rows();
    assert!(
        rows.len() >= 12,
        "the table lost rows: {} found",
        rows.len()
    );
    let mut wrong = Vec::new();
    for (places, holds) in &rows {
        let paths = quoted(places);
        assert!(!paths.is_empty(), "a row names no path: {places}");
        let mut texts = Vec::new();
        for path in &paths {
            match std::fs::read_to_string(root.join(path)) {
                Ok(text) => texts.push(text),
                Err(_) => wrong.push(format!("`{path}` does not exist")),
            }
        }
        // A name in the second cell is a symbol only when it looks like one: it must then be
        // defined or used in at least one of the row's files. `PortalProfile::of` is looked
        // up by its last segment, since the file spells it `fn of`.
        for name in quoted(holds) {
            let symbol = name.rsplit("::").next().unwrap_or(name);
            let is_symbol = symbol
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !symbol.is_empty();
            if is_symbol && !texts.iter().any(|text| text.contains(symbol)) {
                wrong.push(format!("`{name}` is not in {}", paths.join(", ")));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{DOCUMENT}, section \"Where a new CKAN portal is added\", names places that are gone:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn every_source_that_names_a_sector_portal_is_in_the_table() {
    let listed: BTreeSet<String> = rows()
        .iter()
        .flat_map(|(places, _)| {
            quoted(places)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let lib = std::fs::read_to_string(root().join("crates/tn-ckan-server/src/lib.rs"))
        .expect("the CKAN server library");
    assert!(
        lib.contains("#[cfg(test)]\nmod partial_answers;"),
        "partial_answers is no longer a test-only module: remove it from TEST_ONLY"
    );

    let root = root();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    rust_sources(&root.join("servers"), &mut files);
    let mut missing = Vec::new();
    for file in files {
        let path = file
            .strip_prefix(&root)
            .expect("a source file is under the root")
            .to_string_lossy()
            .replace('\\', "/");
        if !path.contains("/src/") || TEST_ONLY.contains(&path.as_str()) {
            continue;
        }
        let source = std::fs::read_to_string(&file).expect("a source file is readable");
        let code = shipped_code(&source);
        if MARKS.iter().any(|mark| code.contains(mark)) && !listed.contains(&path) {
            missing.push(path);
        }
    }
    assert!(
        missing.is_empty(),
        "these files name a sector portal outside their tests and are not in the table of \
         {DOCUMENT}, section \"Where a new CKAN portal is added\":\n  {}",
        missing.join("\n  ")
    );
}
