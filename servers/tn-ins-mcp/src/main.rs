//! MCP server for Tunisia's National Institute of Statistics.
//!
//! Unlike the four CKAN portals this is a Prognoz BI platform speaking plain
//! XML over HTTP — no JSON, no REST, no WSDL, and **no HTTPS**: port 443 resets.
//!
//! It exposes the catalogue and the indicator dictionary. It deliberately
//! exposes no observation tool; see `tn_ins_client::server` for why.

use anyhow::{Context as _, Result};
use rmcp::ServiceExt as _;
use rmcp::transport::stdio;
use tn_ins_client::InsMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    // Always stderr: stdout carries the JSON-RPC stream. The setup is shared
    // so that rule lives in one place rather than in every binary.
    tn_observability::init();
    tn_observability::log_startup("tn-ins-mcp", env!("CARGO_PKG_VERSION"));

    // No startup fetch: the catalogue is 67 KB and the indicator dictionary
    // 2.3 MB, and this portal is slow. Fetching lazily on first use keeps
    // startup instant and costs nothing if the client never asks.
    let server = InsMcpServer::new().context("failed to build the INS client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    let service = server
        .serve(stdio())
        .await
        .context("failed to start the MCP service over stdio")?;

    let reason = service.waiting().await.context("MCP service failed")?;
    // No port to scrape in stdio mode, so the counters are logged on the way
    // out rather than lost with the process.
    metrics.log_snapshot();
    tracing::info!(?reason, "tn-ins-mcp stopped");
    Ok(())
}
