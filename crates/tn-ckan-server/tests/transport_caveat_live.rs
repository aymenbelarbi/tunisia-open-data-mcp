//! The plaintext caveat, on the path that actually moves bytes.
//!
//! The unit test in `rows::tests` proves `finish` attaches the caveat when it
//! is handed a plain-HTTP URL. It cannot prove that `read_tabular` *hands it
//! one* — and that wiring is precisely what was missing: the caveat keyed off
//! the portal's scheme, so a file downloaded over plain HTTP from a portal
//! served over HTTPS came back with an empty `caveats` array.
//!
//! Only a real call proves the wiring, because the situation only arises from
//! real data: the national catalog is HTTPS and harvests the sector portals,
//! so its resource download URLs point at `http://www.openculture.gov.tn/…`.
//! No fixture would have this shape unless someone already knew to write it.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test transport_caveat_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::CkanClient;
use tn_ckan_server::{
    Downloads, PortalId, PortalProfile, ReadArgs, parsed_file_cache, read_tabular,
};

/// A dataset on the HTTPS national catalog whose file lives on plain-HTTP
/// openculture. Verified 2026-08-03; if it disappears the test says so rather
/// than passing vacuously.
const HARVESTED_XLSX: &str = "ee07f2f5-3105-4540-811d-ca72e7441ac6";

#[tokio::test]
#[ignore = "hits the live national catalog and downloads a file"]
async fn a_harvested_file_fetched_over_plain_http_carries_the_caveat() {
    let profile = PortalProfile::of(PortalId::DataGovTn);
    let Ok(client) = CkanClient::connect(profile.client_config().expect("config")).await else {
        println!("data.gov.tn is not answering; cannot check the download transport");
        return;
    };

    let cache = parsed_file_cache();
    let downloads = std::sync::Arc::new(Downloads::default());
    let envelope = read_tabular(
        &client,
        &profile,
        &cache,
        &downloads,
        &ReadArgs {
            portal: Some(PortalId::DataGovTn),
            resource_id: HARVESTED_XLSX.to_owned(),
            limit: Some(1),
            offset: None,
            sheet: None,
        },
    )
    .await
    .expect("the resource should still be readable");

    println!("source_url : {}", envelope.data.source_url);
    println!("caveats    : {:?}", envelope.caveats);
    println!("warnings   : {:?}", envelope.warnings);

    // The premise. If upstream moves the file to HTTPS this assertion fails
    // loudly, which is the right outcome: the test would otherwise still pass
    // while proving nothing.
    assert!(
        envelope.data.source_url.starts_with("http://"),
        "this resource no longer downloads over plain HTTP ({}), so it can no \
         longer demonstrate the case — find another harvested resource or \
         retire this test",
        envelope.data.source_url
    );

    let host = envelope
        .data
        .source_url
        .trim_start_matches("http://")
        .split('/')
        .next()
        .expect("a host")
        .to_owned();

    assert!(
        envelope.caveats.iter().any(|c| matches!(
            c,
            tn_mcp_common::Caveat::PlaintextTransport { host: h } if *h == host
        )),
        "the file came from {host} over plain HTTP and no caveat said so: {:?}",
        envelope.caveats
    );
    assert!(
        envelope.warnings.iter().any(|w| w.contains(&host)),
        "the caveat has no sentence a model would read: {:?}",
        envelope.warnings
    );
}
