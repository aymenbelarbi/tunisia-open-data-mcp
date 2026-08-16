//! Every server, driven as an old client would drive it.
//!
//! # The claim this exists to check
//!
//! "Works with any MCP client" was, until this file, a hope. The suite next
//! door — `client_portability.rs` — reads what a server *advertises*, which is
//! the right check for schema shape and the wrong one for everything a client
//! does at runtime. This drives a real client through a real handshake and a
//! real `tools/call`, over an in-memory pipe, at three protocol revisions.
//!
//! # The three revisions, and why each is here
//!
//! | Version | Why it is in the list |
//! |---|---|
//! | `2024-11-05` | The first revision. No `structuredContent`, no `outputSchema` — a client here sees only `content`. |
//! | `2025-06-18` | Where structured output arrives, and where most deployed clients are. |
//! | `2026-07-28` | What these servers *prefer*, pinned by `ServerIdentity`. |
//!
//! The pin to `2026-07-28` is the interesting one. It is a preference, not a
//! floor: `ServerIdentity`'s own documentation says older clients still
//! negotiate, and nothing checked that. If a future change narrowed
//! `supported_protocol_versions` to the pinned revision — a one-line, entirely
//! plausible change — every client older than 2026 would stop connecting, and
//! the only symptom would be in the field.
//!
//! # No network, and no `structuredContent`
//!
//! Servers are built with nothing to connect to, which is a supported state
//! rather than a compromise: `PortalRegistry::connect(&[])` must serve when
//! every portal is down. And the assertions read `content[0].text` and never
//! `structuredContent`, because that is precisely what a 2024-11-05 client can
//! see — reading the structured field would test the modern path twice and the
//! old path never.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, ClientCapabilities, ClientInfo, Implementation, ProtocolVersion,
};
use rmcp::service::{RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServerHandler};

/// The revisions a client might arrive speaking. See the module note.
const REVISIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2024_11_05,
    ProtocolVersion::V_2025_06_18,
    ProtocolVersion::V_2026_07_28,
];

/// A client that asks for exactly one revision.
fn client_asking_for(version: ProtocolVersion) -> ClientInfo {
    // `ClientInfo` is `#[non_exhaustive]`, so it is built by mutation rather
    // than by a struct literal — the same reason `serve.rs` builds
    // `StreamableHttpServerConfig` that way. A field added by a future rmcp
    // keeps its own default here instead of failing to compile.
    let mut info = ClientInfo::new(
        ClientCapabilities::default(),
        Implementation::new("conformance-client-simulation", "0"),
    );
    info.protocol_version = version;
    info
}

/// Connect a pinned client to `server` over an in-memory pipe.
async fn connect<S>(server: S, version: ProtocolVersion) -> RunningService<RoleClient, ClientInfo>
where
    S: ServerHandler + Send + 'static,
{
    let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });

    client_asking_for(version)
        .serve(client_io)
        .await
        .expect("the handshake completes")
}

/// One CKAN server with no portals, which is the offline-supported state.
async fn ckan() -> tn_ckan_server::CkanMcpServer {
    tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    )
}

/// Every server answers a client three protocol revisions older than its pin.
#[tokio::test]
async fn every_server_negotiates_down_to_the_first_revision() {
    for version in REVISIONS {
        for (name, negotiated) in negotiations(version.clone()).await {
            assert_eq!(
                negotiated.as_str(),
                version.as_str(),
                "{name} would not meet a client asking for {}; it answered {}. \
                 The `2026-07-28` pin in `ServerIdentity` is a preference, not a floor — \
                 narrowing `supported_protocol_versions` to it disconnects every client \
                 older than 2026, and the only symptom is in the field.",
                version.as_str(),
                negotiated.as_str()
            );
        }
    }
}

