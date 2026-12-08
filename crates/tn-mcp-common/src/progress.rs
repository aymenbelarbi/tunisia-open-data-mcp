//! `notifications/progress` for a call that is still running (MCP-09).
//!
//! # Why every call gets a heartbeat
//!
//! Reading a spreadsheet off a national-catalog portal is a download of up to 32 MiB from a
//! host that may take five attempts, then a parse. That can take minutes, and until
//! 2026-12-08 the client heard nothing until the end. A client with a request timeout
//! (the TypeScript SDK's default is sixty seconds) gave up on a call that was working,
//! and one without a timeout showed a spinner with no way to tell a slow portal from a
//! hung server.
//!
//! The protocol's answer is the progress token: a client that sends `_meta.progressToken`
//! with a request may be sent `notifications/progress` carrying it, and a client that
//! resets its timeout on progress then waits as long as the server keeps saying it is
//! working. So [`dispatch`](crate::dispatch) runs a heartbeat beside every call that came
//! with a token: one notification every [`PROGRESS_EVERY`] until the call ends, its
//! `progress` counting the notifications and its `message` saying what the call is doing
//! and for how long. A call that ends sooner sends none.
//!
//! # Why the heartbeat lives in dispatch rather than in the tools
//!
//! The same reason the deadline and the response budget do: dispatch is the one place
//! every call passes through. Thirty-five tools each deciding when to report progress is
//! thirty-five chances to forget, and the slow part of most of them is a portal request
//! deep inside `tn-http`, which knows nothing of MCP.
//!
//! # Phases
//!
//! A tool that knows what it is waiting on says so with [`phase`], and the next
//! notification carries it instead of the generic sentence. Only `&'static str`: a
//! progress message is shown to the user as the server's own words, so it is never built
//! from anything a portal sent. A phase set from a task the call spawned is not seen —
//! the phase belongs to the call's own task — and is ignored rather than misattributed.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{ProgressNotificationParam, ProgressToken};
use rmcp::service::Peer;

/// How often a running call that came with a progress token reports that it is.
///
/// Five seconds: often enough that a client resetting a timeout on progress never comes
/// near one, rare enough that a ten-minute call sends a hundred and twenty small messages.
pub const PROGRESS_EVERY: Duration = Duration::from_secs(5);

tokio::task_local! {
    /// What the call running on this task is doing, if it has said.
    static PHASE: Arc<Mutex<Option<&'static str>>>;
}

/// Say what the current call is doing, for the next progress notification.
///
/// Does nothing outside a call dispatched by [`dispatch`](crate::dispatch), or on a task
/// the call spawned. Never fails: a progress message is a courtesy, and a tool must not
/// stop because one could not be recorded.
pub fn phase(what: &'static str) {
    let _ = PHASE.try_with(|current| {
        if let Ok(mut current) = current.lock() {
            *current = Some(what);
        }
    });
}

/// What one call is doing, shared between the call (which sets it through [`phase`]) and
/// its heartbeat (which reads it).
pub(crate) type Phase = Arc<Mutex<Option<&'static str>>>;

/// A fresh phase for a call that has not said what it is doing.
pub(crate) fn new_phase() -> Phase {
    Arc::new(Mutex::new(None))
}

/// Run `call` with `phase` in scope, so [`phase`] reaches it.
pub(crate) async fn with_phase<F: Future>(phase: Phase, call: F) -> F::Output {
    PHASE.scope(phase, call).await
}

/// The heartbeat for one call, when its client asked for progress.
///
/// Driven by dispatch, which waits for [`Heartbeat::due`] beside the call and then
/// awaits [`Heartbeat::send`] with nothing else polled. That order is the point: a
/// notification is written before the call's answer can be. Run as a future of its own
/// and dropped when the call ended, a notification still being written could reach the
/// wire after the response, naming a request that had already been answered (a review
/// finding on MCP-09).
pub(crate) struct Heartbeat {
    peer: Peer<RoleServer>,
    token: ProgressToken,
    tool: String,
    phase: Phase,
    started: tokio::time::Instant,
    ticks: tokio::time::Interval,
    sent: u32,
}

impl Heartbeat {
    /// A heartbeat for `tool`, or `None` when the request carried no progress token: a
    /// client that did not ask is sent nothing.
    pub(crate) fn for_call(
        peer: &Peer<RoleServer>,
        token: Option<ProgressToken>,
        tool: &str,
        every: Duration,
        phase: &Phase,
    ) -> Option<Self> {
        let started = tokio::time::Instant::now();
        let mut ticks = tokio::time::interval_at(started + every, every);
        // A notification that could not be sent on time is not owed later: the next one
        // says the same thing with a larger number.
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        Some(Self {
            peer: peer.clone(),
            token: token?,
            tool: tool.to_owned(),
            phase: Arc::clone(phase),
            started,
            ticks,
            sent: 0,
        })
    }

    /// Ready when the next notification is due; never, when there is no heartbeat.
    pub(crate) async fn due(heartbeat: &mut Option<Self>) {
        match heartbeat {
            Some(this) => {
                this.ticks.tick().await;
            }
            None => std::future::pending().await,
        }
    }

    /// Send the notification that is due, and return once it has been written or has
    /// failed.
    pub(crate) async fn send(&mut self) {
        self.sent = self.sent.saturating_add(1);
        let seconds = self.started.elapsed().as_secs();
        let doing = self.phase.lock().ok().and_then(|phase| *phase);
        let message = match doing {
            Some(doing) => format!("{doing} ({seconds} s so far)"),
            None => format!("`{}` is still running ({seconds} s so far)", self.tool),
        };
        let notification = ProgressNotificationParam::new(self.token.clone(), f64::from(self.sent))
            .with_message(message);
        // A client that has gone, or a closed pipe, is not the call's problem: the call
        // goes on, and its result says the rest.
        if let Err(error) = self.peer.notify_progress(notification).await {
            tracing::debug!(%error, "progress notification not sent");
        }
    }
}
