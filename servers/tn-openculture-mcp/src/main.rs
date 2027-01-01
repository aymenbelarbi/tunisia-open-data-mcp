//! MCP server for culture.
//!
//! Serves no HTTPS at all — port 443 resets — so every request and response crosses the
//! network unauthenticated. Results carry a plaintext-transport caveat saying so.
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
    run_binary("tn-openculture-mcp", &[PortalId::Openculture])?;
    Ok(())
}
