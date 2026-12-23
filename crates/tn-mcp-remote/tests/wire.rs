//! The MCP wire behaviour the SDK provides, pinned over raw HTTP (#172).
//!
//! The remote edge builds an `rmcp` `StreamableHttpService` (`serve.rs`), and nearly
//! everything a client sees on the wire is the SDK's: the required-header checks, the status
//! of each refusal, `resultType`, the `serverInfo` entry. No other test reads those. The edge
//! changes two things: a refusal the SDK writes as plain text leaves as a JSON-RPC error
//! (#528, `src/answers.rs`), recognised for the malformed version header by the SDK's text,
//! which these tests pin; and a version header naming a revision the server does not serve
//! is refused before the SDK reads the request (#543), as a mismatch when the body names
//! another (#547).
//!
//! A client of a revision before `2026-07-28` gets a session, which `sessions.rs` pins. The
//! tests here that need a server without sessions start one with `TN_MCP_LEGACY_SESSIONS=0`.
//!
//! `protocol_abuse.rs` pins what malformed input must not leak; this file pins what a
//! well-formed client is told. The client here is `reqwest` and `tokio`'s `TcpStream`, not
//! the SDK client, so a change that both halves of the SDK share still shows.
//!
//! # Written against
//!
//! `rmcp` 3.12.1, observed 2026-12-19, and run again against 3.16.0 the same day with no
//! answer changed. A failure after an SDK upgrade is a change in the
//! SDK to be judged, and the expected value updated on purpose; it is not a flaky test.
//! The answers observed are in `docs/01-program/COMPATIBILITY.md`, section "Wire behaviour
//! pinned over raw HTTP".

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ProtocolVersion, ServerCapabilities,
    ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::{Value, json};
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::io::AsyncWriteExt as _;
use tokio::net::{TcpListener, TcpStream};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// The revisions the pinned SDK answers, oldest first.
const SUPPORTED: [&str; 5] = [
    "2024-11-05",
    "2025-03-26",
    "2025-06-18",
    "2025-11-25",
    "2026-07-28",
];

/// A server with an `echo` tool, and a `wait` tool that records when it starts and when it ends,
/// by cancellation or by drop.
#[derive(Debug, Clone)]
struct Fixture {
    started: Arc<AtomicBool>,
    dropped: Arc<AtomicBool>,
    /// Whether this server serves fewer revisions than the SDK knows.
    narrowed: bool,
}

impl Fixture {
    fn new(narrowed: bool) -> Self {
        Self {
            started: Arc::new(AtomicBool::new(false)),
            dropped: Arc::new(AtomicBool::new(false)),
            narrowed,
        }
    }
}

/// Sets its flag when the future holding it is dropped.
struct OnDrop(Arc<AtomicBool>);
impl Drop for OnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn schema() -> Arc<serde_json::Map<String, Value>> {
    let Value::Object(schema) = json!({"type": "object", "properties": {}}) else {
        unreachable!("built as an object")
    };
    Arc::new(schema)
}

impl ServerHandler for Fixture {
    fn supported_protocol_versions(&self) -> std::borrow::Cow<'static, [ProtocolVersion]> {
        let known = ProtocolVersion::KNOWN_VERSIONS;
        std::borrow::Cow::Borrowed(if self.narrowed {
            known.get(3..).unwrap_or(known)
        } else {
            known
        })
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        matches!(name, "echo" | "wait").then(|| Tool::new(name.to_owned(), "A fixture.", schema()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name == "wait" {
            self.started.store(true, Ordering::SeqCst);
            let _guard = OnDrop(Arc::clone(&self.dropped));
            // Far longer than the test. It ends when the request's cancellation token
            // fires, as `tn_mcp_common::instrument` does for every real tool, or when the
            // future is dropped.
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(600)) => {}
                () = context.ct.cancelled() => {}
            }
        }
        Ok(CallToolResponse::Complete(CallToolResult::success(vec![])))
    }
}

struct Running {
    address: String,
    fixture: Fixture,
}

impl Running {
    fn url(&self) -> String {
        format!("http://{}/mcp", self.address)
    }
}

async fn start() -> Running {
    start_narrowed(false).await
}

async fn start_narrowed(narrowed: bool) -> Running {
    start_with(narrowed, "1").await
}

/// A server that keeps no session for any revision.
async fn start_without_sessions() -> Running {
    start_with(false, "0").await
}

