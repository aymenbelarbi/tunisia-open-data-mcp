//! The pings a program sends its client over stdio (#537).
//!
//! In a session opened with the `initialize` handshake, a `ping` goes out one interval after
//! the client's `notifications/initialized`, and one every interval after that. A session of
//! revision `2026-07-28` has no handshake and no `ping`, and gets none.
//!
//! A ping that is not answered in time is counted and logged, and changes nothing else: a
//! client may be busy, or stopped in a debugger, and be back. No ping is sent while another
//! is outstanding, and none once the input has ended.

use std::convert::Infallible;
use std::future::pending;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{PingRequest, ServerRequest};
use rmcp::service::{Peer, PeerRequestOptions, ServiceError};
use tokio::time::Instant;

use crate::owed::Ledger;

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
/// runs it drops it when the session ends. An interval of zero sends nothing.
pub(crate) async fn keep(
    peer: &Peer<RoleServer>,
    interval: Duration,
    ledger: &Ledger,
) -> Infallible {
    if !interval.is_zero() {
        tokio::select! {
            biased;
            () = ledger.until_the_input_ends() => {}
            () = every(interval, peer, ledger) => {}
        }
    }
    pending().await
}

/// Ping every `interval` from the end of the handshake, until the session is over.
async fn every(interval: Duration, peer: &Peer<RoleServer>, ledger: &Ledger) {
    ledger.until_initialized().await;
    let wait = interval.min(LONGEST_WAIT);
    let mut next = Instant::now() + interval;
    // How many in a row had no answer.
    let mut missed: u64 = 0;
    loop {
        tokio::time::sleep_until(next).await;
        // From now where the machine slept through some: they are not made up for.
        next = Instant::now().max(next) + interval;
        // The last one may not even have left: the client reads nothing.
        let outcome = if ledger.a_ping_is_being_written() {
            Outcome::Unanswered
        } else {
            one(peer, wait).await
        };
        match outcome {
            Outcome::Answered => {
                if missed > 0 {
                    tracing::info!(missed, "the client answers pings again");
                }
                missed = 0;
            }
            Outcome::Unanswered => {
                missed += 1;
                ledger.pings_unanswered.fetch_add(1, Ordering::Relaxed);
                if missed == 1 {
                    tracing::warn!(
                        waited_seconds = wait.as_secs(),
                        "the client did not answer a ping; the session goes on"
                    );
                } else {
                    tracing::debug!(missed, "the client still answers no ping");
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
