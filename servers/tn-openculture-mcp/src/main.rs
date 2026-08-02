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
use tn_ckan_server::{PortalId, init_tracing, serve_stdio};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    serve_stdio("tn-openculture-mcp", &[PortalId::Openculture])
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))
}
