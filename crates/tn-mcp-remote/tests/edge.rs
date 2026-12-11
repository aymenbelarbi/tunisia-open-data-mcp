//! The edge, over a real socket.
//!
//! # Why unit tests are not enough here
//!
//! `auth.rs` proves the token comparison is right, and `serve.rs` proves the
//! `401` carries a challenge. Neither proves the check is *reached*. A route
//! that returned the MCP service before consulting the authenticator would pass
//! every unit test in this crate and serve the whole tool surface to anyone who
//! found the port.
//!
//! So these tests bind a real listener on port `0`, speak real HTTP to it, and
//! assert on the status codes an attacker would see.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::ServerHandler;
use tn_mcp_remote::{PortalHealth, PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::net::TcpListener;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

/// A server with no tools. Enough to prove the transport and the guards; what
/// the tools do is every other suite's job.
#[derive(Debug, Clone)]
struct Bare;
impl ServerHandler for Bare {}

/// Build a configuration, with `pairs` overriding the defaults.
///
/// Overrides go first because the lookup below returns the first match — the
/// other order silently ignores every override, which cost one confusing test
/// failure already.
///
/// The default token is injected only when the caller did not ask for public
/// mode. `RemoteConfig::resolve` refuses the two together on purpose, and a
/// helper that supplied a token unconditionally would make every public-mode
/// test fail on the helper rather than on what it was testing.
fn config(pairs: &[(&str, &str)]) -> RemoteConfig {
    let mut all = pairs.to_vec();
    if !pairs.iter().any(|(k, _)| *k == "TN_MCP_AUTH") {
        all.push(("TN_MCP_TOKEN", TOKEN));
    }
    all.push(("TN_MCP_BIND", "127.0.0.1:0"));
    let owned: Vec<(String, String)> = all
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    RemoteConfig::resolve(move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
        .expect("valid configuration")
}

/// The two variables that open a server, as a caller passes them to [`config`].
const PUBLIC: &[(&str, &str)] = &[
    ("TN_MCP_AUTH", "public"),
    ("TN_MCP_PUBLIC_ACK", tn_mcp_remote::PUBLIC_ACKNOWLEDGEMENT),
];

/// [`PUBLIC`] plus overrides, since a slice cannot be concatenated in a const.
///
/// Overrides go first, for the same reason they do in [`config`].
fn public_with<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut all = extra.to_vec();
    all.extend_from_slice(PUBLIC);
    all
}

/// Start a server on an ephemeral port and return its base URL.
async fn start(config: RemoteConfig) -> (String, Arc<Metrics>) {
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("addr");
    let metrics = Arc::new(Metrics::new());

    let portals = PortalReporter::fixed(vec![
        PortalHealth {
            id: "datagovtn".to_owned(),
            available: true,
            checked_at: Some(1),
        },
        PortalHealth {
            id: "agridata".to_owned(),
            available: false,
            checked_at: Some(1),
        },
    ]);

    let served = Arc::clone(&metrics);
    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            served,
            portals,
            || Ok(Bare),
        )
        .await;
    });

    (format!("http://{address}"), metrics)
}

/// A client that ignores any ambient proxy: these requests never leave the host.
fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client")
}

/// The smallest well-formed `initialize` a client would send.
///
/// `2025-11-25`, the newest revision with a handshake: one naming `2026-07-28` is
/// answered at `2025-11-25` anyway, since that revision has no `initialize`.
fn initialize() -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "edge-test", "version": "0"}
        }
    })
}

async fn post(url: &str, token: Option<&str>) -> reqwest::Response {
    let mut request = client()
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .json(&initialize());
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    request.send().await.expect("request")
}

#[tokio::test]
async fn an_unauthenticated_request_never_reaches_the_tool_surface() {
    // The test this file exists for.
    let (url, _metrics) = start(config(&[])).await;

    let response = post(&url, None).await;
    assert_eq!(response.status(), 401);
    assert_eq!(
        response
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok()),
        Some(r#"Bearer realm="mcp""#),
        "a client must be told a credential is what is wanted"
    );

    let body = response.text().await.expect("body");
    assert!(body.contains("unauthorized"), "{body}");
    // And nothing about the server leaked in the refusal.
    assert!(!body.contains("tool"), "{body}");
}

