//! MCP server for Tunisian public bodies that publish files on their own sites.
//!
//! It reads the Ministry of Finance (the state budget and the public debt), the energy ministry
//! (its monthly report and yearly balances) and the agriculture observatory (wholesale food prices and
//! daily rainfall).
//!
//! Everything of substance is in `tn-publications` and `tn-mcp-remote`. This binary builds a
//! server and hands it over.

use anyhow::{Context as _, Result};
use tn_publications::PublicationsMcpServer;

const NAME: &str = "tn-publications-mcp";

fn main() -> Result<()> {
    // `--version` and `--help` answer and stop, before logging or anything else is set up.
    if tn_mcp_remote::answer_info_flag(
        NAME,
        "A read-only MCP server over Tunisia's state budget and public debt, as the Ministry of \
         Finance publishes them.",
        &[],
    ) {
        return Ok(());
    }
    // A re-run of this executable to parse one legacy XLS file: do that and nothing else (#369).
    if tn_tabular::isolation::run_worker_if_requested() {
        return Ok(());
    }
    tn_tabular::isolation::enable_worker_isolation();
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
    // Always stderr: stdout carries the JSON-RPC stream. Before anything else, because
    // building the client below may log.
    tn_observability::init();

    // Nothing is asked of the ministry at start: a page is read when a table is.
    let server = PublicationsMcpServer::new().context("failed to build the finance client")?;
    let metrics = std::sync::Arc::clone(server.metrics());
    tn_mcp_remote::run(NAME, server, metrics, tn_mcp_remote::PortalReporter::none()).await?;
    Ok(())
}
