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

/// One line of each shape the live suites and the error types print with a host in it,
/// including the skip lines of `live_ckan.rs`, `live_tls.rs` and `observations_live.rs`
/// (#491): the three suites that skip when a portal does not answer.
const LOG: &str = "\
test culture_live ... ok
  Fetched from www.openculture.gov.tn over plain HTTP; that portal serves no HTTPS, so the content was not authenticated in transit.
openculture: 328 datasets
9 of 9 intact
catalogue-data.transport.tn: transport failure contacting catalogue-data.transport.tn after 5 attempt(s)
response from catalog.data.gov.tn exceeded the 52428800 byte cap
page from www.environnement.gov.tn was not valid UTF-8
transport failure contacting catalogue-data.transport.tn after 5 attempt(s)
transport did not answer (transport failure contacting catalogue-data.transport.tn after 5 attempt(s)); skipping rather than failing
catalog.data.gov.tn did not answer (transport failure contacting catalog.data.gov.tn after 5 attempt(s)); skipping rather than failing
dataportal.ins.tn did not answer (transport failure contacting dataportal.ins.tn after 5 attempt(s)); skipping rather than failing
dataportal.ins.tn answered GetStructure with IncorrectRequest; skipping rather than failing
agridata did not answer (the certificate of catalog.agridata.tn has run out: invalid peer certificate: certificate expired); skipping rather than failing
skip: rainfall: transport failure contacting data.chc.ucsb.edu after 5 attempt(s)
skip: schools: catalog.data.gov.tn did not answer within 15 s
registre.data.gov.tn presented a certificate this client will not accept: invalid peer certificate: UnknownIssuer
the certificate of registre.data.gov.tn is valid until 2027-04-02
transport failure contacting 127.0.0.1 after 1 attempt(s)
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

/// No connection, or a certificate that has run out: nobody can read the host. A host that
/// answered is never listed, whatever it answered.
#[test]
fn only_a_host_that_nobody_can_read_is_listed() {
    let dark = [
        "catalog.agridata.tn",
        "catalog.data.gov.tn",
        "catalogue-data.transport.tn",
        "data.chc.ucsb.edu",
        "dataportal.ins.tn",
    ];
    assert_eq!(
        unreachable(LOG, None),
        dark,
        "the plain-HTTP success caveat, an oversized response, a non-UTF-8 page, an INS \
         `IncorrectRequest` and a certificate refused for another reason all mean the host \
         answered; each skip line of a host that did not carries the client's own wording"
    );
    if let Some(path) = bsd_tools_path() {
        assert_eq!(
            unreachable(LOG, Some(&path)),
            dark,
            "same answer under the BSD tools macOS ships"
        );
    }
}

/// A skip because the portal answered `IncorrectRequest` names the host and is not an outage:
/// the portal did answer (#491).
#[test]
fn an_incorrect_request_skip_is_not_an_outage() {
    let skipped = "dataportal.ins.tn answered GetStructure with IncorrectRequest; skipping rather than failing\n";
    assert!(unreachable(skipped, None).is_empty());
}

