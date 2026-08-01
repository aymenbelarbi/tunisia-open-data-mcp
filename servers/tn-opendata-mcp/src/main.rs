//! Bundled MCP server for the Tunisian government open-data portals.
//!
//! This is the default artifact. Portal-specific binaries exist for debugging
//! and specialist installs, but most users should run this one.
//!
//! Transport is stdio; Streamable HTTP arrives with remote mode (M6).

use anyhow::Result;

fn init_tracing() {
    // Logs go to stderr: stdout carries the JSON-RPC stream and must not be
    // polluted by diagnostics.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "tn-opendata-mcp starting"
    );

    // Portal registry and tool surface land in M3. Until then the binary builds
    // and runs but serves nothing, which is the honest state of the workspace.
    tracing::warn!("no portals are wired yet — see milestone M3");

    Ok(())
}
