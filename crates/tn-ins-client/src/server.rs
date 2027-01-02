//! The INS MCP server.
//!
//! Six tools over all four WebApi operations: discovery — which of the 78
//! cubes exists, what each measures, and the exact key and attribution for any
//! of 7,361 indicators — and the observations themselves.
//!
//! `GetData` went unmapped for a long time because the portal answers `Success`
//! with an empty document for any request it does not understand, so eight
//! guessed schemas were indistinguishable from eight empty results. The schema
//! came in the end from the portal's own API page; see [`crate::observations`].
//!
//! Two consequences shape `get_ins_observations`:
//!
//! - An empty result is paired with `GetDataBorders`, because that is the only
//!   way to tell "no data in your window" from "that selection does not exist".
//! - The indicator and region dimensions are resolved from the cube rather than
//!   accepted as arguments. An unrecognised dimension id is not rejected by the
//!   portal — it drops the filter and returns the whole cube, 29 MB on `C_NSO`.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{ByteBudget, Cache, CachePolicy, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{Caveat, ResultEnvelope, ServerIdentity, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::catalogue::Catalogue;
use crate::client::{BASE_URL, InsClient};
use crate::elements::{DimensionElements, Match};
use crate::error::InsError;

/// Guidance for the model before its first call.
const INSTRUCTIONS: &str = "\
The National Institute of Statistics (INS) publishes its statistics as cubes (78 when \
counted on 2026-08-01) through a Prognoz BI platform. This server exposes their catalogue and indicator dictionary.

Four things to know:

1. Indicators are organised as a tree, seven levels deep, and names repeat across \
branches. Always read the `path` on a match — a bare name does not identify an indicator.
2. Every indicator carries its own source attribution, which is returned with it. Quote it \
alongside any figure; some indicators state no source and say so explicitly.
3. get_ins_observations returns the actual figures. An empty result is never ambiguous: \
it says either that the selection has data outside the years you asked for — with the \
years that do exist — or that the selection does not exist at all. With `frequency`, an empty result can instead be `data` with a \
caveat; read it. `availability_only` returns no figures, only the first and last year with data.
4. Indicator and cube names are in French, and search matches words, not meanings: \
translate an English query before searching, `chômage` rather than `unemployment`, \
`superficie irriguée` rather than `irrigated area`.

The portal serves no HTTPS, so every response carries a plaintext-transport caveat.

Current view only: these tools read what the portal publishes now. They keep no earlier versions, and there are no revision, validity-period or as-known-at queries; keep the answer envelope if you need to reproduce a result.";

/// A cube in `list_ins_cubes`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CubeSummary {
    /// Stable id to pass to `describe_ins_cube`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Description as published — **not** repaired, so it may contain mojibake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Dimension ids.
    pub dimensions: Vec<String>,
    /// The first and last year the cube declares. The cube's claim, not a measurement: it
    /// may run past the data. Absent unless the catalogue has both years.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_period: Option<crate::catalogue::DeclaredPeriod>,
}

/// The catalogue listing.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CubeList {
    /// How many cubes the portal publishes.
    pub count: usize,
    /// The cubes.
    pub cubes: Vec<CubeSummary>,
}

/// One cube in detail.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CubeDetail {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Published description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Dimensions, with what each is for.
    pub dimensions: Vec<DimensionSummary>,
    /// The first and last year the cube declares. The cube's claim, not a measurement: it
    /// may run past the data. Absent unless the catalogue has both years.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_period: Option<crate::catalogue::DeclaredPeriod>,
    /// What can and cannot be done with this cube today.
    pub availability: String,
}

/// A dimension of a cube.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DimensionSummary {
    /// Id, for `search_ins_indicators`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// `indicator`, `region`, `calendar` or `custom`.
    pub kind: String,
    /// When the portal last updated it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_updated: Option<String>,
}

/// What a hit outside the indicator dimension carries as its attribution (#262).
///
/// The portal states `SOURCES` per indicator. A region, a period or a category has none, which
/// is different from an indicator whose source the portal left out.
pub const NO_ATTRIBUTION_OUTSIDE_INDICATORS: &str =
    "Not applicable: the portal states a source for an indicator, not for a key of this dimension.";

/// A search hit.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IndicatorMatch {
    /// Numeric key.
    pub key: String,
    /// Name.
    pub name: String,
    /// Full path from the top-level theme — what makes the hit identifiable.
    pub path: String,
    /// Whether selecting this key can return numbers. In the indicator dimension a heading
    /// is `false`; in any other dimension every key is a valid selection, so it is `true`.
    pub measurable: bool,
    /// How many direct children the element has, 0 for a leaf. Pass its `key` as `parent`
    /// to list them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<usize>,
    /// `true` when the portal gives the element a formula (`ISCALCULATED`), so its values
    /// are computed from others and should not be added to them. `false` when that field
    /// is empty, which does not show the element is no total. Absent when the portal sends
    /// no such field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregate: Option<bool>,
    /// Attribution, as one line. The portal states a source for indicators only; a hit in
    /// any other dimension carries [`NO_ATTRIBUTION_OUTSIDE_INDICATORS`].
    pub attribution: String,
    /// Unit of measure, when stated. Indicator dimension only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The institute's governorate code, when the hit is one of the 24 governorates of the
    /// region dimension (#224). Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ins_code: Option<String>,
    /// The ISO 3166-2:TN code of that governorate, as the portal's `ISO` attribute states it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso_code: Option<String>,
}

impl IndicatorMatch {
    /// Build one hit, cleaning the portal's own strings.
    ///
    /// A method taking a [`Sanitiser`] rather than a `From` impl, because a
    /// `From` has nowhere to record that cleaning happened and this crate has
    /// to be able to say so in a caveat.
    fn from_match(m: Match, indicator: bool, clean: &mut Sanitiser) -> Self {
        Self {
            // An identifier the caller passes back to `get_ins_observations`, so only
            // hidden and control characters go: a real key is digits and comes back
            // unchanged, a forged one without what it was hiding (SEC-10).
            key: clean.identifier(&m.key),
            name: clean.text(&m.name),
            path: clean.text(&m.path),
            // Both fields are required by the output schema since 0.7.0, so a hit outside
            // the indicator dimension states what is true of it instead of leaving them out.
            measurable: !indicator || m.measurable,
            children: Some(m.children),
            aggregate: m.calculated,
            attribution: if indicator {
                clean.text(&m.attribution.describe())
            } else {
                NO_ATTRIBUTION_OUTSIDE_INDICATORS.to_owned()
            },
            unit: if indicator {
                clean.optional(m.attribution.unit.as_deref())
            } else {
                None
            },
            ins_code: m.ins_code,
            iso_code: m.iso_code,
        }
    }
}

/// Indicator search results.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IndicatorSearch {
    /// Cube searched.
    pub cube: String,
    /// Dimension searched.
    pub dimension: String,
    /// Nodes in that dimension.
    pub dimension_size: usize,
    /// How many nodes matched the query, before `limit` was applied; without a query, how
    /// many direct children `parent` has.
    ///
    /// Equal to `matches.len()` unless the search was truncated, in which case
    /// `Caveat::Truncated` says so too. Reported as a number rather than only as a
    /// caveat because "matched 200, showing 10" is what a caller needs to decide
    /// whether to narrow the query, and a caveat sentence cannot be read
    /// programmatically.
    pub total_matched: usize,
    /// Hits, best first.
    pub matches: Vec<IndicatorMatch>,
}

/// Arguments naming a cube.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CubeArgs {
    /// Cube id, such as `C_NSO`. Get one from `list_ins_cubes`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub cube: String,
}

/// The hit window for indicator search.
///
/// Narrow on purpose. A search over a seven-level dimension tree returns names
/// that repeat across branches, and fifty near-identical hits is worse for the
/// caller than ten — the answer is a better query, not a longer list.
const SEARCH_HITS: Window = Window::new(10, 50);

/// Arguments for indicator search.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Cube id. Defaults to `C_NSO`, the main socio-economic cube.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub cube: Option<String>,
    /// Dimension id. Defaults to the cube's indicator dimension.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub dimension: Option<String>,
    /// French words (`chômage`, not `unemployment`); accents are ignored. Give `query`,
    /// `parent` or both.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// An element `key` or `root`: list its children, or with `query` search below it.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub parent: Option<String>,
    /// How many hits to return, 1–50. Defaults to 10.
    #[serde(default)]
    #[schemars(transform = SEARCH_HITS.schema())]
    pub limit: Option<u32>,
}

/// Arguments for `get_ins_observations`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ObservationArgs {
    /// Cube id. Defaults to `C_NSO`, the main socio-economic cube.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub cube: Option<String>,
    /// Indicator keys, from `search_ins_indicators`. One to twenty.
    ///
    /// Keys, not names: names repeat across branches of a seven-level tree.
    #[schemars(length(max = 20))]
    #[schemars(transform = tn_mcp_common::limits::list)]
    pub indicators: Vec<String>,
    /// Region element key, from `search_ins_indicators` on the region dimension.
    ///
    /// Omitting it does not always mean the national total: on 2026-08-20 `C_NSO` answered
    /// with region "0" (Tunisie) and `OBJ6943049` with all 31 regions. An expanded region is
    /// named in `stratified_by` and a caveat. Name a key to be certain.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub region: Option<String>,
    /// Any other dimension of the cube, as `dimension id` to `element key`: ids from
    /// `describe_ins_cube`, keys from `search_ins_indicators` with that `dimension`.
    ///
    /// Omitting one does not mean "the total": the portal answers every combination of what
    /// you did not constrain. On 2026-08-20 one indicator on `OBJ6943049` with no other
    /// filter gave 9,774 observations across 31 years, 54 per year. A caveat says when this
    /// happens.
    #[serde(default, deserialize_with = "tn_mcp_common::filters::scalar_map")]
    #[schemars(transform = tn_mcp_common::filters::scalar_values)]
    pub filters: Option<std::collections::BTreeMap<String, String>>,
    /// First year, as `yyyy`. Alone, the window runs to the last year the cube
    /// declares, and the answer says so.
    #[serde(default)]
    #[schemars(pattern(r"^\d{4}$"))]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from_year: Option<String>,
    /// Last year, as `yyyy`. Alone, the window starts at the first year the cube
    /// declares, and the answer says so.
    #[serde(default)]
    #[schemars(pattern(r"^\d{4}$"))]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to_year: Option<String>,
    /// Keep one grain; this server filters what INS returns. `quarterly` with years is sent
    /// without a period and the years are applied here.
    #[serde(default)]
    #[schemars(extend("enum" = ["annual", "quarterly", "monthly", null]))]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub frequency: Option<String>,
    /// Values to return, counted across every series, 1–1000. Defaults to 500.
    #[serde(default)]
    #[schemars(transform = POINTS.schema())]
    pub limit: Option<u32>,
    /// Values to skip: the `next_offset` a result gave.
    #[serde(default)]
    pub offset: Option<u32>,
    /// Return only `outcome` and `available_years` (`GetDataBorders`), no values;
    /// `frequency`, `limit` and `offset` are ignored.
    #[serde(default)]
    pub availability_only: Option<bool>,
}

/// The first and last year INS reports data for a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AvailableYears {
    /// First year with data.
    pub first_year: i64,
    /// Last year with data.
    pub last_year: i64,
}

/// The value window for `get_ins_observations`: 500 unasked, 1,000 at most.
///
/// A value costs about 35 bytes inside a series, so 500 values of a few long series is
/// about 18 KB, under the 10,000 tokens at which a client starts warning about one result.
/// Before TOOL-15 the cap was the sanitiser's 1,000 rows, each repeating its provenance,
/// and nothing past it could be reached.
///
/// That arithmetic holds only for long series. Each series also carries its indicator,
/// attribution, unit, coordinates and their names, about 500 bytes, and a stratified
/// answer is many short ones: 500 values of three-year series is about 167 series and
/// some 100 KB (review API-03, DOCS-03). So a page also stops at [`SERIES_PER_PAGE`].
const POINTS: Window = Window::new(500, 1_000);

/// The most series one page of `get_ins_observations` holds, whatever `limit` allows.
///
/// Forty headers of about 500 bytes is 20 KB, so a page of short series costs about what a
/// page of long ones does. The page ends early, `next_offset` points at the first value
/// left out, and the truncation caveat says so, as for `limit`.
const SERIES_PER_PAGE: usize = 40;

/// The most indicator keys one `get_ins_observations` call takes (#363). It is the only
/// list argument of any tool, so the count of keys was bounded only by the response-size
/// refusal. Twenty keys of a stratified cube already fill a page's 40 series; a longer
/// list is several calls. The schema states the same number (`maxItems` on `indicators`),
/// and a test keeps the two equal. The harness has since measured a call at the cap
/// (#147): in `tests/conformance/perf/baseline-2026-12-19-release.json` the worst case
/// "20 indicators, the most a call may name, no region filter" took 6.67 ms of CPU and
/// 4,440 KiB of peak resident growth over 472,783 bytes of recorded XML. That is far
/// inside the call's budgets, so the cap stays at 20: what bounds it is the page of 40
/// series, not the cost of reading.
const MAX_INDICATORS: usize = 20;

