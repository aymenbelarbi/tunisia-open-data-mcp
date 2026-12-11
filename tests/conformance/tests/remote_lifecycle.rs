//! A real client of each lifecycle, over real HTTP, against a real server (MCP-02).
//!
//! `client_simulation.rs` drives every revision over an in-memory pipe, which proves the
//! handler and says nothing about the transport. The hosted edge is where the two
//! lifecycles part: a `2026-07-28` client sends no `initialize`, puts its revision and
//! capabilities in every request's `_meta`, and must send `MCP-Protocol-Version`,
//! `Mcp-Method` and — for a tool call — `Mcp-Name` headers, which rmcp's edge refuses a
//! request without. Hand-written `curl` against the edge checked the legacy handshake
//! only. This connects rmcp's own Streamable HTTP client both ways, through the bearer
//! check, to the statistics server, and has each list the tools and make a call.
//!
//! The call is `fetch` with an id no server issued: it needs no portal, so the test is
//! offline, and its refusal is the argument error that must reach the model as a tool
//! result (MCP-06) on this transport too.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::RoleClient;
use rmcp::model::{
    CacheScope, CallToolRequestParams, ClientCapabilities, ClientConfig, Implementation,
    ProtocolVersion,
};
use rmcp::service::{ClientLifecycleMode, ClientServiceExt as _, RunningService, ServiceExt as _};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;
use tokio::net::TcpListener;

/// 64 hex characters, as `TN_MCP_TOKEN` must be at least 32.
const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

type Client = RunningService<RoleClient, ClientConfig>;

/// The statistics server behind the hosted edge, on a loopback port.
async fn start() -> String {
    let pairs = [
        ("TN_MCP_TOKEN", TOKEN.to_owned()),
        ("TN_MCP_BIND", "127.0.0.1:0".to_owned()),
    ];
    let config = RemoteConfig::resolve(move |key| {
        pairs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    })
    .expect("valid configuration");
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-ins-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::fixed(Vec::new()),
            || tn_ins_client::InsMcpServer::new().map_err(std::io::Error::other),
        )
        .await;
    });
    format!("http://{address}/mcp")
}

/// rmcp's Streamable HTTP client, with the token, ignoring any ambient proxy: these
/// requests never leave the host.
fn transport(url: &str) -> StreamableHttpClientTransport<reqwest::Client> {
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");
    StreamableHttpClientTransport::with_client(
        http,
        StreamableHttpClientTransportConfig::with_uri(url).auth_header(TOKEN),
    )
}

fn asking_for(version: ProtocolVersion) -> ClientConfig {
    let mut info = ClientConfig::new(
        ClientCapabilities::default(),
        Implementation::new("remote-lifecycle", "0"),
    );
    info.protocol_version = version;
    info
}

/// List the tools and refuse a stranger id, on one connected client.
async fn exercise(client: &Client, lifecycle: &str) {
    let listed = client.list_tools(None).await.expect("tools/list");
    assert!(
        listed.tools.iter().any(|tool| tool.name == "fetch"),
        "{lifecycle}: no `fetch` listed over HTTP"
    );
    assert!(
        listed
            .tools
            .iter()
            .all(|tool| tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true)),
        "{lifecycle}: a tool arrived over HTTP without readOnlyHint"
    );

    let mut arguments = serde_json::Map::new();
    arguments.insert("id".into(), "not-an-id".into());
    let refused = client
        .call_tool(CallToolRequestParams::new("fetch").with_arguments(arguments))
        .await
        .unwrap_or_else(|e| {
            panic!("{lifecycle}: a refused id arrived as a protocol error over HTTP: {e}")
        });
    assert_eq!(
        refused.is_error,
        Some(true),
        "{lifecycle}: the stranger id was accepted"
    );
    let text = refused
        .content
        .iter()
        .find_map(|c| c.as_text().map(|t| t.text.clone()))
        .unwrap_or_default();
    assert!(
        text.contains("invalid_arguments") && text.contains("search"),
        "{lifecycle}: the refusal does not tell the model where ids come from: {text}"
    );
}

/// A `2026-07-28` client: no `initialize`, `server/discover` first, then stateless calls.
#[tokio::test]
async fn a_modern_client_discovers_and_calls_over_http() {
    let url = start().await;
    let client = asking_for(ProtocolVersion::V_2026_07_28)
        .serve_with_lifecycle(
            transport(&url),
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .expect("server/discover over HTTP completes");

    let version = client
        .peer_info()
        .expect("the server described itself")
        .protocol_version
        .clone();
    assert_eq!(
        version.as_str(),
        "2026-07-28",
        "negotiated {}",
        version.as_str()
    );

    // Over HTTP as over a pipe: the surface is cacheable, by anyone, for five minutes.
    let listed = client.list_tools(None).await.expect("tools/list");
    assert_eq!(listed.ttl_ms, Some(tn_mcp_common::SURFACE_TTL_MS));
    assert_eq!(listed.cache_scope, Some(CacheScope::Public));

    exercise(&client, "2026-07-28 over HTTP").await;
    let _ = client.cancel().await;
}

/// A `2025-11-25` client: the `initialize` handshake, as most deployed clients do it.
#[tokio::test]
async fn an_initializing_client_still_calls_over_http() {
    let url = start().await;
    let client = asking_for(ProtocolVersion::V_2025_11_25)
        .serve(transport(&url))
        .await
        .expect("initialize over HTTP completes");

    let version = client
        .peer_info()
        .expect("the server described itself")
        .protocol_version
        .clone();
    assert_eq!(
        version.as_str(),
        "2025-11-25",
        "negotiated {}",
        version.as_str()
    );

    let listed = client.list_tools(None).await.expect("tools/list");
    assert!(
        listed.ttl_ms.is_none() && listed.cache_scope.is_none(),
        "a 2025-11-25 client was sent fields its revision does not define"
    );

    exercise(&client, "2025-11-25 over HTTP").await;
    let _ = client.cancel().await;
}

/// Without the token, neither lifecycle gets past the edge.
#[tokio::test]
async fn neither_lifecycle_connects_without_the_token() {
    let url = start().await;
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");
    let anonymous = || {
        StreamableHttpClientTransport::with_client(
            http.clone(),
            StreamableHttpClientTransportConfig::with_uri(url.as_str()),
        )
    };
    let modern = asking_for(ProtocolVersion::V_2026_07_28)
        .serve_with_lifecycle(
            anonymous(),
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await;
    assert!(modern.is_err(), "a modern client connected with no token");
    let legacy = asking_for(ProtocolVersion::V_2025_11_25)
        .serve(anonymous())
        .await;
    assert!(
        legacy.is_err(),
        "an initializing client connected with no token"
    );
}
