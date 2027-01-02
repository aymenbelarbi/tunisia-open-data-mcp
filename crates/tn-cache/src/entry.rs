//! What a cache holds, and what a caller gets back.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tn_observability::Trip;

use crate::policy::CachePolicy;

/// How old a served value is.
///
/// There is no `Expired` variant on purpose: a value past
/// [`CachePolicy::max_age`] is never handed to a caller, so it can never be
/// described to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Within the TTL. Still carries how long ago the value was written: a value served
    /// from inside its window was not fetched for this call, and the answer built from it
    /// must say when it was (#159).
    Fresh {
        /// How long ago the value was written; zero for one fetched for this call, and
        /// for an entry whose write time is ahead of a clock that moved backwards.
        age: Duration,
    },
    /// Past the TTL but inside the grace period, and served only because a
    /// refresh failed.
    Stale {
        /// How long ago the value was written.
        age: Duration,
    },
}

impl Freshness {
    /// Whether the caller should warn about this value.
    #[must_use]
    pub const fn is_stale(&self) -> bool {
        matches!(self, Self::Stale { .. })
    }

    /// How long ago the value was written, fresh or stale.
    ///
    /// Feeds `tn_mcp_common::CacheAge` and `ResultEnvelope::from_cache`, which date the
    /// answer from it: a value served from inside its window was not fetched for this
    /// call, and the answer must not say it was (#159). With [`Self::is_stale`] it is
    /// everything a caller needs.
    #[must_use]
    pub const fn age(&self) -> Duration {
        match self {
            Self::Fresh { age } | Self::Stale { age } => *age,
        }
    }
}

/// A value and how much to trust its age.
///
/// The two travel together so a caller cannot read the value without seeing the
/// freshness — it has to destructure or reach through a named field either way.
/// `tn-mcp-common` turns [`Freshness::Stale`] into `Caveat::Stale`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached<T> {
    /// The cached value. Always complete — see
    /// [`Cache::insert_complete`](crate::Cache::insert_complete).
    pub value: T,
    /// How old it is.
    pub freshness: Freshness,
    /// The reuse-conditions register ids of the sources the value was built from, as they
    /// were when it was stored. Empty when the cache was given none. A value read back
    /// keeps them, so a cached value does not lose the terms it came with (#179). They are
    /// references, not a statement of what may be done with the value.
    pub terms_refs: Vec<String>,
}

impl<T> Cached<T> {
    /// Take the value, discarding the freshness.
    ///
    /// Named to be conspicuous in review: dropping the freshness is exactly how
    /// a stale answer gets presented as a current one.
    ///
    /// It happened anyway, five times, without this — `cached.value` is an ordinary field
    /// access and needs no conspicuous name. `tests/conformance/tests/cache_freshness.rs`
    /// is what catches it now: every `get_or_refresh` caller is in a ledger, and each must
    /// contain the read. A caller reaching for this instead would be listed there and
    /// would carry no acceptable needle, so it fails — which is the intended outcome, and
    /// the reason this stays rather than being deleted for having no in-tree consumer.
    #[must_use]
    pub fn into_value_ignoring_freshness(self) -> T {
        self.value
    }
}

/// A stored value with the timestamp used to age it.
///
/// Serialized to disk as-is, so the on-disk format is a single flat object per
/// key — the `Arc` is written as the value it holds. Only ever constructed for
/// **complete** values.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredEntry<T> {
    /// The on-disk format this entry was written in. A file with another number is
    /// discarded at load, so a release that changes the stored type cannot read an old
    /// entry as the new shape (#280). Files written before the field existed have none and
    /// are read as version 1, the shape they have.
    #[serde(default = "legacy_format_version")]
    pub(crate) format_version: u32,
    /// When the value was written, in epoch seconds.
    pub(crate) cached_at_unix: u64,
    /// The value, shared: every hit hands out this `Arc`, not a copy (CODE-15).
    pub(crate) value: Arc<T>,
    /// Register ids of the sources behind the value. Persisted, and absent from entries
    /// written before this field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) terms_refs: Vec<String>,
    /// By which route the value came and which sites were read unencrypted for it, where its
    /// refresh said so. Kept because the value is handed out long after the request that
    /// fetched it, and each answer built from it says how it was reached (ADR-0039).
    #[serde(default)]
    pub(crate) trip: Trip,
    /// What the value weighs against the cache's byte budget; zero without one. Not
    /// persisted: only an in-memory cache takes a budget.
    #[serde(skip)]
    pub(crate) weight: usize,
    /// Its place in the order entries reached the in-memory map, numbered under the write
    /// lock: what eviction means by oldest. Not persisted; entries read back from disk are
    /// numbered as they load, oldest write first.
    #[serde(skip)]
    pub(crate) order: u64,
}

