//! Connecting to the portals, then handing the server to the shared runtime.
//!
//! Lives here rather than in each binary so that `servers/` stays what
//! `dependency-matrix.md` says it is: thin binaries. Five copies of a startup
//! sequence is five places for the degradation rules to drift.
//!
//! # What is left here, and what moved
//!
//! This used to be two entry points, `serve_stdio` and `serve_remote`, which
//! agreed on everything except their last four lines. Those last lines were also
//! in `tn-environnement-mcp`, `tn-interieur-mcp` and `tn-ins-mcp`, so the same
//! serve-wait-snapshot-log tail existed four times across two crates — and had
//! begun to disagree. They are now [`tn_mcp_remote::run`], which also owns the
//! choice between transports, so the five binaries no longer make it themselves.
//!
//! What stays is the part that is actually about CKAN: connecting to a set of
//! portals in the background and degrading rather than failing, capability
//! drift against the last run, and the pinned intermediate — which is pinned for
//! `catalog.data.gov.tn`, a portal only these binaries contact.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use tn_ckan_client::Capabilities;
use tn_observability::{Baseline, Metrics};

use crate::profile::{PortalId, PortalProfile};
use crate::registry::{OnAvailable, PortalRegistry, Watchers};
use crate::server::CkanMcpServer;

/// Start connecting to `portals`, then serve MCP on whichever transport the
/// environment asked for, until the client disconnects or a shutdown signal
/// arrives.
///
/// The portals are connected to in the background, so `initialize` and
/// `tools/list` are answered at once whatever the portals are doing. Until
/// 2026-12-07 this awaited every portal's handshake first, and with one portal
/// unreachable the bundled server said nothing for 53 s after launch. A portal
/// that does not answer is degraded rather than fatal, and is checked again
/// every five minutes — see [`PortalRegistry::start`]. If *none* answers the
/// server still serves, so `list_portals` can report why; an operator gets a
/// diagnosis instead of an exit code. That is the one failure this function
/// deliberately does not have.
///
/// Remote mode is a second transport, never a replacement: `TRANSPORTS.md`
/// keeps stdio as the default and the primary install story, and a local user
/// should never have to know it exists.
///
/// # Errors
///
/// If the stdio transport cannot be established or the service fails while
/// running; and, in remote mode only, if the configuration is rejected or the
/// address cannot be bound. A missing or weak token is worth refusing to start
/// over — a remote server that came up unauthenticated is the failure that
/// whole path guards against — and it is reported *before* the portals are
/// contacted, so four handshakes are not started for a server that will not
/// serve.
pub async fn serve(
    name: &'static str,
    portals: &[PortalId],
) -> Result<(), tn_mcp_remote::StartupError> {
    // Before touching the network, and a no-op unless remote mode was asked
    // for. See `tn_mcp_remote::preflight`.
    tn_mcp_remote::preflight()?;

    // The pinned-certificate expiry check is `tn_mcp_remote::run`'s, for every binary.
    let metrics = Arc::new(Metrics::new());

    let registry = Arc::new(PortalRegistry::start_watched(
        portals,
        watchers_for(&metrics),
    ));

    // Read each time the readiness probe asks, because the statuses change.
    let health = {
        let registry = Arc::clone(&registry);
        tn_mcp_remote::PortalReporter::new(move || {
            registry
                .snapshot()
                .into_iter()
                .map(|portal| tn_mcp_remote::PortalHealth {
                    id: portal.profile.id.to_string(),
                    available: portal.status.is_available(),
                    checked_at: portal.checked_at,
                })
                .collect()
        })
    };

    // One prototype, cloned per session rather than rebuilt. Every field behind
    // it is an `Arc`, so clones share the registry, the parsed-file cache and
    // the counters — whereas rebuilding would give each session a cold cache
    // and re-fetch the same spreadsheet for every client.
    let server = CkanMcpServer::with_metrics(name, registry, Arc::clone(&metrics));

    tn_mcp_remote::run(name, server, metrics, health).await?;
    Ok(())
}

