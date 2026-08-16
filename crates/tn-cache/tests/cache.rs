//! Behavioural tests for the two rules this crate exists to enforce: one owner
//! per cache directory, and stale-complete may be served where partial may not.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_cache::{Cache, CacheError, CachePolicy, Clock as _, ManualClock, policy::presets};
use tn_mcp_security::validate;

/// A directory nobody else is using.
///
/// Hand-rolled rather than pulling in `tempfile`: this crate deliberately adds
/// no third-party dependency, and the helper is five lines.
fn scratch(name: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tn-cache-test-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &PathBuf) {
    let _ = std::fs::remove_dir_all(dir);
}

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

// ------------------------------------------------------------ single owner

#[tokio::test]
async fn a_second_process_cannot_open_the_same_cache_directory() {
    let dir = scratch("owner");
    let first: Cache<String> = Cache::open(policy(), &dir).await.expect("first open");

    let second = Cache::<String>::open(policy(), &dir).await;
    match second {
        Err(CacheError::AlreadyOwned { lock, .. }) => {
            // The message has to name the file, or the operator has nothing to act on.
            assert!(lock.ends_with(".owner.lock"), "got {lock:?}");
        }
        Err(other) => panic!("expected AlreadyOwned, got {other}"),
        Ok(_) => panic!("two owners were allowed to share a cache directory"),
    }

    drop(first);
    clean(&dir);
}

#[tokio::test]
async fn ownership_is_released_on_drop_so_a_clean_restart_works() {
    let dir = scratch("release");
    let first: Cache<String> = Cache::open(policy(), &dir).await.expect("first open");
    drop(first);

    let second: Cache<String> = Cache::open(policy(), &dir)
        .await
        .expect("a released directory should reopen");
    drop(second);
    clean(&dir);
}

// --------------------------------------------------- stale versus partial

#[tokio::test]
async fn a_stale_but_complete_value_is_served_when_a_refresh_fails() {
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<String> = Cache::in_memory_with_clock(policy(), clock.clone());
    let key = validate::cache_key("catalog").unwrap();

    cache
        .insert_complete(&key, "complete index".to_owned())
        .await
        .unwrap();

    // Past the TTL, inside the grace period.
    clock.advance_secs(120);

    let hit = cache
        .get_or_refresh(&key, || async { Err::<String, _>("portal returned 502") })
        .await
        .expect("a stale complete value should be served rather than an error");

    assert_eq!(hit.value, "complete index");
    assert!(hit.freshness.is_stale());
    assert_eq!(hit.freshness.age(), Duration::from_secs(120));
    assert_eq!(cache.stale_served(), 1, "serving stale must be counted");
}

#[tokio::test]
async fn past_the_grace_period_the_portal_error_surfaces() {
    // MCP-03's requirement, generalised: downtime eventually has to look like
    // downtime rather than like very old data.
    let clock = Arc::new(ManualClock::new(1_000));
    let cache: Cache<String> = Cache::in_memory_with_clock(policy(), clock.clone());
    let key = validate::cache_key("catalog").unwrap();

    cache.insert_complete(&key, "old".to_owned()).await.unwrap();
    clock.advance_secs(60 + 600 + 1);

    let err = cache
        .get_or_refresh(&key, || async { Err::<String, _>("portal returned 502") })
        .await
        .expect_err("beyond max_age the error must not be swallowed");
    assert_eq!(err, "portal returned 502");
}

#[tokio::test]
async fn recording_an_incomplete_refresh_leaves_the_previous_value_intact() {
    let cache: Cache<Vec<String>> = Cache::in_memory(policy());
    let key = validate::cache_key("crawl-index").unwrap();

    let full = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
    cache.insert_complete(&key, full.clone()).await.unwrap();

    // The interior portal reset the connection halfway through the crawl.
    cache.record_incomplete(&key, "crawl ended at page 11 of 21");

    let hit = cache.get(&key).await.expect("the old value should survive");
    assert_eq!(
        hit.value, full,
        "a partial crawl must not replace a complete one"
    );
    assert_eq!(
        cache.incomplete_records(),
        1,
        "the drift signal must be counted"
    );
}

#[tokio::test]
async fn there_is_no_way_to_publish_a_partial_value() {
    // Not an assertion so much as a note for the reader: `insert_complete` is
    // the only publishing method on `Cache`, and `record_incomplete` takes a
    // reason rather than a value. If that ever changes, this test's name is a
    // lie and the review should catch it.
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("k").unwrap();
    cache.record_incomplete(&key, "stopped early");
    assert!(
        cache.get(&key).await.is_none(),
        "recording an incomplete refresh must not create an entry"
    );
}

