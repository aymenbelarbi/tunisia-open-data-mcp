//! Ingestion errors.

use crate::format::TabularFormat;

/// Why a file could not be turned into a table.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TabularError {
    /// The format is not on the allowlist.
    ///
    /// PDF is the notable exclusion: 419 resources on the national catalog are PDFs and
    /// none of them are readable here.
    #[error("format `{format}` is not supported; allowed: XLSX, XLS, CSV, TSV")]
    UnsupportedFormat {
        /// What was asked for.
        format: String,
    },

    /// The input exceeded the byte cap before parsing began.
    #[error("input is {actual_bytes} bytes, over the {limit_bytes} byte cap")]
    InputTooLarge {
        /// Observed size.
        actual_bytes: u64,
        /// The cap.
        limit_bytes: u64,
    },

    /// The archive expands to more than the cap, or expands suspiciously far.
    ///
    /// XLSX is a zip container, so this is a real vector rather than a theoretical one.
    #[error(
        "refusing to decompress: {uncompressed_bytes} bytes from {compressed_bytes} \
         (ratio {ratio}:1) exceeds the configured limits"
    )]
    DecompressionBomb {
        /// Declared total uncompressed size.
        uncompressed_bytes: u64,
        /// Size of the input.
        compressed_bytes: u64,
        /// The ratio between them.
        ratio: u64,
    },

    /// The file is not the shape its format claims.
    #[error("could not read {format} input: {detail}")]
    Malformed {
        /// The format that was attempted.
        format: TabularFormat,
        /// What went wrong.
        detail: String,
    },

    /// The workbook has no sheets, or the named sheet is absent.
    #[error("no readable sheet found (looked for {requested:?})")]
    NoSuchSheet {
        /// The sheet asked for, if any.
        requested: Option<String>,
    },

    /// The file parsed but contained no rows at all.
    #[error("input contained no rows")]
    Empty,
}
