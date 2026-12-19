//! Time, as an injectable dependency.
//!
//! Freshness is computed from **wall-clock seconds since the Unix epoch**,
//! not [`std::time::Instant`]. An `Instant` is meaningless across a process
//! restart, and the whole point of the disk layer is that it survives one.
//!
//! The cost of wall-clock time is that it can move backwards — an NTP step, a
//! VM resuming from a snapshot. Every such move makes entries look *younger*
//! than they are, so the failure mode is serving something stale a little
//! longer, never serving something that was never written.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Source of the current time.
pub trait Clock: fmt::Debug + Send + Sync {
    /// Seconds since the Unix epoch.
    fn now_unix(&self) -> u64;
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// Returns 0 if the system clock is set before the Unix epoch.
    ///
    /// Zero means the age of every entry is unknown, so the cache refuses to serve
    /// anything and refetches (`StoredEntry::freshness` returns `None` for it). That is
    /// the right direction to fail in: a broken clock should cost a request, not hand
    /// back data whose age is unknown. Nothing is deleted while the clock reads zero:
    /// the entries are not too old, the clock is wrong (#286).
    fn now_unix(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

/// A clock that only moves when told to.
///
/// Public rather than test-only because the server crates need it too: testing
/// a twelve-hour crawl TTL should not take twelve hours, and should not be done
/// by lowering the TTL until the test is no longer testing the real policy.
///
/// # Examples
///
/// ```
/// use tn_cache::{Clock, ManualClock};
///
/// let clock = ManualClock::new(1_000);
/// assert_eq!(clock.now_unix(), 1_000);
/// clock.advance_secs(3_600);
/// assert_eq!(clock.now_unix(), 4_600);
/// ```
#[derive(Debug)]
pub struct ManualClock(AtomicU64);

impl ManualClock {
    /// Start at a given epoch second.
    #[must_use]
    pub const fn new(now_unix: u64) -> Self {
        Self(AtomicU64::new(now_unix))
    }

    /// Move forward.
    pub fn advance_secs(&self, secs: u64) {
        self.0.fetch_add(secs, Ordering::SeqCst);
    }

    /// Jump to a specific time.
    pub fn set(&self, now_unix: u64) {
        self.0.store(now_unix, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_unix(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_system_clock_is_after_the_projects_start() {
        // Sanity, not precision: anything before 2020 means the clock is unset,
        // which would silently disable every TTL in the family.
        assert!(SystemClock.now_unix() > 1_577_836_800);
    }

    #[test]
    fn the_manual_clock_only_moves_when_told() {
        let clock = ManualClock::new(100);
        assert_eq!(clock.now_unix(), 100);
        assert_eq!(clock.now_unix(), 100);
        clock.advance_secs(50);
        assert_eq!(clock.now_unix(), 150);
        clock.set(0);
        assert_eq!(clock.now_unix(), 0);
    }
}
