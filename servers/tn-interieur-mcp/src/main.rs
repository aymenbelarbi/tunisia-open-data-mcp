//! MCP server for the Ministry of the Interior's open-data catalogue.
//!
//! A CakePHP site with no API of any kind: 210 datasets across 21 listing
//! pages, each dataset's payload an inline HTML table with its own column
//! names. Discovery and reading are both HTML parsing.
//!
//! Two properties of this portal shape the server, and both are measured:
//!
//! - It answers **HTTP 200 with its home page** for any address it does not
//!   recognise, so a wrong slug looks like a valid page until the route is
//!   checked. It is checked on every response.
//! - Its datasets share no schema — 31 sampled produced 30 distinct header
//!   tuples — so tables come back with the portal's own column names and
//!   nothing is normalised across datasets.

use anyhow::{Context as _, Result};
use rmcp::ServiceExt as _;
use rmcp::transport::stdio;
use tn_html_crawl::InterieurMcpServer;
use tn_mcp_remote::{RemoteConfig, Transport, serve_http};

#[tokio::main]
async fn main() -> Result<()> {
    // Always stderr: stdout carries the JSON-RPC stream.
    tn_observability::init();
    tn_observability::log_startup("tn-interieur-mcp", env!("CARGO_PKG_VERSION"));

    // Discovery is lazy. Building the catalogue index costs 21 requests
    // against a ministry CMS, and a client that never searches should not
    // spend them.
    let server = InterieurMcpServer::new().context("failed to build the interior client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    // stdio unless asked otherwise, and an unrecognised value falls back to
    // stdio — the mode that cannot be exposed to a network by accident.
    if Transport::from_env() == Transport::Http {
        let config = RemoteConfig::from_env().context("remote mode configuration")?;
        // One prototype cloned per session, so every client shares the crawled
        // index rather than re-crawling the catalogue per connection.
        serve_http(
            "tn-interieur-mcp",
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
    tracing::info!(?reason, "tn-interieur-mcp stopped");
    Ok(())
}
