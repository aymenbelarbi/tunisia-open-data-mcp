//! #205: a changed listing or dataset page on the interior ministry's portal is a typed
//! `shape_changed` failure, a drift signal in the server's counters, and an incomplete
//! refresh, as it already was for the environment ministry's page.
//!
//! The pages are the recorded fixtures with their markup broken, served from a local socket.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::{Read as _, Write as _};

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{InterieurClient, InterieurMcpServer, SearchArgs};

fn serve(page: String) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0_u8; 4096];
            let _ = stream.read(&mut buf);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                page.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(page.as_bytes());
        }
    });
    addr
}

fn server_over(page: String) -> InterieurMcpServer {
    let addr = serve(page);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([addr.to_string()]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client");
    let client = InterieurClient::over(
        http,
        url::Url::parse(&format!("http://{addr}/")).expect("url"),
    );
    InterieurMcpServer::over(client)
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    )
    .expect("fixture")
}

#[tokio::test]
async fn a_listing_whose_markup_changed_is_shape_changed_with_a_drift_signal() {
    // The title links are what the listing parser anchors on; renaming their path is a
    // redesign as far as it can tell, and the page still looks like a listing.
    let page = fixture("interieur-listing-2026-08-15.html").replace("/catalog/", "/notice/");
    let server = server_over(page);
    let Err(failure) = server
        .search_interior_datasets(Parameters(SearchArgs::default()))
        .await
    else {
        panic!("a listing with no rows is not an empty catalogue");
    };
    assert_eq!(
        format!("{:?}", failure.kind()),
        "UpstreamRejected",
        "{failure:?}"
    );
    assert!(failure.to_string().contains("drift signal"), "{failure}");
    let counted = server.metrics().snapshot();
    assert_eq!(counted.drift_signals, 1, "{counted:?}");
    assert_eq!(counted.cache_incomplete_refreshes, 1, "{counted:?}");
}

#[tokio::test]
async fn a_division_join_that_cannot_read_its_pages_signals_once_however_often_it_is_asked() {
    // One page answers every path, so the join is handed pages with the wrong columns: the
    // case where some datasets answered and `assemble` still refused.
    let server = server_over(fixture("interieur-delegations-counted-2026-08-17.html"));
    for _ in 0..3 {
        let _ = server
            .get_administrative_divisions(Parameters(tn_html_crawl::DivisionArgs {
                governorate: None,
                include_delegation_names: None,
            }))
            .await;
    }
    let counted = server.metrics().snapshot();
    assert_eq!(counted.drift_signals, 1, "{counted:?}");
}
