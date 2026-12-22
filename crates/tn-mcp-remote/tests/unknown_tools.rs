//! Calling tools that do not exist must not grow the server's memory (SEC-04).
//!
//! # The advisory
//!
//! RUSTSEC-2026-0461: rmcp's Streamable HTTP service before 3.6 kept a map from tool name
//! to input schema with no eviction, and filled it for names that did not exist and for
//! requests it then answered with an error. Every distinct name stayed resident. A remote
//! deployment — behind any token — could be grown until it
//! was killed, by asking for tools with fresh names. rmcp 3.12, which this workspace uses,
//! looks the name up in the tool list and keeps nothing.
//!
//! # What this checks
//!
//! The behaviour, not the dependency's source: hundreds of `tools/call` requests, each
//! naming a different tool sixteen kilobytes long, over a real socket to the real edge.
//! Kept, they would hold several megabytes; the resident set must not grow by anything
//! like that. And so the absence of growth means something, the same measurement is then
//! shown to see that much memory when the test itself holds it.
//!
//! In a binary of its own, so that no other test shares the process whose memory is read,
//! and on one thread, so allocator arenas do not multiply with the workers. Linux only:
//! the resident set is read from `/proc/self/status`.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::net::TcpListener;

/// A server with one tool, so a `tools/call` for any other name is answered by the
/// handler as an unknown tool — the transport and the handler both look the name up,
/// which is the path the advisory's cache sat on.
#[derive(Debug, Clone)]
struct OneTool;

impl ServerHandler for OneTool {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        (name == "echo").then(|| {
            let schema = serde_json::json!({"type": "object", "properties": {}});
            let serde_json::Value::Object(schema) = schema else {
                unreachable!("built as an object")
            };
            Tool::new("echo", "Answers.", Arc::new(schema))
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        match self.get_tool(&request.name) {
            Some(_) => Ok(CallToolResponse::Complete(CallToolResult::success(vec![]))),
            None => Err(ErrorData::invalid_params("no such tool", None)),
        }
    }
}

/// How long each made-up tool name is.
const NAME_BYTES: usize = 16 * 1024;
/// How many distinct names are asked for, after the warm-up.
const NAMES: usize = 300;
/// What keeping every name would hold: about 4.7 MiB.
const KEPT_IF_LEAKED: usize = NAME_BYTES * NAMES;
/// The growth allowed: under half of what a leak would hold.
const ALLOWED_GROWTH: usize = KEPT_IF_LEAKED / 2;

/// The resident set, in bytes.
fn resident_bytes() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let kib: usize = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
        .expect("VmRSS is reported");
    kib * 1024
}

async fn start() -> String {
    let pairs = [
        ("TN_MCP_TOKEN", "0123456789abcdef0123456789abcdef"),
        ("TN_MCP_BIND", "127.0.0.1:0"),
        // The edge's own rate limit would stop this test long before memory could tell
        // anything; it is tested in `edge.rs`.
        ("TN_MCP_RPS", "100000"),
        ("TN_MCP_BURST", "100000"),
        // The calls here come without a handshake.
        ("TN_MCP_LEGACY_SESSIONS", "0"),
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
            || Ok(OneTool),
        )
        .await;
    });
    format!("http://{address}/mcp")
}

/// Ask for the tool called `name`, and return the status and body the edge answered with.
async fn answer(client: &reqwest::Client, url: &str, id: usize, name: &str) -> (u16, String) {
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": {} }
    });
    let response = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", "Bearer 0123456789abcdef0123456789abcdef")
        .json(&body)
        .send()
        .await
        .expect("the edge answers");
    let status = response.status().as_u16();
    (status, response.text().await.expect("a body"))
}

/// [`answer`], keeping only the status.
async fn call(client: &reqwest::Client, url: &str, id: usize, name: &str) -> u16 {
    answer(client, url, id, name).await.0
}

/// A tool name no one has asked for before, `NAME_BYTES` long.
fn fresh_name(n: usize) -> String {
    let mut name = format!("no_such_tool_{n:06}_");
    while name.len() < NAME_BYTES {
        name.push_str("abcdefghijklmnop");
    }
    name.truncate(NAME_BYTES);
    name
}

#[tokio::test]
async fn unknown_tool_names_do_not_grow_memory() {
    let url = start().await;
    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");

    // The request reaches the handler, which answers it as an unknown tool. Answered
    // anywhere earlier — refused by the edge, or by a server with no tools at all — it
    // would never touch a lookup by name, and the measurement below would mean nothing.
    let (status, body) = answer(&client, &url, 0, &fresh_name(0)).await;
    assert!(
        status == 200 && body.contains("no such tool"),
        "an unknown tool was not answered by the handler: {status} {body}"
    );

    // Warm-up: connection pools, buffers and the allocator's first arenas, so what is
    // measured after is growth, not start-up.
    let mut statuses = std::collections::BTreeSet::new();
    for n in 0..100 {
        statuses.insert(call(&client, &url, n, &fresh_name(n)).await);
    }
    let before = resident_bytes();
    for n in 100..100 + NAMES {
        statuses.insert(call(&client, &url, n, &fresh_name(n)).await);
    }
    let after = resident_bytes();
    let grew = after.saturating_sub(before);

    // Every request reached the protocol and was answered, whatever the answer was:
    // a request refused at the door would prove nothing about the service behind it.
    assert!(
        !statuses.contains(&401) && !statuses.contains(&429) && !statuses.contains(&413),
        "requests were refused before the protocol saw them: {statuses:?}"
    );
    assert!(
        grew < ALLOWED_GROWTH,
        "{NAMES} unknown tool names of {NAME_BYTES} bytes grew the server by {grew} bytes \
         (allowed {ALLOWED_GROWTH}; keeping every name would be {KEPT_IF_LEAKED}). \
         Statuses seen: {statuses:?}"
    );

    // The positive control: the same measurement, with the names actually kept, must see
    // them. Without this a resident-set reading too coarse to notice a leak would pass
    // the assertion above for ever.
    let held_from = resident_bytes();
    let held: Vec<String> = (0..NAMES).map(|n| fresh_name(1_000_000 + n)).collect();
    let holding = resident_bytes().saturating_sub(held_from);
    assert!(
        holding >= ALLOWED_GROWTH,
        "holding {} bytes of names moved the resident set by only {holding}: this \
         measurement cannot see a leak of that size",
        held.iter().map(String::len).sum::<usize>()
    );
}
