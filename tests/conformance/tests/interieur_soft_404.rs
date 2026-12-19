//! A page the Interior portal refuses is never cached (#293).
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
