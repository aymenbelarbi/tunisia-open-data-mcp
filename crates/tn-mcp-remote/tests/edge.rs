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
    // Same status and same body. Only the challenge differs: RFC 6750 section 3.1 asks for
    // `error="invalid_token"` on a token that was sent and is wrong, and for no error on a
    // request that sent none (#544).
    let (url, _metrics) = start(config(&[])).await;

    let missing = post(&url, None).await;
    let wrong = post(&url, Some(OTHER)).await;
    assert_eq!(missing.status(), 401);
    assert_eq!(wrong.status(), missing.status());
    let challenge = |response: &reqwest::Response| {
        response
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    assert_eq!(
        challenge(&missing).as_deref(),
        Some(r#"Bearer realm="mcp""#)
    );
    assert_eq!(
        challenge(&wrong).as_deref(),
        Some(r#"Bearer realm="mcp", error="invalid_token""#)
    );
    assert_eq!(
        wrong.text().await.expect("body"),
        missing.text().await.expect("body"),
        "the two bodies must say the same"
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

/// `initialize` with a valid token, sent to `host` (the `Host` header) from `origin`.
async fn post_to_from(url: &str, host: &str, origin: &str) -> reqwest::Response {
    client()
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Host", host)
        .header("Origin", origin)
        .json(&initialize())
        .send()
        .await
        .expect("request")
}

/// The protocol's conformance suite sends a server on `localhost` its own address as the
/// `Origin` and expects an answer; until 1.2.0 these servers refused it with 403 like any
/// other unlisted origin (#512, ADR-0019). The address is this server's own, and this
/// server serves no page, so no site is behind such a request.
#[tokio::test]
async fn a_request_from_the_servers_own_loopback_address_is_served() {
    let (url, _) = start(config(&[])).await;
    // `http://127.0.0.1:<port>`: the address the request goes to, as a browser would name
    // the page it came from.
    assert_eq!(
        post_from(&url, &url).await.status(),
        reqwest::StatusCode::OK,
        "the server's own address was refused as an Origin"
    );
    // Reached under its other loopback name, the same holds for that name.
    let port = address(&url).rsplit(':').next().expect("port").to_owned();
    let localhost = format!("localhost:{port}");
    assert_eq!(
        post_to_from(&url, &localhost, &format!("http://{localhost}"))
            .await
            .status(),
        reqwest::StatusCode::OK
    );
}

/// What the rule above does not cover stays refused: every origin that is not exactly the
/// address the request was sent to.
#[tokio::test]
async fn an_origin_that_is_not_the_address_asked_stays_refused() {
    let (url, _) = start(config(&[])).await;
    let authority = address(&url);
    let port = authority.rsplit(':').next().expect("port").to_owned();
    for origin in [
        // Another name for the same machine is another origin to a browser.
        format!("http://localhost:{port}"),
        // Another port is another program.
        "http://127.0.0.1:3000".to_owned(),
        // TLS means something stands in front of this server; it lists its origin.
        format!("https://{authority}"),
        // More than an origin.
        format!("http://{authority}/"),
        format!("http://user@{authority}"),
        "null".to_owned(),
    ] {
        assert_eq!(
            post_from(&url, &origin).await.status(),
            reqwest::StatusCode::FORBIDDEN,
            "Origin `{origin}` was served by a server at `{authority}`"
        );
    }
}

/// The rebinding request names the attacker's host in both headers, so the two match. It
/// is refused all the same: the rule covers loopback names only, and `Host` is still
/// checked against the allowlist.
#[tokio::test]
async fn a_rebinding_request_is_refused_though_its_origin_matches_its_host() {
    let (url, _) = start(config(&[])).await;
    for host in ["evil.example.com", "evil.example.com:8080"] {
        let response = post_to_from(&url, host, &format!("http://{host}")).await;
        assert_eq!(
            response.status(),
            reqwest::StatusCode::FORBIDDEN,
            "a request for `{host}` from its own origin was served"
        );
    }

    // A loopback name the operator took off the allowlist is refused too: the header is
    // removed, and the Host check then refuses the request.
    let (url, _) = start(config(&[("TN_MCP_ALLOWED_HOSTS", "mcp.example.com")])).await;
    assert_eq!(
        post_from(&url, &url).await.status(),
        reqwest::StatusCode::FORBIDDEN,
        "a loopback Host was served though the allowlist does not have it"
    );
    // And a name served to the network keeps the rule it had: its origin is listed or
    // refused, matching or not.
    assert_eq!(
        post_to_from(&url, "mcp.example.com", "http://mcp.example.com")
            .await
            .status(),
        reqwest::StatusCode::FORBIDDEN
    );
}

/// A reverse proxy that rewrites `Host` to its upstream address hands the server a
/// loopback `Host` for a request a browser sent to a public name, with the visitor's own
/// loopback page as `Origin`. A forwarding header, or the browser's own word that the page
/// is on another site, turns the rule off for that request.
#[tokio::test]
async fn a_forwarded_or_cross_site_request_is_left_to_the_allowlist() {
    let (url, _) = start(config(&[])).await;
    let own = |name: &'static str, value: &'static str| {
        let url = url.clone();
        async move {
            client()
                .post(format!("{url}/mcp"))
                .header("Content-Type", "application/json")
                .header("Accept", "application/json, text/event-stream")
                .header("Authorization", format!("Bearer {TOKEN}"))
                .header("Origin", &url)
                .header(name, value)
                .json(&initialize())
                .send()
                .await
                .expect("request")
                .status()
        }
    };
    for (name, value) in [
        ("X-Forwarded-Host", "mcp.example.org"),
        ("X-Forwarded-For", "203.0.113.9"),
        ("X-Forwarded-Proto", "https"),
        (
            "Forwarded",
            "for=203.0.113.9;host=mcp.example.org;proto=https",
        ),
        ("Via", "1.1 proxy"),
        ("Sec-Fetch-Site", "cross-site"),
        ("Sec-Fetch-Site", "same-site"),
    ] {
        assert_eq!(
            own(name, value).await,
            reqwest::StatusCode::FORBIDDEN,
            "served with `{name}: {value}`"
        );
    }
    // A browser page on this server's own address says so, and is served.
    assert_eq!(
        own("Sec-Fetch-Site", "same-origin").await,
        reqwest::StatusCode::OK
    );
}

/// Send one HTTP/1.1 `initialize` over a plain socket, with `headers` written exactly as
/// given and in that order, and return the status of the answer. reqwest joins or drops a
/// header it is given twice, so a request that repeats one is written by hand.
async fn status_of_raw_request(url: &str, headers: &[(&str, &str)]) -> u16 {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let body = initialize().to_string();
    let mut request = String::from("POST /mcp HTTP/1.1\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!(
        "Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ));
    let mut socket = tokio::net::TcpStream::connect(address(url))
        .await
        .expect("connect");
    socket.write_all(request.as_bytes()).await.expect("write");
    let mut answer = Vec::new();
    let mut chunk = [0_u8; 512];
    // "HTTP/1.1 200" is twelve bytes.
    while answer.len() < 12 {
        let read = tokio::time::timeout(std::time::Duration::from_secs(5), socket.read(&mut chunk))
            .await
            .expect("an answer in time")
            .expect("read");
        if read == 0 {
            break;
        }
        answer.extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
    std::str::from_utf8(answer.get(9..12).unwrap_or_default())
        .ok()
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {:?}", String::from_utf8_lossy(&answer)))
}

/// rmcp judges the first `Host` and the first `Origin` and reads no other. A listed origin
/// followed by another one was served, and so was a loopback `Host` followed by another
/// name. A browser sends one of each, and RFC 9112 section 3.2 asks for 400 to a request
/// with more than one `Host`, so the edge answers a repeated header itself.
#[tokio::test]
async fn a_host_or_an_origin_sent_twice_is_refused() {
    let (url, _) = start(config(&[(
        "TN_MCP_ALLOWED_ORIGINS",
        "https://app.example.com:443",
    )]))
    .await;
    let host = address(&url);
    let token = format!("Bearer {TOKEN}");
    let listed = "https://app.example.com";

    // The control: one of each, written by the same hand.
    assert_eq!(
        status_of_raw_request(
            &url,
            &[
                ("Host", &host),
                ("Authorization", &token),
                ("Origin", listed)
            ]
        )
        .await,
        200
    );
    // A listed origin and another one, in either order.
    for (first, second) in [
        (listed, "https://evil.example"),
        ("https://evil.example", listed),
    ] {
        assert_eq!(
            status_of_raw_request(
                &url,
                &[
                    ("Host", &host),
                    ("Authorization", &token),
                    ("Origin", first),
                    ("Origin", second)
                ]
            )
            .await,
            403,
            "served with `Origin: {first}` then `Origin: {second}`"
        );
    }
    // The server's own address and another name.
    assert_eq!(
        status_of_raw_request(
            &url,
            &[
                ("Host", &host),
                ("Host", "evil.example"),
                ("Authorization", &token)
            ]
        )
        .await,
        400
    );
    // A stranger is told nothing new: without a token the answer is 401 as before.
    assert_eq!(
        status_of_raw_request(&url, &[("Host", &host), ("Host", "evil.example")]).await,
        401
    );
}

/// A server told to answer for a public name alone refuses every loopback `Host`, so the
/// rule has nothing to serve and is off. With an empty list rmcp checks no `Host` at all,
/// and the rule is off as well: every origin is refused.
#[tokio::test]
async fn without_a_host_allowlist_no_origin_is_served_unlisted() {
    let mut open = config(&[]);
    open.allowed_hosts.clear();
    let (url, _) = start(open).await;
    assert_eq!(
        post_from(&url, &url).await.status(),
        reqwest::StatusCode::FORBIDDEN
    );
    assert_eq!(
        post(&url, Some(TOKEN)).await.status(),
        reqwest::StatusCode::OK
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

// ------------------------------------------------------------------ token reload (#219)

/// A configuration whose tokens come from `path`, looked at every 50 ms.
fn from_file(path: &std::path::Path) -> RemoteConfig {
    let path = path.to_string_lossy().into_owned();
    let mut config = RemoteConfig::resolve_with(
        |key| match key {
            "TN_MCP_TOKEN_FILE" => Some(path.clone()),
            "TN_MCP_BIND" => Some("127.0.0.1:0".to_owned()),
            _ => None,
        },
        |p| std::fs::read_to_string(p).map_err(|e| e.to_string()),
    )
    .expect("valid configuration");
    config.token_reload_interval = std::time::Duration::from_millis(50);
    config
}

fn token_file(content: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tn-edge-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("tokens");
    std::fs::write(&path, content).expect("write");
    path
}

/// Wait until `token` gets `status`, for up to ten seconds.
async fn becomes(url: &str, token: &str, status: u16) {
    for _ in 0..200 {
        if post(url, Some(token)).await.status() == status {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the token never got {status}");
}

#[tokio::test]
async fn a_token_removed_from_the_file_is_refused_without_a_restart() {
    let path = token_file(&format!("alice={TOKEN}\nbob={OTHER}\n"));
    let (url, _metrics) = start(from_file(&path)).await;
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 200);
    assert_eq!(post(&url, Some(OTHER)).await.status(), 200);

    std::fs::write(&path, format!("bob={OTHER}\n")).expect("rewrite");

    becomes(&url, TOKEN, 401).await;
    assert_eq!(post(&url, Some(OTHER)).await.status(), 200);

    // And a token added to the file works without a restart too.
    std::fs::write(&path, format!("bob={OTHER}\ncarol={TOKEN}\n")).expect("rewrite");
    becomes(&url, TOKEN, 200).await;
}

#[tokio::test]
async fn a_malformed_file_at_reload_keeps_the_previous_tokens() {
    let path = token_file(&format!("{TOKEN}\n"));
    let (url, _metrics) = start(from_file(&path)).await;
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 200);

    for bad in ["", "# every token removed\n", "too-short\n"] {
        std::fs::write(&path, bad).expect("rewrite");
        // Long enough for several looks at the file.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(
            post(&url, Some(TOKEN)).await.status(),
            200,
            "{bad:?} replaced the token set"
        );
    }

    // A good file afterwards still takes effect.
    std::fs::write(&path, format!("{OTHER}\n")).expect("rewrite");
    becomes(&url, TOKEN, 401).await;
    assert_eq!(post(&url, Some(OTHER)).await.status(), 200);
}

/// One write of the log, and the thread it came from.
type Written = (std::thread::ThreadId, Vec<u8>);

/// A writer the test can read back. It starts where the log was when the test asked for it.
#[derive(Clone, Default)]
struct Captured {
    lines: Arc<std::sync::Mutex<Vec<Written>>>,
    since: usize,
}

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let line = (std::thread::current().id(), buf.to_vec());
        self.lines.lock().expect("lock").push(line);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Self;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl Captured {
    /// What every test of this file logged.
    fn text(&self) -> String {
        self.written(|_| true)
    }

    /// What this test logged. Its server and its client run on its own thread, so the thread
    /// tells its lines from those of the tests beside it. Their addresses cannot: macOS has one
    /// loopback address.
    fn of_this_test(&self) -> String {
        let here = std::thread::current().id();
        self.written(|thread| thread == here)
    }

    fn written(&self, by: impl Fn(std::thread::ThreadId) -> bool) -> String {
        let lines = self.lines.lock().expect("lock");
        let lines = lines.iter().skip(self.since).filter(|(t, _)| by(*t));
        let bytes: Vec<u8> = lines.flat_map(|(_, line)| line.iter().copied()).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// The process-wide log capture. Global rather than per-thread: a per-thread subscriber
/// loses to a callsite another test's thread registered first, and the debug lines vanish.
/// Every test in this file then logs here, which only widens what the next test checks.
fn captured_log() -> Captured {
    static LOG: std::sync::OnceLock<Captured> = std::sync::OnceLock::new();
    let whole = LOG.get_or_init(|| {
        let captured = Captured::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .finish();
        let _ = tracing::subscriber::set_global_default(subscriber);
        captured
    });
    Captured {
        lines: Arc::clone(&whole.lines),
        since: whole.lines.lock().expect("lock").len(),
    }
}

#[tokio::test]
async fn log_lines_name_the_token_label_and_never_the_token() {
    let captured = captured_log();

    let path = token_file(&format!("alice={TOKEN}\nbob={OTHER}\n"));
    let (url, _metrics) = start(from_file(&path)).await;
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 200);
    assert_eq!(
        post(&url, Some("x".repeat(40).as_str())).await.status(),
        401
    );
    std::fs::write(&path, format!("bob={OTHER}\n")).expect("rewrite");
    becomes(&url, TOKEN, 401).await;

    let log = captured.text();
    assert!(log.contains("token=alice"), "{log}");
    assert!(log.contains("token file reloaded"), "{log}");
    assert!(log.contains("labels=bob"), "{log}");
    for secret in [TOKEN, OTHER] {
        assert!(!log.contains(secret), "a token reached the log: {log}");
    }
}

// ------------------------------------------------------------------ refusals (#220)

/// A client at 127.0.0.`last`, and what the log writes of it. macOS gives the loopback
/// interface one address, 127.0.0.1, so there every client is at that one.
fn client_from(last: u8) -> (reqwest::Client, String) {
    let own = std::net::Ipv4Addr::new(127, 0, 0, last);
    let local =
        std::net::TcpListener::bind((own, 0)).map_or(std::net::Ipv4Addr::LOCALHOST, |_| own);
    let client = reqwest::Client::builder()
        .no_proxy()
        .local_address(Some(local.into()))
        .build()
        .expect("client");
    (client, format!("peer={local}"))
}

async fn post_as(client: &reqwest::Client, url: &str, token: Option<&str>) -> reqwest::Response {
    let mut request = client
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .json(&initialize());
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    request.send().await.expect("request")
}

async fn readiness(url: &str) -> serde_json::Value {
    client()
        .get(format!("{url}/readyz"))
        .header("Authorization", format!("Bearer {TOKEN}"))
        .send()
        .await
        .expect("request")
        .json()
        .await
        .expect("JSON")
}

fn count(report: &serde_json::Value, name: &str) -> u64 {
    report
        .get(name)
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_else(|| panic!("no `{name}` in {report}"))
}

#[tokio::test]
async fn failed_authentications_and_rate_limit_refusals_are_counted() {
    let (url, metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "1")])).await;
    assert_eq!(count(&readiness(&url).await, "auth_failures"), 0);
    assert_eq!(count(&readiness(&url).await, "rate_limited"), 0);

    for _ in 0..3 {
        assert_eq!(post(&url, None).await.status(), 401);
    }
    assert_eq!(
        post(&url, Some("wrong-wrong-wrong-wrong-wrong-wrong"))
            .await
            .status(),
        401
    );
    let mut limited = 0_u64;
    for _ in 0..6 {
        if post(&url, Some(TOKEN)).await.status() == 429 {
            limited += 1;
        }
    }
    assert!(limited >= 1, "the bucket never emptied");

    let report = readiness(&url).await;
    assert_eq!(count(&report, "auth_failures"), 4, "{report}");
    assert_eq!(count(&report, "rate_limited"), limited, "{report}");
    let snapshot = metrics.snapshot();
    assert_eq!(snapshot.auth_failures, 4);
    assert_eq!(snapshot.rate_limited, limited);
}

#[tokio::test]
async fn refusal_log_lines_carry_the_peer_address() {
    let captured = captured_log();
    let (url, _metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "1")])).await;
    let (peer, address) = client_from(2);

    assert_eq!(post_as(&peer, &url, None).await.status(), 401);
    for _ in 0..4 {
        post_as(&peer, &url, Some(TOKEN)).await;
    }

    let log = captured.of_this_test();
    let from_peer = |what: &str| {
        log.lines()
            .any(|l| l.contains(what) && l.contains(&address))
    };
    assert!(from_peer("request refused"), "{log}");
    assert!(from_peer("rate limited"), "{log}");
}

#[tokio::test]
async fn repeated_refusals_are_sampled_and_nobody_is_blocked() {
    let captured = captured_log();
    let (url, metrics) = start(config(&[])).await;
    let (flood, address) = client_from(3);

    for _ in 0..40 {
        assert_eq!(post_as(&flood, &url, None).await.status(), 401);
    }

    // Every refusal is counted; ten lines were written, not forty.
    assert_eq!(metrics.snapshot().auth_failures, 40);
    let lines = captured
        .of_this_test()
        .lines()
        .filter(|l| l.contains("request refused") && l.contains(&address))
        .count();
    assert_eq!(lines, 10, "40 refusals from one peer wrote {lines} lines");

    // Neither the flooding peer nor another is locked out: a valid token still works.
    assert_eq!(post_as(&flood, &url, Some(TOKEN)).await.status(), 200);
    let (other, _) = client_from(4);
    assert_eq!(post_as(&other, &url, Some(TOKEN)).await.status(), 200);
}

// ------------------------------------------------------------------ per-caller limits (#249)

#[tokio::test]
async fn one_tokens_flood_leaves_another_tokens_requests_succeeding() {
    let tokens = format!("alice={TOKEN},bob={OTHER}");
    let (url, metrics) = start(config(&[
        ("TN_MCP_TOKEN", tokens.as_str()),
        ("TN_MCP_RPS", "1"),
        ("TN_MCP_BURST", "2"),
    ]))
    .await;

    let mut limited = 0;
    for _ in 0..12 {
        if post(&url, Some(TOKEN)).await.status() == 429 {
            limited += 1;
        }
    }
    assert!(limited >= 8, "alice was refused only {limited} times of 12");

    // Bob's own budget is whole, and the server ceiling still has room for it.
    assert_eq!(post(&url, Some(OTHER)).await.status(), 200);
    assert_eq!(post(&url, Some(OTHER)).await.status(), 200);
    assert_eq!(metrics.snapshot().rate_limited, limited);
}

#[tokio::test]
async fn a_single_token_still_has_the_one_global_budget() {
    let (url, _metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "2")])).await;
    let mut ok = 0;
    for _ in 0..6 {
        if post(&url, Some(TOKEN)).await.status() == 200 {
            ok += 1;
        }
    }
    assert!((2..=3).contains(&ok), "{ok} requests passed a burst of 2");
}

