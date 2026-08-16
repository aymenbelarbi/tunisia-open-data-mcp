//! A refusal from the inventory generator must reach the exit code.
//!
//! `scripts/regenerate-inventories.sh` renders most of its content through
//! command and process substitution — `$(tools_for_binary …)`, `< <(crate_order)`
//! — and a bare `exit 1` inside one of those kills the subshell and nothing
//! else. The parent prints the rest of the document and exits 0.
//!
//! That was the behaviour, not a hypothetical. Adding `servers/tn-nowhere-mcp/`
//! with a dependency set matching two binaries printed a perfectly good refusal
//! about the ambiguity and then exited 0, and so did a deliberate dependency
//! cycle in `crates/`. `--check` would have said *"Derived inventories are
//! current"* about a render that had already failed — the same silent-success
//! shape this whole mechanism exists to prevent, reproduced inside it, which
//! would have been a fitting way to ship it. `die` now signals the top-level
//! shell, which traps it.
//!
//! # Why this is its own file
//!
//! The only way to make a *subshell* refusal happen is to make the tree
//! momentarily wrong, and every other test in `derived_docs.rs` renders that
//! same tree. Run together in one binary they race: the fixpoint and staleness
//! checks see the scratch directory and fail for the wrong reason. Cargo runs
//! test targets one at a time, so a separate target is the isolation — stated
//! here rather than hidden behind a mutex, because the requirement is real and
//! a future test added to this file inherits it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The original reproduction, exactly.
///
/// `--stdout` is the mode that matters, and the trigger has to be one whose
/// `die` fires from *inside* a substitution. A binary absent from the golden
/// tool surface whose internal dependency set matches two that are in it is
/// that case: `tools_for_binary` is called as `$(…)` inside an `echo`'s
/// arguments, so its non-zero status is discarded by the `echo` that succeeds
/// around it, and every enclosing caller returns 0.
///
/// The obvious cheaper test — `--check` with a malformed `crates/` — does *not*
/// distinguish. `--check` diffs the render against the file, and a render that
/// died halfway differs, so it reports "stale" and exits 1 by accident. It
/// passed against the broken script, which is why it is not the test here.
#[test]
fn a_refusal_exits_non_zero_rather_than_printing_and_carrying_on() {
    let ghost = root().join("servers/tn-a-binary-with-no-tool-count");
    assert!(
        !ghost.exists(),
        "{} already exists; this test creates and removes it",
        ghost.display()
    );
    std::fs::create_dir_all(&ghost).expect("scratch server directory");
    // The dependency set of both `tn-environnement-mcp` and `tn-interieur-mcp`,
    // so the fallback finds two candidates and must refuse rather than pick.
    std::fs::write(
        ghost.join("Cargo.toml"),
        "[package]\nname = \"tn-a-binary-with-no-tool-count\"\n\n\
         [dependencies]\ntn-html-crawl.workspace = true\n\
         tn-mcp-remote.workspace = true\ntn-observability.workspace = true\n",
    )
    .expect("scratch manifest");

    let out = Command::new("bash")
        .arg(root().join("scripts/regenerate-inventories.sh"))
        .arg("--stdout")
        .arg("docs/05-architecture/repo-architecture.md")
        .output()
        .expect("the generator runs");

    std::fs::remove_dir_all(&ghost).expect("the scratch directory is removed again");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(
        stderr.contains("ambiguous"),
        "the generator did not notice a binary whose tool count has two candidate sources. \
         stderr: {stderr}"
    );
    assert!(
        !out.status.success(),
        "the generator refused and exited 0. stderr said {stderr:?} — the message was \
         right and only the status was wrong, which is worse than staying quiet, because \
         every caller reads the status and not the message."
    );
    assert!(
        !stdout.contains("derived-workflows"),
        "the generator kept rendering after refusing, so a caller redirecting stdout to a \
         file would have written a document built from a failed render"
    );
}
