//! The MCP Apps table preview, as a client sees it (#445, ADR-0014).
//!
//! The CKAN-family servers declare the `resources` capability for one reason: to serve one
//! page that an assistant with MCP Apps draws `read_tabular_resource` results in. This file
//! is the tripwire ADR-0011 decision 6 asks for. It fails if a server that has no such tool
//! declares resources, if the capability gains `subscribe` or `listChanged`, if a second
//! resource or a template appears, if any address but the page's is served, or if the
//! metadata lands on another tool.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod common;

use std::sync::Arc;

use rmcp::ServiceError;
use rmcp::model::{ErrorCode, ProtocolVersion, ReadResourceRequestParams};
use tn_ckan_server::{MCP_APP_MIME_TYPE, PREVIEW_SENTENCE, PREVIEWED_TOOL, TABLE_PREVIEW_URI};

const REVISIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2024_11_05,
    ProtocolVersion::V_2025_03_26,
    ProtocolVersion::V_2025_06_18,
    ProtocolVersion::V_2025_11_25,
    ProtocolVersion::V_2026_07_28,
];

async fn ckan() -> tn_ckan_server::CkanMcpServer {
    tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    )
}

/// Resources are declared by the servers that have the previewed tool, by no other, and
/// with nothing inside: no `subscribe`, no `listChanged`.
#[tokio::test]
async fn resources_are_declared_bare_and_only_beside_the_previewed_tool() {
    let surfaces = common::all_surfaces().await;
    assert_eq!(surfaces.len(), 8, "all eight programs are checked");
    let mut with_preview = 0;
    for surface in surfaces {
        let has_tool = surface.tools.iter().any(|tool| tool.name == PREVIEWED_TOOL);
        let capabilities = serde_json::to_value(&surface.info.capabilities).unwrap();
        let resources = capabilities
            .get("resources")
            .filter(|value| !value.is_null());
        if has_tool {
            with_preview += 1;
            assert_eq!(
                resources,
                Some(&serde_json::json!({})),
                "{}: resources must be declared with no option",
                surface.server
            );
        } else {
            assert_eq!(
                resources, None,
                "{} has no {PREVIEWED_TOOL} and must not declare resources",
                surface.server
            );
        }
    }
    assert_eq!(
        with_preview, 5,
        "tn-opendata-mcp and the four single-portal programs"
    );
}

/// The page is named on `read_tabular_resource` under both spellings of the key, the
/// description says the user sees the rows, and no other tool carries metadata.
#[tokio::test]
async fn the_page_is_named_on_the_one_tool_it_previews() {
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let meta = tool.meta.as_ref().map(|meta| &meta.0);
            if tool.name == PREVIEWED_TOOL {
                let meta = meta.unwrap_or_else(|| panic!("{}: no _meta", surface.server));
                assert_eq!(meta["ui"]["resourceUri"], TABLE_PREVIEW_URI);
                assert_eq!(meta["ui/resourceUri"], TABLE_PREVIEW_URI);
                assert_eq!(meta.len(), 2, "{}: {meta:?}", surface.server);
                let description = tool.description.as_deref().unwrap_or_default();
                assert!(
                    description.ends_with(PREVIEW_SENTENCE),
                    "{}: the description must end by saying the rows are shown",
                    surface.server
                );
            } else {
                assert!(
                    meta.is_none(),
                    "{}: `{}` carries _meta {meta:?}",
                    surface.server,
                    tool.name
                );
            }
        }
    }
}

/// Over a real connection, at every revision: one resource, no template, the page under
/// its exact address and nothing under any other.
#[tokio::test]
async fn a_client_is_served_the_one_page_and_nothing_else() {
    for version in REVISIONS {
        let at = version.as_str();
        let client = common::connect(ckan().await, version.clone()).await;

        let listed = client.list_resources(None).await.expect("resources/list");
        assert_eq!(listed.resources.len(), 1, "at {at}");
        assert_eq!(listed.resources[0].uri, TABLE_PREVIEW_URI);
        assert_eq!(
            listed.resources[0].mime_type.as_deref(),
            Some(MCP_APP_MIME_TYPE)
        );
        assert!(listed.next_cursor.is_none());

        let templates = client
            .list_resource_templates(None)
            .await
            .expect("resources/templates/list");
        assert!(templates.resource_templates.is_empty(), "at {at}");

        let read = client
            .read_resource(ReadResourceRequestParams::new(TABLE_PREVIEW_URI))
            .await
            .expect("resources/read");
        let read = serde_json::to_value(&read).unwrap();
        let contents = read["contents"].as_array().expect("contents");
        assert_eq!(contents.len(), 1, "at {at}");
        assert_eq!(contents[0]["uri"], TABLE_PREVIEW_URI);
        assert_eq!(contents[0]["mimeType"], MCP_APP_MIME_TYPE);
        let page = contents[0]["text"].as_str().expect("text");
        assert!(page.starts_with("<!doctype html>"), "at {at}");
        assert!(page.contains("globalThis.ExtApps="), "the SDK is inlined");
        assert!(
            !page.contains("/*__EXT_APPS_BUNDLE__*/"),
            "the marker is gone"
        );

        for other in [
            "ui://tn-gov-data/other.html",
            "ui://tn-gov-data/table-preview.html?portal=data-gov-tn",
            "file:///etc/passwd",
            "https://catalog.data.gov.tn/",
        ] {
            match client
                .read_resource(ReadResourceRequestParams::new(other))
                .await
            {
                // `-32002` before the 2026-07-28 revision, `-32602` from it (SEP-2164).
                Err(ServiceError::McpError(error)) => {
                    assert!(
                        error.code == ErrorCode::RESOURCE_NOT_FOUND
                            || error.code == ErrorCode::INVALID_PARAMS,
                        "{other} at {at}: {error:?}"
                    );
                    // The error names the address that was asked for (#513).
                    assert_eq!(
                        error.data.as_ref().and_then(|data| data.get("uri")),
                        Some(&serde_json::Value::from(other)),
                        "{other} at {at}: {error:?}"
                    );
                }
                answer => panic!("{other} at {at} was answered: {answer:?}"),
            }
        }
        let _ = client.cancel().await;
    }
}

/// A server without the previewed tool still refuses every resource method.
#[tokio::test]
async fn the_other_servers_refuse_resource_methods() {
    for version in REVISIONS {
        let client = common::connect(
            tn_ins_client::InsMcpServer::new().expect("INS server"),
            version.clone(),
        )
        .await;
        for outcome in [
            client.list_resources(None).await.map(|_| ()),
            client
                .read_resource(ReadResourceRequestParams::new(TABLE_PREVIEW_URI))
                .await
                .map(|_| ()),
        ] {
            match outcome {
                Err(ServiceError::McpError(error)) => {
                    assert_eq!(error.code, ErrorCode::METHOD_NOT_FOUND);
                }
                other => panic!("tn-ins-mcp at {}: {other:?}", version.as_str()),
            }
        }
        let _ = client.cancel().await;
    }
}
