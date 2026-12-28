//! Reading rows — from the DataStore when possible, from the file when not.
//!
//! # "Not queryable" is the answer, not the error
//!
//! 4.1% of national-catalog resources were DataStore-active on 2026-12-21. So a caller asking
//! for rows from a resource that has none is doing the normal thing, and
//! answering with an error would make the common case look like a fault.
//!
//! [`query_rows`] therefore returns a **successful** structured result when a
//! resource is not queryable: it says so, gives the download URL, and names
//! `read_tabular_resource`. The model gets a next step rather than a diagnosis.
//!
//! # Downloads are the untrusted path
//!
//! A resource URL comes from portal metadata, so it is attacker-influencable in
//! the general case and legitimately points off-host in the ordinary case — the
//! national catalog harvests the sector portals, and ~204 sampled resources
//! point at `openbaladiati.tn`. Downloads therefore go through
//! [`tn_http::PortalClient`] built for the URL's own host against
//! [`tn_http::HostAllowlist::portal_family`], which refuses anything outside
//! the known family, and through `tn-tabular`'s format allowlist, size caps and
//! zip-bomb checks.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{ByteBudget, Cache, Clock as _, SystemClock, policy::presets};
use tn_ckan_client::{CkanClient, DatastoreQuery, Resource};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, TransportObserver};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser, redact_url};
use tn_tabular::{Cell, IngestLimits, TabularFormat, TabularTable};
use url::Url;

use crate::catalog;
use crate::profile::{PortalId, PortalProfile};

/// The row window: 50 rows unasked, 500 at most.
///
/// The ceiling is not free to move — `the_row_window_stays_inside_the_security_budget`
/// holds it under [`Budget::max_rows`], because a call returning more than the
/// security layer's row budget would be a tool overrunning its own guard.
const ROWS: Window = Window::new(50, 500);

/// Arguments to `query_tabular_dataset`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct QueryArgs {
    /// Portal holding the resource. Omit for this server's default portal.
    #[serde(default)]
    pub portal: Option<PortalId>,
    /// Resource UUID, from `get_dataset_metadata`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub resource_id: String,
    /// Exact-match column filters, as `{"column": "value"}`, by the column names this tool
    /// returns. A control character in a name is shown, and accepted, written `\u{82}`,
    /// here and in `fields` and `sort`.
    ///
    /// CKAN's DataStore supports equality and full text only: no comparisons. Its SQL
    /// endpoint would add them and is not used by design: SQL written by a model is an
    /// injection surface.
    #[serde(default, deserialize_with = "tn_mcp_common::filters::scalar_map")]
    #[schemars(transform = tn_mcp_common::filters::scalar_values)]
    pub filters: Option<std::collections::BTreeMap<String, String>>,
    /// Full-text search within the resource, in the language of its rows, usually
    /// French or Arabic: translate an English word first.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// Columns to return, each a column of the resource. One that is not is refused, with the
    /// real columns named. Empty or absent returns all.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::list)]
    pub fields: Option<Vec<String>>,
    /// Sort keys, `column`, `column asc` or `column desc`, separated by commas, such as
    /// `annee desc, mois`. A column the resource lacks is refused, with the real ones named.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub sort: Option<String>,
    /// Rows to return, 1–500. Defaults to 50.
    #[serde(default)]
    #[schemars(transform = ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Arguments to `read_tabular_resource`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// Portal holding the resource. Omit for this server's default portal.
    #[serde(default)]
    pub portal: Option<PortalId>,
    /// Resource UUID, from `get_dataset_metadata`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub resource_id: String,
    /// Rows to return, 1–500. Defaults to 50.
    #[serde(default)]
    #[schemars(transform = ROWS.schema())]
    pub limit: Option<u32>,
    /// Rows to skip.
    #[serde(default)]
    pub offset: Option<u32>,
    /// Sheet to read, for a workbook, matched ignoring case. Omitted, the first sheet
    /// with rows is read, and the result lists the others in `sheets`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub sheet: Option<String>,
}

/// What came back from a row query.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum QueryOutcome {
    /// The resource is DataStore-backed and rows were returned.
    Rows {
        /// Columns, with the type CKAN reports.
        columns: Vec<QueryColumn>,
        /// The rows, as column-name to value maps.
        rows: Vec<serde_json::Map<String, serde_json::Value>>,
        /// Rows returned here.
        returned: usize,
        /// Rows matching the query in total, when the portal reports it.
        #[serde(skip_serializing_if = "Option::is_none")]
        total: Option<u64>,
        /// Offset for the next page, absent at the end.
        #[serde(skip_serializing_if = "Option::is_none")]
        next_offset: Option<u32>,
    },
    /// The resource has no DataStore entry — the common case.
    ///
    /// Not an error. The download URL and the tool that can read it are here.
    NotQueryable {
        /// Why rows are unavailable.
        reason: String,
        /// Declared format, when the portal states one.
        #[serde(skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// Where the file lives.
        download_url: String,
        /// What to call instead.
        next_step: String,
    },
}

/// One column of a DataStore result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct QueryColumn {
    /// Column name, verbatim.
    pub name: String,
    /// The type CKAN reports, which may not be the type of the data.
    pub datastore_type: String,
    /// How many of the returned cells of this column are a null, blank or an unexplained
    /// marker such as `n/a`. Absent when none is. Never a tag on a cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_states: Option<tn_mcp_common::value_state::ValueStateCounts>,
}

/// A row query's result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct QueryResult {
    /// Portal queried.
    pub portal: PortalId,
    /// Resource queried.
    pub resource_id: String,
    /// Rows, or the reason there are none.
    #[serde(flatten)]
    pub outcome: QueryOutcome,
}

/// A parsed file.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TabularResult {
    /// Portal the resource belongs to.
    pub portal: PortalId,
    /// Resource read.
    pub resource_id: String,
    /// Format parsed.
    pub format: String,
    /// Sheet, for workbooks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Every sheet the workbook has, in order, the one read included. Pass one as
    /// `sheet` to read it. Absent for a file without sheets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<String>,
    /// Columns with types inferred from the data, not from any declaration.
    pub columns: Vec<TabularColumn>,
    /// The row window requested.
    #[schemars(transform = tn_mcp_common::cell_rows)]
    pub rows: Vec<Vec<serde_json::Value>>,
    /// Rows in this window.
    pub returned: usize,
    /// Rows parsed from the file in total.
    pub total_rows_parsed: usize,
    /// Offset for the next window, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// How much to trust the column names.
    pub header_confidence: String,
    /// Where the file came from.
    pub source_url: String,
}

/// The fields of a parsed file's answer that this product computes (#184): each column's type
/// is inferred here, by sampling its cells with the shared number grammar. ADR-0001's boundary
/// rule has no `inferred` class; a type computed by a named method is `calculated`.
pub(crate) const TABULAR_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] = &[(
    "columns[].inferred_type",
    tn_mcp_common::FieldClass::Calculated,
)];

/// As [`TABULAR_FIELD_CLASSES`], when some column carries per-column value-state counts (#358),
/// which are computed here from the returned cells.
pub(crate) const TABULAR_FIELD_CLASSES_WITH_STATES: &[(&str, tn_mcp_common::FieldClass)] = &[
    (
        "columns[].inferred_type",
        tn_mcp_common::FieldClass::Calculated,
    ),
    (
        "columns[].value_states",
        tn_mcp_common::FieldClass::Calculated,
    ),
];

/// The fields of a DataStore row answer that this product computes: the per-column
/// value-state counts, present when some column has a null, blank or marker cell.
pub(crate) const QUERY_FIELD_CLASSES_WITH_STATES: &[(&str, tn_mcp_common::FieldClass)] = &[(
    "columns[].value_states",
    tn_mcp_common::FieldClass::Calculated,
)];

/// The derived fields the two row tools declare, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    let read = TABULAR_FIELD_CLASSES_WITH_STATES
        .iter()
        .map(|(path, class)| ("read_tabular_resource", *path, *class));
    let query = QUERY_FIELD_CLASSES_WITH_STATES
        .iter()
        .map(|(path, class)| ("query_tabular_dataset", *path, *class));
    read.chain(query).collect()
}

/// Counts for one DataStore column over the returned rows. Only a cell that is there is
/// counted: a JSON null is `missing`, blank text `empty`, a marker `unknown`.
fn datastore_column_states(
    rows: &[serde_json::Map<String, serde_json::Value>],
    column: &str,
) -> Option<tn_mcp_common::value_state::ValueStateCounts> {
    let mut counts = tn_mcp_common::value_state::ValueStateCounts::default();
    for cell in rows.iter().filter_map(|row| row.get(column)) {
        counts.record(tn_mcp_common::value_state::classify_json(cell));
    }
    counts.present()
}

/// Counts for one column of a parsed file over the returned window. A blank cell comes back
/// as a JSON null and is `empty`; text is classed by what it says.
fn table_column_states(
    window: &[Vec<serde_json::Value>],
    index: usize,
) -> Option<tn_mcp_common::value_state::ValueStateCounts> {
    let mut counts = tn_mcp_common::value_state::ValueStateCounts::default();
    for cell in window.iter().filter_map(|row| row.get(index)) {
        counts.record(tn_mcp_common::value_state::classify_table_cell(cell));
    }
    counts.present()
}

/// A parsed column.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TabularColumn {
    /// Name as it appears in the file, used verbatim.
    pub name: String,
    /// Type inferred by sampling the values actually present.
    pub inferred_type: String,
    /// How many of the returned cells of this column are blank or an unexplained marker such
    /// as `n/a`. Absent when none is. Never a tag on a cell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_states: Option<tn_mcp_common::value_state::ValueStateCounts>,
}

/// The terms of the dataset a resource belongs to, for the answer built from it.
///
/// One `package_show` for the parent, because a resource record carries no licence. If the
/// resource names no parent or the portal does not answer for it, the answer still carries
/// the register reference of the portal and the resource's own update date, with the
/// licence left `null`: not knowing the licence is not the same as the record stating none,
/// and the marker for that is only set when a record was read and carried none.
pub(crate) async fn resource_terms(
    client: &CkanClient,
    profile: &PortalProfile,
    resource: &Resource,
) -> tn_mcp_common::terms::SourceTerms {
    let mut clean = Sanitiser::new(Budget::default());
    let portal = profile.id.as_str();
    let updated = resource.last_modified.as_deref();
    let package = match resource.package_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => client.package_show(id).await.ok(),
        None => None,
    };
    let Some(package) = package else {
        let mut terms = tn_mcp_common::terms::SourceTerms::for_portal(portal);
        terms.source_updated_at = clean.optional(updated);
        return terms;
    };
    let producer = package.organization.as_ref().and_then(|o| {
        clean.optional(
            o.title
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .or(Some(o.name.as_str())),
        )
    });
    let terms = catalog::resource_terms(
        portal,
        producer.as_deref(),
        &package.license_id,
        &package.license_title,
        &package.license_url,
        updated,
        &mut clean,
    );
    catalog::with_package_period(terms, &package, &mut clean)
}

/// A column name as shown to the caller: each control character written `\u{82}`.
///
/// A recorded openculture resource has fields whose true names carry CP850 bytes decoded as
/// U+0082 and U+008A. Cleaning the shown name dropped them, so the name the caller saw was
/// not the field, and the true name was refused as a filter key (#285). The escaped form is
/// plain text, survives the sanitiser, and [`unescape_column`] turns it back, so a name shown
/// can be passed back unchanged.
pub(crate) fn escape_column(name: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_control() {
            let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
        } else {
            out.push(c);
        }
    }
    out
}

