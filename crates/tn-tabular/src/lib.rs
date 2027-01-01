//! Tabular file ingestion — XLSX, XLS, CSV and TSV.
//!
//! # Why this crate is core, not a Tier-3 extra
//!
//! Only **4.1%** of resources on the national catalog were DataStore-queryable on 2026-12-21
//! (215 of 5,241, every resource counted). The catalog is dominated by files: XLSX 1,212 ·
//! CSV 1,203 · XLS 492 · PDF 419. A DataStore-only design therefore reaches under a tenth of the datasets, and
//! reading these files directly is what turns the family from a demo into something
//! useful.
//!
//! # Every file here is untrusted input
//!
//! These are downloaded from government portals, two of which serve no TLS at all. The
//! defences are consequently not decorative:
//!
//! - **Format allowlist.** XLSX, XLS, CSV, TSV as tables. Nothing else — a PDF's text is
//!   read by the separate [`extract_pdf_pages`] path, never by the table readers.
//! - **Size caps** applied before parsing.
//! - **Decompression-bomb checks.** XLSX is a zip container, so the archive's central
//!   directory is inspected *before* anything is expanded.
//! - **No formula or macro evaluation.** Cached values only.
//! - **Row, column and cell caps** bounding output regardless of input.
//!
//! # Upstream data is not tidy
//!
//! Two measured quirks shape the API. Transport's `taxis-collectifs` resource consumed its
//! header row into a column name, so header detection is heuristic and reports
//! [`HeaderConfidence`] rather than pretending. And agridata types **every** value in its
//! climate tables as text, including numeric readings, so [`Cell::as_f64`] parses from
//! text rather than trusting a declared type.
//!
//! A result that lost rows or columns to a cap, or whose header is a guess, is flagged via
//! [`TabularTable::needs_caveat`] and must never be presented as a faithful view of the file.
//!
//! # PDF text
//!
//! The crate also hosts the PDF reader, [`extract_pdf_pages`]. A PDF is not a table, so it
//! is not in [`TabularFormat`] and never reaches the table readers. The reader returns the
//! text of the pages asked for, in reading order, when the document has a text layer. A
//! scanned document is refused with a reason, never returned as an empty success: there is
//! no OCR and no reconstruction of tables from the page layout.
//!
//! # Example
//!
//! ```no_run
//! use tn_tabular::{IngestLimits, TabularFormat, parse};
//!
//! # fn example(bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
//! // The format hint comes from CKAN's `format` field, whose casing varies by portal.
//! let format = TabularFormat::parse("CSV")?;
//! let table = parse(bytes, format, &IngestLimits::preview())?;
//!
//! for column in &table.columns {
//!     println!("{} ({:?})", column.name, column.inferred_type);
//! }
//! if table.needs_caveat() {
//!     // rows or columns were cut, or the header may not be a header: tell the caller
//! }
//! # Ok(())
//! # }
//! ```

mod error;

mod format;
#[cfg(feature = "mcp")]
pub mod isolation;
mod limits;
/// Conversion into the MCP tool-error taxonomy. Enabled by the `mcp` feature.
#[cfg(feature = "mcp")]
pub mod mcp;
mod parse;
mod pdf;
mod pdf_blocks;
mod pdf_digits;
mod pdf_guard;
mod pdf_letters;
mod pdf_placed;
pub mod pdf_table;
mod pdf_text;
mod pdf_widths;
mod table;
mod xls_guard;

pub use error::TabularError;
pub use format::TabularFormat;
pub use limits::IngestLimits;
pub use parse::{parse, parse_sheet, read_grid};

/// A sheet's name as it can appear in a cache key: 16 hex digits of its FNV-1a hash.
///
/// A sheet name is the workbook's own text, and a cache key becomes a file name, so the
/// name is hashed rather than embedded. Not a security boundary: two names that collide
/// share an entry, and both belong to the same file.
#[must_use]
pub fn sheet_key(sheet: &str) -> String {
    let hash = sheet.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}
pub use pdf::SCAN_SAMPLE_PAGES as PDF_SCAN_SAMPLE_PAGES;
pub use pdf::{
    PdfError, PdfText, extract_pages as extract_pdf_pages, extract_text as extract_pdf_text,
    reads_as_text as pdf_page_reads_as_text,
};
pub use pdf_placed::{MAX_PAGES, PlacedPage, PlacedPages, PlacedText, extract_placed_text};
pub use table::{
    Cell, Column, ColumnType, HeaderConfidence, SheetGrid, TabularTable, TextRead, column_letters,
};
