//! Every condition for revisiting a decision names what checks it (ISS-16).
//!
//! The documents carry conditions for reopening what was decided: *re-check trigger*,
//! *revisit when*, a `Revisit` column. Each was written once and checked by hand, when
//! someone remembered. The audit of 2026-11-27 found one that had **already fired**:
//! MCP-08's trigger was "anything other than the database error page", and the database
//! error page had been replaced by a generic 503 months before anyone read the trigger
//! again. A condition nobody checks reads as still waiting.
//!
//! So each one must say, beside it, what checks it:
//!
//! - a test, named in backticks, in a `*_live.rs` suite the weekly portal-drift run
//!   executes — that is the usual case, and `parked_live.rs` exists for the conditions no
//!   other suite covered; or
//! - `manual, checked YYYY-MM-DD`, for a condition no request can decide.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::Path;

use tn_conformance::{markdown_sources, relative, root};

/// Whether a line states a condition for revisiting a decision.
fn states_a_trigger(line: &str) -> bool {
    let lower = line.to_lowercase();
    (line.trim_start().starts_with('#') && lower.contains("re-check trigger"))
        || lower.contains("**re-check trigger")
        || lower.contains("re-check trigger:**")
        || lower.contains("revisit when")
        || lower.contains("revisit if")
        || lower.contains("revisit trigger")
        || line.contains("| Revisit |")
}

/// The test functions of every live suite the weekly drift run executes.
fn scheduled_tests(root: &Path) -> BTreeSet<String> {
    let workflow = std::fs::read_to_string(root.join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml");
    let mut suites = Vec::new();
    for dir in ["crates", "servers", "tests"] {
        collect_live(&root.join(dir), &mut suites);
    }
    let mut tests = BTreeSet::new();
    for suite in suites {
        let stem = suite
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        if !workflow.contains(&stem) {
            continue;
        }
        let source = std::fs::read_to_string(&suite).expect("suite");
        tests.extend(test_functions(&source));
    }
    tests
}

/// The functions in `source` that are tests: those whose attributes include `#[test]` or
/// `#[tokio::test…]`. A helper — `client`, `count`, `curl` — is not a check, and a doc
/// that backticks one must not count as naming one (review CODE-05).
fn test_functions(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut attributed = false;
    for line in source.lines() {
        let line = line.trim_start();
        if line.starts_with("#[test]") || line.starts_with("#[tokio::test") {
            attributed = true;
            continue;
        }
        if line.starts_with("#[") || line.starts_with("///") || line.is_empty() {
            continue;
        }
        let rest = line
            .strip_prefix("async fn ")
            .or_else(|| line.strip_prefix("fn "));
        if attributed && let Some(name) = rest.and_then(|r| r.split('(').next()) {
            out.push(name.trim().to_owned());
        }
        attributed = false;
    }
    out
}

fn collect_live(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            collect_live(&path, out);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("_live.rs"))
        {
            out.push(path);
        }
    }
}

/// The lines that may carry the evidence for a trigger on `lines[at]`: a table row
/// carries its own, a table header the rows under it, and prose the rest of its
/// paragraph and the one after.
fn window<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    let first = lines.get(at).copied().unwrap_or_default();
    let table = first.trim_start().starts_with('|');
    let header = table && first.contains("| Revisit |");
    let mut out = vec![first];
    let mut blanks = 0;
    for line in lines.iter().skip(at + 1) {
        if table && !header {
            break;
        }
        if header && !line.trim_start().starts_with('|') {
            break;
        }
        if line.trim_start().starts_with('#') {
            break;
        }
        if line.trim().is_empty() {
            blanks += 1;
            if blanks == 2 {
                break;
            }
        }
        out.push(line);
    }
    out
}

