//! Protocol abuse over a real socket (#221, #299).
//!
//! Structural validation of MCP messages is done by the rmcp SDK, not by this repository.
//! These tests send malformed and unexpected HTTP and JSON-RPC input to the Streamable HTTP
//! edge, with a valid token, and pin what an operator can rely on:
//!
//! - each input is answered with a 4xx status or a JSON-RPC error, never a 2xx result and
//!   never a 5xx;
//! - no answer carries internal detail: a source path, a Rust type or module path, a panic
//!   message or a stack trace (the deny list is [`DENY`]);
//! - the server keeps answering a valid call afterwards, on a new connection.
//!
//! # What is pinned, and what is not
//!
//! The assertions check the *class* of the answer (client error or JSON-RPC error) and the
//! absence of detail, not exact status codes or wording: rmcp may legitimately change either
//! in an upgrade. The answers observed on the pinned rmcp (2026-12-19) were:
//!
//! | Input | Answer |
//! |---|---|
//! | invalid JSON, truncated JSON, empty body, invalid UTF-8 | 400, JSON-RPC `-32700` "Parse error" with the position |
//! | a JSON-RPC batch, `[]`, a bare number, wrong field types, no `method` | 400, `-32600` "unrecognized JSON-RPC message" |
//! | an unknown method, or `tools/call` first, without a session | 400, `-32600` "Session ID is required"; with `TN_MCP_LEGACY_SESSIONS=0`, 200 and `-32601` naming the method |
//! | `MCP-Protocol-Version` that disagrees with `initialize` | 400, `-32600`, naming both values |
//! | `MCP-Protocol-Version` the server does not serve | 400, `-32022`, listing the served revisions |
//! | `PUT`, `PATCH`, `TRACE`, an invented method | 405 |
//! | `GET`, `DELETE` without a session | 400, `-32600` "Session ID is required" |
//! | `Content-Type` other than JSON / `Accept` without both types | 415 / 406 |
//! | a header block of 1 MiB, 2000 headers | 4xx or the connection closed |
//!
//! Two things are worth knowing and are not defects: a parse error carries the position
//! `serde_json` found it at, and the version-mismatch answer echoes the header value the
//! client sent. Both are the caller's own input or a line and column; neither names a path,
//! a type or a stack.
//!
//! # Re-run after every rmcp upgrade
//!
//! These tests are the repository's only observation of how rmcp answers malformed input
//! over HTTP. After every rmcp upgrade run `cargo test -p tn-mcp-remote --test
//! protocol_abuse` and read any failure as a change in the SDK to be judged, not as a flaky
//! test. `docs/01-program/TESTING-STRATEGY.md` says the same.
//!
//! # Review of the rmcp request path (2026-12-19)
//!
//! A request reaches rmcp's `StreamableHttpService` only after the edge has authenticated it
//! and rate limited it. rmcp then checks, in this order: the `Host` and `Origin` allowlists
//! (403), the HTTP method (POST, GET and DELETE; other methods get 405), the `Accept`
//! header (406), the `Content-Type` header (415), the body size while it streams (413), and
//! finally parses the body as one JSON-RPC message. A body that is not a JSON-RPC message is
//! a 4xx with a short fixed description; a JSON-RPC request the server does not implement is
//! answered with a JSON-RPC error. None of those paths formats a path or a type name into
//! the answer: the tests below confirm it for the six inputs of #221 and for a call made
//! before `initialize`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::ServerHandler;
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// What no answer may contain. A source path, the module separator of a Rust type or
/// function path, a panic message, a backtrace frame, or the name of the error types an
/// SDK would leak by formatting them with `{:?}`.
const DENY: &[&str] = &[
    "src/",
    ".rs",
    "::",
    "panicked at",
    "stack backtrace",
    "RUST_BACKTRACE",
    "rmcp",
    "serde_json",
    "hyper",
    "tokio",
    "thread '",
    "Error {",
    "Utf8Error",
    "/home/",
    "/root/",
    "/usr/",
    "/tmp/",
    "C:\\",
];

#[derive(Debug, Clone)]
struct Bare;
impl ServerHandler for Bare {}

async fn start() -> String {
    start_with("1").await
}

/// A server that opens sessions (`"1"`) or keeps none (`"0"`).
async fn start_with(sessions: &str) -> String {
    let pairs = [
        ("TN_MCP_TOKEN", TOKEN),
        ("TN_MCP_BIND", "127.0.0.1:0"),
        ("TN_MCP_LEGACY_SESSIONS", sessions),
    ];
    let config = RemoteConfig::resolve(|key| {
        pairs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| (*v).to_owned())
    })
    .expect("valid configuration");
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::none(),
            || Ok(Bare),
        )
        .await;
    });
    address.to_string()
}

