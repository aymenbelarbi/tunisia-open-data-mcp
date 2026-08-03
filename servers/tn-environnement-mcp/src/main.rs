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
use tn_mcp_remote::{RemoteConfig, Transport, serve_http};

#[tokio::main]
async fn main() -> Result<()> {
    // Always stderr: stdout carries the JSON-RPC stream. The setup is shared
    // so that rule lives in one place rather than in every binary.
    tn_observability::init();
    tn_observability::log_startup("tn-environnement-mcp", env!("CARGO_PKG_VERSION"));

    // Discovery is lazy: scraping the page at startup would cost a request
    // even for a client that never asks, and this is a ministry website.
    let server = EnvironnementMcpServer::new().context("failed to build the environment client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    // stdio unless asked otherwise, and an unrecognised value falls back to
    // stdio — the mode that cannot be exposed to a network by accident.
    if Transport::from_env() == Transport::Http {
        let config = RemoteConfig::from_env().context("remote mode configuration")?;
        // One prototype cloned per session, so every client shares the
        // discovered workbook list and the parsed spreadsheets instead of
        // re-scraping a ministry website per connection.
        serve_http(
            "tn-environnement-mcp",
            &config,
            metrics,
            Vec::new(),
            move || Ok(server.clone()),
        )
        .await
        .context("Streamable HTTP service failed")?;
        return Ok(());
    }

    let service = server
        .serve(stdio())
        .await
        .context("failed to start the MCP service over stdio")?;

    let reason = service.waiting().await.context("MCP service failed")?;
    // No port to scrape in stdio mode, so the counters are logged on the way
    // out rather than lost with the process.
    metrics.log_snapshot();
    tracing::info!(?reason, "tn-environnement-mcp stopped");
    Ok(())
}
