//! MCP server for the geography of Tunisia.
//!
//! Everything of substance is in `tn-geo-server` and `tn-mcp-remote`. This binary builds a server
//! and hands it over.

use anyhow::{Context as _, Result};
use tn_geo_server::GeoMcpServer;

const NAME: &str = "tn-geo-mcp";

fn main() -> Result<()> {
    // `--version` and `--help` answer and stop, before logging or anything else is set up.
    if tn_mcp_remote::answer_info_flag(
        NAME,
        "A read-only MCP server for the geography of Tunisia: its governorates, delegations and \
         sectors by name or code, and the unit a point is in.",
        &[],
    ) {
        return Ok(());
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("failed to start the runtime")?;
    let served = runtime.block_on(serve());
    // A blocking task that never returns must not keep a stopped program alive.
    runtime.shutdown_timeout(std::time::Duration::from_secs(1));
    served
}

async fn serve() -> Result<()> {
    // Always stderr: stdout carries the JSON-RPC stream.
    tn_observability::init();

    let server = GeoMcpServer::new();
    let metrics = std::sync::Arc::clone(server.metrics());
    tn_mcp_remote::run(NAME, server, metrics, tn_mcp_remote::PortalReporter::none()).await?;
    Ok(())
}
