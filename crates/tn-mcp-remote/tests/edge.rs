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
fn config(pairs: &[(&str, &str)]) -> RemoteConfig {
    let mut all = pairs.to_vec();
    all.push(("TN_MCP_TOKEN", TOKEN));
    all.push(("TN_MCP_BIND", "127.0.0.1:0"));
    let owned: Vec<(String, String)> = all
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    RemoteConfig::resolve(move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
        .expect("valid configuration")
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

// ------------------------------------------------------------------ no public mode

#[tokio::test]
async fn a_request_with_no_credential_is_refused_and_never_reaches_the_protocol() {
    // Public mode was removed before the first release: there is no configuration in
    // which a request without a token is served.
    let (url, _metrics) = start(config(&[])).await;

    let response = post(&url, None).await;
    assert_eq!(response.status(), 401);
    assert!(
        !response
            .text()
            .await
            .expect("body")
            .contains("protocolVersion"),
        "an unauthenticated request reached the protocol"
    );
}

#[test]
fn the_removed_public_mode_cannot_be_configured_into_an_edge() {
    for pairs in [
        &[("TN_MCP_AUTH", "public")][..],
        &[
            ("TN_MCP_AUTH", "public"),
            ("TN_MCP_PUBLIC_ACK", "yes-serve-unauthenticated"),
        ][..],
    ] {
        let result = RemoteConfig::resolve(|key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        });
        let message = result.expect_err("public mode must not start").to_string();
        assert!(message.contains("removed"), "{message}");
    }
}

#[tokio::test]
async fn the_readiness_body_says_which_scheme_is_running() {
    let (url, _metrics) = start(config(&[])).await;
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
        Some("bearer")
    );
}