async fn start_with(narrowed: bool, sessions: &str) -> Running {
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
    let address = listener.local_addr().expect("addr").to_string();
    let fixture = Fixture::new(narrowed);
    let served = fixture.clone();
    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::none(),
            move || Ok(served.clone()),
        )
        .await;
    });
    Running { address, fixture }
}

/// What came back, with the headers lower-cased by `http`.
struct Answer {
    status: u16,
    headers: reqwest::header::HeaderMap,
    text: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|e| panic!("not JSON ({e}): {}", self.text))
    }
    fn error_code(&self) -> i64 {
        self.json()["error"]["code"]
            .as_i64()
            .unwrap_or_else(|| panic!("no error code: {}", self.text))
    }
    fn result(&self) -> Value {
        let body = self.json();
        assert!(body.get("error").is_none(), "an error: {}", self.text);
        body["result"].clone()
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client")
}

/// A request builder with the token and the headers a POST needs.
fn post(url: &str) -> reqwest::RequestBuilder {
    client()
        .post(url)
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
}

async fn send(request: reqwest::RequestBuilder) -> Answer {
    let response = request.send().await.expect("request");
    Answer {
        status: response.status().as_u16(),
        headers: response.headers().clone(),
        text: response.text().await.expect("body"),
    }
}

/// The `_meta` every request of `2026-07-28` carries.
fn meta(version: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "wire-test", "version": "0"}
    })
}

/// A `2026-07-28` request: the body, and the headers that must repeat it.
fn modern(url: &str, method: &str, name: Option<&str>, version: &str) -> reqwest::RequestBuilder {
    let mut params = json!({ "_meta": meta(version) });
    if let Some(name) = name {
        params["name"] = json!(name);
        params["arguments"] = json!({});
    }
    let mut request = post(url)
        .header("MCP-Protocol-Version", version)
        .header("Mcp-Method", method);
    if let Some(name) = name {
        request = request.header("Mcp-Name", name);
    }
    request.json(&json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}))
}

fn initialize() -> Value {
    json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "wire-test", "version": "0"}
        }
    })
}

#[tokio::test]
async fn a_modern_call_result_carries_result_type_complete() {
    let server = start().await;
    let answer = send(modern(
        &server.url(),
        "tools/call",
        Some("echo"),
        "2026-07-28",
    ))
    .await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(answer.result()["resultType"], "complete", "{}", answer.text);
}

#[tokio::test]
async fn a_modern_list_result_carries_result_type_complete() {
    let server = start().await;
    let answer = send(modern(&server.url(), "tools/list", None, "2026-07-28")).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(answer.result()["resultType"], "complete", "{}", answer.text);
}

#[tokio::test]
async fn discover_names_the_server_in_result_meta_and_lists_the_revisions() {
    // The specification says a server SHOULD name itself in `_meta`; rmcp does, on
    // `server/discover`, and not on a tool result.
    let server = start().await;
    let answer = send(modern(&server.url(), "server/discover", None, "2026-07-28")).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let result = answer.result();
    let info = &result["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert!(
        info["name"].is_string() && info["version"].is_string(),
        "no serverInfo in _meta: {}",
        answer.text
    );
    assert_eq!(result["supportedVersions"], json!(SUPPORTED), "{result}");
    assert_eq!(result["resultType"], "complete");
}

#[tokio::test]
async fn a_modern_request_without_the_method_header_is_32020_with_status_400() {
    let server = start().await;
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/list",
        "params": { "_meta": meta("2026-07-28") }
    });
    let answer = send(
        post(&server.url())
            .header("MCP-Protocol-Version", "2026-07-28")
            .json(&body),
    )
    .await;
    assert_eq!(answer.status, 400, "{}", answer.text);
    assert_eq!(answer.error_code(), -32020, "{}", answer.text);
}

#[tokio::test]
async fn a_method_header_that_contradicts_the_body_is_32020_with_status_400() {
    let server = start().await;
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": "echo", "arguments": {}, "_meta": meta("2026-07-28") }
    });
    let answer = send(
        post(&server.url())
            .header("MCP-Protocol-Version", "2026-07-28")
            .header("Mcp-Method", "tools/list")
            .json(&body),
    )
    .await;
    assert_eq!(answer.status, 400, "{}", answer.text);
    assert_eq!(answer.error_code(), -32020, "{}", answer.text);
}

