//! Admission control: calls beyond the in-flight cap, or one portal's share of it, are
//! refused at once and never reach a portal (#161).
//!
//! A purpose-built server, as in `instrumentation.rs`: a real client and a real
//! `tools/call` over a duplex pipe, a tool that stands in for a portal that never answers
//! (it counts its starts), and admission limits of the test's own.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServerHandler, tool, tool_router};
use tn_mcp_common::admission::{Admission, Limits};
use tn_observability::{AdmissionGauges, Metrics};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct Args {
    /// Which portal: read by dispatch from the arguments, not by the tool.
    #[serde(default)]
    #[allow(dead_code)]
    portal: Option<String>,
}

#[derive(Clone)]
struct Busy {
    metrics: Arc<Metrics>,
    /// Requests that reached the "portal": a call that was refused must not add to it.
    reached: Arc<AtomicUsize>,
    admission: Arc<Admission>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl Busy {
    /// A portal that does not answer for a few seconds.
    #[tool(name = "never_answers", description = "Waits.")]
    async fn never_answers(&self, Parameters(_): Parameters<Args>) -> Json<String> {
        self.reached.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(4)).await;
        Json("late".to_owned())
    }

    /// A portal that answers.
    #[tool(name = "answers", description = "Answers.")]
    async fn answers(&self, Parameters(_): Parameters<Args>) -> Json<String> {
        self.reached.fetch_add(1, Ordering::SeqCst);
        Json("ok".to_owned())
    }
}

impl ServerHandler for Busy {
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        tn_mcp_common::dispatch_admitted(
            "tn-busy",
            &self.metrics,
            &self.tool_router,
            call,
            tn_mcp_common::Pacing::default(),
            &self.admission,
        )
        .await
    }
}

async fn connect(
    limits: Limits,
) -> (
    RunningService<RoleClient, ()>,
    Arc<Metrics>,
    Arc<AtomicUsize>,
) {
    // Leaked: one controller per test, and a gauge set of its own.
    let gauges: &'static AdmissionGauges = Box::leak(Box::new(AdmissionGauges::new()));
    let metrics = Arc::new(Metrics::new());
    let reached = Arc::new(AtomicUsize::new(0));
    let server = Busy {
        metrics: Arc::clone(&metrics),
        reached: Arc::clone(&reached),
        admission: Arc::new(Admission::new(limits, gauges)),
        tool_router: Busy::tool_router(),
    };
    let (server_io, client_io) = tokio::io::duplex(16 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    (
        ().serve(client_io).await.expect("client handshake"),
        metrics,
        reached,
    )
}

fn ask(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    portal: &str,
) -> tokio::task::JoinHandle<CallToolResult> {
    let peer = client.peer().clone();
    let arguments = serde_json::json!({ "portal": portal });
    let serde_json::Value::Object(arguments) = arguments else {
        unreachable!("an object")
    };
    tokio::spawn(async move {
        peer.call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
            .await
            .expect("a refusal is a tool error, so it arrives as Ok")
    })
}

fn refusal(result: &CallToolResult) -> (String, bool) {
    assert_eq!(result.is_error, Some(true), "{result:?}");
    let payload = tn_mcp_common::failure_payload(result).expect("structured");
    (
        payload["message"].as_str().unwrap_or_default().to_owned(),
        payload["retryable"].as_bool().unwrap_or(false),
    )
}

/// Two calls hold the whole cap; a third is refused fast, says why, is marked retryable,
/// and the fake portal never saw it.
#[tokio::test]
async fn calls_beyond_the_in_flight_cap_are_refused_at_once_and_never_reach_the_portal() {
    let (client, metrics, reached) = connect(Limits {
        max_in_flight: 2,
        per_portal: 2,
        max_files_held: 1,
    })
    .await;
    let first = ask(&client, "never_answers", "a");
    let second = ask(&client, "never_answers", "b");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(reached.load(Ordering::SeqCst), 2);

    let started = Instant::now();
    let third = ask(&client, "answers", "c").await.expect("joined");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "refused after {:?}",
        started.elapsed()
    );
    let (message, retryable) = refusal(&third);
    assert!(retryable, "{message}");
    assert!(message.contains("TN_MCP_MAX_IN_FLIGHT"), "{message}");
    assert_eq!(
        reached.load(Ordering::SeqCst),
        2,
        "the refused call reached the portal"
    );
    assert_eq!(metrics.snapshot().tools["answers"].tool_errors, 1);

    first.abort();
    second.abort();
    client.cancel().await.ok();
}

/// A portal that never answers uses its share and no more: the others are still served.
#[tokio::test]
async fn a_portal_that_never_answers_cannot_use_the_whole_cap() {
    let (client, _metrics, _reached) = connect(Limits {
        max_in_flight: 4,
        per_portal: 2,
        max_files_held: 1,
    })
    .await;
    let stuck = [
        ask(&client, "never_answers", "slow"),
        ask(&client, "never_answers", "slow"),
    ];
    tokio::time::sleep(Duration::from_millis(300)).await;

    let over_share = ask(&client, "answers", "slow").await.expect("joined");
    let (message, retryable) = refusal(&over_share);
    assert!(retryable && message.contains("PER_PORTAL"), "{message}");

    let other = ask(&client, "answers", "healthy").await.expect("joined");
    assert_ne!(
        other.is_error,
        Some(true),
        "another portal is served: {other:?}"
    );

    for call in stuck {
        call.abort();
    }
    client.cancel().await.ok();
}
