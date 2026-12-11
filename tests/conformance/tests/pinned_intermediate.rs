//! The weekly check on the pinned Sectigo intermediate fails when it should (SEC-29).
//!
//! `tn-http` trusts that intermediate as an anchor, because `*.data.gov.tn` does not send
//! it. An anchor is not checked for revocation by a TLS handshake, so
//! `scripts/check-pinned-intermediate.sh` checks it instead, every Monday from
//! `security-scan.yml`. Sectigo's real CRL revokes one certificate, and not this one, so
//! it can only show the passing case. The failing ones need a CA that revokes its own
//! intermediate: `fixtures/tls/test-ca/`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

const TEST_ROOT: &str = "0B930ECDB93279DCAC7E19B88C77F5FED8559210C89150B1B0BCE96575593068";

/// Run the script with its inputs given as files; returns exit code and output.
fn check(vars: &[(&str, &str)]) -> (i32, String) {
    let mut command = bash();
    command.arg(posix_path(
        &root().join("scripts/check-pinned-intermediate.sh"),
    ));
    for (name, file) in vars {
        let value = if *name == "ROOT_SHA256" {
            (*file).to_owned()
        } else {
            posix_path(&root().join(file))
        };
        command.env(name, value);
    }
    let out = command.output().expect("the script runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

const REAL_CRL: (&str, &str) = ("CRL_FILE", "fixtures/tls/sectigo-r46-crl-2026-12-11.crl");
const REAL_ISSUERS: (&str, &str) = (
    "ISSUERS_FILE",
    "fixtures/tls/sectigo-r46-issuers-2026-12-11.pem",
);

#[test]
fn the_pinned_intermediate_passes_against_sectigos_recorded_crl() {
    let (code, text) = check(&[REAL_CRL, REAL_ISSUERS]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("serial 397A66CC2756362E0DAA87CA6EABE3B1 not revoked"),
        "{text}"
    );
}

#[test]
fn a_revoked_intermediate_fails_the_check() {
    let (code, text) = check(&[
        ("PIN_FILE", "fixtures/tls/test-ca/intermediate-0BADC0DE.pem"),
        ("ROOT_SHA256", TEST_ROOT),
        ("CRL_FILE", "fixtures/tls/test-ca/revokes-0BADC0DE.crl"),
        ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("serial 0BADC0DE is REVOKED"), "{text}");

    // The same intermediate, with a CRL that revokes nothing, passes: the failure above
    // is the serial, not the fixture.
    let (code, text) = check(&[
        ("PIN_FILE", "fixtures/tls/test-ca/intermediate-0BADC0DE.pem"),
        ("ROOT_SHA256", TEST_ROOT),
        ("CRL_FILE", "fixtures/tls/test-ca/revokes-nothing.crl"),
        ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
    ]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_crl_or_a_root_that_is_not_the_right_one_fails_the_check() {
    // A bundle without the expected root: the download names Sectigo, the fingerprint
    // decides.
    let (code, text) = check(&[
        REAL_CRL,
        ("ROOT_SHA256", TEST_ROOT),
        ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("is not signed by the root"), "{text}");

    // A CRL from another CA says nothing about this intermediate.
    let (code, text) = check(&[
        ("PIN_FILE", "fixtures/tls/test-ca/intermediate-0BADC0DE.pem"),
        ("ROOT_SHA256", TEST_ROOT),
        REAL_CRL,
        ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("the CRL is not signed by the root"), "{text}");

    // The real pin against a bundle that lacks its root.
    let (code, text) = check(&[REAL_CRL, ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem")]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("holds no certificate with SHA-256"), "{text}");
}

/// The script runs where it can see the network: weekly, in the security scan.
#[test]
fn the_security_scan_runs_the_check() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/security-scan.yml"))
        .expect("security-scan.yml");
    assert!(
        workflow.contains("scripts/check-pinned-intermediate.sh"),
        "security-scan.yml no longer runs the pinned-intermediate check"
    );
    // A run that skipped the check must not close the issue a failed check opened
    // (review DRIFT-02): the report returns before its close branch when it did.
    let report = workflow
        .split_once("\n  report:\n")
        .map(|(_, rest)| rest)
        .expect("a report job");
    let guard = report
        .find("process.env.PINNED === 'skipped'")
        .expect("the report checks whether the pin check ran");
    let close = report
        .find("state: 'closed'")
        .expect("the report closes the issue");
    assert!(
        guard < close,
        "the report can close the issue before checking that the pin check ran"
    );
}