#[tokio::test]
async fn a_version_header_that_contradicts_the_body_is_32020_with_status_400() {
    let server = start().await;
    for header in ["2026-07-28", "2025-11-25"] {
        let body_version = if header == "2026-07-28" {
            "2025-11-25"
        } else {
            "2026-07-28"
        };
        let body = json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/list",
            "params": { "_meta": meta(body_version) }
        });
        let answer = send(
            post(&server.url())
                .header("MCP-Protocol-Version", header)
                .header("Mcp-Method", "tools/list")
                .json(&body),
        )
        .await;
        assert_eq!(answer.status, 400, "{header}: {}", answer.text);
        assert_eq!(answer.error_code(), -32020, "{header}: {}", answer.text);
    }
}

#[tokio::test]
async fn a_request_missing_its_required_meta_fields_is_32602_with_status_400() {
    let server = start().await;
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {}
    });
    let answer = send(
        post(&server.url())
            .header("MCP-Protocol-Version", "2026-07-28")
            .header("Mcp-Method", "tools/list")
            .json(&body),
    )
    .await;
    assert_eq!(answer.status, 400, "{}", answer.text);
    assert_eq!(answer.error_code(), -32602, "{}", answer.text);
}

#[tokio::test]
async fn an_unsupported_version_is_32022_with_the_supported_list_and_status_400() {
    let server = start().await;
    let answer = send(modern(&server.url(), "tools/list", None, "2099-01-01")).await;
    assert_eq!(answer.status, 400, "{}", answer.text);
    assert_eq!(answer.error_code(), -32022, "{}", answer.text);
    let data = &answer.json()["error"]["data"];
    assert_eq!(data["requested"], "2099-01-01", "{data}");
    assert_eq!(data["supported"], json!(SUPPORTED), "{data}");
}

/// A legacy `tools/call`, which names no revision in its body.
fn legacy_call() -> Value {
    json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "echo", "arguments": {} }
    })
}

/// The answer is a refusal the edge rewrote from the SDK's plain text.
fn assert_rewritten(answer: &Answer, status: u16, code: i64, message: &str) {
    assert_refusal(answer, &Value::Null, status, code, message);
}

/// The answer is a refusal the edge wrote, for the request `id`.
fn assert_refusal(answer: &Answer, id: &Value, status: u16, code: i64, message: &str) {
    assert_eq!(answer.status, status, "{}", answer.text);
    assert_eq!(
        answer
            .headers
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("application/json"),
        "{}",
        answer.text
    );
    assert_eq!(
        answer
            .headers
            .get("content-length")
            .and_then(|v| v.to_str().ok()),
        Some(answer.text.len().to_string().as_str())
    );
    let body = answer.json();
    assert_eq!(body["jsonrpc"], "2.0", "{}", answer.text);
    assert_eq!(body.get("id"), Some(id), "{}", answer.text);
    assert_eq!(body["error"]["code"], code, "{}", answer.text);
    assert_eq!(body["error"]["message"], message, "{}", answer.text);
}

#[tokio::test]
async fn an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it() {
    // The edge refuses this one, with the code, the data and the request id the SDK itself
    // sends when the body's `_meta` names the revision (#528, #543). A server that serves
    // fewer revisions lists its own.
    for narrowed in [false, true] {
        let server = start_narrowed(narrowed).await;
        let header_alone = send(
            post(&server.url())
                .header("MCP-Protocol-Version", "2099-01-01")
                .json(&legacy_call()),
        )
        .await;
        assert_refusal(
            &header_alone,
            &json!(2),
            400,
            -32022,
            "Unsupported protocol version",
        );
        let in_meta = send(modern(&server.url(), "tools/list", None, "2099-01-01")).await;
        assert_eq!(in_meta.error_code(), -32022, "{}", in_meta.text);
        assert_eq!(
            header_alone.json()["error"],
            in_meta.json()["error"],
            "narrowed: {narrowed}"
        );
        assert_eq!(
            header_alone.json()["error"]["data"]["requested"],
            "2099-01-01"
        );
    }
}

#[tokio::test]
async fn a_version_header_that_is_not_text_is_32020_with_status_400() {
    let server = start().await;
    let header = reqwest::header::HeaderValue::from_bytes(b"2025-11-25\xff").expect("bytes");
    let answer = send(
        post(&server.url())
            .header("MCP-Protocol-Version", header)
            .json(&legacy_call()),
    )
    .await;
    assert_rewritten(
        &answer,
        400,
        -32020,
        "Bad Request: Invalid MCP-Protocol-Version header encoding",
    );
}