/// The fields of `get_ins_observations` that are not the portal's own values (#233, #184): the
/// period as ISO dates beside the label, the currency a dinar or millime unit names beside the
/// unit, the series formed by grouping the flat observations on indicator, other coordinates
/// and frequency, the one-line attribution composed from the indicator's source, unit and
/// edit time, and the dimensions found to split the answer. The label, the unit, the value
/// and the raw value stay as sent, and so do the indicator name and the coordinate labels,
/// which are the portal's strings from its own dimension listing.
pub(crate) const OBSERVATION_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] = &[
    ("series[]", tn_mcp_common::FieldClass::Calculated),
    (
        "series[].attribution",
        tn_mcp_common::FieldClass::Transformed,
    ),
    ("stratified_by[]", tn_mcp_common::FieldClass::Calculated),
    (
        "series[].points[].period_start",
        tn_mcp_common::FieldClass::Transformed,
    ),
    (
        "series[].points[].period_end",
        tn_mcp_common::FieldClass::Transformed,
    ),
    (
        "series[].unit_currency",
        tn_mcp_common::FieldClass::Transformed,
    ),
    (
        "series[].unit_is_subunit",
        tn_mcp_common::FieldClass::Transformed,
    ),
    // The gazetteer's codes for the region the series is for (#224), joined by the region key.
    (
        "series[].region_ins_code",
        tn_mcp_common::FieldClass::Merged,
    ),
    (
        "series[].region_iso_code",
        tn_mcp_common::FieldClass::Merged,
    ),
];

/// [`OBSERVATION_FIELD_CLASSES`] for an answer that holds a quarter, whose `period` is
/// written here as `yyyy-Qn` from the portal's `n.yyyy` (#504).
pub(crate) const QUARTERLY_FIELD_CLASS: (&str, tn_mcp_common::FieldClass) = (
    "series[].points[].period",
    tn_mcp_common::FieldClass::Transformed,
);

/// The derived fields the INS tool declares, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    OBSERVATION_FIELD_CLASSES
        .iter()
        .chain(std::iter::once(&QUARTERLY_FIELD_CLASS))
        .map(|(path, class)| ("get_ins_observations", *path, *class))
        .collect()
}

/// What `get_ins_observations` returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ObservationResult {
    /// Cube queried.
    pub cube: String,
    /// The dimension the indicator keys were matched against.
    pub indicator_dimension: String,
    /// Whether there is data, and if not, which kind of nothing.
    pub outcome: crate::observations::Outcome,
    /// The years the cube *claims* to cover.
    ///
    /// A claim, not a measurement — kept separate from actual coverage because
    /// the spec asks for that and this portal shows why: `C_NSO` declares
    /// 1970–2050 while the data behind one of its indicators runs 2000–2014.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_period: Option<crate::catalogue::DeclaredPeriod>,
    /// With `availability_only`: the years INS reports data for this selection, absent when
    /// it reports none. Not every year between them need have a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_years: Option<AvailableYears>,
    /// How many values the answer holds over all its pages: what INS returned, less what
    /// `frequency` left out and, with `quarterly`, the years asked for.
    pub count: usize,
    /// The grains of those values, over all pages: `annual`, `quarterly`, `monthly`, or
    /// the portal's own tag for another.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frequencies: Vec<String>,
    /// Offset for the next page of values, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// Dimensions that varied across the result and were not constrained.
    ///
    /// Empty in the ordinary case. When it is not, the answer is a **cross product**: one
    /// series per combination of these dimensions' elements, each a different figure for
    /// the same periods. Reading one series as *the* value for a year would then be wrong,
    /// which is why this is a field and a caveat rather than something a caller has to
    /// notice.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stratified_by: Vec<StratifyingDimension>,
    /// What each requested indicator returned, present only when at least one of
    /// several returned no series while another did: that one is `no_data` with the
    /// reason `source_absent`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub source_status: Vec<tn_mcp_common::SourceStatus>,
    /// The values, as series: one per indicator and combination of the other
    /// coordinates, each stating its attribution, name and unit once.
    ///
    /// The type makes attribution structural: `AttributedSeries` has no constructor
    /// that skips it, so a tool cannot emit a bare number.
    pub series: crate::observations::AttributedSeries,
}

/// Which of several requested indicators returned no series, when others did.
///
/// The answer to a multi-indicator call is the series that exist; an indicator that is a
/// grouping node, has no data in the window or none for the chosen region contributes
/// nothing and used to leave no trace. Each such key is named: a `no_data` entry with the
/// reason `source_absent`, and one caveat. Worded as "no series in this selection", never
/// as "does not exist", because nothing here can tell those apart without another
/// request, and none is spent: the borders request still runs only when every series is
/// empty. Empty on both counts for one indicator, or when all or none are missing.
fn indicator_coverage(
    series: &crate::observations::Series,
    indicator_dimension: &str,
    requested: &[String],
    one_grain: bool,
) -> (Vec<tn_mcp_common::SourceStatus>, Option<Caveat>) {
    use tn_mcp_common::{SourceState, SourceStatus};

    let present: std::collections::BTreeSet<&str> = series
        .observations
        .iter()
        .filter_map(|o| o.coordinates.get(indicator_dimension).map(String::as_str))
        .collect();
    let mut keys: Vec<&str> = Vec::new();
    for key in requested {
        if !keys.contains(&key.as_str()) {
            keys.push(key);
        }
    }
    let absent: Vec<&str> = keys
        .iter()
        .copied()
        .filter(|key| !present.contains(key))
        .collect();
    if keys.len() < 2 || absent.is_empty() || absent.len() == keys.len() {
        return (Vec::new(), None);
    }
    let status = keys
        .iter()
        .map(|key| {
            let missing = absent.contains(key);
            SourceStatus {
                source: Sanitiser::default().identifier(key),
                status: if missing {
                    SourceState::NoData
                } else {
                    SourceState::Answered
                },
                reason: missing.then(|| "source_absent".to_owned()),
            }
        })
        .collect();
    let named = absent
        .iter()
        .map(|key| format!("`{}`", Sanitiser::default().identifier(key)))
        .collect::<Vec<_>>()
        .join(", ");
    let caveat = Caveat::PartialCoverage {
        detail: format!(
            "no series in this selection for {named}, which {} requested; the series \
             returned are the other indicators'. The key may be a grouping node, or have no \
             data for this region, filters{} years. Ask for it alone to find out which.",
            if absent.len() == 1 { "was" } else { "were" },
            if one_grain { ", frequency or" } else { " or" }
        ),
    };
    (status, Some(caveat))
}

/// A dimension the answer is split across.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StratifyingDimension {
    /// Dimension id, to pass back in `filters`.
    pub id: String,
    /// What it is, from the cube — `Genre`, `Tranche d'âge`.
    pub name: String,
    /// How many distinct elements of it appear in this result.
    pub distinct_elements: usize,
}

/// This portal's token in a document id.
const PORTAL: &str = "ins";

/// The one argument `search` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeepSearchArgs {
    /// What to look for, in French: cube and indicator names are French, so translate
    /// an English query first (`chômage`, not `unemployment`).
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

/// The catalogue one call works from, and where it came from.
struct CatalogueRead {
    catalogue: Arc<Catalogue>,
    /// How old it is. Stale when the portal would not refresh it.
    age: tn_mcp_common::CacheAge,
    /// Set when this is the catalogue shipped with the program, with why the portal's own
    /// was not used.
    recorded: Option<crate::recorded::Why>,
}

/// Say that the catalogue under an answer is the recorded one.
fn note_recorded<T>(
    envelope: ResultEnvelope<T>,
    recorded: Option<crate::recorded::Why>,
) -> ResultEnvelope<T> {
    match recorded {
        Some(why) => envelope.with_caveat(Caveat::PartialCoverage {
            detail: why.caveat(),
        }),
        None => envelope,
    }
}

/// Say that a refusal was decided from the recorded catalogue.
///
/// A cube or dimension the recording does not name may exist on the portal by now, so the
/// refusal is not a verdict on the argument until the caller knows what it was checked against.
fn checked_against(failure: ToolFailure, recorded: Option<crate::recorded::Why>) -> ToolFailure {
    if recorded.is_none() {
        return failure;
    }
    let suggestion = match failure.suggestion() {
        Some(own) => format!("{own} {}", crate::recorded::CHECKED_AGAINST_RECORDING),
        None => crate::recorded::CHECKED_AGAINST_RECORDING.to_owned(),
    };
    failure.suggesting(suggestion)
}

/// Explain a failed portal call made while the catalogue itself was the recorded one.
///
/// The portal answers a refused request with `IncorrectRequest`, which reads as a verdict on
/// the arguments. When it has just refused the catalogue too, the cause is the portal.
fn while_recorded(failure: ToolFailure, recorded: Option<crate::recorded::Why>) -> ToolFailure {
    let from_the_portal = matches!(
        failure.kind(),
        ToolErrorKind::UpstreamRejected | ToolErrorKind::PortalUnavailable
    );
    if recorded.is_some() && from_the_portal {
        failure.suggesting(crate::recorded::PORTAL_STATE)
    } else {
        failure
    }
}

/// The INS MCP server.
#[derive(Clone)]
pub struct InsMcpServer {
    client: Arc<InsClient>,
    catalogue: Arc<Cache<Catalogue>>,
    dimensions: Arc<Cache<DimensionElements>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
    /// The advertised tools, computed once and shared by every clone (#479).
    surface: tn_mcp_common::surface::AdvertisedTools,
    /// When the portal last failed to serve its catalogue and the recorded one answered, and
    /// why. Shared by every clone. Until [`crate::recorded::RECHECK_AFTER`] has passed, the
    /// portal is not asked for its catalogue again.
    recorded_since: Arc<std::sync::Mutex<Option<(tokio::time::Instant, crate::recorded::Why)>>>,
    /// How long the portal is given to serve its catalogue before the recorded one answers.
    patience: std::time::Duration,
}

impl std::fmt::Debug for InsMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InsMcpServer").finish_non_exhaustive()
    }
}

#[tool_router]
impl InsMcpServer {
    /// Build a server.
    ///
    /// # Errors
    ///
    /// [`InsError`] if the HTTP client cannot be built.
    pub fn new() -> Result<Self, InsError> {
        Self::with_catalogue_cache(Cache::in_memory(presets::ins_catalogue()))
    }

    /// Build a server, persisting the catalogue to disk when asked to.
    ///
    /// `TN_INS_CACHE_DIR` selects a directory. Unset, the catalogue lives in
    /// memory and is refetched on the next start — 67 KB from a portal that is
    /// slow but not prohibitively so.
    ///
    /// **Opt-in rather than default**, for two reasons. A stdio server spawned
    /// by a desktop client should not scatter state through someone's home
    /// directory uninvited. And [`Cache::open`] takes a single-owner lock, so
    /// defaulting to a fixed path would make a second copy of this server fail
    /// to start — which a read-only catalogue does not justify.
    ///
    /// A taken lock is therefore not fatal here: the second process falls back
    /// to memory. Nothing is corrupted, because it simply does not write.
    ///
    /// # Errors
    ///
    /// [`InsError`] if the HTTP client cannot be built. A cache directory that
    /// cannot be opened is logged and degraded, not fatal — losing a cache is
    /// not a reason to lose the server.
    pub async fn with_disk_cache() -> Result<Self, InsError> {
        let catalogue = match std::env::var("TN_INS_CACHE_DIR")
            .ok()
            .filter(|d| !d.is_empty())
        {
            None => {
                tracing::debug!(
                    "TN_INS_CACHE_DIR is unset; the catalogue will be refetched on each start"
                );
                Cache::in_memory(presets::ins_catalogue())
            }
            Some(directory) => match Cache::open(presets::ins_catalogue(), &directory).await {
                Ok(cache) => {
                    tracing::info!(directory, "catalogue cache persisted to disk");
                    cache
                }
                Err(e) => {
                    // Usually a second server holding the lock, which is a
                    // normal thing for someone to do and not an error.
                    tracing::warn!(
                        directory,
                        error = %e,
                        "cannot use the disk cache; continuing in memory"
                    );
                    Cache::in_memory(presets::ins_catalogue())
                }
            },
        };
        Self::with_catalogue_cache(catalogue)
    }

    /// Build over a caller-supplied catalogue cache.
    ///
    /// # Errors
    ///
    /// [`InsError`] if the HTTP client cannot be built.
    pub fn with_catalogue_cache(catalogue: Cache<Catalogue>) -> Result<Self, InsError> {
        // First, so the client and both caches can report into it: retries,
        // failures, hits and misses (CODE-09).
        let metrics = Arc::new(tn_observability::Metrics::new());
        let observer: Arc<dyn tn_http::TransportObserver> = metrics.clone();
        let client = InsClient::with_config(tn_http::PortalClientConfig {
            observer: Some(observer),
            ..InsClient::portal_config()
        })?;
        Ok(Self::assemble(client, catalogue, metrics))
    }

    /// Build over a client the caller configured itself, such as one for a portal served
    /// from a local socket ([`InsClient::over`]).
    ///
    /// The server's counters see its caches but not the client's retries, which report to
    /// whatever observer the caller gave the client — the same trade-off as the CKAN
    /// server's `PortalRegistry::from_clients`.
    #[must_use]
    pub fn over(client: InsClient, catalogue: Cache<Catalogue>) -> Self {
        Self::assemble(
            client,
            catalogue,
            Arc::new(tn_observability::Metrics::new()),
        )
    }

    /// Give the portal `patience` to serve its catalogue before the recorded one answers.
    ///
    /// For tests: a server gives it [`tn_cache::STALE_REFRESH_DEADLINE`], which no test should
    /// wait out.
    #[doc(hidden)]
    #[must_use]
    pub fn with_catalogue_patience(mut self, patience: std::time::Duration) -> Self {
        self.patience = patience;
        self
    }