#[tokio::test]
async fn a_wrong_token_is_refused_exactly_like_a_missing_one() {
    // Distinguishing the two in the response would be a free oracle telling an
    // attacker their guess had the right shape.
    let (url, _metrics) = start(config(&[])).await;

    let missing = post(&url, None).await;
    let wrong = post(&url, Some(OTHER)).await;
    assert_eq!(missing.status(), 401);
    assert_eq!(wrong.status(), missing.status());
    assert_eq!(
        wrong.text().await.expect("body"),
        missing.text().await.expect("body"),
        "the two refusals must be indistinguishable to the caller"
    );
}

#[tokio::test]
async fn a_correct_token_gets_through_to_the_protocol() {
    let (url, _metrics) = start(config(&[])).await;

    let response = post(&url, Some(TOKEN)).await;
    assert_eq!(
        response.status(),
        200,
        "the token should have been accepted"
    );

    let body = response.text().await.expect("body");
    assert!(
        body.contains("protocolVersion"),
        "expected an initialize result, got: {body}"
    );
}

#[tokio::test]
async fn every_configured_token_works_so_rotation_needs_no_downtime() {
    let (url, _metrics) = start(config(&[("TN_MCP_TOKEN", &format!("{TOKEN},{OTHER}"))])).await;

    for token in [TOKEN, OTHER] {
        assert_eq!(post(&url, Some(token)).await.status(), 200, "{token}");
    }
}

#[tokio::test]
async fn probes_answer_without_a_token() {
    // An orchestrator does not carry a bearer token. A probe that required one
    // would report every healthy process as dead.
    let (url, _metrics) = start(config(&[])).await;

    let health = client()
        .get(format!("{url}/healthz"))
        .send()
        .await
        .expect("healthz");
    assert_eq!(health.status(), 200);
    assert_eq!(
        health
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("application/json")
    );

    let ready = client()
        .get(format!("{url}/readyz"))
        .send()
        .await
        .expect("readyz");
    assert_eq!(ready.status(), 200);
    let anonymous: serde_json::Value = ready.json().await.expect("json");
    assert_eq!(
        anonymous.pointer("/status").and_then(|s| s.as_str()),
        Some("ok")
    );

    // The full report is for a caller holding a token (SEC-25).
    let report: serde_json::Value = client()
        .get(format!("{url}/readyz"))
        .bearer_auth(TOKEN)
        .send()
        .await
        .expect("readyz")
        .json()
        .await
        .expect("json");
    assert_eq!(
        report.pointer("/server").and_then(|s| s.as_str()),
        Some("tn-opendata-mcp")
    );
    assert_eq!(
        report
            .pointer("/portals_available")
            .and_then(|n| n.as_u64()),
        Some(1),
        "one of the two portals is up"
    );
}

/// An anonymous readiness probe learns the status and nothing else (SEC-25).
///
/// The full report names the exact version, the auth mode and the traffic counters. Served
/// to anyone who could reach the port, it said which advisories applied to this build and
/// whether authentication was off. A wrong token is anonymous too.
#[tokio::test]
async fn an_anonymous_readiness_probe_gets_status_only() {
    let (url, _metrics) = start(config(&[])).await;
    for token in [None, Some(OTHER)] {
        let mut request = client().get(format!("{url}/readyz"));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let body: serde_json::Value = request
            .send()
            .await
            .expect("readyz")
            .json()
            .await
            .expect("json");
        let object = body.as_object().expect("an object");
        assert_eq!(
            object.keys().map(String::as_str).collect::<Vec<_>>(),
            ["status"],
            "an anonymous probe got more than its status: {body}"
        );
    }
}

/// An operator can open the full report to anyone, for a monitor that holds no token.
#[tokio::test]
async fn the_full_readiness_report_can_be_opened_to_anyone() {
    let (url, _metrics) = start(config(&[("TN_MCP_READYZ_DETAIL", "1")])).await;
    let body: serde_json::Value = client()
        .get(format!("{url}/readyz"))
        .send()
        .await
        .expect("readyz")
        .json()
        .await
        .expect("json");
    assert!(body.pointer("/version").is_some(), "{body}");
    assert!(body.pointer("/portals_available").is_some(), "{body}");
}

#[tokio::test]
async fn readiness_stays_ok_when_every_portal_is_down() {
    // The design decision in `health.rs`, checked over the wire. Failing
    // readiness during a ministry outage would drain the only process able to
    // explain the outage — turning a partial outage into a total one.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("addr");
    let configuration = config(&[]);

    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-opendata-mcp",
            &configuration,
            Arc::new(Metrics::new()),
            PortalReporter::fixed(vec![PortalHealth {
                id: "datagovtn".to_owned(),
                available: false,
                checked_at: None,
            }]),
            || Ok(Bare),
        )
        .await;
    });

    let ready = client()
        .get(format!("http://{address}/readyz"))
        .bearer_auth(TOKEN)
        .send()
        .await
        .expect("readyz");
    assert_eq!(ready.status(), 200, "still serving, still able to explain");

    let report: serde_json::Value = ready.json().await.expect("json");
    assert_eq!(
        report
            .pointer("/portals_available")
            .and_then(|n| n.as_u64()),
        Some(0),
        "and honest about it in the body"
    );
}