/// What came back: the status line's code and everything after the header block.
struct Answer {
    status: u16,
    head: String,
    body: String,
}

/// Send `request` bytes as they are on a new connection and read the answer to its end.
async fn raw(address: &str, request: &[u8]) -> Answer {
    let mut socket = TcpStream::connect(address).await.expect("connect");
    // A server may answer and close before it has read everything (an oversize header
    // block), which makes the write fail with a reset. The answer is still read.
    let _ = socket.write_all(request).await;
    let mut received = Vec::new();
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        socket.read_to_end(&mut received),
    )
    .await;
    let text = String::from_utf8_lossy(&received).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    Answer {
        status,
        head: head.to_owned(),
        body: body.to_owned(),
    }
}

/// A POST to `/mcp` with a valid token, `extra` header lines and `body`.
fn post(address: &str, extra: &str, body: &str) -> Vec<u8> {
    format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Accept: application/json, text/event-stream\r\nContent-Type: application/json\r\n\
         Connection: close\r\n{extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"abuse-test","version":"0"}}}"#;

/// A JSON-RPC error somewhere in the answer: the body of a 2xx, or the body of a 4xx.
fn is_json_rpc_error(body: &str) -> bool {
    let text = body
        .lines()
        .find_map(|line| line.strip_prefix("data:"))
        .unwrap_or(body)
        .trim();
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .is_some_and(|value| value.get("error").is_some())
}

/// The answer is a refusal: a 4xx, or a JSON-RPC error. Never a result, never a 5xx.
fn assert_refused(case: &str, answer: &Answer) {
    assert!(
        (400..500).contains(&answer.status) || is_json_rpc_error(&answer.body),
        "{case}: expected a 4xx or a JSON-RPC error, got {} {:?}",
        answer.status,
        answer.body
    );
    assert!(
        answer.status < 500,
        "{case}: a malformed request must not be a server error, got {}",
        answer.status
    );
    assert!(
        !answer.body.contains("\"result\""),
        "{case}: a refused request produced a result: {:?}",
        answer.body
    );
    assert_no_detail(case, answer);
}

/// Nothing from [`DENY`] in the status line, the headers or the body.
fn assert_no_detail(case: &str, answer: &Answer) {
    for text in [&answer.head, &answer.body] {
        let lower = text.to_lowercase();
        for needle in DENY {
            assert!(
                !lower.contains(&needle.to_lowercase()),
                "{case}: the answer contains {needle:?}: head {:?} body {:?}",
                answer.head,
                answer.body
            );
        }
    }
}

/// The server still answers a valid `initialize` with a result.
async fn still_serves(case: &str, address: &str) {
    let answer = raw(address, &post(address, "", INITIALIZE)).await;
    assert_eq!(
        answer.status, 200,
        "{case}: a valid call after the abuse failed: {:?}",
        answer.body
    );
    assert!(
        answer.body.contains("protocolVersion"),
        "{case}: a valid call after the abuse got no result: {:?}",
        answer.body
    );
}

