//! Graceful shutdown with a request in flight (#299), over a real socket.
//!
//! `serve_until` takes the shutdown trigger as a future, so a test can stop the server
//! without sending the test process a signal. Two things are asserted: a request being
//! served when shutdown starts is allowed to finish inside the drain window, and a request
//! that outlasts the window does not hold the process: the drain timeout is honoured.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use tn_mcp_remote::{PortalReporter, RemoteConfig, RemoteError, serve_until};
use tn_observability::Metrics;
use tokio::net::TcpListener;
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A tool that says that it `began`, and works for `work` before it answers.
#[derive(Debug, Clone)]
struct Works {
    work: Duration,
    began: Arc<Notify>,
}

impl ServerHandler for Works {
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
        self.began.notify_one();
        tokio::time::sleep(self.work).await;
        Ok(CallToolResponse::Complete(CallToolResult::success(vec![])))
    }
}

/// A server whose drain window is `drain`, stopped by the returned sender, and what is notified
/// when its tool begins. A test that stops the server during a call waits for that: how long a
/// call takes to arrive is the machine's affair.
async fn start(
    work: Duration,
    drain: Duration,
) -> (
    String,
    oneshot::Sender<()>,
    JoinHandle<Result<(), RemoteError>>,
    Arc<Notify>,
) {
    let began = Arc::new(Notify::new());
    let tool = Works {
        work,
        began: Arc::clone(&began),
    };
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
    config.drain_timeout = drain;
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("addr");
    let (stop, stopped) = oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        serve_until(
            listener,
            "tn-opendata-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::none(),
            move || Ok(tool.clone()),
            async move {
                let _ = stopped.await;
            },
        )
        .await
    });
    (address.to_string(), stop, handle, began)
}

/// Wait until the tool has begun.
async fn in_flight(began: &Notify) {
    tokio::time::timeout(Duration::from_secs(30), began.notified())
        .await
        .expect("the call reached the tool");
}

fn call(host: &str) -> tokio::task::JoinHandle<Result<(u16, String), reqwest::Error>> {
    let url = format!("http://{host}/mcp");
    tokio::spawn(async move {
        let client = reqwest::Client::builder().no_proxy().build()?;
        let body = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "slow", "arguments": {} }
        });
        let response = client
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .header("Authorization", format!("Bearer {TOKEN}"))
            .json(&body)
            .send()
            .await?;
        let status = response.status().as_u16();
        Ok((status, response.text().await?))
    })
}

#[tokio::test]
async fn a_request_in_flight_finishes_during_the_drain() {
    let (host, stop, server, tool) =
        start(Duration::from_millis(800), Duration::from_secs(10)).await;
    let request = call(&host);
    in_flight(&tool).await;

    let began = Instant::now();
    stop.send(()).expect("server still running");

    let (status, body) = request.await.expect("task").expect("answered");
    assert_eq!(status, 200, "{body}");
    assert!(
        body.contains("\"result\""),
        "the in-flight call was cut off by shutdown: {body}"
    );
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("the server stopped once its last request finished")
        .expect("task")
        .expect("served");
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "the drain waited for its whole window although nothing was left: {:?}",
        began.elapsed()
    );
}

#[tokio::test]
async fn the_drain_timeout_is_honoured_when_a_request_does_not_finish() {
    // The call needs 30 s; the window is one second.
    let (host, stop, server, tool) = start(Duration::from_secs(30), Duration::from_secs(1)).await;
    let request = call(&host);
    in_flight(&tool).await;

    let began = Instant::now();
    stop.send(()).expect("server still running");
    tokio::time::timeout(Duration::from_secs(10), server)
        .await
        .expect("the drain timeout must end the wait")
        .expect("task")
        .expect("served");
    let waited = began.elapsed();
    assert!(
        waited >= Duration::from_millis(900),
        "returned after {waited:?}, before the one-second window"
    );
    assert!(
        waited < Duration::from_secs(5),
        "returned after {waited:?}, the 30 s request held the shutdown"
    );
    request.abort();
}

#[tokio::test]
async fn a_new_connection_after_shutdown_is_not_served() {
    let (host, stop, server, _) = start(Duration::from_millis(10), Duration::from_secs(1)).await;
    stop.send(()).expect("server still running");
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("stopped")
        .expect("task")
        .expect("served");
    let answered = call(&host).await.expect("task");
    assert!(
        answered.is_err(),
        "a stopped server answered a new request: {answered:?}"
    );
}
