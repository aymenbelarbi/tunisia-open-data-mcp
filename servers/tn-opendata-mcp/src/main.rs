//! Bundled MCP server for the Tunisian government open-data portals.
//!
//! This is the default artifact, serving all four CKAN portals from one
//! process. That matters beyond convenience: because the national catalog
//! harvests the sector portals, a bundled server can answer from a sibling when
//! one portal is down, which a single-portal binary cannot.
//!
//! The four per-portal binaries exist for debugging and specialist installs.
//!
//! Everything of substance is in `tn-ckan-server`. This binary chooses portals.
//!
//! Transport is stdio by default. Set `TN_MCP_TRANSPORT=http` for
//! Streamable HTTP; see `docs/04-ops-reference/DEPLOYMENT.md`.

use anyhow::Result;
use tn_ckan_server::{PortalId, Transport, init_tracing, serve_remote, serve_stdio};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    // stdio unless asked otherwise, and an unrecognised value falls back to
    // stdio — the mode that cannot be exposed to a network by accident.
    match Transport::from_env() {
        Transport::Stdio => serve_stdio("tn-opendata-mcp", &PortalId::ALL).await,
        Transport::Http => serve_remote("tn-opendata-mcp", &PortalId::ALL).await,
    }
    .map_err(|e| anyhow::anyhow!("{e}"))
}