/// Whether some backticked name in `text` is a scheduled test, or it says when it was
/// last checked by hand.
fn backed(text: &str, tests: &BTreeSet<String>) -> bool {
    let named = text
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|span| {
            span.trim_end_matches("()")
                .rsplit("::")
                .next()
                .unwrap_or(span)
        })
        .any(|name| tests.contains(name));
    let dated = text.match_indices("manual, checked ").any(|(at, needle)| {
        text.get(at + needle.len()..at + needle.len() + 10)
            .is_some_and(|date| {
                date.len() == 10
                    && date.bytes().enumerate().all(|(i, b)| match i {
                        4 | 7 => b == b'-',
                        _ => b.is_ascii_digit(),
                    })
            })
    });
    named || dated
}

#[test]
fn every_revisit_trigger_names_what_checks_it() {
    let root = root();
    let tests = scheduled_tests(&root);
    assert!(
        tests.contains("industrie_still_answers_only_503"),
        "the parked-portal suite is not scheduled, so nothing below can be backed"
    );
    let mut documents = Vec::new();
    markdown_sources(&root.join("docs"), &mut documents);
    let mut found = 0;
    let mut unbacked = Vec::new();
    for path in documents {
        let name = relative(&path, &root);
        // The audit quotes triggers as evidence; it states none of its own.
        if name.contains("AUDIT-") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("document");
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            // Under a `| Revisit |` header every row is its own condition, backed by its
            // own row: one checked row does not back the others (review CODE-05).
            if line.contains("| Revisit |") {
                for (row_at, row) in lines
                    .iter()
                    .enumerate()
                    .skip(at + 1)
                    .take_while(|(_, l)| l.trim_start().starts_with('|'))
                    .filter(|(_, l)| !l.trim_start().starts_with("|---"))
                {
                    found += 1;
                    if !backed(row, &tests) {
                        unbacked.push(format!("{name}:{}: {}", row_at + 1, row.trim()));
                    }
                }
                continue;
            }
            if !states_a_trigger(line) {
                continue;
            }
            found += 1;
            if !backed(&window(&lines, at).join("\n"), &tests) {
                unbacked.push(format!("{name}:{}: {}", at + 1, line.trim()));
            }
        }
    }
    assert!(
        found >= 8,
        "only {found} triggers found; the matcher has broken"
    );
    assert!(
        unbacked.is_empty(),
        "these conditions for revisiting a decision name nothing that checks them. Name, \
         in backticks, the test in a weekly `*_live.rs` suite that fails when the condition \
         fires, or write `manual, checked YYYY-MM-DD`:\n{}",
        unbacked.join("\n")
    );
}

#[test]
fn a_trigger_without_a_check_is_caught() {
    let tests: BTreeSet<String> = ["industrie_still_answers_only_503".to_owned()].into();
    let lines = [
        "### Re-check trigger",
        "",
        "If it ever returns anything but a 503, re-run reconnaissance.",
        "",
        "## Next",
    ];
    assert!(!backed(&window(&lines, 0).join("\n"), &tests));
    let checked = [
        "### Re-check trigger",
        "If it returns anything but a 503. Checked weekly by `industrie_still_answers_only_503`.",
    ];
    assert!(backed(&window(&checked, 0).join("\n"), &tests));
    let manual = ["**Revisit when** it moves (manual, checked 2026-12-11)."];
    assert!(backed(&window(&manual, 0).join("\n"), &tests));
    let undated = ["**Revisit when** it moves (manual, checked recently)."];
    assert!(!backed(&window(&undated, 0).join("\n"), &tests));
    // Helpers are not checks.
    let suite = "fn client() {}\n#[tokio::test]\n#[ignore = \"live\"]\nasync fn holds() {}\n";
    assert_eq!(test_functions(suite), ["holds"]);
    // A table row carries its own evidence; the row below is another decision's.
    let rows = [
        "| a | not built; revisit when it moves |",
        "| b | checked by `industrie_still_answers_only_503` |",
    ];
    assert!(!backed(&window(&rows, 0).join("\n"), &tests));
}
