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
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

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

/// 64 hex characters, as `TN_MCP_TOKEN` must be at least 32.
const EDGE_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Connect a client of `version` to `server` over Streamable HTTP, through the hosted edge on a
/// loopback port. The edge is handed clones of the server, as `tn_mcp_remote::run` does, so its
/// caches are shared across requests as in a deployment. Abort the returned task to stop it.
pub(crate) async fn connect_over_http<S>(
    server: S,
    version: ProtocolVersion,
) -> (Client, tokio::task::JoinHandle<()>)
where
    S: ServerHandler + Clone + Send + Sync + 'static,
{
    use rmcp::transport::StreamableHttpClientTransport;
    use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
    use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};

    let config = RemoteConfig::resolve(|key| match key {
        "TN_MCP_TOKEN" => Some(EDGE_TOKEN.to_owned()),
        "TN_MCP_BIND" => Some("127.0.0.1:0".to_owned()),
        _ => None,
    })
    .expect("valid configuration");
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let edge = tokio::spawn(async move {
        let _ = serve_on(
            listener,
            "tn-conformance-edge",
            &config,
            std::sync::Arc::new(tn_observability::Metrics::new()),
            PortalReporter::fixed(Vec::new()),
            move || Ok(server.clone()),
        )
        .await;
    });
    // These requests never leave the machine, so no ambient proxy may see them.
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");
    let transport = StreamableHttpClientTransport::with_client(
        http,
        StreamableHttpClientTransportConfig::with_uri(format!("http://{address}/mcp"))
            .auth_header(EDGE_TOKEN),
    );
    let client = client_asking_for(version.clone())
        .serve_with_lifecycle(
            transport,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![version],
            },
        )
        .await
        .expect("server/discover over HTTP completes");
    (client, edge)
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

/// The four single-portal binaries, as `servers/*/src/main.rs` builds them.
pub(crate) const BINARIES: [(&str, tn_ckan_server::PortalId); 4] = [
    ("tn-agridata-mcp", tn_ckan_server::PortalId::Agridata),
    ("tn-datagovtn-mcp", tn_ckan_server::PortalId::DataGovTn),
    ("tn-transport-mcp", tn_ckan_server::PortalId::Transport),
    ("tn-openculture-mcp", tn_ckan_server::PortalId::Openculture),
];

/// A client for `portal` pointed at a loopback port nothing listens on: every request
/// fails to connect, so a tool's answer depends on the server and not on a portal.
pub(crate) fn unreachable_client() -> tn_ckan_client::CkanClient {
    let base = "http://127.0.0.1:9";
    let allowlist = tn_http::HostAllowlist::from_hosts(["127.0.0.1:9"]);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        allowlist.clone(),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(2),
            retry: tn_http::RetryPolicy::none(),
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let mut config = tn_ckan_client::CkanClientConfig::new(base).expect("base URL");
    config.allowlist = allowlist;
    tn_ckan_client::CkanClient::over(http, config, tn_ckan_client::Capabilities::default())
}

pub(crate) fn single_portal_server(
    name: &str,
    portal: tn_ckan_server::PortalId,
) -> tn_ckan_server::CkanMcpServer {
    let clients: std::collections::BTreeMap<tn_ckan_server::PortalId, tn_ckan_client::CkanClient> =
        [(portal, unreachable_client())].into_iter().collect();
    tn_ckan_server::CkanMcpServer::new(
        name,
        std::sync::Arc::new(tn_ckan_server::PortalRegistry::from_clients(clients)),
    )
}

/// A portal on a local socket that answers from recorded bytes.
///
/// `routes` are tried in order; the first whose needle occurs in the request line (method,
/// path and query) is answered with its body. Nothing matched is a 404, which a client reads
/// as the portal not having the page. Returns the `host:port` it listens on.
pub(crate) fn serve_routes<B: Into<Vec<u8>>>(
    routes: Vec<(&'static str, B, &'static str)>,
) -> String {
    serve_routes_logged(routes).0
}

