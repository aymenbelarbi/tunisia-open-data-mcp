//! Live TLS verification against the real portals.
//!
//! **This is the most important test in the crate**, and the one thing fixtures cannot
//! prove: that the pinned Sectigo intermediate actually makes `catalog.data.gov.tn`
//! reachable with certificate verification fully enabled.
//!
//! Gated behind the `live-tests` feature and excluded from required CI, because several
//! portals are measurably flaky and would produce false failures. Run deliberately:
//!
//! ```sh
//! cargo test -p tn-http --features live-tests -- --nocapture
//! ```
//!
//! # These tests are sensitive to TLS-intercepting proxies
//!
//! Anything that re-terminates TLS — a corporate middlebox, or the egress proxy used by
//! some CI sandboxes — substitutes its own certificate chain, which makes every
//! trust-anchor assertion here a statement about the proxy rather than about the portal.
//! Measured in one such environment:
//!
//! | Test | Real portal certs visible | Behind a re-terminating proxy |
//! |---|---|---|
//! | pinned / no-pin control | meaningful | meaningful only if that host is passed through |
//! | `agridata_needs_no_pin` | passes | may fail with `NameConstraintViolation` from the *proxy's* CA |
//!
//! Run these against an unintercepted network. Where a result looks like a portal defect,
//! confirm the peer's issuer with
//! `openssl s_client -connect <host>:443 -servername <host>` before believing it.

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use url::Url;

fn config() -> PortalClientConfig {
    PortalClientConfig {
        request_timeout: Duration::from_secs(45),
        ..PortalClientConfig::default()
    }
}

/// The whole reason `tn-http` exists.
///
/// If this fails with a certificate error, the pin has stopped working — either the
/// vendored intermediate expired or the portal changed certificates. Do **not** reach for
/// `danger_accept_invalid_certs`; see `docs/06-runbooks/troubleshooting.md`.
#[tokio::test]
async fn pinned_intermediate_lets_us_verify_catalog_data_gov_tn() {
    let client = PortalClient::for_host(
        "catalog.data.gov.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build with the pinned intermediate");

    assert_eq!(client.tls_profile(), TlsProfile::Pinned);

    let url = Url::parse("https://catalog.data.gov.tn/api/3/action/status_show").unwrap();
    let body: serde_json::Value = client
        .get_json(&url)
        .await
        .expect("verified TLS handshake and status_show should succeed");

    assert_eq!(
        body.get("success").and_then(serde_json::Value::as_bool),
        Some(true)
    );

    // Recon measured CKAN 2.9.7 here. A change is drift worth investigating, not a
    // reason to weaken the assertion.
    let version = body
        .pointer("/result/ckan_version")
        .and_then(serde_json::Value::as_str)
        .expect("status_show should report ckan_version");
    assert_eq!(
        version, "2.9.7",
        "CKAN version drifted — re-run reconnaissance"
    );
}

/// A control: without the pin, the same host must fail to verify.
///
/// This proves the pin is doing the work rather than the chain having quietly been fixed
/// upstream. If this test starts failing, that is *good news* — the portal repaired its
/// chain and the pin can be retired.
#[tokio::test]
async fn without_the_pin_the_broken_chain_is_rejected() {
    let client = PortalClient::with_profile(
        TlsProfile::Standard,
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("standard client should build");

    let url = Url::parse("https://catalog.data.gov.tn/api/3/action/status_show").unwrap();
    let result: Result<serde_json::Value, HttpError> = client.get_json(&url).await;

    match result {
        Err(HttpError::Transport { .. }) => { /* expected: the chain cannot be built */ }
        Err(other) => panic!("expected a transport/TLS failure, got: {other}"),
        Ok(_) => panic!(
            "catalog.data.gov.tn verified WITHOUT the pinned intermediate. \
             The portal appears to have fixed its chain — retire TlsProfile::Pinned and \
             update docs/07-reference/RECON-2026-08.md §2.2."
        ),
    }
}

/// agridata has a valid chain and must work on the standard trust store.
///
/// Ignored by default: this assertion is about trust anchors, so any environment that
/// re-terminates TLS answers it about the middlebox instead. Observed failing with
/// `InvalidCertificate(NameConstraintViolation)` behind one such proxy while succeeding
/// on the same machine with proxy environment variables unset — the portal was never the
/// problem. Run with `--include-ignored` on an unintercepted network.
#[tokio::test]
#[ignore = "trust-anchor assertion; unreliable behind TLS-intercepting proxies"]
async fn agridata_needs_no_pin() {
    let client = PortalClient::for_host(
        "catalog.agridata.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build");

    assert_eq!(client.tls_profile(), TlsProfile::Standard);

    let url = Url::parse("https://catalog.agridata.tn/api/3/action/package_search?rows=0").unwrap();
    let body: serde_json::Value = client
        .get_json(&url)
        .await
        .expect("agridata should respond");
    let count = body
        .pointer("/result/count")
        .and_then(serde_json::Value::as_u64)
        .expect("package_search should report a count");
    assert!(count > 500, "agridata dataset count collapsed to {count}");
}

/// The two portals that serve no TLS at all must work over plain HTTP.
#[tokio::test]
async fn plaintext_only_portals_are_reachable() {
    let client = PortalClient::for_host(
        "www.openculture.gov.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build");

    assert_eq!(client.tls_profile(), TlsProfile::PlaintextHttp);

    let url = Url::parse("http://www.openculture.gov.tn/api/3/action/status_show").unwrap();
    let body: serde_json::Value = client
        .get_json(&url)
        .await
        .expect("openculture should respond");
    let version = body
        .pointer("/result/ckan_version")
        .and_then(serde_json::Value::as_str)
        .expect("status_show should report ckan_version");
    assert_eq!(version, "2.5.3", "openculture CKAN version drifted");
}

/// Plain HTTP against a TLS-capable host must be refused, not silently downgraded.
#[tokio::test]
async fn plaintext_is_refused_for_tls_capable_hosts() {
    let client = PortalClient::for_host(
        "catalog.agridata.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build");

    let url = Url::parse("http://catalog.agridata.tn/api/3/action/status_show").unwrap();
    let err = client
        .get_json::<serde_json::Value>(&url)
        .await
        .expect_err("plain HTTP should be refused here");
    assert!(
        matches!(err, HttpError::PlaintextNotPermitted { .. }),
        "got {err}"
    );
}
