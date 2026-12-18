//! Whether a request is waiting for its turn in this process's rate limiter.
//!
//! A caller that gives a job a time budget cannot tell, from outside, a portal that
//! has not answered from a request this process has not yet sent because the per-host
//! limiter is making it wait. The first is the portal's silence; the second is this
//! process's own queue, and counting it as silence takes a healthy portal out of
//! service under burst load (#256).
//!
//! The caller wraps its job in [`track_queueing`] and keeps the [`Queueing`] handle;
//! the client marks the handle while a request waits for the limiter. A job that is not
//! wrapped is never marked, so behaviour elsewhere is unchanged.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

tokio::task_local! {
    static QUEUEING: Arc<AtomicBool>;
}

/// A handle that says whether the tracked job is, right now, waiting for the limiter.
#[derive(Debug, Clone, Default)]
pub struct Queueing(Arc<AtomicBool>);

impl Queueing {
    /// A handle for one job.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the job is waiting for this process's rate limiter at this moment, so
    /// that no request of it is on the wire.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Run `job` so that the requests it makes mark `queueing` while they wait for the
/// rate limiter.
pub async fn track_queueing<F: Future>(queueing: &Queueing, job: F) -> F::Output {
    QUEUEING.scope(Arc::clone(&queueing.0), job).await
}

/// Mark or clear the current job's handle, when it has one.
pub(crate) fn set_waiting(waiting: bool) {
    let _ = QUEUEING.try_with(|mark| mark.store(waiting, Ordering::Relaxed));
}

/// Mark the current job as waiting for the limiter, as the client does, so a caller's
/// test can stand in for a request queued behind a slow limiter.
#[doc(hidden)]
pub fn mark_waiting_for_test() {
    set_waiting(true);
}
