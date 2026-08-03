//! Can the shared client reach the two crawl-only portals?
//!
//! Worth its own probe because `curl` says no and `curl` is not what ships.
//! `tn-http` applies the pinned Sectigo intermediate to `*.data.gov.tn`, which
//! covers `registre.data.gov.tn`, and uses the platform verifier elsewhere —
//! so the client and a bare `curl` can legitimately disagree.
//!
//! ```sh
//! cargo test -p tn-html-crawl --features live-tests --test reachability -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, TlsProfile};
use url::Url;

async fn probe(label: &str, raw: &str) {
    let url = match Url::parse(raw) {
        Ok(u) => u,
        Err(e) => {
            println!("{label:12} bad URL: {e}");
            return;
        }
    };
    let host = url.host_str().unwrap_or_default().to_owned();
    let profile = TlsProfile::for_host(&host);

    let client = match PortalClient::for_host(
        &host,
        HostAllowlist::portal_family(),
        PortalClientConfig::default(),
    ) {
        Ok(c) => c,
        Err(e) => {
            println!("{label:12} client build failed: {e}");
            return;
        }
    };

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
