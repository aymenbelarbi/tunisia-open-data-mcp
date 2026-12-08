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
