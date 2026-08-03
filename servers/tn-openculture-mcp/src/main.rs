//! MCP server for culture.
//!
//! Serves no HTTPS at all — port 443 resets — so every request and response crosses the
//! network unauthenticated. Results carry a plaintext-transport caveat saying so.
//!
//! One of four single-portal binaries. They exist for debugging and specialist
//! installs — most users should run the bundled `tn-opendata-mcp`, which serves
//! all four and can fall back between them when one is down.
//!
//! Everything of substance is in `tn-ckan-server`. This binary chooses a portal.

use anyhow::Result;
use tn_ckan_server::{PortalId, Transport, init_tracing, serve_remote, serve_stdio};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    // stdio unless asked otherwise, and an unrecognised value falls back to
    // stdio — the mode that cannot be exposed to a network by accident.
    match Transport::from_env() {
        Transport::Stdio => serve_stdio("tn-openculture-mcp", &[PortalId::Openculture]).await,
        Transport::Http => serve_remote("tn-openculture-mcp", &[PortalId::Openculture]).await,
    }
    .map_err(|e| anyhow::anyhow!("{e}"))
}
