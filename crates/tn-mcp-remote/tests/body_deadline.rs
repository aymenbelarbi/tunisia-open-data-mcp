//! The total deadline on a request body (#297), over a real socket.
//!
//! The idle limit cuts off a body that stops; these tests are about one that does not
//! stop but trickles, and about the work that follows a body that arrived in time.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// How long the `slow` tool works: longer than the body deadline of these tests.
const WORK: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone)]
struct SlowTool;

impl ServerHandler for SlowTool {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        (name == "slow").then(|| {
            let schema = serde_json::json!({"type": "object", "properties": {}});
            let serde_json::Value::Object(schema) = schema else {
                unreachable!("built as an object")
            };
            Tool::new("slow", "Works for a while.", Arc::new(schema))
        })
    }

    async fn call_tool(
        &self,
        _request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        tokio::time::sleep(WORK).await;
        Ok(CallToolResponse::Complete(CallToolResult::success(vec![])))
    }
}

/// A server whose idle limit is 300 ms and whose body deadline is 600 ms.
async fn start() -> String {
    let pairs = [
        ("TN_MCP_TOKEN", TOKEN),
        ("TN_MCP_BIND", "127.0.0.1:0"),
        // The calls here come without a handshake; `sessions.rs` covers those in a session.
        ("TN_MCP_LEGACY_SESSIONS", "0"),
    ];
    let mut config = RemoteConfig::resolve(|key| {
        pairs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| (*v).to_owned())
    })
    .expect("valid configuration");
    config.slow_client_timeout = Duration::from_millis(300);
    config.body_timeout = Duration::from_millis(600);
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::none(),
            || Ok(SlowTool),
        )
        .await;
    });
    address.to_string()
}

fn head(host: &str, length: usize) -> String {
    format!(
        "POST /mcp HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Accept: application/json, text/event-stream\r\n\
         Content-Type: application/json\r\nContent-Length: {length}\r\n\r\n"
    )
}

/// A client that sends a declared 1000 bytes one byte every 100 ms, always inside the idle
/// limit, must be let go at the total deadline, not when the body is done (100 s).
#[tokio::test]
async fn a_body_that_trickles_is_cut_off_at_the_total_deadline() {
    let host = start().await;
    let mut socket = TcpStream::connect(&host).await.expect("connect");
    socket
        .write_all(head(&host, 1000).as_bytes())
        .await
        .expect("head");

    let started = std::time::Instant::now();
    let mut buffer = [0_u8; 4096];
    let closed = loop {
        match tokio::time::timeout(Duration::from_millis(100), socket.read(&mut buffer)).await {
            Ok(Ok(0) | Err(_)) => break true,
            Ok(Ok(_)) => {}
            Err(_) => {
                // Still open: send one more byte, well inside the idle limit.
                if socket.write_all(b" ").await.is_err() {
                    break true;
                }
            }
        }
        if started.elapsed() > Duration::from_secs(5) {
            break false;
        }
    };
    assert!(closed, "a trickling body held its connection for 5 s");
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "closed after {:?}, expected near the 600 ms deadline",
        started.elapsed()
    );
}

/// A body that arrives at once, then a tool call that runs for twice the body deadline:
/// the deadline covers the arrival of the body, not the work.
#[tokio::test]
async fn a_tool_call_longer_than_the_body_deadline_is_not_interrupted() {
    let host = start().await;
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "slow", "arguments": {} }
    })
    .to_string();
    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");
    let response = client
        .post(format!("http://{host}/mcp"))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", format!("Bearer {TOKEN}"))
        .body(body)
        .send()
        .await
        .expect("answered");
    assert_eq!(response.status(), 200);
    let text = response.text().await.expect("body");
    assert!(text.contains("\"result\""), "{text}");
}

/// A small body sent slowly but inside both limits is served.
#[tokio::test]
async fn a_slow_but_progressing_small_body_is_served() {
    let host = start().await;
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "slow", "arguments": {} }
    })
    .to_string();
    let mut socket = TcpStream::connect(&host).await.expect("connect");
    socket
        .write_all(head(&host, body.len()).as_bytes())
        .await
        .expect("head");
    let (first, second) = body.as_bytes().split_at(body.len() / 2);
    socket.write_all(first).await.expect("first half");
    tokio::time::sleep(Duration::from_millis(150)).await;
    socket.write_all(second).await.expect("second half");
    let mut answer = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        let mut buffer = [0_u8; 4096];
        while !String::from_utf8_lossy(&answer).contains("\"result\"") {
            match socket.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(n) => answer.extend_from_slice(buffer.get(..n).unwrap_or_default()),
            }
        }
    })
    .await
    .expect("answered in time");
    let text = String::from_utf8_lossy(&answer);
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    assert!(text.contains("\"result\""), "{text}");
}
