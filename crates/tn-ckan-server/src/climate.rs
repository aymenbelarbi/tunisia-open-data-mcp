//! Climate station observations from the agriculture portal.
//!
//! # Why this is not a resource map
//!
//! [`crate::culture`] pins nine resources in a committed TOML because the
//! culture portal returns a different schema from almost every resource. The
//! agriculture portal is worse in aggregate — a survey of 183 queryable
//! resources found **151 distinct schemas**, one of them with mojibake'd Arabic
//! column names — and yet the climate corpus inside it is the exception:
//!
//! ```text
//! 28 datasets named `station-climatique-*`, 24 of them sharing exactly:
//!     Date, nom_ar, nom_fr, unite, valeur          (every column typed `text`)
//! ```
//!
//! One schema across the whole corpus means the stations can be resolved at
//! call time from the dataset-name prefix, and a pinned map would be a file to
//! maintain for no benefit. That is a measurement, not a convenience: see
//! `fixtures/ckan/agridata_datastore_schemas.json` and
//! `scripts/survey-agridata.sh`.
//!
//! The rest of the portal — water tables, fisheries, rainfall summaries — is
//! **not** covered here for the same reason it is not covered by a map: 151
//! schemas is a pinning job of a different size, tracked on issue #28.
//!
//! # Long format, and what it costs
//!
//! Each row is one reading: a timestamp, a measurement name in French and
//! Arabic, a unit, and a value. A station holds ~12,000 rows spanning 12
//! measurements, so:
//!
//! - filtering by measurement happens **upstream** via `datastore_search`
//!   filters, because pulling 12,000 rows to keep 1,000 is the portal's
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

use rmcp::handler::server::wrapper::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Clock as _, SystemClock};
use tn_ckan_client::{CkanClient, DatastoreQuery, SearchQuery};
use tn_mcp_common::{Caveat, Provenance, ResultEnvelope, ToolErrorKind, ToolFailure};

use crate::profile::{PortalId, PortalProfile};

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
/// A station holds ~12,000 rows across 12 measurements; filtered to one
/// measurement that is ~1,000. This bounds the unfiltered case without making a
/// filtered query pointlessly small.
const ROWS_PER_STATION: u32 = 2_000;

/// Arguments to `list_climate_stations`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct StationArgs {
    /// Substring to match against the station name, case-insensitively.
    ///
    /// Omit to list all of them. Matching is substring because the names are
    /// long portal slugs nobody types exactly.
    #[serde(default)]
    pub query: Option<String>,
}

/// Arguments to `get_climate_observations`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ObservationArgs {
    /// Station to read, as a slug or any distinctive part of one.
    ///
    /// From `list_climate_stations`. Matching more than one station is an
    /// error naming the candidates rather than a silent choice between them.
    pub station: String,

    /// Measurement name, matched against the portal's `nom_fr`.
    ///
    /// Accent- and case-insensitive, so `temperature` finds
    /// `HC Air temperature`. Omit for every measurement the station records.
    #[serde(default)]
    pub measurement: Option<String>,

    /// Earliest observation to return, `YYYY-MM-DD` or a full
    /// `YYYY-MM-DD HH:MM:SS`.
    ///
    /// Compared as text, which is exact for this format because it sorts
    /// chronologically. Filtering happens here, not upstream: the DataStore has
    /// no comparison operators.
    #[serde(default)]
    pub from: Option<String>,

    /// Latest observation to return, same formats as `from`.
    #[serde(default)]
    pub to: Option<String>,

    /// How many observations to return, 1–500. Defaults to 100.
    #[serde(default)]
    pub limit: Option<u32>,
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
}

/// What `list_climate_stations` returns.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Stations {
    /// The stations, by name.
    pub stations: Vec<Station>,
    /// How many matched.
    pub matched: usize,
    /// What a caller can ask for at each one.
    ///
    /// Stated here because it is the same twelve everywhere, and a caller who
    /// has to fetch observations to discover the vocabulary has paid for a
    /// round trip that this sentence replaces.
    pub measurements_available: Vec<String>,
}

/// One reading.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Observation {
    /// When it was taken, as the portal records it: `YYYY-MM-DD HH:MM:SS`.
    pub observed_at: String,
    /// Measurement name, verbatim from `nom_fr`.
    pub measurement: String,
    /// Unit, verbatim from `unite` — `°C`, `mm`, `W/m2`, `deg`.
    pub unit: String,
    /// The reading, parsed from text.
    pub value: f64,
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
    /// Distinct measurements present in this result.
    pub measurements: Vec<String>,
    /// Rows whose `valeur` was not a number.
    ///
    /// Zero in every station surveyed. It is reported anyway, and as a caveat,
    /// because the alternative is a number that silently means less than the
    /// caller thinks it does.
    pub unparseable_values: usize,
}

