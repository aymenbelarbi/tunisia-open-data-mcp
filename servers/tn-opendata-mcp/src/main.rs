//! Bundled MCP server for the Tunisian government open-data portals.
//!
//! This is the default artifact, serving all four CKAN portals from one
//! process. Portal-specific binaries exist for debugging and specialist
//! installs, but most users should run this one.
//!
//! Everything of substance lives in `tn-ckan-server`; this binary is transport,
//! logging and shutdown.
//!
//! Transport is stdio; Streamable HTTP arrives with remote mode (M6).

use std::sync::Arc;

use anyhow::{Context as _, Result};
use rmcp::ServiceExt as _;
use rmcp::transport::stdio;
use tn_ckan_server::{CkanMcpServer, PortalRegistry};

const SERVER_NAME: &str = "tn-opendata-mcp";

fn init_tracing() {
    // Logs go to stderr: stdout carries the JSON-RPC stream and must not be
    // polluted by diagnostics.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "{SERVER_NAME} starting"
    );

    // Reachability is checked here, but a portal that fails only degrades
    // itself. Three of the four are measurably flaky, so refusing to start
    // without all of them would mean frequent outages with nobody left to
    // explain them.
    let registry = Arc::new(PortalRegistry::connect_all().await);
    if registry.available_count() == 0 {
        // Still serve. `list_portals` can then report *why* every portal is
        // unreachable, which is more use to an operator than an exit code.
        tracing::error!("no portal answered at startup; serving diagnostics only");
    }

    let service = CkanMcpServer::new(SERVER_NAME, registry)
        .serve(stdio())
        .await
        .context("failed to start the MCP service over stdio")?;

    // Returns when the client disconnects or closes the stream.
    let reason = service.waiting().await.context("MCP service failed")?;
    tracing::info!(?reason, "{SERVER_NAME} stopped");

    Ok(())
}
