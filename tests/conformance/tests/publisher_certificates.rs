//! The weekly look at the publishers' certificates warns in time (#573).
//!
//! `scripts/check-publisher-certificates.sh` asks each publisher of files for its certificate
//! and says how long it is still good. Here a stand-in for `curl` hands it certificates made
//! for the test, so nothing leaves the machine.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

/// Run the script with a `curl` that answers with `answer`, a shell command. `$PEM` is a
/// certificate good for `days`. The folder of that `curl` goes into `PATH` as the shell names
/// it: a colon ends an entry there, and `D:/a/…` has one.
fn check(name: &str, days: u32, answer: &str) -> (i32, String) {
    let dir = root().join("target/tmp/publisher-certificates").join(name);
    std::fs::create_dir_all(&dir).expect("a folder for the stand-in");
    std::fs::write(dir.join("curl"), format!("#!/usr/bin/env bash\n{answer}\n")).expect("curl");
    let stand_in = posix_path(&dir);
    let script = posix_path(&root().join("scripts/check-publisher-certificates.sh"));
    let out = bash()
        .arg("-c")
        .arg(format!(
            "set -e; cd '{stand_in}'; chmod +x curl; \
             MSYS_NO_PATHCONV=1 openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
               -keyout key.pem -out cert.pem -days {days} -subj /CN=test 2>/dev/null; \
             export PEM=\"$PWD/cert.pem\" PATH=\"$PWD:$PATH\"; \
             bash '{script}' www.example.tn"
        ))
        .output()
        .expect("bash runs");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn a_certificate_good_for_a_month_passes() {
    let (code, text) = check("month", 30, "cat \"$PEM\"");
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("www.example.tn: good until"), "{text}");
}

#[test]
fn a_certificate_with_less_than_two_weeks_left_fails_the_check() {
    let (code, text) = check("ten-days", 10, "cat \"$PEM\"");
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("www.example.tn: runs out within 14 days"),
        "{text}"
    );
}

#[test]
fn a_certificate_curl_refuses_fails_the_check_and_says_why() {
    let (code, text) = check(
        "refused",
        30,
        "echo 'curl: (60) SSL certificate problem: certificate has expired' >&2; exit 60",
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("www.example.tn: refused") && text.contains("certificate has expired"),
        "{text}"
    );
}

/// A site that is down says nothing about its certificate.
#[test]
fn a_site_that_does_not_answer_is_not_a_verdict() {
    let (code, text) = check("silent", 30, "echo 'curl: (28) timed out' >&2; exit 28");
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("www.example.tn: not known"), "{text}");
}

/// Every publisher the client may contact is looked at, and the weekly workflow does it.
#[test]
fn every_publisher_is_looked_at_every_week() {
    let script =
        std::fs::read_to_string(root().join("scripts/check-publisher-certificates.sh")).unwrap();
    for host in tn_http::publisher_hosts()
        .iter()
        .chain(tn_http::geo_hosts())
    {
        assert!(script.contains(host), "{host} is not looked at");
    }
    let workflow =
        std::fs::read_to_string(root().join(".github/workflows/portal-drift.yml")).unwrap();
    assert!(workflow.contains("./scripts/check-publisher-certificates.sh"));
    assert!(workflow.contains("publications_live"));
}
