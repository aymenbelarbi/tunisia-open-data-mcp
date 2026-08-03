//! Fetch the portal's own API description pages.
//!
//! The 79-page user guide (issue #29) shows a screenshot of an in-portal page
//! titled "About API", with a worked `GetData` example and sibling pages for
//! Get Data, Get Data Borders, Get Data Structure, Get Dimension Elements and a
//! Query Builder. That page is authoritative in a way eight rounds of schema
//! guessing were not, so it is worth finding the live version.
//!
//! ```sh
//! cargo test -p tn-ins-client --features live-tests --test api_pages -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

const HOST: &str = "dataportal.ins.tn";

/// Paths the "API" navigation tab might resolve to.
const CANDIDATES: &[&str] = &[
    "http://dataportal.ins.tn/en/Api",
    "http://dataportal.ins.tn/en/API",
    "http://dataportal.ins.tn/en/AboutApi",
    "http://dataportal.ins.tn/en/Api/AboutApi",
    "http://dataportal.ins.tn/en/Api/GetData",
    "http://dataportal.ins.tn/en/Api/QueryBuilder",
    "http://dataportal.ins.tn/en/Developers",
];

fn client() -> PortalClient {
    PortalClient::for_host(
        HOST,
        HostAllowlist::portal_family(),
        PortalClientConfig {
            requests_per_second: 2,
            burst: 3,
            ..PortalClientConfig::default()
        },
    )
    .expect("client")
}

#[tokio::test]
#[ignore = "hits the live INS portal"]
async fn find_the_api_description_page() {
    let client = client();
    let directory = std::env::temp_dir().join("ins-api-pages");
    std::fs::create_dir_all(&directory).expect("scratch directory");

    for raw in CANDIDATES {
        let url = Url::parse(raw).expect("candidate URL");
        match client.get_bytes(&url).await {
            Ok(body) => {
                let text = String::from_utf8_lossy(&body);
                // The signal is the example itself, not the status: this portal
                // answers 200 for pages that do not exist.
                let interesting = ["QueryMessage", "DataWhere", "SourceId", "Query Builder"]
                    .iter()
                    .filter(|needle| text.contains(*needle))
                    .count();
                println!(
                    "{raw}\n    {} bytes, {interesting}/4 schema markers",
                    body.len()
                );
                if interesting > 0 {
                    let name = raw.rsplit('/').next().unwrap_or("page");
                    let path = directory.join(format!("{name}.html"));
                    std::fs::write(&path, &body).expect("write");
                    println!("    saved to {}", path.display());
                }
            }
            Err(e) => println!("{raw}\n    FAILED {e}"),
        }
    }
    println!("\nSaved pages are under {}", directory.display());
}
