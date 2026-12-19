//! The fixture recorder writes to a scratch directory unless told to replace the committed
//! fixtures (#276). The recorder itself is live-only; the decision it makes is not.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/recorder_destination.rs"]
mod recorder_destination;

use recorder_destination::{committed, destination, scratch};

#[test]
fn a_run_without_the_flag_writes_outside_the_repository() {
    for unset_or_wrong in [
        None,
        Some(""),
        Some("0"),
        Some("true"),
        Some("yes"),
        Some(" 1"),
    ] {
        let target = destination(unset_or_wrong);
        assert_eq!(target, scratch(), "{unset_or_wrong:?}");
        assert!(
            !target.starts_with(committed()) && !target.to_string_lossy().contains("fixtures/ins"),
            "{target:?} is inside the committed fixtures"
        );
    }
}

#[test]
fn only_an_explicit_one_replaces_the_committed_fixtures() {
    assert_eq!(destination(Some("1")), committed());
    assert!(
        committed().join("get_structure.xml").exists(),
        "the committed directory the flag points at is the real one"
    );
}
