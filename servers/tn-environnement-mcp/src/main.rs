//! MCP server for the Ministry of Environment's data inventories.
//!
//! A TYPO3 website with no API: seven `.xlsx` inventories, one per agency,
//! linked from a single page. Discovery is HTML parsing; reading is the shared
//! tabular crate.
//!
//! If the page stops listing seven workbooks this server reports a shape
//! change rather than an empty list — zero workbooks means the markup changed,
//! not that the agencies withdrew their data.

//!
//! Everything of substance is in `tn-html-crawl` and `tn-mcp-remote`. This
//! binary builds a client and hands it over.

use anyhow::{Context as _, Result};
use tn_html_crawl::EnvironnementMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    // `--version` and `--help` answer and stop, before logging or anything else is set up.
    if tn_mcp_remote::answer_info_flag(
        "tn-environnement-mcp",
        "A read-only MCP server over the Ministry of Environment's published workbooks.",
        &[],
    ) {
        return Ok(());
    }
    // Always stderr: stdout carries the JSON-RPC stream. Before anything else,
    // because building the client below may log.
    tn_observability::init();

    // Discovery is lazy: scraping the page at startup would cost a request
    // even for a client that never asks, and this is a ministry website.
    // What sessions then share by cloning this one value is the discovered
    // workbook list and the parsed spreadsheets.
    let server = EnvironnementMcpServer::new().context("failed to build the environment client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    tn_mcp_remote::run(
        "tn-environnement-mcp",
        server,
        metrics,
        tn_mcp_remote::PortalReporter::none(),
    )
    .await?;
    Ok(())
}
