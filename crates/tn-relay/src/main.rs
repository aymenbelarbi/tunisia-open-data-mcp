//! The relay's program. What it does is in the library beside it.

use anyhow::{Context as _, Result};
use tn_relay::{Service, Settings, Sites};
use tokio_util::sync::CancellationToken;

const HELP: &str = "\
Reads the Tunisian public sites of the recorded lists for a program that runs abroad.

Usage: tn-relay [--version | --help]

Run it on a machine in Tunisia. It listens on this machine only; a tunnel or a proxy brings
the callers.

  TN_RELAY_CONTACT               required: where a publisher can write, told to every site
  TN_RELAY_TOKENS_FILE           required: one line for each program that may ask, name=token
  TN_RELAY_LISTEN                address and port, 127.0.0.1:8090 by default
  TN_RELAY_REQUESTS_PER_SECOND   for each token, 2 by default, 20 at most
  TN_RELAY_TLS_AT_PROXY          1 when a proxy that ends TLS stands in front, which allows
                                 an address that other machines can reach
  TN_LOG_FORMAT                  json or human; logs go to standard error

docs/06-runbooks/relay.md says how to install it.
";

fn main() -> Result<()> {
    let version = format!("tn-relay {}\n", env!("CARGO_PKG_VERSION"));
    let shown = match std::env::args().nth(1).as_deref() {
        None => None,
        Some("--version" | "-V") => Some(version),
        Some("--help" | "-h") => Some(format!("{version}{HELP}")),
        Some(other) => anyhow::bail!("`{other}` is not an option of tn-relay; see --help"),
    };
    if let Some(text) = shown {
        // A reader that stops early (`--help | head -1`) is no failure.
        let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
        return Ok(());
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("the runtime did not start")?
        .block_on(run())
}

async fn run() -> Result<()> {
    tn_observability::init();
    let settings = Settings::from_env()?;
    let sites = Sites::recorded(&settings.contact).context("a client could not be built")?;
    let listener = tokio::net::TcpListener::bind(settings.listen)
        .await
        .with_context(|| format!("cannot listen on {}", settings.listen))?;
    tracing::info!(
        listen = %settings.listen,
        sites = sites.hosts().count(),
        tokens = settings.tokens.len(),
        "the relay is ready"
    );
    let service = Service::new(sites, &settings.tokens, settings.requests_per_second);
    let stopped = CancellationToken::new();
    tokio::spawn(tn_mcp_remote::reload::watch(
        service.callers(),
        settings.tokens_file,
        tn_mcp_remote::config::TOKEN_RELOAD_INTERVAL,
        stopped.clone(),
    ));
    tn_relay::serve_until(listener, service, tn_mcp_remote::serve::shutdown_signal()).await;
    stopped.cancel();
    Ok(())
}
