//! The contributor guide's section on tools stays, and stays true (#192).
//!
//! `CONTRIBUTING.md` lists every file a new or renamed tool touches and the test
//! that fails when one is missed, then the rules for wording a tool, each marked
//! as held by a test or by convention. A list like that drifts in two ways: the
//! section is edited away, or a test it names is renamed and the list goes on
//! naming a test that does not exist. `documented_counts.rs` checks named tests
//! in `README.md` and `docs/`; it does not read `CONTRIBUTING.md`. This does.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

const HEADING: &str = "## Adding or renaming a tool";
const ANCHOR: &str = "CONTRIBUTING.md#adding-or-renaming-a-tool";

/// The section, from its heading to the next heading of the same level.
fn section() -> String {
    let guide = std::fs::read_to_string(root().join("CONTRIBUTING.md")).expect("CONTRIBUTING.md");
    let start = guide
        .lines()
        .position(|line| line == HEADING)
        .unwrap_or_else(|| {
            panic!(
                "CONTRIBUTING.md has no `{HEADING}` heading. The pull request template links \
                 to it, and it is the one place that lists what a tool change touches (#192)."
            )
        });
    guide
        .lines()
        .skip(start + 1)
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `` `a_test` in `a/file.rs` `` pair of the section.
fn named_tests(section: &str) -> Vec<(String, String)> {
    let spans: Vec<&str> = section.split('`').collect();
    // Odd positions are the text inside backticks; the text between two spans is even.
    let mut pairs = Vec::new();
    for at in (1..spans.len().saturating_sub(2)).step_by(2) {
        let (Some(test), Some(glue), Some(file)) =
            (spans.get(at), spans.get(at + 1), spans.get(at + 2))
        else {
            continue;
        };
        let is_test_name = !test.is_empty()
            && test
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if is_test_name && *glue == " in " && file.ends_with(".rs") {
            pairs.push(((*test).to_owned(), (*file).to_owned()));
        }
    }
    pairs
}

#[test]
fn the_section_has_both_tables() {
    let section = section();
    for part in [
        "### What a tool change touches",
        "### Rules for names, descriptions and arguments",
    ] {
        assert!(
            section.lines().any(|line| line == part),
            "the section `{HEADING}` of CONTRIBUTING.md lost its part `{part}`"
        );
    }
    for mark in ["**test:**", "**convention**"] {
        assert!(
            section.contains(mark),
            "the rules table no longer marks which rules are held by a test and which by \
             convention: `{mark}` is gone"
        );
    }
}

#[test]
fn every_test_the_section_names_is_defined_where_it_says() {
    let pairs = named_tests(&section());
    assert!(
        pairs.len() >= 20,
        "found {} named tests in the section — the scan is broken, or the tables were cut. A \
         guard that reads nothing passes whatever the section says.",
        pairs.len()
    );
    let mut missing = Vec::new();
    for (test, file) in pairs {
        let defined = std::fs::read_to_string(root().join(&file))
            .is_ok_and(|source| source.contains(&format!("fn {test}(")));
        if !defined {
            missing.push(format!("`{test}` in `{file}`"));
        }
    }
    assert!(
        missing.is_empty(),
        "CONTRIBUTING.md names these tests as the guard of a rule or a file, and they are not \
         defined where it says:\n  {}",
        missing.join("\n  ")
    );
}

#[test]
fn every_golden_file_the_section_names_exists() {
    let section = section();
    let mut checked = 0;
    for span in section.split('`').skip(1).step_by(2) {
        if !span.starts_with("tests/conformance/golden/") {
            continue;
        }
        checked += 1;
        assert!(
            root().join(span).exists(),
            "CONTRIBUTING.md sends a contributor to `{span}`, which does not exist"
        );
    }
    assert!(
        checked >= 5,
        "only {checked} golden paths found in the section"
    );
}

#[test]
fn the_pull_request_template_links_to_the_section() {
    let template = std::fs::read_to_string(root().join(".github/pull_request_template.md"))
        .expect("the pull request template");
    assert!(
        template.contains(ANCHOR),
        "the pull request template no longer links to `{ANCHOR}`"
    );
}

/// The scan must find a pair, and must not find one where the file is not Rust.
#[test]
fn the_scan_reads_the_form_the_tables_use() {
    let found = named_tests("| a | `a_test` in `tests/x.rs` | and `not_this` in `README.md` |");
    assert_eq!(found, vec![("a_test".to_owned(), "tests/x.rs".to_owned())]);
}