/// The inverse of [`escape_column`]: `\u{82}` written for a control character becomes that
/// character. Only an escape that names a control character is turned back, so any other
/// text, a backslash included, is left as it is.
pub(crate) fn unescape_column(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(at) = rest.find("\\u{") {
        out.push_str(rest.get(..at).unwrap_or_default());
        let after = rest.get(at + 3..).unwrap_or_default();
        let decoded = after.split_once('}').and_then(|(hex, tail)| {
            let c = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)?;
            (c.is_control() && !hex.is_empty() && hex.len() <= 6).then_some((c, tail))
        });
        match decoded {
            Some((c, tail)) => {
                out.push(c);
                rest = tail;
            }
            None => {
                out.push_str("\\u{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The format a resource declares: its `format`, or, when that is absent or blank, its
/// `mimetype`. An empty string is what some portals send for a format they did not fill in,
/// and it used to win over a usable mimetype (#285).
fn declared_format(resource: &Resource) -> &str {
    [resource.format.as_deref(), resource.mimetype.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|hint| !hint.is_empty())
        .unwrap_or("")
}

/// The columns a refusal names, at most this many, each cleaned.
const NAMED_COLUMNS: usize = 30;

/// A sort direction word, lower-cased, if `word` is one.
fn direction_of(word: &str) -> Option<&'static str> {
    if word.eq_ignore_ascii_case("asc") {
        Some("asc")
    } else if word.eq_ignore_ascii_case("desc") {
        Some("desc")
    } else {
        None
    }
}

/// What a `sort` or `fields` argument is checked for before any request: no control
/// characters (a column whose true name holds one is written `\u{82}`, so a raw control
/// character is never a column) and no empty key. The columns themselves are checked
/// against the resource's own by [`checked_projection`], which needs one request; this
/// does not, so a malformed value costs none.
fn check_projection_syntax(
    sort: Option<&str>,
    fields: Option<&[String]>,
) -> Result<(), ToolFailure> {
    if let Some(sort) = sort {
        if sort.chars().any(char::is_control) {
            return Err(ToolFailure::invalid_arguments(
                "`sort` holds a control character. Write `column`, `column asc` or \
                 `column desc`, separated by commas. Nothing was run.",
            ));
        }
        if sort.split(',').any(|key| key.trim().is_empty()) {
            return Err(ToolFailure::invalid_arguments(
                "`sort` has an empty key. Write `column`, `column asc` or `column desc`, \
                 separated by commas, such as `Date desc, _id asc`. Nothing was run.",
            ));
        }
    }
    if let Some(fields) = fields {
        for field in fields {
            if field.trim().is_empty() || field.chars().any(char::is_control) {
                return Err(ToolFailure::invalid_arguments(
                    "`fields` has an empty entry or one with a control character; name a \
                     column of the resource in each. Nothing was run.",
                ));
            }
        }
    }
    Ok(())
}

/// The refusal for a column the resource does not have, naming the ones it does.
fn unknown_column(what: &str, given: &str, known: &[String]) -> ToolFailure {
    let mut clean = Sanitiser::new(Budget::default());
    let shown: Vec<String> = known
        .iter()
        .take(NAMED_COLUMNS)
        .map(|name| format!("`{}`", clean.text(&escape_column(name))))
        .collect();
    let more = known.len().saturating_sub(NAMED_COLUMNS);
    let listed = if more == 0 {
        shown.join(", ")
    } else {
        format!("{} and {more} more", shown.join(", "))
    };
    ToolFailure::invalid_arguments(format!(
        "`{what}` names `{}`, which is not a column of this resource. Its columns are {listed}. \
         Nothing was run.",
        clean.text(&escape_column(given))
    ))
    .suggesting(
        "Call `get_resource_schema` for the current columns; the list here is what the portal \
         reported just now, so a column that is missing was not there.",
    )
}

/// `sort` and `fields` checked against the resource's `known` columns, and `sort` written
/// as CKAN takes it: `column direction` keys joined by commas.
///
/// The grammar is `key (, key)*` with `key = column [asc|desc]`, the direction in any
/// case. A column is matched whole first, because real column names hold spaces
/// (`Nom de festival`), so `name sideways` is a malformed direction on `name` only when
/// `name sideways` is not itself a column. A column whose name holds a comma cannot be
/// sorted on, since CKAN splits the list at commas; it can still be selected in `fields`.
fn checked_projection(
    sort: Option<&str>,
    fields: Option<&[String]>,
    known: &[String],
) -> Result<Option<String>, ToolFailure> {
    if known.is_empty() {
        // A portal that reported no columns cannot be checked against; leave both to it
        // rather than refuse every column.
        return Ok(sort.map(unescape_column));
    }
    if let Some(fields) = fields {
        for field in fields {
            let column = unescape_column(field);
            if !known.contains(&column) {
                return Err(unknown_column("fields", field, known));
            }
        }
    }
    let Some(sort) = sort else {
        return Ok(None);
    };
    let mut keys = Vec::new();
    for key in sort.split(',') {
        let key = unescape_column(key.trim());
        let is_column = |name: &str| known.iter().any(|k| k == name);
        if is_column(&key) {
            keys.push(format!("{key} asc"));
            continue;
        }
        let Some((column, word)) = key.rsplit_once(char::is_whitespace) else {
            return Err(unknown_column("sort", &key, known));
        };
        let column = column.trim_end();
        match (is_column(column), direction_of(word)) {
            (true, Some(direction)) => keys.push(format!("{column} {direction}")),
            (true, None) => {
                return Err(ToolFailure::invalid_arguments(format!(
                    "`sort` direction `{}` after `{}` is not `asc` or `desc`. Nothing was run.",
                    Sanitiser::new(Budget::default()).text(word),
                    Sanitiser::new(Budget::default()).text(&escape_column(column)),
                ))
                .suggesting(
                    "Write `column`, `column asc` or `column desc`, separated by commas.",
                ));
            }
            (false, Some(_)) => return Err(unknown_column("sort", column, known)),
            (false, None) => return Err(unknown_column("sort", &key, known)),
        }
    }
    Ok(Some(keys.join(", ")))
}

/// Run a row query, degrading to a download pointer when there is no DataStore.
pub(crate) async fn query_rows(
    client: &CkanClient,
    profile: &PortalProfile,
    args: &QueryArgs,
) -> Result<ResultEnvelope<QueryResult>, ToolFailure> {
    let resource_id = catalog::checked_resource_id(&args.resource_id)?;
    let limit = ROWS.resolve(args.limit);
    let offset = args.offset.unwrap_or(0);

    // Before any request: what `sort` and `fields` can be refused for without knowing the
    // resource (#214).
    let sort_text = args
        .sort
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let fields_given = args.fields.as_deref().filter(|f| !f.is_empty());
    check_projection_syntax(sort_text, fields_given)?;

    let resource = client.resource_show(resource_id).await?;
    let terms = resource_terms(client, profile, &resource).await;

    if !resource.datastore_active {
        return Ok(not_queryable(profile, resource_id, &resource).with_terms(terms));
    }

    // The columns the resource really has, asked for only when `sort` or `fields` name
    // some, so a plain query costs what it did. A column that is not there is refused here,
    // with the real ones named, instead of costing a round trip and a retry for CKAN's
    // own refusal.
    let sort_checked = if sort_text.is_some() || fields_given.is_some() {
        let page = client.datastore_search(resource_id, 1, 0).await?;
        let known: Vec<String> = page.fields.iter().map(|f| f.id.clone()).collect();
        checked_projection(sort_text, fields_given, &known)?
    } else {
        None
    };

    let mut query = DatastoreQuery::new(limit).offset(offset);
    if let Some(filters) = &args.filters {
        for (column, value) in filters {
            // Column names reach CKAN inside a JSON object, which the client serialises
            // rather than concatenates, so what a name holds cannot reach the request line.
            // A control character in a real field name is written `\u{82}` in the names
            // this tool shows, and read back here (#285).
            if column.trim().is_empty() {
                return Err(ToolFailure::new(
                    ToolErrorKind::InvalidArguments,
                    format!("filter column {column:?} is not a usable column name"),
                ));
            }
            query = query.filter(unescape_column(column), value.clone());
        }
    }
    if let Some(fields) = &args.fields
        && !fields.is_empty()
    {
        query = query.fields(
            fields
                .iter()
                .map(|f| unescape_column(f))
                .collect::<Vec<_>>(),
        );
    }
    if let Some(text) = args
        .query
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        query = query.text(text);
    }
    if let Some(sort) = sort_checked {
        query = query.sort(sort);
    }

    let page = client.datastore_query(resource_id, &query).await?;

    // The same rule as every paged tool (#154), when the portal says how many rows match:
    // an offset at or past them is refused, not answered with an empty page. DataStore
    // without a total cannot be checked, and an empty page without `next_offset` is the
    // answer there.
    if let Some(total) = page.total {
        tn_mcp_common::check_offset(
            offset as usize,
            usize::try_from(total).unwrap_or(usize::MAX),
        )?;
    }

    let returned = page.records.len();
    // Not `tn_mcp_common::next_offset`: DataStore does not always report a
    // total, and `None` there has to mean "no next page is offered" rather than
    // being folded into a zero, which would read as "you have seen everything".
    let consumed = u64::from(offset) + returned as u64;
    let next_offset = page
        .total
        .filter(|total| consumed < *total)
        .map(|_| offset + returned as u32);

    let mut caveats = Vec::new();
    if page.fields.iter().all(|f| f.field_type == "text") && !page.fields.is_empty() {
        caveats.push(Caveat::UncertainHeader {
            detail: "every column on this resource is typed `text` upstream, including any \
                     numeric readings — parse values rather than trusting the declared type"
                .to_owned(),
        });
    }

    // Column names and every cell in the window. `Sanitiser::row` walks the
    // record rather than naming fields, because which fields are strings is a
    // property of the resource and not of this code.
    let mut clean = Sanitiser::new(Budget::default());
    let mut columns: Vec<QueryColumn> = page
        .fields
        .into_iter()
        .map(|f| QueryColumn {
            name: clean.text(&escape_column(&f.id)),
            // `text`, `numeric`, `timestamp` — CKAN's own vocabulary, not the
            // publisher's. Still bytes from the portal's JSON, so cleaned as an
            // identifier: a real type is unchanged, a forged one loses what it
            // hides (SEC-10).
            datastore_type: clean.identifier(&f.field_type),
            value_states: None,
        })
        .collect();
    let rows: Vec<_> = page
        .records
        .iter()
        .map(|record| {
            let named: serde_json::Map<String, serde_json::Value> = record
                .iter()
                .map(|(key, value)| (escape_column(key), value.clone()))
                .collect();
            clean.row(&named)
        })
        .collect();
    caveats.extend(text_caveats(&clean));
    for column in &mut columns {
        column.value_states = datastore_column_states(&rows, &column.name);
    }
    let declared: &[(&str, tn_mcp_common::FieldClass)] =
        if columns.iter().any(|c| c.value_states.is_some()) {
            QUERY_FIELD_CLASSES_WITH_STATES
        } else {
            &[]
        };

    let result = QueryResult {
        portal: profile.id,
        resource_id: resource_id.to_owned(),
        outcome: QueryOutcome::Rows {
            columns,
            rows,
            returned,
            total: page.total,
            next_offset,
        },
    };

    // `None`: this path queries the DataStore directly and caches nothing, so there is
    // no age to report and stating one would be its own invention.
    Ok(finish(
        result,
        profile,
        Source::DataStore(resource_id),
        caveats,
        tn_mcp_common::CacheAge::NOW,
    )
    .with_terms(terms)
    .with_field_classes(declared))
}

/// Both texts that route a model from a resource to the tool that reads it: the catalog's
/// access hint and, for a resource outside the DataStore, the `next_step` of
/// `query_tabular_dataset`'s refusal. Built from a format, a DataStore flag and a URL so the
/// conformance suite can check them without a portal (`routing.rs`, #255). Not part of the
/// tool contract.
#[doc(hidden)]
#[must_use]
pub fn resource_routing_hints(
    portal: PortalId,
    format: Option<&str>,
    datastore_active: bool,
    url: &str,
) -> Vec<String> {
    let resource = Resource {
        id: "7940df8b-7f90-4b59-83e4-fa58b37c8a7b".into(),
        package_id: None,
        name: Some("f".into()),
        name_ar: None,
        description: None,
        format: format.map(str::to_owned),
        url: url.into(),
        datastore_active,
        mimetype: None,
        size: None,
        last_modified: None,
        created: None,
        extra: Default::default(),
    };
    let mut hints = vec![catalog::access_hint(
        &resource,
        &mut Sanitiser::new(Budget::default()),
    )];
    if !datastore_active
        && let QueryOutcome::NotQueryable { next_step, .. } =
            not_queryable(&PortalProfile::of(portal), "res-1", &resource)
                .data
                .outcome
    {
        hints.push(next_step);
    }
    hints
}

/// The degradation path: a structured answer, not a failure.
fn not_queryable(
    profile: &PortalProfile,
    resource_id: &str,
    resource: &Resource,
) -> ResultEnvelope<QueryResult> {
    // The degradation path serves portal-authored text like every other path, and was
    // the one that did not say so: `format` went into the answer raw, was interpolated
    // raw into `next_step`, and `finish` was handed an empty caveat list. Every sibling
    // outcome in this module cleans and labels; this one is the common case, reached by
    // roughly 96% of the national catalog's resources.
    let mut clean = Sanitiser::new(Budget::default());
    let format = resource
        .format
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .map(|f| clean.text(f).to_ascii_uppercase());

    // Checked before the format, as the catalog's access hint does: a file on a host that
    // serves nothing is not worth a `read_tabular_resource` call (#255).
    let dead_host = crate::catalog::orphaned_host(&resource.url);
    let next_step = match dead_host {
        Some((host, why)) => crate::catalog::not_retrievable_hint(host, why),
        None => tn_mcp_common::routing::next_step(
            tn_mcp_common::routing::route(format.as_deref()),
            Some(resource_id),
        ),
    };

    let result = QueryResult {
        portal: profile.id,
        resource_id: resource_id.to_owned(),
        outcome: QueryOutcome::NotQueryable {
            reason: "this resource is not loaded into CKAN's DataStore, so it has no rows to \
                     query. That is the usual case rather than a fault: most resources in \
                     this family are files."
                .to_owned(),
            format,
            // As a link the model reads: re-serialised, so whatever a hostile portal
            // hid in it is percent-encoded (SEC-10).
            download_url: crate::catalog::link(&resource.url, &mut clean),
            next_step,
        },
    };

    let mut caveats = vec![Caveat::PortalSourcedText];
    if clean.changed() {
        caveats.push(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
    }
    // Cites the call that answered: `resource_show`, which said the resource holds no
    // DataStore table. Not `datastore_search`, which was never sent and which CKAN
    // answers with Not Found for such a resource (review CORR-01).
    finish(
        result,
        profile,
        Source::Record(resource_id),
        caveats,
        tn_mcp_common::CacheAge::NOW,
    )
}

/// A parsed file with the resource record that located it: what the parsed-file cache holds.
///
/// The download URL and declared format are kept with the table so a fresh entry answers
/// without asking the portal where the file is (#153). The entry ages with the file; the
/// URL is compared with the portal's current one when the entry is refreshed.
#[derive(Debug, Serialize, serde::Deserialize)]
pub struct ParsedFile {
    table: TabularTable,
    /// Kept as text: it was parsed with `Url::parse` before it was stored.
    url: String,
    /// The format the table was parsed as, as `TabularFormat` displays it.
    format: String,
    /// The dataset's producer, licence as published and update date, read when the file was
    /// fetched (#178), so a cached read reports them without asking the portal (#153).
    /// `None` in an entry written before the field existed.
    #[serde(default)]
    terms: Option<tn_mcp_common::terms::SourceTerms>,
}

impl ParsedFile {
    /// A parsed table, the URL it was downloaded from and the format it was parsed as.
    #[must_use]
    pub fn new(table: TabularTable, url: &Url, format: TabularFormat) -> Self {
        Self {
            table,
            url: url.to_string(),
            format: format.to_string(),
            terms: None,
        }
    }

    /// The same file with the source terms that were read when it was fetched.
    #[must_use]
    pub fn with_terms(mut self, terms: tn_mcp_common::terms::SourceTerms) -> Self {
        self.terms = Some(terms);
        self
    }

    /// The URL the file was downloaded from.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The table, for the byte budget: the URL is a few hundred bytes and not counted.
    fn approximate_bytes(&self) -> usize {
        self.table.approximate_bytes()
    }
}

/// Download a resource file and return a typed row window.
///
/// Public so a live test can exercise the whole path — the wiring between the
/// download URL and the transport caveat is not observable from inside the
/// module.
pub async fn read_tabular(
    client: &CkanClient,
    profile: &PortalProfile,
    cache: &Cache<ParsedFile>,
    downloads: &Arc<Downloads>,
    args: &ReadArgs,
) -> Result<ResultEnvelope<TabularResult>, ToolFailure> {
    let resource_id = catalog::checked_resource_id(&args.resource_id)?;
    let limit = ROWS.resolve_usize(args.limit);
    let offset = args.offset.unwrap_or(0) as usize;

    // One entry per sheet read: the first sheet with rows under the resource's own key,
    // as before, and a named sheet under a key of its own. The name is hashed rather than
    // embedded, because a sheet name is the workbook's text and a key is a file name.
    let sheet = args
        .sheet
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let key = tn_mcp_common::cache_key(&match &sheet {
        None => format!("tabular-{}-{resource_id}", profile.id.as_str()),
        Some(name) => format!(
            "tabular-{}-{resource_id}-sheet-{}",
            profile.id.as_str(),
            tn_tabular::sheet_key(name)
        ),
    })?;

    // One binding, used to parse and then to report: `caveats` needs the cap
    // that was applied, and it cannot read it back off the table.
    let limits = IngestLimits::default();
    let parse_with = limits.clone();

    // The resource record is resolved inside the refresh, not before the cache is asked
    // (#153, ADR-0010). A fresh entry already holds the record's download URL and format,
    // so paging through a cached file costs no `resource_show`, and a stale entry whose
    // refresh fails at the metadata call is still served, labelled stale, from its grace.
    // The entry ages with the file, so a re-pointed file can be served for up to the stated
    // maximum age and the answer says how old it is.
    //
    // `get_or_refresh` rather than `get` and a hand-rolled miss, which is what this was:
    // it refreshes a stale entry and falls back to it only when the refresh fails, which
    // is what `Caveat::Stale` claims, and it collapses concurrent callers for one key into
    // one download. This is the site that fetches whole spreadsheets.
    let downloads = Arc::clone(downloads);
    let wanted = sheet.clone();
    let client = client.clone();
    let profile_for_refresh = *profile;
    let resource_for_refresh = resource_id.to_owned();
    tn_mcp_common::progress::phase("downloading and parsing the file");
    let cached = cache
        .get_or_refresh_remembering(
            &key,
            || async move {
                let resource = client.resource_show(&resource_for_refresh).await?;

                // Format is decided before anything is fetched, so an unreadable resource
                // costs no download at all.
                let format_hint = declared_format(&resource);
                let format = TabularFormat::parse(format_hint)?;

                let url = Url::parse(&resource.url).map_err(|e| {
                ToolFailure::new(
                    ToolErrorKind::UpstreamRejected,
                    format!(
                        "the portal gave an unusable download URL for {resource_for_refresh}: {e}"
                    ),
                )
            })?;
                // Read with the file, after the format and the URL were accepted, and kept
                // with the entry: a cached read then costs no `package_show` either.
                let terms = resource_terms(&client, &profile_for_refresh, &resource).await;
                // Taken before the download and kept until the parse ends, so the files
                // that wait for a parsing slot are a few, not one per caller (#161).
                let mut held = tn_mcp_common::admission::process().hold_file().await?;
                let bytes = downloads.fetch(&url).await?;
                held.holding(bytes.len());
                let table = tn_mcp_common::off_the_workers("parsing the spreadsheet", move || {
                    let _held = held;
                    tn_tabular::isolation::parse_sheet_isolated(
                        &bytes,
                        format,
                        &parse_with,
                        wanted.as_deref(),
                    )
                })
                .await?;
                Ok::<_, ToolFailure>(ParsedFile::new(table, &url, format).with_terms(terms))
            },
            failure_repeats,
        )
        .await?;
    let parsed = cached.value;
    let url = Url::parse(&parsed.url).map_err(|e| {
        ToolFailure::new(
            ToolErrorKind::Internal,
            format!("a cached download URL for {resource_id} no longer parses: {e}"),
        )
    })?;
    let format = parsed.format.clone();
    // An entry written before the terms were stored still names the portal's register entry.
    let terms = parsed
        .terms
        .clone()
        .unwrap_or_else(|| tn_mcp_common::terms::SourceTerms::for_portal(profile.id.as_str()));

    // Handed to `finish` rather than pushed here, so the caveat and the timestamp come
    // from the one fact and cannot disagree.
    let stale_age =
        tn_mcp_common::CacheAge::new(cached.freshness.age(), cached.freshness.is_stale());
    let mut caveats = Vec::new();
    let table = &parsed.table;

    // Truncation and header confidence are properties of the table, so the
    // sentences describing them live with the table. Freshness is not — it
    // comes from this crate's cache, which is why the `Stale` arm above stays
    // here.
    caveats.extend(tn_tabular::mcp::caveats(table, &limits));

    let total = table.row_count();

    // Every text cell in a file downloaded from a government portal, plus the
    // sheet and column names the file declares.
    let sanitising = tn_observability::stage("sanitise");
    let mut clean = Sanitiser::new(Budget::default());
    let window: Vec<Vec<serde_json::Value>> =
        tn_mcp_common::slice_page(&table.rows, offset, limit)?
            .iter()
            .map(|row| row.iter().map(|c| cell_to_json(c, &mut clean)).collect())
            .collect();
    let returned = window.len();
    let next_offset = tn_mcp_common::next_offset(offset, returned, total);

    let read = clean.optional(table.sheet_name.as_deref());
    let sheets: Vec<String> = table.sheet_names.iter().map(|s| clean.text(s)).collect();
    caveats.extend(tn_tabular::mcp::other_sheets(
        read.as_deref(),
        &sheets,
        sheet.is_some(),
    ));
    let columns: Vec<TabularColumn> = table
        .columns
        .iter()
        .enumerate()
        .map(|(index, c)| TabularColumn {
            name: clean.text(&c.name),
            // Not cleaned: this crate's own inferred-type names.
            inferred_type: format!("{:?}", c.inferred_type).to_lowercase(),
            value_states: table_column_states(&window, index),
        })
        .collect();
    // After the last field has been through, not before.
    caveats.extend(text_caveats(&clean));
    sanitising.finish();

    let declared = if columns.iter().any(|c| c.value_states.is_some()) {
        TABULAR_FIELD_CLASSES_WITH_STATES
    } else {
        TABULAR_FIELD_CLASSES
    };
    let result = TabularResult {
        portal: profile.id,
        resource_id: resource_id.to_owned(),
        format,
        sheet: read,
        sheets,
        columns,
        rows: window,
        returned,
        total_rows_parsed: total,
        next_offset,
        header_confidence: table.header_confidence.as_str().to_owned(),
        source_url: redact_url(&url),
    };

    // `Some(&url)`: this is the URL the bytes actually came from, which on a
    // harvested resource is a different host — and sometimes a different
    // scheme — from the portal that named it.
    Ok(
        finish(result, profile, Source::Download(&url), caveats, stale_age)
            .with_terms(terms)
            .with_field_classes(declared),
    )
}

/// A PDF resource's text.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PdfResult {
    /// Portal the resource belongs to.
    pub portal: PortalId,
    /// Resource read.
    pub resource_id: String,
    /// Pages, in document order, from `from_page`.
    pub pages: Vec<String>,
    /// The number of the first page returned, from 1.
    pub from_page: usize,
    /// Pages returned here.
    pub returned: usize,
    /// Pages the document holds.
    pub total_pages: usize,
    /// The page to pass as `from_page` to read on, absent when the last page is here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_page: Option<u32>,
    /// Where the file came from.
    pub source_url: String,
}

/// What reads a resource, decided from its declared format alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadableAs {
    /// PDF text, by [`read_pdf`].
    Pdf,
    /// A table, by [`read_tabular`].
    Table,
    /// Neither reader handles it (GeoJSON, ZIP, an API endpoint, no format at all).
    Neither,
}

impl ReadableAs {
    /// The reader for a declared `format`, falling back to the MIME type: the same hint,
    /// in the same order, that both readers use.
    #[must_use]
    pub(crate) fn of(format: Option<&str>, mimetype: Option<&str>) -> Self {
        let hint = format.or(mimetype).unwrap_or("");
        if hint.to_ascii_lowercase().contains("pdf") {
            Self::Pdf
        } else if TabularFormat::parse(hint).is_ok() {
            Self::Table
        } else {
            Self::Neither
        }
    }
}

/// Arguments to `read_pdf_resource`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PdfArgs {
    /// Portal holding the resource. Omit for this server's default portal.
    #[serde(default)]
    pub portal: Option<PortalId>,
    /// Resource UUID, from `get_dataset_metadata`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub resource_id: String,
    /// Pages to return, 1–50. Defaults to 10.
    ///
    /// Small by default because a page of a government report is far more text
    /// than a row of a table, and the budget is the model's context.
    #[serde(default)]
    #[schemars(transform = PAGES.schema())]
    pub pages: Option<u32>,
    /// The page to start from, from 1: the `next_page` a result gave. Defaults to 1.
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub from_page: Option<u32>,
}

