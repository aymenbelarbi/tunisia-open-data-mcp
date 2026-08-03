//! MCP server for the Ministry of Environment's data inventories.
//!
//! A TYPO3 website with no API: seven `.xlsx` inventories, one per agency,
//! linked from a single page. Discovery is HTML parsing; reading is the shared
//! tabular crate.
//!
//! If the page stops listing seven workbooks this server reports a shape
//! change rather than an empty list — zero workbooks means the markup changed,
//! not that the agencies withdrew their data.

use anyhow::{Context as _, Result};
use rmcp::ServiceExt as _;
use rmcp::transport::stdio;
use tn_html_crawl::EnvironnementMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "tn-environnement-mcp starting"
    );

    // Discovery is lazy: scraping the page at startup would cost a request
    // even for a client that never asks, and this is a ministry website.
    let service = EnvironnementMcpServer::new()
        .context("failed to build the environment client")?
        .serve(stdio())
        .await
        .context("failed to start the MCP service over stdio")?;

    let reason = service.waiting().await.context("MCP service failed")?;
    tracing::info!(?reason, "tn-environnement-mcp stopped");
    Ok(())
}
