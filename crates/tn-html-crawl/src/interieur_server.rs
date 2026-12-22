//! The interior-ministry MCP server: find a dataset, read it, or read the
//! administrative hierarchy.
//!
//! # What is built and what is not
//!
//! MCP-06 § 5 prescribes two domain tools — road safety and administrative
//! divisions. **One is built and one is not, and both decisions come from
//! counting the datasets rather than from the effort.**
//!
//! `get_road_safety_statistics` stays unbuilt: the subset is **41 datasets, 29
//! of them naming 2013 or earlier, and 2015 is the newest year any title
//! names** — so a nationally-named, present-tense tool would answer from a
//! decade-old fragment. Re-measured 2026-08-17 across all 210 catalogue titles;
//! the 39 this said before was the first, unreproducible count.
//! `decisions_live.rs` re-runs it rather than quoting it.
//!
//! `get_administrative_divisions` **is** built, and was refused until
//! 2026-08-17 on the same reasoning applied to a wrong number — "the subset is
//! two datasets, and neither was sampled". Crawling all 21 listing pages found
//! six on a strict reading and eight counting the municipality directory and
//! the capital coordinates. Sampling them then produced the constraint the tool
//! is shaped by: **the portal's two delegation datasets disagree, 264 against
//! 274**, so the tool returns both figures with the dataset that states each.
//! Issue #60; the joining logic and its evidence are in [`crate::divisions`].
//!
//! The accounting for both prescribed names lives in `COMPATIBILITY.md`.
//!
//! # The catalogue is crawled once and cached
//!
//! There is no search API, so searching means holding the catalogue. A full
//! listing crawl is 21 requests — every page, ten rows each — and the result is
//! ~98 KB of index. Detail pages are fetched one at a time, on demand, and
//! cached separately: crawling all 210 up front would be 231 requests and
//! ~10.6 MiB against a ministry CMS for data nobody asked for yet.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{ByteBudget, Cache, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{Caveat, ResultEnvelope, ServerIdentity, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::error::CrawlError;
use crate::interieur::{
    DatasetSummary, EXPECTED_DATASETS, HOST, InterieurClient, LISTING_PAGE, LISTING_PAGES, Locale,
    MAX_LISTING_PAGES, ROWS_PER_PAGE, is_soft_404, parse_detail_in, parse_listing, stated_total,
};

const INSTRUCTIONS: &str = "\
Tunisia's Ministry of the Interior publishes datasets at opendata.interieur.gov.tn, 210 \
when counted on 2026-12-21: road safety, administrative divisions, municipal and regional statistics, and the \
ministry's own access-to-information reports.

Five things to know before you rely on it:

1. This is an archive more than a live feed. Most of the catalogue was published between \
2013 and 2015, and on 2026-08-17 the newest dataset of any kind dated from 2022. Quote the coverage \
dates this server returns rather than implying the figures are current.
2. Every dataset carries its own table with its own column names. Nothing is normalised \
across datasets, so read the column names each one returns instead of assuming a shape.
3. The site has no API. Everything here is parsed from its HTML, and a page that changes \
shape is reported as an error rather than as an empty result.
4. A slug this portal does not know is answered with HTTP 200 and its home page rather \
than a 404. That is detected and refused, so a wrong slug is an error you can see rather \
than an empty dataset you cannot.
5. Titles are French and Arabic, and search matches words, not meanings: translate an \
English query before searching, `sécurité routière` or `السلامة المرورية` rather than \
`road safety`.

Current view only: these tools read what the portal publishes now. They keep no earlier versions, and there are no revision, validity-period or as-known-at queries; keep the answer envelope if you need to reproduce a result.";

/// The result window for a catalogue search.
///
/// 200 rather than 210: the ceiling is a window into the catalogue, not a way
/// to fetch all of it in one call. The whole index with every field serialises
/// to ~98 KB, under a tenth of the response budget, so the cap is about giving
/// a caller a reason to filter rather than about bytes.
const SEARCH_ROWS: Window = Window::new(25, 200);

/// Rows of each table `get_interior_dataset` returns unasked, and the most it returns in one
/// call. A table with more rows is answered in windows, with `next_offset` to continue (#279).
const DATASET_ROWS: Window = Window::new(1000, 5000);

/// Arguments to `get_administrative_divisions`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DivisionArgs {
    /// One governorate, in French or Arabic (`Sfax` or `صفاقس`), matched without accents
    /// or the definite article. Omit for all 24.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub governorate: Option<String>,
    /// Include each governorate's delegation names. Defaults to true.
    ///
    /// 264 names in total on 2026-08-17, so a caller who wants only the counts can say so.
    pub include_delegation_names: Option<bool>,
}

/// One governorate, as every source that mentions it describes it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GovernorateRow {
    /// The name, as `nombre-de-delegations-par-gouvernorat` spells it — or, if
    /// that dataset did not answer, as whichever source did.
    pub name: String,
    /// The institute's code for the governorate, from the gazetteer (#224): not the
    /// portal's own value. `null` when the gazetteer does not know the name.
    pub ins_code: Option<String>,
    /// The ISO 3166-2:TN code, from the same gazetteer row. It differs from `ins_code` for
    /// 17 of the 24 governorates.
    pub iso_code: Option<String>,
    /// Other spellings the portal uses for the same governorate.
    pub also_spelled: Vec<String>,
    /// Delegations named by `delegations-par-gouvernorats-de-la-republique`.
    pub delegation_names: Vec<String>,
    /// The delegation count `delegations-par-gouvernorats-de-la-republique` states.
    pub delegations_listed: Option<u32>,
    /// The delegation count `nombre-de-delegations-par-gouvernorat` states.
    pub delegations_counted: Option<u32>,
    /// The *imada* count `nombre-de-secteurs-par-gouvernorat` states.
    pub imadas: Option<u32>,
    /// The capital's name, as the coordinates dataset spells it.
    pub capital: Option<String>,
    /// Degrees north.
    pub latitude: Option<f64>,
    /// Degrees east.
    pub longitude: Option<f64>,
}

/// Two datasets stating different figures for the same governorate.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CountDisagreement {
    /// What is counted, and where.
    pub subject: String,
    /// The slug and the figure it states, one entry per source.
    pub figures: Vec<StatedFigure>,
}

/// One source's figure.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StatedFigure {
    /// The dataset that states it.
    pub dataset: String,
    /// What it states.
    pub value: u32,
}

/// A level of the hierarchy this tool does not return, and where it lives.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DeeperLevel {
    /// The slug to pass to `get_interior_dataset`.
    pub dataset: String,
    /// What it holds, and in which language.
    pub holds: String,
}

/// Tunisia's administrative hierarchy, with its contradictions intact.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AdministrativeDivisions {
    /// The governorates, filtered if the caller asked for one.
    pub governorates: Vec<GovernorateRow>,
    /// Governorates in the republic, before any filter.
    pub total_governorates: usize,
    /// Delegations, summed from `delegations-par-gouvernorats-de-la-republique`.
    ///
    /// Absent, rather than zero, when that dataset did not answer.
    pub delegations_listed_total: Option<u32>,
    /// Delegations, summed from `nombre-de-delegations-par-gouvernorat`.
    ///
    /// Absent, rather than zero, when that dataset did not answer.
    pub delegations_counted_total: Option<u32>,
    /// Imadas, summed from `nombre-de-secteurs-par-gouvernorat`.
    ///
    /// Absent, rather than zero, when that dataset did not answer.
    pub imadas_total: Option<u32>,
    /// Every per-governorate figure the two delegation datasets disagree on.
    ///
    /// Empty when only one of them answered — which means *not compared*, not
    /// *no disagreement*, so read it against `sources_unavailable`.
    pub disagreements: Vec<CountDisagreement>,
    /// The datasets this answer was actually assembled from.
    pub sources: Vec<String>,
    /// The datasets that did not answer, each with why.
    ///
    /// Empty on a complete answer. Non-empty means every figure those datasets
    /// state is missing from this result rather than zero in it.
    pub sources_unavailable: Vec<String>,
    /// Levels below the governorate, and the datasets that hold them.
    pub deeper_levels: Vec<DeeperLevel>,
}

/// Arguments to `search_interior_datasets`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Text to match against titles, case- and accent-insensitively, in French or
    /// Arabic: translate an English query first (`accidents`, not `crashes`). An Arabic
    /// query is matched against the portal's Arabic titles, which each result then carries
    /// as `title_ar`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// Dataset type, e.g. `Documents`. Substring, case-insensitive.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub dataset_type: Option<String>,
    /// Category, e.g. `Le Ministère`. Substring, case-insensitive.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub category: Option<String>,
    /// Producing directorate. Substring, case-insensitive.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub producer: Option<String>,
    /// How many datasets to return, 1–200. Defaults to 25.
    #[serde(default)]
    #[schemars(transform = SEARCH_ROWS.schema())]
    pub limit: Option<u32>,
    /// Datasets to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Arguments to `get_interior_dataset`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct DatasetArgs {
    /// The dataset's slug, from `search_interior_datasets`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub slug: String,
    /// Read only the table with this `tables[].index`. Absent: every table.
    #[serde(default)]
    pub table: Option<usize>,
    /// Rows per table, 1–5000. Defaults to 1000. A longer table is cut and `next_offset` set.
    #[serde(default)]
    #[schemars(transform = DATASET_ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip in each table: the last `next_offset`.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// One dataset in a search result.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct InteriorDataset {
    /// Pass this to `get_interior_dataset`.
    pub slug: String,
    /// Title as published, in French.
    pub title: String,
    /// The Arabic listing's title as published, given when the query was Arabic: the one it
    /// matched. Read `title_ar_script` before presenting it as Arabic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_ar: Option<String>,
    /// Script of `title_ar`, from its letters: `arabic`, `latin`, `mixed` or `other`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_ar_script: Option<String>,
    /// Type, when the row states one. One row of 210 states nothing at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset_type: Option<String>,
    /// Category, absent on nine rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Producing directorate, absent on five rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub producer: Option<String>,
    /// The period the data covers, as published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporal_coverage: Option<String>,
    /// Publication date, `YYYY/MM/DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
}

/// What `search_interior_datasets` returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DatasetSearch {
    /// Datasets in the index this server built, one per slug: the rows it read, not the
    /// portal's own figure (that is `stated_total`).
    pub total_in_catalogue: usize,
    /// The total the portal's listing states, absent when it could not be read. A figure that
    /// differs from `total_in_catalogue` comes with a `partial_coverage` caveat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stated_total: Option<usize>,
    /// How many matched before the window was applied.
    pub matched: usize,
    /// How many are in this window.
    pub returned: usize,
    /// Offset for the next window, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// The matches.
    pub datasets: Vec<InteriorDataset>,
    /// Every value the catalogue actually uses, so a caller can filter without
    /// guessing. Computed over the whole index rather than the matches.
    pub available_types: Vec<String>,
    /// Every category in use.
    pub available_categories: Vec<String>,
    /// Every producer in use.
    pub available_producers: Vec<String>,
    /// Where the catalogue was read.
    pub source_page: String,
}

/// One table on a dataset's page, exactly as published.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PublishedTable {
    /// Position on the page. Some datasets publish more than one table.
    pub index: usize,
    /// Column names as the portal wrote them. Empty cells stay empty.
    pub columns: Vec<String>,
    /// Data rows on the page, before any window.
    pub rows_total: usize,
    /// The rows, as text. Nothing is parsed into numbers or dates: the
    /// catalogue mixes comma decimals, Arabic script and blank cells, and
    /// guessing a type would be inventing one.
    pub rows: Vec<Vec<String>>,
}

