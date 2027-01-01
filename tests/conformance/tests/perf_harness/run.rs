//! Building a server over a fake portal and driving it over each transport.
//!
//! Two transports, both real: the in-memory pipe `rmcp` serves stdio with (the same
//! `AsyncRead`/`AsyncWrite` transport, minus the process boundary), and Streamable HTTP
//! through the hosted edge on a loopback port, bearer check included.

use std::sync::Arc;
use std::time::{Duration, Instant};

use rmcp::model::{CallToolRequestParams, CallToolResult, ProtocolVersion};
use rmcp::service::{ClientLifecycleMode, ClientServiceExt as _};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};
use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_on};
use tn_observability::Metrics;

use crate::cases::{Family, Step};
use crate::common::{self, Client, loopback_http};
use crate::portal::{Counts, Portal};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The two transports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Transport {
    /// In-memory pipe carrying the stdio framing, legacy `initialize` handshake.
    Stdio,
    /// Streamable HTTP through the hosted edge, `server/discover` handshake.
    Http,
}

impl Transport {
    pub(crate) const ALL: [Transport; 2] = [Transport::Stdio, Transport::Http];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Transport::Stdio => "stdio",
            Transport::Http => "http",
        }
    }

    /// The revision a call is measured at: the newest with an `initialize` handshake for
    /// stdio, the stateless one for HTTP (the edge runs with sessions off).
    pub(crate) fn revision(self) -> ProtocolVersion {
        match self {
            Transport::Stdio => ProtocolVersion::V_2025_11_25,
            Transport::Http => ProtocolVersion::V_2026_07_28,
        }
    }
}

// ----------------------------------------------------------------------------- servers

pub(crate) fn ckan_server(address: &str) -> tn_ckan_server::CkanMcpServer {
    let http = loopback_http(address);
    let base = format!("http://{address}");
    let mut config = tn_ckan_client::CkanClientConfig::new(&base).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([address]);
    let client =
        tn_ckan_client::CkanClient::over(http, config, tn_ckan_client::Capabilities::default());
    let clients: std::collections::BTreeMap<tn_ckan_server::PortalId, tn_ckan_client::CkanClient> =
        [(tn_ckan_server::PortalId::DataGovTn, client)]
            .into_iter()
            .collect();
    tn_ckan_server::CkanMcpServer::new(
        "tn-datagovtn-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::from_clients(clients)),
    )
}

