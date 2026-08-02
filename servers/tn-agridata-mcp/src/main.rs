//! MCP server for agriculture, water resources and fisheries.
//!
//! By far the best row-query coverage in the family — 284 of 455 sampled resources are
//! DataStore-active, against 73 of 971 nationally. Climate station readings update hourly.
//!
//! One of four single-portal binaries. They exist for debugging and specialist
//! installs — most users should run the bundled `tn-opendata-mcp`, which serves
//! all four and can fall back between them when one is down.
//!
//! Everything of substance is in `tn-ckan-server`. This binary chooses a portal.

use anyhow::Result;
use tn_ckan_server::{PortalId, init_tracing, serve_stdio};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    serve_stdio("tn-agridata-mcp", &[PortalId::Agridata])
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
}
