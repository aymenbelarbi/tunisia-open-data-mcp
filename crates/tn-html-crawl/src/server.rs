//! The environment-ministry MCP server.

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
use tn_mcp_security::{Budget, Sanitiser, validate};
use tn_tabular::{Cell, HeaderConfidence, IngestLimits, TabularFormat, TabularTable};

use crate::environnement::{EXPECTED_WORKBOOKS, EnvironnementClient, OPEN_DATA_PAGE, Workbook};
use crate::error::CrawlError;

const INSTRUCTIONS: &str = "\
Tunisia's Ministry of Environment publishes seven data inventories, one per agency: \
ANGED (waste), ANPE (protection), APAL (coastline), BNG, CITET, ME (the ministry itself) \
and ONAS (sanitation).

These are spreadsheets on a website, not an API. Each inventory lists what data that \
agency holds — it is a catalogue of holdings rather than the measurements themselves.

If the ministry redesigns its page, this server reports a shape-change error rather than \
an empty list, because zero workbooks means the page changed and not that the agencies \
withdrew their data.";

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
    /// Column names, verbatim from the file.
    pub columns: Vec<String>,
    /// Types inferred from the data.
    pub column_types: Vec<String>,
    /// The row window.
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
    pub agency: String,
    /// Rows to return, 1–500. Defaults to 50.
    #[serde(default)]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// The environment MCP server.
#[derive(Clone)]
pub struct EnvironnementMcpServer {
    client: Arc<EnvironnementClient>,
    workbooks: Arc<Cache<Vec<Workbook>>>,
    parsed: Arc<Cache<TabularTable>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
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
        Ok(Self {
            client: Arc::new(EnvironnementClient::new()?),
            workbooks: Arc::new(Cache::in_memory(presets::crawl_index())),
            parsed: Arc::new(Cache::in_memory(presets::parsed_files())),
            metrics: Arc::new(tn_observability::Metrics::new()),
            tool_router: Self::tool_router(),
        })
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// List the published inventories.
    #[tool(
        name = "list_environment_inventories",
        description = "List the seven data inventories published by Tunisia's Ministry of \
                       Environment, one per agency (ANGED, ANPE, APAL, BNG, CITET, ME, ONAS). \
                       Each is a spreadsheet cataloguing what data that agency holds. Returns \
                       an error rather than an empty list if the ministry's page changes shape."
    )]
    pub async fn list_environment_inventories(
        &self,
    ) -> Result<Json<ResultEnvelope<WorkbookList>>, ToolFailure> {
        let workbooks = self.workbooks().await?;

        // Agency names, file names and link labels are scraped out of a
        // ministry web page. Everything a crawler reads off a page is text
        // someone else controls.
        let mut clean = Sanitiser::new(Budget::default());
        let summaries: Vec<WorkbookSummary> = workbooks
            .iter()
            .map(|w| WorkbookSummary {
                agency: clean.text(&w.agency),
                file_name: clean.text(&w.file_name),
                // Not cleaned: this is a parsed `Url`, already validated
                // against the host allowlist, and a truncated one would be a
                // broken link rather than safer text.
                url: w.url.to_string(),
                label: clean.optional(w.label.as_deref()),
            })
            .collect();

        let mut envelope = self
            .envelope(WorkbookList {
                count: summaries.len(),
                workbooks: summaries,
                source_page: OPEN_DATA_PAGE.to_owned(),
            })
            .with_caveats(text_caveats(&clean));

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
        description = "Download and parse one agency's inventory spreadsheet, returning typed \
                       rows. Column types are inferred from the data rather than declared, and \
                       an uncertain header row is flagged rather than presented as tidy."
    )]
    pub async fn read_environment_inventory(
        &self,
        Parameters(args): Parameters<ReadArgs>,
    ) -> Result<Json<ResultEnvelope<InventoryTable>>, ToolFailure> {
        let workbooks = self.workbooks().await?;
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

        let key = validate::cache_key(&format!("env-{}", workbook.agency))
            .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;

        let client = Arc::clone(&self.client);
        let url = workbook.url.clone();
        let table = self
            .parsed
            .get_or_refresh(&key, || async move {
                let bytes = client.download(&url).await.map_err(to_failure)?;
                // Both arms produce a `ToolFailure`: the download via
                // `to_failure`, the parse via tn-tabular's `mcp` feature.
                tn_tabular::parse(&bytes, TabularFormat::Xlsx, &IngestLimits::default())
                    .map_err(ToolFailure::from)
            })
            .await?;

        let mut caveats = Vec::new();
        if let tn_cache::Freshness::Stale { age } = table.freshness {
            caveats.push(Caveat::Stale {
                age_seconds: age.as_secs(),
            });
        }
        let table = table.value;

        if table.truncated {
            caveats.push(Caveat::Truncated {
                returned: table.row_count(),
                limit: IngestLimits::default().max_rows,
            });
        }
        if table.header_confidence != HeaderConfidence::High {
            caveats.push(Caveat::UncertainHeader {
                detail: format!(
                    "header detection was {:?}; column names may be a data row",
                    table.header_confidence
                ),
            });
        }

        let limit = READ_ROWS.resolve_usize(args.limit);
        let offset = args.offset.unwrap_or(0) as usize;
        let total = table.row_count();

        // Every text cell in a spreadsheet an agency uploaded, plus the sheet
        // and column names. This is the widest untrusted surface the crawl
        // server has and it had no cleaning at all until 2026-08-04.
        let mut clean = Sanitiser::new(Budget::default());
        let rows: Vec<Vec<serde_json::Value>> = table
            .rows
            .iter()
            .skip(offset)
            .take(limit)
            .map(|r| r.iter().map(|c| cell_to_json(c, &mut clean)).collect())
            .collect();
        let returned = rows.len();

        let columns: Vec<String> = table.columns.iter().map(|c| clean.text(&c.name)).collect();
        let agency = clean.text(&workbook.agency);
        let sheet = clean.optional(table.sheet_name.as_deref());
        // After every field, not before: `changed` is only the truth once the
        // last of them has been through.
        caveats.extend(text_caveats(&clean));

        Ok(Json(
            self.envelope(InventoryTable {
                agency,
                sheet,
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
                next_offset: (offset + returned < total).then(|| (offset + returned) as u32),
            })
            .with_caveats(caveats),
        ))
    }

    /// The discovered workbooks, cached.
    async fn workbooks(&self) -> Result<Vec<Workbook>, ToolFailure> {
        let key = validate::cache_key("env-workbooks")
            .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
        let client = Arc::clone(&self.client);
        let hit = self
            .workbooks
            .get_or_refresh(&key, || async move { client.discover().await })
            .await
            .map_err(|e| {
                // The one place a shape change is *observed* rather than
                // merely reported. Discovery failing to find seven workbooks
                // does not mean the ministry withdrew them; it means the page
                // was redesigned and this server is now blind to data that is
                // still published. That is a drift signal, and it is only
                // visible here.
                if let CrawlError::ShapeChanged {
                    selector,
                    found,
                    expected,
                    ..
                } = &e
                {
                    tn_observability::DriftSignal::SelectorMatchedNothing {
                        page: OPEN_DATA_PAGE.to_owned(),
                        selector: selector.clone(),
                        expected: *expected,
                        found: *found,
                    }
                    .emit(&self.metrics);
                }
                to_failure(e)
            })?;
        Ok(hit.value)
    }

    fn envelope<T>(&self, data: T) -> ResultEnvelope<T> {
        ResultEnvelope::for_portal(
            data,
            "environnement",
            OPEN_DATA_PAGE,
            SystemClock.now_unix(),
        )
    }
}

