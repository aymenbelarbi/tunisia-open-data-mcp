//! Public bodies that publish files on their own sites, read as tables (ADR-0025).
//!
//! An adapter knows one publisher: its pages, its files and how a sheet is laid out. It opens no
//! socket and parses no file: `tn-http` fetches and `tn-tabular` parses.

mod finances;
mod table;

pub use finances::{LayoutError, read_series};
pub use table::{Gap, GapReason, Note, Series, SeriesColumn, SeriesRow, Status};
