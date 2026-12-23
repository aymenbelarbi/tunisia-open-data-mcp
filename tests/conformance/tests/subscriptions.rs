//! `subscriptions/listen` is acknowledged with nothing and ended at once (#532, #541,
//! ADR-0020).
//!
//! The specification, revision `2026-07-28`: a server that takes the request sends
//! `notifications/subscriptions/acknowledged` first, leaves out the notification types it
//! does not support, and may end the subscription itself. It then sends
//! `notifications/cancelled` for the request and a final result, which tells the client not
//! to reconnect. These servers announce no change, so the acknowledged filter is empty and
//! the subscription ends straight away. Earlier revisions have no such method.
//!
//! The eight programs are built as their `main` functions build them and asked over an
//! in-memory pipe that carries the stdio framing, with no portal reachable.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::time::Duration;

use common::{Wire, every_program, every_program_on_the_wire};
use rmcp::model::{ErrorCode, ProtocolVersion, SubscriptionFilter};
use rmcp::service::{SubscriptionContext, SubscriptionEnd};
use rmcp::{ServerHandler, ServiceError};
use serde_json::json;

/// Everything a client can ask to hear about.
fn everything() -> SubscriptionFilter {
    SubscriptionFilter::builder()
        .tools_list_changed()
        .prompts_list_changed()
        .resources_list_changed()
        .resource_subscription("tn-gov-data://about")
        .build()
}

#[tokio::test]
async fn a_subscription_is_acknowledged_with_nothing_and_ends_at_once() {
    let version = ProtocolVersion::V_2026_07_28;
    for (name, client) in every_program(&version).await {
        let mut subscription = client
            .listen(everything())
            .await
            .unwrap_or_else(|error| panic!("{name}: subscriptions/listen refused: {error:?}"));
        assert_eq!(
            subscription.acknowledged(),
            &SubscriptionFilter::default(),
            "{name}: something was acknowledged that the server never sends"
        );
        let next = tokio::time::timeout(Duration::from_secs(10), subscription.next())
            .await
            .unwrap_or_else(|_| panic!("{name}: the subscription was left open"));
        assert!(
            matches!(next, Ok(None)),
            "{name}: expected the end of the subscription, got {next:?}"
        );
        // The SDK's client ends the subscription at the first word of the server's: the
        // cancellation. The final result that follows is read on the wire below.
        assert!(
            matches!(subscription.end(), Some(SubscriptionEnd::Cancelled)),
            "{name}: the server did not say it ended the subscription: {:?}",
            subscription.end()
        );
        // The connection is still good: the end of a subscription is not the end of the
        // session.
        let listed = client.list_tools(None).await.expect("tools/list");
        assert!(!listed.tools.is_empty(), "{name}: no tools");
    }
}

/// The three messages of a subscription, in the order the revision gives them: the
/// acknowledgment, the cancellation, the final result. Each carries the subscription's id.
#[tokio::test]
async fn the_server_acknowledges_then_cancels_then_answers() {
    const ID: &str = "io.modelcontextprotocol/subscriptionId";
    let version = ProtocolVersion::V_2026_07_28;
    for (name, mut wire) in every_program_on_the_wire().await {
        let filter = json!({"notifications": {
            "toolsListChanged": true, "promptsListChanged": true, "resourcesListChanged": true,
            "resourceSubscriptions": ["ui://tn-gov-data/table-preview.html"],
        }});
        let id = wire.request(&version, "subscriptions/listen", filter).await;

        let acknowledged = wire.next().await;
        assert_eq!(
            acknowledged["method"], "notifications/subscriptions/acknowledged",
            "{name}: {acknowledged}"
        );
        assert_eq!(acknowledged["params"]["notifications"], json!({}), "{name}");
        assert_eq!(acknowledged["params"]["_meta"][ID], id, "{name}");

        let cancelled = wire.next().await;
        assert_eq!(
            cancelled,
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {
                "requestId": id,
                "reason": "The server has no notifications to send on this subscription.",
                "_meta": {ID: id},
            }}),
            "{name}"
        );

        let last = wire.next().await;
        assert_eq!(last["id"], id, "{name}: {last}");
        assert_eq!(last["result"]["resultType"], "complete", "{name}: {last}");
        assert_eq!(last["result"]["_meta"][ID], id, "{name}: {last}");

        // Nothing more was written: the next message answers the next request.
        let next = wire.request(&version, "tools/list", json!({})).await;
        assert_eq!(wire.next().await["id"], next, "{name}");
    }
}

/// A server that ends a subscription as the programs do, but only once the client has
/// cancelled it.
struct EndsLate;

impl ServerHandler for EndsLate {
    fn accepted_subscription_filter(&self, _: &SubscriptionFilter) -> Option<SubscriptionFilter> {
        Some(SubscriptionFilter::default())
    }

    async fn listen(&self, context: SubscriptionContext) -> Result<(), rmcp::ErrorData> {
        context.cancelled().await;
        tn_mcp_common::announce_end(&context).await;
        Ok(())
    }
}

/// #547: a server "MUST NOT send any further messages" for a request the client cancelled:
/// neither its own cancellation nor the final result.
#[tokio::test]
async fn nothing_more_is_sent_on_a_subscription_the_client_cancelled() {
    let version = ProtocolVersion::V_2026_07_28;
    let mut wire = Wire::to(EndsLate);
    let filter = json!({"notifications": {"toolsListChanged": true}});
    let id = wire.request(&version, "subscriptions/listen", filter).await;
    let acknowledged = wire.next().await;
    assert_eq!(
        acknowledged["method"],
        "notifications/subscriptions/acknowledged"
    );
    wire.send(&json!({
        "jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": id, "reason": "changed my mind"},
    }))
    .await;
    // Whatever the server still had to say would come before the answers to these.
    for _ in 0..3 {
        let next = wire.request(&version, "tools/list", json!({})).await;
        let message = wire.next().await;
        assert_eq!(message["id"], next, "{message}");
    }
}

#[tokio::test]
async fn an_earlier_revision_has_no_such_method() {
    let version = ProtocolVersion::V_2025_11_25;
    for (name, client) in every_program(&version).await {
        match client.listen(everything()).await {
            Err(ServiceError::McpError(error)) => {
                assert_eq!(error.code, ErrorCode::METHOD_NOT_FOUND, "{name}: {error:?}")
            }
            other => panic!("{name}: expected method not found, got {other:?}"),
        }
    }
}
