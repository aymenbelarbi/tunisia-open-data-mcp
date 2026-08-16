//! The interior-ministry MCP server: two tools, both of them measured.
//!
//! # Why only two
//!
//! MCP-06 § 5 prescribes domain tools — road safety, administrative divisions.
//! Neither is built, and the reason is in the data rather than in the effort:
//! the road-safety subset is 39 datasets whose coverage ends in 2013 for
//! thirteen of them, and the administrative-division subset is two datasets.
//! A tool called `get_road_safety_statistics` would promise a national, current
//! lookup over a decade-old fragment. That is the mistake this project already
//! recorded under `listagriculturalcooperatives`, and the accounting for both
//! prescribed names lives in `COMPATIBILITY.md`.
//!
//! What the data does support is what a caller actually needs: find a dataset,
//! then read it.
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
use rmcp::model::ServerInfo;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Cache, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{Caveat, ResultEnvelope, ServerIdentity, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::error::CrawlError;
use crate::interieur::{
    DatasetSummary, EXPECTED_DATASETS, HOST, InterieurClient, LISTING_PAGE, LISTING_PAGES,
    parse_detail, parse_listing, stated_total,
};

const INSTRUCTIONS: &str = "\
Tunisia's Ministry of the Interior publishes 210 datasets at opendata.interieur.gov.tn: \
road safety, administrative divisions, municipal and regional statistics, and the \
ministry's own access-to-information reports.

Four things to know before you rely on it:

1. This is an archive more than a live feed. Most of the catalogue was published between \
2013 and 2015, and the newest dataset of any kind dates from 2022. Quote the coverage \
dates this server returns rather than implying the figures are current.
2. Every dataset carries its own table with its own column names. Nothing is normalised \
across datasets, so read the column names each one returns instead of assuming a shape.
3. The site has no API. Everything here is parsed from its HTML, and a page that changes \
shape is reported as an error rather than as an empty result.
4. A slug this portal does not know is answered with HTTP 200 and its home page rather \
than a 404. That is detected and refused, so a wrong slug is an error you can see rather \
than an empty dataset you cannot.";

/// The result window for a catalogue search.
///
/// 200 rather than 210: the ceiling is a window into the catalogue, not a way
/// to fetch all of it in one call. The whole index with every field serialises
/// to ~98 KB, under a tenth of the response budget, so the cap is about giving
/// a caller a reason to filter rather than about bytes.
const SEARCH_ROWS: Window = Window::new(25, 200);

/// Arguments to `search_interior_datasets`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Text to match against titles, case- and accent-insensitively.
    ///
    /// French only. The catalogue's French listing carries French labels
    /// throughout, so an Arabic query matches nothing — this is rejected with
    /// an explanation rather than answered with an empty list.
    #[serde(default)]
    pub query: Option<String>,
    /// Dataset type, e.g. `Documents`. Substring, case-insensitive.
    #[serde(default)]
    pub dataset_type: Option<String>,
    /// Category, e.g. `Le Ministère`. Substring, case-insensitive.
    #[serde(default)]
    pub category: Option<String>,
    /// Producing directorate. Substring, case-insensitive.
    #[serde(default)]
    pub producer: Option<String>,
    /// How many datasets to return, 1–200. Defaults to 25.
    #[serde(default)]
    pub limit: Option<u32>,
    /// Datasets to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Arguments to `get_interior_dataset`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct DatasetArgs {
    /// The dataset's slug, from `search_interior_datasets`.
    pub slug: String,
}

/// One dataset in a search result.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct InteriorDataset {
    /// Pass this to `get_interior_dataset`.
    pub slug: String,
    /// Title as published.
    pub title: String,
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
    /// Datasets in the whole catalogue, as the portal states it.
    pub total_in_catalogue: usize,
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

/// The one argument `search` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepSearchArgs {
    /// What to look for.
    pub query: String,
}

/// The one argument `fetch` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepFetchArgs {
    /// An `id` from a `search` result, copied exactly.
    pub id: String,
}

