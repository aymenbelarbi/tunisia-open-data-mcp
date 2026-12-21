//! Climate station observations from the agriculture portal.
//!
//! # Why this is not a resource map
//!
//! [`crate::places`] pins nine resources in a committed TOML because the
//! culture portal returns a different schema from almost every resource. The
//! agriculture portal is worse in aggregate — a survey of 183 queryable
//! resources found **151 distinct schemas**, one of them with mojibake'd Arabic
//! column names — and yet the climate corpus inside it is the exception:
//!
//! ```text
//! datasets named `station-climatique-*`, sharing exactly:
//!     Date, nom_ar, nom_fr, unite, valeur          (every column typed `text`)
//! ```
//!
//! One schema across the whole corpus means the stations can be resolved at
//! call time from the dataset-name prefix, and a pinned map would be a file to
//! maintain for no benefit. That is a measurement, not a convenience: see
//! `fixtures/ckan/agridata_datastore_schemas.json` and
//! `scripts/survey-portal.sh agridata`.
//!
//! The rest of the portal is not covered here. Water tables and fisheries are reached by
//! `find_water_resource_data` and `find_crop_production_data` (`agri.rs`), which search
//! by subject rather than pinning 151 schemas. Rainfall summaries, irrigated perimeters,
//! development groups and some hill lakes are reached by no shortcut. Issue #92 tabulates
//! all 183 queryable resources by subject and holds that decision. This said "tracked on
//! issue #42" after #42 had closed, and called water and fisheries uncovered when two
//! tools covered them.
//!
//! # One schema is not one vocabulary
//!
//! The first version of this module confused those two things and shipped a
//! bug. Every station uses the same five columns, so it baked the *values* of
//! `nom_fr` into a twelve-entry constant derived from one station's first 500
//! rows, and used it both to advertise what a station records and to reject
//! anything else.
//!
//! Measured across every station that answers (2026-08-03): **27 distinct
//! measurements, 2 to 13 per station, and exactly one station matching the
//! constant.** The stations are two firmware families that share no vocabulary
//! at all — one labels in English (`HC Air temperature`), one in French
//! (`Température`), and no station records both. So the constant refused
//! fifteen real measurements, and the accent-folding fallback quietly mapped
//! `Température` onto `HC Air temperature`, producing a *successful* result
//! with zero rows for a station whose whole output is temperature.
//!
//! Hence the rule this module now follows: **the station's own rows are the
//! only authority on what the station records.** `datastore_search` with
//! `fields=nom_fr,unite&distinct=true` answers it in one small request — 12
//! rows out of 30,768 — so there is no efficiency argument for guessing either.
//!
//! An unknown measurement is never rejected: it is passed to the portal as
//! asked, and an empty answer comes back labelled as empty, alongside what the
//! station *does* record. "I have no rows for that" is a claim this code can
//! make. "The portal does not record that" is not.
//!
//! # Long format, and what it costs
//!
//! Each row is one reading: a timestamp, a measurement name in French and
//! Arabic, a unit, and a value. A station holds ~30,000 rows spanning a handful
//! of measurements, so:
//!
//! - filtering by measurement happens **upstream** via `datastore_search`
//!   filters, because pulling every row to keep a tenth of them is the portal's
//!   bandwidth, not ours;
//! - date filtering happens **here**, because CKAN's DataStore supports
//!   equality and full text only — there are no comparisons, and the SQL
//!   endpoint that would provide them returns HTTP 500 on this family;
//! - `valeur` is text even though every value is a number, so it is parsed, and
//!   **what fails to parse is counted and reported** rather than dropped
//!   quietly. The culture tools learned that lesson the expensive way, when 929
//!   coordinates in an unexpected format vanished without a trace.

use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_ckan_client::{CkanClient, DatastoreQuery, SearchQuery};
use tn_mcp_common::date::{Timestamp, read_date};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use futures::StreamExt as _;

use crate::fanout;
use crate::profile::PortalId;

/// Datasets whose name starts with this are climate stations.
///
/// The portal's own convention, not ours:
/// `station-climatique-station-bizerte-gda-ghezala-fieldclimate`.
const STATION_PREFIX: &str = "station-climatique";

/// The Solr query that finds them. `name:` is an indexed field, so this is one
/// request rather than a scan.
const STATION_QUERY: &str = "name:station-climatique*";

/// Columns the long format guarantees. Checked before a resource is read, so a
/// schema change reports drift instead of returning nothing.
const REQUIRED_COLUMNS: [&str; 4] = ["Date", "nom_fr", "unite", "valeur"];

/// Upstream rows to pull per station in one call.
///
/// A station holds ~30,000 rows across a handful of measurements; filtered to
/// one measurement that is a few thousand. This bounds the unfiltered case
/// without making a filtered query pointlessly small.
const ROWS_PER_STATION: u32 = 2_000;

/// The most pages one `get_climate_observations` call reads from a station, the first
/// included, when `from` reaches past the newest page (#188): 5 pages, 10,000 rows.
///
/// Provisional. ADR-0006 allows bounded backward paging but sets no ceiling, because the
/// number needs a measurement of the portal's cost per page and an agreement with the Data
/// Steward that has not been made. The pages are read one after another, so the ceiling
/// also bounds the call's duration; change it here and in `COMPATIBILITY.md` together.
const MAX_PAGES_PER_STATION: u32 = 5;

/// Distinct `nom_fr`/`unite` pairs to read when learning a station's vocabulary.
///
/// The largest station measured records 13 measurements. A cap of 200 leaves
/// room for an order of magnitude of upstream change before it truncates, and
/// costs nothing when it does not: `distinct=true` returns as many rows as
/// there are distinct pairs, not the cap.
const VOCABULARY_ROWS: u32 = 200;

/// Arguments to `list_climate_stations`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct StationArgs {
    /// Substring to match against the station name, case-insensitively.
    ///
    /// Omit to list all of them. Matching is substring because the names are
    /// long portal slugs nobody types exactly. The slugs are French, built from place
    /// names: search `beja` or `tibar`, not an English word.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
}

/// The observation window.
///
/// Wider than the place-finding tools because these are dated readings and a
/// caller plotting a series wants the series, not a sample of it.
const OBSERVATIONS: Window = Window::new(100, 500);

/// Arguments to `get_climate_observations`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ObservationArgs {
    /// Station to read, as a slug or any distinctive part of one.
    ///
    /// From `list_climate_stations`. Matching more than one station is an
    /// error naming the candidates rather than a silent choice between them.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub station: String,

    /// Measurement name, as `list_climate_stations` reports it for this station.
    ///
    /// Matched against the station's own `nom_fr` values, case- and
    /// accent-insensitively, so `temperature` reaches `Température`. Stations do
    /// **not** share a vocabulary: a name matching more than one of this
    /// station's measurements is an error listing them, and a name it does not
    /// use returns no observations plus a caveat naming what it does record.
    /// Omit for every measurement the station holds.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub measurement: Option<String>,

    /// Earliest observation, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`, as the portal's own clock
    /// time (it states no zone): a trailing `Z` is not converted. Filtered here, not upstream,
    /// so a `from` older than the newest page is reached by reading older pages, at most 5 per
    /// call. The result states `oldest_observation_read` and `window_start_reached`.
    #[serde(default)]
    #[schemars(pattern(r"^\d{4}(-\d{2}(-\d{2}([ T]\d{2}:\d{2}:\d{2}Z?)?)?)?$"))]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from: Option<String>,

    /// Latest observation to return, same formats as `from`.
    #[serde(default)]
    #[schemars(pattern(r"^\d{4}(-\d{2}(-\d{2}([ T]\d{2}:\d{2}:\d{2}Z?)?)?)?$"))]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to: Option<String>,

    /// How many observations to return, 1–500. Defaults to 100.
    #[serde(default)]
    #[schemars(transform = OBSERVATIONS.schema())]
    pub limit: Option<u32>,
    /// Observations to skip: the `next_offset` a result gave.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// One thing a station measures, named exactly as the portal names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Measurement {
    /// Verbatim `nom_fr` — the string `get_climate_observations` filters on.
    ///
    /// Copy it as it appears. It is the portal's label, not a normalised term,
    /// and the two station families do not use the same words for the same
    /// quantity.
    pub name: String,
    /// The unit or units this station reports it in, verbatim from `unite`. Rows that state no
    /// unit add none (see `unit_not_stated`); no placeholder is listed.
    ///
    /// Normally one. More than one means the portal contradicts itself and the
    /// reading needs checking before it is compared — measured on three names,
    /// including `Pression atmosphérique` reported as both `hPa` and `mm/j`,
    /// which is a rainfall unit and cannot be a pressure.
    pub units: Vec<String>,
    /// `true` when some row of this measurement states no unit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unit_not_stated: bool,
}

/// One climate station.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Station {
    /// The dataset slug, and the key `get_climate_observations` takes.
    pub name: String,
    /// The portal's human-readable title.
    pub title: String,
    /// The organisation publishing it, usually a regional CRDA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Observations held, as the portal reports them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observations: Option<u64>,
    /// What **this** station records, read from its own rows.
    ///
    /// Per-station, because stations differ: measured range is 2 to 13, and the
    /// English- and French-labelled families share no measurement name. Empty
    /// means the vocabulary could not be read, which the result says in a
    /// caveat rather than letting it read as "records nothing".
    pub measurements: Vec<Measurement>,
}

/// What `list_climate_stations` returns.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Stations {
    /// The stations, by name, each with its own measurement list.
    pub stations: Vec<Station>,
    /// How many matched.
    pub matched: usize,
}

