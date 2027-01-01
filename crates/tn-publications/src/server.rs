//! The publications MCP server: six read-only tools over the registry (#571, #577, #578).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{ByteBudget, Cache, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{
    CacheAge, Caveat, DocumentId, DocumentKind, FieldClass, ResultEnvelope, ServerIdentity,
    ToolErrorKind, ToolFailure, Window, text_caveats,
};
use tn_mcp_security::{Budget, Sanitiser};
use tn_tabular::{IngestLimits, PdfText, TabularFormat};

use super::finances::{LayoutError, read_series};
use super::find::{in_arabic, names_with, pages_with};
use super::issues::{self, Entry, Issue, Kind, ListPage, Period, month_id};
use super::layouts::Table;
use super::publisher::{PublishedFile, Publisher, PublisherClient};
use super::registry::{self, Document, PUBLICATIONS, Publication, Reader, Reports, Source};
use super::report_table::{Month, Refused, Why};
use super::table::{
    Gap, LeftOut, LeftOutRow, LeftOutValue, Note, Series, SeriesColumn, SeriesRow, TableRow,
};
use tn_html_crawl::CrawlError;

/// The program's name.
const SERVER: &str = "tn-publications-mcp";

const INSTRUCTIONS: &str = "\
Tunisia's state budget, public debt, energy, wholesale food prices and rainfall, as three public \
bodies publish them on their own sites. From the Ministry of Finance, tables in millions of dinars: six yearly series since 1986, and \
`finances/monthly-budget`, the bulletin of each month since 2018; and as text the finance laws \
since 2001, the half-yearly budget reports and the debt brochures. From the ministry of energy: \
`energiemines/monthly-report` since 2017, its main tables and all of it as text, and \
`energiemines/annual-balance`, the energy balance of each year since 2010. From the agriculture \
observatory: `onagri/wholesale-prices`, the price of fruit, vegetables and fish in a month at the \
wholesale market near Tunis, for most months since July 2021, and `onagri/daily-rainfall`, the rain \
of a day, a month and a season at each station and in each region, for most days since July 2014.

`list_publications` says what each holds. `read_publication_table` reads one: a yearly series, by \
default its five latest years, or one `table` of the report of a month, by default the newest. \
Pass `issue` as `2025-11` for the figures to the end of November 2025, and `find` for one row by its \
name, as the file writes it: `TVA`, `خوخ`, `جندوبة`. One call answers a usual question. For a full year, the yearly series are the better source.

A year can have up to three columns. `budget_law` is the budget as voted, `amended_budget_law` \
the budget as changed during the year, and `result` what was collected or spent. The ministry \
does not say whether the accounts behind a result are closed, so a recent one can still change. \
`provisional` is what the ministry itself calls provisional; every figure since January is. A \
later bulletin often corrects it. A month's own figure is not printed: the columns run from \
January.

In a workbook a value's cell is its column's letters and its row's number: `BL` and 8 is BL8. A \
bulletin is a PDF: the answer names its page and gives each row as printed. A figure that does not \
agree with the totals beside it is left out and named in `left_out`.

`read_publication_text` returns pages of a law, a report, a brochure or a bulletin. Quote it with \
the page. The finance law of a year is voted the December before: ask for `2027`, not `2026-12`.

In the energy report of a month every figure runs from January to that month, beside the same months \
of the year before. The deficit is in its table `balance`, twice: with and without the royalty in \
gas. `ktep-pci` is a thousand tonnes of oil equivalent. Imports and exports are in `trade-value`, \
in dinars, `trade-energy` and `trade-tonnes`. The other tables are `crude-oil`, `gas`, `gas-demand`, \
`petroleum-products`, `electricity` and `electricity-sales`. For the rest pass `find` with a French word, such as \
`prix du brent` or `raffinage`, to `read_publication_text`.

Who used energy in a year, by sector and form of energy, is in `energiemines/annual-balance`: pass the \
year as `issue`, such as `2025`. A row names its use and a value its form of energy, in `ktep`. An \
empty cell is not listed.

Products of `onagri/wholesale-prices` are named in Arabic, as the file spells them: peaches are `خوخ`. \
Prices are in millimes per kilogram, a thousand to the dinar, and are what traders pay at one market, \
not what a shop asks. Say which month they are for: the newest can be some months old. A month and \
the same month a year before can be compared within a file, not between files: the observatory \
changes the older figure.

A report of `onagri/daily-rainfall` is named by its day, `issue` as `2026-12-25`, and counts the rain \
to 7 that morning: for the rain of 24 December ask for the 25th. A full report has the tables \
`regions`, with the whole country, and `stations`, with the month and the season so far beside the \
usual rain; without `issue` the newest full one is read. Each column says the days it counts. Most \
reports of 2026 are only a list of the last 24 hours: read those with `read_publication_text`. One \
that cannot be read is refused: then try the days around it. Ten lists of 2026 print `خ` for `ط`: \
`خبربة` is `طبربة`.

A search in English, French or Arabic finds a table, so there is nothing to translate first. \
Totals, shares and growth rates that the files do not name are not computed here.

Current view only: these tools read what a publisher has on its site now. They keep no earlier \
versions, and there are no revision, validity-period or as-known-at queries; keep the answer \
envelope if you need to reproduce a result.";

/// How many years are shown when the caller does not say.
const DEFAULT_YEARS: u16 = 5;

/// The row window. The longest of the six series has 27 rows, and the stations of a rainfall report
/// 144.
const ROWS: Window = Window::new(50, 500);

/// How many of the newest daily reports are opened to find one that has the table. Of the 65
/// reports from 16 August to 28 December 2026, 59 had one within six, themselves included.
const DAYS_OPENED: usize = 6;

/// The most pages of the ministry's list that one call reads. There were 19 on 2026-12-28, ten
/// documents each.
const LIST_PAGES: usize = 30;

/// The window of issues. Twelve is a year.
const ISSUES: Window = Window::new(12, 200);

/// The window of pages of a text. Ten pages of a finance law are some 30,000 characters.
const TEXT_PAGES: Window = Window::new(3, 10);

/// The most pages of a document that are read. The longest of the ministry's laws, reports and
/// brochures of 2023 to 2026 had 184.
const MAX_TEXT_PAGES: usize = 1_000;

/// One table of a publication that has several.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TableSummary {
    /// Pass to `read_publication_table` as `table`.
    pub table: String,
    /// What it is.
    pub title: String,
}

/// One publication in the list.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PublicationSummary {
    /// Pass to the tool that `read_with` names.
    pub publication: String,
    /// The tool that reads it.
    pub read_with: String,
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
    /// How often it comes out.
    pub how_often: HowOften,
    /// The first year with a column, or with a document.
    pub first_year: u16,
    /// Its tables, when it has more than one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<TableSummary>,
    /// The publisher's page.
    pub page: String,
    /// What to know about the whole of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Why it cannot be read for now, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withheld: Option<String>,
}

/// How often a publication comes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HowOften {
    /// One file with a column for each year, or one document a year.
    Yearly,
    /// Two documents a year.
    HalfYearly,
    /// One file a month.
    Monthly,
    /// One file for most days.
    Daily,
}

/// One issue of a publication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct IssueSummary {
    /// Pass it as `issue` to the tool that reads the publication.
    pub issue: String,
    /// The publisher's title.
    pub title: String,
    /// The first day it covers.
    pub period_start: String,
    /// The last day it covers.
    pub period_end: String,
    /// Where the file is, or the page that links it.
    pub file: String,
    /// Earlier uploads with the same title. They were not compared with the file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also_at: Vec<String>,
    /// Whether `read_publication_table` reads it. `read_publication_text` reads every issue.
    pub read_as_tables: bool,
    /// Whether a later upload covers the same period. That one is read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
}

/// The issues of a publication.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PublicationIssues {
    /// Which publication.
    pub publication: String,
    /// The publisher's page.
    pub page: String,
    /// The issues, the latest upload first.
    pub issues: Vec<IssueSummary>,
    /// Issues in this window.
    pub returned: usize,
    /// How many there are. Absent when the publisher's list was not read to its end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
    /// Offset for the next window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
}

/// What the pages read so far of a publication's list hold.
struct Listed {
    issues: Vec<Issue>,
    /// What is wrong with the list, when a document's title names no period.
    undated: Option<Caveat>,
    /// Whether the list was read to its end.
    whole: bool,
    /// The age of the oldest page.
    age: CacheAge,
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
    /// Which of its tables, when it has several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// Which issue, for a publication of the month.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueSummary>,
    /// The page that links the file.
    pub page: String,
    /// The file's name. Its address is in `source.url`.
    pub file_name: String,
    /// The sheet of a workbook, or the page of a PDF.
    pub sheet: String,
    /// The unit of every row that names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The columns shown, oldest first.
    pub columns: Vec<SeriesColumn>,
    /// The rows, each with one value per column, under the column's year and status.
    pub rows: Vec<TableRow>,
    /// What to know before a figure is used, when the file does not say it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The notes the file prints under its table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Cells shown as `null` that hold something other than a number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// Numbers of the sheet that no label explains, and figures of a PDF that failed a check.
    pub left_out: LeftOut,
    /// What is known to be wrong in the publisher's own figures, in the years shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub known_faults: Vec<String>,
    /// Earlier columns that are not shown. Absent when all are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns_left_out: Option<ColumnsLeftOut>,
    /// Rows in this window.
    pub returned: usize,
    /// Rows in the table, or with `find` those that were found.
    pub total_rows: usize,
    /// Offset for the next window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
}

/// A page of a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PageText {
    /// The page of the file, counted from 1. The number printed on it can be another.
    pub number: u32,
    /// Its text.
    pub text: String,
}

/// Some pages of one document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PublicationText {
    /// Which publication.
    pub publication: String,
    /// What it is.
    pub title: String,
    /// Which document of it.
    pub issue: IssueSummary,
    /// The publisher's page that links the file.
    pub page: String,
    /// What to know about the publication.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// With `find`: every page that has the words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found_on: Option<Vec<u32>>,
    /// The pages asked for.
    pub pages: Vec<PageText>,
    /// Pages in this answer.
    pub returned: usize,
    /// Pages in the document.
    pub total_pages: usize,
    /// `from_page` for the next window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_page: Option<u32>,
}

