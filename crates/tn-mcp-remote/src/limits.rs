//! The edge's rate limits: one bucket per caller, in front of one for the whole server
//! (#249, ADR-0007).
//!
//! # What is limited, and by what key
//!
//! The key is the **token label** of the request, never the peer address: behind a reverse
//! proxy every request has the proxy's address, and the label is the only thing the edge
//! knows that tells two callers apart. Every caller has a bucket with the rate and burst of
//! `TN_MCP_RPS` and `TN_MCP_BURST`. A caller that spends its own bucket is refused with `429`
//! and nobody else notices.
//!
//! Behind the per-caller buckets sits one bucket for the whole server. It is the ceiling
//! that protects the portals from every caller together, and it is the same rate and burst
//! **times the number of tokens**: with a single token the two are the same size, as the
//! one global bucket always was, and with several no one caller can spend the whole ceiling
//! (a ceiling the size of one caller's bucket would let a single flood take all of it, and
//! the other callers would be refused anyway).
//!
//! # What is not decided here
//!
//! Every request that passes authentication is charged, including `initialize` and
//! `tools/list`. Telling those from a tool call needs the edge to read the body, which
//! ADR-0007 declines for version 1; the per-host limiters in `tn-http` are what protect a
//! portal from tool calls.
//!
//! In OAuth mode the label is a hash of who the token was issued to, and the number of
//! callers is not known in advance: the ceiling is sized for a fixed few
//! (`oauth::CALLERS_SIZED_FOR`).
//!
//! # Bounded
//!
//! A caller's bucket is created on its first request. With static tokens its label is one a
//! token carries, so the table cannot outgrow the token list. It is capped at
//! [`MAX_CALLERS`]: at the cap, the buckets of callers quiet for long enough to have
//! refilled are dropped, and if none is, a new label shares one overflow bucket. A reload
//! that changes the tokens drops the buckets of labels that are gone.

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use governor::clock::Clock as _;
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};

use crate::auth::Authenticator;

/// The most callers tracked at once; later ones share one overflow bucket.
pub const MAX_CALLERS: usize = 1024;

/// The label the overflow bucket is counted under.
const OVERFLOW: &str = "(other)";

/// Which bucket was empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The caller's own.
    Caller,
    /// The one for the whole server.
    Server,
}

impl Scope {
    /// For a log field.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Caller => "caller",
            Self::Server => "server",
        }
    }
}

/// A refusal: which bucket, how long to wait, and how often this caller was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// The bucket that was empty.
    pub scope: Scope,
    /// Whole seconds until it has room, at least one.
    pub retry_after: u64,
    /// Refusals of this caller, by either bucket, since the server started.
    pub caller_total: u64,
}

struct Caller {
    bucket: DefaultDirectRateLimiter,
    refused: u64,
    last_seen: Instant,
}

/// The buckets.
pub struct Limits {
    rps: NonZeroU32,
    burst: NonZeroU32,
    callers: Mutex<HashMap<Arc<str>, Arc<Mutex<Caller>>>>,
    server: RwLock<Arc<DefaultDirectRateLimiter>>,
    /// The token generation the table was last trimmed for.
    generation: AtomicU64,
    /// How many tokens the server bucket was sized for.
    sized_for: AtomicU64,
}

impl std::fmt::Debug for Limits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Limits")
            .field("rps", &self.rps)
            .field("burst", &self.burst)
            .field("callers", &self.tracked())
            .finish_non_exhaustive()
    }
}

fn bucket(rps: NonZeroU32, burst: NonZeroU32, callers: u32) -> DefaultDirectRateLimiter {
    let times = callers.max(1);
    RateLimiter::direct(
        Quota::per_second(NonZeroU32::new(rps.get().saturating_mul(times)).unwrap_or(rps))
            .allow_burst(NonZeroU32::new(burst.get().saturating_mul(times)).unwrap_or(burst)),
    )
}

fn seconds(denied: &governor::NotUntil<governor::clock::QuantaInstant>) -> u64 {
    denied
        .wait_time_from(governor::clock::DefaultClock::default().now())
        .as_secs()
        .max(1)
}

