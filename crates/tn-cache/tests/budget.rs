//! Shared values and the byte budget (CODE-15).
//!
//! Until 2026-12-08 every hit cloned the whole value — paging through a parsed spreadsheet
//! copied the table to return fifty rows — and the only bound was a count, so sixty-four
//! parsed tables could hold tens of gigabytes. These check the two halves of the fix: a hit
//! hands out the stored `Arc`, and a cache with a [`ByteBudget`] stays under it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use tn_cache::{ByteBudget, Cache, CachePolicy, ManualClock};
use tn_mcp_security::{SafeKey, validate};

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

fn key(name: &str) -> SafeKey {
    validate::cache_key(name).expect("a valid key")
}

/// A budgeted cache whose clock stands still, so every entry is written in the same second.
fn budgeted(max_bytes: usize) -> Cache<String> {
    Cache::in_memory_within_with_clock(
        policy(),
        // Weighed by length, so a test can choose exact weights.
        ByteBudget::new(max_bytes, String::len),
        Arc::new(ManualClock::new(1_000)),
    )
}

#[tokio::test]
async fn a_hit_hands_out_the_stored_value_not_a_copy() {
    let cache: Cache<String> = Cache::in_memory(policy());
    let k = key("shared");

    let fetched = cache
        .get_or_refresh(&k, || async { Ok::<_, String>("a large table".to_owned()) })
        .await
        .expect("refreshed");
    let hit = cache
        .get_or_refresh(&k, || async { Ok::<_, String>("not asked".to_owned()) })
        .await
        .expect("hit");
    let read = cache.get(&k).await.expect("held");

    assert!(
        Arc::ptr_eq(&fetched.value, &hit.value) && Arc::ptr_eq(&hit.value, &read.value),
        "a hit copied the value instead of sharing it"
    );
    // The cache's own reference and the three handed out: nothing else was made.
    assert_eq!(Arc::strong_count(&read.value), 4);
}

#[tokio::test]
async fn a_budget_drops_the_oldest_until_the_rest_fit() {
    let cache = budgeted(100);
    for (name, fill) in [("first", 'a'), ("second", 'b'), ("third", 'c')] {
        cache
            .insert_complete(&key(name), fill.to_string().repeat(40))
            .await
            .expect("stored");
    }

    // 120 bytes against 100: the first one written goes, and only it.
    assert!(
        cache.get(&key("first")).await.is_none(),
        "the oldest was kept"
    );
    assert!(cache.get(&key("second")).await.is_some());
    assert!(cache.get(&key("third")).await.is_some());
    assert_eq!(cache.held_bytes().await, 80);
}

#[tokio::test]
async fn a_value_heavier_than_the_whole_budget_is_kept_alone() {
    // Refusing it would make paging through a large table download and parse the file
    // again for every page; the parser's limits already bound how large it can be.
    let cache = budgeted(100);
    cache
        .insert_complete(&key("small"), "x".repeat(10))
        .await
        .expect("stored");
    cache
        .insert_complete(&key("huge"), "y".repeat(500))
        .await
        .expect("stored");

    assert!(cache.get(&key("small")).await.is_none());
    assert!(
        cache.get(&key("huge")).await.is_some(),
        "the newest was not kept"
    );
    assert_eq!(cache.entry_count().await, 1);

    // And it is the oldest the moment anything else arrives.
    cache
        .insert_complete(&key("next"), "z".repeat(10))
        .await
        .expect("stored");
    assert!(cache.get(&key("huge")).await.is_none());
    assert_eq!(cache.held_bytes().await, 10);
}

#[tokio::test]
async fn of_two_entries_written_in_the_same_second_the_earlier_goes() {
    // Ages are whole seconds, and `HashMap` order is random: without the order they were
    // written in, the entry just stored could be the one dropped. Twenty fresh caches, so
    // a coin flip would not pass by luck.
    for _ in 0..20 {
        let cache: Cache<String> = Cache::in_memory_with_clock(
            policy().with_max_entries(2),
            Arc::new(ManualClock::new(1_000)),
        );
        for name in ["one", "two", "three"] {
            cache
                .insert_complete(&key(name), name.to_owned())
                .await
                .expect("stored");
        }
        assert!(
            cache.get(&key("one")).await.is_none(),
            "the earliest was kept"
        );
        assert!(
            cache.get(&key("three")).await.is_some(),
            "the entry just stored was dropped"
        );
    }
}

#[tokio::test]
async fn the_entry_just_stored_is_never_the_one_dropped() {
    // A review finding on CODE-15: eviction sorted by write time, which is read before a
    // value is weighed, so a large table stored just after a small one could carry the
    // earlier time and be evicted the moment it arrived. Here the second entry's write
    // time is set earlier outright, as that race produced; it must still be kept.
    let clock = Arc::new(ManualClock::new(2_000));
    let cache: Cache<String> = Cache::in_memory_within_with_clock(
        policy(),
        ByteBudget::new(100, String::len),
        Arc::clone(&clock) as Arc<dyn tn_cache::Clock>,
    );
    cache
        .insert_complete(&key("first"), "a".repeat(60))
        .await
        .expect("stored");
    clock.set(1_990);
    cache
        .insert_complete(&key("second"), "b".repeat(60))
        .await
        .expect("stored");

    assert!(
        cache.get(&key("second")).await.is_some(),
        "the entry just stored was dropped for carrying an earlier write time"
    );
    assert!(cache.get(&key("first")).await.is_none());
}

#[tokio::test]
async fn a_cache_without_a_budget_weighs_nothing() {
    let cache: Cache<String> = Cache::in_memory(policy());
    cache
        .insert_complete(&key("unweighed"), "x".repeat(1_000))
        .await
        .expect("stored");
    assert_eq!(cache.held_bytes().await, 0);
    assert_eq!(cache.entry_count().await, 1);
}
