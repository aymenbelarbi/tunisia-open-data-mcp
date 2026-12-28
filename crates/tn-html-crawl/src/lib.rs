//! HTML discovery for the portals that expose no API.
//!
//! Three shapes, all confirmed by live probing:
//!
//! - **`opendata.interieur.gov.tn`** — a custom CakePHP application using
//!   named-parameter routing (`/fr/datas/index/page:2/sort:Data.created`).
//!   210 datasets across 21 pages. Rejects `HEAD`.
//! - **`registre.data.gov.tn`** — Django. Entries are `div.data__card`. Holds
//!   6 records, 3 of them test data.
//! - **`www.environnement.gov.tn`** — TYPO3, linking 7 `.xlsx` files.
//!
//! # Two MCP servers live here, not just a crawler
//!
//! The crate name says discovery, and for two of those three portals this is
//! also where the server itself lives — `InterieurMcpServer` (five tools) and
//! `EnvironnementMcpServer` (four). They are here rather than in server crates
//! of their own because each has exactly one consumer, and a one-portal server
//! crate existing only for symmetry with `tn-ckan-server` would be a boundary
//! with nothing on the other side of it. `docs/01-program/ARCHITECTURE.md`
//! records that choice; `registre.data.gov.tn` has no server at all, because
//! six records of which three are test data is not a catalogue.
//!
//! So the crate is three things: the crawlers, the administrative-division
//! join that `get_administrative_divisions` answers from, and the two servers.
//!
//! # The cardinal rule
//!
//! **A partial crawl is never served as complete, and zero results are never
//! reported as success.** If selectors match nothing on a page that previously
//! had many, that is a parsing warning and a drift signal — the site changed
//! its markup, the ministry did not delete its data.

mod divisions;
mod environnement;
mod environnement_server;
mod error;
mod harvest;
mod interieur;
mod interieur_server;
mod mcp;
mod table;

pub use divisions::{
    CAPITALS, Capital, DELEGATIONS_COUNTED, DELEGATIONS_LISTED, Disagreement, Divisions,
    GOVERNORATES, Governorate, IMADAS_COUNTED, PORTAL_TYPOS, SOURCES, Sources, Totals, assemble,
    names_governorate,
};

pub use environnement::{EXPECTED_WORKBOOKS, EnvironnementClient, HOST, OPEN_DATA_PAGE, Workbook};
/// `fetch`'s argument on the environment server, named apart from the other servers' own.
pub use environnement_server::DeepFetchArgs as EnvironnementFetchArgs;
/// `search`'s argument on the environment server, named apart from the other servers' own.
pub use environnement_server::DeepSearchArgs as EnvironnementSearchArgs;
pub use environnement_server::derived_field_inventory as environnement_field_inventory;
pub use environnement_server::{
    EnvironnementMcpServer, InventoryTable, ReadArgs, WorkbookList, WorkbookSummary,
};
pub use error::CrawlError;
pub use harvest::{Expectation, Link, base_of, harvest_files, harvest_links};
pub use interieur::{
    DataFile, DataTable, DatasetDetail, DatasetSummary, EXPECTED_DATASETS,
    EXPECTED_DATASETS_COUNTED, FRENCH_PLACEHOLDER, HOST as INTERIEUR_HOST, InterieurClient,
    LISTING_PAGE, LISTING_PAGE_AR, LISTING_PAGES, Locale, MAX_LISTING_PAGES, ROWS_PER_PAGE,
    is_soft_404, parse_detail, parse_detail_in, parse_listing, stated_total,
};
/// `fetch`'s argument on the interior server, named apart from the other servers' own.
pub use interieur_server::DeepFetchArgs as InteriorFetchArgs;
/// `search`'s argument on the interior server, named apart from the other servers' own.
pub use interieur_server::DeepSearchArgs as InteriorSearchArgs;
pub use interieur_server::derived_field_inventory as interior_field_inventory;
pub use interieur_server::{
    AdministrativeDivisions, CountDisagreement, DatasetArgs, DatasetSearch, DeeperLevel,
    DivisionArgs, GovernorateRow, InterieurMcpServer, InteriorDataset, InteriorDatasetDetail,
    MetadataField, PublishedFile, PublishedTable, SearchArgs, StatedFigure,
};
/// How a page that changed is reported, and how a failure is worded for a model. The servers here
/// and `tn-publications` share them.
pub use mcp::{signal_shape_change, to_failure};
pub use table::{Cell, Table, read_tables};
