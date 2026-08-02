//! Starting a server over stdio.
//!
//! Lives here rather than in each binary so that `servers/` stays what
//! `dependency-matrix.md` says it is: thin binaries. Five copies of a startup
//! sequence is five places for the degradation rules to drift.

use std::sync::Arc;

use rmcp::ServiceExt as _;
use rmcp::transport::stdio;

use crate::profile::PortalId;
use crate::registry::PortalRegistry;
use crate::server::CkanMcpServer;

/// Connect to `portals`, then serve MCP over stdio until the client
/// disconnects.
///
/// Portals that do not answer are degraded rather than fatal — see
/// [`PortalRegistry::connect`]. If *none* answers the server still starts, so
/// `list_portals` can report why; an operator gets a diagnosis instead of an
/// exit code.
///
/// # Errors
///
/// Only if the stdio transport itself cannot be established, or the service
/// fails while running. An unreachable portal is not an error here.
pub async fn serve_stdio(
    name: &'static str,
    portals: &[PortalId],
) -> Result<(), Box<dyn std::error::Error>> {
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        server = name,
        "starting"
    );

    let registry = Arc::new(PortalRegistry::connect(portals).await);
    if registry.available_count() == 0 {
        tracing::error!("no portal answered at startup; serving diagnostics only");
    }

    let service = CkanMcpServer::new(name, registry).serve(stdio()).await?;
    let reason = service.waiting().await?;
    tracing::info!(?reason, server = name, "stopped");
    Ok(())
}

/// Install the standard logging setup.
///
/// Diagnostics go to **stderr**: stdout carries the JSON-RPC stream, and a
/// stray log line there corrupts the protocol.
pub fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
