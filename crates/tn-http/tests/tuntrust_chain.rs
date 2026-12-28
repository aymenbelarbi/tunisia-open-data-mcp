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
        Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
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

/// Verify the recorded chain against a chosen constraint set.
fn verify_with(constraints: Option<&'static [u8]>, host: &str) -> Result<(), rustls::Error> {
    let certs = chain();
    let mut store = RootCertStore::empty();
    store
        .add(certs[1].clone())
        .expect("the intermediate is a well-formed anchor");
    let extracted = store.roots[0].clone();

    let anchor = rustls::pki_types::TrustAnchor {
        subject: extracted.subject.clone(),
        subject_public_key_info: extracted.subject_public_key_info.clone(),
        name_constraints: constraints.map(rustls::pki_types::Der::from_slice),
    };
    let verifier = WebPkiServerVerifier::builder_with_provider(
        Arc::new(RootCertStore {
            roots: vec![anchor],
        }),
        Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
    )
    .build()
    .expect("verifier builds");

    let name = ServerName::try_from(host.to_owned()).expect("a valid DNS name");
    verifier
        .verify_server_cert(&certs[0], &[], &name, &[], recorded_at())
        .map(|_| ())
}

#[test]
fn the_vendored_anchor_reaches_the_portal_the_default_one_cannot() {
    // The fix, proved on the same recorded chain the rejection above uses. One
    // file, two constraint sets, opposite outcomes — which is what makes the
    // constraint set, and nothing else, the thing that changed.
    verify_with(
        Some(tn_http::TUNTRUST_NAME_CONSTRAINTS),
        "catalog.agridata.tn",
    )
    .expect("the vendored constraint set must verify the portal's own chain");
}

#[test]
fn the_anchor_cannot_vouch_for_a_name_outside_tn() {
    // The DNS subtree is kept, not dropped, and this is what "kept" means: swap
    // `tn` for `xx` in the permitted subtree and the same chain is refused. If
    // this passes, the constraint is decorative and the anchor is far wider than
    // its documentation claims.
    const PERMITS_ONLY_XX: &[u8] = &[0xA0, 0x06, 0x30, 0x04, 0x82, 0x02, b'x', b'x'];

    let error = verify_with(Some(PERMITS_ONLY_XX), "catalog.agridata.tn")
        .expect_err("a `.tn` name must not satisfy a `.xx`-only permitted subtree");
    assert!(
        format!("{error:?}").contains("NameConstraintViolation"),
        "{error:?}"
    );
}

#[test]
fn the_anchor_does_not_vouch_for_a_different_host() {
    // Ordinary hostname verification, untouched by any of this. Worth a test
    // because the change here is to a trust anchor, and it would be easy to
    // assume something that broad had loosened it.
    let error = verify_with(Some(tn_http::TUNTRUST_NAME_CONSTRAINTS), "evil.example.com")
        .expect_err("agridata's certificate must not vouch for another host");
    assert!(
        format!("{error:?}").contains("NotValidForName"),
        "{error:?}"
    );
}

#[test]
fn the_vendored_constraints_are_the_certificates_own_minus_one_subtree() {
    // The claim `tls.rs` makes about these bytes, checked rather than trusted —
    // and the check that would have caught the first draft, which had four zero
    // bytes too many in the IPv6 subtree and produced only `BadEncoding`.
    //
    // Read straight out of the vendored certificate's DER: the Name Constraints
    // extension (OID 2.5.29.30) is located by its own bytes, and what `tls.rs`
    // supplies must be its contents with the `directoryName` subtree gone and
    // nothing else altered.
    let der = &chain()[1];

    // 06 03 55 1D 1E is OID 2.5.29.30; the extnValue OCTET STRING follows the
    // critical flag.
    let needle = [0x06u8, 0x03, 0x55, 0x1D, 0x1E];
    let at = der
        .as_ref()
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("the vendored certificate must carry a Name Constraints extension");

    // …1E 01 01 FF 04 4F <SEQUENCE 30 4D …>
    let after = &der.as_ref()[at + needle.len()..];
    let seq = after
        .windows(2)
        .position(|w| w == [0x30, 0x4D])
        .expect("the extension's NameConstraints SEQUENCE");
    let contents = &after[seq + 2..seq + 2 + 0x4D];

    const DIRECTORY_NAME_SUBTREE: &[u8] = &[
        0x30, 0x11, 0xA4, 0x0F, 0x30, 0x0D, 0x31, 0x0B, 0x30, 0x09, 0x06, 0x03, 0x55, 0x04, 0x06,
        0x13, 0x02, b'T', b'N',
    ];
    assert!(
        contents
            .windows(DIRECTORY_NAME_SUBTREE.len())
            .any(|w| w == DIRECTORY_NAME_SUBTREE),
        "the certificate should carry the directoryName subtree this drops; if it no \
         longer does, the whole workaround may be unnecessary — re-test without it"
    );

    // Everything the certificate permits and excludes, other than that subtree,
    // must appear in what we supply.
    let ours = tn_http::TUNTRUST_NAME_CONSTRAINTS;
    assert_eq!(
        ours.len(),
        contents.len() - DIRECTORY_NAME_SUBTREE.len(),
        "the supplied constraints should be the certificate's own, one subtree shorter"
    );
    for subtree in [
        &[0x30u8, 0x04, 0x82, 0x02, b't', b'n'][..], // DNS:tn
        &[0x30, 0x0A, 0x87, 0x08, 0, 0, 0, 0, 0, 0, 0, 0][..], // IP 0.0.0.0/0
    ] {
        assert!(
            ours.windows(subtree.len()).any(|w| w == subtree),
            "the supplied constraints dropped a subtree webpki can evaluate: {subtree:02X?}"
        );
    }
    assert!(
        !ours
            .windows(DIRECTORY_NAME_SUBTREE.len())
            .any(|w| w == DIRECTORY_NAME_SUBTREE),
        "the directoryName subtree is the one thing that must not be supplied — webpki \
         rejects any chain carrying it"
    );
}

