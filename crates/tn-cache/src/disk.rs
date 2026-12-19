//! The on-disk layer: one JSON file per key, one owner per directory.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tn_mcp_security::SafeKey;

use crate::entry::{FORMAT_VERSION, StoredEntry};
use crate::error::CacheError;

/// Name of the ownership lock.
///
/// It begins with a dot, and `tn_mcp_security::validate::cache_key` refuses any
/// key that does — so no cache entry can ever collide with the lock, and the
/// collision does not need a runtime check.
const LOCK_FILE: &str = ".owner.lock";

/// Suffix for entry files.
const ENTRY_SUFFIX: &str = ".json";

/// Suffix for the write-then-rename staging files.
const TEMP_SUFFIX: &str = ".json.tmp";

/// How many times a held lock is tried again before the refusal is believed, and
/// how long apart. A second in all; see [`DiskStore::open`].
const LOCK_RETRIES: u32 = 10;
const LOCK_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

/// Numbers each staging file, so two writes of one key never share one.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// A cache directory this process owns.
///
/// # Ownership is an operating-system lock
///
/// Taken at [`open`](DiskStore::open) with [`File::try_lock`] on `.owner.lock`, and
/// held for as long as the store holds the file. The kernel releases it when the
/// process ends, however it ends.
///
/// Until 2026-12-07 ownership was the lock file's *existence*, created exclusively
/// and removed on drop. `Drop` does not run on `SIGKILL`, an OOM kill or an abort, so
/// one crash left the file behind, and every later start found the directory
/// "owned" by a process that no longer existed: the INS server fell back to memory
/// with a warning, and its catalogue was never persisted again until someone deleted
/// the file by hand (CODE-29).
///
/// The file is never deleted. Deleting it on drop would let a second process lock
/// the old file while a third created and locked a new one at the same path, and
/// both would own the directory. Instead a clean drop empties it: a file that still
/// names a process when the lock is taken was left by one that did not end cleanly,
/// and that is logged.
#[derive(Debug)]
pub(crate) struct DiskStore {
    dir: PathBuf,
    /// The user the directory and its entry files must belong to.
    owner: crate::private::Owner,
    /// Holding it holds the lock.
    lock: File,
    /// A test holds the one permit to keep writes from finishing.
    #[cfg(test)]
    pub(crate) pause: std::sync::Arc<tokio::sync::Semaphore>,
}

impl DiskStore {
    /// Take ownership of `dir`, creating it if necessary.
    pub(crate) async fn open(dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        let dir = dir.as_ref().to_path_buf();
        // Created owner-only, then held to the same standard whether it was just made or
        // was already there (#320, ADR-0009 decision 6).
        crate::private::create_private_dir(&dir).map_err(|source| CacheError::Io {
            path: dir.clone(),
            source,
        })?;
        let owner = crate::private::check_dir(&dir)?;

        // Local, small and once per process: done in place rather than handed to
        // a blocking thread.
        //
        // A refusal is tried again for up to a second before it is believed. Windows
        // releases a killed process's locks after a delay that "depends upon available
        // system resources", so a server restarted right after a crash could be
        // refused by the process it replaced, and run from memory until its next
        // restart (found by review, 2026-12-08). A live owner costs the second opener
        // that second, once, at startup.
        let mut refusals = 0;
        let lock = loop {
            match take_ownership(&dir) {
                Err(CacheError::AlreadyOwned { .. }) if refusals < LOCK_RETRIES => {
                    refusals += 1;
                    tokio::time::sleep(LOCK_RETRY_PAUSE).await;
                }
                taken => break taken?,
            }
        };
        remove_stray_staging_files(&dir);
        Ok(Self {
            dir,
            owner,
            lock,
            #[cfg(test)]
            pause: std::sync::Arc::new(tokio::sync::Semaphore::new(1)),
        })
    }

    /// Path of an entry file.
    fn entry_path(&self, key: &SafeKey) -> PathBuf {
        self.dir.join(format!("{key}{ENTRY_SUFFIX}"))
    }