    fn assemble(
        client: InsClient,
        catalogue: Cache<Catalogue>,
        metrics: Arc<tn_observability::Metrics>,
    ) -> Self {
        Self {
            client: Arc::new(client),
            // The catalogue changes on the scale of months; the runbook allows
            // 24 hours with a long grace period, and this portal's flakiness is
            // exactly what a grace period is for.
            catalogue: Arc::new(catalogue.counted_in(Arc::clone(&metrics))),
            // Dimensions are large — 2.3 MB for the indicator tree — and just
            // as stable, so they get the same policy rather than being refetched.
            // Keyed on cube and dimension, so bounded in bytes as well as in count
            // (CODE-15).
            dimensions: Arc::new(
                Cache::in_memory_within(
                    CachePolicy::new(
                        std::time::Duration::from_secs(24 * 60 * 60),
                        std::time::Duration::from_secs(12 * 60 * 60),
                    ),
                    ByteBudget::new(
                        presets::INS_DIMENSIONS_BYTES,
                        DimensionElements::approximate_bytes,
                    ),
                )
                .counted_in(Arc::clone(&metrics)),
            ),
            metrics,
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
            recorded_since: Arc::default(),
            patience: crate::recorded::PATIENCE,
        }
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// List the statistical cubes.
    #[tool(
        name = "list_ins_cubes",
        title = "List INS statistics cubes",
        annotations(
            title = "List INS statistics cubes",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "List the statistical cubes published by Tunisia's National Institute of \
            Statistics, 78 when counted on 2026-08-01, with what each one covers. Start here, then use describe_ins_cube for a \
            cube's dimensions and search_ins_indicators to find a specific indicator's key."
    )]
    pub async fn list_ins_cubes(&self) -> Result<Json<ResultEnvelope<CubeList>>, ToolFailure> {
        let CatalogueRead {
            catalogue,
            age: stale_age,
            recorded,
        } = self.catalogue().await?;

        // Cube names and descriptions are free text from the portal's
        // `GetStructure` XML. Ids are arguments the caller passes back, so they lose
        // only hidden and control characters, which no real INS id has: `C_NSO`
        // comes back as it went in, and a forged one cannot smuggle text (SEC-10).
        let mut clean = Sanitiser::new(Budget::default());
        let cubes: Vec<CubeSummary> = catalogue
            .cubes
            .iter()
            .map(|c| CubeSummary {
                id: clean.identifier(&c.id),
                name: clean.text(&c.name),
                description: clean.optional(c.description.as_deref()),
                dimensions: c
                    .dimensions
                    .iter()
                    .map(|d| clean.identifier(&d.id))
                    .collect(),
                declared_period: declared_years(c.declared_period),
            })
            .collect();

        Ok(Json(note_recorded(
            note_cleaning(
                self.envelope(
                    CubeList {
                        count: cubes.len(),
                        cubes,
                    },
                    stale_age,
                ),
                &clean,
            ),
            recorded,
        )))
    }

