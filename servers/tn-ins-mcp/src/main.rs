//! MCP server for Tunisia's National Institute of Statistics.
//!
//! Unlike the four CKAN portals this is a Prognoz BI platform speaking plain
//! XML over HTTP — no JSON, no REST, no WSDL, and **no HTTPS**: port 443 resets.
//!
//! It exposes the catalogue, the indicator dictionary and the observations
//! themselves.

//!
//! Everything of substance is in `tn-ins-client` and `tn-mcp-remote`. This
//! binary builds a client and hands it over.

use anyhow::{Context as _, Result};
use tn_ins_client::InsMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    // `--version` and `--help` answer and stop, before logging or anything else is set up.
    if tn_mcp_remote::answer_info_flag(
        "tn-ins-mcp",
        "A read-only MCP server over the National Institute of Statistics (INS) data portal.",
        &[(
            "TN_INS_CACHE_DIR",
            "a directory that keeps the cube catalogue across restarts; unset, the catalogue is kept in memory",
        )],
    ) {
        return Ok(());
    }
    // Always stderr: stdout carries the JSON-RPC stream. Before anything else,
    // because building the client below may log.
    tn_observability::init();

    // No startup fetch: the catalogue is 67 KB and the indicator dictionary
    // 2.3 MB, and this portal is slow. Fetching lazily on first use keeps
    // startup instant and costs nothing if the client never asks. What sessions
    // then share by cloning this one value is that 2.3 MB dictionary, from a
    // portal that takes 40 seconds to send it.
    let server = InsMcpServer::with_disk_cache()
        .await
        .context("failed to build the INS client")?;
    let metrics = std::sync::Arc::clone(server.metrics());

    tn_mcp_remote::run(
        "tn-ins-mcp",
        server,
        metrics,
        tn_mcp_remote::PortalReporter::none(),
    )
    .await?;
    Ok(())
}