/// The three suites print their skip lines in the form the script counts, and not by
/// printing an error value of their own (#491).
#[test]
fn the_live_suites_print_the_clients_own_wording_when_a_portal_does_not_answer() {
    for support in [
        "crates/tn-http/tests/support/unpinned_verdict.rs",
        "crates/tn-ckan-client/tests/support/no_answer.rs",
        "crates/tn-ins-client/tests/support/no_answer.rs",
    ] {
        let source = std::fs::read_to_string(root().join(support)).expect(support);
        assert!(
            source.contains("did not answer ({error}); skipping rather than failing"),
            "{support} no longer prints the skip line `drift-unreachable.sh` reads: the \
             client's Display, `transport failure contacting <host> after N attempt(s)`, \
             inside `<host> did not answer (...)`"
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
    let title = dir.join("title.txt");
    std::fs::write(&title, "Transport is down\n").expect("title");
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
            .arg("--issue-title")
            .arg(&title)
            .args(["--issue-open", "false"])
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
    assert_eq!(still_dark["open"], true, "a closed record opens");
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
    assert_eq!(answered["action"], "update");
    assert_eq!(answered["open"], false);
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
        "--issue-title drift-title.txt",
        "issues?state=all&labels=portal-unreachable&sort=created&direction=desc&per_page=50",
        // The issue is the one that holds the state, and not the newest with the label.
        "contains(\"<!-- drift-state:begin \")",
        "--issue-open",
        "state: decision.open ? 'open' : 'closed'",
        "steps.coverage.outputs.complete",
        "./scripts/drift-complete.sh drift.log drift-suites.txt",
        "echo \"$2\" >> drift-suites.txt",
        "TOOLS: ${{ steps.tools.outcome }}",
        "removeLabel",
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

/// `scripts/drift-complete.sh` on one log and one suite list; `true` or `false`.
fn complete(log: &str, suites: &str) -> String {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir();
    let log_file = dir.join(format!("tn-drift-complete-{}-{n}.log", std::process::id()));
    let suites_file = dir.join(format!("tn-drift-suites-{}-{n}.txt", std::process::id()));
    std::fs::write(&log_file, log).expect("log");
    std::fs::write(&suites_file, suites).expect("suites");
    let out = bash()
        .arg(posix_path(&root().join("scripts/drift-complete.sh")))
        .arg(posix_path(&log_file))
        .arg(posix_path(&suites_file))
        .output()
        .expect("the script runs");
    let _ = std::fs::remove_file(&log_file);
    let _ = std::fs::remove_file(&suites_file);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A run is complete only when every suite it set out to run finished (review DRIFT-04).
///
/// The check it replaced read `test result:` and the plain text `error: could not
/// compile`. With `CARGO_TERM_COLOR=always`, cargo writes that error with escape sequences
/// between the words, so a build that failed was never seen, and any one suite that
/// printed a result made the whole run "complete": every host a skipped suite would have
/// contacted counted as having answered.
#[test]
fn a_run_is_complete_only_when_every_suite_finished() {
    let suites = "resource_map_live\ntransport_live\nparked_live\n";
    let finished = "test result: ok. 3 passed\n\
        suite resource_map_live finished in 52s (exit 0)\n\
        suite transport_live finished in 93s (exit 0)\n\
        suite parked_live finished in 5s (exit 101)\n";
    assert_eq!(
        complete(finished, suites),
        "true",
        "a failing suite still finished"
    );

    // One suite never ran: cancelled, or the step stopped before it.
    let cut = "suite resource_map_live finished in 52s (exit 0)\n\
        suite transport_live finished in 93s (exit 0)\n";
    assert_eq!(complete(cut, suites), "false");

    // A suite killed by its timeout.
    let timed_out = format!("{finished}SUITE TIMED OUT after 20m: transport_live\n");
    assert_eq!(complete(&timed_out, suites), "false");

    // A build that failed, written as cargo writes it with colour on.
    let coloured = format!(
        "{finished}\u{1b}[1m\u{1b}[91merror\u{1b}[0m\u{1b}[1m:\u{1b}[0m could not compile `tn-ckan-server`\n"
    );
    assert_eq!(complete(&coloured, suites), "false");

    // A list with nothing in it proves nothing.
    assert_eq!(complete(finished, "\n"), "false");
}

/// The parked-portal suite never prints the drift run's outage marker, so a parked host
/// that does not answer is never counted, or escalated, as an outage (review DRIFT-06).
#[test]
fn a_parked_host_that_does_not_answer_is_not_an_outage() {
    let source = std::fs::read_to_string(root().join("tests/conformance/tests/parked_live.rs"))
        .expect("parked_live.rs");
    assert!(
        !source.contains("{error}") && !source.contains("{e}"),
        "parked_live.rs prints an HttpError as it displays itself; a transport error \
         displays as `transport failure contacting <host>`, which the drift run counts \
         as an outage. Print `why(&error)`."
    );
    // And the words `why` uses are not counted.
    let skipped = "registre did not answer https://registre.data.gov.tn/x (no answer after 5 attempts); skipping\n";
    assert!(unreachable(skipped, None).is_empty());
}

/// Every reporting step runs whatever failed before it, and the job fails only at the
/// end (review DRIFT-01, CODE-02).
///
/// The escalation called `core.setFailed` in the middle of the job, and the next step,
/// the pinned-resource drift alert, had no `always()`: once an outage escalated, a drifted
/// map would never have been reported again.
#[test]
fn every_report_is_made_before_the_drift_job_fails() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml");
    let steps: Vec<&str> = workflow.split("\n      - name: ").skip(1).collect();
    let names: Vec<&str> = steps
        .iter()
        .map(|s| s.lines().next().unwrap_or(""))
        .collect();
    let last_two: Vec<&str> = names.iter().rev().take(2).rev().copied().collect();
    assert_eq!(
        last_two,
        [
            "Fail when an outage has escalated",
            "Fail when a live suite failed"
        ],
        "the failing steps must come last: {names:?}"
    );
    for step in steps.iter().skip(2) {
        let name = step.lines().next().unwrap_or("");
        if let Some(condition) = step.lines().find(|l| l.trim_start().starts_with("if: ")) {
            assert!(
                condition.contains("always()"),
                "`{name}` runs only if nothing before it failed: `{}`",
                condition.trim()
            );
        }
    }
    assert!(
        !workflow.contains("core.setFailed"),
        "a step fails the job before the steps after it have reported"
    );
}