/// The negotiated version each server reports, for one client revision.
async fn negotiations(version: ProtocolVersion) -> Vec<(&'static str, ProtocolVersion)> {
    let mut out = Vec::new();

    let client = connect(ckan().await, version.clone()).await;
    out.push(("tn-opendata-mcp", peer_version(&client)));
    let _ = client.cancel().await;

    let client = connect(
        tn_ins_client::InsMcpServer::new().expect("INS server"),
        version.clone(),
    )
    .await;
    out.push(("tn-ins-mcp", peer_version(&client)));
    let _ = client.cancel().await;

    let client = connect(
        tn_html_crawl::EnvironnementMcpServer::new().expect("environment server"),
        version.clone(),
    )
    .await;
    out.push(("tn-environnement-mcp", peer_version(&client)));
    let _ = client.cancel().await;

    let client = connect(
        tn_html_crawl::InterieurMcpServer::new().expect("interior server"),
        version,
    )
    .await;
    out.push(("tn-interieur-mcp", peer_version(&client)));
    let _ = client.cancel().await;

    out
}

fn peer_version(client: &RunningService<RoleClient, ClientInfo>) -> ProtocolVersion {
    client
        .peer_info()
        .expect("the server sent its info")
        .protocol_version
        .clone()
}

/// A tool answer is readable without understanding structured output.
///
/// `list_portals` needs no network and no arguments, which is what makes it the
/// probe: any failure here is the protocol path, not a portal.
///
/// The assertion deliberately never touches `structuredContent`. A client on
/// `2024-11-05` has no such field, and if `content` were ever left empty —
/// which is what happens if a tool returns structured output alone — that
/// client would receive a successful, entirely blank answer.
#[tokio::test]
async fn a_tool_answer_is_readable_without_structured_content() {
    for version in REVISIONS {
        let client = connect(ckan().await, version.clone()).await;

        let result = client
            .call_tool(CallToolRequestParams::new("list_portals"))
            .await
            .expect("the call completes");

        assert_ne!(
            result.is_error,
            Some(true),
            "list_portals failed at {}",
            version.as_str()
        );

        let text = result
            .content
            .iter()
            .filter_map(|c| c.as_text().map(|t| t.text.as_str()))
            .collect::<String>();

        assert!(
            !text.trim().is_empty(),
            "at {} the answer carried no text content, so a client without \
             `structuredContent` would show the model an empty successful result",
            version.as_str()
        );
        // The whole answer, not a summary of it. `data` is empty here because
        // the registry was built with no portals — that is the offline state,
        // and an empty list is a real answer. What matters is that the *shape*
        // arrives: a client with no `structuredContent` must be able to parse
        // this text and find everything the modern client is handed.
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| {
            panic!(
                "at {} the text is not JSON: {e}: {text:.200}",
                version.as_str()
            )
        });
        assert!(
            parsed.get("data").is_some() && parsed.get("source").is_some(),
            "at {} the text content is not the whole envelope: {text:.200}",
            version.as_str()
        );

        let structured = result.structured_content.as_ref();
        if let Some(structured) = structured {
            assert_eq!(
                &parsed,
                structured,
                "at {} the text and the structured content disagree, so the two \
                 halves of this family's clients are being told different things",
                version.as_str()
            );
        }

        let _ = client.cancel().await;
    }
}

/// And the surface a client is offered is the same at every revision.
///
/// A server that advertised fewer tools to an older client would be a subtler
/// version of not supporting it at all.
#[tokio::test]
async fn the_tool_surface_does_not_shrink_for_an_older_client() {
    let mut seen: Option<Vec<String>> = None;

    for version in REVISIONS {
        let client = connect(ckan().await, version.clone()).await;
        let mut names: Vec<String> = client
            .list_all_tools()
            .await
            .expect("tools/list answers")
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();

        match &seen {
            None => seen = Some(names),
            Some(first) => assert_eq!(first, &names, "the surface differs at {}", version.as_str()),
        }
        let _ = client.cancel().await;
    }

    assert!(
        seen.is_some_and(|names| !names.is_empty()),
        "no tools were listed at any revision, so this proves nothing"
    );
}