// ------------------------------------------------------------------ near-miss credentials (#299)

/// A POST to `/mcp` with `authorization` as the whole header value, whatever it says.
async fn post_with_header(url: &str, authorization: &str) -> reqwest::Response {
    client()
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", authorization)
        .json(&initialize())
        .send()
        .await
        .expect("request")
}

#[tokio::test]
async fn a_malformed_authorization_header_is_a_bad_request() {
    // The unit tests in `auth.rs` prove the parser; this proves the route uses it. OAuth 2.1
    // section 5.3 gives a `Bearer` header that is not one token `400` and `invalid_request`
    // (#544). A header of another scheme is below.
    let (url, metrics) = start(config(&[])).await;
    let cases = [
        ("scheme only", "Bearer".to_owned()),
        ("scheme and a space", "Bearer ".to_owned()),
        ("scheme and a colon", format!("Bearer: {TOKEN}")),
        ("not a token's characters", format!("Bearer \"{TOKEN}\"")),
        ("two tokens", format!("Bearer {TOKEN} {TOKEN}")),
        ("two credentials", format!("Bearer {TOKEN}, Bearer {TOKEN}")),
    ];
    for (case, header) in &cases {
        let response = post_with_header(&url, header).await;
        assert_eq!(response.status(), 400, "{case}");
        assert_eq!(
            response
                .headers()
                .get("www-authenticate")
                .and_then(|v| v.to_str().ok()),
            Some(r#"Bearer realm="mcp", error="invalid_request""#),
            "{case}"
        );
        let body = response.text().await.expect("body");
        assert!(
            body.contains("invalid_request") && !body.contains(TOKEN),
            "{case}: {body}"
        );
    }
    // The header twice, a good token in each.
    let twice = client()
        .post(format!("{url}/mcp"))
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Authorization", format!("Bearer {TOKEN}"))
        .json(&initialize())
        .send()
        .await
        .expect("request");
    assert_eq!(twice.status(), 400);
    // Too long to be right, but one token: wrong, not malformed.
    let long = post_with_header(&url, &format!("Bearer {}", "a".repeat(10_000))).await;
    assert_eq!(long.status(), 401);

    let snapshot = metrics.snapshot();
    let malformed = cases.len() as u64 + 1;
    assert_eq!(snapshot.auth_failures, malformed + 1);
    assert_eq!(
        snapshot.auth_refusals.get("not_a_bearer_token"),
        Some(&malformed)
    );
    assert_eq!(snapshot.auth_refusals.get("token_rejected"), Some(&1));
}

/// #547, OAuth 2.1 section 5.3: a client that used another authentication method has sent no
/// bearer credential, so the challenge carries no error code.
#[tokio::test]
async fn a_header_of_another_scheme_is_answered_like_no_header() {
    let challenge = |response: &reqwest::Response| {
        response
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let (url, metrics) = start(config(&[])).await;
    let missing = post(&url, None).await;
    assert_eq!(missing.status(), 401);
    let expected = challenge(&missing);
    assert_eq!(expected.as_deref(), Some(r#"Bearer realm="mcp""#));
    let body = missing.text().await.expect("body");
    let others = [
        format!("Basic {TOKEN}"),
        format!("BASIC {TOKEN}"),
        format!("Digest username=\"{TOKEN}\", realm=\"mcp\""),
        format!("BearerToken {TOKEN}"),
        // Without a scheme before it, the token is where the scheme would be.
        TOKEN.to_owned(),
        String::new(),
    ];
    for header in &others {
        let response = post_with_header(&url, header).await;
        assert_eq!(response.status(), 401, "{header:?}");
        assert_eq!(challenge(&response), expected, "{header:?}");
        assert_eq!(response.text().await.expect("body"), body, "{header:?}");
    }
    let snapshot = metrics.snapshot();
    let refused = others.len() as u64 + 1;
    assert_eq!(snapshot.auth_failures, refused);
    assert_eq!(
        snapshot.auth_refusals.get("no_authorization_header"),
        Some(&refused)
    );
}

#[tokio::test]
async fn a_prefix_of_the_token_and_a_token_of_another_length_are_refused() {
    let (url, _metrics) = start(config(&[])).await;
    let mut attempts: Vec<String> = (1..TOKEN.len())
        .map(|length| TOKEN.get(..length).unwrap_or_default().to_owned())
        .collect();
    attempts.push(format!("{TOKEN}x"));
    attempts.push(format!("{TOKEN}{TOKEN}"));
    attempts.push(TOKEN.get(1..).unwrap_or_default().to_owned());
    for attempt in &attempts {
        assert_eq!(
            post(&url, Some(attempt)).await.status(),
            401,
            "{attempt:?} was accepted"
        );
    }
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 200);
}

#[tokio::test]
async fn concurrent_clients_each_get_the_answer_their_token_deserves() {
    let (url, _metrics) = start(config(&[
        ("TN_MCP_TOKEN", &format!("{TOKEN},{OTHER}")),
        ("TN_MCP_RPS", "1000"),
        ("TN_MCP_BURST", "1000"),
    ]))
    .await;
    let wrong = "ffffffffffffffffffffffffffffffff";
    let mut tasks = Vec::new();
    for n in 0..60_usize {
        let url = url.clone();
        tasks.push(tokio::spawn(async move {
            let (token, expected) = match n % 3 {
                0 => (Some(TOKEN), 200),
                1 => (Some(OTHER), 200),
                _ => (Some(wrong), 401),
            };
            let response = post(&url, token).await;
            (n, response.status().as_u16(), expected)
        }));
    }
    for task in tasks {
        let (n, status, expected) = task.await.expect("task");
        assert_eq!(status, expected, "client {n}");
    }
}

// ------------------------------------------------------------------ security events (#365)

/// The log lines that are events of `kind` and mention `peer`.
fn events(log: &str, kind: &str, peer: &str) -> Vec<String> {
    log.lines()
        .filter(|line| line.contains(&format!("event=\"{kind}\"")) && line.contains(peer))
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn every_request_and_the_start_up_leave_one_security_event_with_boot_label_and_peer() {
    let captured = captured_log();
    let path = token_file(&format!("alice={TOKEN}\n"));
    let mut config = from_file(&path);
    config.requests_per_second = 1;
    config.burst = 1;
    let (url, _metrics) = start(config).await;
    let (peer, address) = client_from(7);

    assert_eq!(post_as(&peer, &url, Some(TOKEN)).await.status(), 200);
    assert_eq!(post_as(&peer, &url, Some(OTHER)).await.status(), 401);
    let mut limited = false;
    for _ in 0..6 {
        limited |= post_as(&peer, &url, Some(TOKEN)).await.status() == 429;
    }
    assert!(limited, "the rate limit never answered");

    let log = captured.of_this_test();
    let boot = tn_observability::boot_id();
    let boot_field = format!("boot=\"{boot}\"");
    let boot_field = if log.contains(&boot_field) {
        boot_field
    } else {
        format!("boot={boot}")
    };

    let served = events(&log, "request", &address);
    assert_eq!(
        served.len(),
        1,
        "one event for the one served request: {log}"
    );
    let served = served.first().expect("one");
    for part in [&boot_field, "token=alice", "status=200", &address] {
        assert!(served.contains(part), "{part} missing from {served}");
    }

    let refused = events(&log, "auth_refused", &address);
    let refused = refused.first().expect("the refusal is an event");
    for part in [&boot_field, "status=401", "reason=", &address] {
        assert!(refused.contains(part), "{part} missing from {refused}");
    }
    assert!(
        !refused.contains("token="),
        "a refusal names no token: {refused}"
    );

    let limited = events(&log, "rate_limited", &address);
    let limited = limited.first().expect("the rate limit is an event");
    for part in [&boot_field, "status=429", "token=alice", &address] {
        assert!(limited.contains(part), "{part} missing from {limited}");
    }

    assert!(
        log.lines()
            .any(|line| line.contains("event=\"startup\"") && line.contains(&boot_field)),
        "no start-up event carrying the boot identifier: {log}"
    );
    for secret in [TOKEN, OTHER] {
        assert!(!log.contains(secret), "a token reached the log");
    }
}

#[tokio::test]
async fn a_request_refused_by_the_origin_check_is_an_origin_refused_event_and_no_request_event() {
    // OBSERVABILITY.md: an Origin refusal is its own event, written before the token is
    // read. With a valid token, no `request` event follows: the route returned before the
    // library was called.
    let captured = captured_log();
    let (url, _metrics) = start(config(&[])).await;
    let (peer, address) = client_from(8);
    let response = peer
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Origin", "https://evil.example")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .json(&initialize())
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 403);
    let log = captured.of_this_test();
    assert!(events(&log, "request", &address).is_empty(), "{log}");
    let refused = events(&log, "origin_refused", &address);
    let refused = refused.first().expect("the refusal is an event");
    for part in [
        "status=403",
        "reason=\"origin_not_allowed\"",
        "refused_from_peer_this_minute=1",
        "lines_left_out=0",
        "boot=",
    ] {
        assert!(refused.contains(part), "{part} missing from {refused}");
    }
    // The header's value is the caller's text and stays out of the log.
    assert!(!refused.contains("evil.example"), "{refused}");
}

#[tokio::test]
async fn a_request_refused_by_the_host_check_is_a_request_event_with_status_403() {
    let captured = captured_log();
    let (url, _metrics) = start(config(&[])).await;
    let (peer, address) = client_from(9);
    let response = peer
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Host", "evil.example")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .json(&initialize())
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 403);
    let log = captured.of_this_test();
    let served = events(&log, "request", &address);
    assert_eq!(served.len(), 1, "{log}");
    assert!(
        served.first().expect("one").contains("status=403"),
        "{served:?}"
    );
}

// ------------------------------------------------------------------ Origin before the token (#527)

/// The body of a refused `Origin`, byte for byte.
const NOT_ALLOWED: &str = r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Forbidden: Origin header is not allowed"}}"#;
/// The body of an `Origin` that does not read as one.
const MALFORMED: &str =
    r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Forbidden: Invalid Origin header"}}"#;

/// Status, content type and body of `initialize` with the given token and `Origin`.
async fn from_origin(url: &str, token: Option<&str>, origin: &[u8]) -> (u16, String, String) {
    let mut request = client()
        .post(format!("{url}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header(
            "Origin",
            reqwest::header::HeaderValue::from_bytes(origin).expect("header bytes"),
        )
        .json(&initialize());
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    (status, content_type, response.text().await.expect("body"))
}

#[tokio::test]
async fn a_disallowed_origin_is_403_whatever_the_token_and_charges_no_rate_limit() {
    let (url, _metrics) = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "1")])).await;
    let expected = |body: &str| (403, "application/json".to_owned(), body.to_owned());
    let evil = b"https://evil.example";

    assert_eq!(from_origin(&url, None, evil).await, expected(NOT_ALLOWED));
    assert_eq!(
        from_origin(&url, Some(OTHER), evil).await,
        expected(NOT_ALLOWED)
    );
    for _ in 0..3 {
        assert_eq!(
            from_origin(&url, Some(TOKEN), evil).await,
            expected(NOT_ALLOWED)
        );
    }
    // The bucket holds one request and none of the above took it.
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 200);
    assert_eq!(post(&url, Some(TOKEN)).await.status(), 429);
    // Past the rate limit the answer is still the Origin's.
    assert_eq!(
        from_origin(&url, Some(TOKEN), evil).await,
        expected(NOT_ALLOWED)
    );
    for malformed in [&b"not an origin"[..], b"", b"https://app.example.com\xff"] {
        assert_eq!(
            from_origin(&url, None, malformed).await,
            expected(MALFORMED),
            "{malformed:?}"
        );
    }

    let report = readiness(&url).await;
    assert_eq!(count(&report, "origin_refused"), 9, "{report}");
    assert_eq!(count(&report, "auth_failures"), 0, "{report}");
    assert_eq!(count(&report, "rate_limited"), 1, "{report}");
}