/// [`serve_routes`], also returning every request line the portal was asked, in order, so a
/// test can say what a tool asked for and not only what it answered.
pub(crate) fn serve_routes_logged<B: Into<Vec<u8>>>(
    routes: Vec<(&'static str, B, &'static str)>,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read as _, Write as _};
    let routes: Vec<(&str, Vec<u8>, &str)> = routes
        .into_iter()
        .map(|(needle, body, content_type)| (needle, body.into(), content_type))
        .collect();
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&log);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address").to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut head = Vec::new();
            let mut chunk = [0_u8; 4096];
            // Read the request head, then whatever body it announces, so the client is
            // never answered before it has finished writing.
            let body_at = loop {
                let Ok(n) = stream.read(&mut chunk) else {
                    break None;
                };
                if n == 0 {
                    break None;
                }
                head.extend_from_slice(chunk.get(..n).unwrap_or_default());
                if let Some(at) = head.windows(4).position(|w| w == b"\r\n\r\n") {
                    break Some(at + 4);
                }
            };
            let Some(body_at) = body_at else { continue };
            let text = String::from_utf8_lossy(head.get(..body_at).unwrap_or_default()).to_string();
            let wanted: usize = text
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse().unwrap_or(0))
                })
                .unwrap_or(0);
            let mut have = head.len() - body_at;
            while have < wanted {
                let Ok(n) = stream.read(&mut chunk) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                have += n;
            }
            let line = text.lines().next().unwrap_or_default();
            if let Ok(mut seen) = seen.lock() {
                seen.push(line.to_owned());
            }
            let answer = routes.iter().find(|(needle, _, _)| line.contains(needle));
            let (status, content_type, body) = match answer {
                Some((_, body, content_type)) => ("200 OK", *content_type, body.as_slice()),
                None => ("404 Not Found", "text/plain", &[][..]),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&[head.as_bytes(), body].concat());
        }
    });
    (address, log)
}

