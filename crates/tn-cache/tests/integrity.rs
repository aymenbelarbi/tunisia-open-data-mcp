//! What a persisted entry file must be to be trusted (#280): a known format version, a
//! name of its own on every filesystem, and a size the loader will read. The integrity
//! control is the private directory (`private_dir.rs`), not a checksum: ADR-0009.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_cache::{Cache, CachePolicy};
use tn_mcp_security::validate;

fn scratch(name: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "tn-cache-integrity-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(3_600), Duration::from_secs(3_600))
}

/// Wait for the background write of `file`; a refresh answers before it finishes.
async fn written(file: &std::path::Path) {
    for _ in 0..100 {
        if file.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{} was never written", file.display());
}

#[tokio::test]
async fn an_entry_in_another_format_version_is_discarded_and_the_next_call_refetches() {
    let dir = scratch("version");
    let key = validate::cache_key("catalogue").unwrap();
    {
        let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
        cache.insert_complete(&key, 7).await.unwrap();
    }
    let file = dir.join("catalogue.json");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"format_version\":2"), "{text}");
    std::fs::write(
        &file,
        text.replace("\"format_version\":2", "\"format_version\":99"),
    )
    .unwrap();

    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    assert!(
        cache.get(&key).await.is_none(),
        "an entry of another version is not served"
    );
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let got = cache
        .get_or_refresh(&key, move || async move {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok::<u32, String>(8)
        })
        .await
        .unwrap();
    assert_eq!(*got.value, 8);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the value was fetched again"
    );
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_file_written_before_versions_existed_is_an_older_format_and_is_fetched_again() {
    let dir = scratch("legacy");
    let key = validate::cache_key("catalogue").unwrap();
    {
        let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
        cache.insert_complete(&key, 7).await.unwrap();
    }
    let file = dir.join("catalogue.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let unversioned = text.replace("\"format_version\":2,", "");
    assert_ne!(unversioned, text);
    std::fs::write(&file, unversioned).unwrap();

    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    assert!(cache.get(&key).await.is_none());
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn keys_differing_only_by_case_never_share_a_file() {
    let dir = scratch("case");
    let lower = validate::cache_key("foo").unwrap();
    let upper = validate::cache_key("Foo").unwrap();
    let cache: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    cache.insert_complete(&lower, 1).await.unwrap();
    cache.insert_complete(&upper, 2).await.unwrap();
    written(&dir.join("foo.json")).await;

    // Both are served from memory; only the lower-case one has a file.
    assert_eq!(*cache.get(&lower).await.unwrap().value, 1);
    assert_eq!(*cache.get(&upper).await.unwrap().value, 2);
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    files.sort();
    assert_eq!(
        files,
        ["foo.json"],
        "an upper-case key is not written to disk"
    );
    drop(cache);

    let reopened: Cache<u32> = Cache::open(policy(), &dir).await.unwrap();
    assert_eq!(*reopened.get(&lower).await.unwrap().value, 1);
    assert!(reopened.get(&upper).await.is_none());
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Concurrent inserts of one key, and an eviction of it, leave the newer value on disk.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_inserts_of_one_key_leave_the_newest_value_on_disk() {
    let dir = scratch("concurrent");
    let key = validate::cache_key("hot").unwrap();
    let cache: Cache<u32> = Cache::open(policy().with_max_entries(1), &dir)
        .await
        .unwrap();
    let other = validate::cache_key("other").unwrap();

    for round in 0..20_u32 {
        let mut tasks = Vec::new();
        for n in 0..8_u32 {
            let cache = cache.clone();
            let key = key.clone();
            tasks.push(tokio::spawn(async move {
                cache.insert_complete(&key, round * 100 + n).await.unwrap();
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }
        // The value memory ended on is the one disk must end on.
        let in_memory = *cache.get(&key).await.unwrap().value;
        cache.insert_complete(&other, 0).await.unwrap(); // evicts `hot`
        cache.insert_complete(&key, in_memory).await.unwrap(); // and it is back
        // A little time for the spawned writes.
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(
            dir.join("hot.json").exists(),
            "round {round}: the re-inserted key's file is gone"
        );
        let on_disk: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("hot.json")).unwrap()).unwrap();
        assert_eq!(on_disk["value"], in_memory, "round {round}");
    }
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}
