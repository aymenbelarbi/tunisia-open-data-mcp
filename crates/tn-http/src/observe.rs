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

    /// A request to `host` was answered with a success status. The body has been read
    /// within its size cap; whether it then parses is the caller's business.
    fn answered(&self, host: &str) {
        let _ = host;
    }

    /// `bytes` of a file on `host` were read in one request for a part of it. Told besides
    /// [`Self::answered`], so that the cost of an answer read out of large files can be
    /// counted.
    fn part_read(&self, host: &str, bytes: u64) {
        let _ = (host, bytes);
    }

    /// A request to `host` was answered through the relay, because the site did not answer
    /// this process. Told besides [`Self::answered`].
    fn relayed(&self, host: &str) {
        let _ = host;
    }

    /// A request to `host` that was sent failed for good: its retries ran out, or the
    /// failure was not one a retry could fix — a 4xx, a redirect the policy refused, a
    /// body over its cap. [`HttpError::is_portal_failure`] tells the ones that mean the
    /// portal did not serve from the ones where it answered.
    ///
    /// Not called when nothing was sent: a URL off the allowlist, or one that would go
    /// out in plain HTTP, is refused before any request, and says nothing about the
    /// portal.
    fn gave_up(&self, host: &str, error: &HttpError) {
        let _ = (host, error);
    }
}

/// The process-wide counters: retries, and portal failures that stood.
impl TransportObserver for tn_observability::Metrics {
    fn retrying(&self, _host: &str, _attempt: u32, _error: &HttpError) {
        self.record_upstream_retry();
    }

    fn relayed(&self, _host: &str) {
        self.record_upstream_relayed();
    }

    /// Only failures that mean the portal did not serve. A 404 for a dataset id a model
    /// guessed is the portal working; counted, it read on `/readyz` as a portal failing.
    fn gave_up(&self, _host: &str, error: &HttpError) {
        if error.is_portal_failure() {
            self.record_upstream_failure();
        }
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

    fn part_read(&self, host: &str, bytes: u64) {
        for observer in &self.0 {
            observer.part_read(host, bytes);
        }
    }

    fn relayed(&self, host: &str) {
        for observer in &self.0 {
            observer.relayed(host);
        }
    }

    fn gave_up(&self, host: &str, error: &HttpError) {
        for observer in &self.0 {
            observer.gave_up(host, error);
        }
    }
}