/// The fields of a climate observation answer that are not the portal's own text (#233, #184):
/// the reading is parsed from the text the portal wrote, which `raw_value` keeps; the distinct
/// measurement names, the oldest date read and whether the window start was reached are
/// computed here from the rows read. `observed_at`, `measurement`, `unit` and `raw_value` are
/// the portal's own cells, from one station's DataStore resource.
pub(crate) const OBSERVATION_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] = &[
    (
        "observations[].value",
        tn_mcp_common::FieldClass::Transformed,
    ),
    ("measurements", tn_mcp_common::FieldClass::Calculated),
    (
        "oldest_observation_read",
        tn_mcp_common::FieldClass::Calculated,
    ),
    (
        "window_start_reached",
        tn_mcp_common::FieldClass::Calculated,
    ),
];

/// As [`OBSERVATION_FIELD_CLASSES`], when the answer carries the per-column value-state counts
/// of #358, which are computed here from the returned readings.
pub(crate) const OBSERVATION_FIELD_CLASSES_WITH_STATES: &[(&str, tn_mcp_common::FieldClass)] = &[
    (
        "observations[].value",
        tn_mcp_common::FieldClass::Transformed,
    ),
    ("measurements", tn_mcp_common::FieldClass::Calculated),
    (
        "oldest_observation_read",
        tn_mcp_common::FieldClass::Calculated,
    ),
    (
        "window_start_reached",
        tn_mcp_common::FieldClass::Calculated,
    ),
    ("value_states", tn_mcp_common::FieldClass::Calculated),
];

/// The fields of the station list that are not one dataset's own values (#184): each station
/// joins the catalogue record (title, organisation, count) with the vocabulary read from its
/// DataStore rows, and the vocabulary groups the distinct name and unit pairs by name here.
/// The names and units themselves are the portal's.
pub(crate) const STATION_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] = &[
    ("stations[]", tn_mcp_common::FieldClass::Merged),
    (
        "stations[].measurements[]",
        tn_mcp_common::FieldClass::Calculated,
    ),
    (
        "stations[].measurements[].unit_not_stated",
        tn_mcp_common::FieldClass::Calculated,
    ),
];

/// The derived fields the climate tools declare, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    let observations = OBSERVATION_FIELD_CLASSES_WITH_STATES
        .iter()
        .map(|(path, class)| ("get_climate_observations", *path, *class));
    let stations = STATION_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("list_climate_stations", *path, *class));
    observations.chain(stations).collect()
}

/// One reading.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Observation {
    /// When it was taken, as the portal records it: `YYYY-MM-DD HH:MM:SS`.
    pub observed_at: String,
    /// Measurement name, verbatim from `nom_fr`.
    pub measurement: String,
    /// Unit, verbatim from `unite` — `°C`, `mm`, `W/m2`, `deg`. `null` when the row states
    /// none: absent, not a placeholder, and not a claim that the reading is unitless.
    pub unit: Option<String>,
    /// The reading, parsed from text under the shared number grammar (a comma decimal and
    /// space thousands read; an ambiguous `1,234` is no reading).
    pub value: f64,
    /// The reading exactly as the portal wrote it, beside the parsed `value`.
    pub raw_value: String,
    /// The state of the `unite` cell this reading came from, for the per-column summary.
    #[serde(skip)]
    unit_state: Option<tn_mcp_common::value_state::ValueState>,
}

/// What `get_climate_observations` returns.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Observations {
    /// The station read.
    pub station: String,
    /// The readings, oldest first.
    pub observations: Vec<Observation>,
    /// How many matched before the limit was applied.
    pub matched: usize,
    /// Offset for the next page, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// Distinct measurements present in this result.
    pub measurements: Vec<String>,
    /// Rows whose `valeur` was not a number.
    ///
    /// Zero in every station surveyed. It is reported anyway, and as a caveat,
    /// because the alternative is a number that silently means less than the
    /// caller thinks it does.
    pub unparseable_values: usize,
    /// Rows whose `Date` is not a date in a shape read (`YYYY-MM-DD`, optionally with a
    /// time). Left out when `from` or `to` is given; a caveat says so (#314).
    pub unreadable_dates: usize,
    /// The oldest observation date read from the station for this call, in the portal's
    /// `YYYY-MM-DD HH:MM:SS` form, before `from`, `to` and `measurement` windows were
    /// applied to the rows. It states how far back the answer reaches (#188). Absent when
    /// no dated row was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oldest_observation_read: Option<String>,
    /// Present only when `from` was given: whether the rows read reach back past it.
    /// `false` means rows between `from` and `oldest_observation_read` exist at the portal
    /// and are not in this answer (the call stopped at its page ceiling); the result also
    /// carries a `window_not_reached` caveat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_start_reached: Option<bool>,
    /// For each returned field whose source cells were null, blank or an unexplained marker
    /// such as `n/a`, how many of the returned readings were in each state. Today only
    /// `unit` can be. Absent when none was. Never a tag on a reading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_states: Option<tn_mcp_common::value_state::ValueStatesByColumn>,
}

/// The oldest `Date` among rows, as the portal wrote it, compared as dates.
///
/// A row whose date cannot be read as one only counts when no row has a date that can.
fn oldest_read(rows: &[serde_json::Map<String, serde_json::Value>]) -> Option<String> {
    let dates = || {
        rows.iter()
            .filter_map(|r| r.get("Date").and_then(serde_json::Value::as_str))
    };
    dates()
        .filter_map(|d| Some((read_date(d).ok()?.start, d)))
        .min_by_key(|(at, _)| *at)
        .map(|(_, d)| d)
        .or_else(|| dates().min())
        .map(str::to_owned)
}

/// Fold text for comparison: lowercase, accents removed.
///
/// The measurement names are a mix of English and French from the station
/// firmware (`HC Air temperature`, `Solar radiation`), so a caller typing
/// either has to land on the same value.
///
/// Shared with [`crate::columns`] rather than copied. The copy this replaced
/// lowercased with `to_ascii_lowercase`, which leaves `É` untouched — so
/// `Évapotranspiration Horaire`, a real measurement at two stations, could not
/// be reached by typing `evapotranspiration`.
use crate::columns::fold;

/// What a requested measurement name resolved to at one station.
#[derive(Debug, PartialEq, Eq)]
enum Resolved {
    /// Exactly one of the station's measurements matches.
    One(String),
    /// Several do. The caller has to choose; this code must not.
    Ambiguous(Vec<String>),
    /// None do — which is a statement about this station, not about the portal.
    Unknown,
}

/// Match a caller's measurement name against what one station records.
///
/// Three rules, in order, and the order is the fix:
///
/// 1. **An exact fold-match wins outright.** `température` finds `Température`
///    even at a station that also records `HC Air temperature`, because an
///    exact match is not a candidate among others.
/// 2. **A substring match is only usable when it is unique.** Two candidates is
///    a question for the caller. The old code took the first entry of a baked
///    list here and returned the wrong series.
/// 3. **No match is [`Resolved::Unknown`], not an error.** The station's rows
///    are evidence about the station; they are not evidence that the name is
///    meaningless.
fn resolve_measurement(requested: &str, known: &[Measurement]) -> Resolved {
    let folded = fold(requested);
    if let Some(exact) = known.iter().find(|m| fold(&m.name) == folded) {
        return Resolved::One(exact.name.clone());
    }
    let partial: Vec<String> = known
        .iter()
        .filter(|m| fold(&m.name).contains(&folded))
        .map(|m| m.name.clone())
        .collect();
    match partial.len() {
        0 => Resolved::Unknown,
        1 => partial
            .into_iter()
            .next()
            .map_or(Resolved::Unknown, Resolved::One),
        _ => Resolved::Ambiguous(partial),
    }
}

