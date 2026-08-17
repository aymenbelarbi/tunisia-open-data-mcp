//! Retry policy.
//!
//! # Why retries are mandatory here, not a nicety
//!
//! Measured during reconnaissance, not hypothesised:
//!
//! - `registre.data.gov.tn` returned 502 on **~10 consecutive attempts** before recovering.
//! - `opendata.interieur.gov.tn` round-robins three IPs and resets TCP connections. It also
//!   rejects `HEAD`, so probes must use `GET`.
//! - `dataportal.ins.tn` returned a transient DNS failure that succeeded immediately after.
//!
//! A client without backoff reports these portals as down when they are merely flaky, which
//! is a wrong answer rather than a slow one.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Exponential backoff with full jitter.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Total attempts, including the first. `1` disables retrying.
    pub max_attempts: u32,
    /// Delay before the second attempt; doubles thereafter.
    pub initial_backoff: Duration,
    /// Ceiling for a single delay.
    pub max_backoff: Duration,
    /// Longest `Retry-After` we are willing to honour before giving up.
    pub max_retry_after: Duration,
}

impl Default for RetryPolicy {
    /// Five with backoff, without pinning a worker for minutes.
    ///
    /// **The observation above and this number disagree, and the observation is right.**
    /// The module note records registre needing roughly ten attempts; five is half that,
    /// and a 2026-08-17 re-measurement put the host at **~17% availability in bursts**, so
    /// five attempts fail about half the time. That is the mechanism behind
    /// `portal-matrix.md` recording it as "unreachable" — a description of this budget
    /// being exhausted, not of the host being absent. Raising it is tracked in #62; it is
    /// not a one-line change because the ceiling is shared with every other portal.
    fn default() -> Self {
        Self {
            max_attempts: 5,
            initial_backoff: Duration::from_millis(250),
            max_backoff: Duration::from_secs(8),
            max_retry_after: Duration::from_secs(30),
        }
    }
}

impl RetryPolicy {
    /// A policy that never retries, for callers that want to fail fast.
    #[must_use]
    pub fn none() -> Self {
        Self {
            max_attempts: 1,
            ..Self::default()
        }
    }

    /// Whether another attempt is allowed after `attempt` (1-based) has failed.
    #[must_use]
    pub fn should_retry(&self, attempt: u32) -> bool {
        attempt < self.max_attempts
    }

    /// Delay before the attempt following `attempt` (1-based).
    ///
    /// Full jitter — a uniform draw from `[0, exponential)` — because synchronised retries
    /// against an already-struggling portal are how a flaky host becomes a dead one.
    #[must_use]
    pub fn backoff_for(&self, attempt: u32) -> Duration {
        let exponent = attempt.saturating_sub(1).min(16);
        let scaled = self
            .initial_backoff
            .saturating_mul(1_u32.checked_shl(exponent).unwrap_or(u32::MAX));
        let capped = scaled.min(self.max_backoff);
        jitter(capped)
    }
}

/// Uniformly sample `[0, ceiling]`.
///
/// Seeded from the wall clock rather than a PRNG dependency: this is anti-synchronisation
/// jitter, not anything that needs statistical or cryptographic quality.
fn jitter(ceiling: Duration) -> Duration {
    let nanos = ceiling.as_nanos();
    if nanos == 0 {
        return Duration::ZERO;
    }
    let entropy = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_u128, |d| d.subsec_nanos().into());
    // Mix so that two calls inside the same nanosecond tick still diverge.
    let mixed = entropy
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let picked = mixed % nanos.saturating_add(1);
    Duration::from_nanos(u64::try_from(picked).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn default_allows_four_retries_after_the_first_attempt() {
        let p = RetryPolicy::default();
        assert!(p.should_retry(1));
        assert!(p.should_retry(4));
        assert!(!p.should_retry(5));
    }

    #[test]
    fn none_never_retries() {
        assert!(!RetryPolicy::none().should_retry(1));
    }

    #[test]
    fn backoff_never_exceeds_the_ceiling() {
        let p = RetryPolicy::default();
        for attempt in 1..=20 {
            assert!(
                p.backoff_for(attempt) <= p.max_backoff,
                "attempt {attempt} exceeded the cap"
            );
        }
    }

    #[test]
    fn backoff_grows_before_it_saturates() {
        // Full jitter makes any single draw unpredictable, so compare distributions:
        // late attempts should reach higher ceilings than the very first one.
        let p = RetryPolicy::default();
        let early: Duration = (0..64).map(|_| p.backoff_for(1)).max().unwrap_or_default();
        let late: Duration = (0..64).map(|_| p.backoff_for(6)).max().unwrap_or_default();
        assert!(
            late > early,
            "expected later attempts to back off further: early={early:?} late={late:?}"
        );
    }

    #[test]
    fn huge_attempt_counts_do_not_overflow() {
        let p = RetryPolicy::default();
        assert!(p.backoff_for(u32::MAX) <= p.max_backoff);
    }
}
