//! What every fuzz target shares: which failures count.
//!
//! # A panic in a dependency is not a finding; an abort anywhere is
//!
//! The servers already contain a parser's panic: `tn_mcp_common::off_the_workers` turns it
//! into a tool error, and the PDF reader catches its own. What they cannot contain is an
//! abort, a stack overflow or memory exhaustion, which end the process from any thread.
//! Those are what the fuzzers look for, so a panic raised inside a third-party parser is
//! caught and ignored, exactly as production treats it.
//!
//! A panic raised in *this* repository's code is still a crash. The lints deny `panic`,
//! `unwrap` and indexing there, so one reaching this hook is a bug worth a report. So is an
//! `assert!` of a target that does not hold: it says what the code under test promises.
//! libFuzzer's own hook aborts on every panic, so [`contained`] replaces it once.

use std::sync::Once;

static HOOK: Once = Once::new();

/// Run one input through `parse`, catching a dependency's panic and aborting on ours and on
/// an assertion of the target itself.
pub fn contained<R>(parse: impl FnOnce() -> R) {
    HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let ours = info
                .location()
                .is_some_and(|l| {
                    l.file().contains("crates/tn-") || l.file().contains("fuzz_targets/")
                });
            if ours {
                eprintln!("panic in this repository's code or its target: {info}");
                std::process::abort();
            }
        }));
    });
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(parse));
}

/// The limits the servers ship with, scaled down eightfold.
///
/// A byte budget lets a legitimate input cost some multiple of itself: fuzzing measured a
/// PDF page that inflates to 16 MiB peaking at 158 MB. At the shipped 256 MB budget, the
/// 512 MB memory limit the fuzzers run under would flag inputs the servers are meant to
/// accept, and say nothing. At an eighth, crossing 512 MB means an input cost about
/// sixteen times the whole budget, which is a finding. The code paths are the same; only
/// the thresholds move.
pub fn limits() -> tn_tabular::IngestLimits {
    let shipped = tn_tabular::IngestLimits::default();
    tn_tabular::IngestLimits {
        max_input_bytes: shipped.max_input_bytes / 8,
        max_uncompressed_bytes: shipped.max_uncompressed_bytes / 8,
        max_cells: shipped.max_cells / 8,
        max_parsed_bytes: shipped.max_parsed_bytes / 8,
        ..shipped
    }
}