/// Read a `text` column, cleaned, ignoring blanks.
///
/// Every string this module returns comes through here, and it takes the
/// sanitiser rather than trusting each call site to remember: `nom_fr` and
/// `unite` are free text an agronomy service typed, and they end up both in the
/// result and inside caveat sentences.
///
/// Cleaned *before* the emptiness check, so a value made only of bidi overrides
/// reads as absent rather than as a blank measurement name.
fn text(
    row: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    clean: &mut Sanitiser,
) -> Option<String> {
    let value = clean.text(row.get(key)?.as_str()?);
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Turn one long-format row into an [`Observation`].
///
/// Returns `None` when a required field is missing or `valeur` is not a number.
/// The caller counts those rather than ignoring them.
fn observation_from_row(
    row: &serde_json::Map<String, serde_json::Value>,
    clean: &mut Sanitiser,
) -> Option<Observation> {
    let observed_at = text(row, "Date", clean)?;
    let measurement = text(row, "nom_fr", clean)?;
    // A missing unit is not fatal — the reading is still a reading. It is `None`, which
    // serialises as `null`: an empty string would read as "unitless" and a placeholder word
    // could be read as a unit.
    let unit = text(row, "unite", clean);
    // `valeur` is typed `text` upstream for every station. It is read with the grammar the
    // tabular tools use, so a comma decimal and space thousands read, and an ambiguous
    // `1,234` is no reading rather than 1.234 (#233). The text stays beside the number.
    let raw = text(row, "valeur", clean)?;
    let value = tn_tabular::Cell::Text(raw.clone()).as_f64()?;
    // NaN and infinity are not observations. They also do not survive JSON.
    if !value.is_finite() {
        return None;
    }

    Some(Observation {
        observed_at,
        measurement,
        unit,
        value,
        raw_value: raw,
        unit_state: match row.get("unite") {
            Some(serde_json::Value::String(cell)) => {
                tn_mcp_common::value_state::classify_text(&clean.text(cell))
            }
            Some(other) => tn_mcp_common::value_state::classify_json(other),
            None => None,
        },
    })
}

/// Whether `observed_at` falls inside `[from, to]`, compared as dates.
///
/// Both sides are read with the shared date reader (`tn_mcp_common::date`) and compared as
/// instants on the portal's wall-clock, so the `T` and space separators, a trailing `Z`
/// and a fractional second are one thing. A `from` means the start of its year, month or
/// day; a `to` means the end of it, so `to: "2026-08-02"` includes 2026-08-02 23:00 and
/// `to: "2026-02"` includes the 28th or 29th. A row whose date cannot be read is outside
/// any window it is asked about, and inside none-given.
fn within(observed_at: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if from.is_none() && to.is_none() {
        return true;
    }
    let Ok(at) = read_date(observed_at) else {
        return false;
    };
    let bound = |text: &str| read_date(text).ok();
    if let Some(from) = from.and_then(bound)
        && at.start < from.start
    {
        return false;
    }
    if let Some(to) = to.and_then(bound)
        && at.start > to.end()
    {
        return false;
    }
    true
}

/// What [`windowed`] found in the rows read.
struct Windowed {
    readings: Vec<Observation>,
    /// Rows of the window whose `valeur` was not a number, or that lacked a field.
    unparseable: usize,
    /// Rows whose `Date` is not a date in a shape that is read.
    unreadable_dates: usize,
    /// Rows the window holds, readable or not: the denominator of `unparseable`.
    in_window: usize,
}

/// The readings of `records` inside `[from, to]`, the count of rows whose `valeur` was not a
/// number, and the count of rows whose `Date` is not a date in a shape that is read.
///
/// Counted, not skipped: a station that starts emitting `NULL` or a sentinel, or dates as
/// `02/08/2026`, shows up as a number a reader can react to. An unreadable `valeur` is
/// counted only for a row inside the window (#283): a row whose date places it outside
/// `[from, to]` is not part of the answer, so a bad reading there is not the caller's
/// concern. A row whose date cannot be read cannot be placed, so when its reading is bad
/// too it is counted.
fn windowed(
    records: &[serde_json::Map<String, serde_json::Value>],
    from: Option<&str>,
    to: Option<&str>,
    clean: &mut Sanitiser,
) -> Windowed {
    let mut found = Windowed {
        readings: Vec::new(),
        unparseable: 0,
        unreadable_dates: 0,
        in_window: 0,
    };
    for row in records {
        match observation_from_row(row, clean) {
            Some(observation) => {
                if read_date(&observation.observed_at).is_err() {
                    found.unreadable_dates += 1;
                }
                if within(&observation.observed_at, from, to) {
                    found.in_window += 1;
                    found.readings.push(observation);
                }
            }
            None => {
                // Placed by its date alone, which a bad reading does not spoil.
                let placed = text(row, "Date", clean).filter(|d| read_date(d).is_ok());
                if placed.as_deref().is_none_or(|date| within(date, from, to)) {
                    found.unparseable += 1;
                    found.in_window += 1;
                }
            }
        }
    }
    found
}

/// Sort key for an observation date: readable dates in time order, then the rest.
fn date_key(text: &str) -> (bool, Option<Timestamp>) {
    let read = read_date(text).ok().map(|d| d.start);
    (read.is_none(), read)
}

/// Whether the date `oldest` is before the start of the bound `from`, as dates. When
/// `oldest` cannot be read it is compared as text, as it always was.
fn starts_before(oldest: &str, from: &str) -> bool {
    match (read_date(oldest), read_date(from)) {
        (Ok(oldest), Ok(from)) => oldest.start < from.start,
        _ => oldest < from,
    }
}

/// Every climate station on the portal, with its queryable resource.
///
/// Titles and organisation names are portal free text and are cleaned here;
/// resource ids are not, because a mangled UUID would be a broken query rather
/// than untrusted prose.
async fn station_index(
    client: &CkanClient,
    clean: &mut Sanitiser,
) -> Result<StationIndex, ToolFailure> {
    let found = client
        .package_search(&SearchQuery::solr_text(STATION_QUERY).rows(STATION_SEARCH_ROWS))
        .await?;
    // The search is one request of at most `STATION_SEARCH_ROWS` datasets. When the portal
    // reports more than it returned, the stations past the limit are invisible, and a
    // station that is absent from the index would be reported as not existing (#283).
    let unread =
        (found.count > found.results.len() as u64).then_some((found.count, found.results.len()));

    let mut stations = Vec::new();
    for package in &found.results {
        // The Solr wildcard is generous; the prefix is the actual contract.
        if !package.name.starts_with(STATION_PREFIX) {
            continue;
        }
        let Some(resource) = package.resources.iter().find(|r| r.datastore_active) else {
            // A station dataset whose resource is not loaded holds no rows we
            // can query. Skipping it is right; hiding that is not, which is why
            // `matched` counts what is listed rather than what exists.
            continue;
        };
        stations.push((
            Station {
                name: clean.text(&package.name),
                title: clean.text(&package.title),
                organization: clean
                    .optional(package.organization.as_ref().map(|o| o.name.as_str())),
                observations: None,
                // Filled in per station by `list_stations`; the index itself
                // stays one request.
                measurements: Vec::new(),
            },
            resource.id.clone(),
        ));
    }

    stations.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    Ok(StationIndex { stations, unread })
}

/// How many datasets one station search asks for.
const STATION_SEARCH_ROWS: u32 = 100;

/// The stations found, and whether the search was cut short.
struct StationIndex {
    stations: Vec<(Station, String)>,
    /// `(reported total, datasets read)` when the portal reported more datasets than the
    /// search returned.
    unread: Option<(u64, usize)>,
}

impl StationIndex {
    /// The sentence that says the index may be missing stations, when it is cut.
    fn cut_sentence(&self) -> Option<String> {
        self.unread.map(|(total, read)| {
            format!(
                "the station search reported {total} datasets and this tool reads at most \
                 {STATION_SEARCH_ROWS} ({read} were returned), so stations past that limit are \
                 not listed here and a station that is not found may exist"
            )
        })
    }
}

/// Collapse `(nom_fr, unite)` pairs into one [`Measurement`] per name.
///
/// Split out from the request so the folding is testable against recorded rows:
/// this is where a name reported in two units becomes visible instead of one of
/// them winning arbitrarily.
fn measurements_from_pairs(
    rows: &[serde_json::Map<String, serde_json::Value>],
    clean: &mut Sanitiser,
) -> Vec<Measurement> {
    // Per name: the units stated, and whether some row stated none.
    let mut by_name: BTreeMap<String, (std::collections::BTreeSet<String>, bool)> = BTreeMap::new();
    for row in rows {
        let Some(name) = text(row, "nom_fr", clean) else {
            continue;
        };
        let entry = by_name.entry(name).or_default();
        match text(row, "unite", clean) {
            Some(unit) => {
                entry.0.insert(unit);
            }
            None => entry.1 = true,
        }
    }
    by_name
        .into_iter()
        .map(|(name, (units, unit_not_stated))| Measurement {
            name,
            units: units.into_iter().collect(),
            unit_not_stated,
        })
        .collect()
}

/// What one station records, read from that station's rows.
///
/// One request: `distinct` over a two-column projection, which the portal
/// answers with as many rows as there are distinct pairs — 12 rather than
/// 30,768 on the station this was measured against.
///
/// Carries its own [`Sanitiser`] back to the caller rather than borrowing one:
/// `list_climate_stations` runs seventeen of these concurrently, so there is no
/// single `&mut` to share, and [`Sanitiser::absorb`] merges the verdicts when
/// they rejoin.
async fn vocabulary(
    client: &CkanClient,
    resource_id: &str,
) -> Result<(Vec<Measurement>, Sanitiser), ToolFailure> {
    let query = DatastoreQuery::new(VOCABULARY_ROWS)
        .fields(["nom_fr".to_owned(), "unite".to_owned()])
        .distinct();
    let page = client.datastore_query(resource_id, &query).await?;
    let mut clean = Sanitiser::new(Budget::default());
    let measurements = measurements_from_pairs(&page.records, &mut clean);
    Ok((measurements, clean))
}

/// The two things a caller is owed about portal-authored strings.
///
/// Said by both tools, from one place, so they cannot drift apart:
/// `portal_sourced_text` always, because untrusted is the resting state of
/// station titles and measurement names, and the stronger statement only when
/// text actually had to be altered.
fn with_text_caveats<T>(envelope: ResultEnvelope<T>, clean: &Sanitiser) -> ResultEnvelope<T> {
    envelope.with_caveats(tn_mcp_common::text_caveats(clean))
}

/// List the climate stations.
///
/// # Errors
///
/// [`ToolFailure`] when the portal cannot be searched at all.
pub async fn list_stations(
    client: &Arc<CkanClient>,
    cache: &fanout::FanOutCache,
    args: &StationArgs,
) -> Result<ResultEnvelope<Stations>, ToolFailure> {
    // Titles, organisation names and every measurement name below are written
    // by the agronomy services that publish the stations.
    let mut clean = Sanitiser::new(Budget::default());

    let needle = args.query.as_deref().map(fold);
    let index = station_index(client, &mut clean).await?;
    let index_cut = index.cut_sentence();
    let matches: Vec<(Station, String)> = index
        .stations
        .into_iter()
        .filter(|(s, _)| {
            needle.as_ref().is_none_or(|needle| {
                fold(&s.name).contains(needle) || fold(&s.title).contains(needle)
            })
        })
        .collect();

    // One cached, single-flighted read per station, at most `FAN_OUT_CONCURRENCY` at a
    // time and within `FAN_OUT_BUDGET` (#160): ten identical calls make one set of reads,
    // and a station that did not answer is named with the kind of failure. A caller who
    // has to fetch observations to discover the vocabulary has paid for a round trip, and
    // the constant that used to save it was wrong for sixteen stations out of seventeen.
    let ids: Vec<String> = matches.iter().map(|(_, id)| id.clone()).collect();
    let query = DatastoreQuery::new(VOCABULARY_ROWS)
        .fields(["nom_fr".to_owned(), "unite".to_owned()])
        .distinct();
    let deadline = tokio::time::Instant::now() + fanout::FAN_OUT_BUDGET;
    let legs: Vec<_> = fanout::read_each(
        client,
        cache,
        fanout::Kind {
            portal: "agridata",
            name: "vocabulary",
        },
        &query,
        &ids,
        deadline,
    )
    .collect()
    .await;

    let mut unreadable: Vec<(String, fanout::LegFailure)> = Vec::new();
    let mut age = tn_mcp_common::CacheAge::NOW;
    let mut stations: Vec<Station> = Vec::with_capacity(matches.len());
    for ((mut station, _), leg) in matches.into_iter().zip(legs) {
        match leg {
            Ok(leg) => {
                let mut branch = Sanitiser::new(Budget::default());
                station.measurements = measurements_from_pairs(&leg.page.records, &mut branch);
                clean.absorb(&branch);
                age = age.older(leg.age);
            }
            // A station whose rows will not answer is still a station; it is
            // listed with an empty vocabulary and named in a caveat, because
            // dropping it would understate the portal and silently returning
            // `[]` would misdescribe the station.
            Err(failure) => unreadable.push((station.name.clone(), failure)),
        }
        stations.push(station);
    }

    let matched = stations.len();
    // Merged from several resources, so derived (#179).
    let mut result = PortalId::Agridata
        .envelope_aged(Stations { stations, matched }, age)
        .derived()
        .with_field_classes(STATION_FIELD_CLASSES);
    result = with_text_caveats(result, &clean);
    // Free text that found nothing: say which language to try next (ADR-0003, #360).
    if matched == 0
        && let Some(hint) = args
            .query
            .as_deref()
            .and_then(tn_mcp_common::no_match_caveat)
    {
        result = result.with_caveat(hint);
    }
    if let Some(detail) = index_cut {
        result = result.with_caveat(Caveat::PartialCoverage { detail });
    }
    if !unreadable.is_empty() {
        let named: Vec<String> = unreadable
            .iter()
            .map(|(name, failure)| format!("{name} ({})", failure.kind))
            .collect();
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} of {matched} stations did not answer a vocabulary query, so their \
                 `measurements` are empty rather than known-empty: {}. Failure kinds: {}",
                unreadable.len(),
                named.join(", "),
                fanout::omitted_sentence(
                    &unreadable
                        .iter()
                        .map(|(_, f)| f.clone())
                        .collect::<Vec<_>>()
                )
            ),
        });
    }
    Ok(result)
}