/// Arguments for reading the text of a document.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadTextArgs {
    /// Which publication, as `list_publications` names it.
    #[schemars(transform = text_ids)]
    pub publication: String,
    /// Which document: a year such as `2027` for a finance law, `2021-amending` for the law that
    /// amended it, `2025` for an energy balance and `2025-report` for the report on it; a month
    /// such as `2024-12` for the others. Omitted, the newest is read.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub issue: Option<String>,
    /// Words to look for, in the language of the document (most laws are in Arabic): a subject, or
    /// `الفصل` and the number of an article. Only pages that have them are returned.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub find: Option<String>,
    /// First page to read, counted from 1. Defaults to 1.
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub from_page: Option<u32>,
    /// Pages to return, 1–10. Defaults to 3.
    #[serde(default)]
    #[schemars(transform = TEXT_PAGES.schema())]
    pub pages: Option<u32>,
}

/// Arguments for reading a table.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadTableArgs {
    /// Which publication, as `list_publications` names it.
    #[schemars(transform = table_publication_ids)]
    pub publication: String,
    /// The month a report runs to, as `2025-11`: its figures are those from January. For a yearly
    /// energy balance, its year; for food prices, the month they are of; for rainfall, the day of the
    /// report, as `2026-12-25`. Omitted, the newest is read.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub issue: Option<String>,
    /// Which table of a monthly report. Omitted, `balance`: the totals, and the deficit of the
    /// budget or of energy. For rainfall `regions`, the default, or `stations`. A yearly energy
    /// balance and a month of food prices have one table.
    #[serde(default)]
    #[schemars(transform = table_ids)]
    pub table: Option<String>,
    /// The first year to show of a yearly series. Omitted, the five latest years are shown.
    #[serde(default)]
    #[schemars(range(min = 1950, max = 2100))]
    pub first_year: Option<u16>,
    /// Only the rows with these words in their name, as the table writes it: `جندوبة`, `TVA`. Omitted, all.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub find: Option<String>,
    /// Rows to return, 1–500. Defaults to 50, which holds every table but `stations`.
    #[serde(default)]
    #[schemars(transform = ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Arguments for listing issues.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListIssuesArgs {
    /// Which publication, as `list_publications` names it. The yearly series have no issues.
    #[schemars(transform = issue_ids)]
    pub publication: String,
    /// Only the issues that end in this year. The publisher's whole list is then read.
    #[serde(default)]
    #[schemars(range(min = 1950, max = 2100))]
    pub year: Option<u16>,
    /// Issues to return, 1–200. Defaults to 12.
    #[serde(default)]
    #[schemars(transform = ISSUES.schema())]
    pub limit: Option<u32>,
    /// Issues to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Puts the registry's tables in the schema.
fn table_ids(schema: &mut schemars::Schema) {
    // Two publications have a `balance`.
    let mut ids: Vec<&str> = Vec::new();
    for (_, table) in registry::documents() {
        if let Some(table) = table.filter(|table| !ids.contains(&table.id)) {
            ids.push(table.id);
        }
    }
    schema.insert("enum".to_owned(), ids.into());
}

/// Puts the ids with tables in the schema, so that the list has one home.
fn table_publication_ids(schema: &mut schemars::Schema) {
    schema.insert(
        "enum".to_owned(),
        registry::ids(Publication::has_tables).into(),
    );
}

/// The same for the ids with issues.
fn issue_ids(schema: &mut schemars::Schema) {
    schema.insert(
        "enum".to_owned(),
        registry::ids(|publication| publication.kind().is_some()).into(),
    );
}

/// The same for the ids whose files have pages.
fn text_ids(schema: &mut schemars::Schema) {
    schema.insert(
        "enum".to_owned(),
        registry::ids(Publication::has_pages).into(),
    );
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

/// The same for a table of a monthly report. Its labels are pinned: the ministry's French spelled out,
/// with the parent's name where the page repeats a label, and the English beside it.
const REPORT_FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("columns[].year", FieldClass::Transformed),
    ("columns[].months", FieldClass::Transformed),
    ("columns[].status", FieldClass::Transformed),
    ("unit", FieldClass::Transformed),
    ("rows[].label", FieldClass::Transformed),
    ("rows[].unit", FieldClass::Transformed),
    ("rows[].of", FieldClass::Calculated),
    ("issue.period_start", FieldClass::Transformed),
    ("issue.period_end", FieldClass::Transformed),
];

/// The fields of a list of issues that are not the page's own words.
const ISSUE_FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("issues[].issue", FieldClass::Transformed),
    ("issues[].period_start", FieldClass::Transformed),
    ("issues[].period_end", FieldClass::Transformed),
];

/// The fields of a text that are not the file's or the page's own words.
const TEXT_FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("issue.issue", FieldClass::Transformed),
    ("issue.period_start", FieldClass::Transformed),
    ("issue.period_end", FieldClass::Transformed),
];

/// The derived fields the tools declare, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, FieldClass)> {
    let tables: BTreeMap<&str, FieldClass> = FIELD_CLASSES
        .iter()
        .chain(REPORT_FIELD_CLASSES)
        .copied()
        .collect();
    let issues = ISSUE_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("list_publication_issues", *path, *class));
    let texts = TEXT_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("read_publication_text", *path, *class));
    issues
        .chain(texts)
        .chain(
            tables
                .into_iter()
                .map(|(path, class)| ("read_publication_table", path, class)),
        )
        .collect()
}

/// The tables of one report, each read or refused, by the table's id.
type ReadReport = BTreeMap<String, Result<Series, Refused>>;

/// What an answer is made from.
struct Read<'a> {
    publication: &'static Publication,
    file: &'a PublishedFile,
    series: &'a Series,
    /// For a bulletin: which, and which of its tables.
    of: Option<(&'a Issue, &'static Table)>,
    age: CacheAge,
}

/// The publications MCP server.
#[derive(Clone)]
pub struct PublicationsMcpServer {
    clients: Arc<[PublisherClient]>,
    files: Arc<Cache<PublishedFile>>,
    series: Arc<Cache<Series>>,
    lists: Arc<Cache<ListPage>>,
    reports: Arc<Cache<ReadReport>>,
    documents: Arc<Cache<PdfText>>,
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
        let clients = Publisher::ALL
            .into_iter()
            .map(|publisher| {
                let config = tn_http::PortalClientConfig {
                    observer: Some(Arc::clone(&observer)),
                    ..tn_http::PortalClientConfig::default()
                };
                PublisherClient::with_config(publisher, config)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::assemble(clients, metrics, Arc::new(SystemClock)))
    }

    /// Build over clients the caller configured itself, such as one for a copy of a publisher's
    /// site on a local socket ([`PublisherClient::over`]). The publications of a publisher
    /// without a client cannot be read.
    #[must_use]
    pub fn over(clients: impl IntoIterator<Item = PublisherClient>) -> Self {
        Self::over_with_clock(clients, Arc::new(SystemClock))
    }

    /// As [`over`](Self::over), with the caches aging on `clock`.
    #[doc(hidden)]
    #[must_use]
    pub fn over_with_clock(
        clients: impl IntoIterator<Item = PublisherClient>,
        clock: Arc<dyn tn_cache::Clock>,
    ) -> Self {
        let clients = clients.into_iter().collect();
        Self::assemble(clients, Arc::new(tn_observability::Metrics::new()), clock)
    }

