//! One session over stdio, from the first line to the exit.
//!
//! `runtime.rs` chooses the streams. This serves the client on them, sends the pings
//! (`pings.rs`, #537), and puts a bound on what happens after the input ends (#536).
//!
//! # Why the bound ends the process
//!
//! A program whose time is up may have a call running and an answer half written to a client
//! that reads nothing. With the plain handles that write is on a thread of its own, which
//! nothing can interrupt, and the runtime waits for such a thread before `main` returns. So
//! the caller is told [`Ended::OutOfTime`] and leaves with `std::process::exit`.
//! A ping given up when the input ended can hold the same thread with nothing owed:
//! `must_exit` says so, and the caller leaves the same way. So it does when too many pings had
//! no answer (#547): the input is still open then, and with the plain handles a thread is in a
//! read of it.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rmcp::ServerHandler;
use rmcp::ServiceExt as _;
use rmcp::service::QuitReason;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::config::{ConfigError, count_up_to, seconds_up_to};
use crate::owed::{GRACE_SETTING, Ledger, hold};
use crate::pings::{INTERVAL_SETTING, MISSES_SETTING};
use crate::runtime::StartupError;

/// What a stdio session reads from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
    /// How long the program may run on after its input ended. Zero is not at all.
    grace: Duration,
    /// How often the client is pinged. Zero is never.
    ping_interval: Duration,
    /// How many pings in a row may go unanswered. Zero is any number.
    ping_misses: u32,
}

impl Settings {
    /// `TN_MCP_STDIO_EOF_GRACE_SECS` (10, at most 660), `TN_MCP_PING_INTERVAL_SECS` (60, at
    /// most 86400) and `TN_MCP_PING_MISSES` (3, at most 100).
    ///
    /// 660 seconds is a minute more than a tool call may take, so nothing is gained by more.
    ///
    /// # Errors
    ///
    /// [`ConfigError::BadSeconds`] or [`ConfigError::OutOfRange`] for a value that is not a
    /// whole number in its range.
    pub(crate) fn resolve(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            grace: seconds_up_to(&get, GRACE_SETTING, 10, 660)?,
            ping_interval: seconds_up_to(&get, INTERVAL_SETTING, 60, 86_400)?,
            ping_misses: count_up_to(&get, MISSES_SETTING, 3, 100)?,
        })
    }
}

/// How a session ended.
#[derive(Debug)]
pub(crate) enum Ended {
    /// By itself: the input ended and nothing was owed, the reader went away, or too many
    /// pings in a row had no answer.
    ByItself {
        /// What the library says.
        reason: QuitReason,
        /// How many pings had no answer in time.
        unanswered_pings: u64,
        /// Whether a read or a write may still hold a thread, so that the process must exit:
        /// see the module.
        must_exit: bool,
    },
    /// The time after the input ended, or the connection failed, is up. The process must exit
    /// now: see the module.
    OutOfTime {
        /// How many pings had no answer in time.
        unanswered_pings: u64,
    },
}

