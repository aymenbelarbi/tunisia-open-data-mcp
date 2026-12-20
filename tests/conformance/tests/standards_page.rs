//! The standards page stays true (#457).
//!
//! `docs/04-ops-reference/STANDARDS.md` maps each MCP standard or practice the servers meet to
//! the test that proves it. A page like that goes wrong in three ways: a test it names is
//! renamed or moved, a row loses its proof and still reads as proven, or a program starts to
//! declare a capability the page does not list. Each test below catches one.
//!
//! `every_test_a_document_places_in_a_file_is_defined_there` in `documented_counts.rs` checks
//! every `` `test` in `file.rs` `` phrase of every document, this page's included; this file
//! adds the rules that are particular to the page.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

const PAGE: &str = "docs/04-ops-reference/STANDARDS.md";

fn page() -> String {
    std::fs::read_to_string(tn_conformance::root().join(PAGE)).expect("the standards page")
}

/// The rows of the table under `heading`, as cells, header and separator dropped.
fn table(text: &str, heading: &str) -> Vec<Vec<String>> {
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("{PAGE} has no `{heading}` section"));
    let rest = &text[start + heading.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    rest[..end]
        .lines()
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .map(|l| {
            l.trim()
                .trim_matches('|')
                .split(" | ")
                .map(|c| c.trim().to_owned())
                .collect()
        })
        .collect()
}

/// Every `` `ident` in `path.rs` `` pair in `cell`.
fn citations(cell: &str) -> Vec<(String, String)> {
    let spans: Vec<&str> = cell.split('`').skip(1).step_by(2).collect();
    spans
        .windows(2)
        .filter(|pair| {
            pair[1].ends_with(".rs")
                && cell.contains(&format!("`{}` in `{}`", pair[0], pair[1]))
                && pair[0]
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        .map(|pair| (pair[0].to_owned(), pair[1].to_owned()))
        .collect()
}

/// Every row of the proven table names at least one test, by file, and each is defined in the
/// file named. A row with no test belongs in "Not proven or not done".
#[test]
fn every_proven_row_names_a_test_that_exists_in_its_file() {
    let text = page();
    let rows = table(&text, "## Proven");
    assert!(
        rows.len() >= 20,
        "only {} rows read; the parse is broken",
        rows.len()
    );
    let root = tn_conformance::root();
    let mut wrong = Vec::new();
    for row in &rows {
        assert_eq!(row.len(), 4, "a row of four cells: {row:?}");
        let cited = citations(&row[2]);
        if cited.is_empty() {
            wrong.push(format!("`{}` names no test in a file", row[0]));
        }
        for (test, file) in cited {
            let defined = std::fs::read_to_string(root.join(&file))
                .is_ok_and(|src| src.contains(&format!("fn {test}(")));
            if !defined {
                wrong.push(format!("`{}`: `{test}` is not defined in `{file}`", row[0]));
            }
        }
    }
    assert!(wrong.is_empty(), "{PAGE}:\n  {}", wrong.join("\n  "));
}

/// The page covers what the issue asked it to cover; a topic dropped from both tables fails.
#[test]
fn the_page_covers_every_required_topic() {
    let text = page();
    let mut topics: Vec<String> = table(&text, "## Proven")
        .into_iter()
        .chain(table(&text, "## Not proven or not done"))
        .map(|row| row[0].to_lowercase())
        .collect();
    topics.sort();
    for required in [
        "revisions negotiated",
        "revisions refused",
        "lifecycle and capabilities",
        "tool names",
        "tool descriptions",
        "input schemas",
        "annotations",
        "output schemas",
        "error results",
        "cancellation",
        "progress",
        "deadlines",
        "paging",
        "untrusted portal text",
        "read-only",
        "tls",
        "stdio",
        "origin",
        "bearer",
        "rate limit",
        "sessions",
        "logging",
        "mcp bundles",
        "mcp apps",
        "lockfile",
        "audit and deny",
        "sbom",
    ] {
        assert!(
            topics.iter().any(|t| t.contains(required)),
            "{PAGE} has no row about {required:?}"
        );
    }
}

/// Every capability any of the eight programs declares at `initialize` is named in the
/// capability table, and the table names none that no program declares.
#[tokio::test]
async fn the_page_lists_every_declared_capability() {
    let text = page();
    let listed: Vec<String> = table(&text, "## Capabilities declared at `initialize`")
        .into_iter()
        .map(|row| row[0].trim_matches('`').to_owned())
        .collect();
    let mut declared = std::collections::BTreeSet::new();
    for surface in common::all_surfaces().await {
        let value = serde_json::to_value(&surface.info.capabilities).expect("serialises");
        for (name, v) in value.as_object().expect("an object") {
            if !v.is_null() {
                declared.insert(name.clone());
            }
        }
    }
    assert!(
        declared.contains("tools"),
        "no program declares tools: {declared:?}"
    );
    for name in &declared {
        assert!(
            listed.contains(name),
            "a program declares `{name}` and {PAGE} does not list it"
        );
    }
    for name in &listed {
        assert!(
            declared.contains(name),
            "{PAGE} lists `{name}`, which no program declares"
        );
    }
}
