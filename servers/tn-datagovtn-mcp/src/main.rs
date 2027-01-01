//! MCP server for the national open data catalog.
//!
//! The largest catalog in the family, and the one that harvests the sector portals — so
//! it usually holds a copy of what they publish. Needs the pinned Sectigo intermediate:
//! its certificate chain cannot be built without it.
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
    run_binary("tn-datagovtn-mcp", &[PortalId::DataGovTn])?;
    Ok(())
}