    /// Describe one cube.
    #[tool(
        name = "describe_ins_cube",
        title = "Describe an INS cube",
        annotations(
            title = "Describe an INS cube",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Describe one INS cube: its dimensions, what each dimension is for, and what \
            can currently be retrieved from it. Accepts a cube id from list_ins_cubes; an unknown id \
            returns suggestions rather than an arbitrary near match."
    )]
    pub async fn describe_ins_cube(
        &self,
        Parameters(args): Parameters<CubeArgs>,
    ) -> Result<Json<ResultEnvelope<CubeDetail>>, ToolFailure> {
        let CatalogueRead {
            catalogue,
            age: stale_age,
            recorded,
        } = self.catalogue().await?;
        let cube = catalogue
            .resolve_cube(&args.cube)
            .map_err(|error| checked_against(to_failure(error), recorded))?;

        let mut clean = Sanitiser::new(Budget::default());
        let detail = CubeDetail {
            id: clean.identifier(&cube.id),
            name: clean.text(&cube.name),
            description: clean.optional(cube.description.as_deref()),
            declared_period: declared_years(cube.declared_period),
            dimensions: cube
                .dimensions
                .iter()
                .map(|d| DimensionSummary {
                    id: clean.identifier(&d.id),
                    name: clean.text(&d.name),
                    // Not cleaned: this crate's own `DimensionKind` names.
                    kind: format!("{:?}", d.kind).to_lowercase(),
                    last_updated: clean.optional(d.last_updated.as_deref()),
                })
                .collect(),
            availability: if recorded.is_some() {
                "Not readable right now: INS is not serving its catalogue. These dimensions are \
                 from the recorded catalogue. Indicator keys and values need the portal."
            } else {
                "Fully queryable: search_ins_indicators for keys and attribution, \
                 then get_ins_observations for the values."
            }
            .to_owned(),
        };

        Ok(Json(note_recorded(
            note_cleaning(self.envelope(detail, stale_age), &clean),
            recorded,
        )))
    }

    /// Search a dimension for an indicator.
    #[tool(
        name = "search_ins_indicators",
        title = "Search INS indicators",
        annotations(
            title = "Search INS indicators",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Search an INS cube's indicator dictionary, ignoring accents, or list an \
            element's children with `parent`. Each hit has its numeric key and full path. \
            `measurable: false` marks a heading with no numbers. `unit` and attribution \
            apply to indicators."
    )]
    pub async fn search_ins_indicators(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<Json<ResultEnvelope<IndicatorSearch>>, ToolFailure> {
        let cube_id = args.cube.as_deref().unwrap_or("C_NSO");
        let parent = args
            .parent
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty());
        if parent.is_none() && args.query.is_none() {
            return Err(
                ToolFailure::invalid_arguments("give `query`, `parent` or both").suggesting(
                    "`query` searches by name; `parent` set to `root` lists the top level of the \
                 dimension.",
                ),
            );
        }
        // With `parent`, a blank query is no query: the children are listed.
        let query = args
            .query
            .as_deref()
            .filter(|q| parent.is_none() || !q.trim().is_empty());
        let CatalogueRead {
            catalogue,
            age: stale_age,
            recorded,
        } = self.catalogue().await?;
        let cube = catalogue
            .resolve_cube(cube_id)
            .map_err(|error| checked_against(to_failure(error), recorded))?;

        let dimension_id = match args.dimension.as_deref() {
            Some(id) => id.to_owned(),
            None => cube
                .indicator_dimension()
                .map(|d| d.id.clone())
                .ok_or_else(|| {
                    ToolFailure::new(
                        ToolErrorKind::UnsupportedResource,
                        format!(
                            "cube `{}` has no indicator dimension; its dimensions are {}",
                            cube.id,
                            cube.dimensions
                                .iter()
                                .map(|d| d.id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                })?,
        };

        // The portal answers an id the cube does not declare with an empty dimension and
        // a success status. Refused from the catalogue instead, before any request (#261).
        if !cube.dimensions.iter().any(|d| d.id == dimension_id) {
            return Err(checked_against(
                ToolFailure::new(
                    ToolErrorKind::InvalidArguments,
                    format!(
                        "`{}` is not a dimension of cube `{}`; its dimensions are {}",
                        Sanitiser::new(Budget::default()).identifier(&dimension_id),
                        cube.id,
                        cube.dimensions
                            .iter()
                            .map(|d| d.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                )
                .suggesting("Call `describe_ins_cube` for this cube's real dimension ids."),
                recorded,
            ));
        }

        let (elements, elements_age) = self
            .after_catalogue(recorded, self.dimension(&cube.id, &dimension_id))
            .await?;
        let limit = SEARCH_HITS.resolve_usize(args.limit);
        // Indicator names, their paths through the tree and the attribution
        // line are all free text out of the portal's dimension XML.
        let mut clean = Sanitiser::new(Budget::default());
        let under = parent.filter(|p| *p != "root");
        let hits = match query {
            Some(query) => elements.search_under(under, query, limit),
            None => elements.children_of(under, limit),
        }
        .ok_or_else(|| {
            ToolFailure::new(
                ToolErrorKind::NotFound,
                format!(
                    "no element `{}` in `{}`",
                    Sanitiser::new(Budget::default()).identifier(under.unwrap_or_default()),
                    Sanitiser::new(Budget::default()).identifier(&dimension_id)
                ),
            )
            .suggesting("Pass a `key` from a hit, or `root` to list the top level.")
        })?;
        let dropped = hits.dropped();
        let total_matched = hits.total_matched;
        // `measurable` and the attribution line describe indicators only (#262).
        let indicator = cube
            .dimensions
            .iter()
            .any(|d| d.id == dimension_id && d.kind == crate::catalogue::DimensionKind::Indicator);
        let matches: Vec<IndicatorMatch> = hits
            .matches
            .into_iter()
            .map(|m| IndicatorMatch::from_match(m, indicator, &mut clean))
            .collect();

        // Oldest of the two, as in `get_ins_observations`: this answer rests on the
        // catalogue for the cube and on the dimension for every match in it.
        let stale_age = stale_age.older(elements_age);
        let mut envelope = note_recorded(
            note_cleaning(
                self.envelope(
                    IndicatorSearch {
                        cube: clean.identifier(&cube.id),
                        dimension: clean.identifier(&dimension_id),
                        dimension_size: elements.len(),
                        total_matched,
                        matches,
                    },
                    stale_age,
                ),
                &clean,
            ),
            recorded,
        );

        if envelope.data.matches.is_empty() {
            let size = envelope.data.dimension_size;
            let named = |key: &str| Sanitiser::new(Budget::default()).identifier(key);
            let detail = match (query, under) {
                (Some(query), None) => format!(
                    "nothing in the {size} nodes of this dimension matched `{query}`; the \
                     search is substring-based, so try a shorter or more common term"
                ),
                (Some(query), Some(key)) => format!(
                    "nothing below element `{}` matched `{query}`; the search is \
                     substring-based, so try a shorter term or leave `parent` out",
                    named(key)
                ),
                (None, Some(key)) => {
                    format!("element `{}` has no children", named(key))
                }
                (None, None) => "this dimension has no top-level elements".to_owned(),
            };
            envelope = envelope.with_caveat(Caveat::PartialCoverage { detail });
            if let Some(hint) = query.and_then(tn_mcp_common::no_match_caveat) {
                envelope = envelope.with_caveat(hint);
            }
        } else if dropped.is_some() {
            // The opposite silence to the one above, and the more misleading of the two.
            // An empty result announces itself; a truncated one is shaped exactly like a
            // complete one, so a model shown ten of two hundred indicators takes the best
            // of ten as the best there is. The same `Caveat::Truncated` the tabular and
            // CKAN tools use, so a client that handles truncation handles this too; the
            // count it cannot carry is in `total_matched`.
            let returned = envelope.data.matches.len();
            envelope = envelope.with_caveat(Caveat::Truncated { returned, limit });
        }
        Ok(Json(envelope))
    }

    /// Return the actual numbers.
    #[tool(
        name = "get_ins_observations",
        title = "Get INS observations",
        annotations(
            title = "Get INS observations",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Fetch values for one or more INS indicators, by region and years; get \
            keys from search_ins_indicators first. An empty result names the other years with \
            data, or says the selection has none. An indicator with no series is named in \
            `source_status` (`no_data`, `source_absent`) and a caveat. Whole years only."
    )]
    pub async fn get_ins_observations(
        &self,
        Parameters(args): Parameters<ObservationArgs>,
    ) -> Result<Json<ResultEnvelope<ObservationResult>>, ToolFailure> {
        // The shape of the years first, before anything is asked of INS: a refusal the
        // model can act on should not wait on, or fail with, a slow portal.
        let (from_year, to_year) = (
            year("from_year", args.from_year.as_deref())?,
            year("to_year", args.to_year.as_deref())?,
        );
        if let (Some(from), Some(to)) = (from_year, to_year)
            && from > to
        {
            return Err(backwards(from, to));
        }
        let wanted = grain(args.frequency.as_deref())?;
        let quarterly = wanted == Some(crate::observations::Frequency::Quarterly);
        let CatalogueRead {
            catalogue,
            age: catalogue_age,
            recorded,
        } = self.catalogue().await?;
        // The recorded catalogue only names the cube and its dimensions here. The values, if
        // the portal serves them, are fetched now, so its date must not become theirs: the
        // caveat says which catalogue was used, and the answer keeps the time it was read.
        let stale_age = if recorded.is_some() {
            tn_mcp_common::CacheAge::NOW
        } else {
            catalogue_age
        };
        let cube_id = args.cube.as_deref().unwrap_or("C_NSO");
        let cube = catalogue
            .cubes
            .iter()
            .find(|c| c.id == cube_id)
            .ok_or_else(|| {
                checked_against(
                    ToolFailure::new(ToolErrorKind::NotFound, format!("no cube `{cube_id}`"))
                        .suggesting("Call `list_ins_cubes` for the 78 real cube ids."),
                    recorded,
                )
            })?;

        // The indicator dimension is resolved from the cube rather than taken
        // from the caller: an unrecognised dimension id is not rejected by the
        // portal, it drops the filter and returns the whole cube — 29 MB on
        // C_NSO. Not something a tool argument should be able to reach.
        let indicator_dimension = cube
            .indicator_dimension()
            .map(|d| d.id.clone())
            .ok_or_else(|| {
                ToolFailure::new(
                    ToolErrorKind::UnsupportedResource,
                    format!("cube `{cube_id}` has no indicator dimension"),
                )
            })?;

        // An empty list is not "no filter", it is *every* indicator. The argument has
        // always been documented "At least one" and nothing enforced it, so `indicators:
        // []` sailed through every guard below — `validate_against` has no dimension to
        // object to — and asked for the whole cube: 251,141 observations and 29 MB on
        // `C_NSO`, which is the exact response `validate_against` exists to prevent.
        if args.indicators.iter().all(|i| i.trim().is_empty()) {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                "`indicators` must name at least one indicator key",
            )
            .suggesting(
                "Call `search_ins_indicators` for keys. An empty list is not a request for \
                 the default; it is a request for the entire cube, which this portal will \
                 answer with tens of megabytes.",
            ));
        }

        if args.indicators.len() > MAX_INDICATORS {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`indicators` names {} keys; at most {MAX_INDICATORS} are taken in one call",
                    args.indicators.len()
                ),
            )
            .suggesting(
                "Split the keys over several calls of at most 20 each. Each call returns \
                 its own series, so nothing is lost by splitting.",
            ));
        }

        let mut selection = crate::observations::Selection::new(&cube.id);
        let mut constrained: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        constrained.insert(indicator_dimension.clone());
        for indicator in &args.indicators {
            selection = selection.with(&indicator_dimension, indicator);
        }
        if let Some(region) = args.region.as_deref().filter(|r| !r.is_empty()) {
            let region_dimension = cube
                .dimensions
                .iter()
                .find(|d| matches!(d.kind, crate::catalogue::DimensionKind::Region))
                .map(|d| d.id.clone())
                .ok_or_else(|| {
                    ToolFailure::new(
                        ToolErrorKind::UnsupportedResource,
                        format!("cube `{cube_id}` has no region dimension to filter on"),
                    )
                })?;
            constrained.insert(region_dimension.clone());
            selection = selection.with(region_dimension, region);
        }

        // Any other dimension the caller named. Validated below against the cube's own
        // list, by the same check that catches a mistyped region dimension.
        for (dimension, element) in args.filters.iter().flatten() {
            if element.trim().is_empty() {
                continue;
            }
            constrained.insert(dimension.clone());
            selection = selection.with(dimension.clone(), element.clone());
        }

        // The indicator and region dimensions came from the cube, but `filters` ids are the
        // caller's. The consequence of an unknown id is a 29 MB response, because the
        // portal drops the constraint, so every id is checked here before the request.
        let available: Vec<String> = cube.dimensions.iter().map(|d| d.id.clone()).collect();
        selection
            .validate_against(&available)
            .map_err(|error| checked_against(to_failure(error), recorded))?;

        if args.availability_only == Some(true) {
            let available = self.availability(&selection, recorded).await?;
            return Self::availability_answer(
                self.envelope(
                    ObservationResult {
                        cube: Sanitiser::default().identifier(&cube.id),
                        indicator_dimension: Sanitiser::default().identifier(&indicator_dimension),
                        outcome: range_outcome(available, from_year, to_year),
                        declared_period: cube.declared_period,
                        available_years: available,
                        count: 0,
                        frequencies: Vec::new(),
                        next_offset: None,
                        stratified_by: Vec::new(),
                        source_status: Vec::new(),
                        series: crate::observations::AttributedSeries::none(),
                    },
                    stale_age,
                ),
                recorded,
                wanted.is_some(),
                args.region.is_some() || args.filters.is_some(),
            );
        }

        // One bound alone is completed from the range INS *measures* for this selection —
        // one request — rather than from the cube's declared coverage, which is a claim and
        // can lag the data; completing from a lagging claim would cut off the newest years.
        let measured = if from_year.is_some() != to_year.is_some() {
            tn_mcp_common::progress::phase("asking INS which years the selection covers");
            let borders = self
                .after_catalogue(recorded, async {
                    self.client
                        .data_borders(&selection)
                        .await
                        .map_err(|error| data_failure(error, recorded))
                })
                .await?;
            (!borders.is_empty()).then_some((borders.start, borders.finish))
        } else {
            None
        };
        let (period, window_caveat) =
            window(cube_id, from_year, to_year, measured, cube.declared_period)?;
        let period_years = period;
        let period_text = period.map(|(from, to)| (from.to_string(), to.to_string()));
        let period = period_text
            .as_ref()
            .map(|(from, to)| (from.as_str(), to.as_str()));
        // The windowed request sends the mask `Y|M`, which names no quarter. So quarters are
        // asked with no `Period`, as a call without years already is, and the years are
        // applied to the answer here. No RECON or REVERIFY entry records an answer with data
        // to a `GetData` request without a `Period`; the one recorded answer is the
        // `IncorrectRequest` of 2026-12-21, when every request was refused.
        let sent_period = if quarterly { None } else { period };

        // Reject a window the cube cannot possibly cover, before spending a
        // request on a portal that is slow and fragile. Declared coverage is a
        // claim rather than a measurement, so this only refuses windows that
        // cannot overlap at all — a claim that is too generous costs one
        // request, a claim we treated as truth would cost real data.
        //
        // Only for a window the caller gave whole. A completed one was completed from what
        // INS measured, which outranks what the catalogue claims, and a refusal naming a
        // window the caller never asked for would only confuse.
        //
        // Not from the recorded catalogue: its declared period is months old, and the years
        // asked for may have been published since. The portal answers that one.
        if window_caveat.is_none()
            && recorded.is_none()
            && let (Some(declared), Some((from, to))) = (cube.declared_period, period)
            && let (Ok(from), Ok(to)) = (from.parse::<i64>(), to.parse::<i64>())
            && !declared.could_overlap(from, to)
        {
            return Err(ToolFailure::new(
                ToolErrorKind::NotFound,
                format!(
                    "cube `{cube_id}` declares coverage of {}–{}, which does not overlap \
                       {from}–{to}",
                    declared.start_year, declared.finish_year
                ),
            )
            .suggesting("Ask for a window inside the declared range, or omit the years."));
        }

        // The slow part of this tool: up to 32 MiB of XML from the family's slowest
        // portal. Named here, or every progress notification during it would still say
        // the catalogue, which came from the cache a moment ago.
        tn_mcp_common::progress::phase("fetching the observations from INS");
        let series = self
            .after_catalogue(recorded, async {
                self.client
                    .data(&selection, sent_period)
                    .await
                    .map_err(|error| data_failure(error, recorded))
            })
            .await?;

        // What INS returned, then the grain asked for out of it (#504).
        let returned = series.len();
        let returned_grains = series.frequencies();
        let local_window = if quarterly { period_years } else { None };
        let (series, kept) = keep_grain(series, wanted.as_ref(), local_window);

        // # Whether the answer stayed inside the request (#261)
        //
        // The portal drops a constraint it does not understand. Compared here, on the raw
        // series, so the ids are the portal's; cleaned where the caveat is written.
        let sent_window = if quarterly { None } else { period_years };
        let mismatch = series.compare_with_request(&selection, sent_window);
        let series_is_monthly = series
            .observations
            .iter()
            .any(|o| o.period.frequency == crate::observations::Frequency::Monthly);

        // # Which dimensions the answer is actually split across
        //
        // Every dimension left unconstrained is expanded by the portal, and the response
        // is the cross product. Measured on `OBJ6943049`, *Projection de la population*
        // (dimensions: Régions, indicator, **Genre**, **Tranche d\'âge**): one indicator
        // key, no other filters, **9,774 observations over 31 years — 54 per year**, all
        // flattened into one series whose only distinguishing marks are opaque numeric
        // coordinates. A model reading the first figure for 2014 as *the* population in
        // 2014 gets an age band.
        //
        // Detected from what came back rather than from the cube's shape: a dimension
        // that is declared but happens to hold one element does not split anything, and
        // saying it did would be a caveat that cries wolf on 71 of the 78 cubes.
        let stratified_by: Vec<StratifyingDimension> = {
            let mut seen: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
                std::collections::BTreeMap::new();
            for observation in &series.observations {
                for (dimension, element) in &observation.coordinates {
                    seen.entry(dimension.as_str())
                        .or_default()
                        .insert(element.as_str());
                }
            }
            seen.into_iter()
                .filter(|(id, elements)| {
                    elements.len() > 1 && !constrained.contains(<&str>::clone(id))
                })
                .map(|(id, elements)| StratifyingDimension {
                    id: id.to_owned(),
                    name: cube
                        .dimensions
                        .iter()
                        .find(|d| d.id == id)
                        .map_or_else(|| id.to_owned(), |d| d.name.clone()),
                    distinct_elements: elements.len(),
                })
                .collect()
        };

        // Which requested indicators produced no series, while others did. Taken from
        // the raw series, before it is consumed. No extra request is spent on it.
        let (source_status, absent_caveat) = indicator_coverage(
            &series,
            &indicator_dimension,
            &args.indicators,
            wanted.is_some(),
        );

        // One extra request, and only when there is nothing to report. It buys
        // the difference between "widen your window" and "that indicator does
        // not exist", which the model cannot infer from an empty result.
        // The range INS reports when a quarterly request got no value inside it.
        let mut unexplained = None;
        let outcome = if returned == 0 {
            tn_mcp_common::progress::phase("asking INS which years the indicator covers");
            let borders = self
                .after_catalogue(recorded, async {
                    self.client
                        .data_borders(&selection)
                        .await
                        .map_err(|error| data_failure(error, recorded))
                })
                .await?;
            match series.interpret(&borders) {
                // With quarters no window was sent, so an empty answer is not evidence
                // about the years: only the range itself can be outside them.
                crate::observations::Outcome::OutsideRange {
                    available_from,
                    available_to,
                } if quarterly
                    && local_window
                        .is_none_or(|(from, to)| from <= available_to && to >= available_from) =>
                {
                    unexplained = Some((available_from, available_to));
                    crate::observations::Outcome::Data
                }
                outcome => outcome,
            }
        } else if let (true, Some((first, last))) = (series.is_empty(), kept.years) {
            // Values of the grain exist, all outside the years asked for.
            crate::observations::Outcome::OutsideRange {
                available_from: first,
                available_to: last,
            }
        } else {
            crate::observations::Outcome::Data
        };

        // Attribution, from the dimension elements rather than from the
        // observation response — `GetData` carries none. This is cached, and
        // the caller already fetched it to get the indicator keys.
        let (elements, elements_age) = self
            .after_catalogue(recorded, self.dimension(&cube.id, &indicator_dimension))
            .await?;
        let mut attributions = std::collections::BTreeMap::new();
        for key in &args.indicators {
            let element = elements.by_key(key).ok_or_else(|| {
                ToolFailure::new(
                    ToolErrorKind::NotFound,
                    format!("no indicator `{key}` in `{indicator_dimension}`"),
                )
                .suggesting("Use `search_ins_indicators` to get a key.")
            })?;
            attributions.insert(
                key.clone(),
                crate::observations::IndicatorAttribution {
                    name: element.name.clone(),
                    attribution: element.attribution.describe(),
                    unit: element.attribution.unit.clone(),
                },
            );
        }

        // Names for the elements of the other dimensions, from the same cached dimension
        // reads `search_ins_indicators` uses. A dimension that cannot be read leaves its
        // keys unnamed rather than failing an answer that has its numbers (TOOL-15).
        let mut labels = crate::observations::CoordinateLabels::new();
        let mut labels_age = tn_mcp_common::CacheAge::NOW;
        // Only dimensions the cube declares. The attribute names in GetData are the
        // portal's, over plaintext, and one label request went out per distinct name: a
        // response could choose how many requests a single call made (review SEC-03). The
        // catalogue bounds it now.
        let other_dimensions: std::collections::BTreeSet<String> = series
            .observations
            .iter()
            .flat_map(|o| o.coordinates.keys())
            .filter(|d| **d != indicator_dimension && available.contains(*d))
            .cloned()
            .collect();
        // Independent requests, so made together: the per-host token bucket still spaces
        // them, and against a portal whose attempts may take minutes, two label dimensions
        // asked in turn cost two round trips where one suffices. The results come back in
        // the set's order, so labels and their age do not depend on which answered first.
        let fetched =
            futures::future::join_all(other_dimensions.iter().map(|dimension| async move {
                (dimension, self.dimension(&cube.id, dimension).await)
            }))
            .await;
        for (dimension, fetched) in fetched {
            let Ok((dimension_elements, age)) = fetched else {
                continue;
            };
            labels_age = labels_age.older(age);
            // One index per dimension, not one walk of the tree per observation (#198).
            let index = dimension_elements.key_index();
            for observation in &series.observations {
                if let Some(key) = observation.coordinates.get(dimension)
                    && let Some(element) = index.get(key.as_str())
                {
                    labels.insert((dimension.clone(), key.clone()), element.name.clone());
                }
            }
        }

        let holds_a_quarter = series
            .observations
            .iter()
            .any(|o| o.period.frequency == crate::observations::Frequency::Quarterly);
        let count = series.len();
        let frequencies = series.frequencies();
        // Period labels, dimension coordinates, raw values and every
        // attribution line, cleaned at the one boundary they all cross.
        let mut clean = Sanitiser::new(Budget::default());
        let attributed = crate::observations::AttributedSeries::build(
            series,
            &indicator_dimension,
            &attributions,
            &labels,
            &mut clean,
        )
        .map_err(to_failure)?;

        let frequencies: Vec<String> = frequencies
            .iter()
            .map(|frequency| clean.text(frequency.word()))
            .collect();
        let grain_caveats = grain_caveats(
            wanted.as_ref(),
            &frequencies,
            (returned, &returned_grains),
            count,
            local_window,
            &kept,
            &mut clean,
        );

        let limit = POINTS.resolve_usize(args.limit);
        let offset = args.offset.unwrap_or(0) as usize;
        let (attributed, truncated, next_offset) =
            attributed.page(offset, limit, SERIES_PER_PAGE)?;

        // Detected from the raw series above, because the comparison has to see the ids as
        // the portal sent them; cleaned here, before either the field or the caveat quotes
        // them. The name is the catalogue's free text, and both used to reach the model as
        // the portal wrote them (SEC-10).
        let stratified_by: Vec<StratifyingDimension> = stratified_by
            .into_iter()
            .map(|d| StratifyingDimension {
                id: clean.identifier(&d.id),
                name: clean.text(&d.name),
                distinct_elements: d.distinct_elements,
            })
            .collect();

        // Rendered before `result` takes ownership: the caveat is about the same fact,
        // and the field is the machine-readable half of it.
        let stratification_caveat = (!stratified_by.is_empty()).then(|| {
            let named = stratified_by
                .iter()
                .map(|d| format!("`{}` ({}, {} values)", d.id, d.name, d.distinct_elements))
                .collect::<Vec<_>>()
                .join(", ");
            Caveat::PartialCoverage {
                detail: format!(
                    "these observations are split across {named}, which were not \
                     constrained — so several figures share each period and differ only in \
                     their coordinates. Reading one figure as the value for its period \
                     would be wrong. Pass `filters` with an element key for each of those \
                     dimensions to get a single series."
                ),
            }
        });

        // The portal's own ids and labels, cleaned before they are quoted.
        let mismatch_caveat = (!mismatch.is_empty()).then(|| {
            let mut parts = Vec::new();
            for (dimension, elements) in &mismatch.unexpected {
                let shown: Vec<String> = elements
                    .iter()
                    .take(5)
                    .map(|e| format!("`{}`", clean.identifier(e)))
                    .collect();
                let more = elements.len().saturating_sub(shown.len());
                parts.push(format!(
                    "`{}` {}{}",
                    clean.identifier(dimension),
                    shown.join(", "),
                    if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    }
                ));
            }
            if !mismatch.periods_outside_window.is_empty() {
                let shown: Vec<String> = mismatch
                    .periods_outside_window
                    .iter()
                    .take(5)
                    .map(|p| clean.identifier(p))
                    .collect();
                let more = mismatch
                    .periods_outside_window
                    .len()
                    .saturating_sub(shown.len());
                parts.push(format!(
                    "period {}{}",
                    shown.join(", "),
                    if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    }
                ));
            }
            Caveat::PartialCoverage {
                detail: format!(
                    "{} of {count} observations carry coordinates outside what was asked: {}. \
                     The portal can drop a constraint it does not apply; these figures are \
                     not the requested series, so read each point's coordinates and period \
                     before using one.",
                    mismatch.observations,
                    parts.join("; ")
                ),
            }
        });

        let result = ObservationResult {
            cube: clean.identifier(&cube.id),
            indicator_dimension: clean.identifier(&indicator_dimension),
            outcome: outcome.clone(),
            declared_period: cube.declared_period,
            available_years: None,
            count,
            frequencies,
            next_offset,
            stratified_by,
            source_status,
            series: attributed,
        };

        // The **oldest** of the two things this answer rests on. The catalogue gives the
        // cube's shape and the dimension elements give the attribution printed beside every
        // figure; an answer built from a fresh catalogue and a day-old dimension is a
        // day-old answer, and citing the newer half would be the same misdating this fixes.
        //
        // Only a *stale* part dates the answer here. The observations themselves are never
        // cached (MCP-03): they were fetched for this call, so a catalogue or dimension read
        // from inside its window must not push `retrieved_at` back to when that metadata was
        // fetched (#159). A stale one still does, as before, with its caveat.
        let stale_age = [stale_age, elements_age, labels_age]
            .into_iter()
            .filter(|age| age.is_stale())
            .fold(tn_mcp_common::CacheAge::NOW, tn_mcp_common::CacheAge::older);
        // The series are assembled from `GetData` cells and the dictionary's attribution:
        // a reshaping this product does, so the result says it is derived (#179).
        let mut field_classes = OBSERVATION_FIELD_CLASSES.to_vec();
        if holds_a_quarter {
            field_classes.push(QUARTERLY_FIELD_CLASS);
        }
        let mut envelope = note_recorded(
            note_cleaning(
                self.envelope(result, stale_age)
                    .derived()
                    .with_field_classes(&field_classes),
                &clean,
            ),
            recorded,
        );
        match &outcome {
            crate::observations::Outcome::Data => {}
            crate::observations::Outcome::OutsideRange {
                available_from,
                available_to,
            } => {
                let detail = if returned > 0 {
                    format!(
                        "this selection has quarterly values from {available_from} to \
                         {available_to}, and none in the years requested"
                    )
                } else if period_years.is_none() {
                    // No years were asked for, so nothing can be outside them: say what
                    // INS did, and leave the range it reports.
                    format!(
                        "INS returned no value for this request, although it reports data \
                         for this selection from {available_from} to {available_to}"
                    )
                } else {
                    format!(
                        "this selection has data from {available_from} to {available_to}, \
                         which does not overlap the years requested"
                    )
                };
                envelope = envelope.with_caveat(Caveat::PartialCoverage { detail });
            }
            crate::observations::Outcome::NoSuchSelection => {
                // Names the whole selection, not the indicator. The old wording blamed
                // the indicator key alone — including on a call whose indicator had just
                // been resolved successfully out of the dimension elements a few lines
                // above, and whose region or `filters` key was the empty one. Sending a
                // model to re-check the one part that is known good is worse than saying
                // nothing.
                envelope = envelope.with_caveat(no_data_caveat(
                    args.region.is_some() || args.filters.is_some(),
                ));
            }
        }
        if let Some((from, to)) = unexplained {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: format!(
                    "INS returned no value for this request, sent without a period, although \
                     it reports data for this selection from {from} to {to}. This answer does \
                     not show whether quarters exist."
                ),
            });
        }
        for detail in grain_caveats {
            envelope = envelope.with_caveat(Caveat::PartialCoverage { detail });
        }
        if let Some(caveat) = absent_caveat {
            envelope = envelope.with_caveat(caveat);
        }
        if period.is_some() && series_is_monthly {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: "this cube reports monthly values; the window is in whole years, so \
                         every month of the years asked for is returned. Month bounds are not \
                         supported: pick the months from the points' periods (`m.yyyy`)."
                    .to_owned(),
            });
        }
        if let Some(caveat) = mismatch_caveat {
            envelope = envelope.with_caveat(caveat);
        }
        if let Some(caveat) = stratification_caveat {
            envelope = envelope.with_caveat(caveat);
        }
        if let Some(caveat) = truncated {
            envelope = envelope.with_caveat(caveat);
        }
        if let Some(detail) = window_caveat {
            envelope = envelope.with_caveat(Caveat::PartialCoverage { detail });
        }
        Ok(Json(envelope))
    }

    // ----------------------------------------- the deep-research two-tool door

    // ---------------------------------------------------------------- availability

    /// The years INS reports data for `selection`, `None` when it reports none. One
    /// `GetDataBorders` request and nothing else.
    async fn availability(
        &self,
        selection: &crate::observations::Selection,
        recorded: Option<crate::recorded::Why>,
    ) -> Result<Option<AvailableYears>, ToolFailure> {
        tn_mcp_common::progress::phase("asking INS which years the selection covers");
        let borders = self
            .after_catalogue(recorded, async {
                self.client
                    .data_borders(selection)
                    .await
                    .map_err(|error| data_failure(error, recorded))
            })
            .await?;
        // This project's rule for "no range": start and finish both 0.
        Ok((!borders.is_empty()).then_some(AvailableYears {
            first_year: borders.start,
            last_year: borders.finish,
        }))
    }

    /// The caveats of an `availability_only` answer.
    fn availability_answer(
        envelope: ResultEnvelope<ObservationResult>,
        recorded: Option<crate::recorded::Why>,
        frequency_given: bool,
        narrowed: bool,
    ) -> Result<Json<ResultEnvelope<ObservationResult>>, ToolFailure> {
        let mut envelope = note_recorded(envelope, recorded).with_caveat(Caveat::PartialCoverage {
            detail: "no values were read: `availability_only` asks INS for the first and last \
                     year it has data for this selection. It does not say which years between \
                     them have a value, or at what frequency. The range is for all the requested \
                     keys together, and the keys are not checked against the dictionary."
                .to_owned(),
        });
        if frequency_given {
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: "`frequency` was not applied: the range INS reports is for the \
                         selection, not for one grain."
                    .to_owned(),
            });
        }
        match envelope.data.outcome {
            crate::observations::Outcome::Data => {}
            crate::observations::Outcome::OutsideRange {
                available_from,
                available_to,
            } => {
                envelope = envelope.with_caveat(Caveat::PartialCoverage {
                    detail: format!(
                        "this selection has data from {available_from} to {available_to}, \
                         which does not overlap the years requested"
                    ),
                });
            }
            crate::observations::Outcome::NoSuchSelection => {
                envelope = envelope.with_caveat(no_data_caveat(narrowed));
            }
        }
        Ok(Json(envelope))
    }

    // ----------------------------------------- the deep-research two-tool door (search)

    /// Search the statistical cubes.
    ///
    /// Cubes only, deliberately. Searching the indicator dictionary would mean
    /// downloading 2.3 MB from a portal that takes forty seconds to send it, on
    /// a path a client reaches for first; `search_ins_indicators` is still there
    /// for a caller that wants it and knows what it costs.
    #[tool(
        name = "search",
        title = "Search INS statistics",
        annotations(
            title = "Search INS statistics",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `search_ins_indicators` to find a specific measure and \
            `get_ins_observations` to read values. Searches Tunisia's national statistics cubes by name, id and description. Returns \
            documents with ids that `fetch` reads."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<DeepSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        let needle = tn_mcp_common::fold(&args.query);
        // A deep-research client reads `results` by position, so a hit carries no caveat of
        // its own: each one is dated by the catalogue it came from. A catalogue the cache
        // served past its window is therefore visible only in that date here, and `fetch`
        // says it in words. The recorded catalogue is said in words here too, in the two
        // optional keys `SearchHits` has for an answer with something wrong with it.
        let CatalogueRead {
            catalogue,
            age: catalogue_age,
            recorded,
        } = self.catalogue().await?;
        let (portal, retrieved_at) = tn_mcp_common::SearchHit::provenance(
            PORTAL,
            catalogue_age.fetched_at(SystemClock.now_unix()),
        );
        let mut clean = Sanitiser::new(Budget::preview());

        // A cube whose name or id matches comes before one only its description matches;
        // within each, the portal's order.
        let mut described = Vec::new();
        let mut named: Vec<_> = catalogue
            .cubes
            .iter()
            .filter(|&cube| {
                let by_name = needle.is_empty()
                    || tn_mcp_common::fold(&cube.name).contains(&needle)
                    || tn_mcp_common::fold(&cube.id).contains(&needle);
                if !by_name
                    && cube
                        .description
                        .as_deref()
                        .is_some_and(|text| tn_mcp_common::fold(text).contains(&needle))
                {
                    described.push(cube);
                }
                by_name
            })
            .collect();
        named.append(&mut described);

        let results = named
            .into_iter()
            .filter_map(|cube| {
                let id = tn_mcp_common::DocumentId::new(
                    PORTAL,
                    tn_mcp_common::DocumentKind::Cube,
                    &cube.id,
                )
                .ok()?;
                Some(tn_mcp_common::SearchHit {
                    id: id.to_string(),
                    title: clean.text(&cube.name),
                    text: clean
                        .optional(cube.description.as_deref())
                        .unwrap_or_else(|| format!("Statistical cube {}.", cube.id)),
                    url: None,
                    terms: tn_mcp_common::terms::SourceTerms::for_portal(PORTAL),
                    portal: portal.clone(),
                    retrieved_at: retrieved_at.clone(),
                })
            })
            .collect();

        let mut hits = tn_mcp_common::SearchHits::of(results).hinting_for(&args.query);
        if let Some(why) = recorded {
            hits.source_status.push(tn_mcp_common::SourceStatus {
                source: PORTAL.to_string(),
                status: match why {
                    crate::recorded::Why::Refused => tn_mcp_common::SourceState::Refused,
                    crate::recorded::Why::NoAnswer => tn_mcp_common::SourceState::Failed,
                },
                reason: Some("source_failed".to_owned()),
            });
            hits.caveats.push(tn_mcp_common::SearchCaveat {
                tag: "partial_coverage".to_owned(),
                reason: "source_failed".to_owned(),
                detail: why.caveat(),
            });
        }
        Ok(Json(hits))
    }

    /// Read one cube named by a `search` id.
    #[tool(
        name = "fetch",
        title = "Fetch an INS statistics cube",
        annotations(
            title = "Fetch an INS statistics cube",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Read one cube returned by `search`: what it measures and the dimensions it is \
            indexed by. Takes an `id` from a `search` result, copied exactly — cube ids are \
            case-sensitive. Use `get_ins_observations` to read the values themselves. INS has no \
            page per cube that this server could verify, so neither result carries a `url`: cite \
            the cube id, as the document's last line does."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<DeepFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        let id = tn_mcp_common::DocumentId::parse(&args.id)?;
        if id.portal() != PORTAL || id.kind() != tn_mcp_common::DocumentKind::Cube {
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`{}` does not name a document on this server, which serves \
                   `{PORTAL}:cube:<id>`. Ids come from this server's own `search` results.",
                    args.id
                ),
            ));
        }

        // Through the existing tool, so `resolve_cube`'s exact-match-first
        // lookup and its suggestions are what answer an id that no longer
        // names a cube.
        let detail = self
            .describe_ins_cube(Parameters(CubeArgs {
                cube: id.key().to_owned(),
            }))
            .await?
            .0;

        let mut text = detail.data.name.clone();
        if let Some(description) = detail.data.description.as_deref() {
            text.push_str("\n\n");
            text.push_str(description);
        }
        // The availability sentence ends with its own full stop.
        text.push_str(&format!(
            "\n\nAvailability: {}.",
            detail.data.availability.trim_end_matches('.')
        ));
        if !detail.data.dimensions.is_empty() {
            text.push_str("\n\nIndexed by:");
            for dimension in &detail.data.dimensions {
                text.push_str(&format!("\n- {} (`{}`)", dimension.name, dimension.id));
            }
        }

        // No `url`: INS publishes no page per cube that could be verified (TOOL-07), and a
        // citation that names the portal and not the cube is what this replaced elsewhere.
        // The cube id is the citation, so the text says so.
        text.push_str(&format!(
            "\n\nCite as: National Institute of Statistics (INS), cube `{}`, \
             http://dataportal.ins.tn.",
            detail.data.id
        ));
        Ok(Json(tn_mcp_common::FetchedDocument::new(
            tn_mcp_common::FetchedParts {
                id: id.to_string(),
                title: detail.data.name.clone(),
                text,
                url: None,
                // Inherited from the envelope: `describe_ins_cube` has already dated this answer
                // from when the catalogue was fetched (#159).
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

    /// The catalogue, fetched once and cached, with its age when it is stale.
    ///
    /// The age is returned rather than dropped because `get_or_refresh` serves the last
    /// complete structure when the portal will not answer — and this portal is the
    /// slowest and least reliable in the family, so that path is not rare. Without it
    /// every INS answer stamped itself with *now* and said nothing.
    ///
    /// Shared with the cache rather than copied out of it: 78 cubes, on every call.
    ///
    /// When the portal refuses or does not answer and no cached catalogue is left, the one
    /// recorded on a day it answered is used, and the read says so (ADR-0017). With nothing
    /// cached the portal is given [`crate::recorded::PATIENCE`] to answer, and a failure is
    /// remembered for [`crate::recorded::RECHECK_AFTER`]: within it the recording answers at
    /// once. After it the portal is asked again, so the day it answers is the day this stops.
    async fn catalogue(&self) -> Result<CatalogueRead, ToolFailure> {
        let key = tn_mcp_common::cache_key("ins-catalogue")?;
        // A failure is remembered only when the cache had nothing to serve, so nothing cached
        // is passed over here; a catalogue the portal serves inside the window waits for it
        // to end.
        if let Some(why) = self.recently_recorded()
            && let Some(read) = Self::recorded_read(why).await
        {
            return Ok(read);
        }
        let client = Arc::clone(&self.client);
        tn_mcp_common::progress::phase("fetching the INS catalogue");
        let refresh = self
            .catalogue
            // As a `ToolFailure`, which can be shared with every caller waiting on this
            // refresh: a failure is answered to all of them, not retried by each in turn.
            .get_or_refresh(&key, || async move {
                client.structure().await.map_err(to_failure)
            });
        // The cache answers at once from a fresh catalogue, and after its own deadline from
        // one past its age. Only a cache with nothing to serve waits for the portal with no
        // deadline, and this wait is for that case: a quarter of a second longer than the
        // cache's, so that a cached catalogue always wins over the recording. The refresh is
        // not stopped when the wait ends: the cache lets it run on for a while, and holds the
        // catalogue for a later call if the portal answers.
        let wait = self.patience + crate::recorded::CACHE_MARGIN;
        let answered = match tokio::time::timeout(wait, refresh).await {
            Ok(answered) => answered,
            Err(_) => Err(ToolFailure::new(
                ToolErrorKind::PortalUnavailable,
                format!(
                    "INS had not served its catalogue after {} seconds",
                    self.patience.as_secs()
                ),
            )),
        };
        let failure = match answered {
            Ok(hit) => {
                self.forget_recorded();
                return Ok(CatalogueRead {
                    catalogue: hit.value,
                    age: cache_age(&hit.freshness),
                    recorded: None,
                });
            }
            Err(failure) => failure,
        };
        // Only for a portal that refused or stayed silent. A refusal this family made itself
        // (plaintext switched off, a host off the allowlist, a budget spent) is not the
        // portal's state, and stays the failure it is.
        let why = match failure.kind() {
            ToolErrorKind::UpstreamRejected => crate::recorded::Why::Refused,
            ToolErrorKind::PortalUnavailable => crate::recorded::Why::NoAnswer,
            _ => return Err(failure),
        };
        let Some(read) = Self::recorded_read(why).await else {
            return Err(failure);
        };
        tracing::warn!(
            kind = ?failure.kind(),
            recorded_on = crate::recorded::RECORDED_ON,
            "INS would not serve its catalogue; answering from the recorded one"
        );
        self.remember_recorded(why);
        Ok(read)
    }

    /// The recorded catalogue as one call's read of it.
    async fn recorded_read(why: crate::recorded::Why) -> Option<CatalogueRead> {
        let catalogue = crate::recorded::catalogue().await?;
        tn_observability::route::note(tn_observability::Route::Copy);
        Some(CatalogueRead {
            catalogue,
            age: crate::recorded::age(SystemClock.now_unix()),
            recorded: Some(why),
        })
    }

    /// Why the portal last failed to serve its catalogue, if that was less than
    /// [`crate::recorded::RECHECK_AFTER`] ago.
    fn recently_recorded(&self) -> Option<crate::recorded::Why> {
        let since = self.recorded_since.lock().ok()?;
        let (at, why) = (*since)?;
        (at.elapsed() < crate::recorded::RECHECK_AFTER).then_some(why)
    }

    fn remember_recorded(&self, why: crate::recorded::Why) {
        if let Ok(mut since) = self.recorded_since.lock() {
            *since = Some((tokio::time::Instant::now(), why));
        }
    }

    fn forget_recorded(&self) {
        if let Ok(mut since) = self.recorded_since.lock() {
            *since = None;
        }
    }

    /// One portal request made after the catalogue was read.
    ///
    /// When the portal did not answer for its catalogue, the request gets the same short
    /// wait: it would otherwise hang for its whole budget, minutes on this portal, and fail
    /// after the caller has stopped listening. A failure is then explained as the portal's
    /// state when the catalogue was the recorded one.
    async fn after_catalogue<T>(
        &self,
        recorded: Option<crate::recorded::Why>,
        request: impl Future<Output = Result<T, ToolFailure>>,
    ) -> Result<T, ToolFailure> {
        let answered = if recorded == Some(crate::recorded::Why::NoAnswer) {
            match tokio::time::timeout(self.patience, request).await {
                Ok(answered) => answered,
                Err(_) => Err(ToolFailure::new(
                    ToolErrorKind::PortalUnavailable,
                    format!(
                        "INS had not answered after {} seconds",
                        self.patience.as_secs()
                    ),
                )),
            }
        } else {
            request.await
        };
        answered.map_err(|failure| while_recorded(failure, recorded))
    }

    /// One dimension's elements, fetched once and cached.
    async fn dimension(
        &self,
        cube_id: &str,
        dimension_id: &str,
    ) -> Result<(Arc<DimensionElements>, tn_mcp_common::CacheAge), ToolFailure> {
        // Ids come from the catalogue, but they become a cache filename, so
        // they are validated rather than trusted.
        let key = tn_mcp_common::cache_key(&format!("ins-dim-{cube_id}-{dimension_id}"))?;

        let client = Arc::clone(&self.client);
        let (cube, dim) = (cube_id.to_owned(), dimension_id.to_owned());
        tn_mcp_common::progress::phase("fetching the dimension from INS");
        // An unknown dimension id is not an upstream error — it returns an empty
        // dimension with a success status. Saying so beats returning "no matches" for a
        // dimension that does not exist, and the empty answer is refused inside the
        // refresh, so it is never stored and never displaces a real entry (#261).
        let hit = self
            .dimensions
            .get_or_refresh(&key, || async move {
                let elements = client
                    .dimension_elements(&cube, &dim)
                    .await
                    .map_err(to_failure)?;
                if elements.is_empty() {
                    return Err(ToolFailure::new(
                        ToolErrorKind::NotFound,
                        format!(
                            "dimension `{dim}` on cube `{cube}` returned no elements; \
                             the portal reports success for unknown dimension ids, so this \
                             usually means the id is wrong"
                        ),
                    )
                    .suggesting("Call `describe_ins_cube` for this cube's real dimension ids."));
                }
                Ok(elements)
            })
            .await?;

        let age = cache_age(&hit.freshness);
        Ok((hit.value, age))
    }

    /// Wrap a result with provenance and the caveats every INS answer carries.
    ///
    /// Both are unconditional. The portal serves no HTTPS at all, and every one
    /// of these four tools returns cube names, indicator names or attribution
    /// lines — free text out of the portal's XML in all three cases.
    fn envelope<T>(&self, data: T, stale_age: tn_mcp_common::CacheAge) -> ResultEnvelope<T> {
        ResultEnvelope::from_cache(data, "ins", BASE_URL, SystemClock.now_unix(), stale_age)
            .with_caveat(Caveat::PlaintextTransport {
                host: "dataportal.ins.tn".to_owned(),
            })
            .with_caveat(Caveat::PortalSourcedText)
    }
}

/// Say that text had to be altered, which is rarer than it being untrusted.
///
/// The label itself is unconditional and lives in
/// [`InsMcpServer::envelope`](InsMcpServer::envelope); this is the stronger
/// statement, and it is only true when [`Sanitiser::changed`] is.
fn note_cleaning<T>(envelope: ResultEnvelope<T>, clean: &Sanitiser) -> ResultEnvelope<T> {
    if clean.changed() {
        envelope.with_caveat(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        })
    } else {
        envelope
    }
}

/// What a data request refused with a status suggests, when the catalogue came from the
/// portal (#504). INS sends a status and no reason, so this names what the caller can check
/// and claims no cause.
const REFUSED_DATA: &str = "INS gives no reason for this status, so it does not show which \
    argument is wrong, or that one is. Check the indicator keys with `search_ins_indicators`, \
    the region key and any `filters` keys with the same tool and that `dimension`, and the \
    cube id with `list_ins_cubes`.";

/// [`to_failure`] for `GetData` and `GetDataBorders`. With the recorded catalogue in use
/// the failure is left as it is, for [`while_recorded`] to explain.
fn data_failure(error: InsError, recorded: Option<crate::recorded::Why>) -> ToolFailure {
    let refused = matches!(error, InsError::PortalStatus { .. });
    let failure = to_failure(error);
    if refused && recorded.is_none() {
        failure.suggesting(REFUSED_DATA)
    } else {
        failure
    }
}

/// Map a client error onto the tool taxonomy.
fn to_failure(error: InsError) -> ToolFailure {
    // Already the answer the model should read: no slot, too slow, or a parser panic.
    if let InsError::NotParsed(failure) = error {
        return failure;
    }
    // Only a transient failure is this portal's slowness, worth waiting out. Anything else
    // the transport refused — plaintext under `TN_REFUSE_PLAINTEXT=1`, a forged port or
    // address, a redirect off the family — is this family's decision, and `tn-http` says
    // so and that a retry will not help. Until 2026-12-09 every one of them was told to
    // "wait and retry" and marked retryable (M10 review).
    // Every request to this portal goes to one of four fixed operations, so a 404 never means
    // that what the caller asked for does not exist: the service is not where it was. `tn-http`
    // reads a 404 as not-found, which is right for a file on a catalogue and wrong here.
    if let InsError::Http(tn_http::HttpError::UpstreamClientError { status: 404, .. }) = &error {
        return ToolFailure::new(
            ToolErrorKind::UpstreamRejected,
            "the INS portal answered HTTP 404 to a request for one of its API operations",
        )
        .suggesting(
            "The portal's API is not where it was. That is the portal's state, not a fault \
             in the arguments.",
        );
    }
    let error = match error {
        InsError::Http(http) if !http.is_transient() => return ToolFailure::from(http),
        other => other,
    };
    let message = error.to_string();
    let kind = match &error {
        InsError::Http(_) => ToolErrorKind::PortalUnavailable,
        InsError::NotFound { .. } => ToolErrorKind::NotFound,
        InsError::PortalStatus { .. } | InsError::Malformed { .. } => {
            ToolErrorKind::UpstreamRejected
        }
        // A DTD from this portal means it is compromised or re-platformed.
        // Neither is the caller's problem, and neither is retryable.
        InsError::DtdRefused { .. } => ToolErrorKind::UpstreamRejected,
        InsError::NotParsed(failure) => failure.kind(),
    };

    let mut failure = ToolFailure::new(kind, message);
    if let InsError::Http(http) = &error
        && let Some(seconds) = http.stated_retry_after_seconds()
    {
        failure = failure.with_retry_after_seconds(seconds);
    }
    if matches!(error, InsError::Http(_)) {
        failure.suggesting(
            "The INS portal is intermittently slow and rate-sensitive. Wait and retry \
           rather than repeating immediately.",
        )
    } else {
        failure
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for InsMcpServer {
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
        ServerIdentity::new("tn-ins-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia statistics (INS)")
            .with_description("Read-only access to the statistics of Tunisia's National Institute of Statistics (INS), with each figure's source.")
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
            tn_mcp_common::dispatch("tn-ins-mcp", &self.metrics, &self.tool_router, call).await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

impl InsMcpServer {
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

/// A year bound as four digits, or `None` when absent or blank (TOOL-12).
fn year(name: &str, value: Option<&str>) -> Result<Option<i64>, ToolFailure> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if value.len() == 4 && value.chars().all(|c| c.is_ascii_digit()) {
        Ok(value.parse().ok())
    } else {
        Err(ToolFailure::invalid_arguments(format!(
            "`{name}` is `{value}`; it must be a year, as four digits (`yyyy`). Month bounds such as \
             `3.2014` are not supported: the window is in whole years, and a monthly cube \
             returns every month of the years asked for"
        ))
        .suggesting("For example `from_year: \"2014\"`."))
    }
}

/// What an answer says when INS reports no data for the selection at any period.
fn no_data_caveat(narrowed: bool) -> Caveat {
    // Names the whole selection, not the indicator, when the caller narrowed it: the empty
    // part may be the region or a filter.
    let detail = if narrowed {
        "this combination of indicator, region and filters has no data at any period. Any one \
         of them can be the empty part: a key that is a grouping node rather than a \
         measurable leaf returns nothing, and so does a real key with no data for the others. \
         Vary one at a time."
    } else {
        "this indicator has no data at any period; the key may be a grouping node rather than \
         a measurable leaf"
    };
    Caveat::PartialCoverage {
        detail: detail.to_owned(),
    }
}

/// The outcome of an availability question: no range, a range the years asked for miss, or
/// a range.
fn range_outcome(
    available: Option<AvailableYears>,
    from: Option<i64>,
    to: Option<i64>,
) -> crate::observations::Outcome {
    use crate::observations::Outcome;

    let Some(years) = available else {
        return Outcome::NoSuchSelection;
    };
    if from.is_some_and(|from| from > years.last_year) || to.is_some_and(|to| to < years.first_year)
    {
        Outcome::OutsideRange {
            available_from: years.first_year,
            available_to: years.last_year,
        }
    } else {
        Outcome::Data
    }
}

/// The declared years to show. A year of `0` or less is not a year anyone claimed.
fn declared_years(
    declared: Option<crate::catalogue::DeclaredPeriod>,
) -> Option<crate::catalogue::DeclaredPeriod> {
    declared.filter(|d| d.start_year > 0 && d.finish_year > 0)
}

/// The `frequency` argument, `None` when absent or blank.
fn grain(value: Option<&str>) -> Result<Option<crate::observations::Frequency>, ToolFailure> {
    use crate::observations::Frequency;

    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some("annual") => Ok(Some(Frequency::Annual)),
        Some("quarterly") => Ok(Some(Frequency::Quarterly)),
        Some("monthly") => Ok(Some(Frequency::Monthly)),
        Some(other) => Err(ToolFailure::invalid_arguments(format!(
            "`frequency` is `{}`; it must be `annual`, `quarterly` or `monthly`",
            Sanitiser::new(Budget::default()).identifier(other)
        ))
        .suggesting("Pass one of the three, or leave `frequency` out to read every grain.")),
    }
}

/// What the grain filter left out of one answer.
#[derive(Debug, Default, PartialEq, Eq)]
struct Kept {
    /// The first and last year of the values of the grain, when years were applied here.
    years: Option<(i64, i64)>,
    /// Values of the grain whose label gives no year, left out because years were asked for.
    undated: usize,
}

/// The observations of the `wanted` grain, inside `window` when this server has to apply it.
/// With no grain asked, the series as INS sent it.
fn keep_grain(
    mut series: crate::observations::Series,
    wanted: Option<&crate::observations::Frequency>,
    window: Option<(i64, i64)>,
) -> (crate::observations::Series, Kept) {
    let mut kept = Kept::default();
    let Some(wanted) = wanted else {
        return (series, kept);
    };
    series
        .observations
        .retain(|o| o.period.frequency == *wanted);
    if let Some((from, to)) = window {
        series.observations.retain(|observation| {
            let Some(year) =
                crate::observations::label_year(&observation.period.label).map(i64::from)
            else {
                kept.undated += 1;
                return false;
            };
            let (first, last) = kept.years.unwrap_or((year, year));
            kept.years = Some((first.min(year), last.max(year)));
            (from..=to).contains(&year)
        });
    }
    (series, kept)
}

/// What an answer says about grains: several at once, a grain that none of the values has,
/// and years applied here rather than by INS.
fn grain_caveats(
    wanted: Option<&crate::observations::Frequency>,
    present: &[String],
    (returned, returned_grains): (usize, &[crate::observations::Frequency]),
    count: usize,
    local_window: Option<(i64, i64)>,
    kept: &Kept,
    clean: &mut Sanitiser,
) -> Vec<String> {
    let mut named = |grains: &[crate::observations::Frequency]| {
        grains
            .iter()
            .map(|frequency| clean.text(frequency.word()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut said = Vec::new();
    if present.len() > 1 {
        said.push(format!(
            "these values are of more than one grain: {}. Each series states its \
             `frequency`; do not add or compare values of different grains. Pass `frequency` \
             (`annual`, `quarterly` or `monthly`) to read one.",
            present.join(", ")
        ));
    }
    if let Some(wanted) = wanted
        && returned > 0
        && count == 0
        && kept.years.is_none()
        && kept.undated == 0
    {
        said.push(format!(
            "INS returned {returned} values for this request and none is {}; their grains: {}. \
             Leave `frequency` out to read them.",
            wanted.word(),
            named(returned_grains)
        ));
    }
    if let Some((from, to)) = local_window {
        let undated = if kept.undated > 0 {
            format!(
                " {} quarterly values carried a period that gives no year and were left out.",
                kept.undated
            )
        } else {
            String::new()
        };
        said.push(format!(
            "the years {from} to {to} were applied by this server, not by INS: the request was \
             sent without a period, because the frequency codes this server sends (`Y|M`) name \
             no quarter.{undated}"
        ));
    }
    said
}

/// The refusal of a window that runs backwards.
fn backwards(from: i64, to: i64) -> ToolFailure {
    ToolFailure::invalid_arguments(format!("`from_year` {from} is after `to_year` {to}"))
}

/// A year window, if any, and the sentence saying how it was completed, if it was.
type YearWindow = (Option<(i64, i64)>, Option<String>);

/// The window to ask INS for, and what to say about how it was completed.
///
/// One bound alone used to be dropped, and the whole series came back as if neither had
/// been sent: "since 2010" answered with 1990 onwards, and nothing said so. The missing
/// bound now comes from `measured` — the first and last period INS reports data for this
/// selection, asked for when one bound is given — or, when INS reports none, from the
/// cube's declared coverage, which is a claim and is said to be one. With neither, the
/// half window is refused rather than guessed. A declared year of `0` is a catalogue
/// entry that did not parse, and counts as none.
fn window(
    cube_id: &str,
    from: Option<i64>,
    to: Option<i64>,
    measured: Option<(i64, i64)>,
    declared: Option<crate::catalogue::DeclaredPeriod>,
) -> Result<YearWindow, ToolFailure> {
    let declared = declared
        .filter(|d| d.start_year > 0 && d.finish_year > 0)
        .map(|d| (d.start_year, d.finish_year));
    let (range, source) = match (measured, declared) {
        (Some(range), _) => (Some(range), "the last year INS has data for this selection"),
        (None, Some(range)) => (
            Some(range),
            "the last year the cube declares — a claim, not a measurement; pass `to_year` to \
             look further",
        ),
        (None, None) => (None, ""),
    };
    let first_source = source
        .replace("the last year", "the first year")
        .replace("`to_year` to look further", "`from_year` to look earlier");
    let cannot_complete = |given: &str, missing: &str| {
        ToolFailure::invalid_arguments(format!(
            "only `{given}` was given, and neither INS nor cube `{cube_id}` says which years \
             there are data for, to complete the window with"
        ))
        .suggesting(format!("Pass `{missing}` as well, or neither."))
    };
    match (from, to, range) {
        (Some(from), Some(to), _) if from > to => Err(backwards(from, to)),
        (Some(from), Some(to), _) => Ok((Some((from, to)), None)),
        (Some(from), None, Some((_, finish))) => {
            let to = finish.max(from);
            Ok((
                Some((from, to)),
                Some(format!(
                    "only `from_year` was given, so the window ran to {to}, {source}"
                )),
            ))
        }
        (None, Some(to), Some((start, _))) => {
            let from = start.min(to);
            Ok((
                Some((from, to)),
                Some(format!(
                    "only `to_year` was given, so the window started at {from}, {first_source}"
                )),
            ))
        }
        (Some(_), None, None) => Err(cannot_complete("from_year", "to_year")),
        (None, Some(_), None) => Err(cannot_complete("to_year", "from_year")),
        (None, None, _) => Ok((None, None)),
    }
}

#[cfg(test)]
mod request_ceilings;

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    /// #155: a delay the INS portal stated reaches the caller as a number.
    #[test]
    fn a_rate_limited_ins_portal_gives_the_delay_it_stated() {
        let limited = |stated| {
            to_failure(InsError::Http(tn_http::HttpError::RateLimited {
                host: "example.tn".to_owned(),
                retry_after: std::time::Duration::from_secs(7),
                stated,
            }))
        };
        assert_eq!(limited(true).retry_after_seconds(), Some(7));
        assert_eq!(limited(false).retry_after_seconds(), None);
    }

    #[test]
    fn the_indicator_cap_in_the_schema_is_the_cap_enforced() {
        let schema = serde_json::to_value(schemars::schema_for!(ObservationArgs)).unwrap();
        assert_eq!(
            schema
                .pointer("/properties/indicators/maxItems")
                .and_then(serde_json::Value::as_u64),
            Some(MAX_INDICATORS as u64)
        );
    }

    /// TOOL-12: the statistics server's filters take numbers too.
    #[test]
    fn a_numeric_filter_value_is_accepted_as_its_text() {
        let args: ObservationArgs = serde_json::from_value(serde_json::json!({
            "indicators": ["x"],
            "filters": {"Genre": 1, "Annee": 2019.0}
        }))
        .expect("accepted");
        let filters = args.filters.expect("present");
        assert_eq!(filters.get("Genre").map(String::as_str), Some("1"));
        assert_eq!(filters.get("Annee").map(String::as_str), Some("2019"));
    }

    fn series_of(keys: &[&str]) -> crate::observations::Series {
        let sets: String = keys
            .iter()
            .map(|key| {
                format!(
                    "<Set Period=\"YEARS:2014\" UNITS=\"1\" RDS_DICT_INDICATORS_NSO=\"{key}\" \
                     RDS_DICT_REGIONS_NSO=\"0\">1.0</Set>"
                )
            })
            .collect();
        crate::observations::parse_series(&format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><Series State=\"Success\">{sets}</Series>"
        ))
        .expect("parses")
    }

    fn asked(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| (*k).to_owned()).collect()
    }

    /// #152: two indicators, one with a series and one without. The answer named
    /// neither the gap nor the indicator.
    #[test]
    fn an_indicator_with_no_series_among_several_is_named() {
        let (status, caveat) = indicator_coverage(
            &series_of(&["27523489"]),
            "RDS_DICT_INDICATORS_NSO",
            &asked(&["27523489", "99999"]),
            false,
        );

        let empty = status.iter().find(|s| s.source == "99999").expect("named");
        assert_eq!(empty.status, tn_mcp_common::SourceState::NoData);
        assert_eq!(empty.reason.as_deref(), Some("source_absent"));
        let answered = status
            .iter()
            .find(|s| s.source == "27523489")
            .expect("kept");
        assert_eq!(answered.status, tn_mcp_common::SourceState::Answered);
        let detail = match caveat {
            Some(Caveat::PartialCoverage { detail }) => detail,
            other => unreachable!("expected a partial-coverage caveat, got {other:?}"),
        };
        assert!(
            detail.contains("`99999`") && detail.contains("no series"),
            "{detail}"
        );
        assert!(!detail.contains("27523489"), "{detail}");
    }

    #[test]
    fn nothing_is_said_when_every_requested_indicator_has_a_series() {
        let (status, caveat) = indicator_coverage(
            &series_of(&["1", "2"]),
            "RDS_DICT_INDICATORS_NSO",
            &asked(&["1", "2", "2"]),
            false,
        );
        assert!(status.is_empty() && caveat.is_none());
    }

    #[test]
    fn a_single_indicator_or_an_all_empty_answer_is_left_to_the_outcome() {
        // One indicator, or none with a series: the empty-result outcome already says it.
        for requested in [asked(&["9"]), asked(&["8", "9"])] {
            let (status, caveat) = indicator_coverage(
                &series_of(&["1"]),
                "RDS_DICT_INDICATORS_NSO",
                &requested,
                false,
            );
            assert!(status.is_empty() && caveat.is_none(), "{requested:?}");
        }
        let (status, caveat) = indicator_coverage(
            &series_of(&[]),
            "RDS_DICT_INDICATORS_NSO",
            &asked(&["8", "9"]),
            false,
        );
        assert!(status.is_empty() && caveat.is_none());
    }

    #[test]
    fn a_year_is_four_digits() {
        assert_eq!(year("from_year", Some("2014")).unwrap(), Some(2014));
        assert_eq!(year("from_year", Some(" ")).unwrap(), None);
        assert_eq!(year("from_year", None).unwrap(), None);
        for bad in ["14", "2014-01", "deux mille", "20145"] {
            let failure = year("from_year", Some(bad)).expect_err(bad);
            assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "{bad}");
        }
    }

    #[test]
    fn one_bound_is_completed_from_what_ins_measures_and_said() {
        let declared = Some(crate::catalogue::DeclaredPeriod {
            start_year: 1990,
            finish_year: 2020,
        });
        // INS measures data to 2024; the catalogue claims 2020. The measurement wins,
        // or the newest four years would be cut off.
        let (period, said) = window("C", Some(2010), None, Some((1985, 2024)), declared).unwrap();
        assert_eq!(
            period,
            Some((2010, 2024)),
            "since 2010, to the last measured year"
        );
        let said = said.unwrap_or_default();
        assert!(
            said.contains("ran to 2024") && said.contains("INS has data"),
            "{said}"
        );
        let (period, said) = window("C", None, Some(2000), Some((1985, 2024)), declared).unwrap();
        assert_eq!(period, Some((1985, 2000)));
        assert!(said.unwrap_or_default().contains("started at 1985"));
    }

    #[test]
    fn without_a_measurement_the_declared_period_is_used_and_called_a_claim() {
        let declared = Some(crate::catalogue::DeclaredPeriod {
            start_year: 1990,
            finish_year: 2024,
        });
        let (period, said) = window("C", Some(2010), None, None, declared).unwrap();
        assert_eq!(period, Some((2010, 2024)));
        assert!(said.unwrap_or_default().contains("a claim"));
        assert_eq!(
            window("C", None, None, None, declared).unwrap(),
            (None, None)
        );
        assert_eq!(
            window("C", Some(2001), Some(2003), None, declared).unwrap(),
            (Some((2001, 2003)), None)
        );
        // A declared year of 0 did not parse: it is no declaration.
        let unparsed = Some(crate::catalogue::DeclaredPeriod {
            start_year: 0,
            finish_year: 0,
        });
        assert!(window("C", Some(2010), None, None, unparsed).is_err());
    }

    /// #282: a cube that declares only its first year has no declared period, so the
    /// check that refuses a window outside the declared range has nothing to refuse on,
    /// and a whole window is kept as asked.
    #[test]
    fn a_cube_with_only_a_first_year_does_not_refuse_a_window() {
        let xml = "<?xml version=\"1.0\" encoding=\"utf-8\"?><Structure Status=\"Success\"><Sources>\
             <Source Id=\"C_A\" Key=\"1\" Name=\"A\"><Period><StartYear>2014</StartYear></Period></Source>\
             </Sources></Structure>";
        let declared = crate::catalogue::parse_structure(xml)
            .unwrap()
            .cubes
            .first()
            .and_then(|c| c.declared_period);
        assert_eq!(declared, None);
        assert_eq!(
            window("C_A", Some(2001), Some(2003), None, declared).unwrap(),
            (Some((2001, 2003)), None)
        );
    }

    #[test]
    fn a_window_that_cannot_be_completed_or_runs_backwards_is_refused() {
        assert!(window("C", Some(2010), None, None, None).is_err());
        assert!(window("C", None, Some(2010), None, None).is_err());
        assert!(window("C", Some(2020), Some(2010), None, None).is_err());
    }

    #[tokio::test]
    async fn every_cache_and_the_client_report_to_this_servers_counters() {
        // CODE-09. The counters the shutdown snapshot and `/readyz` publish were never
        // fed: each cache and client here must report into this server's own.
        let server = InsMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("counted").unwrap();
        server.catalogue.record_incomplete(&key, "a test");
        server.dimensions.record_incomplete(&key, "a test");
        server
            .client
            .portal_client()
            .observer()
            .expect("the client reports to someone")
            .retrying(
                "dataportal.ins.tn",
                1,
                &tn_http::HttpError::UpstreamServerError {
                    host: "dataportal.ins.tn".to_owned(),
                    status: 503,
                    attempts: 1,
                },
            );

        let counted = server.metrics.snapshot();
        assert_eq!(counted.cache_incomplete_refreshes, 2);
        assert_eq!(counted.upstream_retries, 1);
    }

    #[tokio::test]
    async fn the_dimension_cache_is_bounded_in_bytes() {
        // CODE-15. Keyed on cube and dimension, with the indicator tree at 2.3 MB: a
        // cache without a budget weighs nothing, so a weight here means it has one.
        let server = InsMcpServer::new().expect("server");
        let key = tn_mcp_common::cache_key("weighed").unwrap();
        let dimension = DimensionElements {
            id: Some("indicator".to_owned()),
            name: Some("x".repeat(10_000)),
            attributes: Vec::new(),
            roots: Vec::new(),
        };
        let weight = dimension.approximate_bytes();
        server
            .dimensions
            .insert_complete(&key, dimension)
            .await
            .unwrap();
        assert_eq!(server.dimensions.held_bytes().await, weight);
    }

    #[test]
    fn search_ins_indicators_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<SearchArgs>("limit")
            .expect("`limit` is an argument of `SearchArgs`");
        assert!(
            SEARCH_HITS.is_stated_by(&stated),
            "search_ins_indicators says `{stated}`, but returns {} unasked and {} at most",
            SEARCH_HITS.default_size(),
            SEARCH_HITS.max_size()
        );
    }

    #[test]
    fn the_tool_catalog_is_sorted_and_every_tool_has_a_schema() {
        let server = InsMcpServer::new().expect("server");
        let tools = server.tool_router.list_all();

        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "tools/list must be sorted");

        for tool in &tools {
            assert!(
                tool.output_schema.is_some(),
                "{} has no output schema",
                tool.name
            );
        }
    }

    #[tokio::test]
    async fn the_disk_cache_survives_a_restart() {
        // The point of persisting it: a desktop client restarts often, and
        // refetching 67 KB from a slow portal on every launch is a cost with
        // no benefit.
        let directory = std::env::temp_dir().join(format!("tn-ins-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);

        let cache: Cache<Catalogue> = Cache::open(presets::ins_catalogue(), &directory)
            .await
            .expect("opens");
        let key = tn_mcp_common::cache_key("ins-catalogue").expect("key");
        let catalogue = crate::catalogue::parse_structure(include_str!(
            "../../../fixtures/ins/get_structure.xml"
        ))
        .expect("fixture parses");
        cache
            .insert_complete(&key, catalogue)
            .await
            .expect("insert");
        drop(cache);

        let reopened: Cache<Catalogue> = Cache::open(presets::ins_catalogue(), &directory)
            .await
            .expect("reopens");
        let hit = reopened.get(&key).await.expect("survived the restart");
        assert_eq!(hit.value.cubes.len(), 78);

        std::fs::remove_dir_all(&directory).ok();
    }

    #[tokio::test]
    async fn a_second_server_falls_back_to_memory_rather_than_refusing_to_start() {
        // `Cache::open` takes a single-owner lock, which is right — two writers
        // would corrupt it. But a second copy of a read-only catalogue server
        // is a normal thing for someone to run, and failing to start would be
        // a worse outcome than simply not caching.
        let directory = std::env::temp_dir().join(format!("tn-ins-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);

        let held: Cache<Catalogue> = Cache::open(presets::ins_catalogue(), &directory)
            .await
            .expect("first owner");
        let second = Cache::<Catalogue>::open(presets::ins_catalogue(), &directory).await;
        assert!(second.is_err(), "the lock must actually exclude");

        // Which is exactly the case `with_disk_cache` degrades rather than
        // propagates.
        drop(held);
        std::fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn no_tool_can_emit_an_observation_without_attribution() {
        // `MCP-03` §3: "Do not allow an observation payload without source
        // attribution." The type system enforces it — `AttributedSeries` has no
        // constructor that skips attribution — and this pins the tool to that
        // type through the schema a client actually sees.
        //
        // The check is structural on purpose. An earlier version of this test
        // searched the serialised schema for the string "attribution" and
        // passed even after the type was swapped back to a bare `Series`: it
        // was matching the word in a doc comment. A test that cannot fail is
        // worse than no test, because it is counted as coverage.
        let server = InsMcpServer::new().expect("server");
        let tools = server.tool_router.list_all();
        let observations = tools
            .iter()
            .find(|t| t.name == "get_ins_observations")
            .expect("the observation tool");

        let schema =
            serde_json::to_value(observations.output_schema.as_ref().expect("output schema"))
                .expect("schema serialises");
        let definitions = schema
            .get("$defs")
            .and_then(|d| d.as_object())
            .expect("the schema defines its types");

        // Any type carrying a measured `value` is an observation payload. Since TOOL-15
        // a value is a point of a series, and its provenance is on the series: so every
        // type that holds such a payload must require `attribution` and `indicator`, and
        // the payload must appear nowhere else.
        let reference = |name: &str| format!("\"#/$defs/{name}\"");
        let mut checked = 0;
        for (name, definition) in definitions {
            let Some(properties) = definition.get("properties").and_then(|p| p.as_object()) else {
                continue;
            };
            if !properties.contains_key("value") {
                continue;
            }
            checked += 1;
            let holders: Vec<(&String, &serde_json::Value)> = definitions
                .iter()
                .filter(|(_, d)| d.to_string().contains(&reference(name)))
                .collect();
            assert!(
                !holders.is_empty(),
                "`{name}` carries a value and nothing holds it"
            );
            for (holder, holding) in holders {
                let required: Vec<&str> = holding
                    .get("required")
                    .and_then(|r| r.as_array())
                    .map(|r| r.iter().filter_map(serde_json::Value::as_str).collect())
                    .unwrap_or_default();
                for field in ["attribution", "indicator"] {
                    assert!(
                        required.contains(&field),
                        "`{holder}` holds `{name}` values without requiring `{field}`"
                    );
                }
            }
            // Nor may the result reach it except through such a holder.
            assert!(
                !schema
                    .get("properties")
                    .map(serde_json::Value::to_string)
                    .unwrap_or_default()
                    .contains(&reference(name)),
                "the result reaches `{name}` directly, outside an attributed series"
            );
        }
        assert_eq!(
            checked, 1,
            "expected exactly one observation payload type in the schema"
        );

        // And the spec's other rule: declared coverage reported separately
        // from actual coverage.
        let result = definitions
            .get("ObservationResult")
            .and_then(|d| d.get("properties"))
            .and_then(|p| p.as_object())
            .expect("ObservationResult");
        assert!(result.contains_key("declared_period"));
        assert!(result.contains_key("outcome"));
    }

    #[test]
    fn the_observation_tool_is_advertised() {
        // It was deliberately absent while `GetData` was unmapped, on the
        // grounds that a tool which always returns nothing is worse than none.
        // Now that the schema is known, its absence would be the bug.
        let server = InsMcpServer::new().expect("server");
        let names: Vec<String> = server
            .tool_router
            .list_all()
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        assert!(
            names.iter().any(|n| n == "get_ins_observations"),
            "expected an observation tool, got {names:?}"
        );
        assert_eq!(
            names.len(),
            6,
            "the four this portal was measured for, plus the generic `search`/`fetch` \
             a deep-research client requires: {names:?}"
        );
    }

    #[test]
    fn the_instructions_teach_the_three_traps_before_the_first_call() {
        let info = InsMcpServer::new().expect("server").get_info();
        let instructions = info.instructions.expect("instructions");
        assert!(instructions.contains("path"), "paths identify indicators");
        assert!(
            instructions.contains("attribution"),
            "attribution is required"
        );
        // The trap that replaced "observations are unavailable": an empty
        // result has two meanings, and a model that assumes the wrong one
        // reports missing data where there is none.
        assert!(
            instructions.contains("never ambiguous"),
            "the model must be told an empty result is diagnosable"
        );
    }

    #[test]
    fn transport_errors_are_readable_and_retryable() {
        let failure = to_failure(InsError::Http(tn_http::HttpError::UpstreamServerError {
            host: "dataportal.ins.tn".to_owned(),
            status: 503,
            attempts: 5,
        }));
        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
        assert!(failure.kind().is_retryable());
        assert!(!failure.kind().is_protocol_error());
    }

    /// M10 review: a refusal by this family's own transport is not the portal being slow,
    /// and must not be advertised as worth retrying.
    #[test]
    fn a_refusal_is_not_told_to_wait_and_retry() {
        for error in [
            tn_http::HttpError::PlaintextRefused {
                host: "dataportal.ins.tn".to_owned(),
            },
            tn_http::HttpError::AddressNotPublic {
                host: "dataportal.ins.tn".to_owned(),
                addresses: "127.0.0.1".to_owned(),
            },
            tn_http::HttpError::RedirectedOffAllowlist {
                from: "dataportal.ins.tn".to_owned(),
                to: "169.254.169.254".to_owned(),
            },
        ] {
            let failure = to_failure(InsError::Http(error));
            assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
            assert!(!failure.kind().is_retryable());
            assert!(
                failure
                    .suggestion()
                    .is_some_and(|s| s.contains("Retrying will not help")),
                "{:?}",
                failure.suggestion()
            );
        }
    }

    #[test]
    fn a_dtd_is_reported_as_an_upstream_problem_and_not_retried() {
        let failure = to_failure(InsError::DtdRefused {
            operation: "GetStructure",
        });
        assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
        assert!(!failure.kind().is_retryable());
    }
}
