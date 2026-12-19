//! The cache directory and its entry files are checked before use (#320, ADR-0009 decision 6).
//!
//! Permission bits mean something only on Unix, so the tests are gated to it.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_cache::{Cache, CacheError, CachePolicy, ManualClock};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tn-cache-private-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

fn mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn key(name: &str) -> tn_mcp_security::SafeKey {
    tn_mcp_security::validate::cache_key(name).expect("key")
}

/// Everything logged while `run` runs.
async fn logged<F: std::future::Future>(run: F) -> (F::Output, String) {
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let sink = Sink::default();
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::callsite::rebuild_interest_cache();
    let output = run.await;
    let text = String::from_utf8_lossy(&sink.0.lock().unwrap()).into_owned();
    (output, text)
}

/// Write one entry with the real clock, close the cache, and return the entry's file.
async fn one_entry(dir: &std::path::Path, name: &str, value: &str) -> PathBuf {
    let cache: Cache<String> = Cache::open(policy(), dir).await.expect("open");
    cache
        .insert_complete(&key(name), value.to_owned())
        .await
        .unwrap();
    drop(cache);
    dir.join(format!("{name}.json"))
}

#[tokio::test]
async fn a_directory_the_server_creates_is_owner_only() {
    let dir = scratch("create");
    let nested = dir.join("a").join("b");
    let cache: Cache<String> = Cache::open(policy(), &nested).await.expect("open");
    assert_eq!(mode(&nested), 0o700);
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_directory_other_users_can_write_to_is_refused() {
    for bad in [0o770, 0o707, 0o777, 0o720] {
        let dir = scratch("writable");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(bad)).unwrap();
        let refused = Cache::<String>::open(policy(), &dir).await;
        assert!(
            matches!(refused, Err(CacheError::UnsafeDirectory { .. })),
            "{bad:o}: {refused:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test]
async fn a_directory_that_is_only_readable_by_others_is_used_with_a_warning() {
    let dir = scratch("readable");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (opened, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    assert!(opened.is_ok());
    assert!(log.contains("readable by other users"), "{log}");
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_directory_that_belongs_to_another_user_is_refused() {
    let dir = scratch("foreign");
    std::fs::create_dir_all(&dir).unwrap();
    // Only a privileged process can give a directory away; elsewhere there is nothing to test.
    if std::os::unix::fs::chown(&dir, Some(54_321), None).is_err() {
        eprintln!("skipped: cannot chown here");
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let refused = Cache::<String>::open(policy(), &dir).await;
    assert!(
        matches!(&refused, Err(CacheError::UnsafeDirectory { reason, .. }) if reason.contains("belongs to user 54321")),
        "{refused:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_oversized_entry_file_is_skipped_with_a_warning() {
    let dir = scratch("oversized");
    let file = one_entry(&dir, "catalogue", "real").await;
    // A sparse file over the cap: it costs no disk and is never read.
    let planted = dir.join("planted.json");
    std::fs::File::create(&planted)
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    assert!(file.exists());

    let (cache, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    let cache = cache.expect("open");
    assert!(log.contains("planted.json"), "{log}");
    assert!(log.contains("byte limit"), "{log}");
    assert!(cache.get(&key("planted")).await.is_none());
    assert_eq!(
        cache
            .get(&key("catalogue"))
            .await
            .expect("real one kept")
            .value
            .as_str(),
        "real"
    );
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_entry_file_writable_by_others_or_owned_by_another_user_is_skipped() {
    let dir = scratch("policy");
    let good = one_entry(&dir, "good", "kept").await;
    let loose = one_entry(&dir, "loose", "planted").await;
    std::fs::set_permissions(&loose, std::fs::Permissions::from_mode(0o666)).unwrap();
    let foreign = one_entry(&dir, "foreign", "planted").await;
    let chowned = std::os::unix::fs::chown(&foreign, Some(54_321), None).is_ok();
    assert!(good.exists());

    let (cache, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    let cache = cache.expect("open");
    assert!(log.contains("loose.json"), "{log}");
    assert!(log.contains("writable by other users"), "{log}");
    assert!(cache.get(&key("loose")).await.is_none());
    if chowned {
        assert!(log.contains("foreign.json"), "{log}");
        assert!(cache.get(&key("foreign")).await.is_none());
    }
    assert!(cache.get(&key("good")).await.is_some());
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_symlinked_entry_file_is_skipped() {
    let dir = scratch("symlink");
    let real = one_entry(&dir, "real", "value").await;
    std::os::unix::fs::symlink(&real, dir.join("alias.json")).unwrap();
    let (cache, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    let cache = cache.expect("open");
    assert!(log.contains("not a regular file"), "{log}");
    assert!(cache.get(&key("alias")).await.is_none());
    assert!(cache.get(&key("real")).await.is_some());
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The stored time is the file's own claim: forged to now, it must not make an old file fresh.
#[tokio::test]
async fn a_forged_write_time_does_not_make_an_old_entry_fresh() {
    let dir = scratch("forged");
    std::fs::create_dir_all(&dir).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    // Written an hour past the 11-minute grace, claiming to have been written just now.
    let file = dir.join("catalogue.json");
    std::fs::write(
        &file,
        format!(r#"{{"cached_at_unix":{now},"value":"forged"}}"#),
    )
    .unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(3_600);
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();

    let cache: Cache<String> =
        Cache::open_with_clock(policy(), &dir, Arc::new(ManualClock::new(now)))
            .await
            .expect("open");
    assert!(
        cache.get(&key("catalogue")).await.is_none(),
        "an entry whose file is an hour old must not be served as fresh"
    );
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}