/// The format entries are written in now. Raise it when the stored shape changes, even in
/// a way that still decodes (a new field with a default): older files are then discarded
/// at load and fetched again.
///
/// 2 since `trip` was added.
pub(crate) const FORMAT_VERSION: u32 = 2;

/// What an entry file with no `format_version` is: the shape this field was added to.
pub(crate) const fn legacy_format_version() -> u32 {
    1
}

/// Whether a clock reading says anything about the time. Zero is the reading of a clock
/// set before the Unix epoch (see [`crate::SystemClock`]).
pub(crate) const fn clock_is_known(now_unix: u64) -> bool {
    now_unix > 0
}

impl<T> StoredEntry<T> {
    /// Classify this entry against a policy, or `None` if it is too old to
    /// serve at all.
    pub(crate) fn freshness(&self, now_unix: u64, policy: &CachePolicy) -> Option<Freshness> {
        // A clock reading of zero is `SystemClock`'s answer for a time before the Unix
        // epoch: the age is unknown, so nothing is served (#286). Without this the
        // subtraction below gave age zero and a persisted entry looked fresh.
        if !clock_is_known(now_unix) {
            return None;
        }
        // Saturating: a clock that moved backwards makes the entry look new
        // rather than producing an enormous age.
        let age = Duration::from_secs(now_unix.saturating_sub(self.cached_at_unix));

        if age <= policy.ttl() {
            Some(Freshness::Fresh { age })
        } else if age <= policy.max_age() {
            Some(Freshness::Stale { age })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn policy() -> CachePolicy {
        CachePolicy::new(Duration::from_secs(60), Duration::from_secs(30))
    }

    fn entry(at: u64) -> StoredEntry<&'static str> {
        StoredEntry {
            format_version: FORMAT_VERSION,
            cached_at_unix: at,
            value: Arc::new("v"),
            terms_refs: Vec::new(),
            trip: Trip::default(),
            weight: 0,
            order: 0,
        }
    }

    #[test]
    fn inside_the_ttl_is_fresh() {
        assert_eq!(
            entry(1_000).freshness(1_000, &policy()),
            Some(Freshness::Fresh {
                age: Duration::ZERO
            })
        );
        // A fresh value still says how old it is (#159).
        assert_eq!(
            entry(1_000).freshness(1_060, &policy()),
            Some(Freshness::Fresh {
                age: Duration::from_secs(60)
            })
        );
    }

    #[test]
    fn past_the_ttl_but_inside_the_grace_period_is_stale() {
        let f = entry(1_000).freshness(1_061, &policy()).unwrap();
        assert!(f.is_stale());
        assert_eq!(f.age(), Duration::from_secs(61));

        assert!(entry(1_000).freshness(1_090, &policy()).unwrap().is_stale());
    }

    #[test]
    fn past_the_grace_period_is_not_served_at_all() {
        // 90s is ttl + max_stale; 91 is past it.
        assert_eq!(entry(1_000).freshness(1_091, &policy()), None);
        assert_eq!(entry(1_000).freshness(9_999, &policy()), None);
    }

    #[test]
    fn a_clock_that_moved_backwards_does_not_make_an_entry_ancient() {
        // Saturating subtraction: the entry looks brand new rather than
        // wrapping to an age of half a billion years.
        assert_eq!(
            entry(2_000).freshness(1_000, &policy()),
            Some(Freshness::Fresh {
                age: Duration::ZERO
            })
        );
    }

    #[test]
    fn a_clock_at_the_epoch_serves_nothing() {
        assert_eq!(entry(1_800_000_000).freshness(0, &policy()), None);
        assert_eq!(entry(0).freshness(0, &policy()), None);
    }

    #[test]
    fn a_never_policy_serves_nothing_even_at_zero_age() {
        let never = CachePolicy::never();
        assert_eq!(
            entry(1_000).freshness(1_000, &never),
            Some(Freshness::Fresh {
                age: Duration::ZERO
            })
        );
        // Zero TTL means anything at all past the same second is gone; the
        // cache itself short-circuits before reaching here.
        assert_eq!(entry(1_000).freshness(1_001, &never), None);
    }
}
