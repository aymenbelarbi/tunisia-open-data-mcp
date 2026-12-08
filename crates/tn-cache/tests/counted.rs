//! A cache counted into the process's metrics moves its counters.
//!
//! # The defect this file exists for (CODE-09)
//!
//! `cache_hits` and `cache_misses` were published in the shutdown snapshot and on
//! `/readyz`, and nothing incremented them: the hit ratio an operator read was
//! always empty, however well the cache was working. `Cache::counted_in` is how a
//! server connects its caches to its counters.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use tn_cache::{Cache, CachePolicy, ManualClock};
use tn_mcp_security::validate::cache_key;
use tn_observability::Metrics;

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

#[tokio::test]
async fn a_miss_then_a_hit_are_counted_as_such() {
    let metrics = Arc::new(Metrics::new());
    let cache: Cache<String> = Cache::in_memory(policy()).counted_in(Arc::clone(&metrics));
    let key = cache_key("catalogue").unwrap();

    let first = cache
        .get_or_refresh(&key, || async { Ok::<_, String>("v1".to_owned()) })
        .await
        .unwrap();
    assert_eq!(*first.value, "v1");
    let second = cache
        .get_or_refresh(&key, || async { Ok::<_, String>("never asked".to_owned()) })
        .await
        .unwrap();
    assert_eq!(*second.value, "v1");

    let counted = metrics.snapshot();
    assert_eq!((counted.cache_misses, counted.cache_hits), (1, 1));
    assert_eq!(counted.cache_hit_ratio(), Some(0.5));
}

#[tokio::test]
async fn a_stale_answer_after_a_failed_refresh_is_counted() {
    let metrics = Arc::new(Metrics::new());
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<String> =
        Cache::in_memory_with_clock(policy(), clock.clone()).counted_in(Arc::clone(&metrics));
    let key = cache_key("catalogue").unwrap();

    cache
        .get_or_refresh(&key, || async { Ok::<_, String>("v1".to_owned()) })
        .await
        .unwrap();
    clock.advance_secs(120);
    let stale = cache
        .get_or_refresh(&key, || async {
            Err::<String, _>("portal down".to_owned())
        })
        .await
        .expect("the last complete value, marked stale");
    assert!(stale.freshness.is_stale());

    let counted = metrics.snapshot();
    assert_eq!(counted.cache_stale_served, 1);
    assert_eq!(counted.cache_misses, 2, "both lookups needed a refresh");
}

#[tokio::test]
async fn a_discarded_partial_refresh_is_counted() {
    let metrics = Arc::new(Metrics::new());
    let cache: Cache<String> = Cache::in_memory(policy()).counted_in(Arc::clone(&metrics));
    cache.record_incomplete(&cache_key("crawl").unwrap(), "page 3 parsed to nothing");
    assert_eq!(metrics.snapshot().cache_incomplete_refreshes, 1);
}

#[tokio::test]
async fn an_uncounted_cache_moves_nothing() {
    // The control: without it, a counter that moved for every cache in the process
    // would pass the tests above.
    let metrics = Arc::new(Metrics::new());
    let _counted: Cache<String> = Cache::in_memory(policy()).counted_in(Arc::clone(&metrics));
    let other: Cache<String> = Cache::in_memory(policy());
    let key = cache_key("catalogue").unwrap();
    other
        .get_or_refresh(&key, || async { Ok::<_, String>("v1".to_owned()) })
        .await
        .unwrap();
    let counted = metrics.snapshot();
    assert_eq!((counted.cache_misses, counted.cache_hits), (0, 0));
}