#[tokio::test]
async fn invalid_json_is_refused_without_detail() {
    let address = start().await;
    for (case, body) in [
        ("not json", "this is not json"),
        (
            "truncated json",
            r#"{"jsonrpc":"2.0","id":1,"method":"init"#,
        ),
        ("empty body", ""),
        ("a bare number", "42"),
        ("wrong types", r#"{"jsonrpc":2,"id":[],"method":{}}"#),
        ("missing method", r#"{"jsonrpc":"2.0","id":1}"#),
    ] {
        let answer = raw(&address, &post(&address, "", body)).await;
        assert_refused(case, &answer);
        still_serves(case, &address).await;
    }
}

#[tokio::test]
async fn invalid_utf8_is_refused_without_detail() {
    let address = start().await;
    let mut request = post(&address, "", "XXXX");
    let at = request.len() - 4;
    request.truncate(at);
    request.extend_from_slice(&[0xff, 0xfe, 0xfd, 0xfc]);
    let answer = raw(&address, &request).await;
    assert_refused("invalid utf-8", &answer);
    still_serves("invalid utf-8", &address).await;
}

#[tokio::test]
async fn a_json_rpc_batch_is_refused_without_detail() {
    // 2025-06-18 removed batching; a server of the 2026-07-28 revision does not accept it.
    let address = start().await;
    let batch =
        format!("[{INITIALIZE},{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}}]");
    let answer = raw(&address, &post(&address, "", &batch)).await;
    assert_refused("batch", &answer);
    still_serves("batch", &address).await;
    let empty = raw(&address, &post(&address, "", "[]")).await;
    assert_refused("empty batch", &empty);
    still_serves("empty batch", &address).await;
}

#[tokio::test]
async fn an_unknown_method_is_a_json_rpc_error_without_detail() {
    // Without a session the request stops at the missing header; a server that keeps none
    // hands it to the method lookup.
    for sessions in ["1", "0"] {
        let address = start_with(sessions).await;
        let body = r#"{"jsonrpc":"2.0","id":7,"method":"no/such/method","params":{}}"#;
        let answer = raw(&address, &post(&address, "", body)).await;
        assert_refused("unknown method", &answer);
        still_serves("unknown method", &address).await;
    }
}

#[tokio::test]
async fn a_protocol_version_header_that_disagrees_with_the_body_is_refused() {
    let address = start().await;
    for (case, header) in [
        ("an older revision", "MCP-Protocol-Version: 2024-11-05\r\n"),
        (
            "an unknown revision",
            "MCP-Protocol-Version: 1999-01-01\r\n",
        ),
        ("garbage", "MCP-Protocol-Version: ../../etc/passwd\r\n"),
    ] {
        let answer = raw(&address, &post(&address, header, INITIALIZE)).await;
        assert_refused(case, &answer);
        still_serves(case, &address).await;
    }
}

#[tokio::test]
async fn an_unsupported_http_method_is_refused_without_detail() {
    let address = start().await;
    for method in ["PUT", "PATCH", "DELETE", "TRACE", "FROBNICATE"] {
        let request = format!(
            "{method} /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
             Accept: application/json, text/event-stream\r\nConnection: close\r\n\
             Content-Length: 0\r\n\r\n"
        );
        let answer = raw(&address, request.as_bytes()).await;
        assert_refused(method, &answer);
        still_serves(method, &address).await;
    }
}

#[tokio::test]
async fn a_get_on_the_endpoint_does_not_open_a_session() {
    let address = start().await;
    let request = format!(
        "GET /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Accept: text/event-stream\r\nConnection: close\r\n\r\n"
    );
    let answer = raw(&address, request.as_bytes()).await;
    assert_refused("GET", &answer);
    still_serves("GET", &address).await;
}

#[tokio::test]
async fn an_oversize_header_block_is_refused_without_detail() {
    let address = start().await;
    // A single header value of 1 MiB, past hyper's header-block limit.
    let padding = "a".repeat(1024 * 1024);
    let request = post(&address, &format!("X-Padding: {padding}\r\n"), INITIALIZE);
    let answer = raw(&address, &request).await;
    assert!(
        (400..500).contains(&answer.status) || answer.status == 0,
        "oversize headers: expected a 4xx or a closed connection, got {} {:?}",
        answer.status,
        answer.head
    );
    assert_no_detail("oversize headers", &answer);
    still_serves("oversize headers", &address).await;

    // Very many small headers.
    let many: String = (0..2000).map(|n| format!("X-H{n}: v\r\n")).collect();
    let answer = raw(&address, &post(&address, &many, INITIALIZE)).await;
    assert!(
        (400..500).contains(&answer.status) || answer.status == 0,
        "many headers: got {} {:?}",
        answer.status,
        answer.head
    );
    assert_no_detail("many headers", &answer);
    still_serves("many headers", &address).await;
}

#[tokio::test]
async fn a_call_before_initialisation_is_refused_without_detail() {
    // A fresh connection that opens with `tools/call` and never sent `initialize`.
    for sessions in ["1", "0"] {
        let address = start_with(sessions).await;
        let body = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"x","arguments":{}}}"#;
        let answer = raw(&address, &post(&address, "", body)).await;
        assert_no_detail("tools/call first", &answer);
        assert!(
            answer.status < 500,
            "tools/call first: server error {} {:?}",
            answer.status,
            answer.body
        );
        assert!(
            !answer.body.contains("\"result\""),
            "tools/call first produced a result: {:?}",
            answer.body
        );
        still_serves("tools/call first", &address).await;
    }
}

#[tokio::test]
async fn a_wrong_content_type_and_a_missing_accept_are_refused() {
    let address = start().await;
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Accept: application/json, text/event-stream\r\nContent-Type: text/plain\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{INITIALIZE}",
        INITIALIZE.len()
    );
    assert_refused("text/plain", &raw(&address, request.as_bytes()).await);
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Content-Type: application/json\r\nAccept: image/png\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{INITIALIZE}",
        INITIALIZE.len()
    );
    assert_refused("accept image/png", &raw(&address, request.as_bytes()).await);
    still_serves("content negotiation", &address).await;
}