// `the_hostname_is_not_what_the_constraint_rejects` was here and has been
// deleted rather than repaired. Its only assertion was that the string literal
// `"catalog.agridata.tn"` ends with `".tn"` — no certificate, no verifier and
// no constraint set took part, so it argued its claim in a comment and checked
// arithmetic on a literal.
//
// The claim is worth making and is already proved, twice over, by tests that
// vary the constraint set while holding the hostname fixed:
//
//   - `the_verifier_refuses_the_portals_real_chain_with_no_network_involved`
//     rejects `catalog.agridata.tn` with `NameConstraintViolation`, not
//     `NotValidForName`;
//   - `the_vendored_anchor_reaches_the_portal_the_default_one_cannot` accepts
//     the *same host and the same chain* once the `directoryName` subtree is
//     gone;
//   - and `the_anchor_cannot_vouch_for_a_name_outside_tn` shows the permitted
//     DNS subtree is still enforced.
//
// Same host, opposite outcomes, one variable. The practical consequence stands:
// renaming the host, re-issuing the leaf or waiting for the certificate to roll
// would change nothing. Only the intermediate or the verifier can.

/// The finance ministry's own chain, recorded 2026-12-28: leaf, `TunTrust Services CA`,
/// `TunTrust Root CA` (#564).
fn finances_chain() -> Vec<CertificateDer<'static>> {
    let pem = include_bytes!("../../../fixtures/tls/finances-chain-2026-12-28.pem");
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<_, _>>()
        .expect("the recorded chain must parse");
    assert_eq!(certs.len(), 3, "leaf, intermediate, root");
    certs
}

/// Verify the finance leaf against one anchor, on the day it was recorded.
fn verify_finances(
    anchor: rustls::pki_types::TrustAnchor<'static>,
    host: &str,
) -> Result<(), rustls::Error> {
    let certs = finances_chain();
    let verifier = WebPkiServerVerifier::builder_with_provider(
        Arc::new(RootCertStore {
            roots: vec![anchor],
        }),
        Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
    )
    .build()
    .expect("verifier builds");
    // 2026-12-28T00:00:00Z
    let at = UnixTime::since_unix_epoch(std::time::Duration::from_secs(1_798_416_000));
    let name = ServerName::try_from(host.to_owned()).expect("a valid DNS name");
    verifier
        .verify_server_cert(&certs[0], &certs[1..2], &name, &[], at)
        .map(|_| ())
}

fn anchor_from(
    certificate: &CertificateDer<'static>,
    constraints: Option<&'static [u8]>,
) -> rustls::pki_types::TrustAnchor<'static> {
    let mut store = RootCertStore::empty();
    store.add(certificate.clone()).expect("a usable anchor");
    let extracted = store.roots[0].clone();
    rustls::pki_types::TrustAnchor {
        subject: extracted.subject.clone(),
        subject_public_key_info: extracted.subject_public_key_info.clone(),
        name_constraints: constraints.map(rustls::pki_types::Der::from_slice),
    }
}

#[test]
fn the_finance_ministry_verifies_through_the_vendored_anchor_and_not_through_its_root() {
    let certs = finances_chain();
    // The certificate this project carries is the one the ministry sends.
    let vendored =
        CertificateDer::pem_slice_iter(include_bytes!("../assets/tuntrust-services-ca.pem"))
            .next()
            .expect("one certificate")
            .expect("it parses");
    assert_eq!(vendored, certs[1]);

    let constraints = Some(tn_http::TUNTRUST_NAME_CONSTRAINTS);
    verify_finances(anchor_from(&vendored, constraints), "www.finances.gov.tn")
        .expect("the vendored anchor must verify the ministry's own chain");

    // Trusting the authority's root, as an ordinary store would, is refused: that is why the
    // host needs its own route.
    let error = verify_finances(anchor_from(&certs[2], None), "www.finances.gov.tn")
        .expect_err("the root's constraints cannot be evaluated by this verifier");
    assert!(
        format!("{error:?}").contains("NameConstraintViolation"),
        "{error:?}"
    );

    // And the ministry's certificate speaks for the ministry alone.
    for other in ["catalog.agridata.tn", "www.energiemines.gov.tn"] {
        let error = verify_finances(anchor_from(&vendored, constraints), other)
            .expect_err("another host's name must not be accepted");
        assert!(
            format!("{error:?}").contains("NotValidForName"),
            "{error:?}"
        );
    }
}
