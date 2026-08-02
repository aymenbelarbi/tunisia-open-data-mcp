//! Validation and budget failures.

/// Why a value was refused at a trust boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SecurityError {
    /// A cache key could not be used as a filename.
    ///
    /// Cache entries are stored one file per key, so a key that escapes its
    /// directory escapes the cache.
    #[error("cache key rejected ({reason}): {key:?}")]
    UnsafeCacheKey {
        /// The offending key, quoted so control characters are visible.
        key: String,
        /// What was wrong with it.
        reason: &'static str,
    },

    /// An identifier did not match the shape the portal uses.
    #[error("{kind} identifier rejected ({reason}): {value:?}")]
    InvalidIdentifier {
        /// Which identifier was being validated.
        kind: &'static str,
        /// The offending value.
        value: String,
        /// What was wrong with it.
        reason: &'static str,
    },

    /// A payload was larger than a single tool call is allowed to return.
    ///
    /// Unlike row truncation this is an error rather than a silent clamp: a
    /// half-serialized JSON document is not a smaller answer, it is a broken
    /// one.
    #[error("response of {actual_bytes} bytes exceeds the {limit_bytes} byte budget")]
    ResponseTooLarge {
        /// Observed size.
        actual_bytes: usize,
        /// The budget.
        limit_bytes: usize,
    },
}
