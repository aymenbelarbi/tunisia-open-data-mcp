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
//! # The cardinal rule
//!
//! **A partial crawl is never served as complete, and zero results are never
//! reported as success.** If selectors match nothing on a page that previously
//! had many, that is a parsing warning and a drift signal — the site changed
//! its markup, the ministry did not delete its data.

mod environnement;
mod environnement_server;
mod error;
mod harvest;
mod interieur;
mod interieur_server;
mod mcp;

pub use environnement::{EXPECTED_WORKBOOKS, EnvironnementClient, HOST, OPEN_DATA_PAGE, Workbook};
pub use environnement_server::{
    EnvironnementMcpServer, InventoryTable, ReadArgs, WorkbookList, WorkbookSummary,
};
pub use error::CrawlError;
pub use harvest::{Expectation, Link, harvest_files, harvest_links};
pub use interieur::{
    DataFile, DataTable, DatasetDetail, DatasetSummary, EXPECTED_DATASETS, HOST as INTERIEUR_HOST,
    InterieurClient, LISTING_PAGE, LISTING_PAGES, ROWS_PER_PAGE, is_soft_404, parse_detail,
    parse_listing, stated_total,
};
pub use interieur_server::{
    DatasetArgs, DatasetSearch, InterieurMcpServer, InteriorDataset, InteriorDatasetDetail,
    MetadataField, PublishedFile, PublishedTable, SearchArgs,
};