/// A file the dataset's page offers.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PublishedFile {
    /// Where to download it.
    pub url: String,
    /// Extension from the URL, which is the only reliable format signal — the
    /// directory is not: a PDF is published under `/content/doc/`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// What `get_interior_dataset` returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct InteriorDatasetDetail {
    /// The slug read.
    pub slug: String,
    /// Title as published.
    pub title: String,
    /// The page's own metadata rows, as label/value pairs in page order.
    pub metadata: Vec<MetadataField>,
    /// The dataset's tables. Most datasets publish exactly one.
    pub tables: Vec<PublishedTable>,
    /// The `offset` that continues a cut table; absent when none was cut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// The rows of the separate totals table the ministry prints beside the data on
    /// about a third of pages (`Total | 8924 | 1208 | 12495`), cell by cell, as
    /// published. Its columns are the data table's. Empty when the page has none.
    pub published_totals: Vec<Vec<String>>,
    /// Downloadable files, where the dataset offers any. Most do not.
    pub files: Vec<PublishedFile>,
    /// The page this came from.
    pub source_page: String,
}

/// One metadata row.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct MetadataField {
    /// The portal's own label for the field.
    pub label: String,
    /// Its value, as published.
    pub value: String,
}

/// This portal's token in a document id.
const PORTAL: &str = "interieur";

/// What a drift signal names for the four-dataset division join.
const DIVISION_DATASETS: &str = "https://opendata.interieur.gov.tn/fr/datas/view (four datasets)";

/// The one argument `search` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepSearchArgs {
    /// Words from a dataset's title, in French or Arabic: `sécurité routière` or
    /// `السلامة المرورية`, not `road safety`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: String,
}

/// The one argument `fetch` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepFetchArgs {
    /// An `id` from a `search` result, copied exactly.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub id: String,
}

/// How old a cached read is, for [`ResultEnvelope::from_cache`]: the age, and whether it is
/// past the freshness window.
fn cache_age(freshness: &tn_cache::Freshness) -> tn_mcp_common::CacheAge {
    tn_mcp_common::CacheAge::new(freshness.age(), freshness.is_stale())
}

/// The crawled catalogue index: the rows read, and what the crawl knew about its own coverage.
///
/// Cached whole, so a caller served from the cache still learns that the crawl that built
/// it was short (#340).
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub(crate) struct Catalogue {
    /// One row per dataset slug, in listing order. A slug listed on two pages is kept at its
    /// first place: the portal paginates a sorted list whose order can change under a crawl,
    /// and a repeat is the symptom.
    pub(crate) rows: Vec<DatasetSummary>,
    /// The total the portal's paginator stated on the last page read, when it stated one.
    pub(crate) stated_total: Option<usize>,
    /// The stated total needs more listing pages than the crawl will read.
    pub(crate) page_cap_reached: bool,
}

impl Catalogue {
    /// Caveats for an index that is not the whole catalogue.
    ///
    /// The comparison is with the total the portal states on its own pages, not with a
    /// figure recorded when this was written. Without a stated total the recorded figure
    /// is the only yardstick left, and it is used then.
    fn coverage_caveats(&self) -> Vec<Caveat> {
        let read = self.rows.len();
        let mut caveats = Vec::new();
        if self.page_cap_reached {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "the portal states {} datasets, more than the {MAX_LISTING_PAGES} listing \
                     pages this crawl will read hold; the catalogue was not fully read and \
                     {read} datasets are indexed",
                    self.stated_total
                        .map_or_else(String::new, |n| n.to_string())
                ),
            });
        }
        match self.stated_total {
            Some(stated) if stated != read && !self.page_cap_reached => {
                caveats.push(Caveat::PartialCoverage {
                    detail: format!(
                        "the portal states {stated} datasets and the crawl indexed {read}, so \
                         a dataset may be missing from these results (or listed twice and \
                         counted once): a row can move between listing pages while the crawl \
                         runs. It is read again when the index expires"
                    ),
                });
            }
            None if read < EXPECTED_DATASETS => caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "the crawl yielded {read} datasets where {EXPECTED_DATASETS} were expected \
                     and the portal's own total could not be read; some listing pages may not \
                     have been read"
                ),
            }),
            _ => {}
        }
        caveats
    }
}

/// The interior-ministry MCP server.
#[derive(Clone)]
pub struct InterieurMcpServer {
    client: Arc<InterieurClient>,
    index: Arc<Cache<Catalogue>>,
    pages: Arc<Cache<String>>,
    metrics: Arc<tn_observability::Metrics>,
    /// Page bodies whose markup change has already been signalled, so a page read many
    /// times counts once (#205). Bounded: cleared when it passes [`SIGNALLED_PAGES`].
    shape_signalled: Arc<std::sync::Mutex<std::collections::HashSet<u64>>>,
    tool_router: ToolRouter<Self>,
    /// The advertised tools, computed once and shared by every clone (#479).
    surface: tn_mcp_common::surface::AdvertisedTools,
}

/// How many distinct changed pages are remembered before the memory is cleared.
const SIGNALLED_PAGES: usize = 512;

impl std::fmt::Debug for InterieurMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InterieurMcpServer").finish_non_exhaustive()
    }
}

#[tool_router]
impl InterieurMcpServer {
    /// Build a server.
    ///
    /// # Errors
    ///
    /// [`CrawlError`] if the HTTP client cannot be built.
    pub fn new() -> Result<Self, CrawlError> {
        // First, so the client and both caches can report into it (CODE-09).
        let metrics = Arc::new(tn_observability::Metrics::new());
        let observer: Arc<dyn tn_http::TransportObserver> = metrics.clone();
        let client = InterieurClient::with_config(tn_http::PortalClientConfig {
            observer: Some(observer),
            ..tn_http::PortalClientConfig::default()
        })?;
        Ok(Self::assemble(client, metrics, Arc::new(SystemClock)))
    }

    /// Build over a client the caller configured itself, such as one for pages served
    /// from a local socket ([`InterieurClient::over`]). The server's counters see its
    /// caches but not that client's retries.
    #[must_use]
    pub fn over(client: InterieurClient) -> Self {
        Self::assemble(
            client,
            Arc::new(tn_observability::Metrics::new()),
            Arc::new(SystemClock),
        )
    }

    /// As [`over`](Self::over), with the caches aging on `clock`, so a test can age an
    /// entry without waiting twelve hours. The answers are still dated from the system
    /// clock, so a test compares them with the time of the first call.
    #[doc(hidden)]
    #[must_use]
    pub fn over_with_clock(client: InterieurClient, clock: Arc<dyn tn_cache::Clock>) -> Self {
        Self::assemble(client, Arc::new(tn_observability::Metrics::new()), clock)
    }