/// A bound in the form the observations are compared in, or `None` if it is not a date.
///
/// `YYYY`, `YYYY-MM`, `YYYY-MM-DD` and `YYYY-MM-DD HH:MM:SS` compare correctly as text
/// against the portal's `YYYY-MM-DD HH:MM:SS`, because that format sorts
/// chronologically; [`within`] extends a short `to` to the end of its year, month or day.
/// ISO's `T` separator, and a trailing `Z`, are read as the space form, since that is
/// the shape a model writes by default. Anything else — `2019/01/01`, `01-01-2019` — sorts
/// wrongly as text, kept nothing, and said nothing; it is refused (TOOL-12).
fn as_bound(value: &str) -> Option<String> {
    let shape = |text: &str, pattern: &str| {
        text.len() == pattern.len()
            && text.chars().zip(pattern.chars()).all(|(c, p)| match p {
                'd' => c.is_ascii_digit(),
                other => c == other,
            })
    };
    let value = value
        .strip_suffix('Z')
        .unwrap_or(value)
        .replacen('T', " ", 1);
    ["dddd", "dddd-dd", "dddd-dd-dd", "dddd-dd-dd dd:dd:dd"]
        .iter()
        .any(|pattern| shape(&value, pattern))
        // The right shape is not enough: `2019-13` or `2019-02-30` would be dropped by the
        // date comparison, so the window would filter nothing and say nothing.
        .then_some(value)
        .filter(|value| read_date(value).is_ok())
}

/// The `from` and `to` bounds as compared, or the refusal of one that is not a date.
///
/// Checked by `get_climate_observations` before it asks for a portal, so a malformed
/// bound is refused at once and offline, rather than after the portal is reached — or
/// not, when it is down.
///
/// # Errors
///
/// [`ToolFailure`] for a bound that is not a date, or a window that runs backwards.
pub(crate) fn bounds(
    args: &ObservationArgs,
) -> Result<(Option<String>, Option<String>), ToolFailure> {
    // Trimmed once, and the trimmed value is what is both checked and compared: a blank
    // bound is no bound, and a padded one is the date inside it. Checking the trimmed text
    // and filtering on the raw one let `" 2019-01-01"` through the check and then compare
    // as a different string.
    let bound = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    let checked = |name: &str, value: Option<String>| -> Result<Option<String>, ToolFailure> {
        value
            .map(|value| {
                as_bound(&value).ok_or_else(|| {
                    ToolFailure::invalid_arguments(format!(
                        "`{name}` is `{value}`; it must be a date: `YYYY`, `YYYY-MM`, \
                         `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`"
                    ))
                    .suggesting("For example `from: \"2019-01-01\"`.")
                })
            })
            .transpose()
    };
    let from = checked("from", bound(&args.from))?;
    let to = checked("to", bound(&args.to))?;
    if let (Some(start), Some(end)) = (&from, &to)
        && let (Ok(first), Ok(last)) = (read_date(start), read_date(end))
        && first.start > last.end()
    {
        return Err(ToolFailure::invalid_arguments(format!(
            "`from` {start} is after `to` {end}"
        )));
    }
    Ok((from, to))
}

/// The caveat for a bound written with a trailing `Z`, which is accepted but not converted.
///
/// No recorded fixture or document states the time zone of the station `Date` values, so a
/// `Z` cannot be turned into the portal's clock; the bound is compared as the clock time
/// written, and the caller is told, rather than refused (#283).
fn utc_mark_sentence(args: &ObservationArgs) -> Option<String> {
    let marked = [args.from.as_deref(), args.to.as_deref()]
        .into_iter()
        .flatten()
        .any(|b| b.trim().ends_with('Z'));
    marked.then(|| {
        "a bound ended in `Z` (UTC) and was not converted: `from` and `to` are compared with \
         the portal's own `Date` values as the clock time written, and the time zone of those \
         values is not stated by the portal. Hours near the edge of the window may be \
         shifted by the zone difference"
            .to_owned()
    })
}

