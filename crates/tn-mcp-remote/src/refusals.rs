//! Bounding the log lines a refused request writes (#220, ADR-0007).
//!
//! Every refusal — a missing or wrong token, a spent rate limit, an `Origin` that is not
//! allowed — used to write one
//! `WARN` line, so a client sending a thousand bad requests a second wrote a thousand
//! lines a second. The first ten refusals of a kind from one peer in a minute are logged
//! as they happen; after that the lines are sampled, one in a hundred, and each line that
//! is written says how many were left out since the last one.
//!
//! **Nobody is blocked.** The peer address is the proxy's when a reverse proxy fronts the
//! edge, so refusing a peer would lock out every client behind it. The counters in
//! `/readyz` and the metrics snapshot still count every refusal; only the log is sampled.
//!
//! The table of peers is bounded: when it is full, windows that have ended are dropped,
//! and if it is still full a peer not yet seen shares one overflow window.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a peer's count runs before it starts again.
pub const WINDOW: Duration = Duration::from_secs(60);
/// Lines written in full per peer and kind in one window.
pub const FULL_LINES: u32 = 10;
/// After [`FULL_LINES`], one line in this many is written.
pub const SAMPLE_EVERY: u32 = 100;
/// The most peers tracked at once.
pub const MAX_PEERS: usize = 4096;

/// What was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// No valid bearer token.
    AuthFailure,
    /// A rate limit was spent.
    RateLimited,
    /// The request's `Origin` was refused.
    OriginRefused,
    /// An `initialize` came when every session slot was taken.
    SessionsFull,
    /// The session the request named was opened with another credential.
    SessionCredential,
}

/// What to do with the log line for one refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Write it.
    Log {
        /// How many refusals of this kind this peer has had in the current window,
        /// this one included.
        in_window: u32,
        /// How many lines were left out since the last one written for this peer.
        suppressed: u64,
    },
    /// Leave it out; the counters still count it.
    Suppress,
}

#[derive(Debug)]
struct Window {
    started: Instant,
    count: u32,
    suppressed: u64,
}

/// The per-peer counts behind the sampling.
#[derive(Debug, Default)]
pub struct RefusalLog {
    windows: Mutex<HashMap<(Kind, Option<IpAddr>), Window>>,
}

impl RefusalLog {
    /// A log with nothing counted.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one refusal from `peer` at `now` and say whether its line is written.
    pub fn observe(&self, kind: Kind, peer: IpAddr, now: Instant) -> Decision {
        let Ok(mut windows) = self.windows.lock() else {
            // Telemetry must never refuse a request; write the line.
            return Decision::Log {
                in_window: 1,
                suppressed: 0,
            };
        };
        let mut key = (kind, Some(peer));
        if !windows.contains_key(&key) && windows.len() >= MAX_PEERS {
            windows.retain(|_, w| now.saturating_duration_since(w.started) < WINDOW);
            if windows.len() >= MAX_PEERS {
                key = (kind, None);
            }
        }
        let window = windows.entry(key).or_insert(Window {
            started: now,
            count: 0,
            suppressed: 0,
        });
        if now.saturating_duration_since(window.started) >= WINDOW {
            window.started = now;
            window.count = 0;
        }
        window.count = window.count.saturating_add(1);
        let sampled =
            window.count > FULL_LINES && !(window.count - FULL_LINES).is_multiple_of(SAMPLE_EVERY);
        if sampled {
            window.suppressed += 1;
            return Decision::Suppress;
        }
        Decision::Log {
            in_window: window.count,
            suppressed: std::mem::take(&mut window.suppressed),
        }
    }

    /// How many peers are tracked, for the bound's test.
    #[must_use]
    pub fn tracked(&self) -> usize {
        self.windows.lock().map_or(0, |w| w.len())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, last])
    }

    fn logged(decision: Decision) -> bool {
        matches!(decision, Decision::Log { .. })
    }

    #[test]
    fn the_first_ten_are_logged_then_one_in_a_hundred_with_the_count_left_out() {
        let log = RefusalLog::new();
        let t = Instant::now();
        let decisions: Vec<Decision> = (0..210)
            .map(|_| log.observe(Kind::AuthFailure, ip(1), t))
            .collect();
        assert!(decisions.iter().take(10).all(|d| logged(*d)));
        let written: Vec<&Decision> = decisions.iter().filter(|d| logged(**d)).collect();
        // Ten in full, then refusal 110 and 210.
        assert_eq!(written.len(), 12);
        assert_eq!(
            decisions.get(109),
            Some(&Decision::Log {
                in_window: 110,
                suppressed: 99
            })
        );
        assert_eq!(
            decisions.get(209),
            Some(&Decision::Log {
                in_window: 210,
                suppressed: 99
            })
        );
    }

    #[test]
    fn peers_and_kinds_are_counted_apart() {
        let log = RefusalLog::new();
        let t = Instant::now();
        for _ in 0..50 {
            log.observe(Kind::AuthFailure, ip(1), t);
        }
        assert!(logged(log.observe(Kind::AuthFailure, ip(2), t)));
        assert!(logged(log.observe(Kind::RateLimited, ip(1), t)));
    }

    #[test]
    fn a_new_window_logs_in_full_again() {
        let log = RefusalLog::new();
        let t = Instant::now();
        for _ in 0..30 {
            log.observe(Kind::AuthFailure, ip(1), t);
        }
        assert_eq!(
            log.observe(Kind::AuthFailure, ip(1), t + WINDOW),
            Decision::Log {
                in_window: 1,
                suppressed: 20
            }
        );
    }

    #[test]
    fn the_table_of_peers_is_bounded() {
        let log = RefusalLog::new();
        let t = Instant::now();
        for n in 0..(MAX_PEERS as u32 + 500) {
            let peer = IpAddr::from([10, (n >> 16) as u8, (n >> 8) as u8, n as u8]);
            log.observe(Kind::AuthFailure, peer, t);
        }
        assert!(log.tracked() <= MAX_PEERS + 1, "{}", log.tracked());
        // Windows that ended are dropped to make room.
        log.observe(
            Kind::AuthFailure,
            IpAddr::from([11, 0, 0, 1]),
            t + WINDOW * 2,
        );
        assert!(log.tracked() < MAX_PEERS);
    }
}
