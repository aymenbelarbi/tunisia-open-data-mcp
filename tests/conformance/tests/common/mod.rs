//! Driving a real client against a real server, for the suites that need one.
//!
//! `client_simulation.rs` wrote this first and `deep_research_live.rs` needs the
//! same four functions — so it lives here rather than in both, which is the
//! pattern `crates/tn-ckan-server/tests/common/mod.rs` already established for
//! exactly this reason. Each file under `tests/` is its own binary, so `mod
//! common;` costs one line and no manifest entry.
//!
//! # Why a pipe rather than the tools directly
//!
//! Every server's tools are inherent `pub async fn`s, and a test could call
//! them. It would prove less. `search` and `fetch` exist for clients that speak
//! JSON and nothing else, so an id has to survive being serialised into a
//! result, read back out by name, and sent again as an argument. Calling the
//! Rust function skips the whole of that — which is the part the contract
//! actually fixes.

// Each suite uses a subset, and each is its own compilation unit, so whatever
// one file leaves alone is dead code from that file's point of view.
#![allow(dead_code)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use rmcp::model::{
    CallToolRequestParams, CallToolResult, ClientCapabilities, ClientConfig, Implementation,
    ProtocolVersion,
};
use rmcp::service::{ClientLifecycleMode, ClientServiceExt as _, RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServerHandler};

/// The one client type every server ends up behind.
pub(crate) type Client = RunningService<RoleClient, ClientConfig>;

/// A client that asks for exactly one revision.
pub(crate) fn client_asking_for(version: ProtocolVersion) -> ClientConfig {
    // `ClientConfig` is `#[non_exhaustive]`, so it is built by mutation rather
    // than by a struct literal — the same reason `serve.rs` builds
    // `StreamableHttpServerConfig` that way. A field added by a future rmcp
    // keeps its own default here instead of failing to compile.
    let mut info = ClientConfig::new(
        ClientCapabilities::default(),
        Implementation::new("conformance-client", "0"),
    );
    info.protocol_version = version;
    info
}

/// Connect a pinned client to `server` over an in-memory pipe.
pub(crate) async fn connect<S>(server: S, version: ProtocolVersion) -> Client
where
    S: ServerHandler + Send + 'static,
{
    let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });

    // A client on a revision that has `initialize` performs that handshake. A
    // client on `2026-07-28` or later does not: that revision is stateless, and
    // a client of it probes with `server/discover` instead. Connecting each the
    // way a real client of its revision would is the point of this harness; an
    // `initialize` at `2026-07-28` is answered at the newest revision that still
    // has one, which says nothing about the stateless path (rmcp 3.2, "keep
    // initialize on legacy protocol versions").
    if version.has_initialize() {
        client_asking_for(version)
            .serve(client_io)
            .await
            .expect("the initialize handshake completes")
    } else {
        client_asking_for(version.clone())
            .serve_with_lifecycle(
                client_io,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![version],
                },
            )
            .await
            .expect("server/discover completes")
    }
}

/// One string argument, which is all `search` and `fetch` take.
///
/// `with_arguments` wants a `Map`, and the single-argument shape is fixed by
/// the contract — `client_portability.rs` asserts it — so a helper that can only
/// express that shape is the right one here.
pub(crate) fn arguments(name: &str, value: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    map.insert(name.to_owned(), serde_json::Value::String(value.to_owned()));
    map
}

/// A tool call with one string argument.
pub(crate) async fn call_one(
    client: &Client,
    tool: &str,
    argument: &str,
    value: &str,
) -> Result<CallToolResult, rmcp::ServiceError> {
    client
        .call_tool(
            CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments(argument, value)),
        )
        .await
}

/// Text content of a tool result, which is all a 2024-11-05 client can read.
///
/// Deliberately never `structured_content`: reading that would test the modern
/// path twice and the old path never.
pub(crate) fn text_of(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.as_str()))
        .collect()
}