#[tokio::test]
async fn an_accept_header_without_the_event_stream_is_a_406_json_rpc_error() {
    let server = start().await;
    let answer = send(
        client()
            .post(server.url())
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&initialize()),
    )
    .await;
    assert_rewritten(
        &answer,
        406,
        -32600,
        "Not Acceptable: Client must accept both application/json and text/event-stream",
    );
}

#[tokio::test]
async fn a_body_that_is_not_declared_json_is_a_415_json_rpc_error() {
    let server = start().await;
    let answer = send(
        client()
            .post(server.url())
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("Content-Type", "text/plain")
            .header("Accept", "application/json, text/event-stream")
            .body(initialize().to_string()),
    )
    .await;
    assert_rewritten(
        &answer,
        415,
        -32600,
        "Unsupported Media Type: Content-Type must be application/json",
    );
}

#[tokio::test]
async fn a_method_the_sdk_refuses_is_a_405_json_rpc_error_that_keeps_allow() {
    let server = start_without_sessions().await;
    for method in [reqwest::Method::GET, reqwest::Method::PUT] {
        let answer = send(
            client()
                .request(method, server.url())
                .header("Authorization", format!("Bearer {TOKEN}"))
                .header("Accept", "text/event-stream"),
        )
        .await;
        assert_rewritten(&answer, 405, -32600, "Method Not Allowed");
        assert_eq!(
            answer.headers.get("allow").and_then(|v| v.to_str().ok()),
            Some("POST")
        );
    }
}

#[tokio::test]
async fn a_disallowed_host_is_a_403_json_rpc_error() {
    let server = start().await;
    let answer = send(
        post(&server.url())
            .header("Host", "evil.example")
            .json(&initialize()),
    )
    .await;
    assert_rewritten(
        &answer,
        403,
        -32600,
        "Forbidden: Host header is not allowed",
    );
}

/// The SDK's service with the edge's settings, without the edge.
async fn sdk_alone(
    headers: &[(&str, &str)],
    body: &Value,
) -> (u16, Vec<(String, String)>, Vec<u8>) {
    use http_body_util::BodyExt as _;
    use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
    use rmcp::transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService,
    };

    let mut config = StreamableHttpServerConfig::default();
    config.legacy_session_mode = false;
    config.json_response = true;
    let fixture = Fixture::new(false);
    let service = StreamableHttpService::new(
        move || Ok(fixture.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let mut request = http::Request::builder().method("POST").uri("/mcp");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request
        .body(http_body_util::Full::new(bytes::Bytes::from(
            body.to_string(),
        )))
        .expect("request");
    let response = service.handle(request).await;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(n, v)| (n.to_string(), v.to_str().unwrap_or_default().to_owned()))
        .collect();
    let body = response.into_body().collect().await.expect("body");
    (status, headers, body.to_bytes().to_vec())
}

#[tokio::test]
async fn an_answer_and_a_json_rpc_error_of_the_sdk_pass_through_byte_for_byte() {
    let server = start_without_sessions().await;
    let modern_headers = [
        ("Host", "localhost"),
        ("Content-Type", "application/json"),
        ("Accept", "application/json, text/event-stream"),
        ("MCP-Protocol-Version", "2099-01-01"),
        ("Mcp-Method", "tools/list"),
    ];
    let refused = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/list",
        "params": { "_meta": meta("2099-01-01") }
    });
    for (headers, body, status) in [
        (&modern_headers[..3], initialize(), 200),
        (&modern_headers[..], refused, 400),
    ] {
        let (sdk_status, sdk_headers, sdk_body) = sdk_alone(headers, &body).await;
        assert_eq!(sdk_status, status);
        let mut request = client()
            .post(server.url())
            .header("Authorization", format!("Bearer {TOKEN}"))
            .body(body.to_string());
        for (name, value) in headers.iter().filter(|(name, _)| *name != "Host") {
            request = request.header(*name, *value);
        }
        let through = send(request).await;
        assert_eq!(through.status, status, "{}", through.text);
        assert_eq!(through.text.as_bytes(), sdk_body, "{status}");
        for (name, value) in sdk_headers {
            assert_eq!(
                through.headers.get(&name).and_then(|v| v.to_str().ok()),
                Some(value.as_str()),
                "{name}"
            );
        }
    }
}

