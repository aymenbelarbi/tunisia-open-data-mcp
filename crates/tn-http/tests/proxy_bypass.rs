//! Does a proxy environment variable bypass the public-address DNS guard? (#287)
//!
//! # The question
//!
//! `PortalClient` resolves allowlisted names through `PublicOnly`, which refuses a name
//! whose answer holds only loopback, private or other non-public addresses (SEC-22). The
//! client builder does not call `no_proxy()`, so reqwest honours `HTTP_PROXY`,
//! `HTTPS_PROXY` and `ALL_PROXY`. `resolve.rs` says that behind a proxy the check is the
//! proxy's to make. Nothing tested it.
//!
//! # The method
//!
//! A forward-proxy stub and a portal stub both listen on loopback. The allowlist holds
//! `localhost:<portal port>`, a name that resolves to loopback, which the guard refuses.
//! The client under test runs in a child process (this test file re-run for one test), so
//! that the proxy variable is set for that process alone and cannot reach another test:
//! `std::env::set_var` is unsafe, which the workspace forbids. The parent counts what
//! each stub received. Nothing leaves loopback and TLS is not involved.
//!
//! # The result (reqwest 0.13.5, 2026-12-19)
//!
//! | Environment of the client | What happened | Proxy stub | Portal stub |
//! |---|---|---|---|
//! | no proxy variable (control) | refused, `AddressNotPublic` | 0 requests | 0 |
//! | `HTTP_PROXY` set | request sent to the proxy, which answered; the guard did not run | 1 request | 0 |
//!
//! The bypass is real: with a proxy variable set, the allowlist still applies to the
//! name, but the address the name resolves to is the proxy's choice, and `PublicOnly` is
//! not consulted. The decision is in `docs/01-program/SECURITY-MODEL.md` (Proxy
//! environment variables).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// The variable that tells the child run what to do; absent in a normal run.
const CHILD_PORT: &str = "TN_PROXY_PROBE_PORTAL_PORT";

/// A loopback server that answers every request with `body` and counts connections.
async fn stub(body: &'static str) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let seen = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0_u8; 2048];
            let _ = socket.read(&mut buf).await;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    (port, seen)
}

/// Run the child test with `proxy` (or none) as its only proxy variable; return what it
/// printed after `OUTCOME `.
fn run_child(portal_port: u16, proxy: Option<u16>) -> String {
    let mut command = Command::new(std::env::current_exe().expect("this test binary"));
    command
        .args(["--exact", "child_requests_through_the_guard", "--nocapture"])
        .env(CHILD_PORT, portal_port.to_string());
    for variable in [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        command.env_remove(variable);
    }
    if let Some(port) = proxy {
        command.env("HTTP_PROXY", format!("http://127.0.0.1:{port}"));
    }
    let output = command.output().expect("child runs");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(output.status.success(), "child failed: {stdout}");
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("OUTCOME "))
        .unwrap_or_else(|| panic!("the child reported no outcome: {stdout}"))
        .to_owned()
}

/// The client under test. Does nothing unless the parent asked for it.
#[tokio::test]
async fn child_requests_through_the_guard() {
    let Ok(port) = std::env::var(CHILD_PORT) else {
        return;
    };
    let allowlist = HostAllowlist::from_hosts([format!("localhost:{port}")]);
    let client = PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        allowlist,
        PortalClientConfig {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(5),
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let url = Url::parse(&format!("http://localhost:{port}/x")).expect("url");
    match client.get_bytes(&url).await {
        Ok(body) => println!("OUTCOME answered:{}", String::from_utf8_lossy(&body)),
        Err(HttpError::AddressNotPublic { .. }) => println!("OUTCOME refused-address-not-public"),
        Err(other) => println!("OUTCOME other:{other}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_proxy_variable_a_name_resolving_to_loopback_is_refused() {
    let (portal, portal_seen) = stub("portal").await;
    let (_proxy, proxy_seen) = stub("proxy").await;
    let outcome = tokio::task::spawn_blocking(move || run_child(portal, None))
        .await
        .expect("joined");
    assert_eq!(outcome, "refused-address-not-public");
    assert_eq!(portal_seen.load(Ordering::SeqCst), 0);
    assert_eq!(proxy_seen.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_a_proxy_variable_the_request_goes_to_the_proxy_and_the_guard_does_not_run() {
    let (portal, portal_seen) = stub("portal").await;
    let (proxy, proxy_seen) = stub("proxy").await;
    let outcome = tokio::task::spawn_blocking(move || run_child(portal, Some(proxy)))
        .await
        .expect("joined");
    assert_eq!(
        outcome, "answered:proxy",
        "the proxy resolved the name and answered"
    );
    assert_eq!(
        proxy_seen.load(Ordering::SeqCst),
        1,
        "the request went to the proxy"
    );
    assert_eq!(
        portal_seen.load(Ordering::SeqCst),
        0,
        "the portal stub was not contacted directly"
    );
}
