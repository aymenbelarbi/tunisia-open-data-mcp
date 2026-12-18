//! A failure that will repeat is remembered briefly, and one that may not is not (#167).
//!
//! # The defect this file exists for
//!
//! A failed refresh was shared only with the callers already queued behind it. The next
//! caller started the work again: for a file that is over the size limit, over its parse
//! budget or in a format nothing reads, a full download and parse for every call.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_cache::{Cache, CachePolicy, ManualClock};
use tn_mcp_security::validate;

const WINDOW: u64 = 60;

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(3_600), Duration::from_secs(3_600))
        .with_failures_remembered_for(Duration::from_secs(WINDOW))
}

#[allow(clippy::ptr_arg)] // the cache takes `fn(&E)` with `E = String`
fn terminal(failure: &String) -> bool {
    failure.starts_with("too large")
}

fn cache() -> (Cache<u32>, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(1_000));
    (Cache::in_memory_with_clock(policy(), clock.clone()), clock)
}

/// A refresh that counts how often it ran and fails with `message`.
fn failing(
    runs: &Arc<AtomicUsize>,
    message: &'static str,
) -> impl FnOnce() -> std::future::Ready<Result<u32, String>> + use<> {
    let runs = Arc::clone(runs);
    move || {
        runs.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Err(message.to_owned()))
    }
}

#[tokio::test]
async fn a_terminal_failure_is_not_attempted_again_within_the_window() {
    let (cache, _clock) = cache();
    let key = validate::cache_key("too-large").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    let first = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large: 200 MiB"), terminal)
        .await
        .expect_err("fails");
    let second = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large: 200 MiB"), terminal)
        .await
        .expect_err("fails the same way");

    assert_eq!(first, second, "the same classified failure");
    assert_eq!(
        runs.load(Ordering::SeqCst),
        1,
        "no second download or parse"
    );
    assert_eq!(cache.remembered_failures(), 1);
    assert_eq!(cache.in_flight_count().await, 0);
}

#[tokio::test]
async fn after_the_window_the_next_call_attempts_the_work_again() {
    let (cache, clock) = cache();
    let key = validate::cache_key("window").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    let _ = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await;
    clock.advance_secs(WINDOW - 1);
    let _ = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await;
    assert_eq!(runs.load(Ordering::SeqCst), 1, "still inside the window");

    clock.advance_secs(2);
    let _ = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await;
    assert_eq!(runs.load(Ordering::SeqCst), 2, "the window passed");
}

#[tokio::test]
async fn a_transient_failure_is_not_remembered() {
    let (cache, _clock) = cache();
    let key = validate::cache_key("timeout").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    for _ in 0..3 {
        let _ = cache
            .get_or_refresh_remembering(&key, failing(&runs, "portal timed out"), terminal)
            .await;
    }

    assert_eq!(runs.load(Ordering::SeqCst), 3, "asked the portal each time");
    assert_eq!(cache.remembered_failures(), 0);
}

#[tokio::test]
async fn a_file_that_succeeds_after_the_window_is_served_and_the_failure_forgotten() {
    let (cache, clock) = cache();
    let key = validate::cache_key("fixed").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));
    let _ = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await;
    clock.advance_secs(WINDOW + 1);

    let got = cache
        .get_or_refresh_remembering(&key, || async { Ok::<u32, String>(4) }, terminal)
        .await
        .expect("the portal fixed the file");

    assert_eq!(*got.value, 4);
    // And a cached value is served whatever was remembered.
    let again = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await
        .expect("cached");
    assert_eq!(*again.value, 4);
}

#[tokio::test]
async fn remembered_failures_are_counted_in_the_entry_bound() {
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<u32> =
        Cache::in_memory_with_clock(policy().with_max_entries(4), clock.clone());
    let runs = Arc::new(AtomicUsize::new(0));

    for n in 0..20 {
        let key = validate::cache_key(&format!("bad-{n}")).unwrap();
        let _ = cache
            .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
            .await;
    }
    assert!(
        cache.remembered_failures() <= 4,
        "{}",
        cache.remembered_failures()
    );

    // Values and failures together stay within the bound.
    for n in 0..3 {
        let key = validate::cache_key(&format!("good-{n}")).unwrap();
        cache.insert_complete(&key, 1_u32).await.unwrap();
    }
    let key = validate::cache_key("one-more").unwrap();
    let _ = cache
        .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
        .await;
    assert!(
        cache.entry_count().await + cache.remembered_failures() <= 4 + 1,
        "{} values and {} failures",
        cache.entry_count().await,
        cache.remembered_failures()
    );

    // Expired ones are not counted.
    clock.advance_secs(WINDOW + 1);
    assert_eq!(cache.remembered_failures(), 0);
}

#[tokio::test]
async fn a_policy_without_a_window_remembers_nothing() {
    let cache: Cache<u32> = Cache::in_memory(CachePolicy::new(
        Duration::from_secs(60),
        Duration::from_secs(60),
    ));
    let key = validate::cache_key("no-window").unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    for _ in 0..2 {
        let _ = cache
            .get_or_refresh_remembering(&key, failing(&runs, "too large"), terminal)
            .await;
    }

    assert_eq!(runs.load(Ordering::SeqCst), 2);
}