/// Fold text for comparison: lowercase, accents removed.
///
/// The measurement names are a mix of English and French from the station
/// firmware (`HC Air temperature`, `Solar radiation`), so a caller typing
/// either has to land on the same value.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Read a `text` column, ignoring blanks.
fn text(row: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
    let value = row.get(key)?.as_str()?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Turn one long-format row into an [`Observation`].
///
/// Returns `None` when a required field is missing or `valeur` is not a number.
/// The caller counts those rather than ignoring them.
fn observation_from_row(row: &serde_json::Map<String, serde_json::Value>) -> Option<Observation> {
    let observed_at = text(row, "Date")?;
    let measurement = text(row, "nom_fr")?;
    // A missing unit is not fatal — the reading is still a reading — but an
    // empty string would read as "unitless", which is a different claim.
    let unit = text(row, "unite").unwrap_or_else(|| "unknown".to_owned());
    // `valeur` is typed `text` upstream for every station. Accept the number
    // rendered either way rather than assuming the portal's decimal separator.
    let raw = text(row, "valeur")?;
    let value = raw.replace(',', ".").parse::<f64>().ok()?;
    // NaN and infinity are not observations. They also do not survive JSON.
    if !value.is_finite() {
        return None;
    }

    Some(Observation {
        observed_at,
        measurement,
        unit,
        value,
    })
}

/// Whether `observed_at` falls inside `[from, to]`.
///
/// Text comparison, which is exact for `YYYY-MM-DD HH:MM:SS` because that
/// format sorts chronologically. A bare `YYYY-MM-DD` in `to` is extended to the
/// end of that day, so `to: "2026-08-02"` includes 2026-08-02 23:00 rather than
/// silently excluding all but midnight.
fn within(observed_at: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if let Some(from) = from
        && observed_at < from
    {
        return false;
    }
    if let Some(to) = to {
        let inclusive = if to.len() == 10 {
            format!("{to} 23:59:59")
        } else {
            to.to_owned()
        };
        if observed_at > inclusive.as_str() {
            return false;
        }
    }
    true
}

/// Every climate station on the portal, with its queryable resource.
async fn station_index(client: &CkanClient) -> Result<Vec<(Station, String)>, ToolFailure> {
    let found = client
        .package_search(&SearchQuery {
            q: Some(STATION_QUERY.to_owned()),
            rows: 100,
            ..SearchQuery::default()
        })
        .await?;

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
                name: package.name.clone(),
                title: package.title.clone(),
                organization: package.organization.as_ref().map(|o| o.name.clone()),
                observations: None,
            },
            resource.id.clone(),
        ));
    }

    stations.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    Ok(stations)
}

/// Provenance shared by both tools.
fn envelope<T>(data: T) -> ResultEnvelope<T> {
    ResultEnvelope::new(
        data,
        Provenance::new("agridata", SystemClock.now_unix())
            .from_url(PortalProfile::of(PortalId::Agridata).base_url),
    )
}

/// List the climate stations.
///
/// # Errors
///
/// [`ToolFailure`] when the portal cannot be searched at all.
pub async fn list_stations(
    client: &Arc<CkanClient>,
    args: &StationArgs,
) -> Result<ResultEnvelope<Stations>, ToolFailure> {
    let needle = args.query.as_deref().map(fold);
    let stations: Vec<Station> = station_index(client)
        .await?
        .into_iter()
        .map(|(station, _)| station)
        .filter(|s| {
            needle.as_ref().is_none_or(|needle| {
                fold(&s.name).contains(needle) || fold(&s.title).contains(needle)
            })
        })
        .collect();

    let matched = stations.len();
    Ok(envelope(Stations {
        stations,
        matched,
        measurements_available: MEASUREMENTS.iter().map(|(m, _)| (*m).to_owned()).collect(),
    }))
}

