//! What the documents say about licences is what the recorded fixtures show (issue #182).
//!
//! The README once said the data was "most commonly Licence Ouverte"; no fixture supports
//! it. The table of what each source states is in `reuse-conditions-register.md`, and the
//! README's `## Licence` leads to it. Every licence value the table names must appear in a
//! recorded fixture, every served source must have a row with its terms link, and neither
//! page may generalise a licence. The test reads files only. It states nothing about what
//! any licence permits.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use tn_conformance::root;

/// The text of a page from `heading` to the next heading of its level.
fn section(page: &str, heading: &str) -> String {
    let text = std::fs::read_to_string(root().join(page)).expect("the page");
    let (_, rest) = text
        .split_once(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("{page} has no `{heading}`"));
    rest.split("\n## ").next().unwrap_or(rest).to_owned()
}

/// The table of what each source states.
fn stated() -> String {
    section(
        "docs/07-reference/reuse-conditions-register.md",
        "## What each source states",
    )
}

/// The section of the README that sends a reader to that table.
fn readme() -> String {
    section("README.md", "## Licence")
}

/// Every fixture file's text, with non-ASCII characters also kept in `\uXXXX` form (the
/// JSON fixtures escape them).
fn fixture_text() -> String {
    fn walk(dir: &Path, out: &mut String) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                out.push_str(&text);
                out.push('\n');
                for c in text.chars().filter(|c| !c.is_ascii()) {
                    out.push_str(&format!("\\u{:04x}", c as u32));
                }
            }
        }
    }
    let root = root();
    let mut out = String::new();
    walk(&root.join("fixtures"), &mut out);
    walk(&root.join("crates/tn-html-crawl/fixtures"), &mut out);
    out
}

/// Escape non-ASCII characters the way the JSON fixtures do.
fn json_escaped(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                format!("\\u{:04x}", c as u32)
            }
        })
        .collect()
}

#[test]
fn neither_page_generalises_a_licence() {
    for section in [stated(), readme()] {
        for phrase in ["most commonly", "licence ouverte", "open licence"] {
            assert!(
                !section.to_lowercase().contains(phrase),
                "a page says `{phrase}`; no recorded fixture supports a general licence"
            );
        }
    }
}

#[test]
fn every_licence_value_the_table_names_is_in_a_fixture() {
    let section = stated();
    let fixtures = fixture_text();
    let mut named = 0;
    for token in section.split('`').skip(1).step_by(2) {
        if token.starts_with("other-") || token.starts_with("licence-") {
            named += 1;
            assert!(
                fixtures.contains(token) || fixtures.contains(&json_escaped(token)),
                "the table names licence value `{token}`, which no recorded fixture contains"
            );
        }
    }
    assert!(
        named >= 3,
        "the table names too few licence values: {named}"
    );
    for phrase in [
        "Creative Commons Attribution 3.0 non transposé",
        "sauf mention contraire",
        "Tous droits réservés",
    ] {
        if section.contains(phrase) {
            let lower = fixtures.to_lowercase();
            assert!(
                lower.contains(&phrase.to_lowercase())
                    || lower.contains(&json_escaped(&phrase.to_lowercase())),
                "the table quotes `{phrase}`, which no recorded fixture contains"
            );
        }
    }
}

#[test]
fn every_source_has_a_row_with_its_terms_link_and_an_unreviewed_note() {
    let section = stated();
    let register = tn_mcp_common::terms::register();
    for entry in register.entries.iter().filter(|e| e.kind == "source") {
        let row = section
            .lines()
            .find(|l| l.starts_with(&format!("| `{}`", entry.id)))
            .unwrap_or_else(|| panic!("no row for source `{}`", entry.id));
        if let Some(url) = &entry.terms_page_url {
            assert!(
                row.contains(url),
                "row `{}` lacks its terms link {url}",
                entry.id
            );
        }
        if let Some(id) = &entry.licence_id {
            assert!(row.contains(id), "row `{}` lacks licence id {id}", entry.id);
        }
    }
    assert!(
        section.contains("not legal advice"),
        "the page must say that the table is not legal advice"
    );
}

#[test]
fn the_readme_leads_to_the_table_and_gives_no_advice() {
    let section = readme();
    let table = "docs/07-reference/reuse-conditions-register.md#what-each-source-states";
    for needed in [table, "not legal advice", "LICENSE", "DATA-NOTICES.txt"] {
        assert!(
            section.contains(needed),
            "`## Licence` in README.md lost {needed}"
        );
    }
}