    /// Write an entry, replacing any previous one atomically.
    ///
    /// The temporary file is renamed over the target rather than the target
    /// being truncated and rewritten. `cache-refresh.md` requires this: a reader
    /// either sees the old complete entry or the new one, never a half-written
    /// index.
    ///
    /// The entry is serialised on the blocking pool, not on the async worker: a parsed
    /// table can be large (#151).
    pub(crate) async fn write<T: Serialize + Send + Sync + 'static>(
        &self,
        key: &SafeKey,
        entry: StoredEntry<T>,
    ) -> Result<(), CacheError> {
        // Two keys differing only by case would share one file on a case-insensitive
        // filesystem (macOS, Windows), and the later write would replace the earlier
        // entry: refused rather than encoded, since nothing persisted uses such a key (#280).
        if key.as_str().bytes().any(|b| b.is_ascii_uppercase()) {
            return Err(CacheError::UnpersistableKey {
                key: key.to_string(),
                reason: "file names are case-insensitive on some systems; use lower-case keys",
            });
        }
        #[cfg(test)]
        let _paused = self.pause.acquire().await;

        let encoded = match tokio::task::spawn_blocking(move || serde_json::to_vec(&entry)).await {
            Ok(Ok(encoded)) => encoded,
            Ok(Err(source)) => {
                return Err(CacheError::Serde {
                    key: key.to_string(),
                    operation: "encoded",
                    source,
                });
            }
            Err(join) => std::panic::resume_unwind(if join.is_panic() {
                join.into_panic()
            } else {
                Box::new("encoding a cache entry was cancelled: the runtime is shutting down")
            }),
        };

        // A name of its own per write. Two concurrent writes of one key used to
        // share `<key>.json.tmp`, so one could rename the other's half-written file.
        let temp = self.dir.join(format!(
            "{key}.{}{TEMP_SUFFIX}",
            WRITES.fetch_add(1, Ordering::Relaxed)
        ));
        let final_path = self.entry_path(key);

        if let Err(source) = stage(&temp, encoded).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(CacheError::Io { path: temp, source });
        }

        if let Err(source) = tokio::fs::rename(&temp, &final_path).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(CacheError::Io {
                path: final_path,
                source,
            });
        }

        // And the directory, so the rename itself is durable. Unix only: Windows
        // cannot open a directory as a file, and commits renames on its own.
        #[cfg(unix)]
        if let Err(e) = async { tokio::fs::File::open(&self.dir).await?.sync_all().await }.await {
            tracing::debug!(dir = %self.dir.display(), error = %e, "could not sync the cache directory");
        }
        Ok(())
    }

    /// Delete an entry, succeeding if it was already absent.
    pub(crate) async fn remove(&self, key: &SafeKey) -> Result<(), CacheError> {
        let path = self.entry_path(key);
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(CacheError::Io { path, source }),
        }
    }

    /// Read every entry back.
    ///
    /// Entries that fail to decode are **skipped with a warning** rather than
    /// failing the whole load. A cache is a performance artifact: a value whose
    /// shape changed under a code upgrade should cost one refetch, not prevent
    /// the process from starting.
    pub(crate) async fn load_all<T: DeserializeOwned>(&self) -> Result<Loaded<T>, CacheError> {
        let mut entries = Vec::new();
        let mut other_version = 0_usize;
        let mut read_dir =
            tokio::fs::read_dir(&self.dir)
                .await
                .map_err(|source| CacheError::Io {
                    path: self.dir.clone(),
                    source,
                })?;

        while let Some(item) = read_dir
            .next_entry()
            .await
            .map_err(|source| CacheError::Io {
                path: self.dir.clone(),
                source,
            })?
        {
            let path = item.path();
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // Skips the lock, any staging file, and anything a human dropped in
            // the directory.
            let Some(stem) = file_name.strip_suffix(ENTRY_SUFFIX) else {
                continue;
            };
            let Ok(key) = tn_mcp_security::validate::cache_key(stem) else {
                tracing::warn!(file = %file_name, "ignoring cache file with an invalid key");
                continue;
            };

            // Files this version never writes (see `write`): ignored, so a stale `Foo.json`
            // cannot be read alongside the `foo.json` that replaced it.
            if stem.bytes().any(|b| b.is_ascii_uppercase()) {
                tracing::warn!(file = %file_name, "ignoring cache file whose key has an upper-case letter");
                continue;
            }

            // Checked before it is read: a file of another user, writable by others, not a
            // regular file or over the cap is not trusted to be what this process wrote.
            if let Some(reason) = crate::private::refuse_entry(&path, self.owner) {
                tracing::warn!(file = %file_name, %reason, "ignoring cache file that is not safe to read");
                continue;
            }

            let bytes = match tokio::fs::read(&path).await {
                Ok(b) => b,
                Err(source) => {
                    tracing::warn!(file = %file_name, %source, "could not read cache entry");
                    continue;
                }
            };

            // The version first, so a file in another format is discarded and counted
            // whether or not it would also have decoded (#280).
            if let Ok(header) = serde_json::from_slice::<Header>(&bytes)
                && header.format_version != FORMAT_VERSION
            {
                tracing::warn!(
                    file = %file_name,
                    found = header.format_version,
                    expected = FORMAT_VERSION,
                    "discarding cache entry written in another format"
                );
                other_version += 1;
                continue;
            }

            match serde_json::from_slice::<StoredEntry<T>>(&bytes) {
                Ok(mut entry) => {
                    // The stored time is the file's own claim. A file cannot have been
                    // written before its modification time says, so a stored time later
                    // than that is a forgery or a copy, and the older of the two ages it.
                    if let Some(written) = crate::private::modified_unix(&path)
                        && written < entry.cached_at_unix
                    {
                        tracing::warn!(
                            file = %file_name,
                            "cache entry claims a write time later than its file's; aging it by the file's"
                        );
                        entry.cached_at_unix = written;
                    }
                    entries.push((key, entry));
                }
                Err(source) => {
                    tracing::warn!(
                        file = %file_name,
                        %source,
                        "discarding cache entry that no longer decodes"
                    );
                }
            }
        }

        Ok(Loaded {
            entries,
            other_version,
        })
    }
}

