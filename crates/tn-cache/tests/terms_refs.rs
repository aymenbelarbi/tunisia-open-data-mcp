//! A cached value keeps the register ids of the sources it was built from (#179).
//!
//! The ids are references to entries in the reuse-conditions register. They say nothing
//! about what may be done with the value, and the cache neither reads nor enforces them.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_cache::{Cache, CachePolicy};
use tn_mcp_security::{SafeKey, validate};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

fn key(name: &str) -> SafeKey {
    validate::cache_key(name).expect("a safe key")
}

#[tokio::test]
async fn a_value_read_back_carries_its_source_terms_ids() {
    let cache: Cache<String> =
        Cache::in_memory(policy()).with_terms_refs(vec!["interieur".to_owned()]);
    cache
        .insert_complete(&key("divisions"), "value".to_owned())
        .await
        .expect("insert");
    let hit = cache.get(&key("divisions")).await.expect("a hit");
    assert_eq!(*hit.value, "value");
    assert_eq!(hit.terms_refs, ["interieur"]);
}

#[tokio::test]
async fn an_entry_can_name_its_own_ids_where_a_cache_mixes_sources() {
    let cache: Cache<String> = Cache::in_memory(policy());
    cache
        .insert_complete_with_terms(
            &key("joined"),
            "v".to_owned(),
            vec!["agridata".to_owned(), "data-gov-tn".to_owned()],
        )
        .await
        .expect("insert");
    cache
        .insert_complete(&key("plain"), "v".to_owned())
        .await
        .expect("insert");
    assert_eq!(
        cache.get(&key("joined")).await.expect("hit").terms_refs,
        ["agridata", "data-gov-tn"]
    );
    assert!(
        cache
            .get(&key("plain"))
            .await
            .expect("hit")
            .terms_refs
            .is_empty()
    );
}

#[tokio::test]
async fn a_refreshed_value_carries_them_too() {
    let cache: Cache<String> =
        Cache::in_memory(policy()).with_terms_refs(vec!["environnement".to_owned()]);
    let got = cache
        .get_or_refresh(&key("fresh"), || async { Ok::<_, String>("v".to_owned()) })
        .await
        .expect("refresh");
    assert_eq!(got.terms_refs, ["environnement"]);
    let again = cache.get(&key("fresh")).await.expect("hit");
    assert_eq!(again.terms_refs, ["environnement"]);
}

#[tokio::test]
async fn the_ids_survive_a_round_trip_through_the_disk() {
    let dir = std::env::temp_dir().join(format!(
        "tn-cache-terms-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let cache: Cache<String> = Cache::open(policy(), &dir).await.expect("open");
        cache
            .insert_complete_with_terms(&key("kept"), "v".to_owned(), vec!["ins".to_owned()])
            .await
            .expect("insert");
    }
    let reopened: Cache<String> = Cache::open(policy(), &dir).await.expect("reopen");
    let hit = reopened.get(&key("kept")).await.expect("loaded from disk");
    assert_eq!(hit.terms_refs, ["ins"]);
    let _ = std::fs::remove_dir_all(&dir);
}