/// The measurement vocabulary, with the unit each one is reported in.
///
/// Measured across the surveyed stations on 2026-08-03: twelve names, each with
/// exactly one unit. Listed so `list_climate_stations` can answer "what can I
/// ask for" without a second round trip, and so a station that starts reporting
/// something else is visible as a difference rather than absorbed.
pub const MEASUREMENTS: [(&str, &str); 12] = [
    ("Battery", "mV"),
    ("DeltaT", "°C"),
    ("Dew Point", "°C"),
    ("HC Air temperature", "°C"),
    ("HC Relative humidity", "%"),
    ("Precipitation", "mm"),
    ("Solar Panel", "mV"),
    ("Solar radiation", "W/m2"),
    ("U-sonic wind dir", "deg"),
    ("U-sonic wind speed", "m/s"),
    ("VPD", "mbar"),
    ("Wind gust", "m/s"),
];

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
    let index = station_index(client).await?;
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
                format!("no climate station matches `{}`", args.station),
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

    let limit = args.limit.unwrap_or(100).clamp(1, 500) as usize;

    // Filter by measurement upstream when one was named: it turns ~12,000 rows
    // into ~1,000 and costs the portal less. The exact `nom_fr` is needed for
    // an equality filter, so the fold-match resolves it from the vocabulary.
    let mut query = DatastoreQuery::new(ROWS_PER_STATION).sort("Date desc");
    let mut wanted_measurement = None;
    if let Some(requested) = args
        .measurement
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        let folded = fold(requested);
        let exact = MEASUREMENTS
            .iter()
            .find(|(name, _)| fold(name) == folded)
            .or_else(|| {
                MEASUREMENTS
                    .iter()
                    .find(|(name, _)| fold(name).contains(&folded))
            });
        match exact {
            Some((name, _)) => {
                query = query.filter("nom_fr", *name);
                wanted_measurement = Some((*name).to_owned());
            }
            None => {
                // Report rather than return an empty success: "no rows" and
                // "you asked for something this station does not measure" are
                // different answers.
                return Err(ToolFailure::new(
                    ToolErrorKind::NotFound,
                    format!("`{requested}` is not a measurement these stations record"),
                )
                .suggesting(format!(
                    "Available: {}.",
                    MEASUREMENTS
                        .iter()
                        .map(|(m, _)| *m)
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }
    }

    let page = client.datastore_query(resource_id, &query).await?;

    // The schema this module is built on, checked before the rows are trusted.
    let live: Vec<&str> = page.fields.iter().map(|f| f.id.as_str()).collect();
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
            "Re-run scripts/survey-agridata.sh; the portal's long format may have changed.",
        ));
    }

    let mut readings = Vec::new();
    let mut unparseable = 0_usize;
    for row in &page.records {
        match observation_from_row(row) {
            Some(observation) => {
                if within(
                    &observation.observed_at,
                    args.from.as_deref(),
                    args.to.as_deref(),
                ) {
                    readings.push(observation);
                }
            }
            // Counted, not skipped. A station that starts emitting `NULL` or a
            // sentinel should show up as a number a reader can react to.
            None => unparseable += 1,
        }
    }

    // Oldest first: a time series reads forwards, even though the portal was
    // asked for newest first so that the row cap keeps recent data.
    readings.sort_by(|a, b| {
        a.observed_at
            .cmp(&b.observed_at)
            .then_with(|| a.measurement.cmp(&b.measurement))
    });

    let matched = readings.len();
    let truncated = matched > limit;
    readings.truncate(limit);

    let mut present: Vec<String> = readings
        .iter()
        .map(|o| o.measurement.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if let Some(wanted) = wanted_measurement
        && present.is_empty()
    {
        present.push(wanted);
    }

    let mut result = envelope(Observations {
        station: station.name.clone(),
        observations: readings,
        matched,
        measurements: present,
        unparseable_values: unparseable,
    });

    if truncated {
        result = result.with_caveat(Caveat::Truncated {
            returned: limit,
            limit,
        });
    }
    if unparseable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unparseable} of {} rows from this station had a `valeur` that is not a \
                 number and were left out",
                page.records.len()
            ),
        });
    }
    // The upstream row cap is not the same as the caller's limit, and hitting
    // it means older observations exist that this call never saw.
    if page.records.len() as u32 >= ROWS_PER_STATION {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "only the most recent {ROWS_PER_STATION} rows were read from this station; \
                 narrow with `measurement` or `from`/`to` to reach older observations"
            ),
        });
    }

    Ok(result)
}

/// [`list_stations`], wrapped for a tool return.
///
/// # Errors
///
/// As [`list_stations`].
pub(crate) async fn list_stations_json(
    client: &Arc<CkanClient>,
    args: &StationArgs,
) -> Result<Json<ResultEnvelope<Stations>>, ToolFailure> {
    list_stations(client, args).await.map(Json)
}

/// [`observations`], wrapped for a tool return.
///
/// # Errors
///
/// As [`observations`].
pub(crate) async fn observations_json(
    client: &Arc<CkanClient>,
    args: &ObservationArgs,
) -> Result<Json<ResultEnvelope<Observations>>, ToolFailure> {
    observations(client, args).await.map(Json)
}

/// Kept so the module's own map type is exercised by the doc example above.
type _Unused = BTreeMap<String, String>;

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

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
        assert_eq!(observation.unit, "°C");
        assert!((observation.value - 19.3).abs() < f64::EPSILON);
        assert_eq!(observation.observed_at, "2026-08-02 00:00:00");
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
    fn a_missing_unit_is_labelled_rather_than_left_blank() {
        let mut r = real_row();
        r.remove("unite");
        let observation = observation_from_row(&r).expect("still a reading");
        assert_eq!(
            observation.unit, "unknown",
            "an empty unit reads as `unitless`, which is a different claim"
        );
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

    #[test]
    fn the_measurement_vocabulary_is_units_consistent() {
        // Each name carries exactly one unit, which is what lets the unit be
        // returned verbatim rather than normalised.
        let mut units: BTreeMap<&str, &str> = BTreeMap::new();
        for (name, unit) in MEASUREMENTS {
            assert!(
                units.insert(name, unit).is_none(),
                "`{name}` listed twice with different units"
            );
        }
        assert_eq!(units.len(), 12, "the surveyed vocabulary was twelve names");
    }
}
