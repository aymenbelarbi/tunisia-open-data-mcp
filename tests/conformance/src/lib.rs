//! Shared ground for the conformance suites.
//!
//! Each file under `tests/` is its own binary, so anything they all need was
//! written in each of them. `root()` had **three shapes across six files**, plus
//! three more copies inlined in `protocol.rs`:
//!
//! ```text
//! PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect(…)
//! PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
//! Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
//! ```
//!
//! The `canonicalize()` is not decoration. Without it the path is
//! `…/tests/conformance/../..`, which opens and reads fine — so the difference
//! is invisible until something calls `strip_prefix` against it to print a
//! relative path, at which point the strip silently fails and the failure
//! message names an absolute path with `../..` in the middle. Half the files
//! here do exactly that. Two shapes, one of them subtly wrong for the use it was
//! put to, is the kind of duplication that produces a confusing message on the
//! day something else is already broken.
//!
//! This crate exists only to hold that. It is `publish = false` and has no
//! dependencies.

// The suites that call this all carry the same allow, and it did not follow the
// code when it moved: this is a library only in the Cargo sense — every caller
// is a test, and a test that cannot locate the workspace root has nothing left
// to check. Panicking is the correct outcome and `Result` would be threaded
// through six files to be unwrapped at each one.
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

/// The workspace root, canonicalised.
///
/// Canonicalised so that `strip_prefix` against it works — see the module note.
///
/// # Panics
///
/// If the workspace root cannot be resolved, which would mean the test binary
/// is running from somewhere the suite cannot reason about.
#[must_use]
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root resolves")
}

/// Every `.rs` file in the tree, excluding build output and VCS internals.
pub fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    walk(dir, out, "rs");
}

/// Every `.md` file under a directory.
pub fn markdown_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    walk(dir, out, "md");
}

/// The shared walk. Skips `target/` and anything beginning with a dot, which
/// covers `.git` without naming it.
fn walk(dir: &Path, out: &mut Vec<PathBuf>, extension: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "target" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            walk(&path, out, extension);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{markdown_sources, root, rust_sources};

    #[test]
    fn the_root_is_canonical_so_strip_prefix_works() {
        // The property the three shapes disagreed about, and the only reason
        // this helper is shared rather than copied a seventh time.
        let root = root();
        assert!(
            !root.to_string_lossy().contains(".."),
            "the root still contains `..`, so strip_prefix against it will not strip: {}",
            root.display()
        );

        let manifest = root.join("Cargo.toml");
        assert!(manifest.is_file(), "the workspace manifest is not there");
        assert_eq!(
            manifest.strip_prefix(&root).map(std::path::Path::to_str),
            Ok(Some("Cargo.toml")),
            "stripping the root off a path under it must leave a relative path"
        );
    }

    #[test]
    fn the_walks_find_what_the_suites_scan() {
        // A walker that silently returns nothing makes every guard built on it
        // pass. Both walks are sanity-checked at their call sites too; this is
        // the check on the shared implementation.
        let root = root();

        let mut rust = Vec::new();
        rust_sources(&root, &mut rust);
        assert!(rust.len() > 50, "only {} Rust files found", rust.len());
        assert!(
            rust.iter().all(|p| !p.starts_with(root.join("target"))),
            "the walk descended into target/"
        );

        let mut docs = Vec::new();
        markdown_sources(&root.join("docs"), &mut docs);
        assert!(docs.len() > 20, "only {} documents found", docs.len());
    }
}
