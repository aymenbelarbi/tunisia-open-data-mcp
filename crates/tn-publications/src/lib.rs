//! Public bodies that publish files on their own sites, read as tables or as text, and the MCP
//! server that answers from them (ADR-0025).
//!
//! An adapter knows one publisher: its pages, its files and how a sheet is laid out. It opens no
//! socket and parses no file: `tn-http` fetches and `tn-tabular` parses.

mod bank;
mod bulletin;
mod bulletin_layouts;
mod countries;
mod energy;
mod energy_balance;
mod energy_layouts;
mod energy_report;
mod finances;
mod find;
mod issues;
mod layouts;
mod market_prices;
mod onagri;
mod procurement;
mod publisher;
mod rain_report;
mod registry;
mod report_table;
mod server;
mod table;
mod trade;
mod water;
mod workbook;

pub use bank::read_bank_table;
pub use bulletin::{PAGES, read_bulletin};
pub use energy_balance::{BALANCE_PAGES, read_energy_balance};
pub use energy_report::{ENERGY_PAGES, read_energy_report};
pub use finances::{LayoutError, read_series};
pub use issues::{Entry, Issue, Kind, ListPage, Period, issues_of, period_of, read_list};
pub use market_prices::read_market_prices;
pub use procurement::{Award, Notice, Winner};
pub use publisher::{PublishedFile, Publisher, PublisherClient};
pub use rain_report::{RAIN_PAGES, read_rain_report};
pub use report_table::{Month, Refused, Tables, Why};
pub use server::{
    ColumnsLeftOut, HowOften, IssueSummary, ListIssuesArgs, Notices, NoticesArgs, PageText,
    PublicationFetchArgs, PublicationIssues, PublicationList, PublicationSearchArgs,
    PublicationSummary, PublicationTable, PublicationText, PublicationsMcpServer, ReadTableArgs,
    ReadTextArgs, TableSummary, TradeArgs, TradeLines, derived_field_inventory,
};
pub use table::{
    Gap, GapReason, LeftOut, LeftOutRow, LeftOutValue, Note, Series, SeriesColumn, SeriesRow,
    Status, TableRow,
};
pub use trade::{Flow, TradeLine};
