//! Does a tool call actually reach the counters?
//!
//! # Why this is worth its own suite
//!
//! `#[tool_handler]` generates `call_tool` *only* when the impl does not
//! already define one. That is a silent contract: if a refactor moved the
//! hand-written `call_tool` out of the `impl ServerHandler` block, the macro
//! would quietly generate its own, every call would still succeed, and every
//! metric would stay at zero forever. Nothing would fail to compile, and no
//! other test would notice.
//!
//! Unit tests on the outcome classifier cannot catch a dispatch that is never
//! reached, so these drive a **real MCP client against a real server** over a
//! `tokio::io::duplex` pipe: initialize handshake, JSON-RPC framing,
//! `tools/call`, the lot. The only thing that is not real is the socket.
//!
//! # Still no network
//!
//! `PortalRegistry::connect(&[])` is a supported state — the server must serve
//! when every portal is down — so `list_portals` answers with nothing to
//! connect to.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServiceError};
use tn_ckan_server::{CkanMcpServer, PortalRegistry};
use tn_observability::Metrics;

/// A live client talking to a live server across an in-memory pipe.
///
/// The metrics registry is handed in rather than read back out, because
/// `serve` consumes the server value.
async fn connect(metrics: Arc<Metrics>) -> RunningService<RoleClient, ()> {
    let (server_io, client_io) = tokio::io::duplex(16 * 1024);

    let server = CkanMcpServer::with_metrics(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::connect(&[]).await),
        metrics,
    );
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });

    ().serve(client_io).await.expect("client handshake")
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    arguments: serde_json::Map<String, serde_json::Value>,
) -> Result<CallToolResult, ServiceError> {
    client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
        .await
}

/// One tool's counters, or a failure naming the tool that has none.
fn stats(metrics: &Metrics, tool: &str) -> tn_observability::ToolStats {
    metrics
        .snapshot()
        .tools
        .get(tool)
        .cloned()
        .unwrap_or_else(|| panic!("nothing was recorded for `{tool}`"))
}

#[tokio::test]
async fn a_successful_call_is_counted_and_timed() {
    let metrics = Arc::new(Metrics::new());
    assert!(
        metrics.snapshot().tools.is_empty(),
        "a fresh registry has recorded nothing"
    );

    let client = connect(Arc::clone(&metrics)).await;
    let result = call(&client, "list_portals", serde_json::Map::new())
        .await
        .expect("list_portals answers with no portals configured");
    assert_ne!(result.is_error, Some(true));

    let snapshot = metrics.snapshot();
    let stats = snapshot.tools.get("list_portals").expect(
        "the hand-written call_tool ran; if this is None, #[tool_handler] generated its own \
         and every metric in this family is silently dead",
    );
    assert_eq!(stats.ok, 1);
    assert_eq!(stats.tool_errors, 0);
    assert_eq!(stats.protocol_errors, 0);
    assert_eq!(
        stats.latency_buckets_ms.values().sum::<u64>(),
        1,
        "the call landed in exactly one latency bucket"
    );

    client.cancel().await.ok();
}

#[tokio::test]
async fn repeated_calls_accumulate_rather_than_replace() {
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    for _ in 0..5 {
        call(&client, "list_portals", serde_json::Map::new())
            .await
            .expect("dispatches");
    }

    let recorded = stats(&metrics, "list_portals");
    assert_eq!(recorded.ok, 5);
    assert_eq!(recorded.calls(), 5);

    client.cancel().await.ok();
}

#[tokio::test]
async fn an_unknown_tool_is_a_protocol_error_folded_into_one_bucket() {
    // Two properties at once. The outcome lands on the protocol side, because
    // the model never sees an `Err`. And the name does not become a map key —
    // otherwise a caller looping over random names grows the map without bound
    // in a process that runs for days.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    for tool in ["no_such_tool", "also_missing", "../../etc/passwd"] {
        let outcome = client.call_tool(CallToolRequestParams::new(tool)).await;
        assert!(outcome.is_err(), "{tool} should not dispatch");
    }

    let snapshot = metrics.snapshot();
    assert_eq!(snapshot.tools.len(), 1, "one bucket, not three");
    let stats = snapshot
        .tools
        .get("<unknown>")
        .expect("unrecognised names are folded together");
    assert_eq!(stats.protocol_errors, 3);
    assert_eq!(stats.ok, 0);

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_tool_error_is_counted_separately_from_a_protocol_error() {
    // With no portals configured, `get_dataset_metadata` answers the model with
    // an error it can read rather than failing the protocol. Counting the two
    // together would hide a broken client behind ordinary portal flakiness —
    // which, for this corpus, is most days.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    let mut arguments = serde_json::Map::new();
    arguments.insert("portal".into(), "datagovtn".into());
    arguments.insert("dataset".into(), "anything".into());

    let result = call(&client, "get_dataset_metadata", arguments)
        .await
        .expect("an unreachable portal is a tool error, not a protocol error");
    assert_eq!(result.is_error, Some(true));

    let recorded = stats(&metrics, "get_dataset_metadata");
    assert_eq!(recorded.tool_errors, 1);
    assert_eq!(recorded.protocol_errors, 0);
    assert_eq!(recorded.ok, 0);

    client.cancel().await.ok();
}

#[tokio::test]
async fn malformed_arguments_do_not_count_as_a_portal_failure() {
    // Argument validation failing is *this client's* bug. Filing it under the
    // same counter as an unreachable ministry would make the portal look
    // unreliable for someone else's mistake.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    let mut arguments = serde_json::Map::new();
    arguments.insert("portal".into(), serde_json::Value::from(42));

    let _ = call(&client, "get_dataset_metadata", arguments).await;

    let recorded = stats(&metrics, "get_dataset_metadata");
    assert_eq!(recorded.ok, 0, "a malformed call never reached the portal");
    assert_eq!(
        recorded.calls(),
        1,
        "and it was still counted; a dropped sample is worse than a wrong one"
    );

    client.cancel().await.ok();
}

#[tokio::test]
async fn separate_registries_do_not_leak_into_each_other() {
    // Two servers in one process must not share counters by accident; a
    // bundled deployment would otherwise report one portal's traffic as
    // another's.
    let first = Arc::new(Metrics::new());
    let second = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&first)).await;

    call(&client, "list_portals", serde_json::Map::new())
        .await
        .expect("dispatches");

    assert_eq!(stats(&first, "list_portals").ok, 1);
    assert!(second.snapshot().tools.is_empty());

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_shared_registry_aggregates_across_servers() {
    // The opposite, which remote mode will need: one process serving several
    // portals should report one set of numbers.
    let shared = Arc::new(Metrics::new());
    let first = connect(Arc::clone(&shared)).await;
    let second = connect(Arc::clone(&shared)).await;

    for client in [&first, &second] {
        call(client, "list_portals", serde_json::Map::new())
            .await
            .expect("dispatches");
    }

    assert_eq!(stats(&shared, "list_portals").ok, 2);

    first.cancel().await.ok();
    second.cancel().await.ok();
}
