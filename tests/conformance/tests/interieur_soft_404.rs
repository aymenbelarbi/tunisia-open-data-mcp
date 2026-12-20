//! A page the Interior portal refuses is never cached (#293), and a spanned table reaches the
//! caller with its caveats (#292).
//!
//! The portal answers an unknown slug with HTTP 200 and its home page. The refusal used to
//! run after the page was cached, so a wrong or not-yet-published slug kept answering "not
//! found" for the cache window. The check now runs inside the refresh, so nothing is stored.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// A loopback upstream serving `body` for every request; returns its base URL and a request count.
async fn upstream(body: Vec<u8>) -> (String, Arc<Mutex<usize>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let count = Arc::new(Mutex::new(0_usize));
    let seen = Arc::clone(&count);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&seen);
            let body = body.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    if request.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                *seen.lock().unwrap() += 1;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (base, count)
}

fn loopback_http(base: &str) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(20),
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_slug_leaves_nothing_in_the_page_cache() {
    let (base, asked) = upstream(fixture(
        "crates/tn-html-crawl/fixtures/interieur-soft-404-2026-08-15.html",
    ))
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let get = || {
        server.get_interior_dataset(Parameters(tn_html_crawl::DatasetArgs {
            slug: "not-published-yet".to_owned(),
            ..Default::default()
        }))
    };

    assert!(get().await.is_err(), "the home page is refused");
    let after_first = *asked.lock().unwrap();
    assert_eq!(after_first, 1);
    assert!(get().await.is_err(), "still refused");
    assert_eq!(
        *asked.lock().unwrap(),
        2,
        "the second request went upstream again because the refused page was not cached"
    );
}

/// Run `get_interior_dataset` against a loopback upstream serving `body` and return its caveat text.
async fn caveat_text_for(body: Vec<u8>) -> (serde_json::Value, String) {
    let (base, _asked) = upstream(body).await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let envelope = server
        .get_interior_dataset(Parameters(tn_html_crawl::DatasetArgs {
            slug: "spanned".to_owned(),
            ..Default::default()
        }))
        .await
        .expect("the page is a dataset")
        .0;
    let json = serde_json::to_value(&envelope).expect("serialises");
    let caveats = json["caveats"].to_string();
    (json, caveats)
}

/// #292 through the tool: the repeated cells are disclosed and every row has the header's width.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_spanned_table_reaches_the_caller_rectangular_with_a_caveat_naming_the_repeats() {
    let (json, caveats) = caveat_text_for(fixture(
        "crates/tn-html-crawl/fixtures/interieur-arabic-imadas-2026-08-17.html",
    ))
    .await;
    assert!(caveats.contains("250 cells were repeated"), "{caveats}");
    let table = &json["data"]["tables"][0];
    let width = table["columns"].as_array().expect("columns").len();
    for row in table["rows"].as_array().expect("rows") {
        assert_eq!(row.as_array().expect("row").len(), width);
    }
}

/// #292 through the tool: a span that cannot be resolved names the table and the affected rows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unresolvable_span_is_named_in_the_caveat_with_its_table_and_rows() {
    let page = "<html><body><div class=\"datas\"><table id=\"datatable\">\
        <tr><th>a</th><th>b</th></tr>\
        <tr><td rowspan=\"5\">g</td><td>1</td></tr>\
        <tr><td>2</td></tr></table></div></body></html>";
    let (_json, caveats) = caveat_text_for(page.as_bytes().to_vec()).await;
    assert!(caveats.contains("could not be resolved"), "{caveats}");
    assert!(caveats.contains("table 0"), "{caveats}");
    assert!(caveats.contains("rows 1"), "{caveats}");
}