impl Limits {
    /// Buckets of `rps` requests a second and `burst` at once for each caller, and the same
    /// times `callers` for the server. Zero is read as one.
    #[must_use]
    pub fn new(rps: u32, burst: u32, callers: usize) -> Self {
        let rps = NonZeroU32::new(rps).unwrap_or(NonZeroU32::MIN);
        let burst = NonZeroU32::new(burst).unwrap_or(NonZeroU32::MIN);
        let callers_u32 = u32::try_from(callers).unwrap_or(u32::MAX);
        Self {
            rps,
            burst,
            callers: Mutex::new(HashMap::new()),
            server: RwLock::new(Arc::new(bucket(rps, burst, callers_u32))),
            generation: AtomicU64::new(0),
            sized_for: AtomicU64::new(u64::from(callers_u32)),
        }
    }

    /// Charge one request of the caller named `label`.
    ///
    /// The caller's bucket is consulted first, so a caller that is over its own rate is
    /// refused without touching the server's.
    ///
    /// # Errors
    ///
    /// [`Refused`] when either bucket is empty.
    pub fn check(&self, label: &str, authenticator: &Authenticator) -> Result<(), Refused> {
        self.follow(authenticator);

        let caller = self.caller(label);
        let Ok(mut caller) = caller.lock() else {
            // A poisoned lock is a panic elsewhere; do not turn it into refusals.
            return Ok(());
        };
        caller.last_seen = Instant::now();
        if let Err(denied) = caller.bucket.check() {
            caller.refused += 1;
            return Err(Refused {
                scope: Scope::Caller,
                retry_after: seconds(&denied),
                caller_total: caller.refused,
            });
        }
        let server = self
            .server
            .read()
            .map_or_else(|_| None, |server| Some(Arc::clone(&server)));
        if let Some(Err(denied)) = server.map(|server| server.check()) {
            caller.refused += 1;
            return Err(Refused {
                scope: Scope::Server,
                retry_after: seconds(&denied),
                caller_total: caller.refused,
            });
        }
        Ok(())
    }

    /// How many callers have a bucket, the overflow one included.
    #[must_use]
    pub fn tracked(&self) -> usize {
        self.callers.lock().map_or(0, |callers| callers.len())
    }

    fn caller(&self, label: &str) -> Arc<Mutex<Caller>> {
        let new = || {
            Arc::new(Mutex::new(Caller {
                bucket: RateLimiter::direct(Quota::per_second(self.rps).allow_burst(self.burst)),
                refused: 0,
                last_seen: Instant::now(),
            }))
        };
        let Ok(mut callers) = self.callers.lock() else {
            return new();
        };
        if let Some(found) = callers.get(label) {
            return Arc::clone(found);
        }
        if callers.len() >= MAX_CALLERS {
            // A bucket left alone this long is full again, so dropping it changes no
            // decision. One in use is locked, and stays.
            let refill = Duration::from_secs(u64::from(self.burst.get() / self.rps.get()) + 1);
            callers.retain(|_, caller| {
                caller
                    .try_lock()
                    .map_or(true, |caller| caller.last_seen.elapsed() < refill)
            });
        }
        let key: Arc<str> = if callers.len() >= MAX_CALLERS {
            Arc::from(OVERFLOW)
        } else {
            Arc::from(label)
        };
        Arc::clone(callers.entry(key).or_insert_with(new))
    }

