//! MCP server for agriculture, water resources and fisheries.
//!
//! By far the best row-query coverage in the family — 284 of 455 sampled resources are
//! DataStore-active, against 215 of 5,241 nationally. Climate station readings update hourly.
//!
//! One of four single-portal binaries. They exist for debugging and specialist
//! installs — most users should run the bundled `tn-opendata-mcp`, which serves
//! all of them. When one portal is down its error names a portal the caller can try instead;
//! nothing re-runs the call there (failure semantics in `docs/01-program/COMPATIBILITY.md`).
//!
//! Everything of substance is in `tn-ckan-server`. This binary chooses a portal.

use anyhow::Result;
use tn_ckan_server::{PortalId, init_tracing, run_binary};

fn main() -> Result<()> {
    init_tracing();
    run_binary("tn-agridata-mcp", &[PortalId::Agridata])?;
    Ok(())
}
