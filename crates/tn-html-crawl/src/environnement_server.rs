//! The environment-ministry MCP server.
//!
//! This was `server.rs`, next to a sibling explicitly called
//! `interieur_server.rs` — so the file that said which ministry it served was
//! the one that did not need to, and the one that needed to said nothing.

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
use tn_tabular::{Cell, IngestLimits, TabularFormat, TabularTable};

use crate::environnement::{EXPECTED_WORKBOOKS, EnvironnementClient, OPEN_DATA_PAGE, Workbook};
use crate::error::CrawlError;

const INSTRUCTIONS: &str = "\
Tunisia's Ministry of Environment publishes seven data inventories, one per agency: \
ANGED (waste), ANPE (protection), APAL (coastline), BNG, CITET, ME (the ministry itself) \
and ONAS (sanitation).

These are spreadsheets on a website, not an API. Each inventory lists what data that \
agency holds — it is a catalogue of holdings rather than the measurements themselves. \
`list_environment_inventories` lists the seven; `read_environment_inventory` reads one, by \
agency.

The inventories are written in French and Arabic, and `search` matches agency acronyms \
and file names, not topics: translate an English request into the agency that covers it \
(waste is ANGED, sanitation ONAS, the coastline APAL) rather than searching the English \
word.

If the ministry redesigns its page, this server reports a shape-change error rather than \
an empty list, because zero workbooks means the page changed and not that the agencies \
withdrew their data.

Current view only: these tools read what the portal publishes now. They keep no earlier versions, and there are no revision, validity-period or as-known-at queries; keep the answer envelope if you need to reproduce a result.";

/// One workbook in the listing.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct WorkbookSummary {
    /// Agency, e.g. `ANGED`. Pass to `read_environment_inventory`.
    pub agency: String,
    /// Filename as published.
    pub file_name: String,
    /// Download URL.
    pub url: String,
    /// Link text from the page, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The workbook listing.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WorkbookList {
    /// How many were discovered.
    pub count: usize,
    /// The workbooks.
    pub workbooks: Vec<WorkbookSummary>,
    /// Where they were discovered.
    pub source_page: String,
}

/// A parsed inventory.
#[derive(Debug, Serialize, JsonSchema)]
pub struct InventoryTable {
    /// Which agency.
    pub agency: String,
    /// Sheet read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Every sheet the workbook has, in order, the one read included. Pass one as
    /// `sheet` to read it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<String>,
    /// Column names, verbatim from the file.
    pub columns: Vec<String>,
    /// Types inferred from the data.
    pub column_types: Vec<String>,
    /// The row window.
    #[schemars(transform = tn_mcp_common::cell_rows)]
    pub rows: Vec<Vec<serde_json::Value>>,
    /// Rows in this window.
    pub returned: usize,
    /// Rows in the whole sheet.
    pub total_rows: usize,
    /// Offset for the next window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
}

/// The row window for reading an inventory.
///
/// 500 is generous because these are whole spreadsheets an agency uploaded and
/// a caller reading one usually wants it, but the sheet still has to fit an
/// MCP response.
const READ_ROWS: Window = Window::new(50, 500);

/// Arguments for reading an inventory.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// Agency code from `list_environment_inventories`, e.g. `ANGED`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub agency: String,
    /// Rows to return, 1–500. Defaults to 50.
    #[serde(default)]
    #[schemars(transform = READ_ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
    /// Sheet to read, matched ignoring case. Omitted, the first sheet with rows is read,
    /// and the result lists the others in `sheets`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub sheet: Option<String>,
}

/// The one argument `search` takes. See `tn_mcp_common::discovery`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepSearchArgs {
    /// An agency's acronym (`ANGED`, `ONAS`) or a French word from an inventory's file
    /// name or label. An English topic matches nothing: translate it into the agency that
    /// covers it, as this server's instructions list them.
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

/// This portal's token in a document id.
const PORTAL: &str = "environnement";

/// The fields of an inventory table that this product computes (#184): each column's type is
/// inferred by sampling its cells, a `calculated` value by the boundary rule of ADR-0001.
pub(crate) const INVENTORY_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] =
    &[("column_types", tn_mcp_common::FieldClass::Calculated)];