// ------------------------------------------------------------ persistence

#[tokio::test]
async fn entries_survive_a_reopen() {
    let dir = scratch("persist");
    let key = validate::cache_key("ins-catalogue").unwrap();

    {
        let cache: Cache<Vec<u32>> = Cache::open(policy(), &dir).await.unwrap();
        cache.insert_complete(&key, vec![1, 2, 3]).await.unwrap();
    }

    let reopened: Cache<Vec<u32>> = Cache::open(policy(), &dir).await.unwrap();
    let hit = reopened
        .get(&key)
        .await
        .expect("a persisted entry should load");
    assert_eq!(hit.value, vec![1, 2, 3]);
    assert!(!hit.freshness.is_stale());

    drop(reopened);
    clean(&dir);
}

#[tokio::test]
async fn an_entry_that_no_longer_decodes_is_skipped_rather_than_fatal() {
    let dir = scratch("decode");
    std::fs::create_dir_all(&dir).unwrap();
    // What a schema change leaves behind.
    std::fs::write(
        dir.join("stale-shape.json"),
        b"{\"cached_at_unix\":1,\"value\":{}}",
    )
    .unwrap();
    std::fs::write(dir.join("not-json.json"), b"<html>502 Bad Gateway</html>").unwrap();

    let cache: Cache<Vec<u32>> = Cache::open(policy(), &dir)
        .await
        .expect("a cache must open despite entries it can no longer read");

    let key = validate::cache_key("fresh").unwrap();
    cache.insert_complete(&key, vec![7]).await.unwrap();
    assert_eq!(cache.get(&key).await.unwrap().value, vec![7]);

    drop(cache);
    clean(&dir);
}

#[tokio::test]
async fn entries_already_past_their_grace_period_are_dropped_at_load() {
    let dir = scratch("expired");
    let key = validate::cache_key("old").unwrap();
    let clock = Arc::new(ManualClock::new(1_000));

    {
        let cache: Cache<u32> = Cache::open_with_clock(policy(), &dir, clock.clone())
            .await
            .unwrap();
        cache.insert_complete(&key, 42).await.unwrap();
    }

    // Well past ttl + max_stale.
    clock.advance_secs(100_000);
    let reopened: Cache<u32> = Cache::open_with_clock(policy(), &dir, clock.clone())
        .await
        .unwrap();
    assert!(
        reopened.get(&key).await.is_none(),
        "an entry too old to serve should not be loaded"
    );

    drop(reopened);
    clean(&dir);
}

// -------------------------------------------------------- refresh control

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_misses_collapse_into_one_upstream_refresh() {
    // A thundering herd is how a flaky portal becomes a down one: registre
    // answered 502 on roughly ten consecutive attempts during reconnaissance.
    let cache: Cache<u32> = Cache::in_memory(presets::catalog_metadata());
    let key = validate::cache_key("herd").unwrap();

    let calls = Arc::new(AtomicUsize::new(0));
    let in_flight = Arc::new(AtomicUsize::new(0));
    let max_in_flight = Arc::new(AtomicUsize::new(0));

    let mut tasks = Vec::new();
    for _ in 0..8_u32 {
        let (cache, key) = (cache.clone(), key.clone());
        let (calls, in_flight, max_in_flight) = (
            Arc::clone(&calls),
            Arc::clone(&in_flight),
            Arc::clone(&max_in_flight),
        );
        tasks.push(tokio::spawn(async move {
            cache
                .get_or_refresh(&key, || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    let now = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                    max_in_flight.fetch_max(now, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    in_flight.fetch_sub(1, Ordering::SeqCst);
                    Ok::<u32, String>(7)
                })
                .await
        }));
    }

    for task in tasks {
        let hit = task.await.unwrap().unwrap();
        assert_eq!(hit.value, 7);
    }

    assert_eq!(
        max_in_flight.load(Ordering::SeqCst),
        1,
        "refreshes for one key must not overlap"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "eight concurrent misses should produce one upstream call"
    );
}

#[tokio::test]
async fn a_fresh_hit_never_calls_the_refresher() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("warm").unwrap();
    cache.insert_complete(&key, 1).await.unwrap();

    let hit = cache
        .get_or_refresh(&key, || async {
            panic!("a fresh value must be served without touching the portal");
            #[expect(unreachable_code, reason = "types the never-taken branch")]
            Ok::<u32, String>(0)
        })
        .await
        .unwrap();
    assert_eq!(hit.value, 1);
}

