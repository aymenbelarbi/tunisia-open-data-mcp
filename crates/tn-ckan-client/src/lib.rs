//! CKAN Action API client for the four live portals in the family.
//!
//! # Why capability detection, not version detection
//!
//! The family spans CKAN 2.9.7 (data.gov.tn), 2.10.4 (agridata) and 2.11.7 (openculture,
//! which ran 2016-era 2.5.3 until it was upgraded between 2026-08 and 2026-12-11) — and **two of the four portals omit `ckan_version` from `status_show`
//! entirely**. A version number is not reliably available to branch on, so behaviour keys
//! off the `extensions` list that `status_show` reports instead, read each time a client
//! connects. See [`Capabilities`].
//!
//! The differences are not cosmetic. `dcat_json_interface`, which serves
//! standards-compliant DCAT metadata, is present on three portals and **absent on
//! transport**. It is paginated at 100 datasets per page like `package_search`, so it buys
//! interoperability rather than fewer requests — a correction to an earlier draft of this
//! crate that claimed otherwise.
//!
//! # `datastore_search_sql` is deliberately absent
//!
//! Arbitrary SQL composed by a model is an injection surface, and a crate offering it
//! would need a guard for it. There is no SQL surface here, so there is no SQL guard; row
//! access is via `datastore_search` filters, which is also the safer design.
//! `read_only.rs` fails the build if the string literal reappears.
//!
//! **The reason used to be that it did not work, and that is no longer true.** Recorded
//! 2026-08-01 as returning HTTP 500 with a 39 KB HTML error page; re-tested 2026-08-17,
//! `?sql=SELECT 1` answers HTTP 200 with `"success": true` and a real result set. The
//! decision is unchanged — it was always the weaker of the two reasons — but stating a
//! design refusal as an upstream defect invites someone to re-add the method the day the
//! portal is fixed, which has now happened.
//!
//! # DataStore coverage is a per-resource question
//!
//! Measured 2026-12-21, every resource rather than a sample: 215 of 5,241 on
//! data.gov.tn are `datastore_active` (4.1%),
//! against 284 of 455 on agridata (62%). "Not queryable" is the *common* answer on the
//! national catalog, so callers must check `Resource::datastore_active` and fall back to
//! reading the file rather than treating it as an error.
//!
//! # Example
//!
//! ```no_run
//! use tn_ckan_client::{CkanClient, CkanClientConfig, SearchQuery};
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let client = CkanClient::connect(CkanClientConfig::data_gov_tn()?).await?;
//!
//! // Behaviour follows detected capabilities, never a version comparison.
//! if client.capabilities().supports_bulk_export() {
//!     // Paginated at 100 per page — not a bulk dump, despite the capability's name.
//!     let first_page = client.dcat_page(1).await?;
//!     let _ = first_page;
//! }
//!
//! let page = client
//!     .package_search(&SearchQuery::text("agriculture").rows(10))
//!     .await?;
//! for pkg in &page.results {
//!     if pkg.has_queryable_resource() {
//!         // rows are available through datastore_search
//!     } else {
//!         // the common case: fall back to downloading and parsing the file
//!     }
//! }
//! # Ok(())
//! # }
//! ```

mod capabilities;
mod client;
mod error;
pub mod models;
mod open_routes;

/// Conversion into the MCP tool-error taxonomy. Enabled by the `mcp` feature.
#[cfg(feature = "mcp")]
mod mcp;

pub use capabilities::{Capabilities, StatusShow};
pub use client::{
    CapabilityObserver, CapabilityRefresh, CatalogueScope, CkanClient, CkanClientConfig,
    DatastoreQuery, FilterClause, MAX_OFFSET, MAX_PAGE_ROWS, SearchQuery,
};
pub use error::CkanError;
pub use models::{
    CkanEnvelope, DatastoreField, DatastoreSearchResult, Group, Organization, Package,
    PackageSearchResult, Resource, Tag,
};
pub use open_routes::{ListState, Reading, RecordedCatalogue, THEMES_NOT_STATED};
