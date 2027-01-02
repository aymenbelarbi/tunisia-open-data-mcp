//! Starting a server on whichever transport the environment asked for.
//!
//! # One startup path for all ten binaries
//!
//! `tn-environnement-mcp`, `tn-interieur-mcp` and `tn-ins-mcp` each carried the
//! whole sequence in `main`. `diff` on the three files: the stdio tail is
//! **character-identical across all three but for one string** — eleven lines
//! of serve, wait, log the counters, log the reason — and the `serve_http` block
//! is character-identical between environnement and interieur but for the name.
//! Exactly three things genuinely differed: the constructor, the server's name,
//! and `rustfmt`'s call layout.
//!
//! The five CKAN binaries had that tail once rather than three times, in
//! `tn-ckan-server`'s `runtime.rs` — but *twice within it*, because `serve_stdio`
//! and `serve_remote` were separate entry points that shared everything up to
//! the transport. So the same eleven lines existed in four places across two
//! crates, and the drift had already started: the three binaries logged
//! `"tn-ins-mcp stopped"` as a message while the CKAN five logged `"stopped"`
//! with the name as a field, so no query could count both.
//!
//! [`run`] is now the only one of them. `tn-ckan-server`'s runtime keeps what is
//! genuinely CKAN's — the portal registry, capability drift, the pinned
//! certificate — and hands the built server here.
//!
//! # Why here, in a crate named "remote"
//!
//! Because the choice between transports already lives here.
//! [`Transport::from_env`] is this crate's, and all ten binaries call it —
//! including in stdio mode, where it is the thing that decides they stay there.
//! A crate that owns "which transport was asked for" is the right place for
//! "and here is how you run on it".
//!
//! # What is deliberately *not* here
//!
//! **The pinned-certificate check.** It stays in `tn-ckan-server`'s runtime,
//! which looks like the missing-dispatch defect this repository has fixed twice
//! — the same check running in five binaries and not the other three. It is not.
//! `tn_http`'s `TLS_DECISION` gives `TlsProfile::Pinned` to exactly one host,
//! `catalog.data.gov.tn`, which is a CKAN portal; the three non-CKAN servers
//! contact `opendata.interieur.gov.tn`, `www.environnement.gov.tn` and
//! `dataportal.ins.tn`, and not one of them ever receives that certificate.
//! Hoisting the check here would make three servers warn about the expiry of a
//! pin they do not use — a drift signal that can only ever be noise, in a family
//! where the signals are supposed to mean something.
//!
//! **Building the server.** [`run`] takes one already built, because that is
//! where the callers genuinely differ: `new()` is synchronous for the two
//! crawlers, `with_disk_cache()` is `async` for INS, the CKAN server needs a
//! connected registry first, and the error types are `CrawlError`, `InsError`
//! and `CkanError`. Absorbing that would mean a generic parameter and a closure
//! to hide two lines.
//!
//! **Installing the logging subscriber.** `tn_observability::init()` has to run
//! before anything logs, and a server constructor may log while it is being
//! built. It stays in `main`, on the first line, where it can be seen.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::service::ServerInitializeError;
use rmcp::transport::{stdio, stdio_pipes};
use tn_observability::{DriftSignal, Metrics};

use crate::config::{ConfigError, RemoteConfig, Transport};
use crate::health::PortalReporter;
use crate::serve::{RemoteError, serve_http};
use crate::stdio_session::{Ended, Settings};

