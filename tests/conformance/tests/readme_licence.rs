//! The README licence section names only licences the recorded fixtures show (issue #182).
//!
//! The section once said the data was "most commonly Licence Ouverte"; no fixture supports
//! it. This keeps the section tied to what is recorded: every licence value it names must
//! appear in a recorded fixture, every served source must have a row with its terms link,
//! and the phrase that generalised a licence must not come back. The test reads files only.
//! It states nothing about what any licence permits.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use tn_conformance::root;

/// The text of the README's `## Licence` section.
fn licence_section() -> String {
    let readme = std::fs::read_to_string(root().join("README.md")).expect("README.md");
    let start = readme
        .find("\n## Licence")
        .expect("README has a Licence section")
        + 1;
    let rest = &readme[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    rest[..end].to_owned()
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
fn the_section_does_not_generalise_a_licence() {
    let section = licence_section().to_lowercase();
    for phrase in ["most commonly", "licence ouverte", "open licence"] {
        assert!(
            !section.contains(phrase),
            "the Licence section says `{phrase}`; no recorded fixture supports a general licence"
        );
    }
}

#[test]
fn every_licence_value_the_section_names_is_in_a_fixture() {
    let section = licence_section();
    let fixtures = fixture_text();
    let mut named = 0;
    for token in section.split('`').skip(1).step_by(2) {
        if token.starts_with("other-") || token.starts_with("licence-") {
            named += 1;
            assert!(
                fixtures.contains(token) || fixtures.contains(&json_escaped(token)),
                "the README names licence value `{token}`, which no recorded fixture contains"
            );
        }
    }
    assert!(
        named >= 3,
        "the section names too few licence values: {named}"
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
                "the README quotes `{phrase}`, which no recorded fixture contains"
            );
        }
    }
}

#[test]
fn every_source_has_a_row_with_its_terms_link_and_an_unreviewed_note() {
    let section = licence_section();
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
        section.contains("not legal advice") && section.contains("reuse-conditions-register.md"),
        "the section must say it is not legal advice and link the register"
    );
}
