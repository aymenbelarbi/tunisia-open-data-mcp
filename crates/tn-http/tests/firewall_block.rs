//! A web firewall's block page is answered once, and reported as itself.
//!
//! `catalog.data.gov.tn`'s firewall answered one OR-group filter with HTTP 500 and a
//! "Web Page Blocked" page on 2026-12-11. The client read that as an outage: it retried
//! five times with backoff and reported "returned HTTP 500 after 5 attempt(s)", and the
//! tool told the model the portal was intermittently unavailable and to retry. The same
//! request is blocked every time.
//!
//! Real sockets on `127.0.0.1`, for the reason `redirect_allowlist.rs` gives: the retry
//! loop is only exercised by a real client against a real listener.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

const BLOCK_PAGE: &str = include_str!("../../../fixtures/http/firewall-block-2026-12-11.html");

/// Answer every connection with `status` and `body` as HTML; count the requests.
async fn serve(status: &'static str, body: &'static str) -> (Url, Arc<AtomicU32>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let asked = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&asked);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            let mut buffer = [0_u8; 4096];
            let _ = socket.read(&mut buffer).await;
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    (
        Url::parse(&format!("http://{address}/api/3/action/package_search")).expect("url"),
        asked,
    )
}

fn client(portal: &Url) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            portal.host_str().expect("host"),
            portal.port().expect("port")
        )]),
        PortalClientConfig {
            request_timeout: Duration::from_secs(10),
            retry: RetryPolicy {
                max_attempts: 4,
                initial_backoff: Duration::from_millis(1),
                max_backoff: Duration::from_millis(2),
                ..RetryPolicy::default()
            },
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

#[tokio::test]
async fn a_block_page_is_reported_as_the_firewall_and_not_retried() {
    let (portal, asked) = serve("500 Internal Server Error", BLOCK_PAGE).await;
    let error = client(&portal)
        .get_bytes(&portal)
        .await
        .expect_err("blocked");
    let HttpError::FirewallBlocked { attack_id, .. } = &error else {
        panic!("expected a firewall block, got {error:?}");
    };
    assert_eq!(attack_id.as_deref(), Some("20000008"));
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the block was retried");
}

/// The control: an ordinary 500 is still an outage, and still retried.
#[tokio::test]
async fn an_ordinary_server_error_is_still_retried() {
    let (portal, asked) = serve(
        "500 Internal Server Error",
        "<html><body>Internal Server Error</body></html>",
    )
    .await;
    let error = client(&portal)
        .get_bytes(&portal)
        .await
        .expect_err("failing");
    assert!(
        matches!(error, HttpError::UpstreamServerError { status: 500, .. }),
        "{error:?}"
    );
    assert_eq!(asked.load(Ordering::SeqCst), 4);
}
