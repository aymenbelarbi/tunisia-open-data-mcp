//! Public bodies that publish files on their own sites, read as tables or as text, and the MCP
//! server that answers from them (ADR-0025).
//!
//! An adapter knows one publisher: its pages, its files and how a sheet is laid out. It opens no
//! socket and parses no file: `tn-http` fetches and `tn-tabular` parses.

mod bulletin;
mod bulletin_layouts;
mod energy;
mod finances;
mod find;
mod issues;
mod publisher;
mod registry;
mod server;
mod table;

pub use bulletin::{Month, PAGES, Refused, Why, read_bulletin};
pub use finances::{LayoutError, read_series};
pub use issues::{Entry, Issue, Kind, ListPage, Period, issues_of, period_of, read_list};
pub use publisher::{PublishedFile, Publisher, PublisherClient};
pub use server::{
    ColumnsLeftOut, HowOften, IssueSummary, ListIssuesArgs, PageText, PublicationFetchArgs,
    PublicationIssues, PublicationList, PublicationSearchArgs, PublicationSummary,
    PublicationTable, PublicationText, PublicationsMcpServer, ReadTableArgs, ReadTextArgs,
    TableSummary, derived_field_inventory,
};
pub use table::{
    Gap, GapReason, LeftOut, LeftOutRow, LeftOutValue, Note, Series, SeriesColumn, SeriesRow,
    Status, TableRow,
};