/// The derived fields `read_environment_inventory` declares, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    INVENTORY_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("read_environment_inventory", *path, *class))
        .collect()
}

/// Parse an id and insist it names the kind this server has.
///
/// A kind mismatch is refused rather than coerced into the nearest thing that
/// exists — coercion is how a `fetch` returns a real document that is the wrong
/// document.
fn check_id(
    raw: &str,
    expected: tn_mcp_common::DocumentKind,
) -> Result<tn_mcp_common::DocumentId, ToolFailure> {
    let id = tn_mcp_common::DocumentId::parse(raw)?;
    if id.portal() != PORTAL || id.kind() != expected {
        return Err(ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!(
                "`{raw}` does not name a document on this server, which serves \
               `{PORTAL}:{expected}:<agency>`. Ids come from this server's own \
               `search` results."
            ),
        ));
    }
    Ok(id)
}

/// One parsed row as a reader would see it.
fn render_row(row: &[serde_json::Value]) -> String {
    row.iter()
        .map(|cell| match cell {
            serde_json::Value::Null => String::new(),
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// The document `fetch` returns for the window `read_environment_inventory` read.
///
/// The window is the tool's default, 50 rows, and a workbook is often longer. Before #154
/// the rest was dropped without a word, so a 400-row sheet read as a 50-row document and a
/// count or a lookup made from it was wrong with nothing to say so. The metadata now says
/// how many rows this text holds of how many, and how to read the rest.
fn fetched_document(
    id: &tn_mcp_common::DocumentId,
    table: &ResultEnvelope<InventoryTable>,
) -> tn_mcp_common::FetchedDocument {
    let mut text = table.data.columns.join(" | ");
    for row in &table.data.rows {
        text.push('\n');
        text.push_str(&render_row(row));
    }

    let mut caveats: Vec<String> = table
        .caveats
        .iter()
        .map(tn_mcp_common::Caveat::describe)
        .collect();
    if let Some(next) = table.data.next_offset {
        caveats.push(format!(
            "truncated: this document holds {} of {} rows of the sheet; read the rest with \
             `read_environment_inventory` (agency `{}`, offset {next}, limit up to {})",
            table.data.returned,
            table.data.total_rows,
            table.data.agency,
            READ_ROWS.max_size()
        ));
    }

    tn_mcp_common::FetchedDocument::new(tn_mcp_common::FetchedParts {
        id: id.to_string(),
        title: format!("{} data inventory", table.data.agency),
        text,
        url: table.source.url.clone(),
        // Inherited from the envelope rather than stamped again: `read_environment_inventory`
        // has already dated this answer from when the workbook was fetched, and the
        // current clock here said "now" for a table up to a day old (#159).
        metadata: Some(tn_mcp_common::DocumentMetadata {
            portal: PORTAL.to_owned(),
            retrieved_at: table.source.retrieved_at.clone(),
            terms: table.source.terms.clone(),
            caveats,
        }),
    })
}

/// The environment MCP server.
#[derive(Clone)]
pub struct EnvironnementMcpServer {
    client: Arc<EnvironnementClient>,
    workbooks: Arc<Cache<Vec<Workbook>>>,
    parsed: Arc<Cache<TabularTable>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
    /// The advertised tools, computed once and shared by every clone (#479).
    surface: tn_mcp_common::surface::AdvertisedTools,
}

impl std::fmt::Debug for EnvironnementMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvironnementMcpServer")
            .finish_non_exhaustive()
    }
}

#[tool_router]
impl EnvironnementMcpServer {
    /// Build a server.
    ///
    /// # Errors
    ///
    /// [`CrawlError`] if the HTTP client cannot be built.
    pub fn new() -> Result<Self, CrawlError> {
        // First, so the client and both caches can report into it (CODE-09).
        let metrics = Arc::new(tn_observability::Metrics::new());
        let observer: Arc<dyn tn_http::TransportObserver> = metrics.clone();
        let client = EnvironnementClient::with_config(tn_http::PortalClientConfig {
            observer: Some(observer),
            ..tn_http::PortalClientConfig::default()
        })?;
        Ok(Self::assemble(client, metrics, Arc::new(SystemClock)))
    }

    /// Build over a client the caller configured itself, such as one for a page served
    /// from a local socket ([`EnvironnementClient::over`]). The server's counters see its
    /// caches but not that client's retries.
    #[must_use]
    pub fn over(client: EnvironnementClient) -> Self {
        Self::assemble(
            client,
            Arc::new(tn_observability::Metrics::new()),
            Arc::new(SystemClock),
        )
    }

    /// As [`over`](Self::over), with the caches aging on `clock`, so a test can age an
    /// entry without waiting twenty-four hours. The answers are still dated from the
    /// system clock, so a test compares them with the time of the first call.
    #[doc(hidden)]
    #[must_use]
    pub fn over_with_clock(client: EnvironnementClient, clock: Arc<dyn tn_cache::Clock>) -> Self {
        Self::assemble(client, Arc::new(tn_observability::Metrics::new()), clock)
    }

    fn assemble(
        client: EnvironnementClient,
        metrics: Arc<tn_observability::Metrics>,
        clock: Arc<dyn tn_cache::Clock>,
    ) -> Self {
        Self {
            client: Arc::new(client),
            workbooks: Arc::new(
                Cache::in_memory_with_clock(presets::crawl_index(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // Bounded in bytes as well as in count: a workbook parses to a table that can
            // hold five million cells (CODE-15).
            parsed: Arc::new(
                Cache::in_memory_within_with_clock(
                    presets::parsed_files(),
                    ByteBudget::new(presets::PARSED_FILES_BYTES, TabularTable::approximate_bytes),
                    clock,
                )
                .counted_in(Arc::clone(&metrics)),
            ),
            metrics,
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
        }
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// List the published inventories.
    #[tool(
        name = "list_environment_inventories",
        title = "List environment inventories",
        annotations(
            title = "List environment inventories",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "List the seven data inventories published by Tunisia's Ministry of \
            Environment, one per agency (ANGED, ANPE, APAL, BNG, CITET, ME, ONAS). Each is a \
            spreadsheet (.xlsx, or legacy .xls) cataloguing what data that agency holds. Returns an \
            error rather than an empty list if the ministry's page changes shape."
    )]
    pub async fn list_environment_inventories(
        &self,
    ) -> Result<Json<ResultEnvelope<WorkbookList>>, ToolFailure> {
        let (workbooks, stale_age) = self.workbooks().await?;

        // Agency names, file names and link labels are scraped out of a
        // ministry web page. Everything a crawler reads off a page is text
        // someone else controls.
        let mut clean = Sanitiser::new(Budget::default());
        //
        // A link is kept only if a download of it would pass the allowlist. The crawler
        // resolves every `<a href>` against the page and keeps the ones ending `.xlsx` or
        // `.xls` without looking at the host, so a page that links a file elsewhere would
        // otherwise put a third party's URL in front of the model (#211).
        let (kept, off_host): (Vec<&Workbook>, Vec<&Workbook>) =
            workbooks.iter().partition(|w| self.client.permits(&w.url));
        let summaries: Vec<WorkbookSummary> = kept
            .iter()
            .map(|w| WorkbookSummary {
                agency: clean.text(&w.agency),
                file_name: clean.text(&w.file_name),
                // A parsed `Url`, so it holds no hidden characters, and now one the
                // allowlist permits. Redacted as `search` does: query string and
                // credentials are never echoed. Not truncated: a cut URL is a broken link.
                url: tn_mcp_security::redact_url(&w.url),
                label: clean.optional(w.label.as_deref()),
            })
            .collect();

        let mut envelope = self
            .envelope(
                WorkbookList {
                    count: summaries.len(),
                    workbooks: summaries,
                    source_page: OPEN_DATA_PAGE.to_owned(),
                },
                stale_age,
            )
            .with_caveats(text_caveats(&clean));

        if !off_host.is_empty() {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: format!(
                    "{} workbook link(s) on the ministry's page point outside the \
                     Tunisian open-data hosts and were left out",
                    off_host.len()
                ),
            });
        }

        // More than expected is not an error — an eighth agency would be good
        // news — but it is a change worth stating.
        let count = envelope.data.count;
        if count > EXPECTED_WORKBOOKS {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: format!(
                    "the page now lists {count} workbooks where {EXPECTED_WORKBOOKS} were \
                   expected; the ministry may have added an agency"
                ),
            });
        }
        Ok(Json(envelope))
    }

    /// Read one inventory's rows.
    #[tool(
        name = "read_environment_inventory",
        title = "Read an environment inventory",
        annotations(
            title = "Read an environment inventory",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Download and parse one agency's inventory spreadsheet, returning typed rows. \
            Column types are inferred from the data rather than declared, and an uncertain header \
            row is flagged rather than presented as tidy."
    )]
    pub async fn read_environment_inventory(
        &self,
        Parameters(args): Parameters<ReadArgs>,
    ) -> Result<Json<ResultEnvelope<InventoryTable>>, ToolFailure> {
        let (workbooks, discovery_age) = self.workbooks().await?;
        let wanted = args.agency.trim();
        let workbook = workbooks
            .iter()
            .find(|w| w.agency.eq_ignore_ascii_case(wanted))
            .ok_or_else(|| {
                ToolFailure::new(
                    ToolErrorKind::NotFound,
                    format!("no inventory for agency `{wanted}`"),
                )
                .suggesting(format!(
                    "Available agencies: {}.",
                    workbooks
                        .iter()
                        .map(|w| w.agency.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?;

        // One cache entry per sheet read; the name is hashed, as in `read_tabular_resource`.
        let wanted = args
            .sheet
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let key = tn_mcp_common::cache_key(&match &wanted {
            None => format!("env-{}", workbook.agency),
            Some(name) => format!(
                "env-{}-sheet-{}",
                workbook.agency,
                tn_tabular::sheet_key(name)
            ),
        })?;
        let parse_sheet = wanted.clone();

        let client = Arc::clone(&self.client);
        let url = workbook.url.clone();
        // The format the link declares: discovery lists `.xlsx` and `.xls`, and the legacy
        // reader is not the one that opens a zip container (#294).
        let format = workbook
            .file_name
            .rsplit_once('.')
            .and_then(|(_, ext)| TabularFormat::parse(ext).ok())
            .unwrap_or(TabularFormat::Xlsx);
        // One binding, used to parse and then to report: `caveats` needs the cap
        // that was applied, and it cannot read it back off the table.
        let limits = IngestLimits::default();
        let parse_with = limits.clone();
        tn_mcp_common::progress::phase("downloading and parsing the workbook");
        let table = self
            .parsed
            .get_or_refresh(&key, || async move {
                let bytes = client.download(&url).await.map_err(to_failure)?;
                // Both arms produce a `ToolFailure`: the download via
                // `to_failure`, the parse via tn-tabular's `mcp` feature.
                tn_mcp_common::off_the_workers("parsing the workbook", move || {
                    tn_tabular::parse_sheet(&bytes, format, &parse_with, parse_sheet.as_deref())
                        .map_err(ToolFailure::from)
                })
                .await
            })
            .await?;

        // Handed to `envelope` rather than pushed here. This site has attached
        // `Caveat::Stale` since it was written — it is one of the two that got it right —
        // but the caveat was only ever half of it: `retrieved_at` was still stamped with
        // *now*, so the answer carried a warning that it was old next to a timestamp
        // saying it was new. `from_cache` does both from the one fact.
        // The **oldest** of the two: this answer rests on the discovery that found the
        // workbook and on the parse of the workbook itself, and a fresh table read out of
        // a day-old inventory is a day-old answer about what the ministry publishes.
        let stale_age = discovery_age.older(cache_age(&table.freshness));
        let mut caveats = Vec::new();
        let table = table.value;

        // These two used to be written here, and both were worse than the
        // versions `rows.rs` had for the same states: this said "header
        // detection was {:?}", so a model was handed the Rust variant name
        // `Low`, and it gave one sentence for `Low` and `None` alike. It also
        // tested `!= High`, which would have absorbed a fourth variant in
        // silence where an exhaustive match refuses to compile.
        caveats.extend(tn_tabular::mcp::caveats(&table, &limits));

        let limit = READ_ROWS.resolve_usize(args.limit);
        let offset = args.offset.unwrap_or(0) as usize;
        let total = table.row_count();

        // Every text cell in a spreadsheet an agency uploaded, plus the sheet
        // and column names. This is the widest untrusted surface the crawl
        // server has and it had no cleaning at all until 2026-08-04.
        let mut clean = Sanitiser::new(Budget::default());
        let rows: Vec<Vec<serde_json::Value>> =
            tn_mcp_common::slice_page(&table.rows, offset, limit)?
                .iter()
                .map(|r| r.iter().map(|c| cell_to_json(c, &mut clean)).collect())
                .collect();
        let returned = rows.len();

        let columns: Vec<String> = table.columns.iter().map(|c| clean.text(&c.name)).collect();
        let agency = clean.text(&workbook.agency);
        let sheet = clean.optional(table.sheet_name.as_deref());
        let sheets: Vec<String> = table.sheet_names.iter().map(|s| clean.text(s)).collect();
        caveats.extend(tn_tabular::mcp::other_sheets(
            sheet.as_deref(),
            &sheets,
            wanted.is_some(),
        ));
        // After every field, not before: `changed` is only the truth once the
        // last of them has been through.
        caveats.extend(text_caveats(&clean));

        Ok(Json(
            self.envelope(
                InventoryTable {
                    agency,
                    sheet,
                    sheets,
                    columns,
                    // Not cleaned: these are this crate's own inferred-type names,
                    // not anything the spreadsheet said.
                    column_types: table
                        .columns
                        .iter()
                        .map(|c| format!("{:?}", c.inferred_type).to_lowercase())
                        .collect(),
                    rows,
                    returned,
                    total_rows: total,
                    next_offset: tn_mcp_common::next_offset(offset, returned, total),
                },
                stale_age,
            )
            .with_caveats(caveats)
            .with_field_classes(INVENTORY_FIELD_CLASSES),
        ))
    }

    // ----------------------------------------- the deep-research two-tool door

    /// Search the discovered inventories.
    #[tool(
        name = "search",
        title = "Search environment inventories",
        annotations(
            title = "Search environment inventories",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `list_environment_inventories`, which returns more. Searches the Tunisian environment ministry's published data inventories by \
            agency name or file name. Returns documents with ids that `fetch` reads."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<DeepSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let needle = tn_mcp_common::fold(&args.query);
        // `SearchHits` is `{ results }` by contract, with no place for a caveat — the
        // same gap the other two servers' `search` tools have, recorded the same way.
        // `fetch` and `list_environment_inventories` both report it.
        let (workbooks, workbooks_age) = self.workbooks().await?;
        let (portal, retrieved_at) = tn_mcp_common::SearchHit::provenance(
            PORTAL,
            workbooks_age.fetched_at(SystemClock.now_unix()),
        );
        let mut clean = Sanitiser::new(Budget::preview());

        let results = workbooks
            .iter()
            // The same reach rule as `list_environment_inventories`: a scraped link that a
            // download could not reach is not put in front of the model (#211).
            .filter(|w| self.client.permits(&w.url))
            .filter(|w| {
                needle.is_empty()
                    || tn_mcp_common::fold(&w.agency).contains(&needle)
                    || tn_mcp_common::fold(&w.file_name).contains(&needle)
                    || w.label
                        .as_deref()
                        .is_some_and(|l| tn_mcp_common::fold(l).contains(&needle))
            })
            .filter_map(|w| {
                // A scraped agency is the one key in this family that is not
                // shape-guaranteed by a validator upstream, so an id that could
                // not round trip is dropped here rather than handed out.
                let id = tn_mcp_common::DocumentId::new(
                    PORTAL,
                    tn_mcp_common::DocumentKind::Sheet,
                    &w.agency,
                )
                .ok()?;
                Some(tn_mcp_common::SearchHit {
                    id: id.to_string(),
                    title: clean.text(w.label.as_deref().unwrap_or(&w.agency)),
                    text: format!(
                        "Data inventory workbook published by {}, file {}.",
                        clean.text(&w.agency),
                        clean.text(&w.file_name)
                    ),
                    url: Some(tn_mcp_security::redact_url(&w.url)),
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

    /// Read one inventory named by a `search` id.
    #[tool(
        name = "fetch",
        title = "Fetch an environment inventory",
        annotations(
            title = "Fetch an environment inventory",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one inventory returned by `search`. Takes an `id` from a `search` \
            result, copied exactly. An id that was guessed rather than copied is refused rather than \
            resolved against the wrong workbook."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<DeepFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        let id = check_id(&args.id, tn_mcp_common::DocumentKind::Sheet)?;

        // Through the existing tool rather than around it: the agency lookup,
        // the cache, the parse and every caveat are already written and already
        // tested there. A second path to the same workbook is a second place
        // for them to drift.
        let table = self
            .read_environment_inventory(Parameters(ReadArgs {
                agency: id.key().to_owned(),
                limit: None,
                offset: None,
                sheet: None,
            }))
            .await?
            .0;

        Ok(Json(fetched_document(&id, &table)))
    }

    /// The discovered workbooks, cached, with the age when the discovery is stale.
    ///
    /// The sibling `table` cache next door has surfaced its staleness since it was
    /// written; this one dropped it. Discovery is the *inventory* — which workbooks the
    /// ministry publishes — so a stale one means the answer lists the workbooks that
    /// existed when the page last loaded, which is exactly the fact a caller asking what
    /// is published needs to know.
    async fn workbooks(
        &self,
    ) -> Result<(Arc<Vec<Workbook>>, tn_mcp_common::CacheAge), ToolFailure> {
        let key = tn_mcp_common::cache_key("env-workbooks")?;
        let client = Arc::clone(&self.client);
        let metrics = Arc::clone(&self.metrics);
        let cache = (*self.workbooks).clone();
        let refreshed_key = key.clone();
        tn_mcp_common::progress::phase("finding the ministry's workbooks");
        let hit = self
            .workbooks
            // In an `Arc`, so a failure can be shared with every caller waiting on this
            // refresh rather than retried by each in turn.
            .get_or_refresh(&key, || async move {
                let discovered = client.discover().await;
                // The one place a shape change is *observed* rather than merely
                // reported. Discovery failing to find seven workbooks does not mean
                // the ministry withdrew them; it means the page was redesigned and
                // this server is now blind to data that is still published. That is
                // a drift signal.
                //
                // Emitted here, inside the refresh, which runs once per fetch of the
                // page. It was emitted where each caller's error is converted, and
                // once a failure began to be shared with every caller waiting on it,
                // one redesign observed once counted once per caller (found by
                // review, 2026-12-08).
                if let Err(error) = &discovered
                    && let Some((found, expected, selector)) =
                        crate::mcp::signal_shape_change(error, OPEN_DATA_PAGE, &metrics)
                {
                    // And a partial refresh, discarded: the last complete list of
                    // workbooks is kept, and `cache_incomplete_refreshes` counts it.
                    cache.record_incomplete(
                        &refreshed_key,
                        &format!("{found} of {expected} workbooks found by `{selector}`"),
                    );
                }
                discovered.map_err(Arc::new)
            })
            .await
            .map_err(|e: Arc<CrawlError>| crate::mcp::to_failure(&e, FINDING_A_SLUG))?;
        let age = cache_age(&hit.freshness);
        Ok((hit.value, age))
    }

    fn envelope<T>(&self, data: T, stale_age: tn_mcp_common::CacheAge) -> ResultEnvelope<T> {
        ResultEnvelope::from_cache(
            data,
            "environnement",
            OPEN_DATA_PAGE,
            SystemClock.now_unix(),
            stale_age,
        )
    }
}

/// How old a cached read is, for [`ResultEnvelope::from_cache`]: the age, and whether it is
/// past the freshness window.
fn cache_age(freshness: &tn_cache::Freshness) -> tn_mcp_common::CacheAge {
    tn_mcp_common::CacheAge::new(freshness.age(), freshness.is_stale())
}

/// Convert a parsed cell to JSON, sanitising the one arm that needs it.
///
/// A thin adapter over [`tn_tabular::mcp::cell_to_json`], which was
/// byte-identical here and in `tn-ckan-server`'s `rows.rs`.
fn cell_to_json(cell: &Cell, clean: &mut Sanitiser) -> serde_json::Value {
    tn_tabular::mcp::cell_to_json(cell, &mut |s| clean.text(s))
}

/// The two things a caller is owed about text scraped from a page or a file.
///
/// `portal_sourced_text` always, because untrusted is the resting state of
/// anything a crawler read; the second only when text had to be altered, which
/// is the rarer and more alarming fact.
pub(crate) use tn_mcp_common::text_caveats;

/// Map a crawl failure onto the tool taxonomy.
///
/// The classification lives in [`crate::mcp`], shared with the interior server;
/// only the suggestion naming *this* server's listing is written here.
fn to_failure(error: CrawlError) -> ToolFailure {
    crate::mcp::to_failure(&error, FINDING_A_SLUG)
}

/// The suggestion this server attaches to a soft 404.
const FINDING_A_SLUG: &str = "Check the slug against the catalogue listing.";

#[tool_handler(router = self.tool_router)]
impl ServerHandler for EnvironnementMcpServer {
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
        ServerIdentity::new("tn-environnement-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia environment inventories")
            .with_description("Read-only access to the data inventories of the Tunisian Ministry of Environment's agencies.")
            .with_instructions(INSTRUCTIONS)
            .into_server_info()
    }

    /// Defined by hand so the call is timed, counted and correlated; see
    /// [`tn_mcp_common::dispatch`]. `#[tool_handler]` skips generating this
    /// when the impl already has it.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let revision = context.protocol_version();
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        let answered = tn_mcp_common::dispatch(
            "tn-environnement-mcp",
            &self.metrics,
            &self.tool_router,
            call,
        )
        .await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

impl EnvironnementMcpServer {
    /// The tools this server advertises, for introspection and conformance tests.
    ///
    /// Sorted by name, because `ToolRouter::list_all` sorts — a property the
    /// conformance suite pins rather than assumes.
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
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn every_cache_and_the_client_report_to_this_servers_counters() {
        // CODE-09. The counters the shutdown snapshot and `/readyz` publish were never
        // fed: each cache and client here must report into this server's own.
        let server = EnvironnementMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("counted").unwrap();
        server.workbooks.record_incomplete(&key, "a test");
        server.parsed.record_incomplete(&key, "a test");
        server
            .client
            .portal_client()
            .observer()
            .expect("the client reports to someone")
            .retrying(
                "www.environnement.gov.tn",
                1,
                &tn_http::HttpError::UpstreamServerError {
                    host: "www.environnement.gov.tn".to_owned(),
                    status: 503,
                    attempts: 1,
                },
            );

        let counted = server.metrics.snapshot();
        assert_eq!(counted.cache_incomplete_refreshes, 2);
        assert_eq!(counted.upstream_retries, 1);
    }

    /// #178: the Environment ministry's page states "Tous droits réservés" and no licence, so
    /// every answer carries the producer, the no-licence-stated marker and the register
    /// entry's review status, not an empty licence.
    #[tokio::test]
    async fn every_answer_carries_the_environment_entry_of_the_register() {
        let server = EnvironnementMcpServer::new().expect("server");
        let envelope = server.envelope((), tn_mcp_common::CacheAge::NOW);
        let terms = &envelope.source.terms;
        assert_eq!(
            terms.producer.as_deref(),
            Some("Ministère de l'Environnement")
        );
        assert_eq!(
            terms.licence,
            Some(tn_mcp_common::terms::Licence::not_stated())
        );
        assert_eq!(terms.terms_ref.as_deref(), Some("environnement"));
        assert_eq!(terms.terms_review_status.as_deref(), Some("unreviewed"));
        let json = serde_json::to_value(&envelope).expect("serialises");
        assert_eq!(
            json.pointer("/source/terms/licence/stated"),
            Some(&serde_json::json!(false))
        );
        assert_eq!(
            json.pointer("/source/terms/source_updated_at"),
            Some(&serde_json::Value::Null)
        );
    }

    #[tokio::test]
    async fn the_parsed_workbook_cache_is_bounded_in_bytes() {
        // CODE-15. A cache without a budget weighs nothing.
        let server = EnvironnementMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("weighed").unwrap();
        let table = tn_tabular::parse(
            b"name,value\nwater,1\nair,2\n",
            TabularFormat::Csv,
            &IngestLimits::default(),
        )
        .unwrap();
        let weight = table.approximate_bytes();
        server.parsed.insert_complete(&key, table).await.unwrap();
        assert!(weight > 0);
        assert_eq!(server.parsed.held_bytes().await, weight);
    }

    fn inventory_of(total: usize, offset: usize, limit: usize) -> ResultEnvelope<InventoryTable> {
        let rows: Vec<Vec<serde_json::Value>> = (offset..total.min(offset + limit))
            .map(|n| vec![serde_json::json!(format!("row {n}"))])
            .collect();
        let returned = rows.len();
        ResultEnvelope::from_cache(
            InventoryTable {
                agency: "ANGED".to_owned(),
                sheet: None,
                sheets: Vec::new(),
                columns: vec!["name".to_owned()],
                column_types: vec!["text".to_owned()],
                rows,
                returned,
                total_rows: total,
                next_offset: tn_mcp_common::next_offset(offset, returned, total),
            },
            "environnement",
            OPEN_DATA_PAGE,
            0,
            tn_mcp_common::CacheAge::fresh(std::time::Duration::ZERO),
        )
    }

    fn sheet_id() -> tn_mcp_common::DocumentId {
        tn_mcp_common::DocumentId::new(PORTAL, tn_mcp_common::DocumentKind::Sheet, "ANGED")
            .expect("an id")
    }

    /// #154: a sheet longer than the fetch window says so, with both counts and the way on.
    #[test]
    fn fetch_of_a_sheet_longer_than_its_window_states_the_truncation() {
        let document = fetched_document(&sheet_id(), &inventory_of(400, 0, 50));
        let caveats = document.metadata.expect("metadata").caveats;
        let note = caveats
            .iter()
            .find(|c| c.contains("truncated"))
            .expect("a truncation caveat");
        assert!(note.contains("50 of 400"), "{note}");
        assert!(note.contains("read_environment_inventory"), "{note}");
        assert!(note.contains("offset 50"), "{note}");
    }

    /// A sheet that fits its window is not called truncated.
    #[test]
    fn fetch_of_a_sheet_that_fits_says_nothing_of_truncation() {
        let document = fetched_document(&sheet_id(), &inventory_of(12, 0, 50));
        let caveats = document.metadata.expect("metadata").caveats;
        assert!(
            !caveats.iter().any(|c| c.contains("truncated")),
            "{caveats:?}"
        );
    }

    #[test]
    fn read_environment_inventory_documents_the_window_it_applies() {
        // The numbers are typed twice: once in `READ_ROWS`, once in the doc
        // comment the model reads. Nothing but this makes them agree, and a
        // tool advertising a limit it does not honour misleads silently.
        let stated = tn_mcp_common::documented::<ReadArgs>("limit")
            .expect("`limit` is an argument of `ReadArgs`");
        assert!(
            READ_ROWS.is_stated_by(&stated),
            "read_environment_inventory says `{stated}`, but returns {} unasked and {} at most",
            READ_ROWS.default_size(),
            READ_ROWS.max_size()
        );
    }

    #[test]
    fn the_tool_catalog_is_sorted_with_output_schemas() {
        let server = EnvironnementMcpServer::new().expect("server");
        let tools = server.tool_router.list_all();
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
        assert!(tools.iter().all(|t| t.output_schema.is_some()));
    }

    #[test]
    fn a_shape_change_reaches_the_model_and_is_not_retryable() {
        // The exit criterion: markup changes surface as explicit warnings, not
        // silent empty results — and retrying a redesign is pointless.
        let failure = to_failure(CrawlError::ShapeChanged {
            describing: "environment ministry workbooks",
            selector: "file links".to_owned(),
            found: 0,
            expected: 7,
        });
        assert!(
            !failure.kind().is_protocol_error(),
            "the model must read this"
        );
        assert!(!failure.kind().is_retryable());
        assert!(
            failure.message().contains("not withdrawn"),
            "must not read as if the ministry deleted its data: {}",
            failure.message()
        );
    }

    #[test]
    fn a_site_outage_stays_retryable() {
        let failure = to_failure(CrawlError::Http(tn_http::HttpError::UpstreamServerError {
            host: "www.environnement.gov.tn".to_owned(),
            status: 503,
            attempts: 5,
        }));
        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
        assert!(failure.kind().is_retryable());
    }

    #[test]
    fn the_instructions_say_these_are_holdings_not_measurements() {
        let info = EnvironnementMcpServer::new().expect("server").get_info();
        let instructions = info.instructions.expect("instructions");
        assert!(instructions.contains("ANGED"), "name the agencies");
        assert!(
            instructions.contains("catalogue of holdings"),
            "a caller expecting measurements would be misled"
        );
    }
}
