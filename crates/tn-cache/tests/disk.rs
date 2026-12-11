//! The disk layer: ownership that survives a crash, and writes that cannot
//! interleave or tear.
//!
//! # The defects this file exists for (CODE-29)
//!
//! - Ownership was the lock file's existence, removed on drop. `Drop` does not run
//!   when a process is killed, so one crash left the file behind and every later
//!   start was refused the directory: the INS server fell back to memory, and its
//!   catalogue was never persisted again until someone deleted the file by hand.
//! - Every write of a key staged through the same `<key>.json.tmp`, so two
//!   concurrent writes could rename each other's file — one of them failing with
//!   `NotFound` — and nothing was synced before the rename.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_cache::{Cache, CacheError, CachePolicy};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tn-cache-disk-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn policy() -> CachePolicy {
    CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600))
}

/// Everything logged while `run` runs, as text.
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
    // While only one dispatcher exists, `tracing` decides whether a call site is wanted
    // by asking the thread that reaches it first; a test on another thread with no
    // subscriber can cache "nobody" for a line this capture needs. A second dispatcher
    // kept alive makes it ask every subscriber, and the rebuild drops what was cached.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::callsite::rebuild_interest_cache();
    let output = run.await;
    let text = String::from_utf8_lossy(&sink.0.lock().unwrap()).into_owned();
    (output, text)
}

/// The environment variable that turns the helper below into a lock holder.
const HOLD: &str = "TN_CACHE_TEST_HOLD_DIR";

/// Not a test of its own: run by `a_lock_held_by_a_killed_process_is_taken_over`
/// as a separate process, which opens the cache, says so, and waits to be killed.
/// Run normally, with the variable unset, it does nothing.
#[test]
fn helper_holds_a_cache_until_killed() {
    let Ok(dir) = std::env::var(HOLD) else {
        return;
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let cache: Cache<String> = runtime
        .block_on(Cache::open(policy(), &dir))
        .expect("the helper opens the cache");
    println!("holding");
    std::io::stdout().flush().expect("flush");
    std::thread::sleep(Duration::from_secs(120));
    drop(cache);
}

/// Start the helper holding `dir`, and return once it holds it.
fn hold_in_another_process(dir: &Path) -> std::process::Child {
    let mut child = Command::new(std::env::current_exe().expect("this test binary"))
        .args([
            "--exact",
            "helper_holds_a_cache_until_killed",
            "--nocapture",
        ])
        .env(HOLD, dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the helper starts");
    let stdout = child.stdout.take().expect("stdout");
    let holding = BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .any(|line| line.contains("holding"));
    assert!(holding, "the helper never took the lock");
    child
}

#[tokio::test]
async fn a_lock_held_by_a_killed_process_is_taken_over() {
    let dir = scratch("killed");
    let mut holder = hold_in_another_process(&dir);

    // While it lives, it owns the directory.
    let refused = Cache::<String>::open(policy(), &dir).await;
    assert!(
        matches!(refused, Err(CacheError::AlreadyOwned { .. })),
        "a live owner must keep the directory: {:?}",
        refused.err()
    );

    // Killed, so nothing of its own runs on the way out: SIGKILL on Unix,
    // TerminateProcess on Windows. Its lock file stays behind, as after a crash.
    holder.kill().expect("kill");
    holder.wait().expect("reap");
    assert!(dir.join(".owner.lock").exists());

    let (reopened, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    assert!(
        reopened.is_ok(),
        "a crash must not lock the directory for ever: {:?}",
        reopened.err()
    );
    assert!(log.contains("took over a cache directory"), "{log}");
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_lock_file_left_behind_names_its_last_owner_and_is_taken_over() {
    // The same state a crash leaves, made by hand: a lock file naming a process,
    // held by nobody.
    let dir = scratch("left-behind");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".owner.lock"), "pid 4000000").unwrap();

    let (opened, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    assert!(opened.is_ok(), "{:?}", opened.err());
    assert!(log.contains("pid 4000000"), "{log}");
    drop(opened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_clean_close_leaves_nothing_to_take_over() {
    let dir = scratch("clean");
    let first: Cache<String> = Cache::open(policy(), &dir).await.expect("first");
    drop(first);

    let (second, log) = logged(Cache::<String>::open(policy(), &dir)).await;
    assert!(second.is_ok(), "{:?}", second.err());
    assert!(
        !log.contains("took over"),
        "a clean restart is not a takeover: {log}"
    );
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_refusal_no_longer_tells_anyone_to_delete_the_lock() {
    let dir = scratch("message");
    let first: Cache<String> = Cache::open(policy(), &dir).await.expect("first");
    let message = Cache::<String>::open(policy(), &dir)
        .await
        .expect_err("refused")
        .to_string();
    assert!(!message.contains("remove"), "{message}");
    assert!(
        message.contains("one process per cache directory"),
        "{message}"
    );
    drop(first);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn concurrent_writes_of_one_key_neither_fail_nor_leave_staging_files() {
    let dir = scratch("concurrent");
    let cache: Cache<String> = Cache::open(policy(), &dir).await.expect("open");
    let key = tn_mcp_security::validate::cache_key("catalogue").expect("key");

    // A failed disk write is logged, not returned — the value is still served from
    // memory — so the log is where a lost write shows.
    let ((), log) = logged(async {
        let writes: Vec<_> = (0..32)
            .map(|i| {
                let cache = cache.clone();
                let key = key.clone();
                tokio::spawn(async move { cache.insert_complete(&key, format!("value {i}")).await })
            })
            .collect();
        for write in writes {
            write.await.expect("joined").expect("every write lands");
        }
    })
    .await;
    assert!(!log.contains("not persisted"), "{log}");

    let staging: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    assert!(staging.is_empty(), "{staging:?}");
    drop(cache);

    // And what is on disk is one whole value.
    let reopened: Cache<String> = Cache::open(policy(), &dir).await.expect("reopen");
    let value = reopened.get(&key).await.expect("persisted").value;
    assert!(value.starts_with("value "), "{value}");
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn staging_files_an_interrupted_write_left_are_cleared_at_open() {
    let dir = scratch("stray");
    std::fs::create_dir_all(&dir).unwrap();
    let stray = dir.join("catalogue.7.json.tmp");
    std::fs::write(&stray, r#"{"half":"#).unwrap();

    let cache: Cache<String> = Cache::open(policy(), &dir).await.expect("open");
    assert!(!stray.exists());
    drop(cache);
    let _ = std::fs::remove_dir_all(&dir);
}