/// A stale hit refreshes; it is not simply served.
///
/// The counterpart to `a_stale_but_complete_value_is_served_when_a_refresh_fails`,
/// and the half that was missing. Serving stale is the **fallback**, not the
/// behaviour — a reader who saw only that test could conclude that anything
/// inside the grace window is returned as-is.
///
/// `tn-ckan-server`'s `read_tabular` concluded exactly that. It called `get`
/// and served whatever came back, so with a 24-hour TTL and 24 hours of grace
/// it returned yesterday's spreadsheet for a full day without ever asking the
/// portal — while attaching a caveat that says *"the portal did not answer a
/// refresh"*. Nothing here contradicted it, because nothing here stated the
/// rule from this side.
#[tokio::test]
async fn a_stale_hit_is_refreshed_rather_than_served_when_the_portal_answers() {
    let clock = Arc::new(ManualClock::new(1_700_000_000));
    let cache: Cache<u32> = Cache::in_memory_with_clock(policy(), clock.clone());
    let key = validate::cache_key("tabular-resource").unwrap();

    cache.insert_complete(&key, 1).await.unwrap();

    // Past the 60-second TTL, inside the 600 seconds of grace: `get` alone
    // would hand this back.
    clock.advance_secs(120);
    let stale = cache
        .get(&key)
        .await
        .expect("still inside the grace period");
    assert!(stale.freshness.is_stale());
    assert_eq!(stale.value, 1, "and `get` would have served it");

    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let hit = cache
        .get_or_refresh(&key, || async move {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok::<u32, String>(2)
        })
        .await
        .unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 1, "the portal was asked");
    assert_eq!(hit.value, 2, "and its answer is what the caller gets");
    assert!(
        !hit.freshness.is_stale(),
        "a value that was just refreshed is not stale, and must not carry the caveat"
    );
}

// ------------------------------------------------------------ never-cache

#[tokio::test]
async fn a_never_policy_stores_nothing_and_always_refetches() {
    // INS observations. Routing them through the cache must still yield live
    // data, so a server cannot accidentally acquire a statistics cache by
    // reusing the same code path.
    let cache: Cache<u32> = Cache::in_memory(presets::ins_observations());
    let key = validate::cache_key("observations").unwrap();

    cache.insert_complete(&key, 1).await.unwrap();
    assert!(cache.get(&key).await.is_none(), "never() must not store");

    let calls = Arc::new(AtomicUsize::new(0));
    for _ in 0..3 {
        let calls = Arc::clone(&calls);
        let hit = cache
            .get_or_refresh(&key, || async move {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok::<u32, String>(99)
            })
            .await
            .unwrap();
        assert_eq!(hit.value, 99);
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "every call must reach upstream"
    );
}

#[tokio::test]
async fn a_never_policy_still_surfaces_portal_failures() {
    let cache: Cache<u32> = Cache::in_memory(presets::ins_observations());
    let key = validate::cache_key("observations").unwrap();
    cache.insert_complete(&key, 1).await.unwrap();

    let err = cache
        .get_or_refresh(&key, || async { Err::<u32, _>("INS is down") })
        .await
        .expect_err("there is nothing to fall back to");
    assert_eq!(err, "INS is down");
}

// ---------------------------------------------------------------- hygiene

#[tokio::test]
async fn invalidate_removes_from_memory_and_disk() {
    let dir = scratch("invalidate");
    let key = validate::cache_key("drift").unwrap();

    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    cache.insert_complete(&key, 5).await.unwrap();
    assert!(dir.join("drift.json").exists());

    cache.invalidate(&key).await.unwrap();
    assert!(cache.get(&key).await.is_none());
    assert!(
        !dir.join("drift.json").exists(),
        "the file should be gone too"
    );

    drop(cache);
    clean(&dir);
}

#[tokio::test]
async fn the_manual_clock_makes_a_twelve_hour_ttl_testable() {
    // The crawl index TTL is 12 hours. Testing it should not take 12 hours, and
    // should not require shortening the policy until the test stops covering it.
    let clock = Arc::new(ManualClock::new(1_700_000_000));
    let cache: Cache<u32> = Cache::in_memory_with_clock(presets::crawl_index(), clock.clone());
    let key = validate::cache_key("interieur-index").unwrap();

    cache.insert_complete(&key, 210).await.unwrap();
    assert!(!cache.get(&key).await.unwrap().freshness.is_stale());

    clock.advance_secs(13 * 60 * 60);
    assert!(
        cache.get(&key).await.unwrap().freshness.is_stale(),
        "13 hours in, a 12-hour TTL has expired"
    );
    assert_eq!(clock.now_unix(), 1_700_000_000 + 13 * 60 * 60);
}