/// Run [`serve`] on a runtime of its own until it ends, then shut the runtime
/// down without waiting long for what is still running. What each CKAN binary's
/// `main` calls.
///
/// # Why the runtime is not simply dropped
///
/// Dropping it — which is what `#[tokio::main]` does on the way out — joins the
/// blocking pool, and the portal checks run in the background resolve host names
/// there. On a network that drops DNS queries a check still resolving held the
/// process open for the resolver's timeout after its session had ended, so the
/// README's piped check printed its answer only then. Found by review on
/// 2026-12-08; not covered by a test, because no test here can make a resolver
/// hang.
///
/// # Errors
///
/// [`RunError`]: as [`serve`], plus a runtime that could not be built.
pub fn run_binary(name: &'static str, portals: &[PortalId]) -> Result<(), RunError> {
    // `--version` and `--help`: answer and stop, before anything is built (DOC-27, #451).
    let about = format!(
        "A read-only MCP server over {} Tunisian open-data portal{} (CKAN).",
        portals.len(),
        if portals.len() == 1 { "" } else { "s" }
    );
    if tn_mcp_remote::answer_info_flag(name, &about, &[]) {
        return Ok(());
    }
    // A re-run of this executable to parse one legacy XLS or PDF file: do that and nothing
    // else (#369).
    if tn_tabular::isolation::run_worker_if_requested() {
        return Ok(());
    }
    tn_tabular::isolation::enable_worker_isolation();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(RunError::Runtime)?;
    let served = runtime.block_on(serve(name, portals));
    runtime.shutdown_timeout(std::time::Duration::from_secs(1));
    Ok(served?)
}

/// Why a CKAN binary stopped with an error.
///
/// A type of its own, with its causes as sources, so a `main` returning
/// `anyhow::Result` takes it with `?` and prints every cause. The five `main`s used
/// to flatten the error with `anyhow!("{e}")`, which kept only the top line, so a
/// rejected token was reported as "remote mode configuration" and nothing more
/// (CODE-10).
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The async runtime could not be built.
    #[error("could not start the async runtime")]
    Runtime(#[source] std::io::Error),
    /// Starting or running the MCP service failed.
    #[error(transparent)]
    Startup(#[from] tn_mcp_remote::StartupError),
}

/// What the registry tells this server's `metrics`: its clients' retries and the
/// failures that stood (CODE-09), and each portal's capabilities when it answers a check.
///
/// A function of its own so a test can check what `serve` wires. The portal clients make
/// most of a CKAN server's requests, and nothing else connects them to the counters.
fn watchers_for(metrics: &Arc<Metrics>) -> Watchers {
    let transport: Arc<dyn tn_http::TransportObserver> = metrics.clone();
    Watchers {
        on_available: capability_drift(metrics),
        transport: Some(transport),
    }
}

/// Compare each portal's CKAN extensions against the last run, as it is found
/// available.
///
/// Only *available* portals are observed. Recording an unreachable portal as
/// having no extensions would fire a false "everything was removed" now and a
/// false "everything was added" when it came back — training an operator to
/// ignore precisely the signal that matters. A portal that was down at startup
/// is observed when it comes back, which before 2026-12-07 it never was.
///
/// `None` when there is no state directory to keep a baseline in.
fn capability_drift(metrics: &Arc<Metrics>) -> Option<OnAvailable> {
    let Some(path) = Baseline::default_path() else {
        tracing::debug!(
            "no state directory; set TN_DRIFT_BASELINE to detect capability drift across restarts"
        );
        return None;
    };
    // Whether the operator said, for this run, that a reported change is expected and is to
    // become the baseline. Anything else leaves it reported at every start (#240).
    let accepting = std::env::var("TN_DRIFT_ACCEPT").is_ok_and(|v| !v.is_empty() && v != "0");
    Some(drift_observer(path, accepting, Arc::clone(metrics)))
}

/// Compares what each portal reports with the baseline at `path`.
fn drift_observer(path: std::path::PathBuf, accepting: bool, metrics: Arc<Metrics>) -> OnAvailable {
    // A change is reported once per process, not at every five-minute re-check: the baseline
    // keeps the accepted value, so the comparison would differ every time.
    let reported: Arc<Mutex<BTreeSet<String>>> = Arc::default();

    Arc::new(
        move |profile: &PortalProfile, capabilities: &Capabilities| {
            // The open pages do not say which extensions a portal runs, so the list here is the
            // recorded one. Against a baseline from before ADR-0040 it would be a change the
            // portal never made, reported at every start.
            if profile.reads_open_routes() {
                return;
            }
            let portal = profile.id.to_string();
            let extensions = capabilities.extensions.clone();
            let (metrics, path, reported) =
                (Arc::clone(&metrics), path.clone(), Arc::clone(&reported));
            // The portals' first checks finish together, in this and in the other CKAN
            // binaries, and each observation reads and rewrites one shared file:
            // `Baseline::update` takes an advisory file lock around it so none loses
            // another's keys. It does blocking file I/O and may wait for that lock, so it
            // runs on the blocking pool, off the async worker that called us.
            let work = move || {
                observe_portal(&path, &portal, &extensions, accepting, &reported, &metrics);
            };
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => {
                    runtime.spawn_blocking(work);
                }
                Err(_) => work(),
            }
        },
    )
}

