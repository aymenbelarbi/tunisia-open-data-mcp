//! How long a value stays usable, and how long past that it may still be
//! served while a refresh is in flight.

use std::time::Duration;

/// Freshness rules for one cache.
///
/// Two durations, and they mean different things:
///
/// - `ttl` — how long a value is **fresh**. Inside it, callers get the value
///   with no caveat.
/// - `max_stale` — a grace period measured **from the end of the TTL**, not
///   from when the value was written. Inside it, a value may still be served,
///   but only labelled [`Freshness::Stale`](crate::Freshness::Stale) and only
///   when a refresh has just failed. Past it the cache reports a miss and the
///   caller sees the upstream error.
///
/// That last part is the whole design: MCP-03 requires INS downtime to fail
/// clearly rather than silently serve old statistics, so "serve stale forever"
/// is not an option the type can express.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachePolicy {
    ttl: Duration,
    max_stale: Duration,
    enabled: bool,
    max_entries: usize,
}

impl CachePolicy {
    /// A policy with a TTL and a stale grace period.
    #[must_use]
    pub const fn new(ttl: Duration, max_stale: Duration) -> Self {
        Self {
            ttl,
            max_stale,
            enabled: true,
            max_entries: Self::DEFAULT_MAX_ENTRIES,
        }
    }

    /// How many entries the in-memory map may hold before the oldest are dropped.
    ///
    /// # Nothing was ever removed
    ///
    /// The map had exactly one `remove`, in `invalidate`, which is called by a runbook and
    /// by nothing else. Entries past `ttl + max_stale` can no longer be served — `freshness`
    /// returns `None` for them — and they stayed anyway, so a long-running server's memory
    /// grew monotonically with the number of **distinct** keys it had ever seen.
    ///
    /// Expiry alone does not bound it, which is why there is a count as well: a burst of
    /// distinct reads inside one TTL is all fresh, all servable, and all resident.
    ///
    /// # It is a count; bytes are a [`ByteBudget`](crate::ByteBudget)
    ///
    /// 256 is chosen against the key spaces this family actually has, not against a memory
    /// figure. A cache whose values vary in size by orders of magnitude takes a byte budget
    /// as well, at construction; see `state-and-cache-policy.md` §4 for which do. The interior portal publishes 210 datasets and the environment ministry
    /// seven workbooks, so both fit whole; the INS dimension cache keys on
    /// `{cube}-{dimension}` over 78 cubes and can exceed it, and evicts the oldest when it
    /// does. Only one key space is genuinely unbounded — the national catalog's resource
    /// ids, whose values are parsed tables measured in megabytes — and the site that owns
    /// it sets its own smaller bound rather than making every caller pay for its shape.
    pub const DEFAULT_MAX_ENTRIES: usize = 256;

    /// Bound the in-memory map at `max`.
    ///
    /// Zero is treated as one: a cache that may hold nothing is `never()`, and saying it
    /// this way instead would make every insert a silent no-op.
    #[must_use]
    pub const fn with_max_entries(mut self, max: usize) -> Self {
        self.max_entries = if max == 0 { 1 } else { max };
        self
    }

    /// The in-memory entry bound.
    #[must_use]
    pub const fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// A policy that caches nothing.
    ///
    /// Reads always miss and writes are dropped, so a caller can route a
    /// never-cacheable surface through the same code path as everything else
    /// and still get live behaviour. This is what INS observations use.
    #[must_use]
    pub const fn never() -> Self {
        Self {
            max_entries: Self::DEFAULT_MAX_ENTRIES,
            ttl: Duration::ZERO,
            max_stale: Duration::ZERO,
            enabled: false,
        }
    }

    /// Whether this policy stores anything at all.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// How long a value stays fresh.
    #[must_use]
    pub const fn ttl(&self) -> Duration {
        self.ttl
    }

    /// The grace period after the TTL.
    #[must_use]
    pub const fn max_stale(&self) -> Duration {
        self.max_stale
    }

    /// Total time a value may be held before it stops being served entirely.
    #[must_use]
    pub const fn max_age(&self) -> Duration {
        self.ttl.saturating_add(self.max_stale)
    }
}

/// The TTL table from `docs/06-runbooks/cache-refresh.md`.
///
/// These are the runbook's defaults, kept in one place so eight servers cannot
/// drift apart on them. They are **not** portal business rules — a server that
/// knows better is free to build its own [`CachePolicy`] — but leaving them
/// unwritten would guarantee nine slightly different answers to "how long is a
/// catalog listing good for".
///
/// The invariant behind every row: **metadata outlives rows.** Catalog metadata
/// changes over days; agridata publishes station readings hourly.
pub mod presets {
    use std::time::Duration;

    use super::CachePolicy;

