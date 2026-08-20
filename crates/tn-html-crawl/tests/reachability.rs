//! Can the shared client reach the two crawl-only portals?
//!
//! Worth its own probe because `curl` says no and `curl` is not what ships.
//! `tn-http` applies the pinned Sectigo intermediate to `*.data.gov.tn`, which
//! covers `registre.data.gov.tn`, and uses the platform verifier elsewhere —
//! so the client and a bare `curl` can legitimately disagree.
//!
//! # What this asserts, and what it deliberately does not
//!
//! This was a reconnaissance script wearing `#[test]`: every failure path was a
//! `println!`, so it passed whether four portals answered or none did — and a
//! green tick said a program had run, not that anything held.
//!
//! Reachability itself still cannot be asserted. These are ministry websites,
//! two of them measurably flaky, and a probe that fails when one is down is a
//! probe nobody runs twice. The printed table is the output, and it is meant to
//! be read.
//!
//! What *is* asserted is the half that has nothing to do with the network:
//! **every host probed here is one `HostAllowlist::portal_family()` permits,
//! and a client can be built for it.** Both hold with the cable unplugged.
//!
//! The two are asserted separately, because the first draft of this assumed one
//! implied the other and it does not: `PortalClient::for_host` takes the
//! allowlist but only stores it — enforcement is in `check`, at request time —
//! so a client builds happily for a host the family would refuse. Probing a
//! host outside the allowlist was tried, and the client built. The membership
//! check is therefore its own assertion rather than a consequence of the
//! constructor's.
//!
//! ```sh
//! cargo test -p tn-html-crawl --features live-tests --test reachability -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, TlsProfile};
use url::Url;

async fn probe(label: &str, raw: &str) {
    // A URL this file spells wrong is this file's bug, not a finding about a
    // portal, so it fails rather than printing.
    let url = Url::parse(raw).unwrap_or_else(|e| panic!("{label}: `{raw}` is not a URL: {e}"));
    let host = url.host_str().unwrap_or_default().to_owned();
    let profile = TlsProfile::for_host(&host);

    // Asserted, not printed, and needing no network. A host this file probes
    // that the family would refuse is a defect in one of the two lists, and
    // `get_bytes` below would report it as the portal's fault.
    let allowlist = HostAllowlist::portal_family();
    assert!(
        allowlist.permits(&host),
        "{label}: `{host}` is not in `HostAllowlist::portal_family()`, so every request \
         to it is refused before it leaves this process. Nothing was contacted; this is \
         the allowlist or this file's target list, not the portal."
    );

    let client = PortalClient::for_host(&host, allowlist, PortalClientConfig::default())
        .unwrap_or_else(|e| {
            panic!(
                "{label}: no client can be built for `{host}` ({profile:?}): {e}. \
             This is the allowlist or the TLS profile table, not the portal — \
             nothing was contacted."
            )
        });

    match client.get_bytes(&url).await {
        Ok(body) => println!(
            "{label:12} {profile:?}  OK  {} bytes  {}",
            body.len(),
            String::from_utf8_lossy(&body)
                .chars()
                .filter(|c| !c.is_control())
                .take(70)
                .collect::<String>()
        ),
        Err(e) => println!("{label:12} {profile:?}  FAILED  {e}"),
    }
}

#[tokio::test]
#[ignore = "hits live portals"]
async fn which_crawl_portals_are_reachable() {
    // The pin covers `*.data.gov.tn`, so this one may work where curl does not.
    probe("registre", "https://registre.data.gov.tn/").await;
    // Recon recorded plain HTTP; it now redirects to HTTPS.
    probe(
        "interieur",
        "http://opendata.interieur.gov.tn/fr/datas/index",
    )
    .await;
    probe(
        "interieur-s",
        "https://opendata.interieur.gov.tn/fr/datas/index",
    )
    .await;
    // Control: known reachable.
    probe(
        "openculture",
        "http://www.openculture.gov.tn/api/3/action/status_show",
    )
    .await;
}
