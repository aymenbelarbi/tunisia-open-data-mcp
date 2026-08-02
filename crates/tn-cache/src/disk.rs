//! The on-disk layer: one JSON file per key, one owner per directory.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tn_mcp_security::SafeKey;

use crate::entry::StoredEntry;
use crate::error::CacheError;

/// Name of the ownership lock.
///
/// It begins with a dot, and `tn_mcp_security::validate::cache_key` refuses any
/// key that does — so no cache entry can ever collide with the lock, and the
/// collision does not need a runtime check.
const LOCK_FILE: &str = ".owner.lock";

/// Suffix for entry files.
const ENTRY_SUFFIX: &str = ".json";

/// Suffix for the write-then-rename staging file.
const TEMP_SUFFIX: &str = ".json.tmp";

/// A cache directory this process owns.
///
/// Ownership is taken at [`open`](DiskStore::open) with an exclusive create and
/// released on drop. A process that dies without dropping leaves the lock
/// behind; the next start then fails with a message naming the file to remove,
/// which is the intended outcome — a stale lock is a question for an operator,
/// not something to silently steal.
#[derive(Debug)]
pub(crate) struct DiskStore {
    dir: PathBuf,
}

impl DiskStore {
    /// Take ownership of `dir`, creating it if necessary.
    pub(crate) async fn open(dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        let dir = dir.as_ref().to_path_buf();
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|source| CacheError::Io {
                path: dir.clone(),
                source,
            })?;

        let lock = dir.join(LOCK_FILE);
        let marker = format!("pid {}", std::process::id());

        match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock)
            .await
        {
            Ok(mut file) => {
                use tokio::io::AsyncWriteExt as _;
                file.write_all(marker.as_bytes())
                    .await
                    .map_err(|source| CacheError::Io {
                        path: lock.clone(),
                        source,
                    })?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let owner = tokio::fs::read_to_string(&lock)
                    .await
                    .unwrap_or_else(|_| "an unidentified process".to_owned());
                return Err(CacheError::AlreadyOwned {
                    dir,
                    lock,
                    owner: if owner.trim().is_empty() {
                        "an unidentified process".to_owned()
                    } else {
                        owner.trim().to_owned()
                    },
                });
            }
            Err(source) => {
                return Err(CacheError::Io { path: lock, source });
            }
        }

        Ok(Self { dir })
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
    pub(crate) async fn write<T: Serialize>(
        &self,
        key: &SafeKey,
        entry: &StoredEntry<T>,
    ) -> Result<(), CacheError> {
        let encoded = serde_json::to_vec(entry).map_err(|source| CacheError::Serde {
            key: key.to_string(),
            operation: "encoded",
            source,
        })?;

        let temp = self.dir.join(format!("{key}{TEMP_SUFFIX}"));
        let final_path = self.entry_path(key);

        tokio::fs::write(&temp, &encoded)
            .await
            .map_err(|source| CacheError::Io {
                path: temp.clone(),
                source,
            })?;

        tokio::fs::rename(&temp, &final_path)
            .await
            .map_err(|source| CacheError::Io {
                path: final_path,
                source,
            })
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
    pub(crate) async fn load_all<T: DeserializeOwned>(
        &self,
    ) -> Result<Vec<(SafeKey, StoredEntry<T>)>, CacheError> {
        let mut entries = Vec::new();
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
            // Skips the lock, any stray `.tmp` from an interrupted write, and
            // anything a human dropped in the directory.
            let Some(stem) = file_name.strip_suffix(ENTRY_SUFFIX) else {
                continue;
            };
            let Ok(key) = tn_mcp_security::validate::cache_key(stem) else {
                tracing::warn!(file = %file_name, "ignoring cache file with an invalid key");
                continue;
            };

            let bytes = match tokio::fs::read(&path).await {
                Ok(b) => b,
                Err(source) => {
                    tracing::warn!(file = %file_name, %source, "could not read cache entry");
                    continue;
                }
            };

            match serde_json::from_slice::<StoredEntry<T>>(&bytes) {
                Ok(entry) => entries.push((key, entry)),
                Err(source) => {
                    tracing::warn!(
                        file = %file_name,
                        %source,
                        "discarding cache entry that no longer decodes"
                    );
                }
            }
        }

        Ok(entries)
    }
}

impl Drop for DiskStore {
    fn drop(&mut self) {
        // Best effort, and synchronous because `Drop` cannot await. Failing to
        // release only means the next start reports the directory as owned,
        // which is the same actionable error as a crash would leave.
        let _ = std::fs::remove_file(self.dir.join(LOCK_FILE));
    }
}