    fn assemble(
        client: InterieurClient,
        metrics: Arc<tn_observability::Metrics>,
        clock: Arc<dyn tn_cache::Clock>,
    ) -> Self {
        Self {
            client: Arc::new(client),
            index: Arc::new(
                Cache::in_memory_with_clock(presets::crawl_index(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // Keyed on a dataset's slug, so bounded in bytes as well as in count.
            pages: Arc::new(
                Cache::in_memory_within_with_clock(
                    presets::parsed_files(),
                    ByteBudget::new(presets::PARSED_FILES_BYTES, String::capacity),
                    clock,
                )
                .counted_in(Arc::clone(&metrics)),
            ),
            metrics,
            shape_signalled: Arc::default(),
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
        }
    }

    /// Signal a markup change found after the refresh, once per distinct failure. The four
    /// division pages are cached raw and joined on every call, so signalling on every failed
    /// join would count one redesign once per request. Returns whether the signal was emitted.
    fn signal_shape_once(&self, error: &CrawlError, page: &str, key: &str, detail: &str) -> bool {
        use std::hash::{Hash as _, Hasher as _};
        if !matches!(error, CrawlError::ShapeChanged { .. }) {
            return false;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (key, detail).hash(&mut hasher);
        let fresh = self.shape_signalled.lock().is_ok_and(|mut seen| {
            if seen.len() >= SIGNALLED_PAGES {
                seen.clear();
            }
            seen.insert(hasher.finish())
        });
        fresh && crate::mcp::signal_shape_change(error, page, &self.metrics).is_some()
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// The tool surface, for the conformance suite.
    ///
    /// Four servers carry this method with identical bodies, and it is left that
    /// way on purpose. `tool_router` is a private field on all four structs, so
    /// a shared free function cannot reach it, and a trait would replace four
    /// one-line bodies with four one-line accessors plus a trait definition —
    /// more surface to keep in step, not less.
    #[must_use]
    pub fn tool_router_surface(&self) -> Vec<rmcp::model::Tool> {
        // `list_tools` serves exactly this, so this and the wire cannot
        // disagree. The conformance suite reads *this*; a client reads
        // `list_tools`. Shape only one of them and the guard certifies a surface
        // nobody is served — which is the shape of defect this repository keeps
        // finding.
        self.advertised_tools().to_vec()
    }

    /// The advertised tools, built on first use and kept for the life of the server.
    ///
    /// Building them flattens every schema. `tools/list` used to do that on every call,
    /// which was slower than a reference server on the official Python SDK and slower
    /// still when callers arrived together (#479). The tools are fixed when the server is
    /// built, so they are computed once, and every clone of the server shares them.
    fn advertised_tools(&self) -> &[rmcp::model::Tool] {
        self.surface.get_or_build(|| {
            self.tool_router
                .list_all()
                .into_iter()
                .map(tn_mcp_common::advertised)
                .collect()
        })
    }

    // ----------------------------------------- the deep-research two-tool door

    /// Search the crawled catalogue.
    #[tool(
        name = "search",
        title = "Search interior ministry data",
        annotations(
            title = "Search interior ministry data",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `search_interior_datasets`, which filters and returns more. Searches the Tunisian interior ministry's open-data catalogue by free text over \
            dataset titles, categories and producers; an Arabic query is matched against the Arabic titles. \
            Returns documents with ids that `fetch` reads."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<DeepSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let needle = tn_mcp_common::fold(&args.query);
        // `SearchHits` has no envelope, so the cache age reaches the caller through each
        // hit's `retrieved_at`: the time the index was fetched, as on every other tool
        // (#380). A past-window index has no caveat slot here; `search_interior_datasets`
        // carries the stale caveat.
        let (rows, catalogue_age) = {
            let cached = self.catalogue().await?;
            let age = cache_age(&cached.freshness);
            (cached.value, age)
        };
        let rows = &rows.rows;
        let mut clean = Sanitiser::new(Budget::preview());
        let (portal, retrieved_at) = tn_mcp_common::SearchHit::provenance(
            PORTAL,
            catalogue_age.fetched_at(SystemClock.now_unix()),
        );

        // An Arabic query is matched against the Arabic listing's titles, joined to the
        // French rows by slug, exactly as `search_interior_datasets` does (TOOL-18, #291).
        // The French listing alone cannot match it: it holds no Arabic title.
        let arabic_titles = if is_arabic(&args.query) {
            Some(self.arabic_titles().await?.0)
        } else {
            None
        };

        let results = rows
            .iter()
            .filter(|row| {
                needle.is_empty()
                    || tn_mcp_common::fold(&row.title).contains(&needle)
                    || arabic_titles
                        .as_ref()
                        .and_then(|titles| titles.get(&row.slug))
                        .is_some_and(|title| tn_mcp_common::fold(title).contains(&needle))
                    || row
                        .category
                        .as_deref()
                        .is_some_and(|c| tn_mcp_common::fold(c).contains(&needle))
                    || row
                        .producer
                        .as_deref()
                        .is_some_and(|p| tn_mcp_common::fold(p).contains(&needle))
            })
            .filter_map(|row| {
                let id = tn_mcp_common::DocumentId::new(
                    PORTAL,
                    tn_mcp_common::DocumentKind::Dataset,
                    &row.slug,
                )
                .ok()?;
                let mut parts = Vec::new();
                if let Some(title_ar) = arabic_titles
                    .as_ref()
                    .and_then(|titles| titles.get(&row.slug))
                    .and_then(|title| clean.optional(Some(title.as_str())))
                {
                    // The label follows the letters, not the listing's name (#257).
                    let label = if tn_mcp_common::lacks_arabic_letters(&title_ar) {
                        "Arabic listing title (no Arabic letters)"
                    } else {
                        "Arabic title"
                    };
                    parts.push(format!("{label}: {title_ar}."));
                }
                if let Some(category) = clean.optional(row.category.as_deref()) {
                    parts.push(category);
                }
                if let Some(producer) = clean.optional(row.producer.as_deref()) {
                    parts.push(format!("Published by {producer}."));
                }
                if let Some(coverage) = clean.optional(row.temporal_coverage.as_deref()) {
                    parts.push(format!("Covers {coverage}."));
                }
                Some(tn_mcp_common::SearchHit {
                    id: id.to_string(),
                    title: clean.text(&row.title),
                    text: parts.join(" "),
                    // The dataset's own French page: a slug names the same dataset in
                    // both locales, and the title and category above are French
                    // (TOOL-07). `fetch` cites this page too, except for the few
                    // datasets whose French page is an empty placeholder: it reads and
                    // cites their Arabic page, which only a detail page reveals (review
                    // CORR-08). `DocumentId::new` above has accepted the slug.
                    url: Some(format!(
                        "https://{HOST}/{}/catalog/{}",
                        Locale::French.path(),
                        row.slug
                    )),
                    terms: tn_mcp_common::terms::SourceTerms::for_portal(PORTAL),
                    portal: portal.clone(),
                    retrieved_at: retrieved_at.clone(),
                })
            })
            .collect();

        Ok(Json(
            tn_mcp_common::SearchHits::of(results).hinting_for(&args.query),
        ))
    }

    /// Read one dataset named by a `search` id.
    #[tool(
        name = "fetch",
        title = "Fetch an interior ministry dataset",
        annotations(
            title = "Fetch an interior ministry dataset",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one dataset returned by `search`. Takes an `id` from a `search` result, \
            copied exactly. An id that was guessed rather than copied is refused: this portal \
            answers an unknown address with HTTP 200 and its home page, so a guess would otherwise \
            look like a document."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<DeepFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        let id = tn_mcp_common::DocumentId::parse(&args.id)?;
        if id.portal() != PORTAL || id.kind() != tn_mcp_common::DocumentKind::Dataset {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`{}` does not name a document on this server, which serves \
                   `{PORTAL}:dataset:<slug>`. Ids come from this server's own `search` \
                   results.",
                    args.id
                ),
            ));
        }

        // Slugs are `[a-z0-9-]`, the shape `get_interior_dataset` checks. Checked
        // here first, so a key no `search` issued is refused with `fetch`'s remedy
        // rather than that tool's, which names `search_interior_datasets`.
        if !crate::interieur::is_dataset_slug(id.key()) {
            return Err(id.not_issued("its key is not a dataset slug"));
        }

        // Through the existing tool rather than around it. `get_interior_dataset`
        // runs `parse_detail`, and `parse_detail` runs `is_soft_404` — which is
        // the only thing standing between a wrong slug and the ministry's home
        // page returned as a document, because this portal answers HTTP 200 for
        // an address it does not know. Rendering from the cached raw HTML would
        // skip exactly that check.
        let detail = self
            .get_interior_dataset(Parameters(DatasetArgs {
                slug: id.key().to_owned(),
                ..DatasetArgs::default()
            }))
            .await?
            .0;

        let mut text = String::new();
        for field in &detail.data.metadata {
            text.push_str(&format!("{}: {}\n", field.label, field.value));
        }
        for table in &detail.data.tables {
            text.push('\n');
            text.push_str(&table.columns.join(" | "));
            for row in &table.rows {
                text.push('\n');
                text.push_str(&row.join(" | "));
            }
        }
        // The ministry's own totals, which `get_interior_dataset` returns as
        // `published_totals`: a client reading through `fetch` gets them too (review
        // CODE-12).
        if !detail.data.published_totals.is_empty() {
            text.push_str("\n\nPublished totals:");
            for row in &detail.data.published_totals {
                text.push('\n');
                text.push_str(&row.join(" | "));
            }
        }

        Ok(Json(tn_mcp_common::FetchedDocument::new(
            tn_mcp_common::FetchedParts {
                id: id.to_string(),
                title: detail.data.title.clone(),
                text,
                url: Some(detail.data.source_page.clone()),
                // Inherited from the envelope rather than stamped again. `get_interior_dataset`
                // has already dated this answer correctly — including subtracting the age when
                // the page came from a cache the portal would not refresh — and re-reading the
                // clock here would put a second, disagreeing timestamp on the same data. That
                // is the drift `DocumentMetadata::new`'s own doc warns about, in the one place
                // that had the right answer already in hand.
                metadata: Some(tn_mcp_common::DocumentMetadata {
                    portal: PORTAL.to_owned(),
                    retrieved_at: detail.source.retrieved_at.clone(),
                    terms: detail.source.terms.clone(),
                    caveats: detail
                        .caveats
                        .iter()
                        .map(tn_mcp_common::Caveat::describe)
                        .collect(),
                }),
            },
        )))
    }

    /// Crawl every listing page once, and keep it.
    ///
    /// Returns the `Cached` rather than the value: `get_or_refresh` serves the last
    /// complete crawl when a refresh fails, and dropping `.freshness` here is what made
    /// every tool downstream of it stamp `retrieved_at` with *now* and attach no
    /// `Caveat::Stale`. The whole interior catalogue can be a day old and the answer said
    /// it had just been read.
    async fn catalogue(&self) -> Result<tn_cache::Cached<Arc<Catalogue>>, ToolFailure> {
        self.catalogue_in(Locale::French).await
    }

    /// The Arabic listing's titles by slug, and how stale they are: what an Arabic query is
    /// matched against, in `search_interior_datasets` and in `search` alike.
    async fn arabic_titles(
        &self,
    ) -> Result<
        (
            std::collections::HashMap<String, String>,
            tn_mcp_common::CacheAge,
        ),
        ToolFailure,
    > {
        let arabic = self.catalogue_in(Locale::Arabic).await?;
        let age = cache_age(&arabic.freshness);
        let titles = arabic
            .value
            .rows
            .iter()
            .map(|row| (row.slug.clone(), row.title.clone()))
            .collect();
        Ok((titles, age))
    }

    /// [`Self::catalogue`] in one locale: the Arabic listing holds the same datasets
    /// under the same slugs, with Arabic titles (TOOL-18). Each locale is crawled and
    /// cached on its own, and the Arabic one only when an Arabic query asks for it.
    async fn catalogue_in(
        &self,
        locale: Locale,
    ) -> Result<tn_cache::Cached<Arc<Catalogue>>, ToolFailure> {
        let key = tn_mcp_common::cache_key(match locale {
            Locale::French => "interieur-index",
            Locale::Arabic => "interieur-index-ar",
        })?;
        let client = Arc::clone(&self.client);
        let metrics = Arc::clone(&self.metrics);
        let index = (*self.index).clone();
        let refreshed_key = key.clone();

        tn_mcp_common::progress::phase(match locale {
            Locale::French => "reading the ministry's dataset list",
            Locale::Arabic => "reading the ministry's Arabic dataset list",
        });
        let cached = self
            .index
            .get_or_refresh(&key, || async move {
                let mut all: Vec<DatasetSummary> = Vec::with_capacity(EXPECTED_DATASETS);
                let mut seen: std::collections::HashSet<String> =
                    std::collections::HashSet::with_capacity(EXPECTED_DATASETS);
                let mut stated_last: Option<usize> = None;
                let mut page_cap_reached = false;
                // How many pages the *portal* says there are, rather than how many there
                // were when this constant was written. Read off page one and clamped; the
                // fallback is `LISTING_PAGES` for a page whose paginator cannot be read.
                let mut pages = LISTING_PAGES;
                for page in 1..=MAX_LISTING_PAGES {
                    if page > pages {
                        break;
                    }
                    let html = client
                        .listing_page_in(locale, page)
                        .await
                        .map_err(to_failure)?;
                    // Every page states the catalogue total, and every page is
                    // checked against it: a page that suddenly parses to zero
                    // rows while still claiming 210 is a markup change, and
                    // `parse_listing` already refuses that. What is checked
                    // here is the opposite direction — a page that parses but
                    // whose stated total has collapsed.
                    if let Some(stated) = stated_total(&html) {
                        if stated == 0 {
                            return Err(ToolFailure::new(
                                ToolErrorKind::UpstreamRejected,
                                format!(
                                    "listing page {page} reports a catalogue of zero datasets \
                                   where {EXPECTED_DATASETS} were expected"
                                ),
                            ));
                        }
                        // Every page states it, and every page is believed: a catalogue
                        // that grows mid-crawl is read to its new size rather than to the
                        // size it had when page one loaded.
                        let wanted = stated.div_ceil(ROWS_PER_PAGE);
                        page_cap_reached = wanted > MAX_LISTING_PAGES;
                        stated_last = Some(stated);
                        pages = wanted.min(MAX_LISTING_PAGES);
                    }
                    let parsed = tn_mcp_common::off_the_workers_keeping(
                        "parsing a listing page",
                        move || parse_listing(&html),
                    )
                    .await?;
                    match parsed {
                        // By slug, first occurrence kept: a row that moved between two pages
                        // while the crawl ran is listed twice, and counting it twice would
                        // hide the dataset that took its place (#340).
                        Ok(rows) => {
                            all.extend(
                                rows.into_iter().filter(|row| seen.insert(row.slug.clone())),
                            );
                        }
                        Err(error) => {
                            // Observed here, inside the refresh, which runs once per crawl
                            // however many callers wait on it (#205). A listing that no
                            // longer parses is a redesign, and the last complete index is
                            // kept.
                            if let Some((found, expected, selector)) =
                                crate::mcp::signal_shape_change(&error, LISTING_PAGE, &metrics)
                            {
                                index.record_incomplete(
                                    &refreshed_key,
                                    &format!(
                                        "listing page {page}: {found} of {expected} expected \
                                         rows found by `{selector}`"
                                    ),
                                );
                            }
                            return Err(to_failure(error));
                        }
                    }
                }
                Ok::<_, ToolFailure>(Catalogue {
                    rows: all,
                    stated_total: stated_last,
                    page_cap_reached,
                })
            })
            .await?;
        Ok(cached)
    }

    /// One dataset page, fetched once and parsed.
    ///
    /// Shared by `get_interior_dataset` and `get_administrative_divisions`,
    /// which reads four pages through it — so a caller who reads one of those
    /// four afterwards pays for no second request.
    ///
    /// **French only.** The Arabic fallback is deliberately not here: the four
    /// division datasets all publish in French, and putting a conditional second
    /// fetch behind every internal read would spend requests on a case that
    /// affects five of 210 pages. `get_interior_dataset` applies it where a
    /// caller can actually see the difference.
    async fn detail(
        &self,
        slug: &str,
    ) -> Result<(crate::interieur::DatasetDetail, tn_mcp_common::CacheAge), ToolFailure> {
        self.detail_in(Locale::French, slug).await
    }

    /// One dataset page in one locale, fetched once and parsed.
    ///
    /// Returns the age alongside the parse, for the same reason `catalogue` returns the
    /// `Cached`: the page may be the last one that arrived before the portal stopped
    /// answering, and the caller is the only place that can say so.
    async fn detail_in(
        &self,
        locale: Locale,
        slug: &str,
    ) -> Result<(crate::interieur::DatasetDetail, tn_mcp_common::CacheAge), ToolFailure> {
        // The locale is in the cache key. Without it the Arabic page would
        // overwrite the French one for the same slug, and the next caller would
        // be served Arabic columns with no caveat saying so.
        let key = tn_mcp_common::cache_key(&format!("interieur-{}-{slug}", locale.path()))?;
        let client = Arc::clone(&self.client);
        let wanted = slug.to_owned();
        tn_mcp_common::progress::phase("reading the dataset's page");
        let cached = self
            .pages
            .get_or_refresh(&key, || async move {
                let html = client
                    .dataset_page_in(locale, &wanted)
                    .await
                    .map_err(to_failure)?;
                // Checked here, inside the refresh, so a refused page is an error from
                // the refresh and nothing is stored: the home page answered for a wrong
                // or unpublished slug must not stay cached under that slug (#293).
                if is_soft_404(&html) {
                    return Err(to_failure(CrawlError::SoftNotFound {
                        describing: "a dataset page",
                    }));
                }
                Ok(html)
            })
            .await?;

        let base = InterieurClient::base().map_err(to_failure)?;
        let (page, slug_owned) = (cached.value.clone(), slug.to_owned());
        let parsed = tn_mcp_common::off_the_workers("parsing a dataset page", move || {
            parse_detail_in(&page, &slug_owned, &base, locale).map_err(to_failure)
        })
        .await?;
        Ok((parsed, cache_age(&cached.freshness)))
    }

    // ------------------------------------------------------------------ the tools

    /// Search the catalogue.
    #[tool(
        name = "search_interior_datasets",
        title = "Search interior ministry datasets",
        annotations(
            title = "Search interior ministry datasets",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Search the datasets published by Tunisia's Ministry of the Interior, 210 when \
            counted on 2026-12-21: road safety, administrative divisions, municipal and regional figures. Matches a title in French or \
            Arabic, and filters on type, category and producing directorate in French. Most of this catalogue dates \
            from 2013-2015, so the coverage dates are returned with every result and should be \
            quoted."
    )]
    pub async fn search_interior_datasets(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<Json<ResultEnvelope<DatasetSearch>>, ToolFailure> {
        let cached = self.catalogue().await?;
        let mut stale_age = cache_age(&cached.freshness);
        let catalogue = cached.value;
        let rows = &catalogue.rows;
        let total_in_catalogue = rows.len();

        // An Arabic query is matched against the Arabic listing's titles, joined to the
        // French rows by slug (TOOL-18). It used to be refused: the index held only the
        // French listing, though the portal publishes the same catalogue in Arabic.
        let arabic_titles: Option<std::collections::HashMap<String, String>> =
            match args.query.as_deref() {
                Some(query) if is_arabic(query) => {
                    let (titles, age) = self.arabic_titles().await?;
                    stale_age = stale_age.older(age);
                    Some(titles)
                }
                _ => None,
            };

        let matches: Vec<&DatasetSummary> = rows
            .iter()
            .filter(|row| {
                let keep = |needle: Option<&String>, hay: Option<&String>| match needle {
                    None => true,
                    Some(n) => hay.is_some_and(|h| fold(h).contains(&fold(n))),
                };
                let title = match &arabic_titles {
                    Some(titles) => titles.get(&row.slug),
                    None => Some(&row.title),
                };
                keep(args.query.as_ref(), title)
                    && keep(args.dataset_type.as_ref(), row.dataset_type.as_ref())
                    && keep(args.category.as_ref(), row.category.as_ref())
                    && keep(args.producer.as_ref(), row.producer.as_ref())
            })
            .collect();

        let matched = matches.len();
        let limit = SEARCH_ROWS.resolve_usize(args.limit);
        let offset = args.offset.unwrap_or(0) as usize;

        // Every string below is written by a ministry CMS and reaches a model.
        let mut clean = Sanitiser::new(Budget::default());
        let datasets: Vec<InteriorDataset> = tn_mcp_common::slice_page(&matches, offset, limit)?
            .iter()
            .map(|row| {
                let title_ar = clean.optional(
                    arabic_titles
                        .as_ref()
                        .and_then(|titles| titles.get(&row.slug))
                        .map(String::as_str),
                );
                let title_ar_script = title_ar
                    .as_deref()
                    .map(|t| tn_mcp_common::script_label(t).to_owned());
                InteriorDataset {
                    // The key the caller passes back, so never cut short: only hidden and
                    // control characters go, which no real slug (`[a-z0-9-]`) has. It used to
                    // be returned as the listing's href had it, and an href is the ministry
                    // CMS's text like any other (SEC-10).
                    slug: clean.identifier(&row.slug),
                    title: clean.text(&row.title),
                    title_ar,
                    title_ar_script,
                    dataset_type: clean.optional(row.dataset_type.as_deref()),
                    category: clean.optional(row.category.as_deref()),
                    producer: clean.optional(row.producer.as_deref()),
                    temporal_coverage: clean.optional(row.temporal_coverage.as_deref()),
                    published: clean.optional(row.published.as_deref()),
                }
            })
            .collect();

        let returned = datasets.len();
        let next_offset = tn_mcp_common::next_offset(offset, returned, matched);

        let mut envelope = ResultEnvelope::from_cache(
            DatasetSearch {
                total_in_catalogue,
                stated_total: catalogue.stated_total,
                matched,
                returned,
                next_offset,
                datasets,
                // Cleaned, like the identical strings six lines above. These three are
                // whole-catalogue facet lists built from the same `dataset_type`,
                // `category` and `producer` fields that `datasets` runs through
                // `clean.optional` — so one response carried the same portal text both
                // sanitised and raw, and the raw copy is the one a caller reads to decide
                // what to filter on.
                available_types: distinct(rows, |r| r.dataset_type.as_ref(), &mut clean),
                available_categories: distinct(rows, |r| r.category.as_ref(), &mut clean),
                available_producers: distinct(rows, |r| r.producer.as_ref(), &mut clean),
                source_page: LISTING_PAGE.to_owned(),
            },
            "interieur",
            LISTING_PAGE,
            SystemClock.now_unix(),
            stale_age,
        );

        envelope = envelope.with_caveats(crate::environnement_server::text_caveats(&clean));
        if envelope.data.datasets.iter().any(|d| {
            d.title_ar
                .as_deref()
                .is_some_and(tn_mcp_common::lacks_arabic_letters)
        }) && let Some(caveat) = tn_mcp_common::no_arabic_letters_caveat(&["title_ar"])
        {
            envelope = envelope.with_caveat(caveat);
        }
        if matched == 0
            && let Some(hint) = args
                .query
                .as_deref()
                .and_then(tn_mcp_common::no_match_caveat)
        {
            envelope = envelope.with_caveat(hint);
        }
        for caveat in catalogue.coverage_caveats() {
            envelope = envelope.with_caveat(caveat);
        }
        Ok(Json(envelope))
    }

    /// The administrative hierarchy, with the portal's own contradictions.
    #[tool(
        name = "get_administrative_divisions",
        title = "Get administrative divisions",
        annotations(
            title = "Get administrative divisions",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Tunisia's administrative hierarchy from the interior ministry's own \
            datasets: all 24 governorates with their delegation counts, imada (territorial \
            sector) counts, delegation names, and capital coordinates. The portal publishes two \
            delegation datasets that disagreed on 2026-08-17 — 264 against 274 — so both figures are returned \
            with the dataset that states each, and the per-governorate differences are listed. \
            Do not quote a single delegation total without saying which dataset it came from. \
            If a source dataset does not answer or its page changed shape, the rest are still \
            returned: `sources` names what was read, `sources_unavailable` what was not and why, \
            and its totals are absent rather than zero. Only if none can be read is the call \
            refused."
    )]
    pub async fn get_administrative_divisions(
        &self,
        Parameters(args): Parameters<DivisionArgs>,
    ) -> Result<Json<ResultEnvelope<AdministrativeDivisions>>, ToolFailure> {
        // Four pages, through the same cache `get_interior_dataset` uses.
        //
        // **None of them is individually required.** Every count on
        // `GovernorateRow` is an `Option` because a source can be absent — and
        // until #64 none of them could ever be `None`, because this function
        // `?`'d on each fetch in turn. One dataset the ministry renames or
        // withdraws would have refused a call the other three could still
        // answer, and refused it as `NotFound`, which reads as *"Tunisia has no
        // administrative divisions"*.
        //
        // So the failures are collected rather than propagated, and only the
        // case where nothing at all answered is fatal.
        let listed = self.detail(crate::divisions::DELEGATIONS_LISTED).await;
        let counted = self.detail(crate::divisions::DELEGATIONS_COUNTED).await;
        let imadas = self.detail(crate::divisions::IMADAS_COUNTED).await;
        let capitals = self.detail(crate::divisions::CAPITALS).await;

        // Four pages, four ages. The answer is only as fresh as its **oldest** part: a
        // figure reconciled across four sources cannot be dated from the newest one.
        let stale_age = [&listed, &counted, &imadas, &capitals]
            .into_iter()
            .filter_map(|r| r.as_ref().ok().map(|(_, age)| *age))
            .fold(tn_mcp_common::CacheAge::NOW, tn_mcp_common::CacheAge::older);

        let listed = listed.map(|(detail, _)| detail);
        let counted = counted.map(|(detail, _)| detail);
        let imadas = imadas.map(|(detail, _)| detail);
        let capitals = capitals.map(|(detail, _)| detail);

        let mut clean = Sanitiser::new(Budget::default());
        let (sources, mut unavailable) =
            division_sources(&listed, &counted, &imadas, &capitals, &mut clean);
        let not_fetched = unavailable.len();

        // **One rule for both ways a source can fail** (#279): a source that did not answer
        // and one that answered in a shape this join cannot read are both left out and named
        // in `sources_unavailable` with the reason, and the other sources still join. The
        // reason stays visible, and a changed page is signalled as drift, once per distinct
        // set of pages (#205).
        let (sources, set_aside) = crate::divisions::readable(sources);
        if let Some((_, first)) = set_aside.first() {
            let detail = set_aside
                .iter()
                .map(|(_, e)| e.to_string())
                .collect::<Vec<_>>()
                .join(" | ");
            self.signal_shape_once(first, DIVISION_DATASETS, "interieur-divisions", &detail);
        }
        for (slug, error) in &set_aside {
            unavailable.push(format!(
                "`{slug}` (its page answered but its shape changed: {})",
                clean.text(&error.to_string())
            ));
        }

        // **The refusal must not be in the wrong words, and it was.**
        //
        // This called `crate::mcp::to_failure` with a carefully written second
        // argument — and that mapper attaches its second argument *only* on the
        // `SoftNotFound` arm. Every error `assemble` returns is a
        // `ShapeChanged`, so the whole message naming which datasets failed and
        // why was formatted and thrown away, and a total portal outage reached
        // the caller as `UpstreamRejected`, **not retryable**, described as
        // *"the page markup changed and the parser needs updating"*. A model
        // told that does not retry a site that is merely down.
        //
        // The two cases are told apart here rather than in `CrawlError`,
        // because the distinction is local knowledge: if every source failed to
        // *fetch*, nothing was parsed and this is availability. If some source
        // answered and `assemble` still refused, that is drift, and
        // `to_failure`'s wording for it is the right one.
        let divisions = crate::divisions::assemble(sources).map_err(|error| {
            if not_fetched == crate::divisions::SOURCES.len() {
                ToolFailure::new(
                    ToolErrorKind::PortalUnavailable,
                    format!(
                        "none of the four datasets this tool joins could be read: {}",
                        unavailable.join("; ")
                    ),
                )
                .suggesting(
                    "The slugs are built into this server, not something you passed, so there \
                     is nothing to correct in the call. The ministry's site answers \
                     intermittently — retry shortly, or call `get_interior_dataset` on any of \
                     those slugs to see what it is serving for them.",
                )
            } else {
                // Some datasets answered and the join still refused: drift in the pages'
                // columns, signalled once per distinct set of pages read (#205). When every
                // page that answered was set aside above, that signal has been sent and the
                // first of those errors is the one worth reporting.
                let reported = match set_aside.first() {
                    Some((_, first)) => first,
                    None => {
                        self.signal_shape_once(
                            &error,
                            DIVISION_DATASETS,
                            "interieur-divisions",
                            &error.to_string(),
                        );
                        &error
                    }
                };
                crate::mcp::to_failure(
                    reported,
                    "This tool joins four fixed datasets and the slugs are built in, not \
                     something you passed.",
                )
            }
        })?;

        let wanted = args.governorate.as_deref();
        let with_names = args.include_delegation_names.unwrap_or(true);

        let governorates: Vec<GovernorateRow> = divisions
            .governorates
            .iter()
            // Through `divisions`, so the promise this tool's schema makes —
            // matched without accents *or the definite article* — is kept by the
            // same normalisation that keeps the join honest. Matching here with
            // `fold` alone folded accents and not the article, so `El Kef` —
            // the spelling on the portal's own coordinates dataset — found
            // nothing while `kef` worked.
            .filter(|row| {
                wanted.is_none_or(|needle| crate::divisions::names_governorate(row, needle))
            })
            .map(|row| governorate_row(row, with_names, &mut clean))
            .collect();

        // A governorate name that matches nothing is a caller error worth
        // naming: the portal spells four of them more than one way, so "no
        // results" would look like the governorate has no data.
        if governorates.is_empty() {
            let known: Vec<&str> = divisions
                .governorates
                .iter()
                .map(|g| g.name.as_str())
                .collect();
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "no governorate matches `{}`",
                    args.governorate.unwrap_or_default()
                ),
            )
            .suggesting(format!(
                "The republic has 24: {}. Accents and the definite article are ignored, so \
                 `kef` finds `ElKef`, and each can be named in Arabic.",
                known.join(", ")
            )));
        }

        let answer = AdministrativeDivisions {
            governorates,
            total_governorates: divisions.totals.governorates,
            delegations_listed_total: divisions.totals.delegations_listed,
            delegations_counted_total: divisions.totals.delegations_counted,
            imadas_total: divisions.totals.imadas,
            disagreements: divisions
                .disagreements
                .iter()
                .map(|d| CountDisagreement {
                    // Names a governorate as the ministry's table spells it (SEC-10).
                    subject: clean.text(&d.subject),
                    figures: d
                        .figures
                        .iter()
                        .map(|(dataset, value)| StatedFigure {
                            dataset: (*dataset).to_owned(),
                            value: *value,
                        })
                        .collect(),
                })
                .collect(),
            // What was read, not what was asked for. This field's doc has always
            // said "the datasets this answer was assembled from"; listing all
            // four unconditionally made that false the moment one did not
            // answer.
            sources: divisions.read.iter().map(|s| (*s).to_owned()).collect(),
            sources_unavailable: unavailable.clone(),
            deeper_levels: crate::divisions::Divisions::deeper_levels()
                .into_iter()
                .map(|(dataset, holds)| DeeperLevel {
                    dataset: dataset.to_owned(),
                    holds: holds.to_owned(),
                })
                .collect(),
        };

        // The disagreement caveat is the tool's headline, and there are four
        // states it has to tell apart. Two of them were being described by a
        // sentence written for a different one:
        //
        // - both answered and they differ — the recorded case, and the only one
        //   the word "disagree" belongs in;
        // - both answered and they **agree**, which is the ministry fixing the
        //   thing this tool exists to report. The old text said "disagree …
        //   differing in 0 of the 24 governorates", contradicting itself in one
        //   sentence, on the day the good news arrived;
        // - one answered, so nothing was compared;
        // - **neither** answered, where the old text still asserted that one
        //   had, and called figures unchecked that do not exist.
        let mut caveats = vec![Caveat::PartialCoverage {
            detail: delegation_caveat(
                answer.delegations_listed_total,
                answer.delegations_counted_total,
                answer.disagreements.len(),
                &unavailable,
            ),
        }];

        // A source that answered and matched no governorate is neither present
        // nor missing, and it is the one case a caller cannot see from
        // `sources` and `sources_unavailable` alone.
        for (slug, joined) in &divisions.joined {
            if *joined == 0 && !unavailable.iter().any(|u| u.contains(slug)) {
                caveats.push(Caveat::PartialCoverage {
                    detail: format!(
                        "`{slug}` answered but matched none of the 24 governorates, so every \
                         figure it states is missing from this result. Its names have probably \
                         changed spelling in a way this join cannot follow."
                    ),
                });
            }
        }
        // The names the prose column yielded against the count the same row states (#279).
        // Reported whether or not the caller asked for the names: the count is the tool's own.
        // Only for the governorates this call returns: a query for one governorate is not
        // told about another's names.
        let mismatches: Vec<_> = divisions
            .name_count_mismatches()
            .into_iter()
            .filter(|(name, _, _)| {
                wanted.is_none_or(|needle| {
                    divisions.governorates.iter().any(|row| {
                        &row.name == name && crate::divisions::names_governorate(row, needle)
                    })
                })
            })
            .collect();
        if !mismatches.is_empty() {
            let named: Vec<String> = mismatches
                .iter()
                .map(|(name, stated, parsed)| {
                    format!(
                        "{} (states {stated}, {parsed} names read)",
                        clean.text(name)
                    )
                })
                .collect();
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "the delegation names of {} governorate(s) do not number the count the \
                     same dataset states for them: {}. The prose column was probably split \
                     wrongly there, so do not treat those lists as complete.",
                    mismatches.len(),
                    named.join("; ")
                ),
            });
        }
        if !unavailable.is_empty() {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "{} of the four datasets this tool joins did not answer: {}. Every figure \
                     they state is absent from this result rather than zero in it, and the \
                     governorates below come from the sources that did answer.",
                    unavailable.len(),
                    unavailable.join("; ")
                ),
            });
        }
        caveats.push(Caveat::PartialCoverage {
            detail: "this is the governorate level only. Imada names, municipalities and \
                 arrondissements are published in Arabic; `deeper_levels` names the datasets \
                 that hold them."
                .to_owned(),
        });
        caveats.extend(crate::environnement_server::text_caveats(&clean));

        // Provenance names the **spine** — the dataset the governorate set,
        // their order and their `name` spelling all come from.
        //
        // Naming `DELEGATIONS_COUNTED` unconditionally would have cited, as the
        // source of an answer, the one dataset that failed to produce it. But
        // the first fix for that took `read.first()`, and `read` is in `SOURCES`
        // order — whose first element is the *listing* dataset. On the ordinary
        // all-four-answered path that cited the 264 listing as the provenance of
        // a result whose headline is 274. One wrong citation was swapped for
        // another, on the path that actually runs.
        let cited = divisions.spine;

        Ok(Json(
            ResultEnvelope::from_cache(
                answer,
                "interieur",
                format!("https://{HOST}/fr/catalog/{cited}"),
                SystemClock.now_unix(),
                stale_age,
            )
            // Joined from the datasets read (`answer.sources`), all of them the Interior
            // site's, so one register id after deduplication; and the join is this
            // product's own work, so derived (#179).
            .with_terms(division_terms(&divisions.read))
            .with_field_classes(DIVISION_FIELD_CLASSES)
            .with_caveats(caveats),
        ))
    }

    /// Read one dataset.
    #[tool(
        name = "get_interior_dataset",
        title = "Get an interior ministry dataset",
        annotations(
            title = "Get an interior ministry dataset",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one interior-ministry dataset by slug: its metadata and its data tables, \
            returned with the column names exactly as the portal publishes them. Every dataset has \
            its own schema, so nothing is renamed or normalised. A long table is cut at \
            `limit` rows, with `next_offset` to continue. A slug the portal does not know is refused \
            rather than returned as empty."
    )]
    pub async fn get_interior_dataset(
        &self,
        Parameters(args): Parameters<DatasetArgs>,
    ) -> Result<Json<ResultEnvelope<InteriorDatasetDetail>>, ToolFailure> {
        let slug = args.slug.trim();
        // Slugs are `[a-z0-9-]` on all 210 measured rows. Anything else is a
        // caller error, and letting it through would build a URL that the
        // portal answers with its home page.
        if !crate::interieur::is_dataset_slug(slug) {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`{slug}` is not a dataset slug; they are lowercase letters, digits \
                       and hyphens"
                ),
            )
            .suggesting("Get a slug from `search_interior_datasets`."));
        }
        let limit = DATASET_ROWS.resolve_usize(args.limit);
        let offset = args.offset.unwrap_or(0) as usize;

        let (french, french_age) = self.detail(slug).await?;

        // Five of the 210 datasets say, on their own French page, that the
        // French version is not written yet — and carry neither a table nor a
        // file, while their Arabic page carries a real one: 6, 1, 1, 1 and 274
        // data rows. Measured across all 210 pages and re-derived by
        // `the_documented_interior_census_and_its_arabic_row_counts_still_hold`.
        //
        // Fetching Arabic *only* on that signal is the whole design. It is
        // detected rather than hardcoded, so a dataset the ministry translates
        // stops costing a second request the day it does; and a dataset that
        // starts publishing Arabic-only is picked up without anyone editing a
        // list. Issue #63.
        let mut parsed = french;
        // The age travels with the page that is actually returned: if the Arabic page
        // replaces the French one, its staleness is the one the answer must state.
        let mut stale_age = french_age;
        // Why the Arabic page could not be read, when it was asked for and failed (#291). A
        // failed read says nothing about what the page holds, so it must not be reported
        // as an empty one.
        let mut arabic_failure: Option<String> = None;
        if parsed.french_only_placeholder && parsed.tables.is_empty() && parsed.files.is_empty() {
            match self.detail_in(Locale::Arabic, slug).await {
                // Only if it actually carries something. An Arabic page that is
                // also empty leaves the French reading in place, so the caveat
                // below stays the accurate one.
                Ok((arabic, arabic_age))
                    if !arabic.tables.is_empty() || !arabic.files.is_empty() =>
                {
                    parsed = arabic;
                    stale_age = arabic_age;
                }
                Ok(_) => {}
                // A portal that will not serve the Arabic page is not a reason
                // to fail the call: the French metadata is real, and the caveat
                // below says the Arabic read failed and why. Nothing is cached for a
                // failed read, so a repeated call asks the portal again.
                Err(failure) => arabic_failure = Some(failure.message().to_owned()),
            }
        }
        let parsed = parsed;

        let mut clean = Sanitiser::new(Budget::default());
        let mut caveats = Vec::new();

        // The tables the caller asked for, and the window over their rows (#279). An offset
        // is refused only when it starts no page of *any* returned table, so a short table
        // beside a long one does not make the long one unreadable.
        let selected: Vec<&crate::interieur::DataTable> = parsed
            .tables
            .iter()
            .filter(|table| args.table.is_none_or(|wanted| table.index == wanted))
            .collect();
        if let (true, Some(wanted)) = (selected.is_empty(), args.table) {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "this dataset has no table with index {wanted}; it has {} table(s)",
                    parsed.tables.len()
                ),
            )
            .suggesting("Leave `table` out to read every table, or use an index from 0."));
        }
        let longest = selected.iter().map(|t| t.rows.len()).max().unwrap_or(0);
        tn_mcp_common::check_offset(offset, longest)?;
        let mut next_offset: Option<u32> = None;

        let tables: Vec<PublishedTable> = selected
            .iter()
            .map(|table| {
                if table.repeated_cells > 0 {
                    caveats.push(Caveat::UncertainHeader {
                        detail: format!(
                            "table {} uses spanning cells (rowspan or colspan): {} cells were \
                           repeated from the spanning cell into the rows and columns it covers, \
                           so those values were published once for a group, not in each row",
                            table.index, table.repeated_cells
                        ),
                    });
                }
                if !table.unresolved_rows.is_empty() {
                    let shown: Vec<String> = table
                        .unresolved_rows
                        .iter()
                        .take(10)
                        .map(|r| (r + 1).to_string())
                        .collect();
                    let more = table.unresolved_rows.len().saturating_sub(10);
                    caveats.push(Caveat::UncertainHeader {
                        detail: format!(
                            "table {} has spanning cells that could not be resolved (a span \
                           that is zero, over the limit or runs past the last row) in data \
                           rows {}{}; those rows may be short and their columns may not line \
                           up with their headers",
                            table.index,
                            shown.join(", "),
                            if more > 0 {
                                format!(" and {more} more")
                            } else {
                                String::new()
                            }
                        ),
                    });
                }
                if !table.rectangular {
                    let wrong: Vec<String> = table
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.len() != table.header.len())
                        .map(|(i, _)| (i + 1).to_string())
                        .collect();
                    let more = wrong.len().saturating_sub(10);
                    caveats.push(Caveat::UncertainHeader {
                        detail: format!(
                            "table {} has rows whose width differs from its header's \
                           ({} columns): data rows {}{}; columns in those rows may not line up \
                           with their headers",
                            table.index,
                            table.header.len(),
                            wrong
                                .iter()
                                .take(10)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", "),
                            if more > 0 {
                                format!(" and {more} more")
                            } else {
                                String::new()
                            }
                        ),
                    });
                }
                if table.header_is_uncertain {
                    caveats.push(Caveat::UncertainHeader {
                        detail: format!(
                            "table {} has a single row, so what is reported as its column \
                           names may be its data",
                            table.index
                        ),
                    });
                }
                let total = table.rows.len();
                let start = offset.min(total);
                let end = start.saturating_add(limit).min(total);
                if let Some(next) = tn_mcp_common::next_offset(offset, end - start, total) {
                    next_offset = Some(next_offset.map_or(next, |held| held.min(next)));
                    caveats.push(Caveat::Truncated {
                        returned: end - start,
                        limit,
                    });
                    caveats.push(Caveat::PartialCoverage {
                        detail: format!(
                            "table {} has {total} rows and this result holds rows {} to {end} \
                             (counting from 1); the rest is not here. Call again with `offset` \
                             {end} (and `table` {}) to continue",
                            table.index,
                            start + 1,
                            table.index
                        ),
                    });
                }
                PublishedTable {
                    index: table.index,
                    columns: table.header.iter().map(|c| clean.text(c)).collect(),
                    rows_total: total,
                    rows: table
                        .rows
                        .get(start..end)
                        .unwrap_or_default()
                        .iter()
                        .map(|row| row.iter().map(|c| clean.text(c)).collect())
                        .collect(),
                }
            })
            .collect();

        let detail = InteriorDatasetDetail {
            slug: parsed.slug.clone(),
            title: clean.text(&parsed.title),
            metadata: parsed
                .fields
                .iter()
                .map(|(label, value)| MetadataField {
                    label: clean.text(label),
                    value: clean.text(value),
                })
                .collect(),
            tables,
            next_offset,
            published_totals: parsed
                .totals
                .iter()
                .map(|row| row.iter().map(|c| clean.text(c)).collect())
                .collect(),
            files: parsed
                .files
                .iter()
                .map(|f| PublishedFile {
                    // Not cleaned: a truncated URL is a broken link rather than
                    // safer text, and it has already been resolved against the
                    // allowlisted host.
                    url: f.url.clone(),
                    format: f.extension.clone(),
                })
                .collect(),
            source_page: format!("https://{HOST}/{}/catalog/{slug}", parsed.locale.path()),
        };

        if detail.tables.is_empty() && detail.files.is_empty() {
            // "The portal holds only its metadata" is true of eight of these
            // pages and **false of five**. Those five say so themselves, in
            // French, on the page: *"La version française n'est pas encore
            // disponible. Veuillez consulter la version arabe."* Their tables
            // exist — 6, 1, 1, 1 and 274 data rows — under `/ar/catalog/`.
            //
            // Measured across all 210 detail pages, 2026-08-17: 25 carry that
            // sentence, 20 of them still offer a file in French, and the
            // remaining 5 were being reported as data the ministry does not
            // publish. Telling a model that is the failure this crate exists to
            // avoid, so the two cases are now distinguished.
            caveats.push(
                if let (true, Some(failure)) =
                    (parsed.french_only_placeholder, arabic_failure.as_deref())
                {
                    Caveat::PartialCoverage {
                        detail: format!(
                            "the portal's French page for this dataset is a placeholder, and its \
                       Arabic page at https://{HOST}/ar/catalog/{slug} could not be read \
                       ({failure}). The Arabic page may hold the data, so this is not evidence \
                       that none exists; call again to retry."
                        ),
                    }
                } else if parsed.french_only_placeholder {
                    Caveat::PartialCoverage {
                        detail: format!(
                            "the portal's French page for this dataset is a placeholder, and its \
                       Arabic page at https://{HOST}/ar/catalog/{slug} carries nothing either. \
                       Both were read."
                        ),
                    }
                } else {
                    Caveat::PartialCoverage {
                        detail: "this dataset's page publishes neither a table nor a file; the \
                       portal holds only its metadata"
                            .to_owned(),
                    }
                },
            );
        }
        // Read in Arabic because the French page said it was not written yet.
        // The column names below are the portal's own and are therefore Arabic;
        // saying so is not optional, because a caller that has only ever seen
        // French columns from this server would otherwise meet `الولاية` with
        // no explanation.
        if parsed.locale == Locale::Arabic {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "this dataset's French page is a placeholder saying the French version is \
                     not yet available, so it was read from the portal's **Arabic** page \
                     instead. The column names and cell values below are Arabic, exactly as \
                     published — nothing here is translated. Five of the portal's 210 datasets \
                     are in this state, measured 2026-08-17. Source: https://{HOST}/ar/catalog/{slug}"
                ),
            });
        }
        caveats.extend(crate::environnement_server::text_caveats(&clean));

        Ok(Json(
            ResultEnvelope::from_cache(
                detail,
                "interieur",
                format!("https://{HOST}/{}/catalog/{slug}", parsed.locale.path()),
                SystemClock.now_unix(),
                stale_age,
            )
            .with_caveats(caveats),
        ))
    }
}