    /// When the tokens changed, resize the server bucket and drop the buckets of labels
    /// that are gone.
    fn follow(&self, authenticator: &Authenticator) {
        let generation = authenticator.generation();
        if self.generation.swap(generation, Ordering::Relaxed) == generation {
            return;
        }
        let labels = authenticator.labels();
        if labels.is_empty() {
            // OAuth mode has no token list to follow; a static list is never empty.
            return;
        }
        if let Ok(mut callers) = self.callers.lock() {
            callers.retain(|label, _| &**label == OVERFLOW || labels.contains(label));
        }
        let count = u64::try_from(labels.len()).unwrap_or(u64::MAX);
        if self.sized_for.swap(count, Ordering::Relaxed) != count
            && let Ok(mut server) = self.server.write()
        {
            *server = Arc::new(bucket(
                self.rps,
                self.burst,
                u32::try_from(count).unwrap_or(u32::MAX),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;
    use crate::tokens::TokenEntry;

    fn entries(labels: &[&str]) -> Vec<TokenEntry> {
        labels
            .iter()
            .enumerate()
            .map(|(i, label)| TokenEntry {
                label: (*label).to_owned(),
                token: format!("{i:02}abcdefghijklmnopqrstuvwxyz0123456789"),
            })
            .collect()
    }

    #[test]
    fn one_callers_flood_leaves_another_callers_budget_alone() {
        let auth = Authenticator::with_labels(&entries(&["a", "b"]));
        let limits = Limits::new(1, 3, auth.len());
        let mut refused = 0;
        for _ in 0..50 {
            if limits.check("a", &auth).is_err() {
                refused += 1;
            }
        }
        assert!(refused >= 40, "{refused}");
        // B's whole burst is still there.
        for _ in 0..3 {
            assert!(limits.check("b", &auth).is_ok());
        }
    }

    #[test]
    fn a_caller_over_its_own_rate_is_refused_by_its_own_bucket_and_counted() {
        let auth = Authenticator::with_labels(&entries(&["a", "b"]));
        let limits = Limits::new(1, 1, auth.len());
        assert!(limits.check("a", &auth).is_ok());
        let first = limits.check("a", &auth).unwrap_err();
        let second = limits.check("a", &auth).unwrap_err();
        assert_eq!(first.scope, Scope::Caller);
        assert_eq!((first.caller_total, second.caller_total), (1, 2));
        assert!(first.retry_after >= 1);
    }

    #[test]
    fn the_server_bucket_is_the_ceiling_for_all_callers_together() {
        let auth = Authenticator::with_labels(&entries(&["a", "b"]));
        // Each caller may burst 2; the server bucket holds 2 * 2 = 4.
        let limits = Limits::new(1, 2, auth.len());
        assert!(limits.check("a", &auth).is_ok());
        assert!(limits.check("a", &auth).is_ok());
        assert!(limits.check("b", &auth).is_ok());
        assert!(limits.check("b", &auth).is_ok());
        let auth3 = Authenticator::with_labels(&entries(&["a", "b", "c"]));
        // A third caller finds the ceiling spent, though its own bucket is full.
        let denied = limits.check("c", &auth3).unwrap_err();
        assert_eq!(denied.scope, Scope::Server);
    }

    #[test]
    fn a_zero_rate_or_burst_becomes_one_rather_than_nothing() {
        // The configuration refuses zero (#298); a limiter built by hand with one still serves.
        let auth = Authenticator::with_labels(&entries(&["a"]));
        let limits = Limits::new(0, 0, auth.len());
        assert!(limits.check("a", &auth).is_ok());
        let denied = limits.check("a", &auth).unwrap_err();
        assert!(denied.retry_after >= 1);
    }

    #[test]
    fn the_table_of_callers_has_a_bound() {
        let auth = Authenticator::with_labels(&entries(&["a"]));
        let limits = Limits::new(10, 20, auth.len());
        for n in 0..(MAX_CALLERS * 3) {
            let _ = limits.check(&format!("caller-{n}"), &auth);
        }
        assert!(limits.tracked() <= MAX_CALLERS + 1, "{}", limits.tracked());
    }

    /// #544: in OAuth mode callers come and go for as long as the process lives, so a full
    /// table makes room by dropping the ones that are quiet.
    #[test]
    fn a_full_table_forgets_the_callers_that_are_quiet() {
        let auth = Authenticator::with_labels(&[]);
        let limits = Limits::new(1000, 1, 4);
        for n in 0..=MAX_CALLERS {
            let _ = limits.check(&format!("caller-{n}"), &auth);
        }
        assert!(limits.tracked() >= MAX_CALLERS);
        std::thread::sleep(Duration::from_millis(1100));
        assert!(limits.check("newcomer", &auth).is_ok());
        assert_eq!(limits.tracked(), 1);
    }

    #[test]
    fn a_reload_drops_the_buckets_of_labels_that_are_gone_and_resizes_the_ceiling() {
        let auth = Authenticator::with_labels(&entries(&["a", "b"]));
        let limits = Limits::new(1, 1, auth.len());
        assert!(limits.check("a", &auth).is_ok());
        assert!(limits.check("b", &auth).is_ok());
        assert_eq!(limits.tracked(), 2);

        auth.replace(&entries(&["b"]));
        assert!(limits.check("b", &auth).is_err(), "b kept its own bucket");
        assert_eq!(limits.tracked(), 1);
    }
}
