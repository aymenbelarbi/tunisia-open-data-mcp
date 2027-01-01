//! The CKAN MCP server, as a library.
//!
//! Five portals — the national catalog, agriculture, transport, culture and the
//! Humanitarian Data Exchange —
//! run the same CKAN software with different configuration. So they get one
//! implementation and four [`PortalProfile`]s, not four copied crates: a fix to
//! search behaviour lands once, and the differences between the portals are
//! visible in a single file instead of diffused across four.
//!
//! `servers/` holds only thin binaries over this crate — the bundled
//! `tn-opendata-mcp` serving all of them, and the per-portal binaries serving one
//! each.
//!
//! # Degrading rather than failing
//!
//! Three portals in this family are measurably flaky and one serves no HTTPS at
//! all. [`PortalRegistry::start`] therefore never fails, and never waits: each
//! portal is checked in the background, a portal that does not answer becomes
//! [`PortalStatus::Unavailable`] with its reason kept verbatim, and it is checked
//! again every [`RECHECK_EVERY`]. The server answers from the first request.
//!
//! That matters more than it sounds. A server that refuses to start unless every
//! portal it was asked for answers is a server that is frequently down for no
//! reason — and when it is down, there is nobody left to explain why.
//!
//! This paragraph named `connect_all` until it was checked, though every real
//! path called `connect`; and from 2026-12-07 every real path (`runtime::serve`,
//! and so all five binaries) calls `start`, which is where the degradation
//! lives. [`PortalRegistry::connect`] is `start` followed by waiting for each
//! portal's first answer, for callers that are not servers.
//!
//! # Example
//!
//! ```no_run
//! use std::sync::Arc;
//! use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! // Returns at once; the portals are checked in the background.
//! let registry = Arc::new(PortalRegistry::start(&PortalId::ALL));
//! let server = CkanMcpServer::new("tn-opendata-mcp", registry);
//! # Ok(())
//! # }
//! ```

mod agri;
mod catalog;
mod climate;
mod columns;
mod fanout;
#[cfg(test)]
mod partial_answers;
mod places;
mod profile;
mod registry;
mod resource_map;
mod rows;
mod runtime;
mod server;
mod taxi;
mod widget;

pub use agri::{
    COOPERATIVE_SURVEY, COOPERATIVES, CROP_PRODUCTION, DataArgs, DataTable, DataTables,
    SCHEMA_SURVEY, SUBJECTS, Subject, WATER_RESOURCES, find_tables as find_agricultural_tables,
};
pub use catalog::ORPHANED_HOSTS;
pub use catalog::{
    DatasetSummary, ResourceSummary, SearchArgs, SearchResults, search as search_datasets,
};
pub use climate::derived_field_inventory as climate_field_inventory;
pub use climate::{
    Measurement, Observation, ObservationArgs, Observations, Station, StationArgs, Stations,
    list_stations as list_climate_stations, observations as climate_observations,
};
pub use columns::{Field, has_coordinates, resolve, resolve_all};
pub use fanout::{FanOutCache, cache as fan_out_cache};
pub use places::{
    FindArgs, Listing, ListingCache, PLACE_FIELD_CLASSES, PLACE_FIELD_CLASSES_WITH_POINT, Place,
    Places, derived_field_inventory as place_field_inventory, find as find_cultural,
    find_in as find_places, find_transport as find_transport_stops, listing_cache,
};
pub use profile::{
    DatastoreCoverage, NATIONAL_DATASTORE_COVERAGE, PDF_TEXT_LAYER_SAMPLE, PdfTextSample, PortalId,
    PortalProfile,
};
pub use registry::{
    OnAvailable, PortalRegistry, PortalSnapshot, PortalStatus, RECHECK_EVERY, STOPPED_AFTER,
    WAIT_FOR_CHECK, WAIT_FOR_RECHECK, Watchers,
};
pub use resource_map::{
    MapError, MappedResource, ResourceHealth, ResourceMap, Validation, validate,
};
pub use rows::derived_field_inventory as row_field_inventory;
pub use rows::{
    Downloads, HeldPdf, ParsedFile, PdfArgs, PdfResult, QueryArgs, QueryColumn, QueryOutcome,
    QueryResult, ReadArgs, TabularColumn, TabularResult, parsed_file_cache, pdf_file_cache,
    read_pdf, read_tabular, resource_routing_hints,
};
pub use runtime::{RunError, init_tracing, run_binary, serve};
pub use server::{
    CkanMcpServer, DatasetArgs, DatasetDetail, OrganizationList, PortalArgs, PortalReport,
    Reachability, ResourceArgs, ResourceSchema, SchemaField, ThemeList,
};
pub use taxi::{
    TaxiArgs, TaxiLine, TaxiLines, derived_field_inventory as taxi_field_inventory,
    find_lines as find_taxi_lines,
};
/// Transport selection, re-exported so the CKAN binaries need one import.
pub use tn_mcp_remote::Transport;
pub use widget::{MCP_APP_MIME_TYPE, PREVIEW_SENTENCE, PREVIEWED_TOOL, TABLE_PREVIEW_URI};
