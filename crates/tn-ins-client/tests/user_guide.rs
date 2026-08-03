//! Fetch the portal's own user guide, before reverse-engineering anything else.
//!
//! Issue #29 says to check the 79-page guide at `/en/UserGuide/Download` *before*
//! reverse-engineering `GetData`, and eight rounds of schema guessing happened
//! without anyone doing so. Reading the vendor's documentation is cheaper than
//! another round of probes that the server answers `Success` to regardless.
//!
//! ```sh
//! cargo test -p tn-ins-client --features live-tests --test user_guide -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

const HOST: &str = "dataportal.ins.tn";

/// Where the guide might be. The first is what the issue records; the rest are
/// the shapes a Prognoz install usually serves it under.
const CANDIDATES: &[&str] = &[
    "http://dataportal.ins.tn/en/UserGuide/Download",
    "http://dataportal.ins.tn/fr/UserGuide/Download",
    "http://dataportal.ins.tn/UserGuide/Download",
    "http://dataportal.ins.tn/en/UserGuide",
];

#[tokio::test]
#[ignore = "hits the live INS portal"]
async fn fetch_the_user_guide() {
    let client = PortalClient::for_host(
        HOST,
        HostAllowlist::portal_family(),
        // The same settings the INS client uses. This portal has been taken
        // down once already in this project by unthrottled probing.
        PortalClientConfig {
            requests_per_second: 2,
            burst: 3,
            ..PortalClientConfig::default()
        },
    )
    .expect("client");

    for raw in CANDIDATES {
        let url = Url::parse(raw).expect("candidate URL");
        match client.get_bytes(&url).await {
            Ok(body) => {
                let kind = sniff(&body);
                println!(
                    "{raw}\n    {} bytes, looks like {kind}",
                    body.len(),
                    kind = kind
                );
                if kind == "pdf" {
                    let path = std::env::temp_dir().join("ins-user-guide.pdf");
                    std::fs::write(&path, &body).expect("write");
                    println!("    saved to {}", path.display());
                    return;
                }
                // An HTML error page is the common outcome; print enough to
                // tell "not found" from "here is a login form".
                let text = String::from_utf8_lossy(&body);
                println!(
                    "    {}",
                    text.chars()
                        .filter(|c| !c.is_control())
                        .take(200)
                        .collect::<String>()
                );
            }
            Err(e) => println!("{raw}\n    FAILED {e}"),
        }
    }
}

/// Identify a payload by its magic bytes rather than by its `Content-Type`.
///
/// This portal serves XML as `text/html` and answers `Endpoint not found` with
/// HTTP 200, so its headers are not evidence of anything.
fn sniff(body: &[u8]) -> &'static str {
    match body {
        b if b.starts_with(b"%PDF") => "pdf",
        b if b.starts_with(b"PK\x03\x04") => "zip or docx",
        b if b.starts_with(b"<?xml") => "xml",
        b if b
            .get(..15)
            .is_some_and(|head| head.eq_ignore_ascii_case(b"<!doctype html>")) =>
        {
            "html"
        }
        b if b.starts_with(b"<") => "markup",
        _ => "unknown",
    }
}
