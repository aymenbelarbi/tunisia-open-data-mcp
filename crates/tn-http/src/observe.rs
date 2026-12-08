//! Being told what the transport did.
//!
//! A [`PortalClient`](crate::PortalClient) retries in silence: until 2026-12-07 a retry
//! was a `debug` line and nothing else, so the process-wide `upstream_retries` counter
//! that the shutdown snapshot and `/readyz` both publish read zero against portals that
//! retry constantly (CODE-09). And a portal that stopped answering after its startup
//! check stayed "available" for the life of the process, because nothing that could
//! notice was told (TOOL-09).
//!
//! An observer is how both are told. It is carried in
//! [`PortalClientConfig::observer`](crate::PortalClientConfig::observer), so it travels
//! wherever the configuration does — into a CKAN client, the INS client, a download
//! client — without each of them growing a parameter for it.

use std::fmt;
use std::sync::Arc;

use crate::HttpError;

/// Told what a client's requests did. Every method does nothing unless overridden.
///
/// Called on the request's own task, so an implementation should be quick: count,
/// flip a flag, log. Never block.
pub trait TransportObserver: Send + Sync + fmt::Debug {
    /// A request to `host` failed with `error` and is about to be tried again.
    /// `attempt` is the one that failed, counting from 1.
    fn retrying(&self, host: &str, attempt: u32, error: &HttpError) {
        let _ = (host, attempt, error);
    }

    /// A request to `host` was answered, and the answer accepted.
    fn answered(&self, host: &str) {
        let _ = host;
    }

    /// A request to `host` failed for good: its retries ran out, or the failure was
    /// not one a retry could fix.
    ///
    /// Not called for the client's own refusals — a host off the allowlist, a
    /// downgrade to plain HTTP — which say nothing about the portal.
    fn gave_up(&self, host: &str, error: &HttpError) {
        let _ = (host, error);
    }
}

/// The process-wide counters: retries, and failures that stood.
impl TransportObserver for tn_observability::Metrics {
    fn retrying(&self, _host: &str, _attempt: u32, _error: &HttpError) {
        self.record_upstream_retry();
    }

    fn gave_up(&self, _host: &str, _error: &HttpError) {
        self.record_upstream_failure();
    }
}

/// Several observers, each told everything, in order.
#[derive(Debug, Clone, Default)]
pub struct Observers(Vec<Arc<dyn TransportObserver>>);

impl Observers {
    /// None yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one.
    #[must_use]
    pub fn with(mut self, observer: Arc<dyn TransportObserver>) -> Self {
        self.0.push(observer);
        self
    }
}

impl TransportObserver for Observers {
    fn retrying(&self, host: &str, attempt: u32, error: &HttpError) {
        for observer in &self.0 {
            observer.retrying(host, attempt, error);
        }
    }

    fn answered(&self, host: &str) {
        for observer in &self.0 {
            observer.answered(host);
        }
    }

    fn gave_up(&self, host: &str, error: &HttpError) {
        for observer in &self.0 {
            observer.gave_up(host, error);
        }
    }
}
