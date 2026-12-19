//! The failure-semantics policy in `COMPATIBILITY.md` stays tied to the code (#156).
//!
//! Two guards. The section names the test behind each of its claims, so a test it names
//! must exist; and no document or source file may claim a fallback between portals, which
//! no code path performs: an error only suggests a portal for the caller to try.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tn_conformance::{collapse_whitespace, markdown_sources, root, rust_sources};

/// Sentences that promise the server answers from another portal.
const FALSE_CLAIMS: [&str; 5] = [
    "answer from a sibling",
    "answers from a sibling",
    "portal fallback",
    "fall back between",
    "fall back to another portal",
];

/// Places that quote the claims on purpose: the audit and the decision records say what
/// was wrong, the reconnaissance notes are dated history.
const QUOTING: [&str; 3] = [
    "docs/05-architecture/audit-2026-12/",
    "docs/05-architecture/decisions/",
    "docs/07-reference/",
];

fn strip_comment(line: &str) -> &str {
    let line = line.trim_start();
    for prefix in ["//!", "///", "//"] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest;
        }
    }
    line
}

#[test]
fn nothing_claims_an_automatic_fallback_between_portals() {
    let root = root();
    let mut files = Vec::new();
    markdown_sources(&root.join("docs"), &mut files);
    files.push(root.join("README.md"));
    // The release-notes preambles are published on every release page, and the examples are
    // what a new user copies: both said it until 2026-12-19, outside what this test read.
    markdown_sources(&root.join(".github"), &mut files);
    markdown_sources(&root.join("examples"), &mut files);
    rust_sources(&root.join("servers"), &mut files);
    rust_sources(&root.join("crates"), &mut files);
    let mut found = Vec::new();
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .expect("under the root")
            .to_string_lossy()
            .replace('\\', "/");
        if QUOTING.iter().any(|q| relative.starts_with(q)) {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().map(strip_comment).collect();
        let flat = collapse_whitespace(&lines.join(" ")).to_lowercase();
        for claim in FALSE_CLAIMS {
            if flat.contains(claim) {
                found.push(format!("{relative}: \"{claim}\""));
            }
        }
    }
    assert!(
        found.is_empty(),
        "no code path re-runs a call on another portal; see COMPATIBILITY.md \
         `Failure semantics`. Offending: {found:#?}"
    );
}

/// The text of the `## Failure semantics` section.
fn section() -> String {
    let text = fs::read_to_string(root().join("docs/01-program/COMPATIBILITY.md"))
        .expect("COMPATIBILITY.md is readable");
    let start = text
        .find("\n## Failure semantics")
        .expect("COMPATIBILITY.md has a Failure semantics section");
    let rest = &text[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    rest[..end].to_owned()
}

fn function_names(dir: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    rust_sources(dir, &mut files);
    let mut names = BTreeSet::new();
    for file in files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for word in text.split_whitespace().collect::<Vec<_>>().windows(2) {
            if word[0] == "fn" {
                let name: String = word[1]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                names.insert(name);
            }
        }
    }
    names
}

#[test]
fn every_test_the_failure_section_names_exists() {
    let section = section();
    let mut functions = function_names(&root().join("crates"));
    functions.extend(function_names(&root().join("tests")));
    let mut cited = BTreeSet::new();
    for piece in section.split('`').skip(1).step_by(2) {
        // A test name is a sentence in snake case; tool names, error kinds and fields
        // have at most three words.
        if piece.matches('_').count() >= 4
            && piece.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        {
            cited.insert(piece.to_owned());
        }
    }
    assert!(
        cited.len() >= 15,
        "the section should cite its tests: {cited:?}"
    );
    let missing: Vec<_> = cited.iter().filter(|n| !functions.contains(*n)).collect();
    assert!(
        missing.is_empty(),
        "named tests that do not exist: {missing:?}"
    );
}

#[test]
fn the_section_states_the_cases_the_policy_has_to_name() {
    let section = section().split_whitespace().collect::<Vec<_>>().join(" ");
    for needle in [
        "**Retry.**",
        "**Stale cache.**",
        "**Partial result.**",
        "**Failure.**",
        "**No automatic fallback between portals.**",
        "Partial or fail, tool by tool",
    ] {
        assert!(section.contains(needle), "missing {needle}");
    }
}