#[tokio::test]
async fn a_repeated_origin_is_403_without_a_token() {
    // The first value is listed, so only the repetition can be what refuses it.
    let (url, _metrics) = start(config(&[(
        "TN_MCP_ALLOWED_ORIGINS",
        "https://a.example:443",
    )]))
    .await;
    let host = address(&url);
    assert_eq!(
        status_of_raw_request(
            &url,
            &[
                ("Host", &host),
                ("Origin", "https://a.example"),
                ("Origin", "https://b.example")
            ]
        )
        .await,
        403
    );
    assert_eq!(count(&readiness(&url).await, "origin_refused"), 1);
    assert_eq!(count(&readiness(&url).await, "auth_failures"), 0);
}

#[tokio::test]
async fn an_origin_that_passes_still_needs_a_token() {
    let (url, _metrics) = start(config(&[(
        "TN_MCP_ALLOWED_ORIGINS",
        "https://app.example.com:443",
    )]))
    .await;
    for origin in ["https://app.example.com", url.as_str()] {
        assert_eq!(
            from_origin(&url, None, origin.as_bytes()).await.0,
            401,
            "{origin}"
        );
        assert_eq!(
            from_origin(&url, Some(OTHER), origin.as_bytes()).await.0,
            401,
            "{origin}"
        );
        assert_eq!(
            from_origin(&url, Some(TOKEN), origin.as_bytes()).await.0,
            200,
            "{origin}"
        );
    }
    assert_eq!(post(&url, None).await.status(), 401);
    assert_eq!(count(&readiness(&url).await, "origin_refused"), 0);
}

#[tokio::test]
async fn origin_refusals_are_sampled_like_the_others() {
    let captured = captured_log();
    let (url, metrics) = start(config(&[])).await;
    let (flood, address) = client_from(10);
    for _ in 0..40 {
        let response = flood
            .post(format!("{url}/mcp"))
            .header("Origin", "https://evil.example")
            .send()
            .await
            .expect("request");
        assert_eq!(response.status(), 403);
    }
    assert_eq!(metrics.snapshot().origin_refused, 40);
    let lines = events(&captured.of_this_test(), "origin_refused", &address).len();
    assert_eq!(lines, 10, "40 refusals from one peer wrote {lines} lines");
    // They are a kind of their own: the peer's first `401` is still its first.
    let response = flood
        .post(format!("{url}/mcp"))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 401);
    let log = captured.of_this_test();
    let auth = events(&log, "auth_refused", &address);
    assert!(
        auth.first()
            .is_some_and(|line| line.contains("refused_from_peer_this_minute=1 ")),
        "{auth:?}"
    );
}