/// What [`DiskStore::load_all`] found.
pub(crate) struct Loaded<T> {
    /// The entries that decoded, in the current format.
    pub(crate) entries: Vec<(SafeKey, StoredEntry<T>)>,
    /// How many files were in another format and were set aside.
    pub(crate) other_version: usize,
}

/// Just the version of an entry file, read before the rest.
#[derive(serde::Deserialize)]
struct Header {
    #[serde(default = "crate::entry::legacy_format_version")]
    format_version: u32,
}

impl Drop for DiskStore {
    fn drop(&mut self) {
        // Emptied, not deleted — see the type's documentation. The lock itself is
        // released when the file closes, just after this.
        let _ = self.lock.set_len(0);
    }
}

/// Write `bytes` to `path` and sync them, reporting any failure of either.
///
/// Synced because without it a power cut after the rename can leave the entry's name
/// pointing at a file whose contents never reached the disk: an empty entry where a
/// complete one stood.
///
/// Done with `std::fs` on the blocking pool, deliberately not with `tokio::fs::File`.
/// Tokio's `write_all` returns before its background write finishes, and its
/// `sync_all` stores that write's error rather than returning it, then returns
/// fsync's result. So a full disk produced a truncated staging file, reported as
/// written, renamed over the complete entry — and the directory sync made the loss
/// durable. Found by review on 2026-12-08; `a_write_that_fails_is_reported` is the test.
async fn stage(path: &Path, bytes: Vec<u8>) -> std::io::Result<()> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut file = File::create(&path)?;
        file.write_all(&bytes)?;
        file.sync_all()
    })
    .await
    .unwrap_or_else(|stopped| Err(std::io::Error::other(stopped)))
}

/// Lock `dir`'s ownership file, or say who holds it.
fn take_ownership(dir: &Path) -> Result<File, CacheError> {
    let path = dir.join(LOCK_FILE);
    let io = |source| CacheError::Io {
        path: path.clone(),
        source,
    };

    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(io)?;

    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            // On Windows the holder's lock also blocks this read, so the owner may
            // stay unnamed there.
            let mut owner = String::new();
            let _ = file.read_to_string(&mut owner);
            let owner = owner.trim();
            return Err(CacheError::AlreadyOwned {
                dir: dir.to_path_buf(),
                lock: path,
                owner: if owner.is_empty() {
                    "another process".to_owned()
                } else {
                    owner.to_owned()
                },
            });
        }
        Err(TryLockError::Error(source)) => return Err(io(source)),
    }

    let mut previous = String::new();
    let _ = file.read_to_string(&mut previous);
    let previous = previous.trim();
    if !previous.is_empty() {
        tracing::info!(
            dir = %dir.display(),
            previous,
            "took over a cache directory whose last owner ended without closing it"
        );
    }

    file.set_len(0).map_err(io)?;
    file.seek(SeekFrom::Start(0)).map_err(io)?;
    write!(file, "pid {}", std::process::id()).map_err(io)?;
    Ok(file)
}

/// Delete staging files an interrupted write left behind. Safe only because this
/// process now owns the directory, so no write of anyone else's is in flight.
fn remove_stray_staging_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(TEMP_SUFFIX))
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

// Only Linux has `/dev/full`; the module is gated as a whole so that no other platform
// compiles a test module with nothing in it (an unused `use super::*` is an error there
// under `-D warnings`).
#[cfg(all(test, target_os = "linux"))]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    /// `/dev/full` accepts the open and fails every write with `ENOSPC`, which is a full
    /// disk on demand. The staging write must say so; tokio's `write_all` followed by
    /// `sync_all` said it had succeeded.
    #[tokio::test]
    async fn a_write_that_fails_is_reported() {
        let failed = stage(Path::new("/dev/full"), vec![b'x'; 64 * 1024]).await;
        let error = failed.expect_err("a full disk must not read as a write that landed");
        assert_eq!(error.raw_os_error(), Some(28), "ENOSPC: {error}");
    }
}
