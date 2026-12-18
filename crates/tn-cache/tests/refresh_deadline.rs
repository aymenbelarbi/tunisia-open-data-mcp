//! A refresh has a deadline when a stale value exists, and stops when nobody wants it (#151).
//!
//! # The defect this file exists for
//!
//! `get_or_refresh` handed back an expired-but-usable value only after its refresh had
//! failed, so after expiry on a degraded portal every caller waited out the whole retry
//! window with a complete value in memory; and a refresh whose callers had all gone kept
//! running, holding the key's lock.
//!
//! Paused clock throughout: the tokio clock decides the deadlines, the injected
//! [`ManualClock`] decides what is stale.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use tn_cache::{ABANDONED_REFRESH_BOUND, Cache, CachePolicy, ManualClock, STALE_REFRESH_DEADLINE};
use tn_mcp_security::validate;
use tokio::time::{Instant, sleep};

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

/// A cache holding the value 1, past its TTL and inside its grace.
async fn stale_cache(name: &str) -> (Cache<u32>, tn_mcp_security::SafeKey) {
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<u32> = Cache::in_memory_with_clock(policy(), clock.clone());
    let key = validate::cache_key(name).unwrap();
    cache.insert_complete(&key, 1_u32).await.unwrap();
    clock.advance_secs(100);
    assert!(cache.get(&key).await.unwrap().freshness.is_stale());
    (cache, key)
}

/// Sets `dropped` when the refresh future is dropped before it finishes.
struct OnDrop(Arc<AtomicBool>);
impl Drop for OnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[tokio::test(start_paused = true)]
async fn a_stale_value_is_served_at_the_deadline_while_one_refresh_continues_and_fills_the_cache() {
    let (cache, key) = stale_cache("deadline").await;
    let runs = Arc::new(AtomicUsize::new(0));
    let refresh = |runs: Arc<AtomicUsize>| {
        move || async move {
            runs.fetch_add(1, Ordering::SeqCst);
            sleep(Duration::from_secs(1_000)).await;
            Ok::<u32, String>(2)
        }
    };

    let started = Instant::now();
    let first = cache
        .get_or_refresh(&key, refresh(Arc::clone(&runs)))
        .await
        .expect("the stale value");
    assert_eq!(started.elapsed(), STALE_REFRESH_DEADLINE);
    assert_eq!(*first.value, 1);
    assert!(first.freshness.is_stale(), "labelled with its age");
    assert!(first.freshness.age() >= Duration::from_secs(100));
    assert_eq!(cache.stale_served(), 1);

    // A second caller finds the refresh running: it does not start another, and it too is
    // answered at its own deadline.
    let started = Instant::now();
    let second = cache
        .get_or_refresh(&key, refresh(Arc::clone(&runs)))
        .await
        .expect("the stale value");
    assert_eq!(started.elapsed(), STALE_REFRESH_DEADLINE);
    assert_eq!(*second.value, 1);
    assert_eq!(runs.load(Ordering::SeqCst), 1, "exactly one refresh task");

    // Both callers have gone, and the refresh was not stopped: it fills the cache.
    sleep(Duration::from_secs(1_000)).await;
    let filled = cache.get(&key).await.expect("filled");
    assert_eq!(*filled.value, 2);
    assert!(!filled.freshness.is_stale());
    assert_eq!(cache.in_flight_count().await, 0);
}

#[tokio::test(start_paused = true)]
async fn a_caller_with_no_stale_value_waits_for_the_refresh_itself() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("no-stale").unwrap();

    let started = Instant::now();
    let got = cache
        .get_or_refresh(&key, || async {
            sleep(Duration::from_secs(100)).await;
            Ok::<u32, String>(5)
        })
        .await
        .expect("answered");

    assert_eq!(started.elapsed(), Duration::from_secs(100));
    assert_eq!(*got.value, 5);
}

#[tokio::test(start_paused = true)]
async fn a_refresh_nobody_waits_for_any_more_is_stopped_within_the_bound() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("abandoned").unwrap();
    let dropped = Arc::new(AtomicBool::new(false));

    let caller = {
        let (cache, key, dropped) = (cache.clone(), key.clone(), Arc::clone(&dropped));
        tokio::spawn(async move {
            cache
                .get_or_refresh(&key, || async move {
                    let _guard = OnDrop(dropped);
                    sleep(Duration::from_secs(10_000)).await;
                    Ok::<u32, String>(1)
                })
                .await
        })
    };
    sleep(Duration::from_secs(1)).await;
    caller.abort();
    let _ = caller.await;

    sleep(ABANDONED_REFRESH_BOUND / 2).await;
    assert!(
        !dropped.load(Ordering::SeqCst),
        "stopped before the bound: a refresh about to finish would be lost"
    );
    sleep(ABANDONED_REFRESH_BOUND).await;
    assert!(
        dropped.load(Ordering::SeqCst),
        "still running past the bound"
    );
    assert_eq!(cache.in_flight_count().await, 0, "the key's lock is free");
    assert!(cache.get(&key).await.is_none(), "nothing was published");
}

#[tokio::test(start_paused = true)]
async fn a_caller_that_arrives_within_the_bound_keeps_the_refresh_alive() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("rejoined").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));
    let refresh = |runs: Arc<AtomicUsize>| {
        move || async move {
            runs.fetch_add(1, Ordering::SeqCst);
            sleep(Duration::from_secs(30)).await;
            Ok::<u32, String>(7)
        }
    };

    let first = {
        let (cache, key, runs) = (cache.clone(), key.clone(), Arc::clone(&runs));
        tokio::spawn(async move { cache.get_or_refresh(&key, refresh(runs)).await })
    };
    sleep(Duration::from_secs(1)).await;
    first.abort();
    let _ = first.await;
    sleep(ABANDONED_REFRESH_BOUND / 2).await;

    let second = cache
        .get_or_refresh(&key, refresh(Arc::clone(&runs)))
        .await
        .expect("answered by the refresh already running");

    assert_eq!(*second.value, 7);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_value_that_ages_out_of_its_grace_while_waiting_is_not_served_at_the_deadline() {
    // The cache's own clock moves past `ttl + max_stale` while the refresh runs: the value
    // the caller read at the start is no longer one the policy allows, so the caller waits
    // for the refresh instead of being handed it (#151 review).
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<u32> = Cache::in_memory_with_clock(policy(), clock.clone());
    let key = validate::cache_key("aged-out").unwrap();
    cache.insert_complete(&key, 1_u32).await.unwrap();
    clock.advance_secs(100);

    let started = Instant::now();
    let got = cache
        .get_or_refresh(&key, {
            let clock = Arc::clone(&clock);
            move || async move {
                clock.advance_secs(10_000);
                sleep(Duration::from_secs(30)).await;
                Ok::<u32, String>(2)
            }
        })
        .await
        .expect("answered by the refresh");

    assert_eq!(*got.value, 2, "the aged-out value was not served");
    assert_eq!(started.elapsed(), Duration::from_secs(30));
}
