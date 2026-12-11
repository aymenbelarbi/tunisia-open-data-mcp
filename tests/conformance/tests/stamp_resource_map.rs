//! `scripts/stamp-resource-map.sh` dates a pinned resource map only after a live check
//! that ran and passed (TOOL-26; review TEST-01, CORR-09, CORR-08).
//!
//! Every answer read through a map carries its `validated` date, so a date written after a
//! check that did not happen is a false statement in every answer that follows. The script
//! is run here against a copy of the repository layout and a stand-in `cargo` that prints a
//! chosen test log, so each way a run can fail to check anything is tried without a portal.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

use tn_conformance::{bash, posix_path, root};

const BEFORE: &str = "portal = \"openculture\"\nvalidated = \"2026-01-01\"\n";

/// A scratch repository holding the script and an openculture map dated 2026-01-01, and a
/// `bin` directory whose `cargo` prints `log` and exits with `status`.
fn scratch(name: &str, log: &str, status: i32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tn-stamp-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::create_dir_all(dir.join("crates/tn-ckan-server/resources")).unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::copy(
        root().join("scripts/stamp-resource-map.sh"),
        dir.join("scripts/stamp-resource-map.sh"),
    )
    .unwrap();
    std::fs::write(
        dir.join("crates/tn-ckan-server/resources/openculture.toml"),
        BEFORE,
    )
    .unwrap();
    std::fs::write(dir.join("log.txt"), log).unwrap();
    std::fs::write(
        dir.join("bin/cargo"),
        format!(
            "#!/usr/bin/env bash\ncat '{}'\nexit {status}\n",
            posix_path(&dir.join("log.txt"))
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(
            dir.join("bin/cargo"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    dir
}

/// Run the script in `dir` with `args`; the exit code and the map afterwards.
fn stamp(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let path = format!(
        "{}:{}",
        posix_path(&dir.join("bin")),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = bash()
        .arg(posix_path(&dir.join("scripts/stamp-resource-map.sh")))
        .args(args)
        .env("PATH", path)
        .output()
        .expect("the script runs");
    let map = std::fs::read_to_string(dir.join("crates/tn-ckan-server/resources/openculture.toml"))
        .unwrap();
    let _ = std::fs::remove_dir_all(dir);
    (out.status.code(), map)
}

const PASSED: &str = "running 1 test\n9 of 9 intact\ntest the_committed_map_still_matches_the_portal ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out\n";

#[test]
fn a_check_that_ran_and_passed_is_stamped() {
    let (code, map) = stamp(
        &scratch("passed", PASSED, 0),
        &["openculture", "2026-02-01"],
    );
    assert_eq!(code, Some(0));
    assert!(map.contains("validated = \"2026-02-01\""), "{map}");
}

/// cargo exits 0 when the filter matches nothing: no test ran, so nothing was checked.
#[test]
fn a_run_in_which_no_test_ran_is_not_stamped() {
    let log = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out\n";
    let (code, map) = stamp(&scratch("none", log, 0), &["openculture", "2026-02-01"]);
    assert_eq!(code, Some(1));
    assert_eq!(map, BEFORE, "a run that checked nothing dated the map");
}

/// The live test passes early when the portal does not answer.
#[test]
fn a_portal_that_did_not_answer_is_not_stamped() {
    let log = "running 1 test\nopenculture is not answering (timeout); cannot revalidate\ntest result: ok. 1 passed; 0 failed\n";
    let (code, map) = stamp(&scratch("silent", log, 0), &["openculture", "2026-02-01"]);
    assert_eq!(code, Some(1));
    assert_eq!(map, BEFORE);
}

/// A tally with a broken resource is not a validation, whatever the exit code says.
#[test]
fn a_tally_with_a_broken_resource_is_not_stamped() {
    let log = PASSED.replace("9 of 9 intact", "8 of 9 intact");
    let (code, map) = stamp(&scratch("broken", &log, 0), &["openculture", "2026-02-01"]);
    assert_eq!(code, Some(1));
    assert_eq!(map, BEFORE);
}

#[test]
fn a_failing_check_is_not_stamped() {
    let (code, map) = stamp(
        &scratch("failed", "test result: FAILED. 0 passed; 1 failed\n", 101),
        &["openculture"],
    );
    assert_eq!(code, Some(1));
    assert_eq!(map, BEFORE);
}

/// A day the month does not have fails the map's own load check, at startup.
#[test]
fn a_day_the_month_does_not_have_is_refused() {
    for date in ["2026-02-30", "2025-02-29", "2026-04-31"] {
        let (code, map) = stamp(
            &scratch(&format!("impossible-{date}"), PASSED, 0),
            &["openculture", date],
        );
        assert_eq!(code, Some(2), "{date}");
        assert_eq!(map, BEFORE, "{date}");
    }
    let (code, map) = stamp(&scratch("leap", PASSED, 0), &["openculture", "2024-02-29"]);
    assert_eq!(code, Some(0), "a leap day was refused");
    assert!(map.contains("2024-02-29"));
}

/// A date after today would read as "checked today" until the calendar caught up.
#[test]
fn a_date_after_today_is_refused() {
    let (code, map) = stamp(
        &scratch("future", PASSED, 0),
        &["openculture", "2099-01-01"],
    );
    assert_eq!(code, Some(2));
    assert_eq!(map, BEFORE);
}
