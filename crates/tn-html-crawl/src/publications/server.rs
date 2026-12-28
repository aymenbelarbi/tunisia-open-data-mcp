//! The publications MCP server: four read-only tools over the registry (#571).

use std::collections::HashMap;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Cache, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{
    CacheAge, Caveat, DocumentId, DocumentKind, FieldClass, ResultEnvelope, ServerIdentity,
    ToolErrorKind, ToolFailure, Window, text_caveats,
};
use tn_mcp_security::{Budget, Sanitiser};
use tn_tabular::{IngestLimits, TabularFormat};

use super::finances::{FinancesClient, LayoutError, PublishedFile, SITE, read_series};
use super::registry::{self, PUBLICATIONS, Publication};
use super::table::{Gap, LeftOut, Note, Series, SeriesColumn, TableRow};
use crate::error::CrawlError;

/// The program's name.
const SERVER: &str = "tn-publications-mcp";

/// The publisher's token in a document id and in the answers' provenance.
const FINANCES: &str = "finances";

const INSTRUCTIONS: &str = "\
Tunisia's state budget and public debt, as the Ministry of Finance publishes them: six yearly \
series since 1986, one workbook each, in millions of dinars.

`list_publications` says what each series holds. `read_publication_table` reads one, by default \
its five latest years; `first_year` goes further back. One call answers a usual question.

A year can have up to three columns. `budget_law` is the budget as voted, `amended_budget_law` \
the budget as changed during the year, and `result` what was collected or spent. The ministry \
does not say whether the accounts behind a result are closed, so a recent one can still change. \
A value's cell is its column's letters and its row's number: `BL` and 8 is BL8.

A search in English, French or Arabic finds a series, so there is nothing to translate first. \
The labels in an answer are French, as in the files. Totals, shares and growth rates that the files do not \
name are not computed here.

Current view only: these tools read what the ministry publishes now. They keep no earlier \
versions, and there are no revision, validity-period or as-known-at queries; keep the answer \
envelope if you need to reproduce a result.";

/// How many years are shown when the caller does not say.
const DEFAULT_YEARS: u16 = 5;

/// The row window. The longest of the six series has 27 rows.
const ROWS: Window = Window::new(50, 500);

/// One publication in the list.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PublicationSummary {
    /// Pass to `read_publication_table`.
    pub publication: String,
    /// Who publishes it.
    pub publisher: String,
    /// What it is.
    pub title: String,
    /// The publisher's own title.
    pub title_fr: String,
    /// What its rows are.
    pub holds: String,
    /// The unit of its figures.
    pub unit: String,
    /// The first year with a column. The last is in the table.
    pub first_year: u16,
    /// The publisher's page.
    pub page: String,
    /// Why it cannot be read for now, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withheld: Option<String>,
}

/// The list.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PublicationList {
    /// How many.
    pub count: usize,
    /// The publications.
    pub publications: Vec<PublicationSummary>,
}

/// Columns the answer does not show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ColumnsLeftOut {
    /// How many.
    pub count: usize,
    /// The first year there is. Pass it, or a later one, as `first_year`.
    pub first_year: u16,
}

/// A table of one publication.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PublicationTable {
    /// Which publication.
    pub publication: String,
    /// What it is.
    pub title: String,
    /// The page that links the file.
    pub page: String,
    /// The file's name. Its address is in `source.url`.
    pub file_name: String,
    /// The sheet.
    pub sheet: String,
    /// The unit of every row that names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The columns shown, oldest first.
    pub columns: Vec<SeriesColumn>,
    /// The rows, each with one value per column, under the column's year and status.
    pub rows: Vec<TableRow>,
    /// The notes the file prints under its table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Cells shown as `null` that hold something other than a number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// Numbers of the sheet that no label explains.
    pub left_out: LeftOut,
    /// What is known to be wrong in the publisher's own figures, in the years shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub known_faults: Vec<String>,
    /// Earlier columns that are not shown. Absent when all are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns_left_out: Option<ColumnsLeftOut>,
    /// Rows in this window.
    pub returned: usize,
    /// Rows in the table.
    pub total_rows: usize,
    /// Offset for the next window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
}

