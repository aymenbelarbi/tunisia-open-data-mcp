//! The value of one cell of a grid file, read from a few of its bytes.
//!
//! A grid of elevation, rain or land cover is a GeoTIFF of up to several gigabytes. Its header
//! says where each block of cells is stored, so one cell takes the header, one or two entries of
//! an index and one block: between 20 KB and 2.6 MB of the grids measured on 2026-12-29.
//!
//! This crate makes no request. It says which bytes it needs ([`Step::Needs`]), the caller
//! fetches them under its own host list, pace and limits, adds them to [`Parts`] and asks again:
//!
//! ```
//! use tn_geo_grid::{Grid, GridError, Parts, Span, Step};
//!
//! fn open(fetch: impl Fn(Span) -> Vec<u8>) -> Result<Grid, GridError> {
//!     let mut parts = Parts::default();
//!     loop {
//!         match Grid::read(&parts)? {
//!             Step::Ready(grid) => return Ok(grid),
//!             Step::Needs(span) => parts.add(span, fetch(span)),
//!         }
//!     }
//! }
//! # let refused = open(|_| b"not a grid".to_vec());
//! # assert_eq!(refused.err(), Some(GridError::NotAGrid));
//! ```
//!
//! # What it reads
//!
//! One cell, as the publisher stored it: nothing is interpolated, averaged or filled in
//! (ADR-0036). A cell without a value is [`Reading::NoData`], never a number.
//!
//! Everything else is refused by name ([`GridError`]), and every size in a file is compared with
//! a limit before memory is taken for it.

mod block;
mod header;
mod parts;

pub use header::{Anchor, Cell, Grid, Reading, Reference};
pub use parts::{Parts, Span, Step};

/// How many bytes to read first. The header of every grid of the layer table, with the index of
/// most, fits in it.
pub const FIRST_READ: u64 = 32 * 1024;

/// The longest compressed block that is read.
pub const MAX_BLOCK_BYTES: u64 = 4 * 1024 * 1024;

/// The largest block once it is decompressed: 1,024 by 1,024 cells of eight bytes, twice.
pub const MAX_DECODED_BYTES: u64 = 16 * 1024 * 1024;

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GridError {
    /// The first bytes are not those of a TIFF file.
    #[error("the file is not a GeoTIFF grid")]
    NotAGrid,
    /// The file is a grid of a kind that this crate does not read.
    #[error("{property} of the grid is {found}, which this program does not read")]
    Unsupported {
        /// What about the file: its compression, its reference system.
        property: &'static str,
        /// What the file says.
        found: String,
    },
    /// The file states a size over a limit of this crate.
    #[error("{property} of the grid is {found}; this program reads up to {limit}")]
    TooLarge {
        /// What is too large.
        property: &'static str,
        /// What the file states.
        found: u64,
        /// The limit.
        limit: u64,
    },
    /// The file ends, or a block of it ends, before what its header says it holds.
    #[error("the file ends before {0}")]
    Truncated(&'static str),
    /// The file contradicts itself.
    #[error("the file is damaged: {0}")]
    Damaged(&'static str),
}
