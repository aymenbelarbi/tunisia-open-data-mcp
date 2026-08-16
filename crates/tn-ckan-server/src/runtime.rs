//! Starting a server over stdio.
//!
//! Lives here rather than in each binary so that `servers/` stays what
//! `dependency-matrix.md` says it is: thin binaries. Five copies of a startup
//! sequence is five places for the degradation rules to drift.

use std::sync::Arc;

use rmcp::ServiceExt as _;
use rmcp::transport::stdio;
use tn_observability::{Baseline, DriftSignal, Metrics};

use crate::profile::PortalId;
use crate::registry::PortalRegistry;
use crate::server::CkanMcpServer;

/// Connect to `portals`, then serve MCP over stdio until the client
/// disconnects.
///
/// Portals that do not answer are degraded rather than fatal — see
/// [`PortalRegistry::connect`]. If *none* answers the server still starts, so
/// `list_portals` can report why; an operator gets a diagnosis instead of an
/// exit code.
///
/// # Errors
///
/// Only if the stdio transport itself cannot be established, or the service
/// fails while running. An unreachable portal is not an error here.
pub async fn serve_stdio(
    name: &'static str,
    portals: &[PortalId],
) -> Result<(), Box<dyn std::error::Error>> {
    tn_observability::log_startup(name, env!("CARGO_PKG_VERSION"));

    let metrics = Arc::new(Metrics::new());
    let registry = Arc::new(PortalRegistry::connect(portals).await);
    if registry.available_count() == 0 {
        tracing::error!("no portal answered at startup; serving diagnostics only");
    }

    check_pinned_certificate(&metrics);
    check_capability_drift(&registry, &metrics);

    let server = CkanMcpServer::with_metrics(name, Arc::clone(&registry), Arc::clone(&metrics));
    let service = server.serve(stdio()).await?;
    let reason = service.waiting().await?;

    // The export path for stdio mode: there is no port to scrape, so the
    // counters are logged once on the way out. A session that answered two
    // hundred calls should not take its latency distribution to the grave.
    metrics.log_snapshot();
    tracing::info!(?reason, server = name, "stopped");
    Ok(())
}

/// Connect to `portals`, then serve MCP over Streamable HTTP.
///
/// Remote mode is a second transport, never a replacement: `TRANSPORTS.md`
/// keeps stdio as the default and the primary install story, and a local user
/// should never have to know this exists.
///
/// # Errors
///
/// If the configuration is rejected — a missing or weak token is the usual
/// reason — or the address cannot be bound. Unlike stdio, both are worth
/// refusing to start over: a remote server that came up unauthenticated is the
/// failure this whole path is guarding against.
pub async fn serve_remote(
    name: &'static str,
    portals: &[PortalId],
) -> Result<(), Box<dyn std::error::Error>> {
    tn_observability::log_startup(name, env!("CARGO_PKG_VERSION"));

    // Read the configuration *before* touching the network. Failing on a
    // missing token after four portal handshakes wastes the portals' capacity
    // to tell an operator something knowable at line one.
    let config = tn_mcp_remote::RemoteConfig::from_env()?;

    let metrics = Arc::new(Metrics::new());
    let registry = Arc::new(PortalRegistry::connect(portals).await);
    if registry.available_count() == 0 {
        tracing::error!("no portal answered at startup; serving diagnostics only");
    }

    check_pinned_certificate(&metrics);
    check_capability_drift(&registry, &metrics);

    let health = registry
        .entries()
        .map(|(profile, status)| tn_mcp_remote::PortalHealth {
            id: profile.id.to_string(),
            available: status.is_available(),
        })
        .collect();

    // One prototype, cloned per session rather than rebuilt. Every field behind
    // it is an `Arc`, so clones share the registry, the parsed-file cache and
    // the counters — whereas rebuilding would give each session a cold cache
    // and re-fetch the same spreadsheet for every client.
    let prototype = CkanMcpServer::with_metrics(name, registry, Arc::clone(&metrics));

    tn_mcp_remote::serve_http(
        name,
        &config,
        metrics,
        health,
        move || Ok(prototype.clone()),
    )
    .await?;
    Ok(())
}

/// Compare each available portal's CKAN extensions against the last startup.
///
/// Only *available* portals are observed. Recording an unreachable portal as
/// having no extensions would fire a false "everything was removed" now and a
/// false "everything was added" when it came back — training an operator to
/// ignore precisely the signal that matters.
fn check_capability_drift(registry: &PortalRegistry, metrics: &Metrics) {
    let Some(path) = Baseline::default_path() else {
        tracing::debug!(
            "no state directory; set TN_DRIFT_BASELINE to detect capability drift across restarts"
        );
        return;
    };

    let mut baseline = match Baseline::load(&path) {
        Ok(baseline) => baseline,
        Err(e) => {
            // Not fatal, and not silent. A baseline that fails to load means
            // no drift will ever be reported, which looks exactly like a
            // portal that never changes.
            tracing::warn!(error = %e, "could not read the drift baseline; drift is not being detected");
            return;
        }
    };

    for (profile, status) in registry.entries() {
        if let Some(capabilities) = status.capabilities()
            && let Some(signal) =
                baseline.observe_capabilities(&profile.id.to_string(), &capabilities.extensions)
        {
            signal.emit(metrics);
        }
    }

    if let Err(e) = baseline.save(&path) {
        tracing::warn!(error = %e, "could not write the drift baseline");
    }
}

/// Warn if the vendored Sectigo intermediate is nearing expiry.
///
/// It expires in 2036, so this should never fire. It is here because a pin that
/// expires unnoticed takes `catalog.data.gov.tn` and `registre.data.gov.tn`
/// offline at the same moment, with a TLS error that looks like the portals'
/// fault rather than ours.
fn check_pinned_certificate(metrics: &Metrics) {
    match tn_http::pinned_certificate_remaining_life() {
        Ok(remaining) if tn_http::pinned_certificate_expiring_soon() => {
            DriftSignal::PinnedCertificateExpiring {
                days_remaining: remaining.as_secs() / (24 * 60 * 60),
            }
            .emit(metrics);
        }
        Ok(_) => {}
        Err(e) => {
            // Already expired. `tn-http` reports this as an error rather than
            // a warning, and it is actionable: replace the asset.
            tracing::error!(error = %e, "the pinned intermediate is no longer valid");
            DriftSignal::PinnedCertificateExpiring { days_remaining: 0 }.emit(metrics);
        }
    }
}

/// Install the standard logging setup.
///
/// Diagnostics go to **stderr**: stdout carries the JSON-RPC stream, and a
/// stray log line there corrupts the protocol. The setup itself now lives in
/// `tn-observability` so that all eight binaries share one; this re-export
/// keeps the call site in each `main` unchanged.
pub use tn_observability::init as init_tracing;
