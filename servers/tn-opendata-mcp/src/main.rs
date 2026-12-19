//! Bundled MCP server for the Tunisian government open-data portals.
//!
//! This is the default artifact, serving all four CKAN portals from one
//! process. That matters beyond convenience: because the national catalog
//! harvests the sector portals, when one portal is down the error can name the
//! national catalog as a place to try, which a single-portal binary cannot. The
//! server never re-runs the call there itself; the caller does (failure
//! semantics in `docs/01-program/COMPATIBILITY.md`).
//!
//! The four per-portal binaries exist for debugging and specialist installs.
//!
//! Everything of substance is in `tn-ckan-server`. This binary chooses portals.
//!
//! Transport is stdio by default. Set `TN_MCP_TRANSPORT=http` for
//! Streamable HTTP; see `docs/04-ops-reference/DEPLOYMENT.md`.

use anyhow::Result;
use tn_ckan_server::{PortalId, init_tracing, run_binary};

fn main() -> Result<()> {
    init_tracing();
    run_binary("tn-opendata-mcp", &PortalId::ALL)?;
    Ok(())
}