/// Compare one portal's extension list with the baseline at `path`, under the baseline's lock,
/// and report a change the first time this process sees it. With `accepting`, the change is
/// also recorded as the new baseline.
pub(crate) fn observe_portal(
    path: &std::path::Path,
    portal: &str,
    extensions: &[String],
    accepting: bool,
    reported: &Mutex<BTreeSet<String>>,
    metrics: &Metrics,
) {
    let updated = Baseline::update(path, |baseline| {
        let signal = baseline.observe_capabilities(portal, extensions);
        if signal.is_some() && accepting {
            baseline.accept_capabilities(portal, extensions);
        }
        signal
    });
    match updated {
        Ok(Some(signal)) => {
            let first_time = reported
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(portal.to_owned());
            if first_time {
                signal.emit(metrics);
            }
        }
        Ok(None) => {}
        // Not fatal, and not silent. A baseline that cannot be read or written
        // means drift is not being detected, which looks exactly like a portal
        // that never changes.
        Err(e) => tracing::warn!(
            error = %e,
            "could not update the drift baseline; drift is not being detected"
        ),
    }
}

/// Install the standard logging setup.
///
/// Diagnostics go to **stderr**: stdout carries the JSON-RPC stream, and a
/// stray log line there corrupts the protocol. The setup itself now lives in
/// `tn-observability` so that all ten binaries share one; this re-export
/// keeps the call site in each `main` unchanged.
pub use tn_observability::init as init_tracing;

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    /// What an operator sees across starts (#240): a change is reported once per process, is
    /// reported again by the next start, and stops only when a start accepts it.
    #[test]
    fn a_change_is_reported_once_a_process_again_next_start_and_until_accepted() {
        let directory =
            std::env::temp_dir().join(format!("tn-drift-runtime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("baseline.json");
        let metrics = Metrics::new();
        let extensions = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let start = |accepting: bool, list: &[&str]| {
            // A new process: its own record of what it has reported.
            let reported = Mutex::new(BTreeSet::new());
            for _recheck in 0..3 {
                observe_portal(
                    &path,
                    "datagovtn",
                    &extensions(list),
                    accepting,
                    &reported,
                    &metrics,
                );
            }
            metrics.snapshot().drift_signals
        };
        assert_eq!(
            start(false, &["scheming", "spatial"]),
            0,
            "first sight is not drift"
        );
        assert_eq!(
            start(false, &["scheming"]),
            1,
            "reported once, not at every re-check"
        );
        assert_eq!(
            start(false, &["scheming"]),
            2,
            "and again at the next start"
        );
        assert_eq!(
            start(true, &["scheming"]),
            3,
            "reported one last time, and accepted"
        );
        assert_eq!(start(false, &["scheming"]), 3, "silent once accepted");
        std::fs::remove_dir_all(&directory).ok();
    }

    /// The culture catalogue's extensions come from the recorded list, not from the portal, so
    /// a baseline kept from the time it was asked says nothing about it.
    #[test]
    fn a_portal_that_does_not_say_its_extensions_is_not_compared() {
        let directory = std::env::temp_dir().join(format!("tn-drift-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("baseline.json");
        let metrics = Arc::new(Metrics::new());
        let reports = |id: crate::PortalId, extension: &str| {
            let observe = drift_observer(path.clone(), false, Arc::clone(&metrics));
            let capabilities = Capabilities {
                extensions: vec![extension.to_owned()],
                ..Capabilities::default()
            };
            observe(&PortalProfile::of(id), &capabilities);
            metrics.snapshot().drift_signals
        };
        assert_eq!(reports(crate::PortalId::Openculture, "pages"), 0);
        assert_eq!(reports(crate::PortalId::Openculture, "datastore"), 0);
        // The same change on a portal that is asked is reported.
        assert_eq!(reports(crate::PortalId::DataGovTn, "pages"), 0);
        assert_eq!(reports(crate::PortalId::DataGovTn, "datastore"), 1);
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn the_portal_clients_report_to_the_servers_counters() {
        // A review finding on CODE-09: the per-server tests covered the caches and the
        // download clients, and nothing failed if `serve` stopped handing its counters
        // to the registry, whose clients make most of the requests.
        let metrics = Arc::new(Metrics::new());
        let transport = watchers_for(&metrics)
            .transport
            .expect("the portal clients are watched");
        let failed = tn_http::HttpError::UpstreamServerError {
            host: "catalog.data.gov.tn".to_owned(),
            status: 503,
            attempts: 5,
        };
        transport.retrying("catalog.data.gov.tn", 1, &failed);
        transport.gave_up("catalog.data.gov.tn", &failed);

        let counted = metrics.snapshot();
        assert_eq!(
            (counted.upstream_retries, counted.upstream_failures),
            (1, 1)
        );
    }
}