pub(crate) fn ins_server(address: &str) -> tn_ins_client::InsMcpServer {
    let client = tn_ins_client::InsClient::over(
        loopback_http(address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    )
}

pub(crate) fn environment_server(address: &str) -> tn_html_crawl::EnvironnementMcpServer {
    let client = tn_html_crawl::EnvironnementClient::over(
        loopback_http(address),
        url::Url::parse(&format!("http://{address}/open-data")).expect("url"),
    );
    tn_html_crawl::EnvironnementMcpServer::over(client)
}

pub(crate) fn interior_server(address: &str) -> tn_html_crawl::InterieurMcpServer {
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    tn_html_crawl::InterieurMcpServer::over(client)
}

pub(crate) fn publications_server(address: &str) -> tn_publications::PublicationsMcpServer {
    let clients = [
        tn_publications::Publisher::Finances,
        tn_publications::Publisher::Procurement,
        tn_publications::Publisher::Statistics,
    ]
    .map(|publisher| {
        let site = url::Url::parse(&format!("http://{address}/")).expect("url");
        tn_publications::PublisherClient::over(publisher, loopback_http(address), site)
    });
    tn_publications::PublicationsMcpServer::over(clients)
}

/// Run `$body` with `$make` bound to a fresh server of `$family` over the portal at
/// `$address`. A macro because each family's server is its own type.
macro_rules! with_server {
    ($family:expr, $address:expr, $make:ident => $body:expr) => {
        match $family {
            $crate::cases::Family::Ckan => {
                let a = $address.to_owned();
                let $make = $crate::run::ckan_server(&a);
                $body
            }
            $crate::cases::Family::Ins => {
                let a = $address.to_owned();
                let $make = $crate::run::ins_server(&a);
                $body
            }
            $crate::cases::Family::Environment => {
                let a = $address.to_owned();
                let $make = $crate::run::environment_server(&a);
                $body
            }
            $crate::cases::Family::Interior => {
                let a = $address.to_owned();
                let $make = $crate::run::interior_server(&a);
                $body
            }
            $crate::cases::Family::Publications => {
                let a = $address.to_owned();
                let $make = $crate::run::publications_server(&a);
                $body
            }
        }
    };
}
pub(crate) use with_server;

// -------------------------------------------------------------------------- connections

/// A connected client and what has to be stopped when it is dropped.
pub(crate) struct Connection {
    pub(crate) client: Client,
    edge: Option<tokio::task::JoinHandle<()>>,
}

impl Connection {
    pub(crate) async fn close(self) {
        let _ = self.client.cancel().await;
        if let Some(edge) = self.edge {
            edge.abort();
        }
    }
}

/// Connect to `server`. Over HTTP the edge is handed clones of it, as `tn_mcp_remote::run`
/// does, so the servers' caches are shared across requests as they are in a deployment.
pub(crate) async fn connect<S>(
    server: S,
    transport: Transport,
    version: ProtocolVersion,
) -> Connection
where
    S: rmcp::ServerHandler + Clone + Send + Sync + 'static,
{
    match transport {
        Transport::Stdio => Connection {
            client: common::connect(server, version).await,
            edge: None,
        },
        Transport::Http => {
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
            let listener = tokio::net::TcpListener::bind(config.bind)
                .await
                .expect("bind");
            let address = listener.local_addr().expect("address");
            let edge = tokio::spawn(async move {
                let _ = serve_on(
                    listener,
                    "tn-perf-harness",
                    &config,
                    Arc::new(Metrics::new()),
                    PortalReporter::fixed(Vec::new()),
                    move || Ok(server.clone()),
                )
                .await;
            });
            let http = reqwest::Client::builder()
                .no_proxy()
                .build()
                .expect("client");
            let transport = StreamableHttpClientTransport::with_client(
                http,
                StreamableHttpClientTransportConfig::with_uri(format!("http://{address}/mcp"))
                    .auth_header(TOKEN),
            );
            let client = common::client_asking_for(version.clone())
                .serve_with_lifecycle(
                    transport,
                    ClientLifecycleMode::Discover {
                        preferred_versions: vec![version],
                    },
                )
                .await
                .expect("server/discover over HTTP completes");
            Connection {
                client,
                edge: Some(edge),
            }
        }
    }
}

// ------------------------------------------------------------------------------- calls

/// The address the harness writes over the portal's, so a size does not depend on the port.
pub(crate) const FIXED_ADDRESS: &str = "127.0.0.1:50000";

/// What one call cost.
#[derive(Debug, Clone)]
pub(crate) struct CallCost {
    pub(crate) elapsed: Duration,
    pub(crate) portal: Counts,
    /// Whole result, serialised, with the address and the clock scrubbed to fixed width.
    pub(crate) response_bytes: usize,
    pub(crate) is_error: bool,
    pub(crate) result: Value,
}

pub(crate) fn request(step: &Step) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(step.tool.to_owned());
    if let Value::Object(map) = &step.args {
        request = request.with_arguments(map.clone());
    }
    request
}

/// Replace what differs between runs by construction with fixed-width text.
pub(crate) fn scrub(value: &mut Value, address: &str) {
    match value {
        Value::String(text) => {
            if text.contains(address) {
                *text = text.replace(address, FIXED_ADDRESS);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| scrub(v, address)),
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key == "retrieved_at" && inner.is_string() {
                    *inner = json!("2026-12-19T00:00:00Z");
                } else {
                    scrub(inner, address);
                }
            }
        }
        _ => {}
    }
}

/// Call one tool and say what it cost.
pub(crate) async fn call(client: &Client, portal: &Portal, step: &Step) -> CallCost {
    let before = portal.counts();
    let started = Instant::now();
    let result: CallToolResult = client
        .call_tool(request(step))
        .await
        .unwrap_or_else(|e| panic!("{} was not answered: {e}", step.tool));
    let elapsed = started.elapsed();
    let after = portal.counts();
    let mut value = serde_json::to_value(&result).expect("a result serialises");
    scrub(&mut value, &portal.address);
    let response_bytes = serde_json::to_vec(&value).map_or(0, |v| v.len());
    CallCost {
        elapsed,
        portal: after.since(before),
        response_bytes,
        is_error: result.is_error.unwrap_or(false),
        result: value,
    }
}

pub(crate) fn family_of(tool: &str) -> Option<Family> {
    crate::cases::tool_cases()
        .into_iter()
        .find(|(_, s)| s.tool == tool)
        .map(|(f, _)| f)
}