/// Convert a parsed cell to JSON.
fn cell_to_json(cell: &Cell, clean: &mut Sanitiser) -> serde_json::Value {
    match cell {
        Cell::Null => serde_json::Value::Null,
        Cell::Integer(i) => serde_json::Value::from(*i),
        Cell::Float(f) => serde_json::Number::from_f64(*f)
            .map_or_else(|| serde_json::Value::from(f.to_string()), Into::into),
        Cell::Boolean(b) => serde_json::Value::from(*b),
        // The only arm that can carry anything but a number: a text cell is
        // whatever an agency typed into a spreadsheet.
        Cell::Text(s) => serde_json::Value::from(clean.text(s)),
    }
}

/// The two things a caller is owed about text scraped from a page or a file.
///
/// `portal_sourced_text` always, because untrusted is the resting state of
/// anything a crawler read; the second only when text had to be altered, which
/// is the rarer and more alarming fact.
pub(crate) fn text_caveats(clean: &Sanitiser) -> Vec<Caveat> {
    let mut caveats = vec![Caveat::PortalSourcedText];
    if clean.changed() {
        caveats.push(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
    }
    caveats
}

/// Map a crawl failure onto the tool taxonomy.
fn to_failure(error: CrawlError) -> ToolFailure {
    let message = error.to_string();
    match &error {
        CrawlError::Http(_) => ToolFailure::new(ToolErrorKind::PortalUnavailable, message)
            .suggesting("The ministry's site is intermittently slow. Retry shortly."),
        // A shape change is upstream reality, readable by the model, and
        // explicitly **not** retryable: the redesigned page will look the same
        // on the second attempt.
        CrawlError::ShapeChanged { .. } => ToolFailure::new(
            ToolErrorKind::UpstreamRejected,
            format!(
                "{message}. This is a drift signal: the data was not withdrawn, the page \
                 markup changed and discovery needs updating."
            ),
        ),
        CrawlError::NotText { .. } => ToolFailure::new(ToolErrorKind::UpstreamRejected, message),
        // `NotFound`, not `UpstreamRejected`: the portal did not reject
        // anything, it answered 200 with the wrong page. And deliberately not
        // retryable — the same route will resolve to the same home page.
        CrawlError::SoftNotFound { .. } => ToolFailure::new(ToolErrorKind::NotFound, message)
            .suggesting(
                "Check the slug against the catalogue listing. This portal answers 200 with \
                 its home page for any address it does not recognise, so a wrong slug looks \
                 like a valid page until the route is checked.",
            ),
        CrawlError::BadSelector { .. } | CrawlError::Url(_) => {
            ToolFailure::new(ToolErrorKind::Internal, message)
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for EnvironnementMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerIdentity::new("tn-environnement-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia environment inventories")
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
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        tn_mcp_common::dispatch(
            "tn-environnement-mcp",
            &self.metrics,
            &self.tool_router,
            call,
        )
        .await
    }
}

impl EnvironnementMcpServer {
    /// The tools this server advertises, for introspection and conformance tests.
    ///
    /// Sorted by name, because `ToolRouter::list_all` sorts — a property the
    /// conformance suite pins rather than assumes.
    #[must_use]
    pub fn tool_router_surface(&self) -> Vec<rmcp::model::Tool> {
        self.tool_router.list_all()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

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
