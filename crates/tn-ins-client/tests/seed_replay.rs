//! The INS XML fuzz target's inputs, replayed on stable (#304).
//!
//! `fuzz/fuzz_targets/ins_xml.rs` needs a nightly toolchain and libFuzzer. This test runs the
//! same four parsers over the same inputs it is seeded from (`fixtures/ins/` and
//! `fuzz/seeds/ins_xml/`), whole and cut at every 37th byte, so a parser upgrade (quick-xml
//! 0.42 here) is checked against that corpus on every `cargo test`, without a crash. It is a
//! replay, not fuzzing: it finds nothing a new input would.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["fixtures/ins", "fuzz/seeds/ins_xml"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "xml") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// What the target runs on one input. A parser may refuse it; it may not panic.
fn run(text: &str) {
    let _ = tn_ins_client::parse_structure(text);
    let _ = tn_ins_client::parse_dimension_elements(text)
        .map(|dimension| (dimension.len(), dimension.search("n", 5).total_matched));
    let _ = tn_ins_client::parse_series(text);
    let _ = tn_ins_client::parse_borders(text);
}

#[test]
fn the_seed_corpus_replays_without_a_panic() {
    let files = corpus();
    assert!(
        files.len() >= 10,
        "the corpus is missing: {} files",
        files.len()
    );
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let whole = String::from_utf8_lossy(&bytes);
        run(&whole);
        for cut in (0..bytes.len()).step_by(37) {
            run(&String::from_utf8_lossy(&bytes[..cut]));
        }
    }
}