/// Accent- and case-folded, for matching French text a caller will not type
/// exactly.
use tn_mcp_common::fold;

/// Does this text contain Arabic script?
fn is_arabic(value: &str) -> bool {
    value.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c))
}

/// Map a crawl failure onto the tool taxonomy.
///
/// The classification lives in [`crate::mcp`], shared with the environment
/// server; only the suggestion naming *this* server's search tool is here.
fn to_failure(error: CrawlError) -> ToolFailure {
    crate::mcp::to_failure(&error, "Check the slug with `search_interior_datasets`.")
}

/// The headline caveat, from the four states the two delegation datasets can be
/// in.
///
/// # Why this is a function
///
/// It has to tell four states apart and a single sentence was covering three of
/// them, two of them wrongly:
///
/// - **Both answered and differ** — the recorded case, and the only one the
///   word *disagree* belongs in.
/// - **Both answered and agree.** That is the ministry fixing the thing this
///   tool exists to report, and the old text greeted it with *"the two
///   delegation datasets disagree … differing in 0 of the 24 governorates"* —
///   contradicting itself in one sentence, on the day the good news arrived.
/// - **One answered**, so nothing was compared.
/// - **Neither answered**, where the old text still asserted that one had, and
///   called *unchecked* figures that do not exist.
///
/// Pulled out of the tool because the tool needs a portal and this needs four
/// arguments, which is the difference between a case nobody tests and four
/// cases that are.
fn delegation_caveat(
    listed_total: Option<u32>,
    counted_total: Option<u32>,
    disagreements: usize,
    unavailable: &[String],
) -> String {
    match (listed_total, counted_total) {
        (Some(listed), Some(counted)) if disagreements > 0 => format!(
            "the portal's two delegation datasets disagree: `{}` sums to {listed} and `{}` \
             sums to {counted}, differing in {disagreements} of the 24 governorates. Neither \
             is corrected here. A third dataset, \
             `secteurs-territoriaux-par-gouvernorat-et-delegation`, has one row per delegation \
             and has 274 of them — but only on the portal's Arabic page, which this server \
             does not read.",
            crate::divisions::DELEGATIONS_LISTED,
            crate::divisions::DELEGATIONS_COUNTED,
        ),
        (Some(listed), Some(counted)) => format!(
            "the portal's two delegation datasets now **agree**, at {listed} and {counted}, in \
             every one of the 24 governorates. They differed by ten when this tool was built, \
             which is why it returns both figures separately — that shape is now carrying no \
             weight, and is worth revisiting rather than reading as evidence of care."
        ),
        (None, None) => format!(
            "**neither** of the portal's two delegation datasets answered, so this result \
             carries no delegation figures at all: `delegations_listed_total` and \
             `delegations_counted_total` are absent rather than zero, and every governorate \
             below is missing both. `disagreements` is empty because nothing was compared. \
             What did not answer: {}.",
            unavailable.join("; ")
        ),
        _ => format!(
            "only one of the portal's two delegation datasets answered, so the delegation \
             figures here are unchecked. The two normally disagree — 264 against 274 — and \
             `disagreements` is empty because nothing was compared, not because they agree. \
             See `sources_unavailable`: {}.",
            unavailable.join("; ")
        ),
    }
}