    fn assemble(
        clients: Vec<PublisherClient>,
        metrics: Arc<tn_observability::Metrics>,
        clock: Arc<dyn tn_cache::Clock>,
    ) -> Self {
        Self {
            clients: clients.into(),
            files: Arc::new(
                Cache::in_memory_with_clock(presets::crawl_index(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // One entry per publication, each a few tens of kilobytes.
            series: Arc::new(
                Cache::in_memory_with_clock(presets::parsed_files(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // One entry per page of the ministry's list: 19 on 2026-12-28.
            lists: Arc::new(
                Cache::in_memory_with_clock(presets::crawl_index(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // One entry per report asked for: a bulletin is some 40 kB as text.
            reports: Arc::new(
                Cache::in_memory_with_clock(presets::parsed_files(), Arc::clone(&clock))
                    .counted_in(Arc::clone(&metrics)),
            ),
            // One entry per document asked for, under a megabyte as text.
            documents: Arc::new(
                Cache::in_memory_within_with_clock(
                    presets::parsed_files(),
                    ByteBudget::new(presets::PARSED_FILES_BYTES, PdfText::approximate_bytes),
                    clock,
                )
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
        title = "List budget, debt, energy, food price and rainfall publications",
        annotations(
            title = "List budget, debt, energy, food price and rainfall publications",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Lists what this server reads from the sites of Tunisia's ministries of \
            finance and of energy and of its agriculture observatory. As tables: six yearly series since 1986 (deficit and debt \
            ratios, tax revenue, non-tax revenue, borrowing, expenditure, debt service), the \
            monthly budget bulletin since 2018, the main tables of the monthly energy report, \
            yearly energy balances, monthly wholesale food prices and rainfall by region and station. As \
            text: finance laws, half-yearly budget reports, debt brochures, the whole energy report \
            and the rainfall reports. Each entry gives what it holds, the tool that reads it, the \
            unit, the first year and the publisher's page. The list asks the publishers nothing."
    )]
    pub async fn list_publications(
        &self,
    ) -> Result<Json<ResultEnvelope<PublicationList>>, ToolFailure> {
        let publications: Vec<PublicationSummary> = PUBLICATIONS
            .iter()
            .map(|p| PublicationSummary {
                publication: p.id.to_owned(),
                read_with: if p.has_tables() {
                    "read_publication_table"
                } else {
                    "read_publication_text"
                }
                .to_owned(),
                publisher: p.publisher.to_string(),
                title: p.title.to_owned(),
                title_fr: p.title_fr.to_owned(),
                holds: p.holds.to_owned(),
                unit: p.unit.to_owned(),
                how_often: match p.kind() {
                    None => HowOften::Yearly,
                    Some(kind) => match kind {
                        Kind::FinanceLaw | Kind::EnergyBalance => HowOften::Yearly,
                        Kind::HalfYearReport => HowOften::HalfYearly,
                        Kind::Bulletin
                        | Kind::DebtBrochure
                        | Kind::EnergyReport
                        | Kind::MarketPrices => HowOften::Monthly,
                        Kind::DailyRainfall => HowOften::Daily,
                    },
                },
                first_year: p.first_year,
                tables: p
                    .tables()
                    .iter()
                    .map(|table| TableSummary {
                        table: table.id.to_owned(),
                        title: table.title_en.to_owned(),
                    })
                    .collect(),
                page: format!("{}{}", p.publisher.site(), p.page),
                note: p.note.map(str::to_owned),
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

    /// List the issues of a publication.
    #[tool(
        name = "list_publication_issues",
        title = "List the issues of a publication",
        annotations(
            title = "List the issues of a publication",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Lists the documents of a publication, the latest first: monthly \
            bulletins, finance laws, half-yearly reports, debt brochures, energy reports, energy \
            balances, months of food prices or days of rainfall, each with its period, its title and \
            its file. To read one you can name, call the reading tool with `issue` at once. The \
            finance ministry has no search, so `year` reads its whole list, which can take half a \
            minute the first time. Rainfall is listed one year at a time."
    )]
    pub async fn list_publication_issues(
        &self,
        Parameters(args): Parameters<ListIssuesArgs>,
    ) -> Result<Json<ResultEnvelope<PublicationIssues>>, ToolFailure> {
        let publication = known(&args.publication)?;
        let Some(kind) = publication.kind() else {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{}` is one file with a column for each year, so it has no issues. Read it with \
                 `read_publication_table`.",
                publication.id
            )));
        };
        let offset = args.offset.unwrap_or(0) as usize;
        let limit = ISSUES.resolve_usize(args.limit);
        let in_order = kind.is_listed_in_order();
        let (
            Listed {
                mut issues,
                undated,
                whole,
                age,
            },
            year,
        ) = if kind.is_daily() {
            self.reports_of_a_year(publication, kind, args.year).await?
        } else {
            let enough =
                |issues: &[Issue]| in_order && args.year.is_none() && issues.len() > offset + limit;
            (self.issues(publication, kind, enough).await?, args.year)
        };
        let of_the_year = |issue: &&Issue| year.is_none_or(|year| issue.period.last.year == year);
        if !in_order {
            issues.sort_by_key(|issue| std::cmp::Reverse(issue.period));
        }
        let issues: Vec<Issue> = issues.iter().filter(of_the_year).cloned().collect();
        let mut clean = Sanitiser::new(Budget::default());
        let shown: Vec<IssueSummary> = tn_mcp_common::slice_page(&issues, offset, limit)?
            .iter()
            .map(|issue| summary(publication, issue, &mut clean))
            .collect();
        let returned = shown.len();
        let page = self.page(publication)?;
        let data = PublicationIssues {
            publication: publication.id.to_owned(),
            page: page.to_string(),
            issues: shown,
            returned,
            total: whole.then_some(issues.len()),
            next_offset: tn_mcp_common::next_offset(offset, returned, issues.len()),
        };
        Ok(Json(
            ResultEnvelope::from_cache(
                data,
                publication.publisher.token(),
                page.to_string(),
                SystemClock.now_unix(),
                age,
            )
            .with_caveats(text_caveats(&clean))
            .with_caveats(undated)
            .with_caveats(year.filter(|_| args.year.is_none()).map(|year| {
                Caveat::PartialCoverage {
                    detail: format!(
                        "only the reports of {year} are listed, the year of the newest; pass \
                         `year` for those of another"
                    ),
                }
            }))
            .with_field_classes(ISSUE_FIELD_CLASSES),
        ))
    }

    /// Read a table.
    #[tool(
        name = "read_publication_table",
        title = "Read a budget, debt, energy, food price or rainfall table",
        annotations(
            title = "Read a budget, debt, energy, food price or rainfall table",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Returns one budget, debt, energy, food price or rainfall table as it is published, with the \
            unit and the place of every value. A yearly series has for each year the budget law, \
            the amended law where there is one, and the result; the five latest years are shown \
            unless `first_year` is given. `finances/monthly-budget` and \
            `energiemines/monthly-report` have tables chosen by `table`, with the figures from \
            January to the end of the month `issue` names, or of the newest month. \
            `energiemines/annual-balance` is the year `issue` names, with a column for each form \
            of energy, `onagri/wholesale-prices` the month it names, and `onagri/daily-rainfall` the report \
            of its day, by region or by station. A table whose layout is not known is refused with its file's address, not \
            guessed."
    )]
    pub async fn read_publication_table(
        &self,
        Parameters(args): Parameters<ReadTableArgs>,
    ) -> Result<Json<ResultEnvelope<PublicationTable>>, ToolFailure> {
        let publication = known(&args.publication)?;
        self.not_withheld(publication)?;
        let window = Wanted {
            find: args
                .find
                .as_deref()
                .filter(|words| !words.trim().is_empty()),
            limit: args.limit,
            offset: args.offset,
        };
        let word = match publication.source {
            Source::Workbook(word) => word,
            Source::Texts(kind) => {
                return Err(ToolFailure::invalid_arguments(format!(
                    "`{}` is read as text, not as tables: call `read_publication_text`. The \
                     tables of this server are in {}.",
                    publication.id,
                    registry::ids(Publication::has_tables).join(", ")
                ))
                .suggesting(format!(
                    "`list_publication_issues` lists each {}.",
                    kind.noun()
                )));
            }
            Source::Reports(reports) => {
                if args.first_year.is_some() {
                    return Err(ToolFailure::invalid_arguments(format!(
                        "`first_year` is for the yearly series. A {} shows all its columns; \
                         choose one with `issue`.",
                        reports.kind.noun()
                    )));
                }
                let table = chosen(reports, args.table.as_deref())?;
                let asked = args
                    .issue
                    .as_deref()
                    .map(|issue| Asked::read(reports.kind, issue))
                    .transpose()?;
                return self
                    .report_table(publication, reports, table, asked, window)
                    .await;
            }
        };
        if args.issue.is_some() || args.table.is_some() {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{}` is one table with a column for each year. Leave out `issue` and `table`; \
                 `first_year` chooses the years.",
                publication.id
            )));
        }
        let (file, series, age) = self.series(publication, word).await?;
        let first = first_column(&series, args.first_year)?;
        let read = Read {
            publication,
            file: &file,
            series: &series,
            of: None,
            age,
        };
        Ok(Json(self.table(&read, first, window)?))
    }

    /// Read some pages of a document.
    #[tool(
        name = "read_publication_text",
        title = "Read a law, report, brochure or rainfall bulletin",
        annotations(
            title = "Read a law, report, brochure or rainfall bulletin",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Returns the text of a few pages of a finance law, a half-yearly budget \
            report, a debt brochure, a monthly budget or energy report, a yearly energy balance or \
            a daily rainfall report, page by page as the file has it. Give `issue`, such as `2027` for \
            the finance law of 2027, `2026-10` for energy to the end of October 2026 or `2026-12-25` \
            for the rain reported that day; without it the newest document is read. `find` returns only the pages with your words. For figures, \
            prefer `read_publication_table` where a table has them. A document that is only \
            pictures is refused: this server does no OCR."
    )]
    pub async fn read_publication_text(
        &self,
        Parameters(args): Parameters<ReadTextArgs>,
    ) -> Result<Json<ResultEnvelope<PublicationText>>, ToolFailure> {
        let publication = known(&args.publication)?;
        self.not_withheld(publication)?;
        let Some(kind) = publication.kind().filter(|_| publication.has_pages()) else {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{}` has no pages of text. Read it with `read_publication_table`.",
                publication.id
            )));
        };
        let asked = args
            .issue
            .as_deref()
            .map(|issue| Asked::read(kind, issue))
            .transpose()?;
        let (issue, undated, list_age) = self.issue(publication, kind, asked, false).await?;
        let (text, age) = self.text(publication, &issue).await?;
        if kind.is_daily() && !text.unreadable_words.is_empty() {
            return Err(no_stations(&issue));
        }
        let from = args.from_page.unwrap_or(1).max(1);
        let words = args
            .find
            .as_deref()
            .filter(|words| !words.trim().is_empty());
        let found_on = words.map(|words| pages_with(words, &text.pages));
        if let (Some(words), Some(on)) = (words, &found_on)
            && on.last().is_none_or(|last| *last < from)
        {
            return Err(not_on_a_page(&text.pages, words, on, from));
        }
        let offered = |n: &u32| found_on.as_ref().is_none_or(|on| on.contains(n));
        let mut following = (from..)
            .take_while(|n| *n as usize <= text.pages.len())
            .filter(offered);
        let shown: Vec<(u32, &String)> = following
            .by_ref()
            .take(TEXT_PAGES.resolve(args.pages) as usize)
            .filter_map(|n| Some((n, text.pages.get(n as usize - 1)?)))
            .collect();
        let next_page = following.next();
        let Some((first, _)) = shown.first().copied() else {
            return Err(ToolFailure::invalid_arguments(format!(
                "`from_page` is {from}, but the document has {} pages",
                text.pages.len()
            )));
        };
        let numbers: Vec<u32> = shown.iter().map(|(n, _)| *n).collect();

        let mut clean = Sanitiser::new(Budget::default());
        let pages: Vec<PageText> = shown
            .into_iter()
            .map(|(number, page)| PageText {
                number,
                text: clean.text(page),
            })
            .collect();
        let mut address = tn_mcp_security::redact_url(&issue.url);
        if first > 1 {
            address.push_str(&format!("#page={first}"));
        }
        let data = PublicationText {
            publication: publication.id.to_owned(),
            title: publication.title.to_owned(),
            issue: summary(publication, &issue, &mut clean),
            page: self.page(publication)?.to_string(),
            note: publication.note.map(str::to_owned),
            found_on,
            returned: pages.len(),
            pages,
            total_pages: text.total_pages,
            next_page,
        };
        Ok(Json(
            ResultEnvelope::from_cache(
                data,
                publication.publisher.token(),
                address,
                SystemClock.now_unix(),
                list_age.older(age),
            )
            .with_caveats(tn_tabular::mcp::pdf_page_caveats(&text, &numbers))
            .with_caveats(text_caveats(&clean))
            .with_caveats(undated)
            .with_field_classes(TEXT_FIELD_CLASSES),
        ))
    }

    // ----------------------------------------- the deep-research two-tool door

    /// Search the publications.
    #[tool(
        name = "search",
        title = "Search budget, debt, energy, food price and rainfall publications",
        annotations(
            title = "Search budget, debt, energy, food price and rainfall publications",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `list_publications`, which returns more. Finds the budget and \
            debt series, laws, energy reports, food prices and rainfall of three Tunisian public bodies by \
            words in French, Arabic or English. It looks in what they are about, not in their text. \
            Returns documents with ids that `fetch` reads."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<PublicationSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let now = SystemClock.now_unix();
        let results = registry::search(&args.query)
            .into_iter()
            .filter_map(|document| {
                let (p, table) = document;
                let (portal, retrieved_at) =
                    tn_mcp_common::SearchHit::provenance(p.publisher.token(), now);
                let (title, text) = match table {
                    None if !p.has_tables() || p.has_more_as_text() => (
                        p.title.to_owned(),
                        format!("{} Since {}. {}.", p.holds, p.first_year, p.publisher),
                    ),
                    None => (
                        p.title.to_owned(),
                        format!(
                            "{} Yearly since {}, in {}. {}.",
                            p.holds, p.first_year, p.unit, p.publisher
                        ),
                    ),
                    Some(table) if p.kind().is_some_and(Kind::is_yearly) => (
                        table.title_en.to_owned(),
                        format!(
                            "{}. The newest year, in {}, with a column for each form of energy. \
                             Yearly since {}. {}.",
                            table.title, table.unit, p.first_year, p.publisher
                        ),
                    ),
                    Some(table) if !p.has_pages() => (
                        format!("{}, month by month", table.title_en),
                        format!(
                            "{} The newest month, in {}. Since {}. {}.",
                            p.holds, p.unit, p.first_year, p.publisher
                        ),
                    ),
                    Some(table) => (
                        format!("{}, month by month", table.title_en),
                        format!(
                            "{}. From January to the end of the newest month, beside the same \
                             months of the year before, in {}. Monthly since {}. {}.",
                            table.title, table.unit, p.first_year, p.publisher
                        ),
                    ),
                };
                Some(tn_mcp_common::SearchHit {
                    id: document_id(document)?.to_string(),
                    title,
                    text,
                    url: Some(format!("{}{}", p.publisher.site(), p.page)),
                    terms: tn_mcp_common::terms::SourceTerms::for_portal(p.publisher.token()),
                    portal,
                    retrieved_at,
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
        title = "Fetch a budget, debt, energy, food price or rainfall document",
        annotations(
            title = "Fetch a budget, debt, energy, food price or rainfall document",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one document returned by `search`, as text: the five latest years of a \
            yearly series, a table of the newest monthly report, or the first ten pages of the \
            newest law, report or brochure. Takes an `id` from a `search` result, copied exactly. \
            An id that was guessed is refused."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<PublicationFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        let id = DocumentId::parse(&args.id)?;
        let ours = Publisher::ALL.map(Publisher::token);
        if !ours.contains(&id.portal()) || id.kind() != tn_mcp_common::DocumentKind::Sheet {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{id}` does not name a document on this server, which serves {}. Ids come from \
                 this server's own `search` results.",
                ours.map(|token| format!("`{token}:sheet:<series>`"))
                    .join(" and ")
            )));
        }
        let (publication, table) = registry::documents()
            .into_iter()
            .find(|document| document_id(*document).is_some_and(|known| known == id))
            .ok_or_else(|| id.not_issued("it names no publication"))?;
        if !publication.has_tables() || (table.is_none() && publication.has_more_as_text()) {
            let text = self
                .read_publication_text(Parameters(ReadTextArgs {
                    publication: publication.id.to_owned(),
                    issue: None,
                    find: None,
                    from_page: None,
                    pages: Some(TEXT_PAGES.max_size()),
                }))
                .await?
                .0;
            return Ok(Json(text_document(&id, &text)));
        }
        let table = self
            .read_publication_table(Parameters(ReadTableArgs {
                publication: publication.id.to_owned(),
                issue: None,
                table: table.map(|table| table.id.to_owned()),
                first_year: None,
                find: None,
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
        word: &'static str,
    ) -> Result<(Arc<PublishedFile>, Arc<Series>, CacheAge), ToolFailure> {
        let page = self.page(publication)?;
        let name = publication.id.replace('/', "-");
        let key = tn_mcp_common::cache_key(&format!("publication-file-{name}"))?;
        let client = self.client(publication)?.clone();
        let metrics = Arc::clone(&self.metrics);
        let at = page.clone();
        tn_mcp_common::progress::phase("finding the ministry's file");
        let file = self
            .files
            .get_or_refresh(&key, || async move {
                client
                    .find(&at, word)
                    .await
                    .map_err(|error| page_failed(&error, &at, &metrics))
            })
            .await?;
        let file_age = CacheAge::new(file.freshness.age(), file.freshness.is_stale());
        let file = file.value;

        // The address is part of the key: a new file is read at once.
        let key = tn_mcp_common::cache_key(&format!(
            "publication-{name}-{}",
            tn_tabular::sheet_key(file.url.as_str())
        ))?;
        let client = self.client(publication)?.clone();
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

    /// The issues of a publication, from the newest page of its list on, until `enough` of them
    /// are known.
    async fn issues(
        &self,
        publication: &'static Publication,
        kind: Kind,
        enough: impl Fn(&[Issue]) -> bool,
    ) -> Result<Listed, ToolFailure> {
        let page = self.page(publication)?;
        self.issues_on(publication, kind, page, enough).await
    }

    /// As [`issues`](Self::issues), on another list of the publisher's: that of a search.
    async fn issues_on(
        &self,
        publication: &'static Publication,
        kind: Kind,
        page: url::Url,
        enough: impl Fn(&[Issue]) -> bool,
    ) -> Result<Listed, ToolFailure> {
        self.not_withheld(publication)?;
        // Publications that stand on one page share it.
        let list = tn_tabular::sheet_key(page.as_str());
        let mut entries: Vec<Entry> = Vec::new();
        let mut age: Option<CacheAge> = None;
        // The later pages are kept under what the first one held. When a document is added, the
        // others move down, and a copy of an older page 2 would miss one of them.
        let mut edition = String::new();
        let mut number = 0;
        loop {
            let key =
                tn_mcp_common::cache_key(&format!("publication-list-{list}-{number}{edition}"))?;
            let client = self.client(publication)?.clone();
            let metrics = Arc::clone(&self.metrics);
            let at = page.clone();
            tn_mcp_common::progress::phase("reading the ministry's list");
            let read = self
                .lists
                .get_or_refresh(&key, || async move {
                    client
                        .list(&at, number)
                        .await
                        .map_err(|error| page_failed(&error, &at, &metrics))
                })
                .await?;
            let this = CacheAge::new(read.freshness.age(), read.freshness.is_stale());
            age = Some(age.map_or(this, |age| age.older(this)));
            entries.extend(read.value.entries.iter().cloned());
            if number == 0 {
                let files: Vec<&str> = entries.iter().map(|entry| entry.url.as_str()).collect();
                edition = format!("-{}", tn_tabular::sheet_key(&files.join(" ")));
            }
            let issues = issues::issues_of(kind, &entries);
            let whole = number >= read.value.last;
            if whole || enough(&issues) || number + 1 == LIST_PAGES {
                return Ok(Listed {
                    issues,
                    undated: undated(kind, &entries),
                    whole,
                    age: age.unwrap_or(this),
                });
            }
            number += 1;
        }
    }

    /// The reports whose titles have these words. The site searches titles, whatever the accents.
    async fn found(
        &self,
        publication: &'static Publication,
        kind: Kind,
        words: &str,
    ) -> Result<Listed, ToolFailure> {
        let page = self.client(publication)?.search(words);
        let page = page.map_err(|e| failure(&e))?;
        self.issues_on(publication, kind, page, |_| false).await
    }

    /// The daily reports of a year, and the year: that of the newest when none is given. The
    /// whole list has some 4,000, on 41 pages in no order of time.
    async fn reports_of_a_year(
        &self,
        publication: &'static Publication,
        kind: Kind,
        year: Option<u16>,
    ) -> Result<(Listed, Option<u16>), ToolFailure> {
        if year.is_some() {
            let year = year.map(|year| year.to_string()).unwrap_or_default();
            let found = self.found(publication, kind, &year).await?;
            return Ok((found, year.parse().ok()));
        }
        let first = self
            .issues(publication, kind, |issues| !issues.is_empty())
            .await?;
        let Some(year) = newest(&first.issues).map(|issue| issue.period.last.year) else {
            return Ok((first, None));
        };
        let mut found = self.found(publication, kind, &year.to_string()).await?;
        found.age = found.age.older(first.age);
        Ok((found, Some(year)))
    }

    /// The report of a day. When its month has none, the months beside it are searched for the
    /// nearest, so that a refusal says which days there are.
    async fn report_of_a_day(
        &self,
        publication: &'static Publication,
        kind: Kind,
        asked: &Asked,
    ) -> Result<(Issue, Option<Caveat>, CacheAge), ToolFailure> {
        let wanted = asked.period();
        if asked.last.year < publication.first_year {
            return Err(no_report(kind, asked, None, None, (asked.last, asked.last)));
        }
        let mut near: Vec<Period> = Vec::new();
        let mut age: Option<CacheAge> = None;
        for name in issues::latin_names(asked.last.month) {
            let words = format!("{name} {}", asked.last.year);
            let listed = self.found(publication, kind, &words).await?;
            let age = *age.insert(age.map_or(listed.age, |age| age.older(listed.age)));
            if let Some(issue) = listed.issues.iter().find(|issue| issue.id == asked.id) {
                return Ok((issue.clone(), None, age));
            }
            near.extend(listed.issues.iter().map(|issue| issue.period));
        }
        let (mut from, mut to) = (asked.last, asked.last);
        for (is_missing, beside, end) in [
            (
                near.iter().all(|day| *day > wanted),
                asked.last.before(),
                &mut from,
            ),
            (
                near.iter().all(|day| *day < wanted),
                asked.last.after(),
                &mut to,
            ),
        ] {
            let name = issues::latin_names(beside.month).next();
            if let Some(name) = name.filter(|_| is_missing) {
                let words = format!("{name} {}", beside.year);
                let listed = self.found(publication, kind, &words).await?;
                near.extend(listed.issues.iter().map(|issue| issue.period));
                *end = beside;
            }
        }
        let before = near.iter().filter(|day| **day < wanted).max().copied();
        let after = near.iter().filter(|day| **day > wanted).min().copied();
        Err(no_report(kind, asked, before, after, (from, to)))
    }

    /// The issue asked for, or the newest, with what is wrong with the list and its age. With
    /// `as_table`, the newest that holds one.
    async fn issue(
        &self,
        publication: &'static Publication,
        kind: Kind,
        asked: Option<Asked>,
        as_table: bool,
    ) -> Result<(Issue, Option<Caveat>, CacheAge), ToolFailure> {
        if let Some(asked) = asked.as_ref().filter(|_| kind.is_daily()) {
            return self.report_of_a_day(publication, kind, asked).await;
        }
        let Listed {
            mut issues,
            undated,
            age,
            ..
        } = self
            .issues(publication, kind, |issues| match &asked {
                None => !issues.is_empty(),
                Some(asked) => {
                    issues.iter().any(|issue| issue.id == asked.id)
                        // What is not out yet stands on no later page.
                        || newest(issues).is_some_and(|newest| newest.period.last < asked.last)
                }
            })
            .await?;
        if as_table {
            issues.retain(|issue| kind.has_table(&issue.id));
        }
        let found = match &asked {
            None => newest(&issues),
            Some(asked) => issues.iter().find(|issue| issue.id == asked.id),
        };
        let Some(issue) = found else {
            return Err(no_issue(kind, &issues, asked.as_ref(), undated.as_ref()));
        };
        // An issue that was named is the right one, whatever else the list holds.
        Ok((issue.clone(), undated.filter(|_| asked.is_none()), age))
    }

    /// The whole text of a document, from the cache or the ministry.
    async fn text(
        &self,
        publication: &'static Publication,
        issue: &Issue,
    ) -> Result<(Arc<PdfText>, CacheAge), ToolFailure> {
        let key = tn_mcp_common::cache_key(&format!(
            "publication-text-{}-{}",
            publication.id.replace('/', "-"),
            tn_tabular::sheet_key(issue.url.as_str())
        ))?;
        let client = self.client(publication)?.clone();
        let url = issue.url.clone();
        tn_mcp_common::progress::phase("downloading and reading the document");
        let text = self
            .documents
            .get_or_refresh_remembering(
                &key,
                || async move {
                    let mut held = tn_mcp_common::admission::process().hold_file().await?;
                    let bytes = client.download(&url).await.map_err(|e| failure(&e))?;
                    held.holding(bytes.len());
                    let file_at = tn_mcp_security::redact_url(&url);
                    tn_mcp_common::off_the_workers("reading the document", move || {
                        let _held = held;
                        tn_tabular::isolation::extract_pdf_pages_isolated(
                            &bytes,
                            &IngestLimits::default().with_max_rows(MAX_TEXT_PAGES),
                            1,
                            &file_at,
                        )
                    })
                    .await
                },
                |failed: &ToolFailure| failed.kind() == ToolErrorKind::UnsupportedResource,
            )
            .await?;
        let age = CacheAge::new(text.freshness.age(), text.freshness.is_stale());
        Ok((text.value, age))
    }

    /// A table of the report of a month, or of the newest.
    async fn report_table(
        &self,
        publication: &'static Publication,
        reports: &'static Reports,
        table: &'static Table,
        asked: Option<Asked>,
        window: Wanted<'_>,
    ) -> Result<Json<ResultEnvelope<PublicationTable>>, ToolFailure> {
        let is_pdf = publication.has_pages();
        if let Some(asked) = asked.as_ref().filter(|_| !is_pdf)
            && !(asked.last.year >= publication.first_year && reports.kind.has_table(&asked.id))
        {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "for {} the publisher has pictures or a PDF file, which this server does not \
                     read. A {} is read from July 2021 on.",
                    asked.id,
                    reports.kind.noun()
                ),
            )
            .suggesting(format!(
                "`list_publication_issues` with `year` {} gives the page of each month, for a \
                 person to open.",
                asked.last.year
            )));
        }
        if let Some(asked) = &asked
            && asked.last.year < publication.first_year
        {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "a {} before {} is not read as a table: the layouts were not checked",
                    reports.kind.noun(),
                    publication.first_year
                ),
            )
            .suggesting(format!(
                "`read_publication_text` with `issue` `{}` returns its pages as text. The yearly \
                 series go back to 1986.",
                asked.id
            )));
        }
        if let Some(asked) = asked
            .as_ref()
            .filter(|asked| !reports.kind.has_table(&asked.id))
        {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{}` is a report, and only its text is read. Its table is that of the year alone.",
                asked.id
            ))
            .suggesting(format!(
                "`read_publication_text` with `issue` `{}` returns its pages.",
                asked.id
            )));
        }
        let named = asked.is_some();
        let (mut issues, undated, list_age) = if !named && reports.kind.is_daily() {
            self.newest_days(publication, reports.kind).await?
        } else {
            let (issue, undated, age) = self.issue(publication, reports.kind, asked, true).await?;
            (vec![issue], undated, age)
        };
        // The newest files that are not the report which has the table.
        let mut passed_over: Vec<String> = Vec::new();
        for issue in &mut issues {
            let (tables, age) = self.tables(publication, reports, issue).await?;
            let series = match tables.get(table.id) {
                Some(Ok(series)) => series,
                Some(Err(refused)) if !named && matches!(refused.why, Why::AnotherDocument(_)) => {
                    passed_over.push(issue.id.clone());
                    continue;
                }
                Some(Err(refused)) => {
                    return Err(refusal(table, reports.kind, refused, issue, is_pdf));
                }
                None => {
                    return Err(ToolFailure::internal(
                        "a table of the registry was not read",
                    ));
                }
            };
            let file = PublishedFile::at(issue.url.clone());
            let read = Read {
                publication,
                file: &file,
                series,
                of: Some((&*issue, table)),
                age: list_age.older(age),
            };
            return Ok(Json(
                self.table(&read, 0, window)?
                    .with_caveats(undated)
                    .with_caveats(only_lists(&passed_over)),
            ));
        }
        Err(no_table_yet(table, &passed_over))
    }

    /// The newest daily reports, from the newest: as many as are opened to find a table.
    async fn newest_days(
        &self,
        publication: &'static Publication,
        kind: Kind,
    ) -> Result<(Vec<Issue>, Option<Caveat>, CacheAge), ToolFailure> {
        let Listed {
            mut issues,
            undated,
            age,
            ..
        } = self
            .issues(publication, kind, |issues| !issues.is_empty())
            .await?;
        issues.retain(|issue| !issue.replaced);
        issues.sort_by_key(|issue| std::cmp::Reverse(issue.period));
        issues.truncate(DAYS_OPENED);
        if issues.is_empty() {
            return Err(no_issue(kind, &issues, None, undated.as_ref()));
        }
        Ok((issues, undated, age))
    }

    /// Every table of the report of an issue, from the cache or the publisher. An issue whose list
    /// links a page gets the address of the file on it.
    async fn tables(
        &self,
        publication: &'static Publication,
        reports: &'static Reports,
        issue: &mut Issue,
    ) -> Result<(Arc<ReadReport>, CacheAge), ToolFailure> {
        let is_pdf = publication.has_pages();
        let mut page_age: Option<CacheAge> = None;
        if super::onagri::is_a_page(&issue.url) {
            let (file, age) = self.linked_file(publication, issue).await?;
            page_age = Some(age);
            issue.url = file;
        }

        // One file can stand on a list under two days, and is held against the one asked for.
        let of = if reports.kind.is_daily() {
            format!("{}#{}", issue.url, issue.id)
        } else {
            issue.url.to_string()
        };
        let name = publication.id.replace('/', "-");
        let key = tn_mcp_common::cache_key(&format!(
            "publication-{name}-{}",
            tn_tabular::sheet_key(&of)
        ))?;
        let client = self.client(publication)?.clone();
        let metrics = Arc::clone(&self.metrics);
        let (url, last, day) = (issue.url.clone(), issue.period.last, issue.period.day);
        tn_mcp_common::progress::phase("downloading and reading the report");
        let tables = self
            .reports
            .get_or_refresh_remembering(
                &key,
                || async move {
                    let mut held = tn_mcp_common::admission::process().hold_file().await?;
                    let bytes = client.download(&url).await.map_err(|e| failure(&e))?;
                    held.holding(bytes.len());
                    let file_at = tn_mcp_security::redact_url(&url);
                    let at = file_at.clone();
                    let tables = tn_mcp_common::off_the_workers("reading the report", move || {
                        let _held = held;
                        let placed = |pages: &std::ops::RangeInclusive<u32>| {
                            tn_tabular::isolation::extract_placed_text_isolated(
                                &bytes,
                                &IngestLimits::default(),
                                &pages.clone().collect::<Vec<u32>>(),
                                &file_at,
                            )
                        };
                        match &reports.read {
                            Reader::Pdf(pages, read) => {
                                placed(pages).map(|placed| read(&placed, last))
                            }
                            Reader::PdfOfDay(pages, read) => {
                                placed(pages).map(|placed| read(&placed, last, day.unwrap_or(1)))
                            }
                            Reader::Html(read) => Ok(read(&String::from_utf8_lossy(&bytes), last)),
                        }
                    })
                    .await?;
                    for refused in tables.values().filter_map(|table| table.as_ref().err()) {
                        // A PDF without the table is an older report; a web page has only one.
                        if let Why::UnknownLayout(what) = &refused.why
                            && (refused.page.is_some() || !is_pdf)
                        {
                            let page = refused.page.map(|page| format!("#page={page}"));
                            tn_observability::DriftSignal::SelectorMatchedNothing {
                                page: format!("{at}{}", page.unwrap_or_default()),
                                selector: what.chars().take(200).collect(),
                                expected: 1,
                                found: 0,
                            }
                            .emit(&metrics);
                        }
                    }
                    Ok(tables
                        .into_iter()
                        .map(|(id, table)| (id.to_owned(), table))
                        .collect::<ReadReport>())
                },
                |failed: &ToolFailure| failed.kind() == ToolErrorKind::UnsupportedResource,
            )
            .await?;
        let age = CacheAge::new(tables.freshness.age(), tables.freshness.is_stale());
        let age = page_age.map_or(age, |page_age| page_age.older(age));
        Ok((tables.value, age))
    }

    /// The file that the page of an issue links, from the cache or the publisher.
    async fn linked_file(
        &self,
        publication: &'static Publication,
        issue: &Issue,
    ) -> Result<(url::Url, CacheAge), ToolFailure> {
        let key = tn_mcp_common::cache_key(&format!(
            "publication-page-{}",
            tn_tabular::sheet_key(issue.url.as_str())
        ))?;
        let client = self.client(publication)?.clone();
        let metrics = Arc::clone(&self.metrics);
        let (at, id) = (issue.url.clone(), issue.id.clone());
        tn_mcp_common::progress::phase("finding the file of the month");
        let file = self
            .files
            .get_or_refresh_remembering(
                &key,
                || async move {
                    let file = client.linked(&at).await;
                    let file = file.map_err(|error| page_failed(&error, &at, &metrics))?;
                    file.ok_or_else(|| {
                        ToolFailure::new(
                            ToolErrorKind::UnsupportedResource,
                            format!(
                                "the publisher's page for {id} links no file that can be opened \
                                 from outside"
                            ),
                        )
                        .suggesting(format!(
                            "The page is {}. The file of the same month a year later also has the \
                             figures of {id}.",
                            tn_mcp_security::redact_url(&at)
                        ))
                    })
                },
                |failed: &ToolFailure| failed.kind() == ToolErrorKind::UnsupportedResource,
            )
            .await?;
        let age = CacheAge::new(file.freshness.age(), file.freshness.is_stale());
        Ok((file.value.url.clone(), age))
    }

    /// The address of a publication's page.
    fn page(&self, publication: &Publication) -> Result<url::Url, ToolFailure> {
        self.client(publication)?
            .page(publication.page)
            .map_err(|e| failure(&e))
    }

    /// The client of a publication's publisher.
    fn client(&self, publication: &Publication) -> Result<&PublisherClient, ToolFailure> {
        self.clients
            .iter()
            .find(|client| client.publisher() == publication.publisher)
            .ok_or_else(|| ToolFailure::internal("this server has no client for the publisher"))
    }

    fn not_withheld(&self, publication: &Publication) -> Result<(), ToolFailure> {
        let Some(why) = self.withheld.get(publication.id) else {
            return Ok(());
        };
        let page = self.page(publication)?;
        Err(ToolFailure::new(
            ToolErrorKind::UnsupportedResource,
            format!("`{}` is not served for now: {why}", publication.id),
        )
        .suggesting(format!("The publisher's page has the file: {page}")))
    }

    /// The answer: the columns from `first` on and a window of the rows, with every text of the
    /// file cleaned.
    fn table(
        &self,
        read: &Read<'_>,
        first: usize,
        wanted: Wanted<'_>,
    ) -> Result<ResultEnvelope<PublicationTable>, ToolFailure> {
        let Read {
            publication,
            file,
            series,
            of,
            age,
        } = *read;
        let mut clean = Sanitiser::new(Budget::default());
        let offset = wanted.offset.unwrap_or(0) as usize;
        let found = match wanted.find {
            Some(words) => rows_named(words, series, of.map(|(_, table)| table), &mut clean)?,
            None => series.rows.iter().collect(),
        };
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
        // Most cells of a wide table are empty and say nothing. A figure that is left out is no
        // empty cell and stays `null`.
        let wide = columns.iter().any(|column| column.name.is_some());
        let may_be_empty = |row: &SeriesRow, key: &str| {
            let mut left_out = series.left_out.values.iter();
            wide && !left_out.any(|value| value.label == row.label && value.column == key)
        };
        let rows: Vec<TableRow> =
            tn_mcp_common::slice_page(&found, offset, ROWS.resolve_usize(wanted.limit))?
                .iter()
                .map(|row| TableRow {
                    number: clean.optional(row.number.as_deref()),
                    label: clean.text(&row.label),
                    at: row.at,
                    unit: row.unit.clone(),
                    of: row.of,
                    values: keys
                        .iter()
                        .zip(row.values.iter().skip(first))
                        .filter(|(key, value)| value.is_some() || !may_be_empty(row, key))
                        .map(|(key, value)| (key.clone(), *value))
                        .collect(),
                    printed: clean.optional(row.printed.as_deref()),
                })
                .collect();
        let shown = |cell: &str| {
            columns.iter().any(|column| {
                cell.strip_prefix(column.at.as_str())
                    .map(|row| row.strip_prefix(':').unwrap_or(row))
                    .and_then(|row| row.parse::<usize>().ok())
                    .is_some_and(|at| rows.iter().any(|row| row.at == at))
            })
        };
        let returned = rows.len();
        let total_rows = found.len();
        let data = PublicationTable {
            publication: publication.id.to_owned(),
            title: of
                .map_or(publication.title, |(_, table)| table.title_en)
                .to_owned(),
            table: of.map(|(_, table)| table.id.to_owned()),
            issue: of.map(|(issue, _)| summary(publication, issue, &mut clean)),
            page: self.page(publication)?.to_string(),
            file_name: clean.text(&file.name),
            sheet: clean.text(&series.sheet),
            unit: series.unit.clone(),
            note: of.and_then(|(_, table)| table.note).map(str::to_owned),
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
            left_out: LeftOut {
                rows: series
                    .left_out
                    .rows
                    .iter()
                    .map(|row| LeftOutRow {
                        label: clean.text(&row.label),
                        why: clean.text(&row.why),
                    })
                    .collect(),
                values: series
                    .left_out
                    .values
                    .iter()
                    // What is left out of a row comes with the row.
                    .filter(|value| {
                        let mut read = series.rows.iter();
                        read.any(|row| {
                            row.label == value.label && rows.iter().any(|shown| shown.at == row.at)
                        })
                    })
                    .map(|value| LeftOutValue {
                        printed: clean.text(&value.printed),
                        why: clean.text(&value.why),
                        ..value.clone()
                    })
                    .collect(),
                ..series.left_out.clone()
            },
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
        // A PDF opens on the page of the table.
        let mut address = tn_mcp_security::redact_url(&file.url);
        if let Some(page) = series.sheet.strip_prefix("page ").filter(|_| of.is_some()) {
            address.push_str("#page=");
            address.push_str(page);
        }
        Ok(ResultEnvelope::from_cache(
            data,
            publication.publisher.token(),
            address,
            SystemClock.now_unix(),
            age,
        )
        .with_caveats(text_caveats(&clean))
        .with_field_classes(if of.is_some() {
            REPORT_FIELD_CLASSES
        } else {
            FIELD_CLASSES
        }))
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

/// The publication a caller names.
fn known(id: &str) -> Result<&'static Publication, ToolFailure> {
    registry::find(id).ok_or_else(|| {
        ToolFailure::invalid_arguments(format!(
            "`{}` is not a publication of this server. It reads: {}.",
            id.trim(),
            registry::ids(|_| true).join(", ")
        ))
    })
}

/// The table a caller names, or the first.
fn chosen(reports: &Reports, id: Option<&str>) -> Result<&'static Table, ToolFailure> {
    let tables = reports.tables;
    match id {
        None => tables.first(),
        Some(id) => tables.iter().find(|table| table.id == id.trim()),
    }
    .ok_or_else(|| {
        let ids: Vec<&str> = tables.iter().map(|table| table.id).collect();
        let refused = ToolFailure::invalid_arguments(format!(
            "`{}` is not a table of this publication. It has: {}.",
            id.unwrap_or_default().trim(),
            ids.join(", ")
        ));
        if reports.more_as_text {
            refused.suggesting(
                "The rest of a report is text: `read_publication_text` with `find` returns the \
                 pages that have the words.",
            )
        } else {
            refused
        }
    })
}

/// The issue a caller names.
struct Asked {
    /// As [`Issue::id`].
    id: String,
    /// The last month it covers.
    last: Month,
    /// The day, for a daily report.
    day: Option<u8>,
}

impl Asked {
    /// The days it covers, for a daily report.
    fn period(&self) -> Period {
        Period {
            last: self.last,
            first: self.last,
            day: self.day,
        }
    }

    /// Read `issue`. Of a monthly document a year is its December and a day its month; a daily
    /// report is named by its day alone, and a finance law and an energy balance by their years.
    fn read(kind: Kind, issue: &str) -> Result<Self, ToolFailure> {
        let issue = issue.trim();
        let wrong = || {
            ToolFailure::invalid_arguments(match kind {
                Kind::FinanceLaw => format!(
                    "`issue` is the year of a finance law, such as `2027`, or `2021-amending` for \
                     the law that amended it, not `{issue}`."
                ),
                Kind::EnergyBalance => format!(
                    "`issue` is the year of a balance, such as `2025`, `2025-report` for the \
                     ministry's report on it, or `2010-2019`, not `{issue}`."
                ),
                Kind::Bulletin
                | Kind::HalfYearReport
                | Kind::DebtBrochure
                | Kind::EnergyReport
                | Kind::MarketPrices => {
                    format!("`issue` is a month such as `2025-11`, not `{issue}`.")
                }
                Kind::DailyRainfall => format!(
                    "`issue` is a day such as `2026-12-25`, not `{issue}`. \
                     `list_publication_issues` with `year` lists the days of a year that have a \
                     report."
                ),
            })
        };
        let year = |text: &str| {
            let number = text.parse::<u16>().ok().filter(|_| text.len() == 4)?;
            Some(Month {
                year: number,
                month: 12,
            })
        };
        let last = match kind {
            Kind::FinanceLaw => year(issue.strip_suffix("-amending").unwrap_or(issue)),
            Kind::EnergyBalance => match issue.strip_suffix("-report") {
                Some(of) => year(of),
                None => issue
                    .split_once('-')
                    .map_or_else(|| year(issue), |(first, last)| year(first).and(year(last))),
            },
            Kind::Bulletin
            | Kind::HalfYearReport
            | Kind::DebtBrochure
            | Kind::EnergyReport
            | Kind::MarketPrices => {
                let end = tn_mcp_common::date::read_date(issue)
                    .map_err(|_| wrong())?
                    .end();
                let last = Month {
                    year: end.year,
                    month: end.month,
                };
                return Ok(Self {
                    id: month_id(last),
                    last,
                    day: None,
                });
            }
            Kind::DailyRainfall => {
                let read = tn_mcp_common::date::read_date(issue).map_err(|_| wrong())?;
                if read.precision != tn_mcp_common::date::Precision::Day {
                    return Err(wrong());
                }
                let end = read.end();
                let last = Month {
                    year: end.year,
                    month: end.month,
                };
                return Ok(Self {
                    id: issues::day_id(last, end.day),
                    last,
                    day: Some(end.day),
                });
            }
        };
        Ok(Self {
            id: issue.to_owned(),
            last: last.ok_or_else(wrong)?,
            day: None,
        })
    }
}

/// The issue that covers the latest month, and of two the later upload. The list is in the order
/// of upload, which is nearly the same.
fn newest(issues: &[Issue]) -> Option<&Issue> {
    issues
        .iter()
        .rev()
        .filter(|issue| !issue.replaced)
        .max_by_key(|issue| issue.period)
}

/// No page from `from` on has the words that were asked for.
fn not_on_a_page(pages: &[String], words: &str, on: &[u32], from: u32) -> ToolFailure {
    if let Some(last) = on.last() {
        return ToolFailure::new(
            ToolErrorKind::NotFound,
            format!(
                "no page from {from} on has these words; the last that has them is page {last}"
            ),
        );
    }
    let failure = ToolFailure::new(
        ToolErrorKind::NotFound,
        format!("none of the {} pages has these words", pages.len()),
    );
    failure.suggesting(match (in_arabic(pages), in_arabic(&[words.to_owned()])) {
        (true, false) => "The document is in Arabic: give the words in Arabic.",
        (false, true) => "The document is not in Arabic: give the words in French.",
        _ => {
            "Try fewer words, or another word for the same thing: only what is written there is \
             found."
        }
    })
}

fn summary(publication: &Publication, issue: &Issue, clean: &mut Sanitiser) -> IssueSummary {
    IssueSummary {
        issue: issue.id.clone(),
        title: clean.text(&issue.title),
        period_start: issue.period.start(),
        period_end: issue.period.end(),
        file: tn_mcp_security::redact_url(&issue.url),
        also_at: issue
            .also_at
            .iter()
            .map(tn_mcp_security::redact_url)
            .collect(),
        read_as_tables: publication.has_tables()
            && issue.period.last.year >= publication.first_year
            && publication
                .kind()
                .is_some_and(|kind| kind.has_table(&issue.id)),
        replaced: issue.replaced,
    }
}

/// No document for the period asked for, and which there are.
fn no_issue(
    kind: Kind,
    issues: &[Issue],
    asked: Option<&Asked>,
    undated: Option<&Caveat>,
) -> ToolFailure {
    let noun = kind.noun();
    let also = undated.map_or_else(String::new, |undated| format!(" {}", undated.describe()));
    let (Some(asked), Some(newest)) = (asked, newest(issues)) else {
        return ToolFailure::new(
            ToolErrorKind::NotFound,
            format!("the publisher's list holds no {noun}"),
        );
    };
    let failed = ToolFailure::new(
        ToolErrorKind::NotFound,
        format!("the publisher's list has no {noun} for {}", asked.id),
    );
    if asked.last > newest.period.last {
        return failed.suggesting(format!("The newest is for {}.{also}", newest.id));
    }
    let year = asked.last.year;
    let mut near: Vec<&str> = issues
        .iter()
        .filter(|issue| issue.period.last.year == year)
        .map(|issue| issue.id.as_str())
        .collect();
    near.sort_unstable();
    near.dedup();
    let runs = if matches!(kind, Kind::Bulletin | Kind::EnergyReport) {
        " Each runs from January."
    } else {
        ""
    };
    failed.suggesting(if near.is_empty() {
        format!("It has none for {year} at all.{also}")
    } else {
        format!("Of {year} it has: {}.{runs}{also}", near.join(", "))
    })
}

/// No report of a day, and the nearest days that have one. `looked_in` are the first and the last
/// month that were searched.
fn no_report(
    kind: Kind,
    asked: &Asked,
    before: Option<Period>,
    after: Option<Period>,
    looked_in: (Month, Month),
) -> ToolFailure {
    let whole = |month: Month| Period {
        last: month,
        first: month,
        day: None,
    };
    let (from, to) = (whole(looked_in.0).start(), whole(looked_in.1).end());
    let begins = format!(" The list begins on {}.", super::onagri::FIRST_REPORT);
    let near = match (before, after) {
        (Some(before), Some(after)) => format!(
            "The nearest day before it is {}, and the nearest after it {}.",
            before.end(),
            after.end()
        ),
        (Some(before), None) => format!(
            "The nearest day before it is {}. There is none after it up to {to}.",
            before.end()
        ),
        (None, Some(after)) => format!(
            "The nearest day after it is {}. There is none before it from {from} on.{begins}",
            after.end()
        ),
        (None, None) => format!("It has none from {from} to {to}.{begins}"),
    };
    ToolFailure::new(
        ToolErrorKind::NotFound,
        format!(
            "the publisher's list has no {} for {}",
            kind.noun(),
            asked.id
        ),
    )
    .suggesting(near)
}

/// Which rows of a table are asked for.
#[derive(Clone, Copy)]
struct Wanted<'a> {
    find: Option<&'a str>,
    limit: Option<u32>,
    offset: Option<u32>,
}

/// The rows with these words in their name, and those that they are a part of: `Road` alone does not say
/// that it is transport.
fn rows_named<'a>(
    words: &str,
    series: &'a Series,
    table: Option<&Table>,
    clean: &mut Sanitiser,
) -> Result<Vec<&'a SeriesRow>, ToolFailure> {
    let names: Vec<String> = series.rows.iter().map(|row| row.label.clone()).collect();
    let Some(found) = names_with(words, &names) else {
        return Err(ToolFailure::invalid_arguments(format!(
            "`find` is `{words}`, which has no letter or figure to look for"
        )));
    };
    if found.is_empty() {
        return Err(no_row_named(words, series, table, clean));
    }
    let mut wanted: Vec<usize> = found
        .iter()
        .filter_map(|index| series.rows.get(*index))
        .map(|row| row.at)
        .collect();
    let mut next = 0;
    while let Some(at) = wanted.get(next).copied() {
        let mut rows = series.rows.iter();
        let whole = rows.find(|row| row.at == at).and_then(|row| row.of);
        wanted.extend(whole.filter(|whole| !wanted.contains(whole)));
        next += 1;
    }
    let rows = series.rows.iter();
    Ok(rows.filter(|row| wanted.contains(&row.at)).collect())
}

/// No row has the name. The table has it in another language or spelling, or not at all, so its names
/// are given, as many as a person would read.
fn no_row_named(
    words: &str,
    series: &Series,
    table: Option<&Table>,
    clean: &mut Sanitiser,
) -> ToolFailure {
    /// In letters. The 123 stations of a rainfall report take some 1,500.
    const NAMES: usize = 2_000;
    let of = table.map_or_else(String::new, |table| format!(" of `{}`", table.id));
    let refused: Vec<String> = series
        .left_out
        .rows
        .iter()
        .map(|row| row.label.clone())
        .collect();
    let refused = names_with(words, &refused)
        .and_then(|found| series.left_out.rows.get(*found.first()?))
        .map(|row| {
            let (label, why) = (clean.text(&row.label), clean.text(&row.why));
            format!(". The file prints `{label}`, which is not given: {why}")
        });
    let mut names = String::new();
    let mut more = 0;
    // An average is named after its stations, which are there themselves.
    for row in series.rows.iter().filter(|row| !row.label.contains("، ")) {
        if names.chars().count() > NAMES {
            more += 1;
            continue;
        }
        if !names.is_empty() {
            names.push_str("; ");
        }
        names.push_str(&clean.text(&row.label));
    }
    let more = match more {
        0 => String::new(),
        more => format!("; and {more} more"),
    };
    ToolFailure::new(
        ToolErrorKind::NotFound,
        format!(
            "no row{of} has `{words}` in its name{}",
            refused.unwrap_or_default()
        ),
    )
    .suggesting(format!(
        "The table names its rows as the publisher does: {names}{more}. Pass one of these as `find`, \
         or leave it out for every row."
    ))
}

/// The reports that were passed over for one with the table, as a caveat.
fn only_lists(days: &[String]) -> Option<Caveat> {
    let newest = days.first()?;
    let more = match days.len() {
        1 => String::new(),
        count => format!(", after {count} such lists"),
    };
    Some(Caveat::PartialCoverage {
        detail: format!(
            "the newest report, that of {newest}, is a list of the last 24 hours and has no table. \
             This is the newest one that has it{more}"
        ),
    })
}

/// No table in the newest reports.
fn no_table_yet(table: &Table, days: &[String]) -> ToolFailure {
    ToolFailure::new(
        ToolErrorKind::UnsupportedResource,
        format!(
            "the newest reports, of {}, are lists of the last 24 hours and have no table `{}`",
            days.join(", "),
            table.id
        ),
    )
    .suggesting(format!("Pass an earlier day as `issue`. {FULL_REPORTS}"))
}

/// When a report with the table comes out.
const FULL_REPORTS: &str = "A report with the table comes out on some days only: 26 in 2026 up to \
     28 December, half of them on a Sunday.";

/// A list of stations whose names cannot be read (#588).
fn no_stations(issue: &Issue) -> ToolFailure {
    ToolFailure::new(
        ToolErrorKind::UnsupportedResource,
        format!(
            "the report of {} is a list of the last 24 hours whose font does not say which letters \
             it draws, so the names of the stations cannot be read",
            issue.id
        ),
    )
    .suggesting(format!(
        "No amount is returned, because it would stand without its station. A person can read the \
         file: {}. The reports of the days around it may be readable.",
        tn_mcp_security::redact_url(&issue.url)
    ))
}

/// The documents of a list whose title names no period, as a caveat; `None` when every one does.
fn undated(kind: Kind, entries: &[Entry]) -> Option<Caveat> {
    let named: Vec<String> = issues::undated(kind, entries)
        .into_iter()
        .take(3)
        .map(|entry| {
            let mut clean = Sanitiser::new(Budget::default());
            let title = clean.text(&entry.title);
            format!("`{title}` ({})", tn_mcp_security::redact_url(&entry.url))
        })
        .collect();
    let period = if kind.is_yearly() {
        "year"
    } else if kind.is_daily() {
        "day"
    } else {
        "month"
    };
    (!named.is_empty()).then(|| Caveat::PartialCoverage {
        detail: format!(
            "the title of a {} in the publisher's list names no {period}, so it is not offered: {}",
            kind.noun(),
            named.join(", ")
        ),
    })
}

/// Why a table of a report is not given, and where the report is (ADR-0026).
fn refusal(
    table: &Table,
    kind: Kind,
    refused: &Refused,
    issue: &Issue,
    is_pdf: bool,
) -> ToolFailure {
    let noun = kind.noun();
    let mut clean = Sanitiser::new(Budget::default());
    let page = if is_pdf {
        format!("#page={}", refused.page.unwrap_or(1))
    } else {
        String::new()
    };
    // A page that cannot be read has no text either.
    let text = match (&refused.why, refused.page) {
        (Why::UnknownLayout(_) | Why::FailedChecks(_), Some(page)) => format!(
            " `read_publication_text` with `issue` `{}` and `from_page` {page} returns that page \
             as text.",
            issue.id
        ),
        _ => String::new(),
    };
    let said = match &refused.why {
        Why::UnknownLayout(what) => match refused.page {
            Some(page) => format!(
                "page {page} of this {noun} does not have the layout this server reads: {what}"
            ),
            None if is_pdf => format!("this {noun} has no table `{}`: {what}", table.id),
            None => format!("this {noun} does not have the layout this server reads: {what}"),
        },
        Why::AnotherDocument(what) => {
            return ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "the {noun} of {} has no table `{}`: {what}",
                    issue.id, table.id
                ),
            )
            .suggesting(format!(
                "`read_publication_text` with `issue` `{}` returns the list, when its font can be \
                 read. {FULL_REPORTS} The file itself: {}",
                issue.id,
                tn_mcp_security::redact_url(&issue.url)
            ));
        }
        Why::FailedChecks(which) => format!(
            "the figures{} of this {noun} do not agree with each other, so they are not \
             returned as a table: {}",
            refused
                .page
                .map_or_else(String::new, |page| format!(" on page {page}")),
            which.join("; ")
        ),
        Why::Unreadable(pages) => {
            let pages: Vec<String> = pages.iter().map(u32::to_string).collect();
            format!(
                "the table `{}` was not found, and this server cannot read these pages of the \
                 {noun}, which may be pictures: {}",
                table.id,
                pages.join(", ")
            )
        }
    };
    ToolFailure::new(ToolErrorKind::UnsupportedResource, clean.text(&said)).suggesting(format!(
        "No figure is returned, because one under the wrong heading looks like a right one.{text} \
         The file itself: {}{page}",
        tn_mcp_security::redact_url(&issue.url)
    ))
}

/// A page of the ministry that could not be read, with its address: it is what a person can open
/// to see for themselves.
fn page_failed(
    error: &CrawlError,
    at: &url::Url,
    metrics: &Arc<tn_observability::Metrics>,
) -> ToolFailure {
    tn_html_crawl::signal_shape_change(error, at.as_str(), metrics);
    let failed = failure(error);
    match failed.suggestion() {
        Some(_) => failed,
        None => failed.suggesting(format!("The publisher's page is {at}")),
    }
}

/// The id `search` gives a table: `finances:sheet:tax-revenue`, or for one of a bulletin
/// `finances:sheet:monthly-budget_tax-revenue`.
fn document_id((publication, table): Document) -> Option<DocumentId> {
    let (publisher, series) = publication.id.split_once('/')?;
    let key = match table {
        Some(table) => format!("{series}_{}", table.id),
        None => series.to_owned(),
    };
    DocumentId::new(publisher, DocumentKind::Sheet, &key).ok()
}

/// A table as text, one row a line, for a client that reads documents.
fn document(
    id: &DocumentId,
    table: &ResultEnvelope<PublicationTable>,
) -> tn_mcp_common::FetchedDocument {
    let data = &table.data;
    let mut text = data.title.clone();
    if let Some(issue) = &data.issue {
        text.push_str(&format!(", {} to {}", issue.period_start, issue.period_end));
    }
    if let Some(unit) = &data.unit {
        text.push_str(", in ");
        text.push_str(unit);
    }
    // A named column says elsewhere what it counts.
    for (key, column) in data.columns.iter().map(|column| (column.key(), column)) {
        if column.name.is_some() {
            let days = column.months.as_deref().unwrap_or("the year");
            let (label, year) = (&column.label, column.year);
            text.push_str(&format!("\n{key}: {label}, {days}, {year}"));
        }
    }
    text.push_str("\n\nrow | label | values by column");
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
    caveats.extend(data.note.clone());
    caveats.extend(data.known_faults.iter().cloned());
    caveats.extend(data.left_out.rows.iter().map(|row| {
        format!(
            "the row `{}` is printed and not given: {}",
            row.label, row.why
        )
    }));
    caveats.extend(data.left_out.values.iter().map(|value| {
        format!(
            "`{}` in {} is printed as {} and not given: {}",
            value.label, value.column, value.printed, value.why
        )
    }));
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
            portal: id.portal().to_owned(),
            retrieved_at: table.source.retrieved_at.clone(),
            terms: table.source.terms.clone(),
            caveats,
        }),
    })
}

/// The first pages of a document, for a client that reads documents.
fn text_document(
    id: &DocumentId,
    answer: &ResultEnvelope<PublicationText>,
) -> tn_mcp_common::FetchedDocument {
    let data = &answer.data;
    let mut text = format!("{} ({})", data.issue.title, data.issue.issue);
    for page in &data.pages {
        text.push_str(&format!("\n\n[page {}]\n{}", page.number, page.text));
    }
    let mut caveats: Vec<String> = answer.caveats.iter().map(Caveat::describe).collect();
    caveats.extend(data.note.clone());
    if data.next_page.is_some() {
        caveats.push(format!(
            "these are the first {} of {} pages; `read_publication_text` reads the others",
            data.returned, data.total_pages
        ));
    }
    tn_mcp_common::FetchedDocument::new(tn_mcp_common::FetchedParts {
        id: id.to_string(),
        title: data.title.clone(),
        text,
        url: answer.source.url.clone(),
        metadata: Some(tn_mcp_common::DocumentMetadata {
            portal: id.portal().to_owned(),
            retrieved_at: answer.source.retrieved_at.clone(),
            terms: answer.source.terms.clone(),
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
    tn_html_crawl::to_failure(error, "`list_publications` gives the ministry's pages.")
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
            .with_title("Tunisia budget, debt, energy, food price and rainfall publications")
            .with_description("Read-only access to the budget and public debt tables and finance laws of the Tunisian Ministry of Finance, to the energy reports and balances of the ministry of energy, and to the wholesale food prices and daily rainfall of the agriculture observatory.")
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

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A refusal quotes what the page prints where a heading should be. The page is a file
    /// from outside, so its hidden characters must not reach the assistant.
    #[test]
    fn a_refusal_quotes_the_page_without_its_hidden_characters() {
        let publication = PUBLICATIONS.iter().find(|p| !p.tables().is_empty());
        let table = publication.and_then(|p| p.tables().first()).unwrap();
        let url = url::Url::parse("https://www.finances.gov.tn/a.pdf").unwrap();
        let title = "Résultats Provisoires de l'Exécution du Budget de l'Etat à fin Mai 2025";
        let issue = issues::issues_of(
            Kind::Bulletin,
            &[Entry {
                title: title.to_owned(),
                url,
            }],
        );
        let hidden = "LF\u{202E}X\u{E0041}\u{200B}";
        for why in [
            Why::UnknownLayout(format!("the heading `{hidden}` is not known")),
            Why::FailedChecks(vec![format!("{hidden}: it is not the sum of its parts")]),
        ] {
            let refused = Refused { page: Some(6), why };
            let failure = refusal(
                table,
                Kind::Bulletin,
                &refused,
                issue.first().unwrap(),
                true,
            );
            let said = format!(
                "{} {}",
                failure.message(),
                failure.suggestion().unwrap_or_default()
            );
            assert!(said.contains("LFX"), "{said}");
            assert!(said.contains("a.pdf#page=6"), "{said}");
            assert!(
                !said.contains(tn_mcp_security::is_hidden_format),
                "{said:?}"
            );
        }
    }

    /// A line of the file that could not be read is not in the table, and a question for it is told so.
    #[test]
    fn a_row_that_was_left_out_is_named_when_it_is_asked_for() {
        let series = Series {
            sheet: "page 1".to_owned(),
            unit: None,
            columns: Vec::new(),
            rows: Vec::new(),
            notes: Vec::new(),
            gaps: Vec::new(),
            left_out: LeftOut {
                rows: vec![LeftOutRow {
                    label: "طبرقة".to_owned(),
                    why: "two numbers stand in one column".to_owned(),
                }],
                ..LeftOut::default()
            },
        };
        let told = |words| {
            let mut clean = Sanitiser::new(Budget::default());
            let failure = rows_named(words, &series, None, &mut clean).unwrap_err();
            failure.message().to_owned()
        };
        assert!(told("طبرقة").contains("two numbers stand in one column"));
        assert!(!told("باجة").contains("two numbers"));
    }
}
