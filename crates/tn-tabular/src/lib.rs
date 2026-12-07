//! Tabular file ingestion — XLSX, XLS, CSV and TSV.
//!
//! # Why this crate is core, not a Tier-3 extra
//!
//! Only **3.7%** of resources on the national catalog are DataStore-queryable (192 of 5,157
//! sampled). The catalog is dominated by files: XLSX 1,212 · CSV 1,203 · XLS 492 ·
//! PDF 419. A DataStore-only design therefore reaches under a tenth of the datasets, and
//! reading these files directly is what turns the family from a demo into something
//! useful.
//!
//! # Every file here is untrusted input
//!
//! These are downloaded from government portals, two of which serve no TLS at all. The
//! defences are consequently not decorative:
//!
//! - **Format allowlist.** XLSX, XLS, CSV, TSV. Nothing else — notably not PDF.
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
//! A truncated or low-confidence result is flagged via [`TabularTable::needs_caveat`] and
//! must never be presented as a faithful view of the file.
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
//!     // truncated, or the header may not be a header — say so to the caller
//! }
//! # Ok(())
//! # }
//! ```

mod error;

mod format;
mod limits;
/// Conversion into the MCP tool-error taxonomy. Enabled by the `mcp` feature.
#[cfg(feature = "mcp")]
pub mod mcp;
mod parse;
mod pdf;
mod pdf_guard;
mod table;

pub use error::TabularError;
pub use format::TabularFormat;
pub use limits::IngestLimits;
pub use parse::parse;
pub use pdf::{PdfError, PdfText, extract_text as extract_pdf_text};
pub use table::{Cell, Column, ColumnType, HeaderConfidence, TabularTable};