/// What can go wrong between a built server and a served one.
///
/// As a type, a caller can tell a rejected configuration from a transport that would not
/// start.
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    /// Remote mode was asked for and its configuration was rejected.
    ///
    /// Usually a missing or too-short token. Fatal on purpose: a remote server
    /// that came up unauthenticated is the failure this crate exists to prevent.
    #[error("remote mode configuration")]
    Config(#[from] ConfigError),

    /// A setting of stdio mode was rejected.
    #[error("stdio mode configuration")]
    StdioConfig(#[source] ConfigError),

    /// `TN_RELAY_URL` or the relay's token cannot be used, in either mode.
    ///
    /// Fatal, because the operator who set them expects Tunisian sites to be read from
    /// abroad, and would otherwise learn from failing tool calls that they are not.
    #[error("relay configuration")]
    Relay(#[from] tn_http::RelaySettingsError),

    /// The Streamable HTTP service failed.
    #[error("the Streamable HTTP service failed")]
    Remote(#[from] RemoteError),

    /// The stdio transport could not be established.
    ///
    /// Boxed because `ServerInitializeError` is 368 bytes against 40 for the
    /// next largest variant, and every `Result` in this module would otherwise
    /// carry that much for the failure that happens least.
    #[error("could not start the MCP service over stdio")]
    Stdio(#[from] Box<ServerInitializeError>),

    /// The service task failed while running.
    #[error("the MCP service failed while running")]
    Serving(#[from] tokio::task::JoinError),
}

/// Fail now if remote mode is asked for and its configuration is unusable, or if a relay is
/// configured with settings that cannot work (`TN_RELAY_URL`, ADR-0039).
///
/// [`run`] reads the configuration itself, so a caller that goes straight there
/// does not need this. It exists for callers that spend something expensive
/// *before* they call `run`: `tn-ckan-server` opens four portal handshakes
/// building its registry, and a missing token is knowable at line one. Failing
/// after those handshakes wastes the portals' capacity to tell an operator
/// something that was already true when the process started.
///
/// Reading the environment twice is deliberate and cheap. The alternative —
/// returning a `RemoteConfig` for the caller to thread through — would put a
/// remote-mode value in the hands of every stdio caller.
///
/// # Errors
///
/// [`StartupError::Relay`] for the relay's settings, in both modes, and
/// [`StartupError::Config`] if, and only if, `TN_MCP_TRANSPORT` asks for HTTP and the
/// rest of the configuration will not support it.
pub fn preflight() -> Result<(), StartupError> {
    tn_http::RelaySettings::from_env()?;
    // Decided without `from_env`, which warns about an unrecognised value: the serve path
    // reads it again and warns once there (#298).
    if Transport::decide(std::env::var("TN_MCP_TRANSPORT").ok().as_deref()) == Transport::Http {
        RemoteConfig::from_env()?;
    }
    Ok(())
}

/// Serve `server` over stdio, or over Streamable HTTP if the environment says
/// so, until the client disconnects or a shutdown signal arrives.
///
/// `metrics` is taken as a parameter rather than read from `server`: all four
/// server types expose the same `metrics() -> &Arc<Metrics>` inherent method,
/// but there is no trait saying so, and inventing one to share three lines
/// would cost more than it saves. The caller clones the `Arc` it already has.
///
/// `portals` is what the readiness probe reports in remote mode, read each time
/// it is asked, and is ignored over stdio, where there is no probe to answer.
/// The three single-portal servers pass [`PortalReporter::none`]: a one-element
/// list would present liveness as if it were a choice between portals, and
/// readiness deliberately does not gate on portal availability in either case.
///
/// # One prototype, cloned per session
///
/// In remote mode the server value is cloned once per session rather than
/// rebuilt. Every one of these servers keeps its state behind `Arc`, so clones
/// *share* it — the portal registry, the crawled index, the discovered workbook
/// list, the 2.3 MB indicator dictionary — where rebuilding would give each
/// connecting client a cold cache and send a ministry website the same requests
/// again.
///
/// # Errors
///
/// [`StartupError`], which distinguishes a rejected configuration from a transport
/// failure. Each mode reads its own settings and not the other's.
///
/// # It may not return
///
/// Over stdio, a program that still has answers unfinished `TN_MCP_STDIO_EOF_GRACE_SECS`
/// after its input ended exits here with status 0. So does one that gave up a ping its
/// client was not reading, and one whose client left too many pings unanswered.
/// `stdio_session.rs` has the reason.
pub async fn run<S>(
    name: &'static str,
    server: S,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
) -> Result<(), StartupError>
where
    S: ServerHandler + Clone + Send + Sync + 'static,
{
    // Before the announcement, so that a server which will not start does not
    // first log that it is starting. Cheap, and a no-op outside remote mode.
    // `tn-ckan-server` has already called this, further back, to avoid spending
    // four portal handshakes on the way to the same refusal.
    preflight()?;

    // Every binary, not only the CKAN ones: `*.interieur.gov.tn` is on the pinned TLS
    // profile too, and a pin that expires unnoticed takes each of them offline (#205).
    check_pinned_certificate(&metrics);

    // This crate's version, not the binary's. They are the same string: every
    // manifest in the workspace takes `version.workspace = true`, and
    // `tn-ckan-server`'s runtime has reported it this way for five of these
    // eight binaries since M2.
    tn_observability::log_startup(name, env!("CARGO_PKG_VERSION"));

    // stdio unless asked otherwise, and an unrecognised value falls back to
    // stdio — the mode that cannot be exposed to a network by accident.
    if Transport::from_env() == Transport::Http {
        // Read before binding anything. A caller that spent portal handshakes
        // getting here should have called `preflight` first; this is the read
        // that actually configures the server.
        let config = RemoteConfig::from_env()?;
        serve_http(name, &config, metrics, portals, move || Ok(server.clone())).await?;
        return Ok(());
    }

    let settings =
        Settings::resolve(|key| std::env::var(key).ok()).map_err(StartupError::StdioConfig)?;

    // Over stdio only, tool calls have a rate (#530): over HTTP the edge charges every
    // request to its caller's bucket.
    tn_observability::PROCESS_ADMISSION.serve_stdio();

    // On the reactor where the streams are pipes or sockets, so a message costs no hand-off
    // to the blocking pool (#514). `stdio` says what that covers and what it changes.
    let streams = crate::stdio::choose(crate::stdio::Mode::from_env());
    tracing::debug!(streams = streams.label(), server = name, "standard streams");
    // `restore` puts a socket back as it was found, once serving has ended. The type is
    // written out because outside Linux no arm holds a value that would fix it.
    let (ended, restore): (_, Option<crate::stdio::Restore>) = match streams {
        #[cfg(target_os = "linux")]
        crate::stdio::Streams::Sockets(sockets) => (
            crate::stdio_session::serve(server, sockets.reader, sockets.writer, settings).await,
            Some(sockets.restore),
        ),
        crate::stdio::Streams::Library => {
            let (reader, writer) = stdio_pipes();
            (
                crate::stdio_session::serve(server, reader, writer, settings).await,
                None,
            )
        }
        crate::stdio::Streams::Blocking(_) => {
            let (reader, writer) = stdio();
            (
                crate::stdio_session::serve(server, reader, writer, settings).await,
                None,
            )
        }
    };
    let ended = ended?;

    // The export path for stdio mode: there is no port to scrape, so the
    // counters are logged once on the way out. A session that answered two
    // hundred calls should not take its latency distribution to the grave.
    metrics.log_snapshot();
    match ended {
        Ended::ByItself {
            reason,
            unanswered_pings,
            must_exit,
        } => {
            tracing::info!(?reason, unanswered_pings, server = name, "stopped");
            if must_exit {
                drop(restore);
                std::process::exit(0)
            }
            Ok(())
        }
        Ended::OutOfTime { unanswered_pings } => {
            tracing::info!(
                unanswered_pings,
                server = name,
                "stopped: the time to finish what was in progress is up"
            );
            // `exit` runs no destructor, and this one is owed to whoever shares the socket.
            drop(restore);
            std::process::exit(0)
        }
    }
}

/// Warn if the vendored Sectigo intermediate is nearing expiry.
///
/// It expires in 2036, so this should never fire. It is here because a pin that expires
/// unnoticed takes every host on the pinned TLS profile offline at the same moment, with a
/// TLS error that looks like the portal's fault rather than ours. Called by [`run`], so
/// each of the ten binaries checks it at startup.
pub fn check_pinned_certificate(metrics: &Metrics) {
    signal_pinned_certificate(
        metrics,
        tn_http::pinned_certificate_remaining_life(),
        tn_http::pinned_certificate_expiring_soon(),
    );
}

/// [`check_pinned_certificate`] over a given outcome, so a test can feed it a pin that is
/// about to expire or has.
fn signal_pinned_certificate(
    metrics: &Metrics,
    remaining: Result<std::time::Duration, tn_http::HttpError>,
    expiring_soon: bool,
) {
    match remaining {
        Ok(remaining) if expiring_soon => {
            DriftSignal::PinnedCertificateExpiring {
                days_remaining: remaining.as_secs() / (24 * 60 * 60),
            }
            .emit(metrics);
        }
        Ok(_) => {}
        Err(e) => {
            // Already expired. `tn-http` reports this as an error rather than a warning,
            // and it is actionable: replace the asset.
            tracing::error!(error = %e, "the pinned intermediate is no longer valid");
            DriftSignal::PinnedCertificateExpiring { days_remaining: 0 }.emit(metrics);
        }
    }
}

#[cfg(test)]
mod pinned_certificate_tests {
    #![allow(clippy::expect_used)]

    use std::time::Duration;

    use super::*;

    #[test]
    fn a_healthy_pin_is_silent() {
        let metrics = Metrics::new();
        check_pinned_certificate(&metrics);
        assert_eq!(metrics.snapshot().drift_signals, 0);
    }

    #[test]
    fn an_expiring_or_expired_pin_is_a_drift_signal() {
        let metrics = Metrics::new();
        signal_pinned_certificate(&metrics, Ok(Duration::from_secs(5 * 86_400)), true);
        assert_eq!(metrics.snapshot().drift_signals, 1);
        signal_pinned_certificate(
            &metrics,
            Err(tn_http::HttpError::PinnedCertificate("expired".to_owned())),
            true,
        );
        assert_eq!(metrics.snapshot().drift_signals, 2);
    }

    /// The interior binary starts through `run`, which makes the check: shown by the
    /// source, because `run` binds a transport and cannot be called from a test.
    #[test]
    fn run_makes_the_check_for_every_binary() {
        let source = include_str!("runtime.rs");
        let run = source.split("pub async fn run<S>(").nth(1).expect("run");
        let body = run.split("\n}\n").next().expect("body");
        assert!(body.contains("check_pinned_certificate(&metrics);"));
    }
}