/// Read observations from one station.
///
/// # Errors
///
/// [`ToolFailure`] when the station cannot be identified — unknown, or matching
/// more than one — or when the portal will not answer.
pub async fn observations(
    client: &Arc<CkanClient>,
    args: &ObservationArgs,
) -> Result<ResultEnvelope<Observations>, ToolFailure> {
    let (from, to) = bounds(args)?;
    let mut clean = Sanitiser::new(Budget::default());

    let station_search = station_index(client, &mut clean).await?;
    let index_cut = station_search.cut_sentence();
    let index = station_search.stations;
    let needle = fold(args.station.trim());
    if needle.is_empty() {
        return Err(
            ToolFailure::new(ToolErrorKind::InvalidArguments, "`station` is empty")
                .suggesting("Call list_climate_stations to see the available stations."),
        );
    }

    let matches: Vec<&(Station, String)> = index
        .iter()
        .filter(|(s, _)| fold(&s.name).contains(&needle))
        .collect();

    let (station, resource_id) = match matches.as_slice() {
        [only] => (&only.0, &only.1),
        [] => {
            return Err(ToolFailure::new(
                ToolErrorKind::NotFound,
                format!(
                    "no climate station matches `{}`{}",
                    args.station,
                    index_cut.map_or_else(String::new, |cut| format!(" ({cut})"))
                ),
            )
            .suggesting(format!(
                "There are {} stations. Call list_climate_stations to see them.",
                index.len()
            )));
        }
        // Never guess. Two stations differing by one token is exactly the case
        // where picking one silently returns the wrong governorate's weather.
        many => {
            let names: Vec<&str> = many.iter().map(|(s, _)| s.name.as_str()).take(6).collect();
            return Err(ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!(
                    "`{}` matches {} stations, not one",
                    args.station,
                    many.len()
                ),
            )
            .suggesting(format!("Did you mean one of: {}?", names.join(", "))));
        }
    };

    let limit = OBSERVATIONS.resolve_usize(args.limit);

    // Filter by measurement upstream when one was named: it turns ~30,000 rows
    // into a few thousand and costs the portal less. An equality filter needs
    // the exact `nom_fr`, so the name is resolved against **this station's**
    // vocabulary — read from its rows, never from a baked list.
    // `_id` breaks ties: every hour carries one row per measurement, so `Date` alone is not a
    // total order, and rows with equal dates could move across a page boundary between two
    // offset reads (skipped or read twice) when the call pages backwards (#188).
    let mut query = DatastoreQuery::new(ROWS_PER_STATION).sort("Date desc, _id desc");
    let mut asked_for: Option<String> = None;
    let mut unmatched: Option<Vec<String>> = None;
    if let Some(requested) = args
        .measurement
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        // One extra request, and the reason the tool can be honest: without it
        // there is nothing to resolve against except a guess about the corpus.
        let (known, branch) = vocabulary(client, resource_id).await?;
        clean.absorb(&branch);
        match resolve_measurement(requested, &known) {
            Resolved::One(name) => {
                query = query.filter("nom_fr", name.clone());
                asked_for = Some(name);
            }
            // Never pick one. `temperature` against a station recording both
            // `Température` and `HC Air temperature` is a question, not a
            // preference, and answering it silently returns a different series
            // than the caller asked for.
            Resolved::Ambiguous(candidates) => {
                return Err(ToolFailure::new(
                    ToolErrorKind::InvalidArguments,
                    format!(
                        "`{requested}` matches {} measurements at station `{}`, not one",
                        candidates.len(),
                        station.name
                    ),
                )
                .suggesting(format!("Did you mean one of: {}?", candidates.join(", "))));
            }
            // Not an error. The station may simply not record it, or may name
            // it in a way this code cannot anticipate — and the previous
            // version's confident "these stations do not record that" was wrong
            // about fifteen measurements. Ask the portal exactly what was
            // requested and report what comes back.
            Resolved::Unknown => {
                query = query.filter("nom_fr", requested.to_owned());
                asked_for = Some(requested.to_owned());
                unmatched = Some(known.into_iter().map(|m| m.name).collect());
            }
        }
    }

    let page = client.datastore_query(resource_id, &query).await?;
    let mut records = page.records.clone();
    let fields = page.fields;
    let mut pages_read = 1_u32;
    let mut exhausted = (records.len() as u32) < ROWS_PER_STATION;

    // The schema this module is built on, checked before the rows are trusted.
    let live: Vec<&str> = fields.iter().map(|f| f.id.as_str()).collect();
    let missing: Vec<&str> = REQUIRED_COLUMNS
        .iter()
        .filter(|c| !live.contains(c))
        .copied()
        .collect();
    if !missing.is_empty() {
        return Err(ToolFailure::new(
            ToolErrorKind::UpstreamRejected,
            format!(
                "station `{}` no longer has the climate schema: missing {}",
                station.name,
                missing.join(", ")
            ),
        )
        .suggesting(
            "Re-run `scripts/survey-portal.sh agridata`; the portal's long format may have changed.",
        ));
    }

    // Backward paging (#188). The rows come newest first and the DataStore cannot compare
    // dates, so a window that starts before the newest page is reached by reading older
    // pages by offset, one after another, until the oldest row read is before `from`, the
    // station has no more rows, or `MAX_PAGES_PER_STATION` pages have been read. Rows are
    // identified by `_id` where the portal gives one, so a row that moved across a page
    // boundary while the station kept publishing is not counted twice.
    let mut page_failure: Option<&'static str> = None;
    if let Some(from) = from.as_deref() {
        let mut seen: std::collections::HashSet<String> = records
            .iter()
            .filter_map(|r| r.get("_id").map(ToString::to_string))
            .collect();
        while !exhausted
            && pages_read < MAX_PAGES_PER_STATION
            && oldest_read(&records).is_none_or(|oldest| !starts_before(&oldest, from))
        {
            let offset = pages_read.saturating_mul(ROWS_PER_STATION);
            // A later page that does not answer ends the paging; the rows already read are
            // kept and the answer says it stopped short, with the kind of failure, rather
            // than discarding what the first page delivered.
            let older = match client
                .datastore_query(resource_id, &query.clone().offset(offset))
                .await
            {
                Ok(older) => older,
                Err(failure) => {
                    page_failure = Some(ToolFailure::from(failure).kind().as_str());
                    break;
                }
            };
            pages_read += 1;
            exhausted = (older.records.len() as u32) < ROWS_PER_STATION;
            for record in older.records {
                let fresh = record
                    .get("_id")
                    .is_none_or(|id| seen.insert(id.to_string()));
                if fresh {
                    records.push(record);
                }
            }
        }
    }
    let oldest = oldest_read(&records);
    // `Some` only when a window start was asked for: whether the rows read reach back past it.
    let window_start_reached = from
        .as_deref()
        .map(|from| exhausted || oldest.as_deref().is_some_and(|o| starts_before(o, from)));

    let Windowed {
        mut readings,
        unparseable,
        unreadable_dates,
        in_window,
    } = windowed(&records, from.as_deref(), to.as_deref(), &mut clean);

    // Oldest first: a time series reads forwards, even though the portal was
    // asked for newest first so that the row cap keeps recent data. Ties broken down to
    // the unit and value, so a station that repeats a reading sorts the same way on every
    // call and `next_offset` names the same row (review CORR-01).
    readings.sort_by(|a, b| {
        // As dates, so a `T` row and a space row of the same moment are neighbours; a row
        // whose date cannot be read sorts after the readable ones, by its text.
        date_key(&a.observed_at)
            .cmp(&date_key(&b.observed_at))
            .then_with(|| a.observed_at.cmp(&b.observed_at))
            .then_with(|| a.measurement.cmp(&b.measurement))
            .then_with(|| a.unit.cmp(&b.unit))
            .then_with(|| a.value.total_cmp(&b.value))
    });

    let matched = readings.len();
    let offset = args.offset.unwrap_or(0) as usize;
    let (truncated, next_offset) = tn_mcp_common::page(&mut readings, offset, limit)?;

    let value_states = {
        let mut unit = tn_mcp_common::value_state::ValueStateCounts::default();
        for reading in &readings {
            unit.record(reading.unit_state);
        }
        let mut by_column = tn_mcp_common::value_state::ValueStatesByColumn::default();
        by_column.insert("unit", unit);
        by_column.present()
    };

    let present: Vec<String> = readings
        .iter()
        .map(|o| o.measurement.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();

    // Cites the station's own DataStore call: these rows came from one resource, and
    // the portal's base, which `envelope` gives, names every station alike (review
    // CORR-03).
    // Portal text, so cleaned like every other copy of it (SEC-10).
    let oldest_clean = oldest.as_deref().map(|o| clean.text(o));
    let mut result = ResultEnvelope::for_portal(
        Observations {
            station: station.name.clone(),
            observations: readings,
            matched,
            next_offset,
            measurements: present,
            unparseable_values: unparseable,
            unreadable_dates,
            oldest_observation_read: oldest_clean.clone(),
            window_start_reached,
            value_states,
        },
        PortalId::Agridata.as_str(),
        crate::catalog::record_call(
            &crate::profile::PortalProfile::of(PortalId::Agridata),
            "datastore_search",
            "resource_id",
            resource_id,
        ),
        tn_cache::Clock::now_unix(&tn_cache::SystemClock),
    );
    let declared = if result.data.value_states.is_some() {
        OBSERVATION_FIELD_CLASSES_WITH_STATES
    } else {
        OBSERVATION_FIELD_CLASSES
    };
    result = with_text_caveats(result, &clean).with_field_classes(declared);

    // An empty result for a name the station does not use is the case that used
    // to be reported as a confident success. Say both halves: nothing came
    // back, and here is what this station actually records.
    if let Some(records) = unmatched
        && matched == 0
    {
        let requested = asked_for.as_deref().unwrap_or("the requested measurement");
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: if records.is_empty() {
                format!(
                    "station `{}` returned no rows for `{requested}`, and its own \
                     measurement list could not be read either",
                    station.name
                )
            } else {
                format!(
                    "station `{}` returned no rows for `{requested}`; it records {}",
                    station.name,
                    records.join(", ")
                )
            },
        });
    }
    if let Some(caveat) = truncated {
        result = result.with_caveat(caveat);
    }
    if let Some(detail) = index_cut {
        result = result.with_caveat(Caveat::PartialCoverage { detail });
    }
    if let Some(detail) = utc_mark_sentence(args) {
        result = result.with_caveat(Caveat::PartialCoverage { detail });
    }
    if unreadable_dates > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unreadable_dates} of {} rows from this station had a `Date` that is not a \
                 date in a shape this tool reads (`YYYY-MM-DD`, optionally with ` HH:MM:SS`); \
                 they cannot be placed against `from` and `to`{}",
                records.len(),
                if from.is_some() || to.is_some() {
                    " and were left out"
                } else {
                    " and come last, in the order of their text"
                }
            ),
        });
    }
    if unparseable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unparseable} of {in_window} rows of this station{} had a `valeur` that is \
                 not a number and were left out",
                if from.is_some() || to.is_some() {
                    " inside the requested window"
                } else {
                    ""
                }
            ),
        });
    }
    // A window that starts before what was read: the reason code is `window_not_reached`
    // (ADR-0006), and the oldest date read is stated so the caller can see how far back the
    // answer reaches and carry on. Not a claim of completeness.
    if window_start_reached == Some(false) {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "window_not_reached: `from` starts before the oldest observation read. The \
                 oldest observation read from this station is {}, after {pages_read} page(s) \
                 of {ROWS_PER_STATION} rows (the ceiling is {MAX_PAGES_PER_STATION} pages), \
                 so rows between `from` and that date exist at the portal and are not in \
                 this answer{}. Narrow with `measurement`, which is filtered at the portal \
                 and reaches further back per page",
                oldest_clean.as_deref().unwrap_or("unknown"),
                page_failure.map_or_else(String::new, |kind| format!(
                    " (the read of the next page failed: {kind})"
                ))
            ),
        });
    } else if (records.len() as u32) >= ROWS_PER_STATION && window_start_reached.is_none() {
        // # Half of the old advice could not work
        //
        // This said *"narrow with `measurement` or `from`/`to` to reach older
        // observations"*. `measurement` is sent to the portal as a DataStore filter, so it
        // does reach older rows. `from` and `to` were applied by `within()` to the rows
        // that had already arrived, so narrowing by year only filtered the same recent
        // window. They cannot be pushed down: CKAN's `datastore_search` filters are
        // exact-match only and a date range needs `datastore_search_sql`, which this family
        // declines to open. Since #188 a `from` makes the call page backwards by offset
        // instead, up to `MAX_PAGES_PER_STATION`, and says how far it got. Only a call with
        // no `from` is still one page.
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "only the most recent {ROWS_PER_STATION} rows were read from this station, \
                 newest first. Pass `from` to read older pages (up to {MAX_PAGES_PER_STATION} \
                 pages of {ROWS_PER_STATION} rows in one call; the result then states the \
                 oldest date read), or `measurement`, which narrows the read at the portal. \
                 `to` filters the rows already read and cannot reach older observations"
            ),
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_bound_is_a_date_or_a_timestamp_and_nothing_else() {
        for (given, read) in [
            ("2019", "2019"),
            ("2019-06", "2019-06"),
            ("2019-01-01", "2019-01-01"),
            ("2019-01-01 13:05:00", "2019-01-01 13:05:00"),
            ("2019-01-01T13:05:00", "2019-01-01 13:05:00"),
            ("2019-01-01T13:05:00Z", "2019-01-01 13:05:00"),
        ] {
            assert_eq!(as_bound(given).as_deref(), Some(read), "{given}");
        }
        // Each of these compared as text would have filtered wrongly without a word.
        for bad in [
            "2019/01/01",
            "01-01-2019",
            "2019-1-1",
            "19",
            "2019-01-01 13:05",
        ] {
            assert!(as_bound(bad).is_none(), "{bad}");
        }
    }

    /// A bound of the right shape but not a real date is refused, not silently dropped: the
    /// window is compared as dates now, and a bound that cannot be read would filter nothing
    /// and say nothing (#314 review).
    #[test]
    fn a_bound_that_is_not_a_real_date_is_refused() {
        for bad in [
            "2019-13",
            "2019-02-30",
            "2019-00-10",
            "2019-06-31",
            "2019-01-01 25:00:00",
            "2019-01-01 12:60:00",
        ] {
            assert!(as_bound(bad).is_none(), "{bad}");
        }
        assert!(as_bound("2020-02-29").is_some());
    }

    /// The window is checked trimmed, filtered on what was checked, and in order.
    #[test]
    fn the_window_is_trimmed_checked_and_in_order() {
        let args = |from: Option<&str>, to: Option<&str>| ObservationArgs {
            offset: None,
            station: "s".into(),
            measurement: None,
            from: from.map(str::to_owned),
            to: to.map(str::to_owned),
            limit: None,
        };
        // A padded bound is the date inside it, and a blank one is no bound.
        assert_eq!(
            bounds(&args(Some(" 2019-01-01 "), Some("  "))).expect("accepted"),
            (Some("2019-01-01".to_owned()), None)
        );
        // `T` and `Z` are read as the portal writes its timestamps.
        assert_eq!(
            bounds(&args(Some("2019-01-01T08:00:00Z"), None))
                .expect("accepted")
                .0
                .as_deref(),
            Some("2019-01-01 08:00:00")
        );
        // A reversed window is refused rather than answered with nothing.
        let reversed = bounds(&args(Some("2020-01-01"), Some("2019-12-31"))).expect_err("refused");
        assert!(reversed.to_string().contains("is after"), "{reversed}");
        // A start inside a short end is not reversed: `to: 2019` covers all of 2019.
        assert!(bounds(&args(Some("2019-06-01"), Some("2019"))).is_ok());
        assert!(bounds(&args(Some("2019-06-01 08:00:00"), Some("2019-06-01"))).is_ok());
        // A malformed bound names itself.
        let malformed = bounds(&args(None, Some("2019/12/31"))).expect_err("refused");
        assert!(malformed.to_string().contains("`to`"), "{malformed}");
    }

    #[test]
    fn a_short_to_covers_the_whole_of_its_year_month_or_day() {
        assert!(within("2019-12-31 23:00:00", None, Some("2019")));
        assert!(!within("2020-01-01 00:00:00", None, Some("2019")));
        assert!(within("2019-06-30 23:00:00", None, Some("2019-06")));
        assert!(!within("2019-07-01 00:00:00", None, Some("2019-06")));
        assert!(within("2019-06-01 08:00:00", Some("2019-06"), None));
        assert!(!within("2019-05-31 23:00:00", Some("2019-06"), None));
    }

    #[test]
    fn get_climate_observations_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<ObservationArgs>("limit")
            .expect("`limit` is an argument of `ObservationArgs`");
        assert!(
            OBSERVATIONS.is_stated_by(&stated),
            "get_climate_observations says `{stated}`, but returns {} unasked and {} at most",
            OBSERVATIONS.default_size(),
            OBSERVATIONS.max_size()
        );
    }

    /// [`super::observation_from_row`] with a throwaway sanitiser.
    ///
    /// Shadows the real one for the tests about parsing rather than cleaning.
    /// The sanitisation tests call the real function and then interrogate the
    /// sanitiser they passed in.
    /// `offset` reaches get_climate_observations' paging, pages do not overlap, and an
    /// offset past the last reading is refused (review TEST-13).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn climate_observations_page_through_once_each() {
        let search = serde_json::json!({
            "success": true,
            "result": { "count": 1, "results": [{
                "name": "station-climatique-tunis-carthage",
                "title": "Station climatique Tunis Carthage",
                "resources": [{
                    "id": "00000000-0000-4000-8000-000000000001",
                    "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                }],
            }]},
        });
        let records: Vec<serde_json::Value> = (0..9_u32)
            .rev()
            .map(|day| {
                serde_json::json!({
                    "_id": day + 1,
                    "Date": format!("2026-08-0{} 12:00:00", day + 1),
                    "nom_fr": "Température",
                    "unite": "°C",
                    "valeur": format!("{}", 20 + day),
                })
            })
            .collect();
        let rows = serde_json::json!({
            "success": true,
            "result": {
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "Date", "type": "text" },
                    { "id": "nom_fr", "type": "text" },
                    { "id": "unite", "type": "text" },
                    { "id": "valeur", "type": "text" },
                ],
                "records": records,
                "total": 9,
            },
        });
        let base = crate::server::tests::routing_portal(vec![
            ("package_search", search.to_string()),
            ("datastore_search", rows.to_string()),
        ])
        .await;
        let client = Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ));
        let call = |offset: Option<u32>| ObservationArgs {
            station: "Tunis".to_owned(),
            measurement: None,
            from: None,
            to: None,
            limit: Some(4),
            offset,
        };
        let mut seen = Vec::new();
        let mut offset = None;
        let mut calls = 0;
        loop {
            let found = observations(&client, &call(offset)).await.expect("a page");
            calls += 1;
            seen.extend(
                found
                    .data
                    .observations
                    .iter()
                    .map(|o| o.observed_at.clone()),
            );
            match found.data.next_offset {
                Some(next) => offset = Some(next),
                None => break,
            }
            assert!(calls < 10, "next_offset never ran out");
        }
        assert_eq!(calls, 3, "nine readings at four a page");
        let mut sorted = seen.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(seen, sorted, "pages overlap or run backwards");
        assert_eq!(seen.len(), 9);

        let past = observations(&client, &call(Some(9)))
            .await
            .expect_err("past the end");
        assert_eq!(past.kind(), ToolErrorKind::InvalidArguments);
    }

    /// An inclusive `to` includes the last moment of its period for every shape the bound
    /// check accepts, and for every separator the portal's own dates might use (#314).
    #[test]
    fn an_inclusive_to_includes_the_last_moment_of_every_bound_shape() {
        let last = |to: &str, observed: &str| within(observed, None, Some(to));
        for (to, inside, outside) in [
            ("2019", "2019-12-31 23:59:59", "2020-01-01 00:00:00"),
            ("2019-02", "2019-02-28 23:59:59", "2019-03-01 00:00:00"),
            ("2020-02", "2020-02-29 23:59:59", "2020-03-01 00:00:00"),
            ("2019-06-30", "2019-06-30 23:59:59", "2019-07-01 00:00:00"),
            (
                "2019-06-30 08:00:00",
                "2019-06-30 08:00:00",
                "2019-06-30 08:00:01",
            ),
        ] {
            assert!(last(to, inside), "{to} should include {inside}");
            assert!(!last(to, outside), "{to} should exclude {outside}");
            // The same moments written with `T`, which as text sorts after the space.
            let inside_t = inside.replacen(' ', "T", 1);
            let outside_t = outside.replacen(' ', "T", 1);
            assert!(last(to, &inside_t), "{to} should include {inside_t}");
            assert!(!last(to, &outside_t), "{to} should exclude {outside_t}");
        }
        // A bound written with `T` (the form `as_bound` reads as the space form) works too.
        assert!(within(
            "2019-06-30 23:00:00",
            None,
            Some("2019-06-30T23:00:00")
        ));
        // A row whose date is not a date is outside any window, and counts as none-given.
        assert!(!within("30/06/2019", None, Some("2019")));
        assert!(!within("30/06/2019", Some("2019"), None));
        assert!(within("30/06/2019", None, None));
    }

    /// A row with an unexpected date shape is counted in the output and in a caveat, and is
    /// left out of a windowed answer (#314).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_row_with_an_unexpected_date_shape_is_counted() {
        let search = serde_json::json!({
            "success": true,
            "result": { "count": 1, "results": [{
                "name": "station-climatique-tunis-carthage",
                "title": "Station climatique Tunis Carthage",
                "resources": [{
                    "id": "00000000-0000-4000-8000-000000000001",
                    "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                }],
            }]},
        });
        let dates = [
            "2026-08-03 00:00:00",
            "2026-08-02T23:00:00",
            "2026-08-02 12:00:00",
            "02/08/2026 10:00",
        ];
        let records: Vec<serde_json::Value> = dates
            .iter()
            .enumerate()
            .map(|(i, date)| {
                serde_json::json!({
                    "_id": i + 1,
                    "Date": date,
                    "nom_fr": "Température",
                    "unite": "°C",
                    "valeur": "21,5",
                })
            })
            .collect();
        let rows = serde_json::json!({
            "success": true,
            "result": {
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "Date", "type": "text" },
                    { "id": "nom_fr", "type": "text" },
                    { "id": "unite", "type": "text" },
                    { "id": "valeur", "type": "text" },
                ],
                "records": records,
                "total": 4,
            },
        });
        let base = crate::server::tests::routing_portal(vec![
            ("package_search", search.to_string()),
            ("datastore_search", rows.to_string()),
        ])
        .await;
        let client = Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ));
        let call = |to: Option<&str>| ObservationArgs {
            station: "Tunis".to_owned(),
            measurement: None,
            from: None,
            to: to.map(str::to_owned),
            limit: None,
            offset: None,
        };

        let windowed = observations(&client, &call(Some("2026-08-02")))
            .await
            .expect("an answer");
        assert_eq!(windowed.data.unreadable_dates, 1);
        assert_eq!(
            windowed
                .data
                .observations
                .iter()
                .map(|o| o.observed_at.as_str())
                .collect::<Vec<_>>(),
            ["2026-08-02 12:00:00", "2026-08-02T23:00:00"],
            "the last day is whole, and the odd row is out"
        );
        assert!(
            format!("{:?}", windowed.caveats).contains("not a date in a shape"),
            "{:?}",
            windowed.caveats
        );

        let open = observations(&client, &call(None)).await.expect("an answer");
        assert_eq!(open.data.unreadable_dates, 1);
        assert_eq!(open.data.observations.len(), 4);
        assert_eq!(
            open.data
                .observations
                .last()
                .map(|o| o.observed_at.as_str()),
            Some("02/08/2026 10:00"),
            "unreadable dates come last"
        );
    }

    /// One station, served with the given rows and a station search that reports `count`
    /// datasets in total.
    async fn one_station(count: u64, rows: &[(&str, &str)]) -> Arc<CkanClient> {
        let search = serde_json::json!({
            "success": true,
            "result": { "count": count, "results": [{
                "name": "station-climatique-tunis-carthage",
                "title": "Station climatique Tunis Carthage",
                "resources": [{
                    "id": "00000000-0000-4000-8000-000000000001",
                    "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                }],
            }]},
        });
        let records: Vec<serde_json::Value> = rows
            .iter()
            .enumerate()
            .map(|(i, (date, value))| {
                serde_json::json!({
                    "_id": i + 1, "Date": date, "nom_fr": "Température",
                    "unite": "°C", "valeur": value,
                })
            })
            .collect();
        let rows = serde_json::json!({
            "success": true,
            "result": {
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "Date", "type": "text" },
                    { "id": "nom_fr", "type": "text" },
                    { "id": "unite", "type": "text" },
                    { "id": "valeur", "type": "text" },
                ],
                "records": records,
                "total": records.len(),
            },
        });
        let base = crate::server::tests::routing_portal(vec![
            ("package_search", search.to_string()),
            ("datastore_search", rows.to_string()),
        ])
        .await;
        Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ))
    }

    fn window(from: Option<&str>, to: Option<&str>) -> ObservationArgs {
        ObservationArgs {
            station: "Tunis".to_owned(),
            measurement: None,
            from: from.map(str::to_owned),
            to: to.map(str::to_owned),
            limit: None,
            offset: None,
        }
    }

    fn caveat_text<T>(result: &ResultEnvelope<T>) -> String {
        format!("{:?}", result.caveats)
    }

    /// #283 (CR U03-F07): a bad reading outside `from`/`to` is not counted and not
    /// announced; one inside is, against the rows of the window.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_unparseable_reading_is_counted_only_inside_the_window() {
        let client = one_station(
            1,
            &[
                ("2026-08-03 12:00:00", "N/A"),
                ("2026-08-02 12:00:00", "21,5"),
                ("2026-08-02 11:00:00", "22"),
                ("2026-08-02 10:00:00", "-"),
            ],
        )
        .await;

        // The only bad rows are on 3 and 2 August at 10:00; the window is the 3rd alone.
        let outside = observations(
            &client,
            &window(Some("2026-08-02 11:00:00"), Some("2026-08-02 12:30:00")),
        )
        .await
        .expect("an answer");
        assert_eq!(outside.data.unparseable_values, 0, "{:?}", outside.caveats);
        assert!(
            !caveat_text(&outside).contains("left out"),
            "{:?}",
            outside.caveats
        );

        let inside = observations(&client, &window(Some("2026-08-02"), Some("2026-08-02")))
            .await
            .expect("an answer");
        assert_eq!(inside.data.unparseable_values, 1);
        assert!(
            caveat_text(&inside).contains("1 of 3 rows"),
            "denominator is the rows of the window: {:?}",
            inside.caveats
        );

        // No window: every row read is in it.
        let open = observations(&client, &window(None, None))
            .await
            .expect("an answer");
        assert_eq!(open.data.unparseable_values, 2);
        assert!(
            caveat_text(&open).contains("2 of 4 rows"),
            "{:?}",
            open.caveats
        );
    }

    /// #283 (CR U03-F06): a station search that reports more datasets than it returned
    /// says so, so a missing station is not read as an absent one.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_station_search_cut_at_its_read_limit_says_so() {
        let cut = one_station(140, &[("2026-08-02 12:00:00", "21")]).await;
        let result = observations(&cut, &window(None, None))
            .await
            .expect("an answer");
        let text = caveat_text(&result);
        assert!(text.contains("140") && text.contains("100"), "{text}");

        let whole = one_station(1, &[("2026-08-02 12:00:00", "21")]).await;
        let result = observations(&whole, &window(None, None))
            .await
            .expect("an answer");
        assert!(
            !caveat_text(&result).contains("station search"),
            "{:?}",
            result.caveats
        );

        // A station that is not in the part that was read is named as possibly unread.
        let mut args = window(None, None);
        args.station = "Kairouan".to_owned();
        let failure = observations(&cut, &args)
            .await
            .expect_err("not in the part read");
        assert!(failure.to_string().contains("140"), "{failure}");
    }

    /// #283 (CR U03-F05): a bound written with a trailing `Z` is compared as the portal's own
    /// clock, not converted, and the answer says so. The zone of the portal's `Date` values is
    /// not established by any recorded fixture or document.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_bound_marked_utc_is_compared_as_written_and_the_answer_says_so() {
        let client = one_station(
            1,
            &[("2026-08-02 13:00:00", "21"), ("2026-08-02 12:00:00", "20")],
        )
        .await;
        let marked = observations(&client, &window(Some("2026-08-02T13:00:00Z"), None))
            .await
            .expect("an answer");
        // Compared as written: 13:00 on the portal's clock, not 12:00 or 14:00.
        assert_eq!(
            marked
                .data
                .observations
                .iter()
                .map(|o| o.observed_at.as_str())
                .collect::<Vec<_>>(),
            ["2026-08-02 13:00:00"]
        );
        let text = caveat_text(&marked);
        assert!(
            text.contains("not converted") && text.contains("UTC"),
            "{text}"
        );

        let plain = observations(&client, &window(Some("2026-08-02 13:00:00"), None))
            .await
            .expect("an answer");
        assert!(
            !caveat_text(&plain).contains("not converted"),
            "{:?}",
            plain.caveats
        );
    }

    #[test]
    fn the_bound_documentation_states_the_time_zone_convention() {
        let from = tn_mcp_common::documented::<ObservationArgs>("from").expect("documented");
        assert!(
            from.contains("portal's own") && from.contains("Z"),
            "the `from` description does not state the zone convention: {from}"
        );
    }

    fn observation_from_row(
        row: &serde_json::Map<String, serde_json::Value>,
    ) -> Option<Observation> {
        super::observation_from_row(row, &mut Sanitiser::default())
    }

    /// [`super::measurements_from_pairs`] with a throwaway sanitiser.
    fn measurements_from_pairs(
        rows: &[serde_json::Map<String, serde_json::Value>],
    ) -> Vec<Measurement> {
        super::measurements_from_pairs(rows, &mut Sanitiser::default())
    }

    fn row(pairs: &[(&str, &str)]) -> serde_json::Map<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), serde_json::Value::from(*v)))
            .collect()
    }

    /// A real row, copied from the survey fixture.
    fn real_row() -> serde_json::Map<String, serde_json::Value> {
        row(&[
            ("Date", "2026-08-02 00:00:00"),
            ("nom_ar", "درجة الحرارة"),
            ("nom_fr", "HC Air temperature"),
            ("unite", "°C"),
            ("valeur", "19.3"),
        ])
    }

    #[test]
    fn a_real_row_becomes_a_typed_observation() {
        let observation = observation_from_row(&real_row()).expect("a reading");
        assert_eq!(observation.measurement, "HC Air temperature");
        assert_eq!(observation.unit.as_deref(), Some("°C"));
        assert!((observation.value - 19.3).abs() < f64::EPSILON);
        assert_eq!(observation.observed_at, "2026-08-02 00:00:00");
    }

    /// #358: the state of the unit cell is read from the cell, and a reading with a unit has
    /// none. The rows are built here; no recorded climate row has a blank unit.
    #[test]
    fn a_blank_or_marked_unit_cell_is_in_a_state_and_a_unit_is_not() {
        use tn_mcp_common::value_state::ValueState;
        for (cell, state) in [
            (serde_json::Value::Null, Some(ValueState::Missing)),
            (serde_json::Value::from(""), Some(ValueState::Empty)),
            (serde_json::Value::from("n/a"), Some(ValueState::Unknown)),
            (serde_json::Value::from("°C"), None),
        ] {
            let mut r = real_row();
            r.insert("unite".to_owned(), cell.clone());
            let o = observation_from_row(&r).expect("a reading");
            assert_eq!(o.unit_state, state, "{cell}");
        }
        let json = serde_json::to_string(&observation_from_row(&real_row())).unwrap_or_default();
        assert!(!json.contains("state"), "a per-cell tag: {json}");
    }

    /// #233: the reading is parsed with the shared grammar and the text stays beside it.
    /// Forms from the audit's probe and the recorded French-locale exports; the readings
    /// themselves are synthetic.
    #[test]
    fn a_reading_keeps_its_text_and_reads_the_shared_number_grammar() {
        for (text, expected) in [
            ("19.3", Some(19.3)),
            ("47,5", Some(47.5)),
            ("4 069 681", Some(4_069_681.0)),
            ("4\u{a0}069\u{a0}681", Some(4_069_681.0)),
            // Ambiguous between 1234 and 1.234: no reading, never a guess.
            ("1,234", None),
        ] {
            let mut r = real_row();
            r.insert("valeur".to_owned(), serde_json::Value::from(text));
            match (observation_from_row(&r), expected) {
                (Some(o), Some(v)) => {
                    assert!((o.value - v).abs() < 1e-9, "{text}");
                    assert_eq!(o.raw_value, text.trim(), "{text}");
                }
                (None, None) => {}
                (got, want) => panic!("{text}: {got:?} vs {want:?}"),
            }
        }
    }

    #[test]
    fn a_value_that_is_not_a_number_is_rejected_rather_than_coerced() {
        // The guard this module exists to have: `valeur` is text upstream, so
        // anything can arrive in it. Returning 0.0 for "N/A" would be a
        // measurement the station never took.
        for bad in ["N/A", "", "  ", "null", "-", "1.2.3"] {
            let mut r = real_row();
            r.insert("valeur".to_owned(), serde_json::Value::from(bad));
            assert!(
                observation_from_row(&r).is_none(),
                "`{bad}` was accepted as a reading"
            );
        }
    }

    #[test]
    fn a_non_finite_value_never_reaches_the_caller() {
        // These parse successfully as f64 and then do not survive JSON, which
        // would fail at serialisation rather than here.
        for bad in ["NaN", "inf", "-inf", "infinity"] {
            let mut r = real_row();
            r.insert("valeur".to_owned(), serde_json::Value::from(bad));
            assert!(observation_from_row(&r).is_none(), "`{bad}` was accepted");
        }
    }

    #[test]
    fn a_comma_decimal_is_read_as_a_number() {
        let mut r = real_row();
        r.insert("valeur".to_owned(), serde_json::Value::from("19,3"));
        let observation = observation_from_row(&r).expect("a reading");
        assert!((observation.value - 19.3).abs() < f64::EPSILON);
    }

    #[test]
    fn a_row_missing_a_required_field_is_not_half_reported() {
        for drop in ["Date", "nom_fr", "valeur"] {
            let mut r = real_row();
            r.remove(drop);
            assert!(
                observation_from_row(&r).is_none(),
                "a row without `{drop}` produced an observation"
            );
        }
    }

    #[test]
    fn a_missing_unit_is_absent_rather_than_a_placeholder() {
        let mut r = real_row();
        r.remove("unite");
        let observation = observation_from_row(&r).expect("still a reading");
        assert_eq!(
            observation.unit, None,
            "an absent unit is absent, not a placeholder that reads as a unit"
        );
        let json = serde_json::to_value(&observation).expect("serialises");
        assert_eq!(json.get("unit"), Some(&serde_json::Value::Null));
        assert!(!json.to_string().contains("unknown"));
    }

    #[test]
    fn a_bidi_override_in_a_measurement_name_is_removed_and_recorded() {
        // `nom_fr` and `unite` are free text an agronomy service typed, and
        // they reach the caller both as fields and inside caveat sentences.
        let mut clean = Sanitiser::default();
        let mut r = real_row();
        r.insert("nom_fr".to_owned(), "HC Air\u{202e}erutarepmet".into());
        let observation = super::observation_from_row(&r, &mut clean).expect("still a reading");

        assert_eq!(observation.measurement, "HC Airerutarepmet");
        assert!(clean.changed());
    }

    #[test]
    fn an_over_long_measurement_name_is_capped_at_the_budget() {
        let budget = Budget::default();
        let cap = budget.max_text_chars;
        let mut clean = Sanitiser::new(budget);

        let mut r = real_row();
        r.insert("nom_fr".to_owned(), "ح".repeat(cap * 2).into());
        let observation = super::observation_from_row(&r, &mut clean).expect("still a reading");

        assert_eq!(observation.measurement.chars().count(), cap);
        assert!(clean.changed());
    }

    #[test]
    fn a_real_row_needs_no_cleaning() {
        // The other half: `°C` and `درجة الحرارة` are legitimate and a filter
        // that mangles them would be worse than no filter, because it would be
        // silent.
        let mut clean = Sanitiser::default();
        super::observation_from_row(&real_row(), &mut clean).expect("a reading");
        assert!(!clean.changed());
    }

    #[test]
    fn a_bare_date_in_to_covers_the_whole_day() {
        // The bug this prevents: `to: 2026-08-02` excluding every reading that
        // day except midnight, and looking like the station stopped reporting.
        assert!(within("2026-08-02 23:00:00", None, Some("2026-08-02")));
        assert!(within("2026-08-02 00:00:00", None, Some("2026-08-02")));
        assert!(!within("2026-08-03 00:00:00", None, Some("2026-08-02")));
    }

    #[test]
    fn a_range_excludes_both_ends_correctly() {
        let inside = "2026-08-02 12:00:00";
        assert!(within(inside, Some("2026-08-01"), Some("2026-08-03")));
        assert!(!within(inside, Some("2026-08-03"), None));
        assert!(!within(inside, None, Some("2026-08-01")));
        assert!(within(inside, None, None));
    }

    #[test]
    fn measurement_matching_ignores_case_and_accents() {
        assert_eq!(fold("HC Air temperature"), "hc air temperature");
        assert_eq!(fold("Précipitation"), "precipitation");
        // What a caller actually types, against what the firmware emits.
        assert!(fold("HC Air temperature").contains(&fold("TEMPERATURE")));
    }

    /// Pairs as `datastore_search` returns them for `fields=nom_fr,unite`.
    fn pairs(rows: &[(&str, &str)]) -> Vec<serde_json::Map<String, serde_json::Value>> {
        rows.iter()
            .map(|(name, unit)| row(&[("nom_fr", name), ("unite", unit)]))
            .collect()
    }

    fn known(names: &[&str]) -> Vec<Measurement> {
        names
            .iter()
            .map(|n| Measurement {
                name: (*n).to_owned(),
                units: vec!["°C".to_owned()],
                unit_not_stated: false,
            })
            .collect()
    }

    #[test]
    fn a_vocabulary_is_one_entry_per_name_with_its_units_gathered() {
        let found = measurements_from_pairs(&pairs(&[
            ("Température", "°C"),
            ("Température", "°c"),
            ("Precipitation", "mm"),
        ]));
        assert_eq!(
            found,
            vec![
                Measurement {
                    name: "Precipitation".to_owned(),
                    units: vec!["mm".to_owned()],
                    unit_not_stated: false,
                },
                // Both units kept, so the portal contradicting itself is
                // visible rather than resolved by whichever row came first.
                Measurement {
                    name: "Température".to_owned(),
                    units: vec!["°C".to_owned(), "°c".to_owned()],
                    unit_not_stated: false,
                },
            ]
        );
    }

    #[test]
    fn a_missing_unit_in_the_vocabulary_is_flagged_and_not_listed() {
        assert_eq!(
            measurements_from_pairs(&pairs(&[("Battery", "")])),
            vec![Measurement {
                name: "Battery".to_owned(),
                units: Vec::new(),
                unit_not_stated: true,
            }]
        );
    }

    #[test]
    fn an_exact_match_beats_a_substring_of_a_longer_name() {
        // The defect this whole rewrite exists for. Eight stations record
        // `Température`, five record `HC Air temperature`, and no station
        // records both — so folding one onto the other returned a successful,
        // empty result for a station whose entire output is temperature.
        let station = known(&["Température", "HC Air temperature"]);
        assert_eq!(
            resolve_measurement("température", &station),
            Resolved::One("Température".to_owned())
        );
        assert_eq!(
            resolve_measurement("Température", &station),
            Resolved::One("Température".to_owned())
        );
    }

    #[test]
    fn an_unaccented_spelling_still_reaches_the_accented_name() {
        // `temperature` folds to exactly `Température`, so it is an exact match
        // and rule 1 settles it even though it is also a substring of
        // `HC Air temperature`. That is the point of ordering the rules.
        let station = known(&["Température", "HC Air temperature"]);
        assert_eq!(
            resolve_measurement("temperature", &station),
            Resolved::One("Température".to_owned())
        );
    }

    #[test]
    fn a_substring_matching_two_measurements_is_a_question_not_a_choice() {
        // A fragment that is nobody's whole name: it matches both and there is
        // no principled way to pick, so the caller is asked.
        let station = known(&["Température", "HC Air temperature"]);
        let Resolved::Ambiguous(candidates) = resolve_measurement("temp", &station) else {
            panic!("`temp` matches both names and must not resolve to one");
        };
        assert_eq!(candidates.len(), 2);

        // Same shape across the two firmware families' other collisions.
        let humidity = known(&["Humidité relative", "HC Relative humidity"]);
        assert!(matches!(
            resolve_measurement("humid", &humidity),
            Resolved::Ambiguous(_)
        ));
    }

    #[test]
    fn a_unique_substring_still_resolves() {
        let station = known(&["HC Air temperature", "Precipitation"]);
        assert_eq!(
            resolve_measurement("temperature", &station),
            Resolved::One("HC Air temperature".to_owned())
        );
    }

    #[test]
    fn a_name_the_station_does_not_use_is_unknown_rather_than_rejected() {
        // The old code answered this with "`Air pressure` is not a measurement
        // these stations record" — false for fifteen real measurements. Not
        // matching is a fact about this station's rows and nothing more.
        let station = known(&["Température"]);
        assert_eq!(
            resolve_measurement("Air pressure", &station),
            Resolved::Unknown
        );
        assert_eq!(
            resolve_measurement("Precipitation", &station),
            Resolved::Unknown
        );
    }

    #[test]
    fn every_measurement_the_survey_recorded_resolves_to_itself() {
        // Driven from measured names rather than from a constant this module
        // also owns. Each must resolve exactly, including the two families'
        // near-collisions and the apostrophe.
        const MEASURED: [&str; 27] = [
            "Air pressure",
            "Battery",
            "Contenu volumétrique d'eau",
            "DeltaT",
            "Dew Point",
            "Direction du vent",
            "HC Air temperature",
            "HC Relative humidity",
            "Humidité relative",
            "KZ Solar radiation",
            "L'humidité du sol",
            "Mouillage foliaire inférieure",
            "Mouillage foliaire supérieure",
            "Point de Rosée",
            "Precipitation",
            "Pression atmosphérique",
            "Rayonnement solaire",
            "Solar Panel",
            "Solar radiation",
            "Température",
            "U-sonic wind dir",
            "U-sonic wind speed",
            "VPD",
            "Vitesse du vent",
            "Wind gust",
            "Évapotranspiration Horaire",
            "Évapotranspiration journalière",
        ];
        let corpus = known(&MEASURED);
        for name in MEASURED {
            assert_eq!(
                resolve_measurement(name, &corpus),
                Resolved::One(name.to_owned()),
                "`{name}` did not resolve to itself against the whole corpus"
            );
        }
    }
}