#[tokio::test]
async fn an_unknown_path_is_a_404_not_a_401() {
    // A 401 everywhere would tell a scanner that every path exists.
    let (url, _metrics) = start(config(&[])).await;

    let response = client()
        .get(format!("{url}/admin"))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 404);
    assert!(response.text().await.expect("body").contains("/mcp"));
}

#[tokio::test]
async fn the_rate_limit_returns_429_with_retry_after() {
    // Set to the minimum so the bucket empties predictably. The limit protects
    // the ministry portals downstream, not this process.
    let (url, _metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "1")])).await;

    let mut statuses = Vec::new();
    for _ in 0..8 {
        statuses.push(post(&url, Some(TOKEN)).await);
    }

    let limited = statuses
        .iter()
        .find(|r| r.status() == 429)
        .unwrap_or_else(|| {
            panic!(
                "expected a 429 within 8 requests at 1 rps, saw {:?}",
                statuses
                    .iter()
                    .map(reqwest::Response::status)
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        limited.headers().contains_key("retry-after"),
        "a 429 without Retry-After leaves a client guessing"
    );
}

#[tokio::test]
async fn an_unauthenticated_flood_does_not_consume_the_quota() {
    // The reason authentication runs before rate limiting. If the order were
    // reversed, anyone who found the port could exhaust the bucket and lock out
    // every legitimate client without ever presenting a credential.
    let (url, _metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "1")])).await;

    for _ in 0..20 {
        assert_eq!(post(&url, None).await.status(), 401);
    }

    // The bucket is untouched, so the first authenticated request still lands.
    assert_eq!(
        post(&url, Some(TOKEN)).await.status(),
        200,
        "the flood spent someone else's quota"
    );
}

// ------------------------------------------------------------------ public mode

#[tokio::test]
async fn public_mode_serves_a_request_that_carries_no_credential() {
    // The behaviour being added, and the reason it exists: a hosted client
    // whose only documented choices are OAuth or nothing. Worth being able to
    // point at, because every other test in this file is about refusing.
    let (url, _metrics) = start(config(PUBLIC)).await;

    let response = post(&url, None).await;
    assert_eq!(
        response.status(),
        200,
        "public mode did not reach the protocol"
    );
    assert!(
        response
            .text()
            .await
            .expect("body")
            .contains("protocolVersion"),
        "expected a real initialize result, not merely a non-401"
    );
}