/// One governorate of the hierarchy as the tool returns it, with the gazetteer's codes (#224).
///
/// The codes come from the shared gazetteer by the name the join chose, so a spelling the
/// portal gets wrong (`Tatouine`) still carries Tataouine's codes. A name the gazetteer does
/// not know carries `null` codes rather than a guess.
pub(crate) fn governorate_row(
    row: &crate::divisions::Governorate,
    with_names: bool,
    clean: &mut Sanitiser,
) -> GovernorateRow {
    let coded = tn_mcp_common::governorate(&row.name);
    GovernorateRow {
        name: clean.text(&row.name),
        ins_code: coded.map(|g| g.ins_code.to_owned()),
        iso_code: coded.map(|g| g.iso_code.to_owned()),
        also_spelled: row.also_spelled.iter().map(|s| clean.text(s)).collect(),
        delegation_names: if with_names {
            row.delegation_names.iter().map(|s| clean.text(s)).collect()
        } else {
            Vec::new()
        },
        delegations_listed: row.delegations_listed,
        delegations_counted: row.delegations_counted,
        imadas: row.imadas,
        capital: row.capital.as_ref().map(|c| clean.text(&c.name)),
        latitude: row.capital.as_ref().map(|c| c.latitude),
        longitude: row.capital.as_ref().map(|c| c.longitude),
    }
}

