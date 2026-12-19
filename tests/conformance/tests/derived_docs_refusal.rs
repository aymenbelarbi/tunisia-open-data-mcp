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
//! # Why this runs on a copy
//!
//! The only way to make a *subshell* refusal happen is to make the tree
//! momentarily wrong. This test used to do that in the working tree itself: it
//! created `servers/tn-a-binary-with-no-tool-count/` and removed it on the
//! straight path. `servers/*` is a workspace member glob, so a run interrupted
//! between the two left a directory that broke the next `cargo` command and
//! made every server-counting test report a ninth server.
//!
//! The generator finds its root from its own location, so a copy of the script
//! beside a copy of the files it reads is a complete tree for it. The copy
//! lives in the system temporary directory, a guard removes it, and an
//! interrupted run leaves the working tree as it was. A control render on the
//! unchanged copy comes first: it proves the copy holds everything the
//! generator reads, so the refusal that follows has one cause.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

use tn_conformance::{bash, posix_path, root};

/// The document the generator is asked to render.
const TARGET: &str = "docs/05-architecture/repo-architecture.md";

/// A copy of the files the generator reads, removed when the test ends.
struct ScratchTree(PathBuf);

impl Drop for ScratchTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies the files directly inside `from` whose name ends in `suffix`.
fn copy_files(from: &Path, to: &Path, suffix: &str) {
    std::fs::create_dir_all(to).expect("scratch directory");
    for entry in std::fs::read_dir(from).expect("a directory of the repository") {
        let path = entry.expect("a directory entry").path();
        let name = path.file_name().expect("a file name").to_owned();
        if path.is_file() && name.to_string_lossy().ends_with(suffix) {
            std::fs::copy(&path, to.join(&name)).expect("a file is copied");
        }
    }
}

/// Copies `Cargo.toml` out of each directory under `from`, keeping the layout.
fn copy_manifests(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("a directory of the repository") {
        let dir = entry.expect("a directory entry").path();
        let manifest = dir.join("Cargo.toml");
        if manifest.is_file() {
            let target = to.join(dir.file_name().expect("a directory name"));
            std::fs::create_dir_all(&target).expect("scratch directory");
            std::fs::copy(&manifest, target.join("Cargo.toml")).expect("a manifest is copied");
        }
    }
}

/// Copies a directory and everything under it.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("scratch directory");
    for entry in std::fs::read_dir(from).expect("a directory of the repository") {
        let path = entry.expect("a directory entry").path();
        let target = to.join(path.file_name().expect("a file name"));
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("a file is copied");
        }
    }
}

/// Builds the copy: the script, and every file it derives a document from.
fn scratch_tree() -> ScratchTree {
    let root = root();
    let tree = ScratchTree(
        std::env::temp_dir().join(format!("tn-inventory-refusal-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&tree.0);
    let at = |relative: &str| (root.join(relative), tree.0.join(relative));

    for (directory, suffix) in [
        ("scripts", ""),
        (".github/workflows", ".yml"),
        ("tests/conformance/tests", ".rs"),
        ("tests/conformance/golden", ".txt"),
        ("docs/05-architecture", ".md"),
        ("docs/03-build-playbook", ".md"),
    ] {
        let (from, to) = at(directory);
        copy_files(&from, &to, suffix);
    }
    for directory in ["crates", "servers"] {
        let (from, to) = at(directory);
        copy_manifests(&from, &to);
    }
    // The fixture inventory counts the files under each directory.
    let (from, to) = at("fixtures");
    copy_tree(&from, &to);
    tree
}

/// Runs the copy of the generator, writing nothing.
fn render(tree: &ScratchTree) -> std::process::Output {
    bash()
        .arg(posix_path(
            &tree.0.join("scripts/regenerate-inventories.sh"),
        ))
        .arg("--stdout")
        .arg(TARGET)
        .output()
        .expect("the generator runs")
}

/// The original reproduction, on a copy of the tree.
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
    let tree = scratch_tree();

    let control = render(&tree);
    assert!(
        control.status.success(),
        "the generator refused the unchanged copy, so the copy is missing a file it reads \
         and the refusal below would prove nothing. stderr: {}",
        String::from_utf8_lossy(&control.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&control.stdout),
        std::fs::read_to_string(root().join(TARGET)).expect("the committed document"),
        "the copy renders a different document from the working tree, so it is not the \
         same input"
    );

    let ghost = tree.0.join("servers/tn-a-binary-with-no-tool-count");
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

    let out = render(&tree);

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
