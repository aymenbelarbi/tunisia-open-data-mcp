//! The Humanitarian Data Exchange, live (#611).
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test exchange_live -- --ignored --nocapture
//! ```
//!
//! Proves what the recorded answers cannot: the scope still holds at the portal, a download
//! still follows its redirect to the exchange's file store, and the three hosts its files
//! come from still answer with an ordinary certificate. Under 20 requests.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_ckan_client::SearchQuery;
use tn_ckan_server::{
    Downloads, PortalId, PortalProfile, ReadArgs, parsed_file_cache, read_tabular,
};

mod common;

#[tokio::test]
#[ignore = "reads data.humdata.org and the hosts of its files"]
async fn only_tunisia_is_read_and_a_file_of_each_host_opens() {
    let client = common::client(PortalId::Hdx)
        .await
        .expect("data.humdata.org answers");
    let all = client
        .package_search(&SearchQuery {
            rows: 1,
            ..SearchQuery::default()
        })
        .await
        .expect("a search");
    println!("  datasets tagged Tunisia: {}", all.count);
    assert!((100..400).contains(&all.count), "{}", all.count);

    let wider = client
        .package_search(&SearchQuery {
            q: Some("groups:mar OR *:*".to_owned()),
            rows: 0,
            ..SearchQuery::default()
        })
        .await
        .expect("a search");
    assert_eq!(wider.count, all.count, "a query cannot leave the scope");

    let downloads = std::sync::Arc::new(Downloads::new(None));

    // One small CSV on each host a download may reach.
    let profile = PortalProfile::of(PortalId::Hdx);
    for host in [
        "data.humdata.org",
        "firms.modaps.eosdis.nasa.gov",
        "hot.storage.heigit.org",
    ] {
        let mut file = None;
        for start in [0, 50, 100, 150] {
            let page = client
                .package_search(&SearchQuery {
                    rows: 50,
                    start,
                    ..SearchQuery::default()
                })
                .await
                .expect("a page");
            file = page
                .results
                .iter()
                .flat_map(|p| &p.resources)
                .find(|r| {
                    r.format
                        .as_deref()
                        .is_some_and(|f| f.eq_ignore_ascii_case("csv"))
                        && r.url.contains(host)
                        && r.size
                            .as_ref()
                            .and_then(serde_json::Value::as_u64)
                            .is_none_or(|s| s < 2_000_000)
                })
                .map(|r| r.id.clone());
            if file.is_some() {
                break;
            }
        }
        let id = file.unwrap_or_else(|| panic!("no CSV on {host}"));
        println!("  {host}: {id}");
        let args: ReadArgs =
            serde_json::from_value(serde_json::json!({"resource_id": id, "limit": 2}))
                .expect("arguments");
        let read = read_tabular(&client, &profile, &parsed_file_cache(), &downloads, &args)
            .await
            .unwrap_or_else(|e| panic!("{host}: {e}"));
        println!("    {} columns", read.data.columns.len());
        // A fire list of a quiet week has its heading and no row.
        assert!(!read.data.columns.is_empty(), "{host}");
    }
}