/// Serve `server` to the client that writes to `reader` and reads from `writer`, which must
/// be this process's standard output.
///
/// # Errors
///
/// [`StartupError::Stdio`] when no session was opened, and [`StartupError::Serving`] when
/// the library's task failed.
pub(crate) async fn serve<S, R, W>(
    server: S,
    reader: R,
    writer: W,
    settings: Settings,
) -> Result<Ended, StartupError>
where
    S: ServerHandler,
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let ledger = Arc::new(Ledger::default());
    let transport = hold(reader, writer, &ledger);
    let session = async {
        let service = match server.serve(transport).await {
            Ok(service) => service,
            Err(error) => {
                // The faulty lines before the message that ended it have their answers. The
                // input may still be open, so this has the time that its end would give.
                let answered = ledger.until_faulty_lines_are_answered();
                let _ = tokio::time::timeout(settings.grace, answered).await;
                return Err(Box::new(error).into());
            }
        };
        // Only `initialize` tells the server about its client, so this is a session with a
        // handshake. Without one there is nothing to ping.
        let interval = match service.peer().peer_info() {
            Some(_) => settings.ping_interval,
            None => Duration::ZERO,
        };
        let misses = settings.ping_misses;
        let peer = service.peer().clone();
        let reason = tokio::select! {
            reason = service.waiting() => reason?,
            never = crate::pings::keep(&peer, interval, misses, &ledger) => match never {},
        };
        // The library leaves what it could not finish in its five seconds, and says nothing.
        if ledger.has_failed() {
            say_what_was_dropped(ledger.unfinished());
        }
        Ok(Ended::ByItself {
            reason,
            unanswered_pings: ledger.pings_unanswered.load(Ordering::Relaxed),
            must_exit: ledger.a_write_was_given_up() || ledger.has_failed(),
        })
    };
    tokio::select! {
        biased;
        ended = session => ended,
        dropped = ledger.time_is_up(settings.grace) => {
            if ledger.has_failed() {
                say_what_was_dropped(dropped);
            } else if dropped > 0 {
                let s = if dropped == 1 { "" } else { "s" };
                tracing::warn!(
                    "{dropped} answer{s} dropped: unfinished {} s after the input ended. \
                     {GRACE_SETTING} sets how long the program waits",
                    settings.grace.as_secs(),
                );
            }
            Ok(Ended::OutOfTime {
                unanswered_pings: ledger.pings_unanswered.load(Ordering::Relaxed),
            })
        }
    }
}

/// Log how many answers a session ended by its unanswered pings left unfinished, if any.
fn say_what_was_dropped(dropped: usize) {
    if dropped > 0 {
        let s = if dropped == 1 { "" } else { "s" };
        tracing::warn!(
            "{dropped} answer{s} dropped: unfinished when the program stopped for its unanswered \
             pings"
        );
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn settings(name: &'static str, value: &'static str) -> Result<Settings, ConfigError> {
        Settings::resolve(|key| (key == name).then(|| value.to_owned()))
    }

    #[test]
    fn unset_or_empty_is_ten_seconds_a_ping_a_minute_and_three_misses() {
        let defaults = Settings {
            grace: Duration::from_secs(10),
            ping_interval: Duration::from_secs(60),
            ping_misses: 3,
        };
        assert_eq!(Settings::resolve(|_| None).expect("defaults"), defaults);
        for name in [GRACE_SETTING, INTERVAL_SETTING, MISSES_SETTING] {
            assert_eq!(settings(name, " ").expect("empty"), defaults);
        }
    }

    #[test]
    fn whole_seconds_up_to_the_most_are_taken_and_zero_is_one_of_them() {
        for (value, seconds) in [("0", 0), (" 7 ", 7), ("660", 660)] {
            let set = settings(GRACE_SETTING, value).expect(value);
            assert_eq!(set.grace, Duration::from_secs(seconds));
        }
        for (value, seconds) in [("0", 0), ("1", 1), ("86400", 86_400)] {
            let set = settings(INTERVAL_SETTING, value).expect(value);
            assert_eq!(set.ping_interval, Duration::from_secs(seconds));
        }
        for (value, misses) in [("0", 0), (" 1 ", 1), ("100", 100)] {
            let set = settings(MISSES_SETTING, value).expect(value);
            assert_eq!(set.ping_misses, misses);
        }
    }

    #[test]
    fn anything_else_is_refused_and_the_setting_named() {
        for (name, most) in [
            (GRACE_SETTING, "660"),
            (INTERVAL_SETTING, "86400"),
            (MISSES_SETTING, "100"),
        ] {
            for value in ["-1", "1.5", "ten", "10s", "86401", "99999999999999999999"] {
                let error = settings(name, value).expect_err(value).to_string();
                assert!(error.contains(name), "{error}");
                assert!(error.contains(most), "{error}");
                assert!(error.contains(value), "{error}");
            }
        }
        assert!(settings(GRACE_SETTING, "661").is_err());
        assert!(settings(MISSES_SETTING, "101").is_err());
    }
}
