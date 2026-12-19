//! Cache failures.

use std::path::PathBuf;

/// Why a cache operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CacheError {
    /// Another process already owns this cache directory.
    ///
    /// `cache-refresh.md` calls two processes sharing a directory a
    /// configuration error. Detecting it at open turns that into a startup
    /// failure with a fix in the message, instead of two writers interleaving
    /// atomic swaps and producing an index that belongs to neither.
    #[error(
        "cache directory {dir} is in use by {owner}, which holds {lock}; \
         run one process per cache directory"
    )]
    AlreadyOwned {
        /// The contested directory.
        dir: PathBuf,
        /// The lock file the owner holds. It is released when that process ends,
        /// however it ends, so there is nothing to delete by hand.
        lock: PathBuf,
        /// Whatever the existing owner recorded about itself.
        owner: String,
    },

    /// The cache directory is not private to the user running the server (#320).
    ///
    /// Another user's directory, or one other users can write to, could hold planted
    /// entries that would be served as portal data.
    #[error("cache directory {dir} is not safe to use: {reason}")]
    UnsafeDirectory {
        /// The refused directory.
        dir: PathBuf,
        /// What is wrong with it, and the fix.
        reason: String,
    },

    /// A key that cannot be given a file of its own on every filesystem (#280).
    ///
    /// Keys differing only by letter case are two entries in memory but one file on a
    /// case-insensitive filesystem, so an entry whose key has an upper-case letter is kept
    /// in memory only.
    #[error("cache key {key} has an upper-case letter and is not written to disk: {reason}")]
    UnpersistableKey {
        /// The key.
        key: String,
        /// Why.
        reason: &'static str,
    },

    /// The cache directory could not be read or written.
    #[error("cache I/O failed at {path}: {source}")]
    Io {
        /// What was being touched.
        path: PathBuf,
        /// The underlying failure.
        #[source]
        source: std::io::Error,
    },

    /// A cached value could not be encoded or decoded.
    #[error("cache entry {key} could not be {operation}: {source}")]
    Serde {
        /// Which entry.
        key: String,
        /// `"encoded"` or `"decoded"`.
        operation: &'static str,
        /// The underlying failure.
        #[source]
        source: serde_json::Error,
    },
}