#[tokio::test]
async fn an_unknown_method_is_32601_naming_the_method_and_status_200_or_404() {
    // 200 for a legacy request, 404 for a modern one: the SDK maps "method not found"
    // to the status of the revision's convention.
    let server = start_without_sessions().await;
    let legacy =
        send(post(&server.url()).json(&json!({"jsonrpc": "2.0", "id": 3, "method": "nope/x"})))
            .await;
    assert_eq!(legacy.status, 200, "{}", legacy.text);
    assert_eq!(legacy.error_code(), -32601);
    assert_eq!(legacy.json()["error"]["message"], "nope/x");

    let modern = send(modern(&server.url(), "nope/x", None, "2026-07-28")).await;
    assert_eq!(modern.status, 404, "{}", modern.text);
    assert_eq!(modern.error_code(), -32601);
}

#[tokio::test]
async fn a_legacy_initialize_is_answered_without_a_session() {
    let server = start_without_sessions().await;
    let answer = send(post(&server.url()).json(&initialize())).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(answer.result()["protocolVersion"], "2025-11-25");
}

#[tokio::test]
async fn no_answer_carries_a_session_id() {
    let server = start_without_sessions().await;
    let url = server.url();
    let requests = [
        post(&url).json(&initialize()),
        modern(&url, "tools/call", Some("echo"), "2026-07-28"),
        modern(&url, "server/discover", None, "2026-07-28"),
        modern(&url, "tools/list", None, "2099-01-01"),
    ];
    for request in requests {
        let answer = send(request).await;
        assert!(
            !answer
                .headers
                .keys()
                .any(|name| name.as_str().contains("session")),
            "a session header on {}: {:?}",
            answer.status,
            answer.headers
        );
    }
}

#[tokio::test]
async fn a_session_id_the_client_supplies_is_ignored() {
    let server = start_without_sessions().await;
    let url = server.url();
    let plain = send(modern(&url, "tools/list", None, "2026-07-28")).await;
    let with_id = send(
        modern(&url, "tools/list", None, "2026-07-28").header("Mcp-Session-Id", "does-not-exist"),
    )
    .await;
    assert_eq!(with_id.status, 200, "{}", with_id.text);
    assert_eq!(with_id.text, plain.text);
    assert!(with_id.headers.get("mcp-session-id").is_none());

    let initialized = send(post(&url).header("Mcp-Session-Id", "x").json(&initialize())).await;
    assert_eq!(initialized.status, 200, "{}", initialized.text);
}

#[tokio::test]
async fn a_call_is_served_without_any_earlier_request() {
    // Stateless: the first request this server ever sees is a `tools/call`, and it works.
    let server = start().await;
    let answer = send(modern(
        &server.url(),
        "tools/call",
        Some("echo"),
        "2026-07-28",
    ))
    .await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    // And on a fresh connection, the same again.
    let again = send(modern(
        &server.url(),
        "tools/call",
        Some("echo"),
        "2026-07-28",
    ))
    .await;
    assert_eq!(again.status, 200);
    assert_eq!(again.text, answer.text);
}

#[tokio::test]
async fn get_and_delete_on_the_endpoint_are_405() {
    let server = start_without_sessions().await;
    let url = server.url();
    let get = send(
        client()
            .get(&url)
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("Accept", "text/event-stream"),
    )
    .await;
    assert_eq!(get.status, 405, "{}", get.text);
    assert_eq!(
        get.headers.get("allow").and_then(|v| v.to_str().ok()),
        Some("POST")
    );

    let delete = send(
        client()
            .delete(&url)
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("Mcp-Session-Id", "does-not-exist"),
    )
    .await;
    assert_eq!(delete.status, 405, "{}", delete.text);
    assert_eq!(
        delete.headers.get("allow").and_then(|v| v.to_str().ok()),
        Some("POST")
    );
}

#[tokio::test]
async fn answers_are_plain_json_not_an_event_stream() {
    let server = start().await;
    let answer = send(modern(
        &server.url(),
        "tools/call",
        Some("echo"),
        "2026-07-28",
    ))
    .await;
    let content_type = answer
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("application/json"),
        "{content_type}"
    );
}

