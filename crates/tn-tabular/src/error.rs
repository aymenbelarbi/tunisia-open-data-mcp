//! Ingestion errors.

use crate::format::TabularFormat;

/// Why a file could not be turned into a table.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TabularError {
    /// The format is not on the allowlist.
    ///
    /// PDF is the notable exclusion from the table readers: 419 resources on the national
    /// catalog are PDFs, which have text and no rows; their text is read by the separate
    /// PDF path (`read_pdf_resource`).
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
    #[error("{}", missing_sheet(.requested.as_deref(), .available))]
    NoSuchSheet {
        /// The sheet asked for, if any.
        requested: Option<String>,
        /// Every sheet the file has, in order; empty for a file without sheets.
        available: Vec<String>,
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

    /// The text a sheet's cells hold, as kept, passes the byte budget.
    ///
    /// A cell that refers to a shared string costs a few bytes in the file whatever the
    /// string's length, so a small file can name one long string in millions of cells. The
    /// bytes kept are counted as the cells are read, not the bytes the file holds.
    #[error(
        "sheet `{sheet}` holds more than {limit} bytes of text across its cells; a few long \
         strings repeated in many cells cost that, though the file is small"
    )]
    TextTooLarge {
        /// The worksheet's name, as the workbook gives it.
        sheet: String,
        /// The byte budget it passed.
        limit: u64,
    },

    /// The workbook's style table would be copied into more memory than the budget.
    ///
    /// calamine reads `styles.xml` when the workbook opens and copies each style's number
    /// format, font, fill and border into it, so one long format named by many styles
    /// costs their product. Measured on the file before calamine opens it.
    #[error(
        "the workbook's style table has {styles} style record(s) and values up to {longest} \
         bytes long; copied into each style that could be {cost} bytes, more than the \
         {limit}-byte budget"
    )]
    StyleTableTooLarge {
        /// `xf` records in `styles.xml`.
        styles: u64,
        /// The longest run between two `<`, which bounds any attribute value.
        longest: u64,
        /// The bound on what opening the workbook would copy.
        cost: u64,
        /// The byte budget.
        limit: u64,
    },
}

/// The sentence for [`TabularError::NoSuchSheet`]: what was asked for, and what there is.
fn missing_sheet(requested: Option<&str>, available: &[String]) -> String {
    /// Sheets named in the message; a workbook can hold hundreds.
    const NAMED: usize = 30;
    let listed = available
        .iter()
        .take(NAMED)
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = available.len().saturating_sub(NAMED);
    let has = match (available.len(), more) {
        (0, _) => "it has no sheets".to_owned(),
        (_, 0) => format!("its sheets are {listed}"),
        (_, more) => format!("its sheets are {listed} and {more} more"),
    };
    match requested {
        Some(name) => format!("no sheet named `{name}` in this file; {has}"),
        None => format!("no readable sheet found; {has}"),
    }
}
