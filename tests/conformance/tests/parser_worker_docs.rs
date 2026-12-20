//! The parse worker's limits are written in the document that records their measurement (#370).
//!
//! The memory ceiling and the run limit are constants in `crates/tn-tabular/src/isolation.rs`;
//! `docs/05-architecture/parser-worker.md` states them and the reasoning behind the ceiling. A
//! constant changed without the document, or the other way round, fails here.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;

#[test]
fn the_documented_ceiling_and_run_limit_are_the_constants() {
    let root = tn_conformance::root();
    let code = fs::read_to_string(root.join("crates/tn-tabular/src/isolation.rs")).unwrap();
    // A phrase may wrap across two lines of the Markdown source, so compare on single spaces.
    let doc = fs::read_to_string(root.join("docs/05-architecture/parser-worker.md"))
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let ceiling_mib: u64 = code
        .lines()
        .find_map(|line| {
            line.strip_prefix("pub const MEMORY_CEILING_BYTES: u64 = ")?
                .strip_suffix(" << 20;")?
                .parse()
                .ok()
        })
        .expect("MEMORY_CEILING_BYTES is written as `<MiB> << 20`");
    assert!(
        doc.contains(&format!("**{ceiling_mib} MiB** (`MEMORY_CEILING_BYTES`)")),
        "parser-worker.md must state the ceiling as **{ceiling_mib} MiB** (`MEMORY_CEILING_BYTES`)"
    );
    assert!(
        doc.contains(&format!("resident memory passes {ceiling_mib} MiB")),
        "parser-worker.md must say the worker is killed when its resident memory passes {ceiling_mib} MiB"
    );

    // The deadline is 30 s and the worker is killed two seconds earlier.
    assert!(
        code.contains("Duration::from_secs(PARSE_DEADLINE.as_secs() - 2)"),
        "the run limit is no longer two seconds inside the parse deadline"
    );
    assert!(
        doc.contains("when it runs past 28 seconds"),
        "parser-worker.md must say the worker is killed past 28 seconds"
    );

    // The ADR's bound: never above the parsed-bytes budget (1 GiB).
    assert!(
        ceiling_mib <= 1024,
        "the ceiling passes the parsed-bytes budget"
    );
}
