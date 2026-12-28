//! Public bodies that publish files on their own sites, read as tables (ADR-0025).
//!
//! An adapter knows one publisher: its pages, its files and how a sheet is laid out. It opens no
//! socket and parses no file: `tn-http` fetches and `tn-tabular` parses.

mod finances;
mod registry;
mod server;
mod table;

pub use finances::{FinancesClient, HOST, LayoutError, PublishedFile, SITE, read_series};
pub use server::{
    ColumnsLeftOut, PublicationFetchArgs, PublicationList, PublicationSearchArgs,
    PublicationSummary, PublicationTable, PublicationsMcpServer, ReadTableArgs,
    derived_field_inventory,
};
pub use table::{Gap, GapReason, LeftOut, Note, Series, SeriesColumn, SeriesRow, Status, TableRow};