#[tokio::test]
async fn public_mode_is_still_rate_limited() {
    // The property that makes public mode survivable. Authentication was never
    // what protected the portals — the limiter is — and with the credential
    // gone it is the only thing left in front of four ministry websites.
    //
    // This is also the test that would fail if someone "optimised" the route by
    // skipping the guard chain when there is nothing to authenticate.
    let (url, _metrics) = start(config(&public_with(&[
        ("TN_MCP_RPS", "1"),
        ("TN_MCP_BURST", "1"),
    ])))
    .await;

    let mut responses = Vec::new();
    for _ in 0..8 {
        responses.push(post(&url, None).await);
    }

    let limited = responses
        .iter()
        .find(|r| r.status() == 429)
        .unwrap_or_else(|| {
            panic!(
                "an open server answered 8 unauthenticated requests at 1 rps without a 429, \
                 so nothing is protecting the portals: {:?}",
                responses
                    .iter()
                    .map(reqwest::Response::status)
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        limited.headers().contains_key("retry-after"),
        "a 429 without Retry-After leaves a client guessing"
    );
}

#[tokio::test]
async fn the_readiness_body_says_which_mode_is_running() {
    // A server that authenticates nothing behaves perfectly for everybody,
    // which is precisely why it needs to be legible from outside. `/readyz` is
    // where a monitor can see it without scraping a log.
    // In bearer mode the report is a token holder's (SEC-25); in public mode, anyone's.
    for (configuration, expected) in [(config(&[]), "bearer"), (config(PUBLIC), "public")] {
        let (url, _metrics) = start(configuration).await;
        let report: serde_json::Value = client()
            .get(format!("{url}/readyz"))
            .bearer_auth(TOKEN)
            .send()
            .await
            .expect("readyz")
            .json()
            .await
            .expect("json");

        assert_eq!(
            report.pointer("/auth").and_then(|s| s.as_str()),
            Some(expected)
        );
    }
}

#[tokio::test]
async fn a_request_for_an_unlisted_host_is_refused() {
    // rmcp's DNS-rebinding protection, checked because the allowlist is ours to
    // configure and defaults to loopback. A browser tricked into resolving an
    // attacker's name to 127.0.0.1 must not reach this.
    let (url, _metrics) = start(config(&[])).await;

    let response = client()
        .post(format!("{url}/mcp"))
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Host", "evil.example.com")
        .json(&initialize())
        .send()
        .await
        .expect("request");

    assert_ne!(
        response.status(),
        200,
        "an off-allowlist Host reached the protocol"
    );
}

/// `initialize` with a valid token and the given `Origin`.
async fn post_from(url: &str, origin: &str) -> reqwest::Response {
    client()
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Origin", origin)
        .json(&initialize())
        .send()
        .await
        .expect("request")
}

/// The transport specification: a server MUST validate `Origin`, and MUST answer an
/// invalid one with 403. Until 2026-12-08 an unset `TN_MCP_ALLOWED_ORIGINS` disabled the
/// check, and a page on any site could reach a deployment whose host it could resolve
/// (SEC-18, MCP-08). A token does not change that: a browser holding one is still a page
/// from somewhere.
#[tokio::test]
async fn an_origin_nobody_listed_is_refused_with_403() {
    let (url, _) = start(config(&[])).await;
    for origin in ["https://evil.example", "null", "http://localhost:3000"] {
        assert_eq!(
            post_from(&url, origin).await.status(),
            reqwest::StatusCode::FORBIDDEN,
            "Origin `{origin}` was served with no origins configured"
        );
    }
    // The control: no Origin, which is every client that is not a browser page.
    assert_eq!(
        post(&url, Some(TOKEN)).await.status(),
        reqwest::StatusCode::OK
    );
}

#[tokio::test]
async fn a_listed_origin_is_served_and_no_other() {
    let (url, _) = start(config(&[(
        "TN_MCP_ALLOWED_ORIGINS",
        "https://app.example.com:443",
    )]))
    .await;
    assert_eq!(
        post_from(&url, "https://app.example.com").await.status(),
        reqwest::StatusCode::OK
    );
    assert_eq!(
        post_from(&url, "https://evil.example").await.status(),
        reqwest::StatusCode::FORBIDDEN
    );
}

/// `config` with the slow-client timeout and connection limit set for a test.
fn limited(timeout: std::time::Duration, connections: usize) -> RemoteConfig {
    let mut config = config(&[]);
    config.slow_client_timeout = timeout;
    config.max_connections = connections;
    config
}

/// Whether the server closes `socket` within `within`, reading and discarding anything
/// it sends first (a `408` before closing counts as closing).
async fn closed_within(socket: &mut tokio::net::TcpStream, within: std::time::Duration) -> bool {
    use tokio::io::AsyncReadExt as _;
    let mut buffer = [0_u8; 1024];
    tokio::time::timeout(within, async {
        loop {
            match socket.read(&mut buffer).await {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
        }
    })
    .await
    .is_ok()
}

fn address(url: &str) -> String {
    url.trim_start_matches("http://").to_owned()
}

/// SEC-17: a connection that never speaks was held for ever; the audit opened fifty, and
/// forty seconds later all fifty were open.
#[tokio::test]
async fn a_connection_that_sends_nothing_is_closed() {
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    let mut silent = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    assert!(
        closed_within(&mut silent, std::time::Duration::from_secs(3)).await,
        "a connection that sent nothing was still open after ten timeouts"
    );
}

/// The slow-loris pattern: headers that start and never finish.
#[tokio::test]
async fn headers_that_stop_arriving_are_cut_off() {
    use tokio::io::AsyncWriteExt as _;
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    let mut slow = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    slow.write_all(b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n")
        .await
        .expect("write");
    assert!(
        closed_within(&mut slow, std::time::Duration::from_secs(3)).await,
        "a request whose headers never finished held its connection"
    );
}

/// One connection past the limit is closed as soon as it is accepted, and the ones within
/// it are untouched.
#[tokio::test]
async fn a_connection_past_the_limit_is_closed_at_once() {
    let (url, _) = start(limited(std::time::Duration::from_secs(5), 2)).await;
    let mut held = Vec::new();
    for _ in 0..2 {
        held.push(
            tokio::net::TcpStream::connect(address(&url))
                .await
                .expect("connect"),
        );
    }
    // Let the server accept both before the third arrives.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut third = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    assert!(
        closed_within(&mut third, std::time::Duration::from_secs(1)).await,
        "a connection past the limit of two was kept"
    );
    for socket in &mut held {
        assert!(
            !closed_within(socket, std::time::Duration::from_millis(200)).await,
            "a connection within the limit was closed"
        );
    }
}

/// A silent client waits in its own task: it must not hold up the next client's request.
#[tokio::test]
async fn a_silent_client_does_not_hold_up_the_next_one() {
    let (url, _) = start(limited(std::time::Duration::from_secs(5), 16)).await;
    let _silent = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let asked = std::time::Instant::now();
    assert_eq!(
        post(&url, Some(TOKEN)).await.status(),
        reqwest::StatusCode::OK
    );
    assert!(
        asked.elapsed() < std::time::Duration::from_secs(2),
        "a client waited {:?} behind a silent one",
        asked.elapsed()
    );
}

/// An HTTP/1 keep-alive connection that goes idle after a request is closed too: hyper
/// starts the header timer whenever it waits for a request's head, the next one included.
#[tokio::test]
async fn an_idle_keep_alive_connection_is_closed() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    let mut socket = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    socket
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
        .await
        .expect("write");
    // The answer arrives before the connection goes idle; it is kept alive afterwards.
    let mut answer = [0_u8; 512];
    let read = tokio::time::timeout(std::time::Duration::from_secs(2), socket.read(&mut answer))
        .await
        .expect("an answer in time")
        .expect("read");
    assert!(
        answer
            .get(..read)
            .is_some_and(|head| head.starts_with(b"HTTP/1.1 200")),
        "the probe was not answered"
    );
    assert!(
        closed_within(&mut socket, std::time::Duration::from_secs(3)).await,
        "an idle keep-alive connection was still open after ten timeouts"
    );
}

/// An HTTP/2 connection that sends its preface and then nothing, answering no ping, is
/// closed: past its first frame no header timer applies, and without keep-alive pings it
/// held its connection and its permit for ever.
#[tokio::test]
async fn a_quiet_http2_connection_is_closed() {
    use tokio::io::AsyncWriteExt as _;
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    let mut socket = tokio::net::TcpStream::connect(address(&url))
        .await
        .expect("connect");
    // The client preface, then an empty SETTINGS frame: length 0, type 4, no flags,
    // stream 0. Nothing after it, not even the SETTINGS acknowledgement.
    socket
        .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\x00\x00\x00\x04\x00\x00\x00\x00\x00")
        .await
        .expect("write");
    assert!(
        closed_within(&mut socket, std::time::Duration::from_secs(4)).await,
        "an HTTP/2 connection that answered no ping was still open"
    );
}

/// M10 review: one byte of the HTTP/2 preface, then nothing. hyper waits for up to 24 bytes
/// to tell the protocols apart, with no timer of its own, and the first fix waited for one
/// byte only — so this held its connection, and a permit, for ever.
#[tokio::test]
async fn a_partial_http2_preface_is_closed() {
    use tokio::io::AsyncWriteExt as _;
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    for partial in [&b"P"[..], &b"PRI * HTTP/2.0\r\n"[..]] {
        let mut socket = tokio::net::TcpStream::connect(address(&url))
            .await
            .expect("connect");
        socket.write_all(partial).await.expect("write");
        assert!(
            closed_within(&mut socket, std::time::Duration::from_secs(3)).await,
            "a connection that sent {:?} of the HTTP/2 preface was still open",
            String::from_utf8_lossy(partial)
        );
    }
}

/// M10 review: complete, authenticated headers announcing a body that never comes. hyper's
/// header timer ends when the headers are in, and nothing timed the body, so this held its
/// connection for ever.
#[tokio::test]
async fn a_body_that_never_arrives_is_cut_off() {
    use tokio::io::AsyncWriteExt as _;
    let (url, _) = start(limited(std::time::Duration::from_millis(300), 16)).await;
    let host = address(&url);
    let mut socket = tokio::net::TcpStream::connect(&host)
        .await
        .expect("connect");
    socket
        .write_all(
            format!(
                "POST /mcp HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {TOKEN}\r\n\
                 Accept: application/json, text/event-stream\r\n\
                 Content-Type: application/json\r\nContent-Length: 1000\r\n\r\n"
            )
            .as_bytes(),
        )
        .await
        .expect("write");
    assert!(
        closed_within(&mut socket, std::time::Duration::from_secs(3)).await,
        "a request whose body never arrived held its connection"
    );
}
