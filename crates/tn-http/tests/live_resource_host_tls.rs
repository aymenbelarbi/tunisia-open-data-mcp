//! Does this client's TLS decision actually work for the hosts nobody has tried?
//!
//! `TlsProfile::for_host` now has a decision on record for all seventeen
//! allowlisted hosts (`tls::tests::TLS_DECISION`), but that table records a
//! *decision*, not a demonstration. Six of its entries said "ordinary chain,
//! not yet exercised" — a polite way of saying nobody has ever pointed this
//! client at that host and watched what happened.
//!
//! That gap is exactly where this project's two worst records came from. A
//! wrong TLS decision does not look like a wrong TLS decision from the outside:
//! it looks like the portal refusing to talk. `catalog.agridata.tn` and
//! `catalogue-data.transport.tn` were written down as refusing the connection
//! for nine days on that basis, and `opendata.interieur.gov.tn` was recorded as
//! needing a crawler nobody could reach.
//!
//! # What this asserts, and what it deliberately does not
//!
//! It asserts one thing: **no allowlisted host fails with
//! [`HttpError::CertificateRejected`]**. That is the failure this client is
//! responsible for and the one that gets misattributed.
//!
//! It does not assert that any host is up. These are third-party government and
//! municipal sites, several of them known-flaky; a 404, a timeout, a refused
//! connection or a 500 is the host's business on the day and says nothing about
//! the trust decision. Those outcomes are printed and passed over, because a
//! test that fails when a commune's website is down teaches everyone to ignore
//! it.
//!
//! Gated behind `live-tests` and `#[ignore]` for the same reason as the
//! characterisation harness: it is real traffic at real public services. One
//! request per host, no concurrency, no retries.
//!
//! ```sh
//! cargo test -p tn-http --features live-tests --test live_resource_host_tls \
//!     -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy};
use url::Url;

/// Hosts whose trust decision has never been exercised, with a path to try.
///
/// The path only has to reach the TLS handshake and get *some* HTTP answer. A
/// 404 from a real server is a complete success for this test's purpose: the
/// certificate verified, which is the entire question.
const UNEXERCISED: &[(&str, &str)] = &[
    ("openbaladiati.tn", "https://openbaladiati.tn/"),
    ("app.openbaladiati.tn", "https://app.openbaladiati.tn/"),
    (
        "www.commune-metouia.gov.tn",
        "https://www.commune-metouia.gov.tn/",
    ),
    (
        "www.commune-jendouba.gov.tn",
        "https://www.commune-jendouba.gov.tn/",
    ),
    (
        "www.marchespublics.gov.tn",
        "https://www.marchespublics.gov.tn/",
    ),
    ("www.cmam.tn", "https://www.cmam.tn/"),
    // Both transport hosts inherit `TunTrust` from the `.transport.tn` suffix
    // rather than from anything anyone verified against them directly. The
    // suffix rule is the reasoning; this is the check.
    ("data.transport.tn", "https://data.transport.tn/"),
    ("s3-data.transport.tn", "https://s3-data.transport.tn/"),
    // Same shape: `Pinned` inherited from `.data.gov.tn`, never exercised here.
    ("registre.data.gov.tn", "https://registre.data.gov.tn/"),
];

fn config() -> PortalClientConfig {
    PortalClientConfig {
        request_timeout: Duration::from_secs(30),
        // No retries: a host that is down should be reported once and quickly,
        // not hammered while everyone waits.
        retry: RetryPolicy::none(),
        ..PortalClientConfig::default()
    }
}

#[tokio::test]
#[ignore = "live: sends one request to each of nine third-party hosts"]
async fn no_allowlisted_host_is_rejected_by_our_own_trust_decision() {
    let mut rejected = Vec::new();

    for (host, url) in UNEXERCISED {
        let client = PortalClient::for_host(host, HostAllowlist::portal_family(), config())
            .unwrap_or_else(|e| panic!("{host}: client should build: {e}"));
        let profile = client.tls_profile();
        let url = Url::parse(url).expect("static URL");

        match client.get_bytes(&url).await {
            Ok(body) => println!("  {host} [{profile:?}] verified — {} bytes", body.len()),
            Err(HttpError::CertificateRejected { .. }) => {
                // The one outcome that is ours rather than theirs.
                println!("  {host} [{profile:?}] CERTIFICATE REJECTED");
                rejected.push(format!("{host} (profile {profile:?})"));
            }
            Err(e) => {
                // Reached the server, or did not reach it for reasons that are
                // not about trust. Either way the decision is not implicated.
                println!(
                    "  {host} [{profile:?}] verified or unreachable, not a trust failure: {e}"
                );
            }
        }
    }

    assert!(
        rejected.is_empty(),
        "this client rejected the certificates of {rejected:?}. That is a decision in \
         `TlsProfile::for_host`, not a portal refusing us — do not record it as one. \
         Confirm the peer's issuer with `openssl s_client` before concluding anything, \
         then fix the profile."
    );
}
