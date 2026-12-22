//! A change to the tool contract needs its changelog entry, checked on a throwaway repository
//! (#202).
//!
//! `scripts/check-contract-change.sh` compares the golden contract record at the last release
//! with the record now and requires a `### Breaking` or `### Deprecated` entry for each removed
//! tool, removed or retyped argument and newly deprecated tool. These cases drive it as
//! `release_tag.rs` drives `check-release-tag.sh`: against a real `git init`, because the
//! script asks git for the release's commit.
//!
//! # The rehearsal
//!
//! `a_tool_is_deprecated_then_removed_and_each_step_needs_its_note` is the rehearsal release
//! of the issue: a tool is marked deprecated in a minor release and removed in the next major
//! one. Each step is run without its changelog entry (it fails, saying what is missing) and
//! with it (it passes). Its output is recorded in `docs/01-program/COMPATIBILITY.md`
//! (§ Deprecation convention).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use tn_conformance::contract::{Snapshot, check, marker_is_well_formed};
use tn_conformance::{bash, posix_path};

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-contract-change.sh")
}

/// One tool: name, description, argument names, required argument names.
type Tool<'a> = (&'a str, &'a str, &'a [&'a str], &'a [&'a str]);

struct Repo {
    dir: PathBuf,
}

impl Repo {
    fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tn-contract-change-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the fixture directory");
        let repo = Self { dir };
        repo.git(&["init", "-q", "."]);
        repo.git(&["config", "user.email", "t@example.invalid"]);
        repo.git(&["config", "user.name", "test"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// Replace the golden record of `tn-a-mcp` with `tools`.
    fn golden(&self, tools: &[Tool]) {
        let dir = self.dir.join("tests/conformance/golden/tool-schemas");
        std::fs::create_dir_all(&dir).expect("golden dir");
        let list: Vec<_> = tools
            .iter()
            .map(|(name, description, arguments, required)| {
                let properties: serde_json::Map<_, _> = arguments
                    .iter()
                    .map(|a| ((*a).to_owned(), json!({ "type": "string", "description": "an argument" })))
                    .collect();
                json!({
                    "name": name,
                    "description": description,
                    "inputSchema": { "type": "object", "properties": properties, "required": required },
                    "outputSchema": { "type": "object", "properties": { "data": { "type": "object" } } },
                })
            })
            .collect();
        std::fs::write(
            dir.join("tn-a-mcp.json"),
            serde_json::to_string_pretty(&list).expect("json"),
        )
        .expect("write golden");
    }

    fn changelog(&self, text: &str) {
        std::fs::write(self.dir.join("CHANGELOG.md"), text).expect("write changelog");
    }

    fn commit(&self, subject: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    /// Run the script. Returns (exit code, stdout).
    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = bash()
            .arg(posix_path(&script()))
            .args(args)
            .env("TN_RELEASE_ROOT", posix_path(&self.dir))
            .env(
                "TN_CONTRACT_DIFF",
                posix_path(Path::new(env!("CARGO_BIN_EXE_contract-diff"))),
            )
            .output()
            .expect("the script runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const OLD: Tool = ("old_tool", "Reads the old thing.", &["q"], &[]);
const NEW: Tool = ("new_tool", "Reads the thing.", &["query"], &[]);

fn log(unreleased: &str, released: &[&str]) -> String {
    let mut text = format!("# Changelog\n\n## Unreleased\n\n{unreleased}\n");
    for version in released {
        text.push_str(&format!("## v{version} — 2026-12-01\n\nNotes.\n\n"));
    }
    text
}

/// The rehearsal: deprecate in a minor, remove in a major, each step without and with its note.
#[test]
fn a_tool_is_deprecated_then_removed_and_each_step_needs_its_note() {
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Cut version 1.0.0: the first release");

    // Step 1: the old tool is marked deprecated. No entry yet.
    let deprecated: Tool = (
        "old_tool",
        "DEPRECATED since 1.1.0: use new_tool. Reads the old thing.",
        &["q"],
        &[],
    );
    repo.golden(&[deprecated, NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("marked deprecated: `old_tool` in `tn-a-mcp`"),
        "{out}"
    );
    assert!(out.contains("no `### Deprecated` entry"), "{out}");

    // With its entry it passes.
    repo.changelog(&log(
        "### Deprecated — `old_tool` in `tn-a-mcp` (#1)\n\nUse `new_tool`; argument `q` is now `query`.\n",
        &["1.0.0"],
    ));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("every breaking or deprecating change has its changelog entry"),
        "{out}"
    );

    // The minor release is cut with both tools.
    repo.changelog(&format!(
        "# Changelog\n\n## Unreleased\n\n## v1.1.0 — 2026-12-02\n\n{}\n## v1.0.0 — 2026-12-01\n\nNotes.\n",
        "### Deprecated — `old_tool` in `tn-a-mcp` (#1)\n\nUse `new_tool`; argument `q` is now `query`.\n"
    ));
    repo.commit("Cut version 1.1.0: deprecate old_tool");

    // Step 2: the next major removes it. No entry yet.
    repo.golden(&[NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("tool removed: `old_tool` in `tn-a-mcp`"),
        "{out}"
    );
    assert!(out.contains("no `### Breaking` entry"), "{out}");
    assert!(
        !out.contains("not marked deprecated"),
        "it was deprecated in 1.1.0, which is the release it is compared with: {out}"
    );

    // With its Breaking entry it passes, and the release being cut is checked against 1.1.0.
    repo.changelog(&format!(
        "# Changelog\n\n## v2.0.0 — 2026-12-03\n\n{}\n## v1.1.0 — 2026-12-02\n\nNotes.\n\n## v1.0.0 — 2026-12-01\n\nNotes.\n",
        "### Breaking — `old_tool` removed from `tn-a-mcp` (#2)\n\nRemoved `old_tool`. Use `new_tool` instead; argument `q` is now `query`.\n"
    ));
    let (code, out) = repo.run(&["--release", "2.0.0"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_removal_with_a_note_passes_and_without_a_note_fails() {
    let repo = Repo::new();
    let deprecated: Tool = (
        "old_tool",
        "DEPRECATED since 1.1.0: no replacement.",
        &["q"],
        &[],
    );
    repo.golden(&[deprecated, NEW]);
    repo.changelog(&log("", &["1.1.0"]));
    repo.commit("Cut version 1.1.0");
    repo.golden(&[NEW]);

    repo.changelog(&log("", &["1.1.0"]));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL"), "{out}");

    // A Breaking entry about something else does not count.
    repo.changelog(&log(
        "### Breaking — other (#3)\n\nRemoved `other_tool` from `tn-a-mcp`. No replacement.\n",
        &["1.1.0"],
    ));
    assert_eq!(repo.run(&[]).0, 1);

    // One that names the tool but not the binary does not either.
    repo.changelog(&log(
        "### Breaking — x (#3)\n\nRemoved `old_tool`. No replacement.\n",
        &["1.1.0"],
    ));
    assert_eq!(repo.run(&[]).0, 1);

    // One that does not say what replaces it does not.
    repo.changelog(&log(
        "### Breaking — x (#3)\n\nRemoved `old_tool` from `tn-a-mcp`.\n",
        &["1.1.0"],
    ));
    assert_eq!(repo.run(&[]).0, 1);

    repo.changelog(&log(
        "### Breaking — x (#3)\n\nRemoved `old_tool` from `tn-a-mcp`. No replacement.\n",
        &["1.1.0"],
    ));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_removal_that_was_never_deprecated_fails_even_with_a_note() {
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Cut version 1.0.0");
    repo.golden(&[NEW]);
    repo.changelog(&log(
        "### Breaking — gone (#3)\n\nRemoved `old_tool` from `tn-a-mcp`. Use `new_tool`.\n",
        &["1.0.0"],
    ));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("not marked deprecated"), "{out}");
}

#[test]
fn a_removed_or_retyped_or_newly_required_argument_needs_a_breaking_entry() {
    let repo = Repo::new();
    let before: Tool = ("a_tool", "Does a thing.", &["q", "limit"], &[]);
    repo.golden(&[before]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Cut version 1.0.0");

    let after: Tool = ("a_tool", "Does a thing.", &["limit", "extra"], &["extra"]);
    repo.golden(&[after]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("argument removed: `a_tool.q` in `tn-a-mcp`"),
        "{out}"
    );
    assert!(
        out.contains("argument now required: `a_tool.extra` in `tn-a-mcp`"),
        "{out}"
    );

    repo.changelog(&log(
        "### Breaking — arguments (#4)\n\nIn `tn-a-mcp`, `a_tool.q` is removed: use `limit`. `a_tool.extra` is now required: use `extra`.\n",
        &["1.0.0"],
    ));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn additions_and_rewordings_need_no_entry_but_are_listed() {
    let repo = Repo::new();
    repo.golden(&[OLD]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Cut version 1.0.0");
    let reworded: Tool = (
        "old_tool",
        "Reads the old thing, better.",
        &["q", "more"],
        &[],
    );
    repo.golden(&[reworded, NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("tool added: `new_tool` in `tn-a-mcp`"),
        "{out}"
    );
    assert!(
        out.contains("description reworded: `old_tool` in `tn-a-mcp`"),
        "{out}"
    );
}

#[test]
fn no_earlier_release_is_reported_as_skipped_and_not_as_a_pass() {
    // No release heading at all.
    let repo = Repo::new();
    repo.golden(&[OLD]);
    repo.changelog("# Changelog\n\n## Unreleased\n\nNothing yet.\n");
    repo.commit("Start");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");
    assert!(out.contains("NOT compared"), "{out}");
    assert!(!out.contains("has its changelog entry"), "{out}");

    // The gate's form still says so, and does not fail.
    let (code, out) = repo.run(&["--skip-ok"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");

    // A release heading with no tag and no `Cut version` commit.
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Write notes");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(
        out.contains("SKIPPED") && out.contains("Cut version 1.0.0"),
        "{out}"
    );

    // The first release has nothing before it.
    let (code, out) = repo.run(&["--release", "1.0.0"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("first release"), "{out}");
}

#[test]
fn a_squash_merge_subject_is_the_baseline_when_there_is_no_tag() {
    // On `main` a release lands as a squash merge titled `Version X.Y.Z: …`; the `Cut version`
    // subject exists only on the branch it was merged from (#427).
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Version 1.0.0: the first release (#9)");
    repo.golden(&[NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("tool removed: `old_tool`"), "{out}");

    // Another version's commit is not this release's, and a dot in the version is a dot.
    let repo = Repo::new();
    repo.golden(&[OLD]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Version 1.0.01: something else");
    repo.changelog(&log("x", &["1.0.0"]));
    repo.commit("Version 1x0y0: not a version");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");

    // A line of a message body that starts the same way is not a release commit.
    repo.changelog(&log("y", &["1.0.0"]));
    repo.git(&["add", "-A"]);
    repo.git(&[
        "commit",
        "-q",
        "-m",
        "Write notes",
        "-m",
        "Version 1.0.0: is described in the notes",
    ]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");
}

#[test]
fn the_release_history_table_names_the_commit_of_a_renumbered_version() {
    // The versions renumbered on 2026-12-21 keep their old number in their commit subject, so
    // neither a tag nor a subject names them. The table of versions and commits does.
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["0.17.0"]));
    repo.commit("Version 1.10.0: the last version before the renumbering (#9)");
    let commit = repo.git(&["rev-parse", "HEAD"]);
    let history = repo
        .dir
        .join("tests/conformance/golden/release-history.txt");
    std::fs::write(
        &history,
        format!("# version formerly date commit\n0.17.0 1.10.0 2026-12-21 {commit}\n"),
    )
    .expect("write the history table");
    repo.golden(&[NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("tool removed: `old_tool`"), "{out}");
    assert!(
        out.contains(&commit),
        "the commit compared with is printed: {out}"
    );

    // A commit the clone does not hold is no baseline, and a version the table does not list
    // falls through to the subjects: both end in a skip, never in a pass.
    std::fs::write(
        &history,
        "0.17.0 1.10.0 2026-12-21 0123456789abcdef0123456789abcdef01234567\n",
    )
    .expect("write the history table");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");
    std::fs::write(
        &history,
        "0.16.0 1.9.0 2026-12-21 0123456789abcdef0123456789abcdef01234567\n",
    )
    .expect("write the history table");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");
}

#[test]
fn a_version_cut_and_not_built_yet_is_compared_with_the_release_before_it() {
    // The gate runs without `--release`. Once the changelog has the heading of the version
    // being cut, that heading is the newest, and the release history lists it as pending.
    // Its old namesake, renumbered since, has a subject that names the same number.
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["0.8.0"]));
    repo.commit("Version 1.1.0: the namesake, renumbered 0.8.0 since (#7)");
    let namesake = repo.git(&["rev-parse", "HEAD"]);
    repo.golden(&[OLD]);
    repo.changelog(&log("", &["1.0.0", "0.8.0"]));
    repo.commit("Cut version 1.0.0");
    let first = repo.git(&["rev-parse", "HEAD"]);
    let history = repo
        .dir
        .join("tests/conformance/golden/release-history.txt");
    std::fs::write(
        &history,
        format!(
            "# version formerly date commit\n0.8.0 1.1.0 2026-12-19 {namesake}\n\
             1.0.0 - 2026-12-21 {first}\n1.1.0 - 2026-12-22 pending\n"
        ),
    )
    .expect("write the history table");

    // The working tree removes a tool that 1.0.0 had and the namesake also had.
    repo.golden(&[]);
    repo.changelog(&log("", &["1.1.0", "1.0.0", "0.8.0"]));
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&first), "compared with 1.0.0: {out}");
    assert!(!out.contains(&namesake), "not with the namesake: {out}");
    assert!(out.contains("tool removed: `old_tool`"), "{out}");
    assert!(
        !out.contains("new_tool"),
        "1.0.0 had no new_tool, the namesake had: {out}"
    );

    // Asked for by number, the namesake is still not the baseline: nothing else names
    // 1.1.0, so the comparison is skipped and never passes on the wrong commit.
    std::fs::write(
        &history,
        format!("0.8.0 1.1.0 2026-12-19 {namesake}\n1.0.0 - 2026-12-21 {first}\n"),
    )
    .expect("write the history table");
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("SKIPPED"), "{out}");
}

#[test]
fn a_tag_is_the_baseline_when_one_exists() {
    let repo = Repo::new();
    repo.golden(&[OLD, NEW]);
    repo.changelog(&log("", &["1.0.0"]));
    repo.commit("Notes for the first release");
    repo.git(&["tag", "v1.0.0"]);
    repo.golden(&[NEW]);
    let (code, out) = repo.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("tool removed: `old_tool`"), "{out}");
}

#[test]
fn a_malformed_deprecation_marker_is_refused() {
    for good in [
        "DEPRECATED since 1.4.0: use find_things. Reads things.",
        "DEPRECATED since 2.0.1: no replacement. Reads things.",
    ] {
        assert!(marker_is_well_formed(good), "{good}");
    }
    for bad in [
        "DEPRECATED: use find_things.",
        "DEPRECATED since 1.4: use find_things.",
        "DEPRECATED since 1.4.0 use find_things.",
        "DEPRECATED since 1.4.0: prefer Find Things.",
    ] {
        assert!(!marker_is_well_formed(bad), "{bad}");
    }

    let repo = Repo::new();
    let bad: Tool = ("old_tool", "DEPRECATED: use new_tool.", &["q"], &[]);
    repo.golden(&[bad, NEW]);
    let golden = repo.dir.join("tests/conformance/golden");
    let snapshot = Snapshot::from_dir(&golden).expect("reads");
    let report = check(&snapshot, &snapshot, "");
    assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
    assert!(
        report
            .problems
            .iter()
            .all(|p| p.contains("malformed deprecation marker"))
    );
}

/// The record in this repository follows the convention: whatever carries the marker carries
/// it in the form the check reads.
#[test]
fn every_deprecation_marker_in_the_golden_record_is_well_formed() {
    let golden = tn_conformance::root().join("tests/conformance/golden");
    let snapshot = Snapshot::from_dir(&golden).expect("the golden record reads");
    assert!(
        snapshot.tools.len() >= 8,
        "only {} binaries in the golden record",
        snapshot.tools.len()
    );
    let report = check(&snapshot, &snapshot, "");
    assert!(report.problems.is_empty(), "{:#?}", report.problems);
}