    const MINUTE: Duration = Duration::from_secs(60);
    const HOUR: Duration = Duration::from_secs(60 * 60);

    /// CKAN catalog metadata — 1 hour, 6 hours of grace.
    ///
    /// The generous grace period is deliberate. `registre.data.gov.tn` returned
    /// 502 on roughly ten consecutive attempts during reconnaissance; a catalog
    /// listing that is six hours old is a far better answer than an error.
    #[must_use]
    pub const fn catalog_metadata() -> CachePolicy {
        CachePolicy::new(HOUR, Duration::from_secs(6 * 60 * 60))
    }

    /// DataStore rows — 5 minutes, 15 minutes of grace.
    #[must_use]
    pub const fn datastore_rows() -> CachePolicy {
        CachePolicy::new(Duration::from_secs(5 * 60), Duration::from_secs(15 * 60))
    }

    /// Parsed tabular files — 24 hours, 24 hours of grace.
    ///
    /// Parsing is the expensive step and the files change rarely: the
    /// environment ministry publishes seven workbooks.
    #[must_use]
    pub const fn parsed_files() -> CachePolicy {
        // The default entry bound, not a tighter one: this preset has three callers with
        // very different key spaces — 210 interior pages, seven environment workbooks, and
        // the national catalog's resource ids — and only the third is unbounded. A bound
        // sized for the third would thrash the first, which fits whole with room to spare,
        // so the site with the unbounded key space narrows it there. See
        // `tn_ckan_server::rows::parsed_file_cache`.
        CachePolicy::new(
            Duration::from_secs(24 * 60 * 60),
            Duration::from_secs(24 * 60 * 60),
        )
    }

    /// The most the parsed files a cache holds may weigh together: 256 MiB.
    ///
    /// For a cache keyed on something a caller chooses — a resource id, a workbook, a
    /// page — whose values are parsed files. Sixty-four parsed tables was the old bound,
    /// and a table can hold five million cells, so the count alone allowed tens of
    /// gigabytes (CODE-15). A table heavier than this is kept alone rather than not at all;
    /// see [`ByteBudget`](crate::ByteBudget).
    pub const PARSED_FILES_BYTES: usize = 256 * 1024 * 1024;

    /// The most INS dimensions a cache holds may weigh together: 128 MiB.
    ///
    /// Keyed on cube and dimension, 78 cubes and up to 256 entries, and the indicator
    /// tree alone is 2.3 MB on the wire.
    pub const INS_DIMENSIONS_BYTES: usize = 128 * 1024 * 1024;

    /// The INS catalogue of 78 cubes — 24 hours.
    ///
    /// Metadata only. See [`ins_observations`] for the data itself.
    #[must_use]
    pub const fn ins_catalogue() -> CachePolicy {
        CachePolicy::new(
            Duration::from_secs(24 * 60 * 60),
            Duration::from_secs(12 * 60 * 60),
        )
    }

    /// INS observations — never cached.
    ///
    /// Required by MCP-03: portal downtime must fail clearly rather than
    /// silently serve stale statistics. A statistics agency's numbers presented
    /// without a date are worse than no numbers.
    #[must_use]
    pub const fn ins_observations() -> CachePolicy {
        CachePolicy::never()
    }

    /// HTML crawl indices — 12 hours.
    ///
    /// Covers the interior portal (210 datasets over 21 pages) and the register
    /// inventory. Both hosts are flaky, so the grace period is long.
    #[must_use]
    pub const fn crawl_index() -> CachePolicy {
        CachePolicy::new(
            Duration::from_secs(12 * 60 * 60),
            Duration::from_secs(12 * 60 * 60),
        )
    }

    /// A short window for deduplicating identical in-flight requests.
    #[must_use]
    pub const fn dedup_window() -> CachePolicy {
        CachePolicy::new(MINUTE, Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn never_caches_nothing_and_says_so() {
        let policy = CachePolicy::never();
        assert!(!policy.is_enabled());
        assert_eq!(policy.max_age(), Duration::ZERO);
    }

    #[test]
    fn max_age_is_ttl_plus_grace_not_either_alone() {
        let policy = CachePolicy::new(Duration::from_secs(60), Duration::from_secs(30));
        assert_eq!(policy.max_age(), Duration::from_secs(90));
    }

    #[test]
    fn metadata_outlives_rows_in_every_preset_pair() {
        // The one invariant the runbook states outright.
        assert!(presets::catalog_metadata().ttl() > presets::datastore_rows().ttl());
        assert!(presets::ins_catalogue().ttl() > presets::datastore_rows().ttl());
    }

    #[test]
    fn ins_observations_are_never_cached() {
        // MCP-03 requires downtime to fail loudly rather than serve old
        // statistics. If this test ever needs changing, the spec does too.
        assert!(!presets::ins_observations().is_enabled());
    }
}
