//! A paging cursor the server never issued is refused with `-32602` (#529).
//!
//! Every list is one page and no cursor is ever issued, so any cursor a client sends is
//! invalid. The specification: "Invalid cursors SHOULD result in an error with code -32602
//! (Invalid params)."
//!
//! The eight programs are built as their `main` functions build them and asked over an
//! in-memory pipe that carries the stdio framing, with no portal reachable.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use common::{Client, every_program};
use rmcp::ServiceError;
use rmcp::model::{ErrorCode, PaginatedRequestParams, ProtocolVersion};

const REVISIONS: [ProtocolVersion; 2] =
    [ProtocolVersion::V_2025_11_25, ProtocolVersion::V_2026_07_28];

fn cursor() -> Option<PaginatedRequestParams> {
    Some(PaginatedRequestParams::default().with_cursor(Some("never-issued".to_owned())))
}

fn refused<T: std::fmt::Debug>(answer: Result<T, ServiceError>, what: &str) {
    match answer {
        Err(ServiceError::McpError(error)) => {
            assert_eq!(error.code, ErrorCode::INVALID_PARAMS, "{what}: {error:?}");
        }
        other => panic!("{what}: expected -32602, got {other:?}"),
    }
}

fn declares_resources(client: &Client) -> bool {
    client
        .peer_info()
        .expect("the server told us about itself")
        .capabilities
        .resources
        .is_some()
}

#[tokio::test]
async fn tools_list_refuses_a_cursor_on_every_program() {
    for version in &REVISIONS {
        for (name, client) in every_program(version).await {
            let what = format!("{name} at {version}: tools/list with a cursor");
            refused(client.list_tools(cursor()).await, &what);
            let listed = client.list_tools(None).await.expect("tools/list");
            assert!(!listed.tools.is_empty(), "{name}: no tools");
            assert!(listed.next_cursor.is_none(), "{name}: a cursor was issued");
        }
    }
}

#[tokio::test]
async fn resources_list_refuses_a_cursor_where_resources_are_declared() {
    for version in &REVISIONS {
        let mut with_resources = 0;
        for (name, client) in every_program(version).await {
            if !declares_resources(&client) {
                continue;
            }
            with_resources += 1;
            let what = format!("{name} at {version}: resources/list with a cursor");
            refused(client.list_resources(cursor()).await, &what);
            let listed = client.list_resources(None).await.expect("resources/list");
            assert!(!listed.resources.is_empty(), "{name}: no resources");
            assert!(listed.next_cursor.is_none(), "{name}: a cursor was issued");
        }
        assert_eq!(with_resources, 5, "the five CKAN programs");
    }
}

#[tokio::test]
async fn resources_templates_list_refuses_a_cursor_where_resources_are_declared() {
    for version in &REVISIONS {
        let mut with_resources = 0;
        for (name, client) in every_program(version).await {
            if !declares_resources(&client) {
                continue;
            }
            with_resources += 1;
            let what = format!("{name} at {version}: resources/templates/list with a cursor");
            refused(client.list_resource_templates(cursor()).await, &what);
            let listed = client
                .list_resource_templates(None)
                .await
                .expect("resources/templates/list");
            assert!(listed.resource_templates.is_empty(), "{name}: a template");
            assert!(listed.next_cursor.is_none(), "{name}: a cursor was issued");
        }
        assert_eq!(with_resources, 5, "the five CKAN programs");
    }
}