/// The fields of the administrative-division answer that are not a single dataset's own
/// values (#184): each governorate row is merged from the datasets that publish the hierarchy.
pub(crate) const DIVISION_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] =
    &[("governorates[]", tn_mcp_common::FieldClass::Merged)];

/// The derived fields the Interior tools declare, per tool, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    DIVISION_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("get_administrative_divisions", *path, *class))
        .collect()
}

/// The terms of the administrative-division join: the register id of each dataset that
/// contributed, deduplicated, and the derived flag.
///
/// Every contributing dataset is the Interior site's, and the register holds one entry for
/// that site, so the list is that one id however many datasets were read. The join is this
/// product's own work, so the result is marked derived (ADR-0001). The ids are references;
/// nothing here combines the datasets' terms into a rule (#179).
fn division_terms(read: &[&str]) -> tn_mcp_common::terms::SourceTerms {
    tn_mcp_common::terms::SourceTerms::for_portal(PORTAL)
        .with_contributing(read.iter().map(|_| PORTAL))
        .derived()
}

/// Reduce four fetch outcomes to what [`crate::divisions::assemble`] can read,
/// and what the caller is told did not answer.
///
/// # Why this is a function
///
/// It is the only part of the degraded path that can be exercised without a
/// portal. The fetches themselves need one, and no test can make exactly one of
/// four live datasets fail on demand — so the branch that decides *"three
/// answered, name the fourth"* would otherwise ship with nothing checking it,
/// which is the shape of defect this repository keeps finding in itself.
///
/// The failure text is sanitised: a [`CrawlError::ShapeChanged`] carries the
/// portal's own header cells in its selector, and this string goes to a model.
fn division_sources<'a>(
    listed: &'a Result<crate::interieur::DatasetDetail, ToolFailure>,
    counted: &'a Result<crate::interieur::DatasetDetail, ToolFailure>,
    imadas: &'a Result<crate::interieur::DatasetDetail, ToolFailure>,
    capitals: &'a Result<crate::interieur::DatasetDetail, ToolFailure>,
    clean: &mut Sanitiser,
) -> (crate::divisions::Sources<'a>, Vec<String>) {
    let mut unavailable: Vec<String> = Vec::new();
    let mut keep =
        |slug: &'static str, outcome: &'a Result<crate::interieur::DatasetDetail, ToolFailure>| {
            match outcome {
                Ok(detail) => Some(detail),
                Err(failure) => {
                    unavailable.push(format!("`{slug}` ({})", clean.text(failure.message())));
                    None
                }
            }
        };

    // Named bindings rather than a struct literal, so the order of
    // `unavailable` is stated here in SOURCES order instead of resting on
    // field-initialiser evaluation order.
    let listed = keep(crate::divisions::DELEGATIONS_LISTED, listed);
    let counted = keep(crate::divisions::DELEGATIONS_COUNTED, counted);
    let imadas = keep(crate::divisions::IMADAS_COUNTED, imadas);
    let capitals = keep(crate::divisions::CAPITALS, capitals);

    (
        crate::divisions::Sources {
            listed,
            counted,
            imadas,
            capitals,
        },
        unavailable,
    )
}