/// Arguments for reading a table.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadTableArgs {
    /// Which publication, as `list_publications` names it.
    #[schemars(transform = publication_ids)]
    pub publication: String,
    /// The first year to show. Omitted, the five latest years are shown.
    #[serde(default)]
    #[schemars(range(min = 1950, max = 2100))]
    pub first_year: Option<u16>,
    /// Rows to return, 1–500. Defaults to 50, which holds every table there is.
    #[serde(default)]
    #[schemars(transform = ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Puts the registry's ids in the schema, so that the list has one home.
fn publication_ids(schema: &mut schemars::Schema) {
    schema.insert("enum".to_owned(), registry::ids().into());
}

/// The one argument `search` takes. See `tn_mcp_common::discovery`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PublicationSearchArgs {
    /// Words in French, Arabic or English, such as `masse salariale`, `خدمة الدين` or
    /// `budget deficit`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: String,
}

/// The one argument `fetch` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PublicationFetchArgs {
    /// An `id` from a `search` result, copied exactly.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub id: String,
}

/// The fields of a table that are not the file's own words or numbers (ADR-0001): the year and
/// the status read from a header, and the unit written out.
const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("columns[].year", FieldClass::Transformed),
    ("columns[].status", FieldClass::Transformed),
    ("unit", FieldClass::Transformed),
    ("rows[].unit", FieldClass::Transformed),
    ("rows[].of", FieldClass::Calculated),
];

/// The derived fields `read_publication_table` declares, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, FieldClass)> {
    FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("read_publication_table", *path, *class))
        .collect()
}

/// The publications MCP server.
#[derive(Clone)]
pub struct PublicationsMcpServer {
    finances: Arc<FinancesClient>,
    files: Arc<Cache<PublishedFile>>,
    series: Arc<Cache<Series>>,
    /// Publications not served for now, and why.
    withheld: Arc<HashMap<&'static str, String>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
    /// The advertised tools, computed once and shared by every clone (#479).
    surface: tn_mcp_common::surface::AdvertisedTools,
}

impl std::fmt::Debug for PublicationsMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublicationsMcpServer")
            .finish_non_exhaustive()
    }
}

#[tool_router]
impl PublicationsMcpServer {
    /// Build a server.
    ///
    /// # Errors
    ///
    /// [`CrawlError`] if the HTTP client cannot be built.
    pub fn new() -> Result<Self, CrawlError> {
        let metrics = Arc::new(tn_observability::Metrics::new());
        let observer: Arc<dyn tn_http::TransportObserver> = metrics.clone();
        let finances = FinancesClient::with_config(tn_http::PortalClientConfig {
            observer: Some(observer),
            ..tn_http::PortalClientConfig::default()
        })?;
        Ok(Self::assemble(finances, metrics, Arc::new(SystemClock)))
    }

    /// Build over a client the caller configured itself, such as one for a copy of the
    /// ministry's site on a local socket ([`FinancesClient::over`]).
    #[must_use]
    pub fn over(finances: FinancesClient) -> Self {
        Self::over_with_clock(finances, Arc::new(SystemClock))
    }

    /// As [`over`](Self::over), with the caches aging on `clock`.
    #[doc(hidden)]
    #[must_use]
    pub fn over_with_clock(finances: FinancesClient, clock: Arc<dyn tn_cache::Clock>) -> Self {
        Self::assemble(finances, Arc::new(tn_observability::Metrics::new()), clock)
    }