/// The interior-ministry MCP server.
#[derive(Clone)]
pub struct InterieurMcpServer {
    client: Arc<InterieurClient>,
    index: Arc<Cache<Vec<DatasetSummary>>>,
    pages: Arc<Cache<String>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
}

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
        Ok(Self {
            client: Arc::new(InterieurClient::new()?),
            index: Arc::new(Cache::in_memory(presets::crawl_index())),
            pages: Arc::new(Cache::in_memory(presets::parsed_files())),
            metrics: Arc::new(tn_observability::Metrics::new()),
            tool_router: Self::tool_router(),
        })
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
        // Through `portable`, so this and the wire cannot disagree. The
        // conformance suite reads *this*; a client reads `list_tools`. Flatten
        // in only one of them and the guard certifies a surface nobody is
        // served — which is the shape of defect this repository keeps finding.
        self.tool_router
            .list_all()
            .into_iter()
            .map(tn_mcp_common::portable)
            .collect()
    }

    // ----------------------------------------- the deep-research two-tool door

    /// Search the crawled catalogue.
    #[tool(
        name = "search",
        description = "Search the Tunisian interior ministry's open-data catalogue by free text over \
            dataset titles, categories and producers. Returns documents with ids that `fetch` reads. \
            Generic entry point, for clients that can only call `search` and `fetch`. Prefer \
            `search_interior_datasets`, which filters and returns more."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<DeepSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let needle = tn_mcp_common::fold(&args.query);
        let rows = self.catalogue().await?;
        let mut clean = Sanitiser::new(Budget::preview());

        let results = rows
            .iter()
            .filter(|row| {
                needle.is_empty()
                    || tn_mcp_common::fold(&row.title).contains(&needle)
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
                    url: None,
                })
            })
            .collect();

        Ok(Json(tn_mcp_common::SearchHits { results }))
    }

    /// Read one dataset named by a `search` id.
    #[tool(
        name = "fetch",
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

        // Through the existing tool rather than around it. `get_interior_dataset`
        // runs `parse_detail`, and `parse_detail` runs `is_soft_404` — which is
        // the only thing standing between a wrong slug and the ministry's home
        // page returned as a document, because this portal answers HTTP 200 for
        // an address it does not know. Rendering from the cached raw HTML would
        // skip exactly that check.
        let detail = self
            .get_interior_dataset(Parameters(DatasetArgs {
                slug: id.key().to_owned(),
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

        Ok(Json(tn_mcp_common::FetchedDocument {
            id: id.to_string(),
            title: detail.data.title.clone(),
            text,
            url: Some(detail.data.source_page.clone()),
            metadata: Some(tn_mcp_common::DocumentMetadata::new(
                PORTAL,
                tn_cache::Clock::now_unix(&tn_cache::SystemClock),
                &detail.caveats,
            )),
        }))
    }

    /// Crawl every listing page once, and keep it.
    async fn catalogue(&self) -> Result<Vec<DatasetSummary>, ToolFailure> {
        let key = tn_mcp_common::cache_key("interieur-index")?;
        let client = Arc::clone(&self.client);

        let cached = self
            .index
            .get_or_refresh(&key, || async move {
                let mut all = Vec::with_capacity(EXPECTED_DATASETS);
                for page in 1..=LISTING_PAGES {
                    let html = client.listing_page(page).await.map_err(to_failure)?;
                    // Every page states the catalogue total, and every page is
                    // checked against it: a page that suddenly parses to zero
                    // rows while still claiming 210 is a markup change, and
                    // `parse_listing` already refuses that. What is checked
                    // here is the opposite direction — a page that parses but
                    // whose stated total has collapsed.
                    if let Some(stated) = stated_total(&html)
                        && stated == 0
                    {
                        return Err(ToolFailure::new(
                            ToolErrorKind::UpstreamRejected,
                            format!(
                                "listing page {page} reports a catalogue of zero datasets \
                               where {EXPECTED_DATASETS} were expected"
                            ),
                        ));
                    }
                    all.extend(parse_listing(&html).map_err(to_failure)?);
                }
                Ok::<_, ToolFailure>(all)
            })
            .await?;
        Ok(cached.value)
    }

    // ------------------------------------------------------------------ the tools

    /// Search the catalogue.
    #[tool(
        name = "search_interior_datasets",
        description = "Search the 210 datasets published by Tunisia's Ministry of the Interior: road \
            safety, administrative divisions, municipal and regional figures. Filters on title, \
            type, category and producing directorate, all in French. Most of this catalogue dates \
            from 2013-2015, so the coverage dates are returned with every result and should be \
            quoted."
    )]
    pub async fn search_interior_datasets(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<Json<ResultEnvelope<DatasetSearch>>, ToolFailure> {
        // An Arabic query is a guaranteed zero against a French index, and this
        // project does not report a guaranteed zero as a successful empty
        // result — it says why.
        if let Some(query) = args.query.as_deref()
            && is_arabic(query)
        {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                "this catalogue index holds the portal's French labels, so an Arabic query \
               matches nothing"
                    .to_owned(),
            )
            .suggesting(
                "Search in French — `Documents` rather than وثائق. Calling this tool with no \
               arguments lists every type, category and producer in use.",
            ));
        }

        let rows = self.catalogue().await?;
        let total_in_catalogue = rows.len();

        let matches: Vec<&DatasetSummary> = rows
            .iter()
            .filter(|row| {
                let keep = |needle: Option<&String>, hay: Option<&String>| match needle {
                    None => true,
                    Some(n) => hay.is_some_and(|h| fold(h).contains(&fold(n))),
                };
                keep(args.query.as_ref(), Some(&row.title))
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
        let datasets: Vec<InteriorDataset> = matches
            .iter()
            .skip(offset)
            .take(limit)
            .map(|row| InteriorDataset {
                // Not cleaned: the slug is the key the caller passes back, and
                // a truncated one would not resolve.
                slug: row.slug.clone(),
                title: clean.text(&row.title),
                dataset_type: clean.optional(row.dataset_type.as_deref()),
                category: clean.optional(row.category.as_deref()),
                producer: clean.optional(row.producer.as_deref()),
                temporal_coverage: clean.optional(row.temporal_coverage.as_deref()),
                published: clean.optional(row.published.as_deref()),
            })
            .collect();

        let returned = datasets.len();
        let next_offset = tn_mcp_common::next_offset(offset, returned, matched);

        let mut envelope = ResultEnvelope::for_portal(
            DatasetSearch {
                total_in_catalogue,
                matched,
                returned,
                next_offset,
                datasets,
                available_types: distinct(&rows, |r| r.dataset_type.as_ref()),
                available_categories: distinct(&rows, |r| r.category.as_ref()),
                available_producers: distinct(&rows, |r| r.producer.as_ref()),
                source_page: LISTING_PAGE.to_owned(),
            },
            "interieur",
            LISTING_PAGE,
            SystemClock.now_unix(),
        );

        envelope = envelope.with_caveats(crate::environnement_server::text_caveats(&clean));
        if total_in_catalogue < EXPECTED_DATASETS {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: format!(
                    "the crawl yielded {total_in_catalogue} datasets where {EXPECTED_DATASETS} \
                   were expected; some listing pages may not have been read"
                ),
            });
        }
        Ok(Json(envelope))
    }

    /// Read one dataset.
    #[tool(
        name = "get_interior_dataset",
        description = "Read one interior-ministry dataset by slug: its metadata and its data tables, \
            returned with the column names exactly as the portal publishes them. Every dataset has \
            its own schema, so nothing is renamed or normalised. A slug the portal does not know is \
            refused rather than returned as empty."
    )]
    pub async fn get_interior_dataset(
        &self,
        Parameters(args): Parameters<DatasetArgs>,
    ) -> Result<Json<ResultEnvelope<InteriorDatasetDetail>>, ToolFailure> {
        let slug = args.slug.trim();
        // Slugs are `[a-z0-9-]` on all 210 measured rows. Anything else is a
        // caller error, and letting it through would build a URL that the
        // portal answers with its home page.
        if slug.is_empty()
            || !slug
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`{slug}` is not a dataset slug; they are lowercase letters, digits \
                       and hyphens"
                ),
            )
            .suggesting("Get a slug from `search_interior_datasets`."));
        }

        let key = tn_mcp_common::cache_key(&format!("interieur-{slug}"))?;
        let client = Arc::clone(&self.client);
        let wanted = slug.to_owned();
        let cached = self
            .pages
            .get_or_refresh(&key, || async move {
                client.dataset_page(&wanted).await.map_err(to_failure)
            })
            .await?;

        let base = InterieurClient::base().map_err(to_failure)?;
        let parsed = parse_detail(&cached.value, slug, &base).map_err(to_failure)?;

        let mut clean = Sanitiser::new(Budget::default());
        let mut caveats = Vec::new();

        let tables: Vec<PublishedTable> = parsed
            .tables
            .iter()
            .map(|table| {
                if !table.rectangular {
                    caveats.push(Caveat::UncertainHeader {
                        detail: format!(
                            "table {} has rows of differing widths, which upstream markup \
                           produces with a row-spanning label cell; columns after it may not \
                           line up with their headers",
                            table.index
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
                PublishedTable {
                    index: table.index,
                    columns: table.header.iter().map(|c| clean.text(c)).collect(),
                    rows: table
                        .rows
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
            source_page: format!("https://{HOST}/fr/catalog/{slug}"),
        };

        if detail.tables.is_empty() && detail.files.is_empty() {
            caveats.push(Caveat::PartialCoverage {
                detail: "this dataset's page publishes neither a table nor a file; the portal \
                       holds only its metadata"
                    .to_owned(),
            });
        }
        caveats.extend(crate::environnement_server::text_caveats(&clean));

        Ok(Json(
            ResultEnvelope::for_portal(
                detail,
                "interieur",
                format!("https://{HOST}/fr/catalog/{slug}"),
                SystemClock.now_unix(),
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

/// Distinct values of one field across the catalogue, sorted.
fn distinct(rows: &[DatasetSummary], of: fn(&DatasetSummary) -> Option<&String>) -> Vec<String> {
    let mut values: Vec<String> = rows.iter().filter_map(of).cloned().collect();
    values.sort_unstable();
    values.dedup();
    values
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for InterieurMcpServer {
    /// Defined by hand so a client is served the same schemas the conformance
    /// suite checks.
    ///
    /// `#[tool_handler]` would generate `self.tool_router.list_all()` — the raw
    /// `schemars` output, with the `$ref` and `oneOf` that several clients
    /// cannot read. `tool_router_surface` is that output through
    /// `tn_mcp_common::portable`, and routing both here and the conformance
    /// suite through it is what stops the guard certifying one surface while
    /// clients receive another.
    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        Ok(rmcp::model::ListToolsResult {
            result_type: Some(rmcp::model::ResultType::COMPLETE),
            tools: self.tool_router_surface(),
            meta: None,
            next_cursor: None,
            ttl_ms: None,
            cache_scope: None,
        })
    }

    /// The same treatment for a single tool, which some clients fetch instead
    /// of listing.
    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        self.tool_router
            .get(name)
            .cloned()
            .map(tn_mcp_common::portable)
    }

    fn get_info(&self) -> ServerInfo {
        ServerIdentity::new("tn-interieur-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia interior ministry open data")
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
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        tn_mcp_common::dispatch("tn-interieur-mcp", &self.metrics, &self.tool_router, call).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn the_tool_catalog_is_sorted_with_output_schemas() {
        let server = InterieurMcpServer::new().expect("server builds");
        let tools = server.tool_router_surface();
        assert_eq!(
            tools.len(),
            4,
            "the pair this portal was measured for, plus the generic `search`/`fetch` \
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

    #[test]
    fn an_arabic_query_is_refused_rather_than_answered_with_nothing() {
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
                }))
                .await;
            let Err(failure) = outcome else {
                panic!("`{bad}` should be refused before any request is made");
            };
            assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "`{bad}`");
        }
    }
}
