//! The weekly check on the pinned intermediates fails when it should (SEC-29).
//!
//! `tn-http` trusts two intermediates as anchors: Sectigo's, because `*.data.gov.tn` does
//! not send it, and TunTrust Services CA, the only anchor for agridata and transport. An
//! anchor is not checked for revocation by a TLS handshake, so
//! `scripts/check-pinned-intermediate.sh` checks both instead, every Monday from
//! `security-scan.yml`. The real CRLs revoke neither, so they can only show the passing
//! case. The failing ones need a CA that revokes its own intermediate, and a certificate
//! about to expire: `fixtures/tls/test-ca/`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

const TEST_ROOT: &str = "0B930ECDB93279DCAC7E19B88C77F5FED8559210C89150B1B0BCE96575593068";

/// Run the script on `anchor` (none when empty) with its inputs given as files; returns
/// exit code and output.
fn check_anchor(anchor: &str, vars: &[(&str, &str)]) -> (i32, String) {
    let mut command = bash();
    command.arg(posix_path(
        &root().join("scripts/check-pinned-intermediate.sh"),
    ));
    if !anchor.is_empty() {
        command.arg(anchor);
    }
    for (name, file) in vars {
        let value = if matches!(*name, "ROOT_SHA256" | "CHECK_FRESHNESS" | "NOW_EPOCH") {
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

/// [`check_anchor`] on the Sectigo pin, whose inputs the other tests override.
fn check(vars: &[(&str, &str)]) -> (i32, String) {
    check_anchor("sectigo", vars)
}

/// The test CA's intermediate and root, which a test completes with a CRL.
const TEST_PIN: [(&str, &str); 3] = [
    ("PIN_FILE", "fixtures/tls/test-ca/intermediate-0BADC0DE.pem"),
    ("ROOT_SHA256", TEST_ROOT),
    ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
];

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

/// The second anchor, TunTrust Services CA, is checked against its own root, recorded on
/// 2026-12-11: TunTrust publishes a bare DER certificate where Sectigo publishes a PKCS#7
/// bundle (review CODE-11).
#[test]
fn the_tuntrust_anchor_passes_against_its_recorded_crl() {
    let (code, text) = check_anchor(
        "tuntrust",
        &[
            ("CRL_FILE", "fixtures/tls/tuntrust-root-crl-2026-12-11.crl"),
            ("ISSUERS_FILE", "fixtures/tls/tuntrust-root-2026-12-11.crt"),
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(
            "pinned tuntrust: serial 601A7C2F6093B7A673DA5F8C9C885F37A75897C0 not revoked"
        ),
        "{text}"
    );
    // Sectigo's root does not vouch for it.
    let (code, text) = check_anchor(
        "tuntrust",
        &[
            ("CRL_FILE", "fixtures/tls/tuntrust-root-crl-2026-12-11.crl"),
            REAL_ISSUERS,
        ],
    );
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("holds no certificate with SHA-256"), "{text}");
}

/// A pin about to expire fails before anything is fetched (review DOC-14). The fixture
/// expired a day after it was made, so it stays "within 180 days" for good.
#[test]
fn a_pin_that_expires_soon_fails_the_check() {
    let (code, text) = check(&[
        ("PIN_FILE", "fixtures/tls/test-ca/expires-soon-0E5D1E.pem"),
        ("ROOT_SHA256", TEST_ROOT),
        ("CRL_FILE", "fixtures/tls/test-ca/revokes-nothing.crl"),
        ("ISSUERS_FILE", "fixtures/tls/test-ca/root.pem"),
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("serial 0E5D1E expires within 180 days"),
        "{text}"
    );
}

/// A fetched CRL past its next update fails; one still current passes, so a date the
/// shell misreads as 0 cannot pass for a stale CRL (review DOC-14). The test CA's CRL is
/// current until 2126; the clock is moved, not the CRL.
#[test]
fn a_stale_crl_fails_the_check() {
    let crl = ("CRL_FILE", "fixtures/tls/test-ca/revokes-nothing.crl");
    // 2026-12-01.
    let mut current = TEST_PIN.to_vec();
    current.extend([crl, ("CHECK_FRESHNESS", "1"), ("NOW_EPOCH", "1796083200")]);
    let (code, text) = check(&current);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("next update Nov 17 05:01:04 2126 GMT"),
        "{text}"
    );

    // 2127-01-02, past the CRL's next update.
    let mut stale = TEST_PIN.to_vec();
    stale.extend([crl, ("CHECK_FRESHNESS", "1"), ("NOW_EPOCH", "4954521600")]);
    let (code, text) = check(&stale);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("the CRL expired at Nov 17 05:01:04 2126 GMT"),
        "{text}"
    );
}

/// Inputs given as files describe one certificate; with no anchor named they would be
/// checked against each anchor's root in turn, so the script refuses.
#[test]
fn inputs_given_as_files_need_one_named_anchor() {
    let (code, text) = check_anchor("", &[REAL_CRL, REAL_ISSUERS]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("apply to one anchor; name it"), "{text}");
}

/// Every certificate tn-http vendors as an anchor is one the script checks: a third
/// would otherwise be trusted, unchecked, as the TunTrust one was (review CODE-11).
#[test]
fn every_vendored_anchor_is_checked() {
    let script = std::fs::read_to_string(root().join("scripts/check-pinned-intermediate.sh"))
        .expect("the script");
    let assets = root().join("crates/tn-http/assets");
    let mut seen = 0;
    for entry in std::fs::read_dir(&assets).expect("tn-http's assets") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy();
        if !name.ends_with(".pem") {
            continue;
        }
        seen += 1;
        assert!(
            script.contains(&format!("crates/tn-http/assets/{name}")),
            "crates/tn-http/assets/{name} is an anchor the weekly check never looks at"
        );
    }
    assert_eq!(seen, 2, "the Sectigo and TunTrust anchors");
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

/// A Windows openssl writes CRLF to a pipe, and a fingerprint ending in `\r` never
/// equals the recorded one (review CODE-09). A shim ahead of the real openssl on `PATH`
/// adds `\r` to every line it prints; the check still passes.
#[test]
fn an_openssl_that_writes_crlf_still_passes() {
    let dir = root().join("target/tmp/crlf-openssl");
    std::fs::create_dir_all(&dir).expect("a shim directory");
    std::fs::write(
        dir.join("openssl"),
        "#!/usr/bin/env bash\n\"$REAL_OPENSSL\" \"$@\" | sed 's/$/\\r/'\nexit \"${PIPESTATUS[0]}\"\n",
    )
    .expect("the shim");
    let shim = posix_path(&dir);
    let script = posix_path(&root().join("scripts/check-pinned-intermediate.sh"));
    let with_shim = |command: &str| {
        let out = bash()
            .arg("-c")
            .arg(format!(
                "chmod +x '{shim}/openssl' && export REAL_OPENSSL=\"$(command -v openssl)\" \
                 && PATH='{shim}':\"$PATH\" {command}"
            ))
            .env("CRL_FILE", posix_path(&root().join(REAL_CRL.1)))
            .env("ISSUERS_FILE", posix_path(&root().join(REAL_ISSUERS.1)))
            .output()
            .expect("bash runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };

    // The shim does what it is for: what openssl prints now ends in CRLF.
    let (code, stdout, stderr) = with_shim("openssl version");
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.ends_with("\r\n"), "the shim adds no CR: {stdout:?}");

    let (code, stdout, stderr) = with_shim(&format!("bash '{script}' sectigo"));
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(
        stdout.contains("serial 397A66CC2756362E0DAA87CA6EABE3B1 not revoked"),
        "{stdout}{stderr}"
    );
}
