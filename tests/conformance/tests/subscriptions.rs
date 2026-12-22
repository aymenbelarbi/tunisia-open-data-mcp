//! `subscriptions/listen` is acknowledged with nothing and closed at once (#532, ADR-0020).
//!
//! The specification, revision `2026-07-28`: a server that takes the request sends
//! `notifications/subscriptions/acknowledged` first, leaves out the notification types it
//! does not support, and may end the subscription itself with a final result, which tells
//! the client not to reconnect. These servers announce no change, so the acknowledged
//! filter is empty and the subscription ends straight away. Earlier revisions have no such
//! method.
//!
//! The eight programs are built as their `main` functions build them and asked over an
//! in-memory pipe that carries the stdio framing, with no portal reachable.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::every_program;
use rmcp::ServiceError;
use rmcp::model::{ErrorCode, ProtocolVersion, SubscriptionFilter};
use rmcp::service::SubscriptionEnd;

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
        assert!(
            matches!(subscription.end(), Some(SubscriptionEnd::Graceful(_))),
            "{name}: the subscription did not end with a final result: {:?}",
            subscription.end()
        );
        // The connection is still good: the end of a subscription is not the end of the
        // session.
        let listed = client.list_tools(None).await.expect("tools/list");
        assert!(!listed.tools.is_empty(), "{name}: no tools");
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
