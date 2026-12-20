//! A client is called "Tested." only where a dated run is recorded.
//!
//! The client table in `docs/01-program/COMPATIBILITY.md` carried two "Tested." cells that
//! linked to example folders and nothing else: no version, no operating system, no date, no
//! server revision. `CONTRIBUTING.md` says a thing is described as verified only with a probe
//! behind it. These tests make the table keep to that: a "Tested." row must link to a
//! section of `docs/07-reference/CLIENT-VERIFICATION.md`, and that section must hold a dated
//! row. The checker is exercised on text that breaks the rule, so a guard that stopped
//! looking would fail here rather than pass quietly.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_conformance::root;

const LOG: &str = "docs/07-reference/CLIENT-VERIFICATION.md";
const MATRIX: &str = "docs/01-program/COMPATIBILITY.md";

/// The dated data rows of the log section whose heading is `### <name>`.
fn dated_rows<'a>(log: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let heading = format!("### {name}");
    let mut lines = log.lines();
    lines.find(|line| line.trim_end() == heading)?;
    let mut rows = Vec::new();
    for line in lines {
        if line.starts_with('#') {
            break;
        }
        let first = line.strip_prefix('|').and_then(|l| l.split('|').next());
        if first.is_some_and(|f| is_date(f.trim())) {
            rows.push(line);
        }
    }
    Some(rows)
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Every problem with the "Tested." cells of `matrix`, given `log`.
fn problems(matrix: &str, log: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (n, line) in matrix.lines().enumerate() {
        if !line.starts_with('|') || !line.contains("Tested.") {
            continue;
        }
        let anchor = line.split("CLIENT-VERIFICATION.md#").nth(1).map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect::<String>()
        });
        let Some(anchor) = anchor.filter(|a| !a.is_empty()) else {
            found.push(format!(
                "line {}: \"Tested.\" without a link into the log",
                n + 1
            ));
            continue;
        };
        match dated_rows(log, &anchor) {
            None => found.push(format!("line {}: the log has no section `{anchor}`", n + 1)),
            Some(rows) if rows.is_empty() => {
                found.push(format!(
                    "line {}: section `{anchor}` has no dated row",
                    n + 1
                ));
            }
            Some(_) => {}
        }
    }
    found
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn every_tested_cell_links_to_a_dated_row() {
    let found = problems(&read(MATRIX), &read(LOG));
    assert!(found.is_empty(), "{MATRIX}: {found:#?}");
}

#[test]
fn the_checker_rejects_an_unlinked_or_unbacked_claim() {
    let log = "### cursor\n\n| Date | Client |\n|---|---|\n\n### zed\n\n| 2026-01-02 | Zed 1 |\n";
    let unlinked = "| Cursor | stdio | none | **Tested.** [examples](../../examples/cursor/) |";
    assert_eq!(problems(unlinked, log).len(), 1);
    let no_row = "| Cursor | stdio | none | **Tested.** [log](../07-reference/CLIENT-VERIFICATION.md#cursor) |";
    assert_eq!(problems(no_row, log).len(), 1);
    let no_section =
        "| X | stdio | none | **Tested.** [log](../07-reference/CLIENT-VERIFICATION.md#x) |";
    assert_eq!(problems(no_section, log).len(), 1);
    let backed =
        "| Zed | stdio | none | **Tested.** [log](../07-reference/CLIENT-VERIFICATION.md#zed) |";
    assert!(problems(backed, log).is_empty());
}

#[test]
fn every_row_of_the_log_has_all_its_columns_and_no_secret() {
    let log = read(LOG);
    for line in log.lines().filter(|l| l.starts_with("| 2")) {
        assert_eq!(
            line.matches('|').count(),
            9,
            "a log row has eight columns: {line}"
        );
        let lower = line.to_lowercase();
        assert!(
            !lower.contains("bearer ") && !lower.contains("authorization:"),
            "a log row must not carry a credential: {line}"
        );
    }
}

#[test]
fn a_client_section_that_says_not_verified_holds_no_row() {
    let log = read(LOG);
    for name in ["claude-desktop", "cursor", "generic-stdio", "hosted"] {
        let rows = dated_rows(&log, name).unwrap_or_else(|| panic!("no section `{name}`"));
        let heading = format!("### {name}");
        let body: String = log
            .lines()
            .skip_while(|l| l.trim_end() != heading)
            .skip(1)
            .take_while(|l| !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            body.contains("**Not verified.**"),
            rows.is_empty(),
            "section `{name}`: says not verified only while it has no dated row"
        );
    }
}

/// A finding about a hosted client is either "Not read" with nothing filled in, or it carries
/// the page and the date it was read; "Not established" is a verdict too (the page was read and
/// does not settle the question), so it carries them as well. A verdict without a date is a claim without evidence.
#[test]
fn a_hosted_client_finding_has_a_date_or_says_not_read() {
    let text = read("docs/07-reference/HOSTED-CLIENT-CREDENTIALS.md");
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip_while(|l| !l.starts_with("| Client family"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    assert!(!rows.is_empty(), "the findings table is missing");
    for row in rows {
        assert_eq!(row.len(), 5, "five columns: {row:?}");
        if row[1] == "Not read" {
            assert_eq!(&row[2..], ["none", "none", "none"], "{row:?}");
        } else {
            assert!(
                ["Accepts", "Refuses", "Unclear", "Not established"].contains(&row[1])
                    && is_date(row[3])
                    && row[2].starts_with("http"),
                "a verdict needs a page address and a date read: {row:?}"
            );
        }
    }
}