/// The page window: 10 pages unasked, 50 at most.
///
/// Smaller than the row window because a page of a government report is far
/// more text than a row of a table, and the budget being spent is the model's
/// context.
const PAGES: Window = Window::new(10, 50);

/// What a window of a PDF's pages owes the caller, decided from the extracted text alone:
/// the caveats, and the page the next window starts at.
///
/// Apart from [`read_pdf`] so that each rule is tested on a [`tn_tabular::PdfText`] built
/// in the test, without a portal or a PDF (review TEST-06).
///
/// # Errors
///
/// [`ToolFailure`] of kind `invalid_arguments` when the window starts past the last page:
/// an empty list of pages would read as a document with nothing in it.
fn pdf_window(
    text: &tn_tabular::PdfText,
    from_page: usize,
    pages: usize,
) -> Result<(Vec<Caveat>, Option<u32>), ToolFailure> {
    // Past the end is the caller's mistake, and says how far the document goes.
    if text.pages.is_empty() {
        return Err(ToolFailure::invalid_arguments(format!(
            "`from_page` is {from_page}, but the document has {} pages",
            text.total_pages
        )));
    }

    let mut caveats = Vec::new();
    if text.truncated {
        caveats.push(Caveat::Truncated {
            returned: text.pages.len(),
            limit: pages,
        });
    }
    let window = text.first_page..text.first_page + text.pages.len();
    // A page whose content is too large to parse comes back empty, in its place. Said
    // here, or an empty page 7 reads as a blank page 7. Only the pages in this window.
    let skipped: Vec<u32> = text
        .skipped_pages
        .iter()
        .copied()
        .filter(|n| window.contains(&(*n as usize)))
        .collect();
    if !skipped.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "page(s) {} were not read: each would take more than {} bytes of memory to \
                 parse, which this server does not spend on one page. Such pages are usually \
                 maps or drawings; the file itself has them.",
                page_list(&skipped),
                text.page_limit_bytes
            ),
        });
    }
    // A page the parser failed on, said for the same reason.
    let failed: Vec<u32> = text
        .failed_pages
        .iter()
        .copied()
        .filter(|n| window.contains(&(*n as usize)))
        .collect();
    if !failed.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "page(s) {} could not be read: the PDF parser of this server fails on them. \
                 The file itself has them.",
                page_list(&failed)
            ),
        });
    }
    let skipped = [skipped, failed].concat();
    let turned: Vec<u32> = text
        .turned_pages
        .iter()
        .copied()
        .filter(|n| window.contains(&(*n as usize)))
        .collect();
    if !turned.is_empty() {
        caveats.push(Caveat::TransformedText {
            detail: format!(
                "the Arabic of page(s) {} was put in the order it is read. The file holds it in \
                 the order it is drawn. Compare a quotation with the page itself",
                page_list(&turned)
            ),
        });
    }
    let unreadable: Vec<(u32, usize)> = text
        .unreadable_words
        .iter()
        .copied()
        .filter(|(n, _)| window.contains(&(*n as usize)))
        .collect();
    if !unreadable.is_empty() {
        let pages: Vec<u32> = unreadable.iter().map(|(n, _)| *n).collect();
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} word(s) on page(s) {} are in a font that does not say which letters it \
                 draws. They stand here as `{}`; the page itself shows them",
                unreadable.iter().map(|(_, words)| words).sum::<usize>(),
                page_list(&pages),
                tn_mcp_common::UNREADABLE
            ),
        });
    }
    // Pages in this window with no text to speak of. Whether a document is a scan is
    // decided from the window and the first pages, not page by page, so a report with a
    // scanned annex passes and `from_page` into the annex would come back as pages of
    // nothing, presented as a success — the empty answer this tool exists to prevent
    // (review CORR-11).
    let textless: Vec<u32> = text
        .pages
        .iter()
        .enumerate()
        .filter(|(_, page)| !tn_tabular::pdf_page_reads_as_text(page))
        .filter_map(|(i, _)| u32::try_from(text.first_page + i).ok())
        .filter(|n| !skipped.contains(n))
        .collect();
    if !textless.is_empty() {
        let which = if textless.len() + skipped.len() == text.pages.len() {
            "every page in this window has".to_owned()
        } else {
            format!("page(s) {} have", page_list(&textless))
        };
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{which} no text: a scanned image, a drawing or a blank page. A scan needs \
                 OCR, which this server does not do; the file itself has the image"
            ),
        });
    }

    let next_page = text
        .truncated
        .then(|| u32::try_from(window.end).unwrap_or(u32::MAX));
    Ok((caveats, next_page))
}

