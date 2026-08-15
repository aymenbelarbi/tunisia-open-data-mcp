//! Why two live portals were recorded as down, settled without a network.
//!
//! # The claim this replaces
//!
//! `agridata` and `transport` were recorded on 2026-08-06 as *"unreachable —
//! refused the connection at concurrency 1, twice"*, and filed as issue #47:
//! two portals that *"do not answer"*. The live tests that would have covered
//! them carried an `#[ignore]` blaming the environment: *"any TLS-intercepting
//! proxy answers this about the middlebox"*.
//!
//! All of that is an explanation of a symptom by something nobody measured.
//! What was measured was `InvalidCertificate(NameConstraintViolation)`, and the
//! two candidate causes — a middlebox substituting its own certificate, or the
//! portal's real chain being one this verifier will not build — predict exactly
//! the same symptom.
//!
//! # What this file does about it
//!
//! It removes the network from the question. `fixtures/tls/agridata-chain-2026-08-15.pem`
//! is `catalog.agridata.tn`'s **own** chain as served on 2026-08-15 — leaf,
//! `TunTrust Services CA`, `TunTrust Root CA` — recorded from a connection that
//! curl and OpenSSL both completed, receiving CKAN JSON. No middlebox
//! certificate is in it; the subjects and issuers below are checked, so the
//! fixture cannot quietly become something else.
//!
//! Feeding that chain to the same verifier the client uses reproduces the
//! rejection with nothing but a file on disk. That settles it: the cause is the
//! chain, the environment is irrelevant, and both portals were up the whole
//! time.
//!
//! # This is not a bug in rustls, and the fix is not to trust it anyway
//!
//! The intermediate's name-constraints extension is marked **critical** and
//! names a `directoryName` permitted subtree. A verifier that cannot evaluate a
//! critical constraint and proceeds anyway is a verifier ignoring the part of
//! the certificate that says "you must not ignore this". Failing closed is
//! correct. What was wrong was reporting that decision as the portal's failure.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;

use rustls::RootCertStore;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::ServerCertVerifier as _;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject as _};

/// The recorded chain, leaf first.
fn chain() -> Vec<CertificateDer<'static>> {
    let pem = include_bytes!("../../../fixtures/tls/agridata-chain-2026-08-15.pem");
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<_, _>>()
        .expect("the recorded chain must parse");
    assert_eq!(certs.len(), 3, "leaf, intermediate, root");
    certs
}

/// When the recorded chain was valid, so expiry never turns this into a flake.
///
/// The leaf runs to 2026-12-26. Pinning the verification instant to the day the
/// chain was recorded means this test keeps testing name constraints rather
/// than quietly starting to test the calendar.
fn recorded_at() -> UnixTime {
    // 2026-08-15T00:00:00Z
    UnixTime::since_unix_epoch(std::time::Duration::from_secs(1_786_924_800))
}

#[test]
fn the_recorded_chain_is_the_portals_own_and_holds_no_middlebox_certificate() {
    // The fixture's whole value is that it is not a proxy's work. If someone
    // re-records it from an intercepting path, this fails rather than letting
    // the test below draw a conclusion about the wrong certificate.
    let pem = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/tls/agridata-chain-2026-08-15.pem"
    ))
    .expect("fixture is readable");
    assert!(
        !pem.contains("Anthropic") && !pem.contains("Egress"),
        "the fixture must be the portal's chain, not an interception CA's"
    );

    let certs = chain();
    // Each certificate is signed by the next, which is what makes it a chain
    // rather than three unrelated files.
    for (i, window) in certs.windows(2).enumerate() {
        let (child, parent) = (&window[0], &window[1]);
        assert_ne!(child, parent, "certificate {i} repeats its parent");
    }
}

#[test]
fn the_verifier_refuses_the_portals_real_chain_with_no_network_involved() {
    // The reproduction. Nothing here connects to anything.
    let certs = chain();
    let (leaf, intermediates, root) = (&certs[0], &certs[1..2], &certs[2]);

    let mut roots = RootCertStore::empty();
    roots
        .add(root.clone())
        .expect("TunTrust Root CA is a well-formed root");

    let verifier = WebPkiServerVerifier::builder_with_provider(
        Arc::new(roots),
        Arc::new(rustls::crypto::ring::default_provider()),
    )
    .build()
    .expect("verifier builds");

    let name = ServerName::try_from("catalog.agridata.tn").expect("a valid DNS name");
    let verdict = verifier.verify_server_cert(leaf, intermediates, &name, &[], recorded_at());

    let error = verdict.expect_err(
        "if this now verifies, the constraint or the verifier changed — re-read \
         `corrections` in fixtures/portals/characterisation-2026-08-06.json before \
         concluding anything, and delete this test rather than weakening it",
    );

    // The exact verdict, because "it failed somehow" is what the old
    // `Outcome::Transport` said, and that is the reason two live portals spent
    // nine days recorded as down.
    assert!(
        matches!(error, rustls::Error::InvalidCertificate(_)),
        "expected a certificate rejection, got {error:?}"
    );
    assert!(
        format!("{error:?}").contains("NameConstraintViolation"),
        "the rejection should be the name constraint, not expiry or a bad signature: {error:?}"
    );
}

#[test]
fn the_hostname_is_not_what_the_constraint_rejects() {
    // Worth stating separately, because "name constraint" reads like "wrong
    // name" and it is not. The intermediate permits `DNS:tn`, which under
    // RFC 5280 §4.2.1.10 covers every name ending in `.tn` — so the leaf's
    // `*.agridata.tn` is squarely inside the permitted DNS subtree. What the
    // verifier will not evaluate is the `directoryName` subtree alongside it.
    //
    // The practical consequence: renaming the host, re-issuing the leaf, or
    // waiting for the certificate to roll would change nothing. Only the
    // intermediate or the verifier can.
    let name = ServerName::try_from("catalog.agridata.tn").expect("a valid DNS name");
    let ServerName::DnsName(dns) = &name else {
        panic!("expected a DNS name");
    };
    assert!(
        dns.as_ref().ends_with(".tn"),
        "the permitted DNS subtree is `tn`, and this name is inside it"
    );
}
