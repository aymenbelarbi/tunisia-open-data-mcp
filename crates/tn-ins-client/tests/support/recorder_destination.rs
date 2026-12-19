//! Where the fixture recorder writes (#276).
//!
//! Shared by `record_fixtures.rs`, which is live-only, and `recorder_destination.rs`,
//! which tests the decision offline. Not a test target itself: files in a subdirectory
//! of `tests/` are not compiled on their own.

#![allow(dead_code, unreachable_pub)] // each includer uses part of it

use std::path::{Path, PathBuf};

/// The environment variable that lets a recording run replace the committed fixtures.
pub const OVERWRITE_VARIABLE: &str = "TN_RECORD_OVERWRITE_FIXTURES";

/// The committed fixtures directory.
pub fn committed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ins")
}

/// A scratch directory, outside the repository, that a run writes to by default.
pub fn scratch() -> PathBuf {
    std::env::temp_dir().join("tn-ins-recorded-fixtures")
}

/// Where a run writes, given the value of [`OVERWRITE_VARIABLE`].
///
/// The committed fixtures only when the value is exactly `1`; anything else, including
/// `true`, `yes` and unset, is the scratch directory. A recording replaces files that
/// tests assert on, so it is something a maintainer asks for by name.
pub fn destination(overwrite: Option<&str>) -> PathBuf {
    if overwrite == Some("1") {
        committed()
    } else {
        scratch()
    }
}
