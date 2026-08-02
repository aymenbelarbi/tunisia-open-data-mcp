//! Ingestion limits.
//!
//! Every file this crate touches is downloaded from a government portal — two of them over
//! plaintext HTTP — so it is untrusted input in the ordinary security sense. The limits
//! here are the difference between "parse a spreadsheet" and "let a remote host choose how
//! much memory this process allocates".

/// Bounds applied to every parse.
#[derive(Debug, Clone)]
pub struct IngestLimits {
    /// Largest accepted input, before any decompression.
    pub max_input_bytes: u64,
    /// Largest total decompressed size for a container format.
    ///
    /// XLSX is a zip archive, so the file on disk says nothing about what it expands to.
    pub max_uncompressed_bytes: u64,
    /// Highest tolerated decompressed-to-compressed ratio.
    ///
    /// A well-behaved spreadsheet lands well under this. A zip bomb is defined by
    /// exceeding it.
    pub max_compression_ratio: u64,
    /// Largest number of rows returned.
    pub max_rows: usize,
    /// Largest number of columns read.
    pub max_columns: usize,
    /// Longest single cell value kept, in bytes.
    pub max_cell_bytes: usize,
}

impl Default for IngestLimits {
    /// Sized against the real corpus: the largest ministry inventory workbook is 38 KB and
    /// a full agridata climate CSV is ~1.5 MB, so these leave generous headroom while
    /// still bounding a hostile input.
    fn default() -> Self {
        Self {
            max_input_bytes: 64 * 1024 * 1024,
            max_uncompressed_bytes: 256 * 1024 * 1024,
            max_compression_ratio: 200,
            max_rows: 100_000,
            max_columns: 512,
            max_cell_bytes: 32 * 1024,
        }
    }
}

impl IngestLimits {
    /// Tight limits for previewing a file rather than ingesting it.
    #[must_use]
    pub fn preview() -> Self {
        Self {
            max_rows: 100,
            ..Self::default()
        }
    }

    /// Override the row cap.
    #[must_use]
    pub fn with_max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows;
        self
    }
}
