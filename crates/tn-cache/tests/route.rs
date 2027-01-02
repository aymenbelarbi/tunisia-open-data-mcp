//! A value keeps the route it came by, and every answer built from it is told.
//!
//! The refresh runs on a task of its own and the value is handed out for hours after it, so
//! neither the caller that started it nor the next one would otherwise learn that a site was
//! read through the relay (ADR-0039).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tn_cache::{Cache, CachePolicy, Clock, ManualClock};
use tn_mcp_security::validate;
use tn_observability::{Route, route};

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(3_600))
}

/// Ask for `key`, refreshing with a value that came by `came_by`, and say which route the
/// answer would name.
async fn asked(cache: &Cache<u32>, key: &str, came_by: Option<Route>) -> (u32, Option<Route>) {
    let key = validate::cache_key(key).unwrap();
    let (got, trip) = route::collect(cache.get_or_refresh(&key, move || async move {
        if let Some(route) = came_by {
            route::note(route);
        }
        Ok::<u32, String>(7)
    }))
    .await;
    (*got.unwrap().value, trip.route)
}

#[tokio::test]
async fn the_caller_of_a_refresh_and_every_later_one_learn_the_route() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    assert_eq!(
        asked(&cache, "a", Some(Route::Relay)).await,
        (7, Some(Route::Relay))
    );
    // Answered from memory: the refresh given here does not run.
    assert_eq!(
        asked(&cache, "a", Some(Route::Direct)).await,
        (7, Some(Route::Relay))
    );
    assert_eq!(
        asked(&cache, "b", Some(Route::Direct)).await,
        (7, Some(Route::Direct))
    );
    assert_eq!(asked(&cache, "c", None).await, (7, None));
}

#[tokio::test]
async fn callers_waiting_on_one_refresh_learn_its_route() {
    let cache: Cache<u32> = Cache::in_memory(policy());
    let key = validate::cache_key("a").unwrap();
    let refresh = || async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        route::note(Route::Relay);
        Ok::<u32, String>(7)
    };
    let one = route::collect(cache.get_or_refresh(&key, refresh));
    let two = route::collect(cache.get_or_refresh(&key, refresh));
    let (one, two) = tokio::join!(one, two);
    assert_eq!(
        (one.1.route, two.1.route),
        (Some(Route::Relay), Some(Route::Relay))
    );
}

/// A value read through the relay and then again directly is a direct one: the route of the
/// replaced value is not added to the new one's.
#[tokio::test]
async fn a_refreshed_value_takes_the_route_of_its_refresh() {
    let clock = Arc::new(ManualClock::new(1_798_800_000));
    let cache: Cache<u32> =
        Cache::in_memory_with_clock(policy(), Arc::clone(&clock) as Arc<dyn Clock>);
    assert_eq!(
        asked(&cache, "a", Some(Route::Relay)).await.1,
        Some(Route::Relay)
    );
    clock.advance_secs(120);
    assert_eq!(
        asked(&cache, "a", Some(Route::Direct)).await.1,
        Some(Route::Direct)
    );
}

/// A stale value served because its refresh failed is named by its own route.
#[tokio::test]
async fn a_value_served_after_a_failed_refresh_keeps_its_route() {
    let clock = Arc::new(ManualClock::new(1_798_800_000));
    let cache: Cache<u32> =
        Cache::in_memory_with_clock(policy(), Arc::clone(&clock) as Arc<dyn Clock>);
    let _ = asked(&cache, "a", Some(Route::Relay)).await;
    clock.advance_secs(120);
    let key = validate::cache_key("a").unwrap();
    let (got, trip) =
        route::collect(cache.get_or_refresh(&key, || async { Err::<u32, _>("down".to_owned()) }))
            .await;
    assert!(got.unwrap().freshness.is_stale());
    assert_eq!(trip.route, Some(Route::Relay));
}

/// A site read without encryption is named in every answer built from the kept value, on disk
/// and after a restart too (#691).
#[tokio::test]
async fn a_read_in_the_clear_is_remembered_with_the_value() {
    let dir: PathBuf = std::env::temp_dir().join(format!("tn-cache-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let key = validate::cache_key("a").unwrap();
    let named = |trip: route::Trip| trip.in_the_clear.into_iter().collect::<Vec<_>>();
    {
        let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
        let refresh = || async {
            route::note_in_the_clear("a.example");
            Ok::<u32, String>(7)
        };
        for _ in 0..2 {
            let (_, trip) = route::collect(cache.get_or_refresh(&key, refresh)).await;
            assert_eq!(named(trip), ["a.example"]);
        }
        written(&dir).await;
    }
    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    let (got, trip) = route::collect(cache.get(&key)).await;
    assert_eq!(
        (*got.unwrap().value, named(trip)),
        (7, vec!["a.example".to_owned()])
    );
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wait for the entry `a` to be on disk: it is written after its caller is answered.
async fn written(dir: &std::path::Path) {
    for _ in 0..100 {
        if dir.join("a.json").exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn the_route_survives_a_restart() {
    let dir: PathBuf = std::env::temp_dir().join(format!("tn-cache-route-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
        let _ = asked(&cache, "a", Some(Route::Relay)).await;
        written(&dir).await;
    }
    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    assert_eq!(asked(&cache, "a", None).await, (7, Some(Route::Relay)));
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}