/// Distinct values of one field across the catalogue, sorted.
fn distinct(
    rows: &[DatasetSummary],
    of: fn(&DatasetSummary) -> Option<&String>,
    clean: &mut Sanitiser,
) -> Vec<String> {
    // Deduplicated **after** cleaning: two values differing only in a stripped control
    // character are one value to a caller, and leaving the duplicate in would offer a
    // filter option that matches nothing.
    let mut values: Vec<String> = rows.iter().filter_map(of).map(|v| clean.text(v)).collect();
    values.sort_unstable();
    values.dedup();
    values
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for InterieurMcpServer {
    /// Defined by hand so a client is served the same schemas the conformance
    /// suite checks, with cache hints that say the list never changes.
    ///
    /// `#[tool_handler]` would generate `self.tool_router.list_all()` — the raw
    /// `schemars` output, with the `$ref` and `oneOf` that several clients
    /// cannot read, and no `ttlMs` or `cacheScope`. This serves
    /// `tool_router_surface` — that output through `tn_mcp_common::advertised`,
    /// the list the conformance suite certifies — with the cache hints
    /// `tn_mcp_common::tool_list` adds, which is what stops the suite certifying
    /// one surface while clients receive another.
    async fn list_tools(
        &self,
        request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        // One page and no cursor issued, so any cursor is invalid (#529).
        rmcp::handler::server::common::reject_cursor(request.as_ref())?;
        // The very list the conformance suite certifies, not a second
        // expression that happens to agree with it today.
        Ok(tn_mcp_common::named(
            tn_mcp_common::tool_list(self.tool_router_surface()),
            context.protocol_version().as_ref(),
            || self.get_info(),
        ))
    }

    /// The same treatment for a single tool, which some clients fetch instead
    /// of listing.
    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        self.advertised_tools()
            .iter()
            .find(|tool| tool.name == name)
            .cloned()
    }

    /// `server/discover`, with the same cache hints as `tools/list`.
    ///
    /// The SDK's default answers with `ttlMs: 0` and `cacheScope: private`,
    /// which makes every modern client discover again on every connection,
    /// for a result that cannot change while this process runs (MCP-20).
    async fn discover(
        &self,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::DiscoverResult, rmcp::ErrorData> {
        Ok(tn_mcp_common::discovery(
            self.supported_protocol_versions(),
            self.get_info(),
        ))
    }

    /// `subscriptions/listen` is acknowledged with the empty filter, whatever was asked for:
    /// these servers announce no change, since no list changes while one runs and no
    /// resource can be subscribed to (ADR-0020).
    fn accepted_subscription_filter(
        &self,
        _requested: &rmcp::model::SubscriptionFilter,
    ) -> Option<rmcp::model::SubscriptionFilter> {
        Some(rmcp::model::SubscriptionFilter::default())
    }

    /// Nothing will ever be sent, so the subscription is ended at once: the client is told
    /// with `notifications/cancelled`, and returning makes the SDK send the final result,
    /// which tells it not to reconnect (ADR-0020, #541).
    async fn listen(
        &self,
        context: rmcp::service::SubscriptionContext,
    ) -> Result<(), rmcp::ErrorData> {
        tn_mcp_common::announce_end(&context).await;
        Ok(())
    }

    fn get_info(&self) -> ServerConfig {
        ServerIdentity::new("tn-interieur-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia interior ministry open data")
            .with_description("Read-only access to the Tunisian Ministry of the Interior's open data: road safety, administrative divisions, municipal statistics.")
            .with_instructions(INSTRUCTIONS)
            .into_server_info()
    }

    /// Defined by hand so the call is timed, counted and correlated; see
    /// [`tn_mcp_common::dispatch`]. `#[tool_handler]` skips generating this
    /// when the impl already has it.
    ///
    /// **This was missing, and shipped missing in v0.4.0.** Without it
    /// `#[tool_handler]` generated the default, so no call from this server
    /// reached `dispatch`: no metrics, no `call_id` span, and — the one that
    /// matters to a caller — **no [`tn_mcp_security::Budget`] on the response**.
    /// The server still held an `Arc<Metrics>` and `tn-interieur-mcp`'s `main`
    /// still called `log_snapshot()` on it, printing a counter set that was
    /// always empty.
    ///
    /// The cause was mechanical: this file was written by copying the
    /// environnement server, and the copy stopped one method short. That is
    /// exactly the failure `tn_mcp_common::instrument`'s module docs predict —
    /// "a budget applied per tool is a budget a twenty-fourth tool will not
    /// have" — and the reason the three non-CKAN binaries should share a
    /// runtime rather than each carry their own copy of it.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let revision = context.protocol_version();
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        let answered =
            tn_mcp_common::dispatch("tn-interieur-mcp", &self.metrics, &self.tool_router, call)
                .await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #224: a governorate row carries the gazetteer's two codes, the typo `Tatouine` carries
    /// Tataouine's, and a name the gazetteer does not know carries none.
    #[test]
    fn a_governorate_row_carries_the_institute_and_iso_codes() {
        let row = |name: &str| crate::divisions::Governorate {
            name: name.to_owned(),
            also_spelled: Vec::new(),
            delegation_names: Vec::new(),
            delegations_listed: None,
            delegations_counted: None,
            imadas: None,
            capital: None,
        };
        let mut clean = Sanitiser::new(Budget::default());
        let codes = |name: &str, clean: &mut Sanitiser| {
            let r = governorate_row(&row(name), false, clean);
            (r.ins_code, r.iso_code)
        };
        let pair = |a: &str, b: &str| (Some(a.to_owned()), Some(b.to_owned()));
        assert_eq!(codes("Sfax", &mut clean), pair("34", "TN-61"));
        assert_eq!(codes("Tunis", &mut clean), pair("11", "TN-11"));
        assert_eq!(codes("Tatouine", &mut clean), pair("53", "TN-83"));
        assert_eq!(codes("ElKef", &mut clean), pair("23", "TN-33"));
        assert_eq!(codes("Atlantis", &mut clean), (None, None));
        let json = serde_json::to_value(governorate_row(&row("Sfax"), false, &mut clean))
            .expect("serialises");
        assert_eq!(json.get("ins_code"), Some(&serde_json::json!("34")));
        assert_eq!(json.get("iso_code"), Some(&serde_json::json!("TN-61")));
    }

    /// #179: the join of the four datasets lists the register id of every contributing
    /// dataset and is marked derived. All four are the Interior site's, so the id is one.
    #[test]
    fn the_administrative_division_join_lists_its_terms_and_is_derived() {
        let terms = division_terms(&crate::divisions::SOURCES);
        assert_eq!(crate::divisions::SOURCES.len(), 4);
        assert_eq!(terms.terms_refs, ["interieur"]);
        assert_eq!(terms.terms_ref.as_deref(), Some("interieur"));
        assert!(terms.derived);
        for slug in crate::divisions::SOURCES {
            assert!(
                tn_mcp_common::terms::register().entry(PORTAL).is_some(),
                "the register has no entry for the site that publishes `{slug}`"
            );
        }
        // A plain read of one dataset is not derived.
        assert!(!tn_mcp_common::terms::SourceTerms::for_portal(PORTAL).derived);
        let json = serde_json::to_value(&terms).expect("serialises");
        assert_eq!(json.get("derived"), Some(&serde_json::json!(true)));
        assert_eq!(
            json.get("terms_refs"),
            Some(&serde_json::json!(["interieur"]))
        );
    }

    /// #184: the join declares each governorate row as merged, and the inventory names the
    /// tool that returns it.
    #[test]
    fn the_administrative_division_join_declares_its_merged_rows() {
        let envelope =
            ResultEnvelope::for_portal(0_u8, PORTAL, "https://example.invalid/".to_owned(), 0)
                .with_field_classes(DIVISION_FIELD_CLASSES);
        let json = serde_json::to_value(&envelope).expect("serialises");
        assert_eq!(
            json.get("field_classes"),
            Some(&serde_json::json!([{"path": "governorates[]", "class": "merged"}]))
        );
        assert_eq!(
            derived_field_inventory(),
            [(
                "get_administrative_divisions",
                "governorates[]",
                tn_mcp_common::FieldClass::Merged
            )]
        );
    }

    #[tokio::test]
    async fn every_cache_and_the_client_report_to_this_servers_counters() {
        // CODE-09. The counters the shutdown snapshot and `/readyz` publish were never
        // fed: each cache and client here must report into this server's own.
        let server = InterieurMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("counted").unwrap();
        server.index.record_incomplete(&key, "a test");
        server.pages.record_incomplete(&key, "a test");
        server
            .client
            .portal_client()
            .observer()
            .expect("the client reports to someone")
            .retrying(
                "opendata.interieur.gov.tn",
                1,
                &tn_http::HttpError::UpstreamServerError {
                    host: "opendata.interieur.gov.tn".to_owned(),
                    status: 503,
                    attempts: 1,
                },
            );

        let counted = server.metrics.snapshot();
        assert_eq!(counted.cache_incomplete_refreshes, 2);
        assert_eq!(counted.upstream_retries, 1);
    }

    #[tokio::test]
    async fn the_page_cache_is_bounded_in_bytes() {
        // CODE-15. Keyed on a dataset's slug; a cache without a budget weighs nothing.
        let server = InterieurMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("weighed").unwrap();
        let page = COUNTED_PAGE.to_owned();
        let weight = page.capacity();
        server.pages.insert_complete(&key, page).await.unwrap();
        assert_eq!(server.pages.held_bytes().await, weight);
    }

    const COUNTED_PAGE: &str =
        include_str!("../fixtures/interieur-delegations-counted-2026-08-17.html");
    const IMADAS_PAGE: &str = include_str!("../fixtures/interieur-imadas-counted-2026-08-17.html");
    const CAPITALS_PAGE: &str = include_str!("../fixtures/interieur-capitals-2026-08-17.html");

    /// A dataset that did not answer is named, and the other three still join.
    ///
    /// The seam this covers is the one no live test can reach: nothing can make
    /// exactly one of four published datasets fail on demand. Before #64 the
    /// tool `?`'d on each fetch in turn, so this case returned `NotFound` — for
    /// a portal still serving three quarters of the hierarchy.
    #[test]
    fn a_dataset_that_did_not_answer_is_named_and_the_other_three_still_join() {
        let base = InterieurClient::base().expect("the host is a URL");
        let page = |html: &str, slug: &'static str| {
            Ok(parse_detail_in(html, slug, &base, Locale::French).expect(slug))
        };

        let listed = Err(ToolFailure::not_found(
            "the portal answered its home page for this slug",
        ));
        let counted = page(COUNTED_PAGE, crate::divisions::DELEGATIONS_COUNTED);
        let imadas = page(IMADAS_PAGE, crate::divisions::IMADAS_COUNTED);
        let capitals = page(CAPITALS_PAGE, crate::divisions::CAPITALS);

        let mut clean = Sanitiser::new(Budget::default());
        let (sources, unavailable) =
            division_sources(&listed, &counted, &imadas, &capitals, &mut clean);

        assert_eq!(unavailable.len(), 1, "{unavailable:?}");
        let named = unavailable.first().expect("one entry");
        assert!(
            named.contains(crate::divisions::DELEGATIONS_LISTED),
            "the caller must learn which dataset is missing: {named}"
        );
        assert!(
            named.contains("home page"),
            "and why, so a retry is an informed decision: {named}"
        );

        let divisions = crate::divisions::assemble(sources).expect("three sources still assemble");
        assert_eq!(divisions.governorates.len(), crate::divisions::GOVERNORATES);
        assert_eq!(
            divisions.totals.delegations_listed, None,
            "the absent dataset's total must be absent, not zero"
        );
        assert_eq!(divisions.totals.delegations_counted, Some(274));
        // Correlated with the `None` above — both follow from the same joined
        // count — but `read` and `totals` are built at different sites, so
        // asserting both catches either construction regressing alone.
        assert!(
            !divisions
                .read
                .contains(&crate::divisions::DELEGATIONS_LISTED)
        );
    }

    /// The headline caveat says what happened, in all four states.
    ///
    /// Two of these were wrong: agreement was announced as *"disagree …
    /// differing in 0"*, and a total delegation outage was announced as *"only
    /// one answered"*. Both are sentences a model would repeat.
    #[test]
    fn the_delegation_caveat_never_describes_a_state_that_did_not_happen() {
        let missing = vec!["`nombre-de-delegations-par-gouvernorat` (404)".to_owned()];

        let differ = delegation_caveat(Some(264), Some(274), 8, &[]);
        assert!(differ.contains("disagree"), "{differ}");
        assert!(differ.contains("differing in 8"), "{differ}");

        // The good news. This is the ministry fixing the disagreement the tool
        // was shaped around, and it must not be reported as the disagreement.
        let agree = delegation_caveat(Some(264), Some(264), 0, &[]);
        assert!(
            !agree.contains("disagree"),
            "agreement announced as disagreement: {agree}"
        );
        assert!(agree.contains("agree"), "{agree}");
        assert!(
            agree.contains("revisiting"),
            "if they agree, the two-figure shape is carrying nothing and the caveat should \
             say so: {agree}"
        );

        let neither = delegation_caveat(None, None, 0, &missing);
        assert!(
            !neither.contains("only one"),
            "neither dataset answered, and this claims one did: {neither}"
        );
        assert!(neither.contains("neither"), "{neither}");
        assert!(
            neither.contains("absent rather than zero"),
            "the caller has to be told the figures are missing, not zero: {neither}"
        );

        let one = delegation_caveat(Some(264), None, 0, &missing);
        assert!(one.contains("only one"), "{one}");
        assert!(
            one.contains("not because they agree"),
            "an empty `disagreements` means *not compared* here: {one}"
        );
    }

    /// A total outage is retryable and says so; drift is not.
    ///
    /// The first version routed both through `crate::mcp::to_failure`, whose
    /// second argument is attached **only** on the `SoftNotFound` arm — so the
    /// whole message naming which datasets failed was formatted and discarded,
    /// and a site that was merely down reached the caller as
    /// `UpstreamRejected`, not retryable, described as a page that had been
    /// redesigned. A model told that does not retry.
    #[test]
    fn a_portal_outage_is_not_reported_as_a_redesigned_page() {
        let nothing_answered = CrawlError::ShapeChanged {
            describing: "at least one of the four administrative-division datasets",
            selector: crate::divisions::SOURCES.join(", "),
            found: 0,
            expected: 1,
        };

        // What `to_failure` does with it — the trap, asserted so the next
        // person to reach for it here sees why it is not used.
        let through_the_mapper = crate::mcp::to_failure(&nothing_answered, "SHOULD NOT APPEAR");
        assert!(
            !format!("{through_the_mapper:?}").contains("SHOULD NOT APPEAR"),
            "`to_failure` now carries its suggestion on a ShapeChanged; the branch in \
             `get_administrative_divisions` was written because it did not, and can be \
             simplified"
        );
        assert!(!through_the_mapper.kind().is_retryable());

        // What the tool actually builds when every fetch failed.
        let outage = ToolFailure::new(
            ToolErrorKind::PortalUnavailable,
            "none of the four datasets this tool joins could be read: a; b; c; d".to_owned(),
        )
        .suggesting("retry shortly");
        assert!(
            outage.kind().is_retryable(),
            "a ministry site that is down is worth retrying, and the caller decides that from \
             the kind"
        );
    }

    #[test]
    fn the_tool_catalog_is_sorted_with_output_schemas() {
        let server = InterieurMcpServer::new().expect("server builds");
        let tools = server.tool_router_surface();
        assert_eq!(
            tools.len(),
            5,
            "the three this portal was measured for, plus the generic `search`/`fetch` \
             a deep-research client requires"
        );
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert!(
            names.is_sorted(),
            "the SDK sorts the catalogue; got {names:?}"
        );
        for tool in &tools {
            assert!(
                tool.output_schema.is_some(),
                "{} has no output schema",
                tool.name
            );
        }
    }

    #[test]
    fn the_instructions_say_this_is_an_archive_rather_than_a_feed() {
        // The single most misleading thing this server could do is present a
        // 2013 road-safety figure as current. 187 of the 210 datasets were
        // published between 2013 and 2015.
        assert!(INSTRUCTIONS.contains("2013"), "{INSTRUCTIONS}");
        assert!(INSTRUCTIONS.contains("archive"));
    }

    #[test]
    fn the_instructions_warn_about_the_soft_404() {
        // A caller who does not know this will read a wrong slug's result as an
        // empty dataset rather than a mistake.
        assert!(INSTRUCTIONS.contains("200"), "{INSTRUCTIONS}");
    }

    #[test]
    fn search_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<SearchArgs>("limit")
            .expect("`limit` is an argument of `SearchArgs`");
        assert!(
            SEARCH_ROWS.is_stated_by(&stated),
            "search_interior_datasets says `{stated}`, but returns {} unasked and {} at most",
            SEARCH_ROWS.default_size(),
            SEARCH_ROWS.max_size()
        );
    }

    /// Which index a query is matched against: Arabic script goes to the Arabic listing.
    #[test]
    fn an_arabic_query_is_recognised_by_its_script() {
        assert!(is_arabic("وثائق"));
        assert!(!is_arabic("Documents"));
        assert!(!is_arabic("Ministère de l'Intérieur"));
    }

    #[test]
    fn accents_do_not_have_to_be_typed() {
        assert_eq!(fold("Ministère"), fold("ministere"));
        assert_eq!(fold("Sécurité"), fold("SECURITE"));
    }

    #[tokio::test]
    async fn a_slug_that_is_not_a_slug_is_refused_before_a_request_is_made() {
        let server = InterieurMcpServer::new().expect("server builds");
        for bad in ["", "Not A Slug", "../etc/passwd", "slug%3Fformat%3Dxml"] {
            let outcome = server
                .get_interior_dataset(Parameters(DatasetArgs {
                    slug: bad.to_owned(),
                    ..Default::default()
                }))
                .await;
            let Err(failure) = outcome else {
                panic!("`{bad}` should be refused before any request is made");
            };
            assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "`{bad}`");
        }
    }

    /// Every prose "210" must be `EXPECTED_DATASETS`, or the day it moves they diverge.
    ///
    /// The tool description and `INSTRUCTIONS` both state the catalogue size as a literal
    /// in a static string, and **nothing bound either to the constant** — so a portal that
    /// grew would leave two sentences telling a model a number the code no longer used.
    /// The crawl now follows the portal's stated total rather than a frozen page count, so
    /// the code will move first and these are what would be left behind.
    ///
    /// A string cannot interpolate a constant in an attribute, so this is the binding: the
    /// number has to appear, and it has to be this one.
    #[test]
    fn the_catalogue_size_in_prose_is_the_one_the_code_uses() {
        let stated = EXPECTED_DATASETS.to_string();
        let server = InterieurMcpServer::new().expect("the server builds");
        let surface = server.tool_router_surface();
        let described = surface
            .iter()
            .find(|t| t.name == "search_interior_datasets")
            .and_then(|t| t.description.clone())
            .expect("search_interior_datasets is served");

        // The total and the date of its last passing count, as one phrase: the date is
        // part of the claim.
        let counted = crate::interieur::EXPECTED_DATASETS_COUNTED;
        let phrase = format!("{stated} when counted on {counted}");
        let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            squeeze(&described).contains(&phrase),
            "the tool description no longer states `{phrase}`, which is what the crawl \
             expects and when it was last counted: {described}"
        );
        assert!(
            squeeze(INSTRUCTIONS).contains(&phrase),
            "INSTRUCTIONS no longer states `{phrase}`"
        );
        // And the number is not some other figure that happens to match: the two prose
        // strings and the constant have to be the same thing, which is what fails when
        // `EXPECTED_DATASETS` is changed and the strings are not.
        assert_ne!(stated, "0");
    }

    /// The instructions' "newest dataset of any kind dated from 2022" is bound to the
    /// recorded listing page (#264): the newest coverage end year among its rows is the year
    /// the sentence quotes. The fixture is one page of the listing, recorded on 2026-08-15,
    /// so this binds the claim to a measurement; it cannot prove no other page is newer.
    #[test]
    fn the_newest_dataset_year_in_the_instructions_is_the_recorded_listings() {
        let rows = parse_listing(include_str!(
            "../fixtures/interieur-listing-2026-08-15.html"
        ))
        .expect("the recorded listing parses");
        let newest = rows
            .iter()
            .filter_map(|r| r.temporal_coverage.as_deref())
            .filter_map(|c| c.rsplit('-').next())
            .filter_map(|end| end.split('/').next())
            .filter_map(|year| year.parse::<u32>().ok())
            .max()
            .expect("the recorded listing carries coverage dates");
        let squeezed = INSTRUCTIONS
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            squeezed.contains(&format!(
                "on 2026-08-17 the newest dataset of any kind dated from {newest}"
            )),
            "the instructions do not quote {newest} as the newest year: {squeezed}"
        );
    }
}
