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

//!
//! Everything of substance is in `tn-html-crawl` and `tn-mcp-remote`. This
//! binary builds a client and hands it over.

use anyhow::{Context as _, Result};
use tn_html_crawl::InterieurMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    // `--version` and `--help` answer and stop, before logging or anything else is set up.
    if tn_mcp_remote::answer_info_flag(
        "tn-interieur-mcp",
        "A read-only MCP server over the Ministry of Interior's published datasets.",
        &[],
    ) {
        return Ok(());
    }
    // Always stderr: stdout carries the JSON-RPC stream. Before anything else,
    // because building the client below may log.
    tn_observability::init();

    // Discovery is lazy. Building the catalogue index costs 21 requests
    // against a ministry CMS, and a client that never searches should not
    // spend them. What sessions then share by cloning this one value is that
    // crawled index.
    let server = InterieurMcpServer::new().context("failed to build the interior client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    tn_mcp_remote::run(
        "tn-interieur-mcp",
        server,
        metrics,
        tn_mcp_remote::PortalReporter::none(),
    )
    .await?;
    Ok(())
}
