//! Ingestion limits.
//!
//! Every file this crate touches is downloaded from a government portal — two of them over
//! plaintext HTTP — so it is untrusted input in the ordinary security sense. The limits
//! here are the difference between "parse a spreadsheet" and "let a remote host choose how
//! much memory this process allocates".

/// Bounds applied to every parse.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    /// Largest grid a worksheet may be expanded into: rows spanned times columns spanned,
    /// after the row and column caps.
    ///
    /// A workbook names its cells by position, so a file holding two cells can span the
    /// whole sheet. Expanding that span is what aborted the process on a 1,531-byte XLSX
    /// (SEC-01). An XLSX sheet whose span exceeds this is refused as
    /// [`crate::TabularError::SheetTooSparse`] rather than allocated. Legacy XLS expands
    /// every sheet when it opens, so there the cap covers all sheets together and a
    /// workbook past it is [`crate::TabularError::WorkbookTooLarge`].
    ///
    /// A dense table can reach it too: 100,000 rows and a header, 50 columns wide, is
    /// 5,000,050 cells, and is refused rather than read. `KNOWN-LIMITATIONS.md` records it.
    pub max_cells: usize,
    /// Most a PDF's objects may take once lopdf has parsed them.
    ///
    /// Parsing multiplies a PDF: lopdf holds 120 bytes for a number and over 600 for an
    /// empty array, so four megabytes of `[]` became 1.2 GB. Real documents take ten to
    /// sixty times their size, measured on 2026-12-07: a 2.6 MB portal report 152 MB, the
    /// 22 MB PDF specification 268 MB. Objects are charged before lopdf builds them, at
    /// those measured costs (a fifth to a quarter over), and a file past this is refused.
    pub max_parsed_bytes: u64,
}

impl Default for IngestLimits {
    /// Sized against the real corpus: the largest ministry inventory workbook is 38 KB and
    /// a full agridata climate CSV is ~1.5 MB, so these leave generous headroom while
    /// still bounding a hostile input.
    fn default() -> Self {
        Self {
            // Twice the HTTP client's default ceiling on one response body
            // (`DEFAULT_MAX_RESPONSE_BYTES` in tn-http, 32 MiB). With that default the
            // download ceiling binds first; this one is reached only by a caller that
            // raised the HTTP ceiling or passes bytes it did not download. The two are
            // set apart on purpose: this crate does not depend on tn-http.
            max_input_bytes: 64 * 1024 * 1024,
            max_uncompressed_bytes: 256 * 1024 * 1024,
            max_compression_ratio: 200,
            max_rows: 100_000,
            max_columns: 512,
            max_cell_bytes: 32 * 1024,
            // 120 MB of cell records at 24 bytes each, where the far-cell file asked for
            // 512 GiB. The text those cells hold is charged separately, against
            // `max_uncompressed_bytes`, as it is read. It admits 100,000 rows and a header
            // up to 49 columns wide; the largest real workbook in fixtures/, ANGED's
            // inventory, is 63 rows by 12.
            max_cells: 5_000_000,
            // Four times the cost of the largest real document measured, the PDF
            // specification; the files this refuses asked for tens of gigabytes.
            max_parsed_bytes: 1 << 30,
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