/// The code depends on the body, and the refusal does not (#547).
#[tokio::test]
async fn an_initialize_with_an_unserved_version_header_is_400_whatever_its_body_says() {
    for sessions in ["1", "0"] {
        let server = start_with(false, sessions).await;
        for (body_version, code) in [("2099-01-01", -32022), ("2025-11-25", -32020)] {
            let answer = send(initialize_at(&server.url(), "2099-01-01", body_version)).await;
            assert_eq!(answer.status, 400, "{body_version}: {}", answer.text);
            assert_eq!(answer.error_code(), code, "{}", answer.text);
            if code == -32022 {
                let error = &answer.json()["error"];
                assert_eq!(error["data"]["requested"], "2099-01-01");
                assert_eq!(error["data"]["supported"], json!(SUPPORTED));
            }
            assert_eq!(answer.json()["id"], 1, "the request's own id");
            assert!(answer.headers.get("mcp-session-id").is_none());
        }
    }
}

/// An `initialize` whose header names `header` and whose body names `body`.
fn initialize_at(url: &str, header: &str, body: &str) -> reqwest::RequestBuilder {
    let mut message = initialize();
    message["params"]["protocolVersion"] = json!(body);
    post(url)
        .header("MCP-Protocol-Version", header)
        .json(&message)
}

/// #547: a body that names no version contradicts no header.
#[tokio::test]
async fn an_unserved_header_beside_a_body_that_names_no_version_is_32022() {
    let server = start_with(false, "1").await;
    let mut unnamed = initialize();
    unnamed["params"]
        .as_object_mut()
        .expect("an object")
        .remove("protocolVersion");
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    for body in [unnamed, list] {
        let request = post(&server.url()).header("MCP-Protocol-Version", "2099-01-01");
        let answer = send(request.json(&body)).await;
        assert_eq!(answer.status, 400, "{body}: {}", answer.text);
        assert_eq!(answer.error_code(), -32022, "{body}: {}", answer.text);
        assert_eq!(answer.json()["id"], 1, "{body}: {}", answer.text);
    }
}

/// #547: the mismatch is judged first, so it does not matter which of the two is served.
#[tokio::test]
async fn a_header_and_a_body_that_name_different_versions_are_32020_whichever_is_served() {
    for sessions in ["1", "0"] {
        let server = start_with(false, sessions).await;
        let url = server.url();
        for (header, body) in [
            ("2099-01-01", "2025-11-25"),
            ("2099-01-01", "2026-07-28"),
            ("2025-11-25", "2099-01-01"),
            ("2025-06-18", "2025-11-25"),
            ("2026-07-28", "2025-11-25"),
            ("2099-01-01", "2098-01-01"),
        ] {
            let list = json!({
                "jsonrpc": "2.0", "id": 7, "method": "tools/list",
                "params": { "_meta": meta(body) }
            });
            let list = post(&url)
                .header("MCP-Protocol-Version", header)
                .header("Mcp-Method", "tools/list")
                .json(&list);
            for (request, id) in [(initialize_at(&url, header, body), 1), (list, 7)] {
                let answer = send(request).await;
                let what = format!("{header}, {body}, sessions {sessions}: {}", answer.text);
                assert_eq!(answer.status, 400, "{what}");
                assert_eq!(answer.error_code(), -32020, "{what}");
                assert_eq!(answer.json()["id"], id, "{what}");
                assert_eq!(
                    answer.headers["content-length"],
                    answer.text.len().to_string().as_str(),
                    "{what}"
                );
                assert!(answer.headers.get("mcp-session-id").is_none(), "{what}");
            }
        }
    }
}

#[tokio::test]
async fn a_version_header_that_is_not_text_is_32020_on_every_kind_of_request() {
    let header = reqwest::header::HeaderValue::from_bytes(b"2025-11-25\xff").expect("bytes");
    for sessions in ["1", "0"] {
        let server = start_with(false, sessions).await;
        let list = json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/list",
            "params": { "_meta": meta("2026-07-28") }
        });
        for body in [initialize(), list] {
            let answer = send(
                post(&server.url())
                    .header("MCP-Protocol-Version", header.clone())
                    .header("Mcp-Method", body["method"].as_str().expect("text"))
                    .json(&body),
            )
            .await;
            assert_eq!(answer.status, 400, "{}", answer.text);
            assert_eq!(
                answer.error_code(),
                -32020,
                "{sessions}: {body}: {}",
                answer.text
            );
        }
    }
}