    fn assemble(
        finances: FinancesClient,
        metrics: Arc<tn_observability::Metrics>,
        clock: Arc<dyn tn_cache::Clock>,
    ) -> Self {
        Self {
            finances: Arc::new(finances),
            files: Arc::new(
                Cache::in_memory_with_clock(presets::crawl_index(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // One entry per publication, each a few tens of kilobytes.
            series: Arc::new(
                Cache::in_memory_with_clock(presets::parsed_files(), clock)
                    .counted_in(Arc::clone(&metrics)),
            ),
            withheld: Arc::new(
                PUBLICATIONS
                    .iter()
                    .filter_map(|p| Some((p.id, p.withheld?.to_owned())))
                    .collect(),
            ),
            metrics,
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
        }
    }

    /// The same server with one more publication withheld, as its registry entry would.
    #[doc(hidden)]
    #[must_use]
    pub fn withholding(mut self, publication: &str, why: &str) -> Self {
        if let Some(found) = registry::find(publication) {
            let mut withheld = (*self.withheld).clone();
            withheld.insert(found.id, why.to_owned());
            self.withheld = Arc::new(withheld);
        }
        self
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// List the publications.
    #[tool(
        name = "list_publications",
        title = "List budget and debt publications",
        annotations(
            title = "List budget and debt publications",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Lists the six yearly budget and debt series this server reads, published \
            by Tunisia's Ministry of Finance: deficit and debt ratios, tax revenue, non-tax \
            revenue, borrowing, expenditure and debt service. Each entry gives what the rows are, \
            the unit, the first year and the ministry's page. The list is this server's own and \
            asks the ministry nothing."
    )]
    pub async fn list_publications(
        &self,
    ) -> Result<Json<ResultEnvelope<PublicationList>>, ToolFailure> {
        let publications: Vec<PublicationSummary> = PUBLICATIONS
            .iter()
            .map(|p| PublicationSummary {
                publication: p.id.to_owned(),
                publisher: p.publisher.to_owned(),
                title: p.title.to_owned(),
                title_fr: p.title_fr.to_owned(),
                holds: p.holds.to_owned(),
                unit: p.unit.to_owned(),
                first_year: p.first_year,
                page: format!("{SITE}{}", p.page),
                withheld: self.withheld.get(p.id).cloned(),
            })
            .collect();
        Ok(Json(ResultEnvelope::for_server(
            PublicationList {
                count: publications.len(),
                publications,
            },
            SERVER,
            SystemClock.now_unix(),
        )))
    }

    /// Read a table.
    #[tool(
        name = "read_publication_table",
        title = "Read a budget or debt table",
        annotations(
            title = "Read a budget or debt table",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Returns one of the ministry's yearly budget or debt tables, as published: \
            for each year the budget law, the amended law where there is one, and the result, with \
            the unit and the cell of every value. Shows the five latest years unless `first_year` \
            is given. A table whose layout is not known is refused with its file's address, not \
            guessed."
    )]
    pub async fn read_publication_table(
        &self,
        Parameters(args): Parameters<ReadTableArgs>,
    ) -> Result<Json<ResultEnvelope<PublicationTable>>, ToolFailure> {
        let publication = registry::find(&args.publication).ok_or_else(|| {
            ToolFailure::invalid_arguments(format!(
                "`{}` is not a publication of this server. It reads: {}.",
                args.publication.trim(),
                registry::ids().join(", ")
            ))
        })?;
        let (file, series, age) = self.series(publication).await?;
        let first = first_column(&series, args.first_year)?;
        Ok(Json(self.table(
            publication,
            &file,
            &series,
            first,
            (args.limit, args.offset),
            age,
        )?))
    }

    // ----------------------------------------- the deep-research two-tool door

    /// Search the publications.
    #[tool(
        name = "search",
        title = "Search budget and debt publications",
        annotations(
            title = "Search budget and debt publications",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `list_publications`, which returns more. Finds the budget and \
            debt series of Tunisia's Ministry of Finance by words in French, Arabic or English. \
            Returns documents with ids that `fetch` reads."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<PublicationSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let (portal, retrieved_at) =
            tn_mcp_common::SearchHit::provenance(FINANCES, SystemClock.now_unix());
        let results = registry::search(&args.query)
            .into_iter()
            .filter_map(|p| {
                Some(tn_mcp_common::SearchHit {
                    id: document_id(p)?.to_string(),
                    title: p.title.to_owned(),
                    text: format!(
                        "{} Yearly since {}, in {}. {}.",
                        p.holds, p.first_year, p.unit, p.publisher
                    ),
                    url: Some(format!("{SITE}{}", p.page)),
                    terms: tn_mcp_common::terms::SourceTerms::for_portal(FINANCES),
                    portal: portal.clone(),
                    retrieved_at: retrieved_at.clone(),
                })
            })
            .collect();
        Ok(Json(
            tn_mcp_common::SearchHits::of(results).hinting_for(&args.query),
        ))
    }

    /// Read one publication named by a `search` id.
    #[tool(
        name = "fetch",
        title = "Fetch a budget or debt table",
        annotations(
            title = "Fetch a budget or debt table",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one publication returned by `search`, as text with its five latest \
            years. Takes an `id` from a `search` result, copied exactly. An id that was guessed \
            is refused."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<PublicationFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        let id = DocumentId::parse(&args.id)?;
        if id.portal() != FINANCES || id.kind() != tn_mcp_common::DocumentKind::Sheet {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{id}` does not name a document on this server, which serves \
                 `{FINANCES}:sheet:<series>`. Ids come from this server's own `search` results."
            )));
        }
        let publication = PUBLICATIONS
            .iter()
            .find(|p| document_id(p).is_some_and(|known| known == id))
            .ok_or_else(|| id.not_issued("it names no publication"))?;
        let table = self
            .read_publication_table(Parameters(ReadTableArgs {
                publication: publication.id.to_owned(),
                first_year: None,
                limit: Some(ROWS.max_size()),
                offset: None,
            }))
            .await?
            .0;
        Ok(Json(document(&id, &table)))
    }

    /// The file and the figures of a publication, from the caches or the ministry, with the age
    /// of the older of the two.
    async fn series(
        &self,
        publication: &'static Publication,
    ) -> Result<(Arc<PublishedFile>, Arc<Series>, CacheAge), ToolFailure> {
        let page = self
            .finances
            .page(publication.page)
            .map_err(|e| failure(&e))?;
        if let Some(why) = self.withheld.get(publication.id) {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!("`{}` is not served for now: {why}", publication.id),
            )
            .suggesting(format!("The ministry's page has the file: {page}")));
        }

        let name = publication.id.replace('/', "-");
        let key = tn_mcp_common::cache_key(&format!("publication-file-{name}"))?;
        let client = Arc::clone(&self.finances);
        let metrics = Arc::clone(&self.metrics);
        let at = page.clone();
        tn_mcp_common::progress::phase("finding the ministry's file");
        let file = self
            .files
            .get_or_refresh(&key, || async move {
                client
                    .find(&at, publication.file_word)
                    .await
                    .map_err(|error| {
                        crate::mcp::signal_shape_change(&error, at.as_str(), &metrics);
                        let failed = failure(&error);
                        // The page is what a person can open to see for themselves.
                        match failed.suggestion() {
                            Some(_) => failed,
                            None => failed.suggesting(format!("The ministry's page is {at}")),
                        }
                    })
            })
            .await?;
        let file_age = CacheAge::new(file.freshness.age(), file.freshness.is_stale());
        let file = file.value;

        // The address is part of the key: a new file is read at once.
        let key = tn_mcp_common::cache_key(&format!(
            "publication-{name}-{}",
            tn_tabular::sheet_key(file.url.as_str())
        ))?;
        let client = Arc::clone(&self.finances);
        let metrics = Arc::clone(&self.metrics);
        let url = file.url.clone();
        tn_mcp_common::progress::phase("downloading and parsing the workbook");
        let series = self
            .series
            .get_or_refresh_remembering(
                &key,
                || async move {
                    let format = url
                        .path()
                        .rsplit_once('.')
                        .and_then(|(_, extension)| TabularFormat::parse(extension).ok())
                        .unwrap_or(TabularFormat::Xls);
                    let mut held = tn_mcp_common::admission::process().hold_file().await?;
                    let bytes = client.download(&url).await.map_err(|e| failure(&e))?;
                    held.holding(bytes.len());
                    let grid = tn_mcp_common::off_the_workers("parsing the workbook", move || {
                        let _held = held;
                        tn_tabular::isolation::read_grid_isolated(
                            &bytes,
                            format,
                            &IngestLimits::default(),
                            None,
                        )
                    })
                    .await?;
                    if grid.truncated {
                        return Err(unknown_layout("the sheet is longer than is read", &url));
                    }
                    read_series(&grid).map_err(|error: LayoutError| {
                        tn_observability::DriftSignal::SelectorMatchedNothing {
                            page: url.to_string(),
                            selector: error.what.chars().take(200).collect(),
                            expected: 1,
                            found: 0,
                        }
                        .emit(&metrics);
                        unknown_layout(&error.to_string(), &url)
                    })
                },
                |failed: &ToolFailure| failed.kind() == ToolErrorKind::UnsupportedResource,
            )
            .await?;
        let age = file_age.older(CacheAge::new(
            series.freshness.age(),
            series.freshness.is_stale(),
        ));
        Ok((file, series.value, age))
    }

    /// The answer: the columns from `first` on and a window of the rows, with every text of the
    /// file cleaned.
    fn table(
        &self,
        publication: &Publication,
        file: &PublishedFile,
        series: &Series,
        first: usize,
        (limit, offset): (Option<u32>, Option<u32>),
        age: CacheAge,
    ) -> Result<ResultEnvelope<PublicationTable>, ToolFailure> {
        let mut clean = Sanitiser::new(Budget::default());
        let offset = offset.unwrap_or(0) as usize;
        let columns: Vec<SeriesColumn> = series
            .columns
            .iter()
            .skip(first)
            .map(|column| SeriesColumn {
                label: clean.text(&column.label),
                ..column.clone()
            })
            .collect();
        let keys: Vec<String> = columns.iter().map(SeriesColumn::key).collect();
        let rows: Vec<TableRow> =
            tn_mcp_common::slice_page(&series.rows, offset, ROWS.resolve_usize(limit))?
                .iter()
                .map(|row| TableRow {
                    number: clean.optional(row.number.as_deref()),
                    label: clean.text(&row.label),
                    at: row.at,
                    unit: row.unit.clone(),
                    of: row.of,
                    values: keys
                        .iter()
                        .cloned()
                        .zip(row.values.iter().skip(first).copied())
                        .collect(),
                })
                .collect();
        let shown = |cell: &str| {
            columns.iter().any(|column| {
                cell.strip_prefix(column.at.as_str())
                    .and_then(|row| row.parse::<usize>().ok())
                    .is_some_and(|at| rows.iter().any(|row| row.at == at))
            })
        };
        let returned = rows.len();
        let total_rows = series.rows.len();
        let data = PublicationTable {
            publication: publication.id.to_owned(),
            title: publication.title.to_owned(),
            page: self
                .finances
                .page(publication.page)
                .map_err(|e| failure(&e))?
                .to_string(),
            file_name: clean.text(&file.name),
            sheet: clean.text(&series.sheet),
            unit: series.unit.clone(),
            notes: series
                .notes
                .iter()
                .map(|note| Note {
                    mark: note.mark.clone(),
                    text: clean.text(&note.text),
                    cells: note.cells.clone(),
                })
                .collect(),
            gaps: series
                .gaps
                .iter()
                .filter(|gap| shown(&gap.at))
                .cloned()
                .collect(),
            left_out: series.left_out.clone(),
            known_faults: publication
                .known_faults
                .iter()
                .filter(|(year, _)| columns.iter().any(|column| column.year == *year))
                .map(|(_, fault)| (*fault).to_owned())
                .collect(),
            columns_left_out: series.columns.first().filter(|_| first > 0).map(|column| {
                ColumnsLeftOut {
                    count: first,
                    first_year: column.year,
                }
            }),
            columns,
            rows,
            returned,
            total_rows,
            next_offset: tn_mcp_common::next_offset(offset, returned, total_rows),
        };
        Ok(ResultEnvelope::from_cache(
            data,
            FINANCES,
            tn_mcp_security::redact_url(&file.url),
            SystemClock.now_unix(),
            age,
        )
        .with_caveats(text_caveats(&clean))
        .with_field_classes(FIELD_CLASSES))
    }
}

/// The position of the first column to show.
fn first_column(series: &Series, first_year: Option<u16>) -> Result<usize, ToolFailure> {
    let latest = series.columns.last().map_or(0, |column| column.year);
    let wanted = first_year.unwrap_or_else(|| latest.saturating_sub(DEFAULT_YEARS - 1));
    series
        .columns
        .iter()
        .position(|column| column.year >= wanted)
        .ok_or_else(|| {
            ToolFailure::invalid_arguments(format!(
                "`first_year` {wanted} is after the last column, which is for {latest}."
            ))
        })
}

/// The id `search` gives a publication: `finances:sheet:tax-revenue`.
fn document_id(publication: &Publication) -> Option<DocumentId> {
    let (publisher, series) = publication.id.split_once('/')?;
    DocumentId::new(publisher, DocumentKind::Sheet, series).ok()
}

/// A table as text, one row a line, for a client that reads documents.
fn document(
    id: &DocumentId,
    table: &ResultEnvelope<PublicationTable>,
) -> tn_mcp_common::FetchedDocument {
    let data = &table.data;
    let mut text = data.title.clone();
    if let Some(unit) = &data.unit {
        text.push_str(", in ");
        text.push_str(unit);
    }
    text.push_str("\n\nrow | label | values by year and status");
    for row in &data.rows {
        let about = row
            .of
            .and_then(|at| data.rows.iter().find(|other| other.at == at));
        text.push_str(&format!("\n{} | ", row.at));
        if let Some(about) = about {
            text.push_str(&about.label);
            text.push_str(": ");
        }
        text.push_str(&row.label);
        if let Some(unit) = &row.unit {
            text.push_str(&format!(" ({unit})"));
        }
        for (key, value) in &row.values {
            let value = value.map_or_else(|| "empty".to_owned(), |value| value.to_string());
            text.push_str(&format!(" | {key}: {value}"));
        }
    }
    for note in &data.notes {
        text.push_str(&format!("\n{} {}", note.mark, note.text));
    }

    let mut caveats: Vec<String> = table.caveats.iter().map(Caveat::describe).collect();
    caveats.extend(data.known_faults.iter().cloned());
    if let Some(left_out) = &data.columns_left_out {
        caveats.push(format!(
            "{} earlier columns, from {}, are not in this text; `read_publication_table` reads \
             them with `first_year`",
            left_out.count, left_out.first_year
        ));
    }
    tn_mcp_common::FetchedDocument::new(tn_mcp_common::FetchedParts {
        id: id.to_string(),
        title: data.title.clone(),
        text,
        url: table.source.url.clone(),
        metadata: Some(tn_mcp_common::DocumentMetadata {
            portal: FINANCES.to_owned(),
            retrieved_at: table.source.retrieved_at.clone(),
            terms: table.source.terms.clone(),
            caveats,
        }),
    })
}

/// No figure, the place that does not fit, and where the file is.
fn unknown_layout(what: &str, url: &url::Url) -> ToolFailure {
    let what = Sanitiser::new(Budget::default()).text(what);
    ToolFailure::new(
        ToolErrorKind::UnsupportedResource,
        format!("the workbook does not have the layout this reader knows: {what}"),
    )
    .suggesting(format!(
        "No figure is returned, because one under the wrong year looks like a right one. The \
         file itself is at {}",
        tn_mcp_security::redact_url(url)
    ))
}

fn failure(error: &CrawlError) -> ToolFailure {
    crate::mcp::to_failure(error, "`list_publications` gives the ministry's pages.")
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PublicationsMcpServer {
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
        ServerIdentity::new(SERVER, env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia budget and debt publications")
            .with_description("Read-only access to the yearly budget and public debt series of the Tunisian Ministry of Finance.")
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
        let answered =
            tn_mcp_common::dispatch(SERVER, &self.metrics, &self.tool_router, call).await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

impl PublicationsMcpServer {
    /// The tools this server advertises, for introspection and conformance tests.
    ///
    /// Sorted by name, because `ToolRouter::list_all` sorts — a property the
    /// conformance suite pins rather than assumes.
    ///
    /// Five servers carry this method with identical bodies, and it is left that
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
