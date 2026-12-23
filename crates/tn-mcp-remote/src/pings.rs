//! The pings a program sends its client over stdio (#537).
//!
//! In a session opened with the `initialize` handshake, a `ping` goes out one interval after
//! the client's `notifications/initialized`, and one every interval after that. A session of
//! revision `2026-07-28` has no handshake and no `ping`, and gets none.
//!
//! A ping that is not answered in time is counted and logged. A client may be busy and be
//! back, so one changes nothing else; [`MISSES_SETTING`] of them in a row, and the connection
//! is treated as failed (#547). Any answer to a ping starts the count again, a late one and an
//! error included: the client reads and answers. A request of the client's shows only that it
//! writes. No ping is sent while another is outstanding, and none once the input has ended.

use std::convert::Infallible;
use std::future::pending;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{PingRequest, ServerRequest};
use rmcp::service::{Peer, PeerRequestOptions, ServiceError};
use tokio::time::Instant;

use crate::owed::Ledger;

/// The setting for how often the client is pinged.
pub(crate) const INTERVAL_SETTING: &str = "TN_MCP_PING_INTERVAL_SECS";

/// The setting for how many pings in a row may go unanswered.
pub(crate) const MISSES_SETTING: &str = "TN_MCP_PING_MISSES";

/// The longest a ping waits for its answer. A shorter interval makes the wait as short.
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// What became of one ping.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The client answered. An error is an answer: something is there and reads.
    Answered,
    /// No answer in time.
    Unanswered,
    /// The session is over.
    Over,
}

/// Ping `peer` every `interval` for as long as the session lasts. Never returns: whoever
/// runs it drops it when the session ends. An interval of zero sends nothing. After `misses`
/// in a row with no answer the ledger is told that the connection has failed; zero is never.
pub(crate) async fn keep(
    peer: &Peer<RoleServer>,
    interval: Duration,
    misses: u32,
    ledger: &Ledger,
) -> Infallible {
    if !interval.is_zero() {
        tokio::select! {
            biased;
            () = ledger.until_the_input_ends() => {}
            () = every(interval, misses, peer, ledger) => {}
        }
    }
    pending().await
}

/// Ping every `interval` from the end of the handshake, until the session is over or `misses`
/// in a row had no answer.
async fn every(interval: Duration, misses: u32, peer: &Peer<RoleServer>, ledger: &Ledger) {
    ledger.until_initialized().await;
    let wait = interval.min(LONGEST_WAIT);
    let mut next = Instant::now() + interval;
    // How many in a row had no answer.
    let mut missed: u32 = 0;
    loop {
        tokio::time::sleep_until(next).await;
        // From now where the machine slept through some: they are not made up for.
        next = Instant::now().max(next) + interval;
        // The cancellation of the last one may be on its way out. If it does not leave in the
        // time a ping has, the client reads nothing, and another ping would not leave either.
        let left = ledger.until_no_ping_is_being_written();
        let outcome = match tokio::time::timeout(wait, left).await {
            Ok(()) => one(peer, wait).await,
            Err(_) => Outcome::Unanswered,
        };
        // An answer to an earlier ping may have come while this one waited.
        if ledger.take_ping_answered() || outcome == Outcome::Answered {
            if missed > 0 {
                tracing::info!(missed, "the client answers pings again");
            }
            missed = 0;
        }
        match outcome {
            Outcome::Answered => {}
            Outcome::Unanswered => {
                missed = missed.saturating_add(1);
                ledger.pings_unanswered.fetch_add(1, Ordering::Relaxed);
                if missed == 1 {
                    tracing::warn!(
                        waited_seconds = wait.as_secs(),
                        "the client did not answer a ping in time"
                    );
                } else {
                    tracing::debug!(missed, "the client still answers no ping");
                }
                if misses > 0 && missed >= misses {
                    tracing::warn!(
                        "the client left {missed} ping{} in a row unanswered: the connection is \
                         treated as failed, and the program stops. {MISSES_SETTING} sets how \
                         many it takes (0 never stops), and {INTERVAL_SETTING} how often a ping \
                         is sent (0 sends none)",
                        if missed == 1 { "" } else { "s" },
                    );
                    ledger.connection_has_failed();
                    return;
                }
            }
            Outcome::Over => return,
        }
    }
}

/// Send one ping and wait for its answer.
async fn one(peer: &Peer<RoleServer>, wait: Duration) -> Outcome {
    let ping = ServerRequest::PingRequest(PingRequest::default());
    let sent = peer
        .send_request_with_option(ping, PeerRequestOptions::with_timeout(wait))
        .await;
    let answer = match sent {
        Ok(handle) => handle.await_response().await,
        Err(error) => Err(error),
    };
    match answer {
        Ok(_) | Err(ServiceError::McpError(_)) => Outcome::Answered,
        Err(ServiceError::Timeout { .. }) => Outcome::Unanswered,
        Err(error) => {
            tracing::debug!(%error, "no more pings");
            Outcome::Over
        }
    }
}
