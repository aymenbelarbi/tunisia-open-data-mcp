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

    /// A worksheet's cells span a grid larger than [`crate::IngestLimits::max_cells`].
    ///
    /// A workbook places cells by address, so a handful of cells can span a million rows.
    /// Expanding that span is the allocation a hostile file controls; the cells actually
    /// present are not.
    #[error(
        "sheet `{sheet}` holds {cells_present} cell(s) spread over {rows_spanned} row(s) by \
         {columns_spanned} column(s), more than the {max_cells}-cell grid this server expands"
    )]
    SheetTooSparse {
        /// The worksheet's name, as the workbook gives it.
        sheet: String,
        /// Cells that hold a value.
        cells_present: usize,
        /// Rows from the first to the last occupied row, after the row cap.
        rows_spanned: u32,
        /// Columns up to the last occupied one, after the column cap.
        columns_spanned: u32,
        /// The limit it exceeded.
        max_cells: usize,
    },

    /// An XLS workbook's sheets span more cells than [`crate::IngestLimits::max_cells`].
    ///
    /// Legacy XLS has no streaming reader: calamine expands every sheet of the workbook
    /// when the file is opened, so the cap is checked there, over all sheets together and
    /// counting the blank cells inside each sheet's span. No sheet name is reported because
    /// none has been read yet.
    #[error(
        "workbook's sheets span {cells_spanned} cell(s), blanks included, more than the \
         {max_cells}-cell grid this server expands"
    )]
    WorkbookTooLarge {
        /// Cells the workbook's sheets span, as calamine counted them at open.
        cells_spanned: usize,
        /// The limit it exceeded.
        max_cells: usize,
    },
}
