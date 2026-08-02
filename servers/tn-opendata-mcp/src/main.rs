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
//! Transport is stdio; Streamable HTTP arrives with remote mode (M6).

use anyhow::Result;
use tn_ckan_server::{PortalId, init_tracing, serve_stdio};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    serve_stdio("tn-opendata-mcp", &PortalId::ALL)
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
}
