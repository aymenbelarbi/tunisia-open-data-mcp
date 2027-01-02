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
//! # Check the peer's issuer before believing a result
//!
//! Anything that re-terminates TLS substitutes its own chain, and every
//! trust-anchor assertion here then describes the middlebox instead of the
//! portal. That is a real hazard and the reason for the rule below.
//!
//! It is also an explanation that was reached for too quickly. `agridata` and
//! `transport` failed here with `NameConstraintViolation`, the failure was
//! attributed to interception, both tests were ignored, and both portals were
//! recorded as unreachable — for nine days, on no evidence beyond the symptom
//! being consistent with the theory. It was the portals' own chain all along;
//! `tuntrust_chain.rs` reproduces the rejection from a recorded copy of it with
//! no network at all.
//!
//! So: confirm the issuer before concluding anything, in both directions.
//!
//! ```sh
//! openssl s_client -proxy "${HTTPS_PROXY#http://}" -connect <host>:443 -servername <host>
//! ```
//!
//! If the subject and issuer are the portal's, the result is about the portal —
//! whatever else is between you and it.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use url::Url;

// The decision about the control's answer, shared with `unpinned_verdict.rs`, which holds
// it to real error values in the ordinary test run.
#[path = "support/unpinned_verdict.rs"]
mod unpinned_verdict;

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
#[ignore = "opens TLS connections to four government portals; run deliberately"]
async fn pinned_intermediate_lets_us_verify_catalog_data_gov_tn() {
    let client = PortalClient::for_host(
        "catalog.data.gov.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build with the pinned intermediate");

    assert_eq!(client.tls_profile(), TlsProfile::Pinned);

    let url = Url::parse("https://catalog.data.gov.tn/api/3/action/status_show").unwrap();
    let body: serde_json::Value = match client.get_json(&url).await {
        Ok(body) => body,
        // Silence says nothing of the pin. A refused certificate is not an outage and fails.
        Err(error) if error.is_outage() => {
            println!("the portal did not answer ({error}); skipping rather than failing");
            return;
        }
        Err(error) => panic!("verified TLS handshake and status_show should succeed: {error}"),
    };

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
#[ignore = "opens TLS connections to four government portals; run deliberately"]
async fn without_the_pin_the_broken_chain_is_rejected() {
    let client = PortalClient::with_profile(
        TlsProfile::Standard,
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("standard client should build");

    let url = Url::parse("https://catalog.data.gov.tn/api/3/action/status_show").unwrap();
    let result: Result<serde_json::Value, HttpError> = client.get_json(&url).await;

    // The control is a verdict about the pin only when the portal answered. When it did
    // not, the test prints the skip line the drift report counts and returns; a
    // certificate that verifies, or a refusal for another reason, still fails.
    match unpinned_verdict::verdict(&result) {
        unpinned_verdict::Verdict::Rejected => {}
        unpinned_verdict::Verdict::DidNotAnswer(line) => println!("{line}"),
        unpinned_verdict::Verdict::Differs(message) => panic!("{message}"),
    }
}

/// agridata verifies through the vendored TunTrust anchor.
///
/// This test spent its whole life ignored, under a name that asserted the
/// opposite — `agridata_needs_no_pin`, on the standard trust store. It does need
/// one, for a reason unlike `catalog.data.gov.tn`'s: not a missing intermediate,
/// but a `directoryName` name constraint rustls-webpki declines to evaluate, so
/// it refuses the whole chain. `tuntrust_chain.rs` reproduces that offline, and
/// `TlsProfile::TunTrust` supplies an anchor carrying the constraints webpki
/// *can* evaluate — the DNS subtree and the IP exclusions.
///
/// If this starts failing with `NameConstraintViolation`, the constraint set in
/// `tls.rs` has drifted. If it fails with `UnknownIssuer`, the portal changed CA
/// and the vendored certificate needs replacing.
#[tokio::test]
#[ignore = "opens TLS connections to four government portals; run deliberately"]
async fn agridata_verifies_through_the_vendored_tuntrust_anchor() {
    let client = PortalClient::for_host(
        "catalog.agridata.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build");

    assert_eq!(client.tls_profile(), TlsProfile::TunTrust);

    let url = Url::parse("https://catalog.agridata.tn/api/3/action/package_search?rows=0").unwrap();
    let body: serde_json::Value = match client.get_json(&url).await {
        Ok(body) => body,
        Err(error) if error.is_outage() => {
            println!("agridata did not answer ({error}); skipping rather than failing");
            return;
        }
        Err(error) => panic!("agridata should respond: {error}"),
    };
    let count = body
        .pointer("/result/count")
        .and_then(serde_json::Value::as_u64)
        .expect("package_search should report a count");
    assert!(count > 500, "agridata dataset count collapsed to {count}");
}

/// The two portals that serve no TLS at all must work over plain HTTP.
#[tokio::test]
#[ignore = "opens TLS connections to four government portals; run deliberately"]
async fn plaintext_only_portals_are_reachable() {
    let client = PortalClient::for_host(
        "www.openculture.gov.tn",
        HostAllowlist::portal_family(),
        config(),
    )
    .expect("client should build");

    assert_eq!(client.tls_profile(), TlsProfile::PlaintextHttp);

    // The robots file, because it is the page that says what may be read: this catalogue
    // closes `/api/`, and its programs read the open pages (ADR-0040).
    let url = Url::parse("http://www.openculture.gov.tn/robots.txt").unwrap();
    let body = match client.get_bytes(&url).await {
        Ok(body) => body,
        Err(error) if error.is_outage() => {
            println!("openculture did not answer ({error}); skipping rather than failing");
            return;
        }
        Err(error) => panic!("openculture should respond: {error}"),
    };
    let rules = String::from_utf8_lossy(&body);
    assert!(
        rules.lines().any(|line| line.trim() == "Disallow: /api/"),
        "openculture no longer closes `/api/`: ADR-0040 is to be reviewed. Its rules now:\n{rules}"
    );
}

/// Plain HTTP against a TLS-capable host must be refused, not silently downgraded.
#[tokio::test]
#[ignore = "opens TLS connections to four government portals; run deliberately"]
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

/// A site read without encryption is read so because it serves none. The day it serves HTTPS
/// with a certificate that verifies, this fails: a site on the plain HTTP list leaves the list,
/// and the profile of one of the two old portals changes (ADR-0037).
#[tokio::test]
#[ignore = "asks every site that is read without encryption for HTTPS; run deliberately"]
async fn a_host_read_in_the_clear_still_serves_no_https() {
    let portals = ["www.openculture.gov.tn", "dataportal.ins.tn"];
    let mut encrypted = Vec::new();
    for host in portals.iter().chain(tn_http::plain_http::PLAIN_HTTP_HOSTS) {
        // The ordinary checks of a certificate, whatever the host's own profile says.
        let client = PortalClient::with_profile(
            TlsProfile::Standard,
            HostAllowlist::from_hosts([*host]),
            PortalClientConfig {
                retry: tn_http::RetryPolicy::none(),
                ..config()
            },
        )
        .expect("client should build");
        let url = Url::parse(&format!("https://{host}/")).unwrap();
        match client.get_bytes(&url).await {
            // No connection, or one that cannot be trusted: nothing changed.
            Err(
                error @ (HttpError::Transport { .. }
                | HttpError::CertificateRejected { .. }
                | HttpError::CertificateExpired { .. }
                | HttpError::RetryBudgetExhausted { .. }),
            ) => println!("{host}: no HTTPS: {error}"),
            // A page, an error page or a redirect: somebody answered over HTTPS.
            Ok(_) | Err(_) => encrypted.push(*host),
        }
    }
    assert!(
        encrypted.is_empty(),
        "these sites now answer over HTTPS, so read them over it: {encrypted:?}"
    );
}
