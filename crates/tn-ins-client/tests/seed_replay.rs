//! The INS XML fuzz target's inputs, replayed on stable (#304).
//!
//! `fuzz/fuzz_targets/ins_xml.rs` needs a nightly toolchain and libFuzzer. This test runs the
//! same four parsers over the same inputs it is seeded from (`fixtures/ins/` and
//! `fuzz/seeds/ins_xml/`), whole and cut short, so a parser upgrade (quick-xml 0.42 here) is
//! checked against that corpus on every `cargo test`, without a crash. It is a replay, not
//! fuzzing: it finds nothing a new input would.
//!
//! A file is cut at every 37th byte, or at `MAX_CUTS` evenly spread places when that would be
//! more: parsing every 37-byte prefix of the largest fixture (236 kB) reads over a gigabyte
//! per parser and took this test past five minutes in a debug build.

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

/// The most places one file is cut at.
const MAX_CUTS: usize = 400;

/// The distance between two cuts of a file of `len` bytes: 37 bytes, or more for a file that
/// 37 would cut at more than `MAX_CUTS` places. Kept odd, so cuts do not all fall on the same
/// byte of a two-byte character.
fn cut_step(len: usize) -> usize {
    (len / MAX_CUTS + 1).max(37) | 1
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
        for cut in (0..bytes.len()).step_by(cut_step(bytes.len())) {
            run(&String::from_utf8_lossy(&bytes[..cut]));
        }
    }
}

#[test]
fn a_small_file_is_cut_every_37_bytes_and_a_large_one_at_no_more_than_the_cap() {
    assert_eq!(cut_step(0), 37);
    assert_eq!(cut_step(14_000), 37);
    for len in [20_000_usize, 67_236, 235_967, 5_000_000] {
        let cuts = len.div_ceil(cut_step(len));
        assert!(cuts <= MAX_CUTS, "{len} bytes are cut at {cuts} places");
        assert!(
            cuts >= MAX_CUTS / 2,
            "{len} bytes are cut at only {cuts} places"
        );
        assert_eq!(cut_step(len) % 2, 1);
    }
}
