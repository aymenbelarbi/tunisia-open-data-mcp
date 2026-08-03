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
    // stderr: stdout carries the JSON-RPC stream.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    tracing::info!(version = env!("CARGO_PKG_VERSION"), "tn-ins-mcp starting");

    // No startup fetch: the catalogue is 67 KB and the indicator dictionary
    // 2.3 MB, and this portal is slow. Fetching lazily on first use keeps
    // startup instant and costs nothing if the client never asks.
    let service = InsMcpServer::new()
        .context("failed to build the INS client")?
        .serve(stdio())
        .await
        .context("failed to start the MCP service over stdio")?;

    let reason = service.waiting().await.context("MCP service failed")?;
    tracing::info!(?reason, "tn-ins-mcp stopped");
    Ok(())
}
