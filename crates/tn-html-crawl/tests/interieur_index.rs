//! #340: the crawled catalogue index is de-duplicated by slug, compared with the total the
//! portal states, and says when the page cap ended the crawl.
//!
//! One recorded listing page answers every page request, which is the worst case of a row
//! that is listed on several pages: ten distinct slugs, repeated.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic
)]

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

fn listing_stating(total: usize) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join("interieur-listing-2026-08-15.html"),
    )
    .expect("fixture")
    .replace(
        "enregistrement(s) sur <strong>210</strong>",
        &format!("enregistrement(s) sur <strong>{total}</strong>"),
    )
}

async fn search(server: &InterieurMcpServer) -> serde_json::Value {
    let answer = server
        .search_interior_datasets(Parameters(SearchArgs::default()))
        .await
        .expect("the index builds");
    serde_json::to_value(&answer.0).expect("serialises")
}

fn caveat_text(json: &serde_json::Value) -> String {
    json["caveats"].to_string()
}

#[tokio::test]
async fn a_slug_listed_on_every_page_is_indexed_once_and_matched_once() {
    // Stated 210: the crawl reads 21 pages, each the same ten rows.
    let json = search(&server_over(listing_stating(210))).await;
    assert_eq!(json["data"]["total_in_catalogue"], 10, "{json}");
    assert_eq!(
        json["data"]["matched"], 10,
        "a repeated slug is not counted twice"
    );
    let slugs: Vec<&str> = json["data"]["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["slug"].as_str().unwrap())
        .collect();
    let distinct: std::collections::BTreeSet<_> = slugs.iter().collect();
    assert_eq!(slugs.len(), distinct.len(), "{slugs:?}");
}

#[tokio::test]
async fn a_row_count_that_differs_from_the_stated_total_names_both_figures() {
    let json = search(&server_over(listing_stating(210))).await;
    // `total_in_catalogue` is the rows read; the portal's figure is beside it.
    assert_eq!(json["data"]["total_in_catalogue"], 10);
    assert_eq!(json["data"]["stated_total"], 210);
    let caveats = caveat_text(&json);
    assert!(
        caveats.contains("states 210 datasets and the crawl indexed 10"),
        "{caveats}"
    );
}

#[tokio::test]
async fn a_complete_crawl_has_no_coverage_caveat() {
    // One page of ten, stated ten.
    let json = search(&server_over(listing_stating(10))).await;
    assert_eq!(json["data"]["total_in_catalogue"], 10);
    assert_eq!(json["data"]["stated_total"], 10);
    let caveats = caveat_text(&json);
    assert!(!caveats.contains("crawl indexed"), "{caveats}");
    assert!(!caveats.contains("not fully read"), "{caveats}");
}

#[tokio::test]
async fn a_crawl_stopped_by_the_page_cap_says_the_catalogue_was_not_fully_read() {
    // 700 datasets need 70 pages; the crawl reads 60.
    let json = search(&server_over(listing_stating(700))).await;
    assert_eq!(json["data"]["stated_total"], 700);
    let caveats = caveat_text(&json);
    assert!(caveats.contains("not fully read"), "{caveats}");
    assert!(caveats.contains("700"), "{caveats}");
}