/// A plain-HTTP client over `address`, never retrying, allowed to reach only it.
pub(crate) fn loopback_http(address: &str) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([address]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            requests_per_second: 1_000,
            burst: 1_000,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

/// A fixture from the repository's `fixtures/` tree.
pub(crate) fn fixture(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join("fixtures").join(path))
        .unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// The five recommended servers and the four single-portal binaries, as the suites that
/// check every advertised tool read them (#173).
///
/// `tn_conformance::surfaces()` builds the first four; the single-portal ones are built here
/// over a client that cannot reach anything, and list what the binary lists
/// (`CkanMcpServer::advertised_for`, the filter the binary itself applies). A tool a binary
/// advertises is checked for annotations, schema subset and list size like any other.
pub(crate) async fn all_surfaces() -> Vec<tn_conformance::Surface> {
    let mut all = tn_conformance::surfaces().await;
    for (name, portal) in BINARIES {
        let server = single_portal_server(name, portal);
        let mut tools = tn_ckan_server::CkanMcpServer::advertised_for(&[portal]);
        tools.sort_by(|a, b| a.name.cmp(&b.name));
        all.push(tn_conformance::Surface {
            server: name,
            tools,
            info: server.get_info(),
        });
    }
    all
}

/// As [`connect`], for a client that is more than a [`ClientConfig`]: one that answers the
/// requests a server sends, so a test can see whether any arrives (#174). `handler` names its
/// own revision in `get_info`; `version` says which handshake to perform.
pub(crate) async fn connect_handler<S, H>(
    server: S,
    handler: H,
    version: ProtocolVersion,
) -> RunningService<RoleClient, H>
where
    S: ServerHandler + Send + 'static,
    H: rmcp::handler::client::ClientHandler,
{
    let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    if version.has_initialize() {
        handler
            .serve(client_io)
            .await
            .expect("the initialize handshake completes")
    } else {
        handler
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

/// The ten programs, built as their `main` functions build them, each connected at
/// `version` over an in-memory pipe, with no portal reachable.
pub(crate) async fn every_program(version: &ProtocolVersion) -> Vec<(&'static str, Client)> {
    let mut all = Vec::new();
    let bundle = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        std::sync::Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    all.push(("tn-opendata-mcp", connect(bundle, version.clone()).await));
    for (name, portal) in BINARIES {
        let server = single_portal_server(name, portal);
        all.push((name, connect(server, version.clone()).await));
    }
    let ins = tn_ins_client::InsMcpServer::new().expect("INS server");
    all.push(("tn-ins-mcp", connect(ins, version.clone()).await));
    let environment =
        tn_html_crawl::EnvironnementMcpServer::new().expect("environment server builds");
    all.push((
        "tn-environnement-mcp",
        connect(environment, version.clone()).await,
    ));
    let interior = tn_html_crawl::InterieurMcpServer::new().expect("interior server builds");
    all.push(("tn-interieur-mcp", connect(interior, version.clone()).await));
    let publications = tn_publications::PublicationsMcpServer::new().expect("publications server");
    all.push((
        "tn-publications-mcp",
        connect(publications, version.clone()).await,
    ));
    let geo = tn_geo_server::GeoMcpServer::new();
    all.push(("tn-geo-mcp", connect(geo, version.clone()).await));
    assert_eq!(all.len(), 10);
    all
}

/// One program over an in-memory pipe that carries the stdio framing, read and written as
/// JSON lines: for what a client library would hide, such as the order of messages.
pub(crate) struct Wire {
    lines: tokio::io::Lines<tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>>,
    writer: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    last_id: i64,
}

impl Wire {
    pub(crate) fn to<S>(server: S) -> Self
    where
        S: ServerHandler + Send + 'static,
    {
        use tokio::io::AsyncBufReadExt as _;
        let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let (reader, writer) = tokio::io::split(client_io);
        Self {
            lines: tokio::io::BufReader::new(reader).lines(),
            writer,
            last_id: 0,
        }
    }

    /// Write one message.
    pub(crate) async fn send(&mut self, message: &serde_json::Value) {
        use tokio::io::AsyncWriteExt as _;
        self.writer
            .write_all(format!("{message}\n").as_bytes())
            .await
            .expect("the server reads");
    }

    /// The next message the server wrote.
    pub(crate) async fn next(&mut self) -> serde_json::Value {
        let line = tokio::time::timeout(std::time::Duration::from_secs(20), self.lines.next_line())
            .await
            .expect("a message within 20 seconds")
            .expect("the pipe is readable")
            .expect("the server is still there");
        serde_json::from_str(&line).expect("a JSON message")
    }

    /// Send a request, with the metadata revision 2026-07-28 asks of each one when `version`
    /// has no `initialize`, and return its id.
    pub(crate) async fn request(
        &mut self,
        version: &ProtocolVersion,
        method: &str,
        mut params: serde_json::Value,
    ) -> i64 {
        self.last_id += 1;
        if !version.has_initialize() {
            params["_meta"] = serde_json::json!({
                "io.modelcontextprotocol/protocolVersion": version.as_str(),
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": {"name": "wire", "version": "0"},
            });
        }
        let message = serde_json::json!({
            "jsonrpc": "2.0", "id": self.last_id, "method": method, "params": params,
        });
        self.send(&message).await;
        self.last_id
    }

    /// Send a request and return its answer, passing over notifications.
    pub(crate) async fn ask(
        &mut self,
        version: &ProtocolVersion,
        method: &str,
        params: serde_json::Value,
    ) -> serde_json::Value {
        let id = self.request(version, method, params).await;
        loop {
            let message = self.next().await;
            if message["id"] == id {
                return message;
            }
        }
    }

    /// The handshake of a revision that has one.
    pub(crate) async fn initialize(&mut self, version: &ProtocolVersion) -> serde_json::Value {
        let hello = serde_json::json!({
            "protocolVersion": version.as_str(), "capabilities": {},
            "clientInfo": {"name": "wire", "version": "0"},
        });
        let answer = self.ask(version, "initialize", hello).await;
        self.send(&serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        answer
    }
}

/// The ten programs as [`every_program`] builds them, each on a [`Wire`].
pub(crate) async fn every_program_on_the_wire() -> Vec<(&'static str, Wire)> {
    let bundle = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        std::sync::Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    let mut all = vec![("tn-opendata-mcp", Wire::to(bundle))];
    for (name, portal) in BINARIES {
        all.push((name, Wire::to(single_portal_server(name, portal))));
    }
    let ins = tn_ins_client::InsMcpServer::new().expect("INS server");
    all.push(("tn-ins-mcp", Wire::to(ins)));
    let environment =
        tn_html_crawl::EnvironnementMcpServer::new().expect("environment server builds");
    all.push(("tn-environnement-mcp", Wire::to(environment)));
    let interior = tn_html_crawl::InterieurMcpServer::new().expect("interior server builds");
    all.push(("tn-interieur-mcp", Wire::to(interior)));
    let publications = tn_publications::PublicationsMcpServer::new().expect("publications server");
    all.push(("tn-publications-mcp", Wire::to(publications)));
    all.push(("tn-geo-mcp", Wire::to(tn_geo_server::GeoMcpServer::new())));
    assert_eq!(all.len(), 10);
    all
}
