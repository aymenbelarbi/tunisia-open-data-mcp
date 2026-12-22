//! No script pipes into a `grep -q` (#506).
//!
//! `grep -q` leaves at its first match. Whatever is on the left of the pipe may still be
//! writing: bash's own `printf` writes a line at a time. It is then killed by SIGPIPE, and
//! under `set -o pipefail` the pipeline counts as failed, so a line that is there reads as
//! absent. Whether that happens depends on how busy the machine is. On 2026-12-22 it made
//! `regenerate-inventories.sh` drop the schedule of `portal-drift.yml` in one conformance run,
//! and the same commit passed when run again.
//!
//! The remedy is a here-string, `grep -q PATTERN <<<"$value"`: the shell hands grep the whole
//! value and no writer is left to kill. A command's output is captured first, then searched.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// True when the words after `grep` start with options that include "quiet".
fn quiet(after_grep: &str) -> bool {
    after_grep
        .split_whitespace()
        .take_while(|word| word.starts_with('-'))
        .any(|word| match word.strip_prefix("--") {
            Some(long) => long == "quiet" || long == "silent",
            None => word.contains('q'),
        })
}

/// True when `command` is a `grep` that exits at its first match.
fn quiet_grep(command: &str) -> bool {
    command
        .trim_start()
        .strip_prefix("grep ")
        .is_some_and(quiet)
}

/// The 1-based lines of `script` on which a pipe feeds a quiet grep.
fn piped_quiet_greps(script: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut pipe_open = false;
    for (n, line) in script.lines().enumerate() {
        let code = line.trim();
        if code.starts_with('#') {
            continue;
        }
        let mut hit = pipe_open && quiet_grep(code);
        let mut rest = code;
        while let Some(at) = rest.find('|') {
            rest = &rest[at + 1..];
            // `||` runs the right side when the left fails. Nothing is piped.
            if let Some(after) = rest.strip_prefix('|') {
                rest = after;
                continue;
            }
            hit |= quiet_grep(rest.strip_prefix('&').unwrap_or(rest));
        }
        if hit {
            found.push(n + 1);
        }
        pipe_open = code.ends_with('|') && !code.ends_with("||");
    }
    found
}

#[test]
fn the_scan_tells_a_pipe_from_the_forms_that_are_safe() {
    for piped in [
        "printf '%s' \"$block\" | grep -qE '^  schedule:'",
        "if printf '%s\\n' \"$message\" | grep -Eq '#[0-9]+'; then",
        "openssl crl -noout 2>&1 | grep -q 'verify OK' \\",
        "rustup target list |& grep --quiet x86_64",
        "  | grep -qx \"$SERIAL\"",
        "git ls-files |\n  grep -q README",
    ] {
        assert_eq!(
            piped_quiet_greps(piped).len(),
            1,
            "the scan missed a pipe into a quiet grep: {piped}"
        );
    }
    for safe in [
        "grep -qE '^  schedule:' <<<\"$block\"",
        "[ -f \"$file\" ] || grep -q pattern \"$other\"",
        "# printf | grep -q is what this script avoids",
        "printf '%s\\n' \"$revoked\" | grep -c .",
        "grep -qxE '[0-9]{4}|unknown' <<<\"$date\"",
        "sort \"$list\" | grep -v '^#' > \"$out\"",
    ] {
        assert!(
            piped_quiet_greps(safe).is_empty(),
            "the scan flagged a form that is safe: {safe}"
        );
    }
}

#[test]
fn no_script_pipes_into_a_grep_that_exits_at_its_first_match() {
    let mut scanned = 0usize;
    let mut offenders = Vec::new();
    let scripts = root().join("scripts");
    for entry in std::fs::read_dir(&scripts).expect("scripts/ is a directory") {
        let path = entry.expect("a directory entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("sh") {
            continue;
        }
        scanned += 1;
        let text = std::fs::read_to_string(&path).expect("a script is text");
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        for line in piped_quiet_greps(&text) {
            offenders.push(format!("scripts/{name}:{line}"));
        }
    }
    offenders.sort();

    assert!(
        scanned >= 20,
        "only {scanned} scripts were scanned; the scan is broken, not the tree"
    );
    assert!(
        offenders.is_empty(),
        "these lines pipe into a `grep -q`, which can read a line that is there as absent \
         when the machine is busy (#506). Search a here-string instead, \
         `grep -q PATTERN <<<\"$value\"`, capturing a command's output first:\n  {}",
        offenders.join("\n  ")
    );
}
