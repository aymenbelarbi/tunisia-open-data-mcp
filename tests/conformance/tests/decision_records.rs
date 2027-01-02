//! Every decision record states its status, its date and its owner (#315).
//!
//! `scripts/check-decision-records.sh` reads the opening table of each
//! `docs/05-architecture/decisions/ADR-*.md` and fails when the `Status`, `Date`
//! or `Decision owner` row is missing or empty, or when the date is neither
//! `YYYY-MM-DD` nor `unknown`. `scripts/check-docs.sh` runs it. These tests show
//! it failing on a fixture that lacks each field, passing on one that has them
//! all, and passing on the repository's own records.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

const COMPLETE: &str = "\
# ADR-9001: A fixture record

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-19 |
| Decision owner | Technical Lead |

## Context and problem

Text.
";

/// Runs the guard on a directory holding one record with `text`.
/// Returns (passed, stderr).
fn guard_on(name: &str, text: &str) -> (bool, String) {
    let dir =
        std::env::temp_dir().join(format!("tn-decision-records-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the fixture directory is created");
    std::fs::write(dir.join("ADR-9001-fixture.md"), text).expect("the fixture is written");
    let out = bash()
        .arg(posix_path(
            &root().join("scripts/check-decision-records.sh"),
        ))
        .arg(posix_path(&dir))
        .output()
        .expect("bash runs");
    let _ = std::fs::remove_dir_all(&dir);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_record_with_status_date_and_owner_passes() {
    let (passed, stderr) = guard_on("complete", COMPLETE);
    assert!(passed, "a complete record was refused:\n{stderr}");
    let unknown = COMPLETE.replace("| Date | 2026-12-19 |", "| Date | unknown |");
    let (passed, stderr) = guard_on("unknown-date", &unknown);
    assert!(passed, "a record dated 'unknown' was refused:\n{stderr}");
}

#[test]
fn a_record_without_a_status_a_date_or_an_owner_fails() {
    for (name, broken, says) in [
        (
            "no-status",
            COMPLETE.replace("| Status | ACCEPTED |\n", ""),
            "no status",
        ),
        (
            "empty-status",
            COMPLETE.replace("| Status | ACCEPTED |", "| Status |  |"),
            "no status",
        ),
        (
            "no-date",
            COMPLETE.replace("| Date | 2026-12-19 |\n", ""),
            "no date",
        ),
        (
            "bad-date",
            COMPLETE.replace("| Date | 2026-12-19 |", "| Date | December 2026 |"),
            "neither YYYY-MM-DD",
        ),
        (
            "no-owner",
            COMPLETE.replace("| Decision owner | Technical Lead |\n", ""),
            "no owner",
        ),
    ] {
        let (passed, stderr) = guard_on(name, &broken);
        assert!(!passed, "the guard let through a record with {name}");
        assert!(
            stderr.contains(says),
            "the refusal of {name} does not say '{says}':\n{stderr}"
        );
    }
}

#[test]
fn the_repository_records_pass_and_check_docs_runs_the_guard() {
    let docs_check =
        std::fs::read_to_string(root().join("scripts/check-docs.sh")).expect("check-docs.sh");
    assert!(
        docs_check.contains("./scripts/check-decision-records.sh"),
        "scripts/check-docs.sh does not run the decision-record guard"
    );
    let out = bash()
        .arg(posix_path(
            &root().join("scripts/check-decision-records.sh"),
        ))
        .output()
        .expect("bash runs");
    assert!(
        out.status.success(),
        "a decision record of this repository fails the guard:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The line numbers a text cites in a file of the repository, as `name.rs:12`.
fn cited_lines(text: &str) -> Vec<String> {
    const ENDINGS: [&str; 7] = [".rs:", ".sh:", ".yml:", ".md:", ".toml:", ".py:", ".json:"];
    text.lines()
        .filter(|line| {
            ENDINGS.iter().any(|ending| {
                line.match_indices(ending).any(|(at, _)| {
                    line[at + ending.len()..].starts_with(|c: char| c.is_ascii_digit())
                })
            })
        })
        .map(|line| line.trim().chars().take(160).collect())
        .collect()
}

/// A record names a file, a function or a constant, and no line number: a record stays for years
/// and the lines move with the next change. Three records pointed at unrelated code in 2026 (#721).
#[test]
fn no_record_cites_a_line_number() {
    assert_eq!(
        cited_lines("see `a.rs:12-14` here\nand `b.rs` at 12:30").len(),
        1
    );
    let mut stale = Vec::new();
    let records = root().join("docs/05-architecture/decisions");
    for entry in std::fs::read_dir(records).expect("the records are readable") {
        let path = entry.expect("an entry").path();
        let text = std::fs::read_to_string(&path).expect("a record is readable");
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        stale.extend(
            cited_lines(&text)
                .iter()
                .map(|line| format!("{name}: {line}")),
        );
    }
    assert!(
        stale.is_empty(),
        "cite the file, the function or the constant instead of a line:\n{}",
        stale.join("\n")
    );
}