#[tokio::test]
async fn an_initialize_with_a_header_only_the_sdk_knows_is_400_on_a_narrower_server() {
    let server = start_narrowed(true).await;
    let mut body = initialize();
    body["params"]["protocolVersion"] = json!("2025-03-26");
    let answer = send(
        post(&server.url())
            .header("MCP-Protocol-Version", "2025-03-26")
            .json(&body),
    )
    .await;
    assert_eq!(answer.status, 400, "{}", answer.text);
    assert_eq!(answer.error_code(), -32022, "{}", answer.text);
}

#[tokio::test]
async fn an_initialize_without_the_header_is_negotiated_and_a_served_header_passes() {
    let server = start().await;
    let mut unknown = initialize();
    unknown["params"]["protocolVersion"] = json!("2099-01-01");
    let negotiated = send(post(&server.url()).json(&unknown)).await;
    assert_eq!(negotiated.status, 200, "{}", negotiated.text);
    assert!(
        negotiated
            .text
            .contains("\"protocolVersion\":\"2025-11-25\""),
        "{}",
        negotiated.text
    );
    for version in ["2025-06-18", "2025-11-25"] {
        let mut body = initialize();
        body["params"]["protocolVersion"] = json!(version);
        let answer = send(
            post(&server.url())
                .header("MCP-Protocol-Version", version)
                .json(&body),
        )
        .await;
        assert_eq!(answer.status, 200, "{version}: {}", answer.text);
        let named = format!("\"protocolVersion\":\"{version}\"");
        assert!(answer.text.contains(&named), "{}", answer.text);
    }
}

#[tokio::test]
async fn an_unserved_version_header_is_checked_after_the_token_and_the_host() {
    let server = start().await;
    let unserved = |token: &str| {
        client()
            .post(server.url())
            .header("Authorization", format!("Bearer {token}"))
            .header("MCP-Protocol-Version", "2099-01-01")
            .json(&initialize())
    };
    assert_eq!(send(unserved("wrong")).await.status, 401);
    let host = send(unserved(TOKEN).header("Host", "evil.example")).await;
    assert_eq!(host.status, 403, "{}", host.text);
    let get = send(
        client()
            .get(server.url())
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("MCP-Protocol-Version", "2099-01-01"),
    )
    .await;
    assert_eq!(get.status, 400, "{}", get.text);
    assert_eq!(get.error_code(), -32022, "{}", get.text);
}

#[tokio::test]
async fn with_sessions_on_a_modern_request_gets_no_session_and_ignores_one_it_names() {
    let server = start().await;
    let url = server.url();
    for request in [
        modern(&url, "tools/call", Some("echo"), "2026-07-28"),
        modern(&url, "server/discover", None, "2026-07-28"),
        modern(&url, "tools/list", None, "2026-07-28").header("Mcp-Session-Id", "no-such"),
    ] {
        let answer = send(request).await;
        assert_eq!(answer.status, 200, "{}", answer.text);
        assert!(answer.headers.get("mcp-session-id").is_none());
        assert!(answer.json().get("result").is_some(), "{}", answer.text);
    }
}

/// Poll `flag` for up to `within`.
async fn becomes_true(flag: &AtomicBool, within: Duration) -> Option<Duration> {
    let began = Instant::now();
    while began.elapsed() < within {
        if flag.load(Ordering::SeqCst) {
            return Some(began.elapsed());
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    None
}

#[tokio::test]
async fn closing_the_connection_cancels_a_call_that_has_not_answered() {
    let server = start().await;
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": "wait", "arguments": {}, "_meta": meta("2026-07-28") }
    })
    .to_string();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Accept: application/json, text/event-stream\r\nContent-Type: application/json\r\n\
         MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: wait\r\n\
         Content-Length: {}\r\n\r\n{body}",
        server.address,
        body.len()
    );
    let mut socket = TcpStream::connect(&server.address).await.expect("connect");
    socket.write_all(request.as_bytes()).await.expect("send");
    assert!(
        becomes_true(&server.fixture.started, Duration::from_secs(5))
            .await
            .is_some(),
        "the call never started"
    );
    assert!(
        !server.fixture.dropped.load(Ordering::SeqCst),
        "ended before the connection closed"
    );

    drop(socket);

    let after = becomes_true(&server.fixture.dropped, Duration::from_secs(10)).await;
    assert!(
        after.is_some(),
        "the call was still running ten seconds after its connection closed: the request token was not cancelled (the deadline is 600 s)"
    );
}