/// Page numbers as `3, 4, 5, 9`, or `3-5, 9` once a run is three long.
fn page_list(numbers: &[u32]) -> String {
    let mut parts = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for &n in numbers {
        run = match run {
            Some((first, last)) if n == last + 1 => Some((first, n)),
            Some(done) => {
                parts.push(done);
                Some((n, n))
            }
            None => Some((n, n)),
        };
    }
    parts.extend(run);
    parts
        .into_iter()
        .map(|(first, last)| match last - first {
            0 => first.to_string(),
            1 => format!("{first}, {last}"),
            _ => format!("{first}-{last}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether a failed file read will fail the same way on the next call, so the cache may
/// remember it for its short window instead of downloading and parsing again (#167).
///
/// The size-limit, parse-budget and unsupported-resource failures are: they describe the
/// file. A portal that did not answer, or a parse that found no slot (marked retryable), is
/// not, and is asked again.
fn failure_repeats(failure: &ToolFailure) -> bool {
    match failure.kind() {
        ToolErrorKind::UnsupportedResource => true,
        ToolErrorKind::BudgetExceeded => !failure.is_retryable(),
        _ => false,
    }
}

/// A downloaded PDF with what the answer needs besides its bytes: what the cache holds.
///
/// The download URL and the source terms are read with the file and kept with it, so a page
/// served from the held file asks the portal for nothing: no `resource_show`, no
/// `package_show` (#157, as `ParsedFile` does for spreadsheets, #153).
#[derive(Debug, Serialize, serde::Deserialize)]
pub struct HeldPdf {
    bytes: Vec<u8>,
    /// Kept as text: it was parsed with `Url::parse` before it was stored.
    url: String,
    terms: tn_mcp_common::terms::SourceTerms,
    /// Not stored with the file: a held file starts with no refusal remembered.
    #[serde(skip)]
    refusals: Refusals,
}

/// The extraction refusals of one held PDF that will repeat, by the pages asked for (#437).
///
/// The file is held, and its text is extracted on every call, for the pages asked for. A
/// document the worker cannot finish therefore cost a worker process and a parsing slot,
/// for up to the run limit, each time the same pages were asked for. A refusal that will
/// repeat is kept here for the cache's negative window, and the same pages get it back
/// without an extraction. Kept with the held file, so it goes when the file does.
#[derive(Debug, Default)]
struct Refusals(std::sync::Mutex<Vec<Refusal>>);

#[derive(Debug)]
struct Refusal {
    from_page: usize,
    pages: usize,
    until: std::time::Instant,
    failure: ToolFailure,
}

impl Refusals {
    /// The windows remembered for one file; the oldest goes first.
    const MAX: usize = 16;

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Refusal>> {
        // Held only for the few lines below, none of which can panic.
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn recall(&self, from_page: usize, pages: usize) -> Option<ToolFailure> {
        let now = std::time::Instant::now();
        let mut kept = self.lock();
        kept.retain(|refusal| refusal.until > now);
        kept.iter()
            .find(|refusal| refusal.from_page == from_page && refusal.pages == pages)
            .map(|refusal| refusal.failure.clone())
    }

    fn keep(&self, from_page: usize, pages: usize, failure: &ToolFailure, window: Duration) {
        if window.is_zero() {
            return;
        }
        let now = std::time::Instant::now();
        let mut kept = self.lock();
        kept.retain(|refusal| {
            refusal.until > now && !(refusal.from_page == from_page && refusal.pages == pages)
        });
        if kept.len() >= Self::MAX {
            kept.remove(0);
        }
        kept.push(Refusal {
            from_page,
            pages,
            until: now + window,
            failure: failure.clone(),
        });
    }
}

/// Run `extract` for these pages of `file`, unless the same pages were refused within
/// `window` in a way that will repeat; then that refusal is returned and nothing runs.
///
/// What repeats is what [`failure_repeats`] says: a budget refusal that is not retryable
/// (the worker stopped at its time or memory limit, a document over the parse budget) and
/// an unsupported document. A call that found no parsing slot is tried again.
async fn extract_remembering<F, Fut>(
    file: &HeldPdf,
    from_page: usize,
    pages: usize,
    window: Duration,
    extract: F,
) -> Result<tn_tabular::PdfText, ToolFailure>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<tn_tabular::PdfText, ToolFailure>>,
{
    if let Some(refused) = file.refusals.recall(from_page, pages) {
        return Err(refused);
    }
    let outcome = extract().await;
    if let Err(failure) = &outcome
        && failure_repeats(failure)
    {
        file.refusals.keep(from_page, pages, failure, window);
    }
    outcome
}

impl HeldPdf {
    /// The file's size, for the byte budget; the URL and terms are a few hundred bytes.
    fn approximate_bytes(&self) -> usize {
        self.bytes.len()
    }
}

/// The PDF under `key`, downloaded (after one `resource_show`) only when it is not held
/// within the window.
///
/// Concurrent callers share one download. The age is that of the held copy, so a page
/// served from it says how old the file is.
async fn held_download<F, Fut>(
    files: &Cache<HeldPdf>,
    key: &tn_mcp_security::SafeKey,
    download: F,
) -> Result<(Arc<HeldPdf>, tn_mcp_common::CacheAge), ToolFailure>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<HeldPdf, ToolFailure>> + Send + 'static,
{
    let held = files
        .get_or_refresh_remembering(key, download, failure_repeats)
        .await?;
    let age = tn_mcp_common::CacheAge::new(held.freshness.age(), held.freshness.is_stale());
    Ok((held.value, age))
}

/// Download a PDF resource and return its text.
///
/// # Errors
///
/// [`ToolFailure`] when the resource is not a PDF, cannot be fetched, or holds
/// no text layer. The last is a *tool* error, not a protocol one: the model
/// needs to read "this is a scanned image" so it can stop asking.
pub async fn read_pdf(
    client: &CkanClient,
    profile: &PortalProfile,
    files: &Cache<HeldPdf>,
    downloads: &Arc<Downloads>,
    args: &PdfArgs,
) -> Result<ResultEnvelope<PdfResult>, ToolFailure> {
    let resource_id = catalog::checked_resource_id(&args.resource_id)?;
    let pages = PAGES.resolve_usize(args.pages);
    let from_page = args.from_page.unwrap_or(1).max(1) as usize;

    // The file is held, not its text: extraction is bounded to the window asked for, and
    // what a page of a document costs is the download. The resource record is read inside
    // the refresh, so every page after the first, within the parsed-file window, is served
    // from the held file with no portal call at all (#157, ADR-0010).
    tn_mcp_common::progress::phase("downloading the PDF");
    let key = tn_mcp_common::cache_key(&format!("pdf-{}-{resource_id}", profile.id.as_str()))?;
    let (client, profile_for_refresh) = (client.clone(), *profile);
    let (fetching, resource_for_refresh) = (Arc::clone(downloads), resource_id.to_owned());
    let (file, age) = held_download(files, &key, || async move {
        let resource = client.resource_show(&resource_for_refresh).await?;

        // Decided before anything is fetched, as with the tabular path: an XLSX
        // sent here should cost no download at all.
        let declared = declared_format(&resource);
        if !declared.to_ascii_lowercase().contains("pdf") {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!("resource {resource_for_refresh} is `{declared}`, not a PDF"),
            )
            .suggesting(tn_mcp_common::routing::not_a_pdf_suggestion()));
        }

        let url = Url::parse(&resource.url).map_err(|e| {
            ToolFailure::new(
                ToolErrorKind::UpstreamRejected,
                format!("the portal gave an unusable download URL for {resource_for_refresh}: {e}"),
            )
        })?;
        let terms = resource_terms(&client, &profile_for_refresh, &resource).await;
        // Bounded like a spreadsheet's download; the permit ends with the download, since
        // the file is then kept by the cache, which bounds what it holds (#161).
        let mut held = tn_mcp_common::admission::process().hold_file().await?;
        let bytes = fetching.fetch(&url).await?;
        held.holding(bytes.len());
        Ok(HeldPdf {
            bytes,
            url: url.to_string(),
            terms,
            refusals: Refusals::default(),
        })
    })
    .await?;
    let url = Url::parse(&file.url).map_err(|e| {
        ToolFailure::new(
            ToolErrorKind::Internal,
            format!("a held download URL for {resource_id} no longer parses: {e}"),
        )
    })?;
    let terms = file.terms.clone();
    let limits = IngestLimits::default().with_max_rows(pages);
    let file_at = redact_url(&url);
    tn_mcp_common::progress::phase("extracting the PDF's text");
    // Every refusal is a fact about the document, not a fault in the request — the
    // scanned-image case included, which is why it reaches the model as readable text
    // rather than an opaque protocol error. A document that would expand past the budget,
    // or that a worker could not finish, is a budget refusal, as for a spreadsheet, and is
    // remembered for these pages as a spreadsheet's is for the file (#437).
    let (held, remembered_for) = (Arc::clone(&file), files.policy().negative_window());
    let text = extract_remembering(&file, from_page, pages, remembered_for, || {
        tn_mcp_common::off_the_workers("reading the PDF", move || {
            tn_tabular::isolation::extract_pdf_pages_isolated(
                &held.bytes[..],
                &limits,
                from_page,
                &file_at,
            )
        })
    })
    .await?;

    let (mut caveats, next_page) = pdf_window(&text, from_page, pages)?;
    // A page of extracted PDF text is the least structured thing this family
    // returns and, until 2026-08-04, the only one that carried the label
    // without the treatment: the caveat said "untrusted" and the pages were
    // forwarded exactly as `lopdf` produced them.
    let sanitising = tn_observability::stage("sanitise");
    let mut clean = Sanitiser::new(Budget::default());
    let pages: Vec<String> = text.pages.iter().map(|p| clean.text(p)).collect();
    caveats.extend(text_caveats(&clean));
    sanitising.finish();

    let result = PdfResult {
        portal: profile.id,
        resource_id: resource_id.to_owned(),
        from_page: text.first_page,
        returned: pages.len(),
        total_pages: text.total_pages,
        next_page,
        pages,
        source_url: redact_url(&url),
    };

    Ok(finish(result, profile, Source::Download(&url), caveats, age).with_terms(terms))
}

/// File extensions that are not top-level domains, for [`host_is_really_a_filename`].
///
/// Deliberately excludes `zip` and `mov`, which really are gTLDs — a host
/// ending in one of those is implausible but not impossible, and this list must
/// never turn a working download into an error.
const NOT_A_TLD: &[&str] = &[
    "pdf", "csv", "xls", "xlsx", "doc", "docx", "ods", "odt", "ppt", "pptx", "rtf", "txt", "tsv",
    "json", "geojson", "xml", "kml", "shp", "jpg", "jpeg", "png",
];

/// Is this "host" actually a filename the portal published where a URL belongs?
///
/// Measured 2026-08-16 by `resource_host_survey_live`: **eleven** resources across
/// the national catalog carry URLs like `http://guide.pdf`, `http://plaintes.csv`
/// and `http://-01.pdf` — a bare filename with a scheme glued on, which
/// [`Url::parse`] accepts and reports a host for.
///
/// Without this check the caller is told **`HostNotAllowed`: guide.pdf**, which
/// says this server's policy refused a host. It did not. The portal published a
/// filename, there is no host, and no allowlist change could ever make that
/// resource readable. Reporting our policy for someone else's data error is the
/// same mistake as recording two portals as refusing connections when this
/// client was rejecting their certificates.
///
/// Narrow on purpose: it matches the observed corruption and nothing else. A
/// single-label host like `http://guide` is also nonsense but is left to the
/// allowlist, because guessing at what is *not* a hostname in general is a much
/// larger claim than reading a file extension.
fn host_is_really_a_filename(host: &str) -> Option<&'static str> {
    let extension = host.rsplit('.').next()?.to_ascii_lowercase();
    NOT_A_TLD.iter().copied().find(|ext| *ext == extension)
}

/// The download clients one server keeps — one per host — and where their
/// retries and failures are counted.
///
/// # Why a server keeps them, and keeps them per host
///
/// This used to call `PortalClient::for_host` on **every download**. The token bucket
/// then lived inside the client, so each call got a fresh bucket with its full burst,
/// and the rate limit this family measured and recorded in `rate.rs` never applied to
/// the one path that fetches whole files. A new client is also a new connection pool
/// and TLS setup, so every download paid a fresh handshake to a host it had just spoken
/// to. Since 2026-12-08 the bucket is the host's, process-wide, in `tn-http`; keeping a
/// client per host still saves the pool and the handshake.
///
/// Until 2026-12-08 the map was a process-wide `static`, and its clients reported their
/// retries to nobody: `upstream_retries` never counted the requests most likely to be
/// retried, whole-file downloads (CODE-09). A server now owns its `Downloads` and gives it
/// its counters. It is shared by every session, behind the server's `Arc`.
#[derive(Debug, Default)]
pub struct Downloads {
    clients: Mutex<BTreeMap<String, Arc<PortalClient>>>,
    observer: Option<Arc<dyn TransportObserver>>,
    /// Files a test serves in place of a download, by URL. Absent from release builds, so
    /// the allowlist is the only way a file reaches production code.
    #[cfg(test)]
    canned: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Downloads {
    /// Who these clients report to, for tests.
    #[cfg(test)]
    pub(crate) fn observer(&self) -> Option<&Arc<dyn TransportObserver>> {
        self.observer.as_ref()
    }

    /// Clients that report to `observer` — in a server, its `Metrics`.
    ///
    /// Deliberately not the portal registry's observer: a download that times out on
    /// a large file says nothing about whether the portal's API is answering.
    #[must_use]
    pub fn new(observer: Option<Arc<dyn TransportObserver>>) -> Self {
        Self {
            clients: Mutex::new(BTreeMap::new()),
            observer,
            #[cfg(test)]
            canned: Mutex::default(),
        }
    }

    /// Serve `bytes` for `url` without a network request, for tests.
    #[cfg(test)]
    pub(crate) fn serve_canned(&self, url: &str, bytes: Vec<u8>) {
        self.canned
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(url.to_owned(), bytes);
    }

    /// Fetch a resource file through the allowlist.
    ///
    /// The client is built for the URL's **own** host rather than the portal's,
    /// because harvested resources legitimately live elsewhere in the family. The
    /// allowlist is what makes that safe.
    async fn fetch(&self, url: &Url) -> Result<Vec<u8>, ToolFailure> {
        #[cfg(test)]
        if let Some(bytes) = self
            .canned
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(url.as_str())
        {
            return Ok(bytes.clone());
        }
        let host = url.host_str().ok_or_else(|| {
            ToolFailure::new(
                ToolErrorKind::HostNotAllowed,
                format!("download URL has no host: {}", redact_url(url)),
            )
        })?;

        // Before the allowlist, because the allowlist's answer would be true and
        // misleading. `UnsupportedResource` rather than `NotFound`: the dataset is
        // real and its metadata is readable, and rather than `HostNotAllowed`
        // because nothing about the host list is what went wrong. It is also
        // correctly non-retryable — this cannot come right until the portal edits
        // the record.
        if let Some(extension) = host_is_really_a_filename(host) {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "this resource's download URL is malformed upstream: the portal published \
                     the filename `{host}` where a URL belongs, so it parses as a host ending \
                     in `.{extension}`. Nothing can be fetched, and this is a defect in the \
                     portal's record rather than a restriction of this server. The dataset's \
                     other resources, if it has any, are unaffected."
                ),
            ));
        }

        // A host measured to serve nothing and not on the allowlist (the two `openbaladiati`
        // names since #209) is explained, not refused as policy: `HostNotAllowed` would say
        // this server declines to fetch it, when the truth is that the portal's host no
        // longer has the file. Answered here, before a client is built or a request made.
        if !download_allowlist().permits(host)
            && let Some((orphan, why)) = crate::catalog::orphaned_host(url.as_str())
        {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "this file is not retrievable. Its host, `{orphan}`: {why}. No request \
                     was made. The dataset's metadata is real; the download is not."
                ),
            ));
        }

        Ok(self.client(host)?.get_bytes(url).await?)
    }

    /// The shared client for a host, building it on first use.
    ///
    /// A host off the allowlist is refused here, before a client is built or kept. It used
    /// to be refused only when the request was sent, after a client for it had been built
    /// and cached, so the map grew with every host portal metadata named, refused ones
    /// included (CODE-16).
    fn client(&self, host: &str) -> Result<Arc<PortalClient>, ToolFailure> {
        if !download_allowlist().permits(host) {
            return Err(tn_http::HttpError::HostNotAllowed {
                host: host.to_owned(),
            }
            .into());
        }

        // Poisoning is recovered rather than propagated: the map holds clients and nothing
        // else, so a panic elsewhere cannot have left it inconsistent, and refusing every
        // subsequent download over it would turn one unrelated panic into a dead server.
        let mut clients = self
            .clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(existing) = clients.get(host) {
            return Ok(Arc::clone(existing));
        }

        let client = Arc::new(PortalClient::for_host(
            host,
            download_allowlist(),
            PortalClientConfig {
                observer: self.observer.clone(),
                ..PortalClientConfig::default()
            },
        )?);
        clients.insert(host.to_owned(), Arc::clone(&client));
        Ok(client)
    }
}

