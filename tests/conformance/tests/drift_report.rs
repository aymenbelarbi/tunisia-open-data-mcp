//! What the weekly portal-drift report calls unreachable.
//!
//! The report decides which portals "did not answer" by reading the run's log,
//! and it once read the wrong lines. The extraction was `(contacting|from) <host>`
//! inline in `portal-drift.yml`, and `from` matched the *success* caveat
//! `Fetched from <host> over plain HTTP`, which a portal serving no HTTPS earns on
//! every answer. www.openculture.gov.tn was reported unreachable on runs where all
//! nine of its pinned resources validated (job 137863094173: "9 of 9 intact"), and
//! issue #66 was opened on it.
//!
//! The extraction now lives in `scripts/drift-unreachable.sh`, and this suite runs
//! it against a log holding every line shape that names a host: the one that means
//! unreachable and the three that mean the host answered.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_conformance::{bash, bsd_tools_path, posix_path, root};

/// One line of each shape the live suites and the error types print with a host in it.
const LOG: &str = "\
test culture_live ... ok
  Fetched from www.openculture.gov.tn over plain HTTP; that portal serves no HTTPS, so the content was not authenticated in transit.
openculture: 328 datasets
9 of 9 intact
catalogue-data.transport.tn: transport failure contacting catalogue-data.transport.tn after 5 attempt(s)
response from catalog.data.gov.tn exceeded the 52428800 byte cap
page from www.environnement.gov.tn was not valid UTF-8
transport failure contacting catalogue-data.transport.tn after 5 attempt(s)
";

fn unreachable(log: &str, path: Option<&std::ffi::OsStr>) -> Vec<String> {
    // One file per call: the tests in this binary run in parallel, and a shared
    // name let one delete another's fixture mid-read.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!(
        "tn-drift-{}-{}.log",
        std::process::id(),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    std::fs::write(&file, log).expect("write the fixture log");
    let mut command = bash();
    command
        .arg(posix_path(&root().join("scripts/drift-unreachable.sh")))
        .arg(posix_path(&file));
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let out = command.output().expect("the script runs");
    let _ = std::fs::remove_file(&file);
    assert!(
        out.status.success(),
        "drift-unreachable.sh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Only a transport failure makes a host unreachable; a host that answered never is.
#[test]
fn only_a_transport_failure_makes_a_host_unreachable() {
    assert_eq!(
        unreachable(LOG, None),
        vec!["catalogue-data.transport.tn".to_owned()],
        "the plain-HTTP success caveat, an oversized response and a non-UTF-8 page all \
         mean the host answered"
    );
    if let Some(path) = bsd_tools_path() {
        assert_eq!(
            unreachable(LOG, Some(&path)),
            vec!["catalogue-data.transport.tn".to_owned()],
            "same answer under the BSD tools macOS ships"
        );
    }
}

/// A run in which every portal answered reports nothing, and exits cleanly.
#[test]
fn a_clean_log_reports_nothing() {
    assert!(unreachable("test culture_live ... ok\n9 of 9 intact\n", None).is_empty());
}

/// The workflow uses the script rather than a copy of the pattern.
#[test]
fn the_drift_workflow_calls_the_script() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml");
    assert!(
        workflow.contains("scripts/drift-unreachable.sh"),
        "portal-drift.yml no longer calls scripts/drift-unreachable.sh, so the pattern this \
         suite holds to a fixture is not the one the report uses"
    );
    assert!(
        !workflow.contains("(contacting|from)"),
        "portal-drift.yml carries its own copy of the old pattern, whose `from` matched a \
         success message"
    );
}

/// The step that keeps count: the binary the workflow runs, fed the files the workflow
/// writes, decides what `tn_conformance::drift`'s tests say it should (CI-05).
///
/// The seed is the transport outage as #66 recorded it: first failed run on 2026-10-12,
/// nine runs in a row by 2026-12-07.
#[test]
fn the_binary_the_workflow_runs_keeps_count_and_escalates() {
    let dir = std::env::temp_dir().join(format!("tn-drift-state-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let body = dir.join("issue.md");
    let hosts = dir.join("unreachable.txt");
    std::fs::write(
        &body,
        "Written by a person.\n\n<!-- drift-state:begin \
         {\"catalogue-data.transport.tn\":{\"since\":\"2026-10-12\",\"runs\":9}} -->\n\
         <!-- drift-state:end -->",
    )
    .expect("body");
    let decide = |unreachable: &str, complete: &str| {
        std::fs::write(&hosts, unreachable).expect("hosts");
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_drift-state"))
            .args(["--today", "2026-12-14", "--unreachable"])
            .arg(&hosts)
            .args([
                "--complete",
                complete,
                "--run-url",
                "https://example.invalid/1",
            ])
            .arg("--issue-body")
            .arg(&body)
            .output()
            .expect("drift-state runs");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).expect("JSON")
    };

    let still_dark = decide("catalogue-data.transport.tn\n", "true");
    assert_eq!(still_dark["action"], "update");
    assert_eq!(still_dark["fail"], true);
    assert_eq!(
        still_dark["title"],
        "Portal drift: catalogue-data.transport.tn unverified for 10 weeks"
    );
    assert!(
        still_dark["body"]
            .as_str()
            .is_some_and(|b| b.starts_with("Written by a person.") && b.contains("\"runs\":10"))
    );

    let answered = decide("", "true");
    assert_eq!(answered["action"], "close");
    assert_eq!(answered["fail"], false);

    // A run that could not tell keeps the count where it was.
    let unsure = decide("", "false");
    assert_eq!(unsure["action"], "update");
    assert!(
        unsure["body"]
            .as_str()
            .is_some_and(|b| b.contains("\"runs\":9"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The workflow feeds the binary what the coverage step found, and signs nothing
/// (ISS-24: the bot's comments were signed as if an assistant had written them).
#[test]
fn the_drift_workflow_keeps_count_through_the_binary_and_signs_nothing() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml");
    for wiring in [
        "> drift-unreachable.txt",
        "--bin drift-state",
        "--unreachable drift-unreachable.txt",
        "steps.coverage.outputs.complete",
        "core.setFailed",
        "chain complete: yes",
    ] {
        assert!(
            workflow.contains(wiring),
            "portal-drift.yml lost `{wiring}`"
        );
    }
    assert!(
        !workflow.contains("Generated by"),
        "portal-drift.yml signs what the bot posts"
    );
}