/// The hosts a download may be fetched from: the whole portal family, because the
/// national catalog harvests the sector portals and resource URLs legitimately point
/// off-host. A function rather than an inline call so that the test which asserts
/// this and the client which enforces it cannot consult different lists.
fn download_allowlist() -> HostAllowlist {
    HostAllowlist::portal_family()
}

/// Convert a parsed cell to JSON, sanitising the one arm that needs it.
///
/// A thin adapter over [`tn_tabular::mcp::cell_to_json`], which takes a closure
/// rather than a `Sanitiser` so that sharing it did not require a
/// `tn-tabular → tn-mcp-security` dependency edge.
fn cell_to_json(cell: &Cell, clean: &mut Sanitiser) -> serde_json::Value {
    tn_tabular::mcp::cell_to_json(cell, &mut |s| clean.text(s))
}

/// The two things a caller is owed about portal-authored strings.
///
/// Said from one place by all three tools in this module, so they cannot drift
/// apart the way they already did once: `read_pdf_resource` attached
/// `portal_sourced_text` and returned raw `lopdf` output, and the other two
/// attached nothing at all.
pub(crate) use tn_mcp_common::text_caveats;

/// Where a result's rows came from, which is what its provenance cites.
#[derive(Clone, Copy)]
enum Source<'a> {
    /// A file, downloaded from this URL.
    Download(&'a Url),
    /// The DataStore, for this resource id.
    DataStore(&'a str),
    /// The resource's record, `resource_show` for this id: what answered when there were
    /// no rows to read.
    Record(&'a str),
}

/// Attach provenance and the caveats every result on this portal needs.
///
/// `fetched` is the URL a file was actually downloaded from, or `None` when the
/// answer came from the portal's API alone. It is a required parameter rather
/// than an option the caller may forget, because forgetting it is the exact
/// defect this signature exists to prevent: a plain-HTTP download reported as
/// if it had crossed the network safely, on the strength of the *portal's*
/// scheme. Every new path that moves bytes has to answer the question.
fn finish<T>(
    data: T,
    profile: &PortalProfile,
    source: Source<'_>,
    mut caveats: Vec<Caveat>,
    stale_age: tn_mcp_common::CacheAge,
) -> ResultEnvelope<T> {
    let fetched = match source {
        Source::Download(url) => Some(url),
        Source::DataStore(_) | Source::Record(_) => None,
    };
    if profile.is_plaintext() {
        note_plaintext(&mut caveats, profile.host());
    }
    if let Some(url) = fetched {
        note_download_transport(&mut caveats, url);
    }
    // The URL the bytes came from when there was a download, and the DataStore
    // endpoint when there was not. All three of this module's tools shipped
    // provenance with no `url` at all until 2026-08-04 — `from_url` is a
    // builder step, and this one was never written.
    //
    // The DataStore call names its resource: a bare `datastore_search` names nothing,
    // and was what every row query cited until TOOL-07.
    let source = match source {
        Source::Download(url) => redact_url(url),
        Source::DataStore(resource) => {
            catalog::record_call(profile, "datastore_search", "resource_id", resource)
        }
        Source::Record(resource) => catalog::record_call(profile, "resource_show", "id", resource),
    };
    // `from_cache` rather than `for_portal`, and this was the **last** site to get it.
    //
    // `read_tabular_resource` has attached `Caveat::Stale` since it was written — it is
    // one of the two that read the freshness at all — and that was still only half of it:
    // the caveat said the file was hours old while `retrieved_at`, two fields away, said
    // it had just been fetched. Fixing the five sites that said nothing left this one as
    // the only place in the tree contradicting itself inside a single answer, which is a
    // worse state than either half alone.
    ResultEnvelope::from_cache(
        data,
        profile.id.as_str(),
        source,
        SystemClock.now_unix(),
        stale_age,
    )
    .with_caveats(caveats)
}

/// Record that `host` was reached over plain HTTP, once per host.
///
/// Deduplicated because a file can be fetched from the same host the portal
/// itself lives on, and a caveat listed twice reads as two separate problems.
fn note_plaintext(caveats: &mut Vec<Caveat>, host: &str) {
    let already = caveats
        .iter()
        .any(|c| matches!(c, Caveat::PlaintextTransport { host: h } if h == host));
    if !already {
        caveats.push(Caveat::PlaintextTransport {
            host: host.to_owned(),
        });
    }
}

/// Add the plaintext caveat when the *fetched file* crossed the network in the
/// clear, whatever the portal's own scheme was.
///
/// This is not the same question as `profile.is_plaintext()`, and answering it
/// with the portal's scheme was wrong. The national catalog is HTTPS and
/// harvests the sector portals, so a `read_tabular_resource` call against
/// `data-gov-tn` routinely downloads from
/// `http://www.openculture.gov.tn/dataset/…/download/….xlsx` — plain HTTP,
/// previously with no caveat at all. Found by calling the live tool and reading
/// the `source_url` next to the empty `caveats` array.
///
/// `SECURITY-MODEL.md` says plaintext is never a silent downgrade. This is what
/// makes that true on the path that actually moves the bytes.
fn note_download_transport(caveats: &mut Vec<Caveat>, url: &Url) {
    if url.scheme() != "https"
        && let Some(host) = url.host_str()
    {
        note_plaintext(caveats, host);
    }
}

/// The cache for parsed files.
///
/// In memory rather than on disk: the disk layer takes an exclusive lock on its
/// directory, which would make two `tn-opendata-mcp` processes on one machine a
/// startup failure. A stdio server is commonly launched per client, so that
/// trade is wrong here. Files change slowly, but a process lifetime is short
/// enough that re-parsing on restart costs little.
///
/// # Why this one is bounded tighter than the preset
///
/// This is the only cache in the family whose key space is genuinely unbounded: the keys
/// are resource ids on the national catalog, of which there are tens of thousands, and the
/// values are parsed tables measured in megabytes. `presets::parsed_files` carries the
/// default bound because its other two callers — 210 interior pages, seven environment
/// workbooks — fit inside it whole and would only thrash under a smaller one. The shape
/// belongs to this site, so the number does too.
///
/// # And in bytes
///
/// Sixty-four was the only bound until 2026-12-08, and a table can hold five million
/// cells, so sixty-four of them could take tens of gigabytes (CODE-15). The tables now
/// weigh in at [`TabularTable::approximate_bytes`] against
/// [`presets::PARSED_FILES_BYTES`], 256 MiB, and the oldest go first; a table heavier
/// than the whole budget is kept alone, so paging through it does not download and parse
/// the file again for every page.
#[must_use]
pub fn parsed_file_cache() -> Arc<Cache<ParsedFile>> {
    Arc::new(parsed_files())
}

/// A cache of downloaded PDF files for [`read_pdf`], for a caller outside the server.
#[must_use]
pub fn pdf_file_cache() -> Arc<Cache<HeldPdf>> {
    Arc::new(pdf_files())
}

/// Downloaded PDF files, for `read_pdf_resource`: the parsed-file window (24 hours and 24
/// hours of grace) and the same 256 MiB byte budget, weighed by file size.
pub(crate) fn pdf_files() -> Cache<HeldPdf> {
    Cache::in_memory_within(
        presets::parsed_files().with_max_entries(16),
        ByteBudget::new(presets::PARSED_FILES_BYTES, HeldPdf::approximate_bytes),
    )
}

/// The parsed-files cache itself, for a server to count into its metrics before
/// sharing it.
pub(crate) fn parsed_files() -> Cache<ParsedFile> {
    Cache::in_memory_within(
        presets::parsed_files().with_max_entries(64),
        ByteBudget::new(presets::PARSED_FILES_BYTES, ParsedFile::approximate_bytes),
    )
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;

    #[test]
    fn a_portal_that_reports_no_columns_is_not_refused_every_column() {
        let sort = checked_projection(Some("Date desc"), Some(&["Date".to_owned()]), &[])
            .expect("nothing to check against");
        assert_eq!(sort.as_deref(), Some("Date desc"));
    }

    #[test]
    fn a_column_name_with_control_characters_survives_the_round_trip() {
        // The recorded openculture field `Nombres d'activit\u{82}s 2023`.
        let real = "Nombres d'activit\u{82}s 2023";
        let shown = escape_column(real);
        assert_eq!(shown, "Nombres d'activit\\u{82}s 2023");
        assert!(!shown.chars().any(char::is_control));
        assert_eq!(unescape_column(&shown), real);
        // Names without a control character, a backslash among them, are not touched.
        for plain in ["annee", "C:\\dir\\u", "a\\u{zz}b", "a\\u{41}b", "a\\u{}b"] {
            assert_eq!(unescape_column(plain), plain);
            assert_eq!(escape_column(plain), plain);
        }
    }

    #[test]
    fn a_blank_format_does_not_shadow_the_mimetype() {
        let mut resource = resource(Some(""), false);
        resource.mimetype = Some("text/csv".to_owned());
        assert_eq!(declared_format(&resource), "text/csv");
        resource.format = Some("  ".to_owned());
        assert_eq!(declared_format(&resource), "text/csv");
        resource.format = Some("XLSX".to_owned());
        assert_eq!(declared_format(&resource), "XLSX");
        resource.format = None;
        resource.mimetype = None;
        assert_eq!(declared_format(&resource), "");
    }

    const PROSE: &str = "Rapport annuel sur la gestion des ressources en eau, chapitre premier.";

    /// A window of `count` pages from `first`, in a document of `total`, each page
    /// `PROSE` unless listed in `blank`.
    fn window(first: usize, count: usize, total: usize, blank: &[usize]) -> tn_tabular::PdfText {
        tn_tabular::PdfText {
            pages: (first..first + count)
                .map(|n| {
                    if blank.contains(&n) {
                        String::new()
                    } else {
                        PROSE.to_owned()
                    }
                })
                .collect(),
            first_page: first,
            total_pages: total,
            truncated: first + count <= total,
            skipped_pages: Vec::new(),
            failed_pages: Vec::new(),
            turned_pages: Vec::new(),
            unreadable_words: Vec::new(),
            page_limit_bytes: 64 << 20,
            pages_parsed: count,
        }
    }

    fn details(caveats: &[Caveat]) -> Vec<&str> {
        caveats
            .iter()
            .filter_map(|c| match c {
                Caveat::PartialCoverage { detail } => Some(detail.as_str()),
                _ => None,
            })
            .collect()
    }

    /// #570: a page of the window whose Arabic was turned is named, and one outside it is not.
    #[test]
    fn a_page_put_in_reading_order_is_named() {
        let mut text = window(4, 3, 9, &[]);
        text.turned_pages = vec![1, 5];
        let (caveats, _) = pdf_window(&text, 4, 3).expect("a window");
        let said: Vec<String> = caveats
            .iter()
            .filter(|c| matches!(c, Caveat::TransformedText { .. }))
            .map(Caveat::describe)
            .collect();
        assert_eq!(said.len(), 1, "{caveats:?}");
        assert!(said[0].contains("page(s) 5 was put"), "{said:?}");
        text.turned_pages = vec![1];
        let (caveats, _) = pdf_window(&text, 4, 3).expect("a window");
        assert!(
            !caveats
                .iter()
                .any(|c| matches!(c, Caveat::TransformedText { .. })),
            "{caveats:?}"
        );
    }

    /// #570: words that cannot be read are counted over the pages of the window alone.
    #[test]
    fn words_that_cannot_be_read_are_counted() {
        let mut text = window(4, 3, 9, &[]);
        text.unreadable_words = vec![(1, 40), (4, 2), (6, 5)];
        let (caveats, _) = pdf_window(&text, 4, 3).expect("a window");
        let said = details(&caveats);
        assert_eq!(said.len(), 1, "{caveats:?}");
        assert!(
            said[0].starts_with("7 word(s) on page(s) 4, 6 "),
            "{said:?}"
        );
        assert!(said[0].contains("`[unreadable]`"), "{said:?}");
    }

    /// #157: paging a PDF within the freshness window downloads the file once.
    #[tokio::test]
    async fn paging_a_pdf_downloads_the_file_once() {
        let files = pdf_files();
        let key = tn_mcp_common::cache_key("pdf-paging").unwrap();
        let downloads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        for _ in 0..3 {
            let counted = Arc::clone(&downloads);
            let (bytes, age) = held_download(&files, &key, || async move {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(HeldPdf {
                    bytes: b"%PDF-1.4 a file".to_vec(),
                    url: "https://example.test/a.pdf".to_owned(),
                    terms: tn_mcp_common::terms::SourceTerms::for_portal("opendata"),
                    refusals: Refusals::default(),
                })
            })
            .await
            .expect("the file");
            assert_eq!(&bytes.bytes[..], b"%PDF-1.4 a file");
            assert!(!age.is_stale());
        }
        assert_eq!(
            downloads.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "every page after the first must come from the held file"
        );
    }

    /// `from_page` past the last page is refused with the page count (review TEST-06).
    #[test]
    fn a_window_past_the_last_page_is_refused_with_the_count() {
        let mut text = window(61, 0, 60, &[]);
        text.truncated = false;
        let err = pdf_window(&text, 61, 10).expect_err("past the end");
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
        assert!(err.message().contains("60 pages"), "{}", err.message());
    }

    /// The next window starts after this one, and the last window has none.
    #[test]
    fn the_next_page_follows_the_window() {
        let (_, next) = pdf_window(&window(1, 10, 60, &[]), 1, 10).unwrap();
        assert_eq!(next, Some(11));
        let mut last = window(51, 10, 60, &[]);
        last.truncated = false;
        let (caveats, next) = pdf_window(&last, 51, 10).unwrap();
        assert_eq!(next, None);
        assert!(
            !caveats
                .iter()
                .any(|c| matches!(c, Caveat::Truncated { .. }))
        );
    }

    /// A page skipped for its cost is named only in a window that holds it.
    #[test]
    fn a_skipped_page_is_named_only_in_its_window() {
        let mut text = window(1, 10, 60, &[7]);
        text.skipped_pages = vec![7, 42];
        let (caveats, _) = pdf_window(&text, 1, 10).unwrap();
        let notes = details(&caveats);
        assert!(
            notes
                .iter()
                .any(|d| d.starts_with("page(s) 7 were not read")),
            "{notes:?}"
        );
        assert!(!notes.iter().any(|d| d.contains("42")), "{notes:?}");
        assert!(
            !notes.iter().any(|d| d.contains("no text")),
            "a skipped page was also called textless: {notes:?}"
        );
    }

    /// A page the parser failed on is named, in its window only, and is not called textless.
    #[test]
    fn a_failed_page_is_named_only_in_its_window() {
        let mut text = window(1, 10, 60, &[2]);
        text.failed_pages = vec![2, 42];
        let (caveats, _) = pdf_window(&text, 1, 10).unwrap();
        let notes = details(&caveats);
        assert!(
            notes
                .iter()
                .any(|d| d.starts_with("page(s) 2 could not be read")),
            "{notes:?}"
        );
        assert!(!notes.iter().any(|d| d.contains("42")), "{notes:?}");
        assert!(
            !notes.iter().any(|d| d.contains("no text")),
            "a failed page was also called textless: {notes:?}"
        );
    }

    /// Pages with no text inside the window are said to be, and a window that is all scan
    /// says so (review CORR-11): a report with a scanned annex passed the whole-document
    /// check, and reading into the annex came back as empty pages and nothing else.
    #[test]
    fn textless_pages_in_the_window_are_named() {
        let (caveats, _) = pdf_window(&window(1, 10, 60, &[3, 4, 5, 9]), 1, 10).unwrap();
        let notes = details(&caveats);
        assert!(
            notes
                .iter()
                .any(|d| d.starts_with("page(s) 3-5, 9 have no text")),
            "{notes:?}"
        );

        let annex: Vec<usize> = (41..=50).collect();
        let (caveats, _) = pdf_window(&window(41, 10, 60, &annex), 41, 10).unwrap();
        assert!(
            details(&caveats)
                .iter()
                .any(|d| d.starts_with("every page in this window has no text")),
            "{caveats:?}"
        );

        let (caveats, _) = pdf_window(&window(1, 10, 60, &[]), 1, 10).unwrap();
        assert!(
            details(&caveats).is_empty(),
            "a page of prose was called textless"
        );
    }

    #[test]
    fn page_lists_collapse_runs_of_three() {
        assert_eq!(page_list(&[3, 4, 5, 9]), "3-5, 9");
        assert_eq!(page_list(&[1, 2]), "1, 2");
        assert_eq!(page_list(&[7]), "7");
        assert_eq!(page_list(&[]), "");
    }

    /// TOOL-12: a model sends a year as a number, and the portal compares text.
    #[test]
    fn a_numeric_filter_value_is_accepted_as_its_text() {
        let args: QueryArgs = serde_json::from_value(serde_json::json!({
            "resource_id": "x",
            "filters": {"Annee": 2019, "Gouvernorat": "Tunis"}
        }))
        .expect("accepted");
        let filters = args.filters.expect("present");
        assert_eq!(filters.get("Annee").map(String::as_str), Some("2019"));
        assert_eq!(
            filters.get("Gouvernorat").map(String::as_str),
            Some("Tunis")
        );
    }

    /// #167: a file that fails in a way that repeats is not downloaded again within the
    /// window, whichever of the three kinds it is; one that may come right is.
    #[tokio::test]
    async fn a_file_failure_that_repeats_is_remembered_and_one_that_may_not_is_asked_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let cases = [
            ("too large", ToolErrorKind::BudgetExceeded, false, 1),
            ("parse over budget", ToolErrorKind::BudgetExceeded, false, 1),
            ("unsupported", ToolErrorKind::UnsupportedResource, false, 1),
            ("no parse slot", ToolErrorKind::BudgetExceeded, true, 2),
            ("portal down", ToolErrorKind::PortalUnavailable, true, 2),
            ("rejected", ToolErrorKind::UpstreamRejected, false, 2),
        ];
        for (name, kind, retryable, expected_runs) in cases {
            let files = pdf_files();
            let key = tn_mcp_common::cache_key(&format!("remembered-{}", name.replace(' ', "-")))
                .unwrap();
            let runs = Arc::new(AtomicUsize::new(0));
            for _ in 0..2 {
                let counted = Arc::clone(&runs);
                let result = held_download(&files, &key, move || async move {
                    counted.fetch_add(1, Ordering::SeqCst);
                    let failure = ToolFailure::new(kind, name);
                    Err(if retryable {
                        failure.retryable()
                    } else {
                        failure
                    })
                })
                .await;
                assert_eq!(result.unwrap_err().message(), name);
            }
            assert_eq!(runs.load(Ordering::SeqCst), expected_runs, "{name}");
        }
    }

    /// #437: the text of a held PDF is extracted on every call, so a document the worker
    /// cannot finish cost a worker each time. A refusal that will repeat is now returned
    /// for the same pages without running the extraction again; other pages, a refusal
    /// that may not repeat, and a call after the window still run it.
    #[tokio::test]
    async fn a_pdf_refusal_that_repeats_is_remembered_for_the_pages_asked() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        fn held() -> HeldPdf {
            HeldPdf {
                bytes: b"%PDF-1.4 a file".to_vec(),
                url: "https://example.test/a.pdf".to_owned(),
                terms: tn_mcp_common::terms::SourceTerms::for_portal("opendata"),
                refusals: Refusals::default(),
            }
        }
        async fn refused(
            file: &HeldPdf,
            from_page: usize,
            window: Duration,
            runs: &AtomicUsize,
            failure: ToolFailure,
        ) -> ToolFailure {
            extract_remembering(file, from_page, 5, window, || async {
                runs.fetch_add(1, Ordering::SeqCst);
                Err(failure)
            })
            .await
            .unwrap_err()
        }
        let minute = Duration::from_secs(60);
        let stopped = || ToolFailure::new(ToolErrorKind::BudgetExceeded, "worker stopped");

        // The same pages twice: the extraction runs once and both calls get the refusal.
        let (file, runs) = (held(), AtomicUsize::new(0));
        for _ in 0..2 {
            let failure = refused(&file, 1, minute, &runs, stopped()).await;
            assert_eq!(failure.message(), "worker stopped");
            assert_eq!(failure.kind(), ToolErrorKind::BudgetExceeded);
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1, "the same pages ran twice");

        // Other pages of the same file are a different question.
        refused(&file, 6, minute, &runs, stopped()).await;
        assert_eq!(runs.load(Ordering::SeqCst), 2, "other pages were not tried");

        // No parsing slot is not a fact about the document: it is tried again.
        let (file, runs) = (held(), AtomicUsize::new(0));
        for _ in 0..2 {
            refused(&file, 1, minute, &runs, stopped().retryable()).await;
        }
        assert_eq!(
            runs.load(Ordering::SeqCst),
            2,
            "a retryable refusal was kept"
        );

        // A policy that remembers nothing keeps nothing.
        let (file, runs) = (held(), AtomicUsize::new(0));
        for _ in 0..2 {
            refused(&file, 1, Duration::ZERO, &runs, stopped()).await;
        }
        assert_eq!(runs.load(Ordering::SeqCst), 2, "kept with no window");

        // After the window the pages are read again.
        let (file, runs) = (held(), AtomicUsize::new(0));
        refused(&file, 1, Duration::from_millis(20), &runs, stopped()).await;
        tokio::time::sleep(Duration::from_millis(40)).await;
        refused(&file, 1, Duration::from_millis(20), &runs, stopped()).await;
        assert_eq!(runs.load(Ordering::SeqCst), 2, "kept past its window");

        // A success is not kept, and the bound holds.
        let file = held();
        let text = extract_remembering(&file, 1, 5, minute, || async { Ok(window(1, 1, 1, &[])) })
            .await
            .expect("the text");
        assert_eq!(text.first_page, 1);
        assert!(file.refusals.lock().is_empty(), "a success was kept");
        for from_page in 1..=(Refusals::MAX + 4) {
            file.refusals.keep(from_page, 5, &stopped(), minute);
        }
        assert_eq!(file.refusals.lock().len(), Refusals::MAX);
        assert!(file.refusals.recall(1, 5).is_none(), "the oldest was kept");
        assert!(file.refusals.recall(Refusals::MAX + 4, 5).is_some());
    }

    #[tokio::test]
    async fn the_parsed_files_cache_shares_tables_and_weighs_them() {
        // CODE-15. `read_tabular` reads its table out of this cache: every page of a large
        // spreadsheet was a copy of the whole table, and sixty-four tables was the only
        // bound. Now a hit is the stored `Arc` — `Cache` has no `Clone` bound left, so it
        // cannot copy — and the cache weighs what it holds.
        let cache = parsed_files();
        let key = tn_mcp_common::cache_key("tabular-weighed").unwrap();
        let table = tn_tabular::parse(
            b"name,value\nwater,1\nair,2\n",
            TabularFormat::Csv,
            &IngestLimits::default(),
        )
        .unwrap();
        let file = ParsedFile::new(
            table,
            &Url::parse("https://data.gov.tn/files/x.csv").unwrap(),
            TabularFormat::Csv,
        );
        let weight = file.approximate_bytes();
        cache.insert_complete(&key, file).await.unwrap();

        let first = cache.get(&key).await.expect("held");
        let second = cache.get(&key).await.expect("held");
        assert!(std::sync::Arc::ptr_eq(&first.value, &second.value));
        assert_eq!(std::sync::Arc::strong_count(&first.value), 3);
        assert_eq!(cache.held_bytes().await, weight);
        assert_eq!(cache.policy().max_entries(), 64);
    }

    #[test]
    fn both_row_tools_document_the_window_they_apply() {
        for stated in [
            tn_mcp_common::documented::<QueryArgs>("limit")
                .expect("`limit` is an argument of `QueryArgs`"),
            tn_mcp_common::documented::<ReadArgs>("limit")
                .expect("`limit` is an argument of `ReadArgs`"),
        ] {
            assert!(
                ROWS.is_stated_by(&stated),
                "a row tool says `{stated}`, but returns {} unasked and {} at most",
                ROWS.default_size(),
                ROWS.max_size()
            );
        }
    }

    #[test]
    fn read_pdf_resource_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<PdfArgs>("pages")
            .expect("`pages` is an argument of `PdfArgs`");
        assert!(
            PAGES.is_stated_by(&stated),
            "read_pdf_resource says `{stated}`, but returns {} unasked and {} at most",
            PAGES.default_size(),
            PAGES.max_size()
        );
    }

    /// The window of a recorded file as the tool returns it.
    fn window_of(
        data: &[u8],
        format: TabularFormat,
        rows: usize,
    ) -> (TabularTable, Vec<Vec<serde_json::Value>>) {
        let table = tn_tabular::parse(data, format, &tn_tabular::IngestLimits::default())
            .expect("the recorded file parses");
        let window = table
            .rows
            .iter()
            .take(rows)
            .map(|row| row.iter().map(cell_to_json).collect())
            .collect();
        (table, window)
    }

    /// The recorded workbook has blank cells in four columns; the summary counts the ones in
    /// the returned window and nothing else, and a column without any has no entry (#358).
    #[test]
    fn a_recorded_workbook_summarises_its_blank_cells_per_column_of_the_window() {
        let (table, all) = window_of(
            include_bytes!("../../../fixtures/xlsx/inventaire_ANGED.xlsx"),
            TabularFormat::Xlsx,
            usize::MAX,
        );
        let counted = |window: &[Vec<serde_json::Value>], name: &str| {
            let index = table.column_index(name).expect("the column exists");
            table_column_states(window, index).map(|c| serde_json::to_string(&c).expect("counts"))
        };
        let last = "Année de la dernière collecte/production des données ";
        assert_eq!(counted(&all, last).as_deref(), Some(r#"{"empty":62}"#));
        assert_eq!(counted(&all, "Direction"), None, "a column without blanks");
        let first_rows = &all[..3];
        let in_window = counted(first_rows, last);
        assert_eq!(
            in_window.as_deref(),
            Some(r#"{"empty":3}"#),
            "only the returned rows"
        );
        let wire = serde_json::to_string(&all).expect("serialises");
        assert!(!wire.contains("value_state"), "a per-cell tag");
    }

    /// The recorded CSV has no blank cell and no marker, so no column has an entry.
    #[test]
    fn a_recorded_csv_without_blanks_has_no_summary() {
        let (table, window) = window_of(
            include_bytes!("../../../fixtures/csv/agridata_sample.csv"),
            TabularFormat::Csv,
            usize::MAX,
        );
        for index in 0..table.columns.len() {
            assert_eq!(table_column_states(&window, index), None, "column {index}");
        }
    }

    /// A marker in a text cell is `unknown` and a number is ordinary, whatever the column.
    #[test]
    fn a_marker_in_a_text_cell_is_counted_unknown_and_the_cell_is_unchanged() {
        let window = vec![
            vec![serde_json::json!("n/a")],
            vec![serde_json::json!("12")],
            vec![serde_json::json!("-")],
            vec![serde_json::Value::Null],
        ];
        let counts = table_column_states(&window, 0).expect("counts");
        assert_eq!(
            serde_json::to_string(&counts).expect("counts"),
            r#"{"empty":1,"unknown":2}"#
        );
        assert_eq!(window[0][0], serde_json::json!("n/a"));
    }

    /// [`super::cell_to_json`] with a throwaway sanitiser.
    ///
    /// Shadows the real one for the tests about type preservation. The
    /// sanitisation test below calls the real function and interrogates the
    /// sanitiser it passed in.
    fn cell_to_json(cell: &Cell) -> serde_json::Value {
        super::cell_to_json(cell, &mut Sanitiser::default())
    }

    fn resource(format: Option<&str>, active: bool) -> Resource {
        Resource {
            id: "7940df8b-7f90-4b59-83e4-fa58b37c8a7b".into(),
            package_id: None,
            name: Some("f".into()),
            name_ar: None,
            description: None,
            format: format.map(str::to_owned),
            url: "https://catalog.data.gov.tn/dataset/x/resource/y/download/f.csv".into(),
            datastore_active: active,
            mimetype: None,
            size: None,
            last_modified: None,
            created: None,
            extra: Default::default(),
        }
    }

    #[test]
    fn a_non_queryable_resource_is_a_success_carrying_a_next_step() {
        // The heart of #26: 96.3% of the national catalog lands here, so this
        // must not look like a failure.
        let profile = PortalProfile::of(PortalId::DataGovTn);
        let envelope = not_queryable(&profile, "res-1", &resource(Some("CSV"), false));

        let QueryOutcome::NotQueryable {
            reason,
            format,
            download_url,
            next_step,
        } = &envelope.data.outcome
        else {
            panic!("expected NotQueryable");
        };

        assert!(
            reason.contains("usual case rather than a fault"),
            "{reason}"
        );
        assert_eq!(format.as_deref(), Some("CSV"));
        assert!(download_url.contains("download"));
        assert!(
            next_step.contains("read_tabular_resource"),
            "the model needs a tool name, not a diagnosis: {next_step}"
        );
    }

    #[test]
    fn a_pdf_is_pointed_at_the_tool_that_reads_it_and_not_the_tabular_one() {
        let profile = PortalProfile::of(PortalId::DataGovTn);
        let envelope = not_queryable(&profile, "res-1", &resource(Some("PDF"), false));
        let QueryOutcome::NotQueryable { next_step, .. } = &envelope.data.outcome else {
            panic!("expected NotQueryable");
        };
        assert!(!next_step.contains("read_tabular_resource"), "{next_step}");
        assert!(next_step.contains("read_pdf_resource"), "{next_step}");
        assert!(!next_step.contains("Nothing in this server"), "{next_step}");
    }

    /// #266: the catalogue's access hint, the not-queryable answer and the tabular reader's
    /// refusal read one routing table, so for every format they name the same reading tool.
    #[test]
    fn the_three_next_step_sentences_agree_for_every_format() {
        use tn_mcp_common::routing::{PDF_TOOL, TABULAR_TOOL};
        let profile = PortalProfile::of(PortalId::DataGovTn);
        for format in [
            Some("CSV"),
            Some("tsv"),
            Some("XLSX"),
            Some("xls"),
            Some("PDF"),
            Some("pdf"),
            Some("GeoJSON"),
            Some("ZIP"),
            Some(""),
            None,
        ] {
            let source = resource(format, false);
            let hint = crate::catalog::access_hint(&source, &mut Sanitiser::new(Budget::default()));
            let envelope = not_queryable(&profile, "res-1", &source);
            let QueryOutcome::NotQueryable { next_step, .. } = &envelope.data.outcome else {
                panic!("expected NotQueryable");
            };
            let named = |text: &str| (text.contains(TABULAR_TOOL), text.contains(PDF_TOOL));
            assert_eq!(
                named(&hint),
                named(next_step),
                "{format:?}: {hint} / {next_step}"
            );
            let expected = match format.map(str::to_ascii_uppercase).as_deref() {
                Some("CSV" | "TSV" | "XLSX" | "XLS") => (true, false),
                Some("PDF") => (false, true),
                _ => (false, false),
            };
            assert_eq!(named(&hint), expected, "{format:?}: {hint}");
            // The tabular reader refuses what it cannot read and sends a PDF to the PDF tool.
            let refusal =
                tn_mcp_common::ToolFailure::from(tn_tabular::TabularError::UnsupportedFormat {
                    format: format.unwrap_or_default().to_owned(),
                });
            let suggestion = refusal.suggestion().expect("a suggestion").to_owned();
            assert!(
                suggestion.contains(PDF_TOOL) && suggestion.contains(TABULAR_TOOL),
                "{suggestion}"
            );
        }
    }

    /// #255: a CSV on a host the catalog marks dead gets the not-retrievable hint from
    /// `query_tabular_dataset` as well as from the catalog, and is not sent to the
    /// tabular reader.
    #[test]
    fn a_file_on_a_dead_host_is_not_sent_to_the_tabular_reader() {
        let profile = PortalProfile::of(PortalId::DataGovTn);
        for format in ["CSV", "PDF"] {
            let mut dead = resource(Some(format), false);
            dead.url = "https://openbaladiati.tn/files/x.csv".into();
            let envelope = not_queryable(&profile, "res-1", &dead);
            let QueryOutcome::NotQueryable { next_step, .. } = &envelope.data.outcome else {
                panic!("expected NotQueryable");
            };
            assert!(
                next_step.contains("not retrievable"),
                "{format}: {next_step}"
            );
            assert!(!next_step.contains("read_tabular_resource"), "{next_step}");
            assert!(!next_step.contains("read_pdf_resource"), "{next_step}");
            let catalog_hint =
                crate::catalog::access_hint(&dead, &mut Sanitiser::new(Budget::default()));
            assert!(catalog_hint.contains("not retrievable"), "{catalog_hint}");
        }
    }

    #[test]
    fn a_plaintext_portal_adds_its_caveat_to_every_result() {
        let profile = PortalProfile::of(PortalId::Openculture);
        let envelope = not_queryable(&profile, "res-1", &resource(Some("CSV"), false));
        assert!(
            envelope
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::PlaintextTransport { .. })),
            "openculture serves no HTTPS; the answer crossed the network unauthenticated"
        );
    }

    #[test]
    fn a_file_fetched_over_plain_http_says_so_even_on_an_https_portal() {
        // The defect this guards, found by calling the live tool: the national
        // catalog is HTTPS but harvests the sector portals, so its resource
        // download URLs point at `http://www.openculture.gov.tn/…`. Keying the
        // caveat off the portal's scheme meant a file really fetched in the
        // clear came back with an empty `caveats` array.
        let url = Url::parse(
            "http://www.openculture.gov.tn/dataset/13224f07/resource/309c3fd4/download/x.xlsx",
        )
        .expect("url");

        let envelope = finish(
            (),
            &PortalProfile::of(PortalId::DataGovTn),
            Source::Download(&url),
            Vec::new(),
            tn_mcp_common::CacheAge::NOW,
        );

        assert!(
            envelope.caveats.iter().any(|c| matches!(
                c,
                Caveat::PlaintextTransport { host } if host == "www.openculture.gov.tn"
            )),
            "a file downloaded over plain HTTP reported no plaintext caveat: {:?}",
            envelope.caveats
        );
        // And the sentence form must reach the model, not just the tag.
        assert!(
            envelope
                .warnings
                .iter()
                .any(|w| w.contains("www.openculture.gov.tn")),
            "the caveat has no sentence a model would read: {:?}",
            envelope.warnings
        );
    }

    #[test]
    fn an_https_download_adds_no_transport_caveat() {
        let url = Url::parse("https://catalog.data.gov.tn/dataset/x/download/y.csv").expect("url");
        let envelope = finish(
            (),
            &PortalProfile::of(PortalId::DataGovTn),
            Source::Download(&url),
            Vec::new(),
            tn_mcp_common::CacheAge::NOW,
        );
        assert!(envelope.caveats.is_empty(), "{:?}", envelope.caveats);
    }

    #[test]
    fn the_same_plaintext_host_is_not_reported_twice() {
        // openculture serving its own file: the portal caveat and the download
        // caveat name the same host, and two identical warnings read as two
        // separate problems.
        let url =
            Url::parse("http://www.openculture.gov.tn/dataset/x/download/y.csv").expect("url");
        let envelope = finish(
            (),
            &PortalProfile::of(PortalId::Openculture),
            Source::Download(&url),
            Vec::new(),
            tn_mcp_common::CacheAge::NOW,
        );

        let plaintext = envelope
            .caveats
            .iter()
            .filter(|c| matches!(c, Caveat::PlaintextTransport { .. }))
            .count();
        assert_eq!(plaintext, 1, "{:?}", envelope.caveats);
    }

    #[test]
    fn cells_keep_their_inferred_type_in_json() {
        assert_eq!(cell_to_json(&Cell::Integer(3)), serde_json::json!(3));
        assert_eq!(cell_to_json(&Cell::Float(1.5)), serde_json::json!(1.5));
        assert_eq!(cell_to_json(&Cell::Null), serde_json::Value::Null);
        assert_eq!(cell_to_json(&Cell::Boolean(true)), serde_json::json!(true));
        assert_eq!(
            cell_to_json(&Cell::Text("x".into())),
            serde_json::json!("x")
        );
        // NaN and infinity have no JSON representation; fall back to text
        // rather than emitting invalid JSON.
        assert_eq!(
            cell_to_json(&Cell::Float(f64::NAN)),
            serde_json::json!("NaN")
        );
    }

    /// #209, #384: the two `openbaladiati` names and `www.cmam.tn` (no recorded owner) are
    /// off the allowlist, and a resource on any of them is answered with the orphaned-host explanation, not `HostNotAllowed`, and without a
    /// client being built (so without a request).
    #[tokio::test]
    async fn a_resource_on_a_removed_orphaned_host_gets_the_explanation_without_a_request() {
        for host in ["openbaladiati.tn", "app.openbaladiati.tn", "www.cmam.tn"] {
            assert!(!download_allowlist().permits(host));
            let url = Url::parse(&format!("https://{host}/dataset/x/download/a.csv")).unwrap();
            let downloads = Downloads::default();
            let failure = downloads.fetch(&url).await.unwrap_err();
            assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource, "{host}");
            assert!(!failure.kind().is_retryable());
            let text = failure.to_string();
            assert!(text.contains("not retrievable"), "{host}: {text}");
            assert!(text.contains(host), "{host}: {text}");
            assert!(text.contains("No request was made"), "{host}: {text}");
            if host == "www.cmam.tn" {
                // Withheld for want of an owner on record, not reported as a dead host.
                assert!(text.contains("no recorded URL or fixture"), "{text}");
                assert!(text.contains("not known to be down"), "{text}");
            }
            assert!(
                downloads
                    .clients
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .is_empty(),
                "a client was built for {host}"
            );
        }
        // A host that is merely off the family keeps the policy answer.
        let url = Url::parse("https://example.com/a.csv").unwrap();
        assert_eq!(
            Downloads::default().fetch(&url).await.unwrap_err().kind(),
            ToolErrorKind::HostNotAllowed
        );
    }

    /// Spelling variants of a removed name are still refused without a request: the
    /// explanation is keyed the same way the allowlist is (case, trailing dot), and a
    /// lookalike subdomain is not mistaken for the orphaned name.
    #[tokio::test]
    async fn spelling_variants_of_a_removed_host_are_refused_without_a_request() {
        for spelled in [
            "https://OPENBALADIATI.TN/a.csv",
            "https://openbaladiati.tn./a.csv",
            "https://app.openbaladiati.tn:443/a.csv",
        ] {
            let downloads = Downloads::default();
            let failure = downloads
                .fetch(&Url::parse(spelled).unwrap())
                .await
                .unwrap_err();
            assert_eq!(
                failure.kind(),
                ToolErrorKind::UnsupportedResource,
                "{spelled}"
            );
            assert!(downloads.clients.lock().unwrap().is_empty(), "{spelled}");
        }
        let failure = Downloads::default()
            .fetch(&Url::parse("https://evil.openbaladiati.tn/a.csv").unwrap())
            .await
            .unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
    }

    #[tokio::test]
    async fn an_off_family_download_url_is_refused_before_any_request() {
        let url = Url::parse("https://example.com/evil.csv").unwrap();
        let failure = Downloads::default().fetch(&url).await.unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
        assert!(!failure.kind().is_retryable());
    }

    #[tokio::test]
    async fn a_filename_published_as_a_url_is_an_upstream_defect_not_our_policy() {
        // Every one of these is a real resource URL from the national catalog,
        // measured 2026-08-16. `Url::parse` accepts them and reports a host,
        // so without the check the caller is told this server refused a host
        // called `guide.pdf` — which blames our allowlist for the portal
        // publishing a filename.
        for raw in [
            "http://guide.pdf",
            "http://plaintes.csv",
            "http://-01.pdf",
            "http://-.docx",
            "http://bibliotheque-cite-riadh.geojson",
            "http://perimetre-communal_image-copie-2.jpg",
            "http://monographieindustries-du-textile-et-de-lhabillement.pdf",
        ] {
            let url = Url::parse(raw).unwrap();
            let failure = Downloads::default().fetch(&url).await.unwrap_err();
            assert_eq!(
                failure.kind(),
                ToolErrorKind::UnsupportedResource,
                "{raw} should read as an upstream defect"
            );
            // The distinction only helps if the sentence carries it.
            assert!(
                failure.message().contains("malformed upstream"),
                "{raw}: {}",
                failure.message()
            );
            assert!(!failure.kind().is_retryable());
        }
    }

    #[test]
    fn a_real_host_is_never_mistaken_for_a_filename() {
        // The check must not cost a single working download, so it runs against
        // the allowlist itself rather than a copy of it.
        //
        // It was a copy: twelve hostnames retyped here, which tested the rule
        // against a *sample* of the set the rule applies to and would have gone
        // on passing while a newly allowlisted host — `www.commune-metouia.gov.tn`,
        // say — was refused as a filename in production. Retyping them was only
        // ever a substitute for `api_hosts()`, which did not exist until the
        // portal-characterisation list turned out to have the same defect.
        let allowlisted = tn_http::api_hosts().iter().chain(tn_http::resource_hosts());
        for host in allowlisted {
            assert_eq!(
                host_is_really_a_filename(host),
                None,
                "`{host}` is on the allowlist, so a download from it must not be refused \
                 as a malformed URL"
            );
        }

        // And the shapes most likely to trip a naive extension rule, which are
        // not hosts this family contacts and so are not in either list.
        for host in [
            // A path with an extension is not a host with one.
            "example.tn",
            // Real gTLDs deliberately left out of the extension list.
            "downloads.zip",
            "clips.mov",
        ] {
            assert_eq!(
                host_is_really_a_filename(host),
                None,
                "`{host}` is a hostname, not a filename"
            );
        }
    }

    #[tokio::test]
    async fn the_cms_that_fakes_success_is_refused_as_a_download_host() {
        // `www.agridata.tn` answers every path with HTTP 200 and HTML, so a
        // download from it can never be distinguished from a working one.
        let url = Url::parse("https://www.agridata.tn/data.csv").unwrap();
        assert_eq!(
            Downloads::default().fetch(&url).await.unwrap_err().kind(),
            ToolErrorKind::HostNotAllowed
        );
    }

    #[test]
    fn a_harvested_sibling_host_is_allowed() {
        // The national catalog harvests the sector portals, so resource URLs
        // legitimately point off-host. Refusing those would break the majority
        // of downloads.
        //
        // Asked of the allowlist directly, not of `download()`. This used to call
        // `download()` and accept any error but `HostNotAllowed`, on the theory
        // that the request "will fail without a network". It did not fail
        // without one: every offline `cargo test` fetched `https://<host>/f.csv`
        // from all three hosts for real, and `www.openculture.gov.tn` — which
        // serves no HTTPS at all — took five attempts with backoff each time. A
        // unit test that reaches the internet is a live test with the gate
        // removed, and it passed whether the hosts answered or not.
        for host in [
            "catalog.agridata.tn",
            "www.openculture.gov.tn",
            "data.transport.tn",
        ] {
            let url = Url::parse(&format!("https://{host}/f.csv")).unwrap();
            let checked = download_allowlist().check(&url);
            assert!(
                matches!(checked.as_deref(), Ok(h) if h == host),
                "{host} should be reachable in principle: {checked:?}"
            );
        }
    }

    #[test]
    fn the_row_window_stays_inside_the_security_budget() {
        // If the ceiling ever exceeded the budget, a single call could return
        // more than the security layer says a tool result may contain.
        let budget = Budget::default();
        assert!(
            ROWS.max_size() as usize <= budget.max_rows,
            "a {}-row ceiling exceeds the {} row budget",
            ROWS.max_size(),
            budget.max_rows
        );
    }

    /// The same host must get the same client, or the rate limit is not one.
    ///
    /// `PortalClient` holds the per-host token bucket. Building one per download handed
    /// every call a fresh bucket with its full burst, so the rates measured and argued
    /// about in `rate.rs` never applied to the path that fetches whole files — the one
    /// path where a request is expensive for the portal.
    ///
    /// Checked by pointer identity rather than by driving the limiter: a test that timed
    /// requests would be a slow test of `governor`, and what broke here was not the
    /// limiter but whether anything kept it.
    #[test]
    fn one_download_client_is_shared_per_host() {
        let downloads = Downloads::default();
        let first = downloads
            .client("catalog.data.gov.tn")
            .expect("a family host");
        let again = downloads
            .client("catalog.data.gov.tn")
            .expect("a family host");
        assert!(
            Arc::ptr_eq(&first, &again),
            "a second download built a second client, and with it a second token bucket"
        );

        let other = downloads
            .client("catalog.agridata.tn")
            .expect("a family host");
        assert!(
            !Arc::ptr_eq(&first, &other),
            "two hosts shared one client, so they share a rate limit that is per-host"
        );
    }

    #[test]
    fn a_refused_host_gets_no_client_and_is_not_kept() {
        // CODE-16. Portal metadata names hosts; a refused one used to get a client
        // built and cached before the request was refused.
        let downloads = Downloads::default();
        let failure = downloads
            .client("evil.example")
            .expect_err("off the allowlist");
        assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
        assert!(
            !downloads
                .clients
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains_key("evil.example"),
            "a client was kept for a host that will always be refused"
        );
    }

    /// A stale table must not be dated from the answer.
    ///
    /// This module has attached `Caveat::Stale` since it was written — one of only two
    /// that read the freshness at all — and that was half of it: the caveat said the file
    /// was hours old while `retrieved_at`, two fields away, said it had just been
    /// fetched. Fixing the five modules that said nothing left this the only place in the
    /// tree contradicting itself inside one answer, which is worse than either half.
    #[test]
    fn a_stale_table_is_dated_from_the_fetch_and_carries_the_caveat() {
        let url = Url::parse("https://catalog.data.gov.tn/dataset/x/download/y.csv").expect("url");
        let age = std::time::Duration::from_secs(7_200);

        let stale = finish(
            (),
            &PortalProfile::of(PortalId::DataGovTn),
            Source::Download(&url),
            Vec::new(),
            tn_mcp_common::CacheAge::stale(age),
        );
        let fresh = finish(
            (),
            &PortalProfile::of(PortalId::DataGovTn),
            Source::Download(&url),
            Vec::new(),
            tn_mcp_common::CacheAge::NOW,
        );

        assert!(
            stale
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::Stale { age_seconds } if *age_seconds == 7_200)),
            "no Caveat::Stale: {:?}",
            stale.caveats
        );
        assert_ne!(
            stale.source.retrieved_at, fresh.source.retrieved_at,
            "a two-hour-old table dated itself the same as one fetched now"
        );
        assert!(
            stale.source.retrieved_at < fresh.source.retrieved_at,
            "the stale answer dated itself later than the fresh one: {} vs {}",
            stale.source.retrieved_at,
            fresh.source.retrieved_at
        );
        assert!(
            !fresh
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::Stale { .. })),
            "a freshly fetched table claimed to be stale"
        );
    }
}
