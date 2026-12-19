//! Things with a location: monuments, festivals, bus stops.
//!
//! # This was `culture.rs`, and the name was wrong
//!
//! It has always also held `find_transport_stops` — a different portal, a
//! different resource map — along with `FindArgs`, `Place` and `Places`, which
//! `taxi.rs`, the transport portal's *other* module, does not use. So transport
//! was split across two modules, one of them named for a different portal
//! entirely. The name is now what the module is: everything this family returns
//! that has a latitude and a longitude.
//!
//! # What these tools add over `search_tunisian_open_data`
//!
//! The generic search returns *datasets*. Someone asking "which museums are
//! near Sousse" does not want a dataset called
//! `geolocalisation-musees-sites-sousse-fr`; they want the museums. Getting
//! from one to the other means knowing which resource holds the rows, which
//! column is the name, and that the latitude column is spelled `lattitude`.
//!
//! That knowledge lives in `resources/openculture.toml` and
//! `resources/transport.toml`, measured rather than guessed. These three tools
//! are what it is for.
//!
//! # Why sites and events are two tools and not one
//!
//! Sites are permanent — monuments, museums, libraries, archaeological sites.
//! Events are dated and recurring. A single tool would either merge them, so
//! "what is on this summer" returns 929 classified monuments, or need a filter
//! argument the model has to know to set. Two tools put the distinction in the
//! name, where the model reads it.
//!
//! # Failure is reported, never absorbed
//!
//! Each tool reads several resources. If one has vanished or drifted, the
//! others still answer — but the result says so, per resource, as a
//! `PartialCoverage` caveat. Silently returning the rows that still work would
//! mean a caller sees 190 archaeological sites and no indication that 929
//! monuments are missing from the same answer.

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_ckan_client::CkanClient;
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::columns::Field;
use crate::resource_map::{MappedResource, ResourceMap, validate};

/// How many rows to pull per request from a pinned resource.
///
/// # This was the whole read, and for one portal it still would be
///
/// The comment here used to say *"the largest pinned resource has 929 rows and
/// the whole map is 1,519, so this reads everything rather than paging"*. That
/// was true of `openculture.toml`, and it is still true of it — its largest
/// resource is 929 rows and every one of its nine fits in a single page.
///
/// Then `find_transport_stops` was added to this same function, against
/// `transport.toml`, whose `Référentiel national d'arrêts` alone holds **8,148**
/// rows. Nothing revisited the constant, and nothing had to: one page still
/// came back, the rows in it were real, and the answer looked complete. Of the
/// 10,902 stops the tool's own description advertises, it read **2,137** —
/// 1,000 + 1,000 + 91 + 14 + 32 — and said nothing about the other 8,765.
///
/// That is the worst failure this file can have. "Which bus stops are near
/// Sfax" answered from the first 1,000 rows of a national reference is not a
/// short answer, it is a **wrong** one, delivered with the same confidence as a
/// right one, because `matched` counts what arrived rather than what exists.
///
/// So this is a page size now, [`MAX_ROWS_PER_RESOURCE`] is the ceiling, and a
/// resource that is not read to the end says so in a caveat.
const ROWS_PER_PAGE: u32 = 1_000;

/// The most rows read from any one pinned resource, across all its pages.
///
/// Sized so that today every pinned resource on both portals is read whole —
/// the largest is 8,148 — with room for a portal that grows, and a hard stop so
/// a resource that becomes enormous costs a bounded number of requests instead
/// of an unbounded one. At [`ROWS_PER_PAGE`] that is at most 20 requests per
/// resource, against portals measured tolerating concurrency 24.
///
/// Reaching it is not silent: the caller gets a `PartialCoverage` caveat naming
/// the dataset and both numbers.
const MAX_ROWS_PER_RESOURCE: u32 = 20_000;

/// The two constants above have to agree, and the compiler is the right place to say so.
///
/// The read stops on a *short* page, so a resource whose row count is an exact multiple of
/// the page size costs one extra request that comes back empty. That is correct, and
/// cheaper than trusting `total` — a field two of this family's four portals leave out. But
/// it only holds while the ceiling is a whole number of pages: a ceiling that stops
/// mid-page would make the caveat name a row count no request ever asked for.
///
/// A `const` block rather than a test, because both values are compile-time constants and
/// a test asserting a constant is a test that cannot fail at a useful moment.
const _: () = {
    assert!(
        MAX_ROWS_PER_RESOURCE.is_multiple_of(ROWS_PER_PAGE),
        "the ceiling must be a whole number of pages"
    );
    assert!(
        MAX_ROWS_PER_RESOURCE > ROWS_PER_PAGE,
        "a ceiling of one page is the single-page read this replaced"
    );
};

/// The result window shared by both tools.
///
/// 200 covers the largest pinned resource's 929 rows only in part, which is the
/// point: a caller asking "what museums are near here" wants the nearest few,
/// and the ordering already puts those first.
const FOUND: Window = Window::new(50, 200);

/// How long a resource map is taken as current before answers say when it was checked.
///
/// The weekly drift run checks both maps every Monday, so a map a month old has missed
/// four of them: its portal has stopped answering, or nobody stamped the passing runs.
const MAP_FRESH_DAYS: u64 = 30;

/// Arguments shared by both tools.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindArgs {
    /// Substring to match against the name, case- and accent-insensitively.
    ///
    /// Omit to list everything. Matching is substring rather than exact
    /// because these names are free text — `Musée national du Bardo` will not
    /// be typed the way it is stored. Names are in French or Arabic, as the portal
    /// wrote them: `musée`, not `museum`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// Latitude of a point to search near, in decimal degrees.
    ///
    /// Both `near_latitude` and `near_longitude` must be given, or neither.
    #[serde(default)]
    #[schemars(range(min = -90.0, max = 90.0))]
    pub near_latitude: Option<f64>,
    /// Longitude of a point to search near, in decimal degrees.
    #[serde(default)]
    #[schemars(range(min = -180.0, max = 180.0))]
    pub near_longitude: Option<f64>,
    /// How far from that point to look, in kilometres. Defaults to 25. Needs a point.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub within_km: Option<f64>,
    /// How many results to return, 1–200. Defaults to 50.
    #[serde(default)]
    #[schemars(transform = FOUND.schema())]
    pub limit: Option<u32>,
    /// Results to skip: the `next_offset` a result gave.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// One placed row: a named thing with coordinates.
///
/// Culture and transport share this because the shape is genuinely the same —
/// a name, a point, an optional venue and category, and the dataset it came
/// from. The geo handling underneath (DMS parsing, Tunisia bounds, haversine
/// ordering) is worth having once rather than twice.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    /// What it is called, in the portal's own wording.
    pub name: String,
    /// Decimal degrees north.
    pub latitude: f64,
    /// Decimal degrees east.
    pub longitude: f64,
    /// Venue or address, when the resource carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub venue: Option<String>,
    /// Category, when the resource carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Distance from the requested point, when one was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_km: Option<f64>,
    /// Which dataset this row came from.
    ///
    /// Always present. These results are merged from several resources of
    /// varying age and scope — a 2019 festival list and a 2024 one — and a row
    /// without its source cannot be checked or cited.
    pub source_dataset: String,
}

/// The fields of a place result that are not the source's own values (#184): each row is
/// merged from several resources.
pub const PLACE_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] =
    &[("places[]", tn_mcp_common::FieldClass::Merged)];

/// As [`PLACE_FIELD_CLASSES`], for a lookup with a point: `distance_km` is also calculated
/// (haversine, rounded to 0.01 km).
pub const PLACE_FIELD_CLASSES_WITH_POINT: &[(&str, tn_mcp_common::FieldClass)] = &[
    ("places[]", tn_mcp_common::FieldClass::Merged),
    (
        "places[].distance_km",
        tn_mcp_common::FieldClass::Calculated,
    ),
];

/// The derived fields the place tools declare, per tool, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    [
        "find_cultural_events",
        "find_cultural_sites",
        "find_transport_stops",
    ]
    .into_iter()
    .flat_map(|tool| {
        PLACE_FIELD_CLASSES_WITH_POINT
            .iter()
            .map(move |(path, class)| (tool, *path, *class))
    })
    .collect()
}

/// What a find tool returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Places {
    /// Pass as `portal` with a `source_dataset`.
    pub portal: &'static str,
    /// Which collection was searched.
    pub collection: String,
    /// Rows matching, nearest first when a point was given.
    pub places: Vec<Place>,
    /// How many matched before the limit was applied.
    pub matched: usize,
    /// Offset for the next page, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// When the pinned resources were last checked against the portal, `YYYY-MM-DD`.
    /// A resource the portal added since then is not read.
    pub map_validated_at: String,
    /// The pinned resources that answered.
    pub resources_read: Vec<String>,
    /// The pinned resources that did not, with why.
    ///
    /// Empty in normal operation. Non-empty means the answer is incomplete,
    /// and the same fact appears as a caveat so a model that skips this field
    /// still sees it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resources_unavailable: Vec<String>,
}

/// Fold a string for comparison: lowercase, accents removed.
///
/// `musee` must match `Musée`, because a caller types one and the portal stores
/// the other — and `MUSÉE`, because the portal shouts in places. Shared with
/// [`crate::columns`]; the copy this replaced could not fold an uppercase
/// accent.
use crate::columns::fold;

/// Great-circle distance in kilometres.
///
/// Haversine on a spherical Earth. Tunisia spans about 800 km, where the
/// difference between this and a proper ellipsoid is a few metres — far below
/// the precision of coordinates typed into a spreadsheet by hand.
fn distance_km(from: (f64, f64), to: (f64, f64)) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let (lat1, lon1) = (from.0.to_radians(), from.1.to_radians());
    let (lat2, lon2) = (to.0.to_radians(), to.1.to_radians());
    let (dlat, dlon) = (lat2 - lat1, lon2 - lon1);
    let a = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.sqrt().asin()
}

/// Read a coordinate, in any of the three forms this portal uses.
///
/// Decimal number, decimal string, or **degrees-minutes-seconds**. The last is
/// not a hypothetical: `la-liste-des-monuments-tunisiens-classes-en-2020` — the
/// largest pinned resource at 929 rows — stores every coordinate as
/// `36°55'3.90"N`. A decimal-only parser silently dropped all 929, and the
/// tool still returned a plausible-looking 281 results from the other
/// resources. Nothing but a live end-to-end count would have caught it.
///
/// Returns `None` when nothing parses, which drops the row rather than placing
/// it at the equator.
fn coordinate(value: Option<&serde_json::Value>) -> Option<f64> {
    match value? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => {
            let text = s.trim();
            if text.is_empty() {
                return None;
            }
            // Decimal first — the common case, and cheaper.
            // A coordinate is a decimal by its nature, so the shared decimal reading is
            // used: a comma is the point, and `NaN` or `inf` is not a place.
            if let Some(decimal) = tn_mcp_common::number::parse_decimal(text) {
                return Some(decimal);
            }
            parse_dms(text)
        }
        _ => None,
    }
}

/// Parse `36°55'3.90"N` into decimal degrees.
///
/// Tolerant of the spacing this portal uses (`10° 9'27.93"E` has a space after the
/// degree sign) and of minutes or seconds left off at the end (`36°`, `36°30'`). It is
/// strict about everything else, because a lenient reading is a wrong place that still
/// falls inside the Tunisia box (#284): every component present must be a number, in
/// the order degrees, minutes, seconds, each closed by its own symbol, so `36°'3.9"N`
/// (minutes omitted) is refused instead of reading the seconds as minutes. Minutes and
/// seconds must be below 60. At most one hemisphere letter is accepted, at the end; `S`
/// and `W` negate, so such a row fails the bounds check instead of landing at a mirrored
/// position. Returns `None` for anything else, and the row is then counted as dropped.
fn parse_dms(text: &str) -> Option<f64> {
    const HEMISPHERES: [char; 8] = ['N', 'n', 'S', 's', 'E', 'e', 'W', 'w'];
    let text = text.trim();
    let (body, hemisphere) = match text.chars().last() {
        Some(last) if last.is_ascii_alphabetic() => {
            // `O` is the French "Ouest".
            if !HEMISPHERES.contains(&last) && !matches!(last, 'O' | 'o') {
                return None;
            }
            // A space before the letter (`3.90" N`) is the portal's spacing, not a component.
            (
                text.get(..text.len() - last.len_utf8())?.trim_end(),
                Some(last),
            )
        }
        _ => (text, None),
    };
    let negative_hemisphere =
        hemisphere.is_some_and(|c| matches!(c, 'S' | 's' | 'W' | 'w' | 'O' | 'o'));

    // The symbol closing each component, in order.
    let closers: [&[char]; 3] = [&['°'], &['\'', '\u{2032}'], &['"', '\u{2033}']];
    let mut values = [0.0_f64; 3];
    let mut seen = 0;
    for segment in body.split_inclusive(['°', '\'', '"', '\u{2032}', '\u{2033}']) {
        let slot = closers.get(seen)?;
        let number = match segment.chars().last() {
            Some(last) if slot.contains(&last) => &segment[..segment.len() - last.len_utf8()],
            // The last segment may carry no closing symbol: `36°55'3.9`.
            Some(last) if !closers.iter().any(|c| c.contains(&last)) => segment,
            _ => return None,
        };
        let number = number.trim();
        let allowed =
            |c: char| c.is_ascii_digit() || c == '.' || c == ',' || (seen == 0 && c == '-');
        if number.is_empty() || !number.chars().all(allowed) {
            return None;
        }
        let value = tn_mcp_common::number::parse_decimal(number)?;
        *values.get_mut(seen)? = value;
        seen += 1;
    }
    if seen == 0 {
        return None;
    }
    let [degrees, minutes, seconds] = values;
    if minutes >= 60.0 || seconds >= 60.0 {
        return None;
    }
    let decimal = degrees.abs() + minutes / 60.0 + seconds / 3600.0;
    Some(if negative_hemisphere || degrees < 0.0 {
        -decimal
    } else {
        decimal
    })
}

/// Where a place may be: roughly Tunisia. A point outside is a transposed pair or a
/// data-entry error.
const LATITUDES: std::ops::RangeInclusive<f64> = 29.0..=38.5;
const LONGITUDES: std::ops::RangeInclusive<f64> = 6.0..=12.5;

/// Why a row was left out of a listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dropped {
    /// No name in the mapped column or its fallback, or one that cleans to nothing.
    NoName,
    /// A coordinate that is missing, null or not a number or a degrees-minutes-seconds text.
    NoCoordinates,
    /// A coordinate outside [`LATITUDES`] and [`LONGITUDES`].
    OutsideTunisia,
}

/// How many rows of one resource were left out, and for which reason (#158).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct DropTally {
    no_name: usize,
    no_coordinates: usize,
    outside_tunisia: usize,
}

impl DropTally {
    fn add(&mut self, reason: Dropped) {
        match reason {
            Dropped::NoName => self.no_name += 1,
            Dropped::NoCoordinates => self.no_coordinates += 1,
            Dropped::OutsideTunisia => self.outside_tunisia += 1,
        }
    }

    const fn total(&self) -> usize {
        self.no_name + self.no_coordinates + self.outside_tunisia
    }

    /// The reasons with a count, in words.
    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.no_name > 0 {
            parts.push(format!("{} with no usable name", self.no_name));
        }
        if self.no_coordinates > 0 {
            parts.push(format!(
                "{} with no usable coordinates",
                self.no_coordinates
            ));
        }
        if self.outside_tunisia > 0 {
            parts.push(format!(
                "{} with coordinates outside Tunisia (latitude {} to {}, longitude {} to {})",
                self.outside_tunisia,
                LATITUDES.start(),
                LATITUDES.end(),
                LONGITUDES.start(),
                LONGITUDES.end()
            ));
        }
        parts.join(", ")
    }
}

/// The caveat for the rows left out of a listing: how many, from which dataset, and why.
/// `None` when nothing was left out.
fn dropped_caveat(tallies: &std::collections::BTreeMap<String, DropTally>) -> Option<Caveat> {
    let total: usize = tallies.values().map(DropTally::total).sum();
    if total == 0 {
        return None;
    }
    let per_dataset: Vec<String> = tallies
        .iter()
        .filter(|(_, tally)| tally.total() > 0)
        .map(|(dataset, tally)| format!("`{dataset}`: {}", tally.describe()))
        .collect();
    Some(Caveat::PartialCoverage {
        detail: format!(
            "{total} row(s) of the pinned resources were left out of this result because they \
             could not be placed, so a count of places is short by that many: {}",
            per_dataset.join("; ")
        ),
    })
}

/// Turn one DataStore row into a place, or skip it.
///
/// A row with no name or no coordinates is skipped rather than returned with
/// placeholders: an unnamed point at (0, 0) is off the coast of Africa and
/// worse than absent.
///
/// `clean` is taken by value rather than applied by the caller so that a
/// [`Place`] cannot be built without passing its free text through the
/// sanitiser — the name, venue and category are whatever a governorate typed
/// into a spreadsheet, and until 2026-08-04 they were returned raw.
fn place_from_row(
    row: &serde_json::Map<String, serde_json::Value>,
    resource: &MappedResource,
    clean: &mut Sanitiser,
) -> Result<Place, Dropped> {
    // The mapped name first, then the fallback the map may declare. On
    // `liste-et-localisation-de-musees-nationaux`, 239 of 302 rows have an
    // empty French name and a populated Arabic one — taking only the French
    // column loses four fifths of the national museums.
    let text_at = |column: Option<&str>| {
        column
            .and_then(|c| row.get(c))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };

    let raw_name = text_at(resource.column(Field::Name))
        .or_else(|| text_at(resource.column(Field::NameFallback)))
        .ok_or(Dropped::NoName)?;

    // Cleaned before the emptiness check rather than after: a "name" made
    // entirely of bidi overrides sanitises to nothing, and a blank name is a
    // skipped row, not a returned one.
    let name = clean.text(&raw_name);
    if name.trim().is_empty() {
        return Err(Dropped::NoName);
    }

    let coordinate_of = |field: Field| {
        resource
            .column(field)
            .and_then(|column| coordinate(row.get(column)))
            .ok_or(Dropped::NoCoordinates)
    };
    let latitude = coordinate_of(Field::Latitude)?;
    let longitude = coordinate_of(Field::Longitude)?;

    // Tunisia is roughly 30–38 N, 7–12 E. A coordinate outside that is a
    // transposed pair or a data-entry error, and plotting it would put a
    // Tunisian museum in the Indian Ocean.
    if !LATITUDES.contains(&latitude) || !LONGITUDES.contains(&longitude) {
        tracing::debug!(
            resource = %resource.resource_id,
            latitude,
            longitude,
            "skipping a row whose coordinates fall outside Tunisia"
        );
        return Err(Dropped::OutsideTunisia);
    }

    let text = |field: Field| text_at(resource.column(field));

    Ok(Place {
        name,
        latitude,
        longitude,
        venue: clean.optional(text(Field::Venue).as_deref()),
        category: clean.optional(text(Field::Category).as_deref()),
        distance_km: None,
        // Not sanitised, and deliberately: the dataset name comes from
        // `resources/openculture.toml` in this repository, not from the portal.
        source_dataset: resource.dataset.clone(),
    })
}

/// The point to search from, if one was given.
///
/// A free function so it can be checked without a client: half a coordinate has
/// to be refused *before* any request, and a test that needed a portal to prove
/// that would not run in CI.
///
/// # Errors
///
/// [`ToolErrorKind::InvalidArguments`] when exactly one of the pair is present, when a
/// coordinate is not finite or outside the valid range (latitude -90 to 90, longitude
/// -180 to 180), when the radius is negative or not finite, or when a radius is given
/// without a point. Ignoring the stray half or the radius would silently widen the
/// answer to the whole country, which looks like a working answer; the ranges were
/// schema attributes only, which a client is free to ignore (#284).
fn origin(args: &FindArgs) -> Result<Option<(f64, f64)>, ToolFailure> {
    let invalid = |message: String, suggestion: &str| {
        ToolFailure::new(ToolErrorKind::InvalidArguments, message).suggesting(suggestion)
    };
    if let Some(km) = args.within_km
        && (!km.is_finite() || km < 0.0)
    {
        return Err(invalid(
            format!("within_km must be a finite number of kilometres, 0 or more; got {km}"),
            "Give a radius such as 25, or omit it for the default of 25 km around a point.",
        ));
    }
    match (args.near_latitude, args.near_longitude) {
        (Some(latitude), Some(longitude)) => {
            if !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude) {
                return Err(invalid(
                    format!("near_latitude must be between -90 and 90 degrees; got {latitude}"),
                    "Give the latitude in decimal degrees; Tunisia lies between about 30 and 38.",
                ));
            }
            if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) {
                return Err(invalid(
                    format!("near_longitude must be between -180 and 180 degrees; got {longitude}"),
                    "Give the longitude in decimal degrees; Tunisia lies between about 7 and 12.",
                ));
            }
            Ok(Some((latitude, longitude)))
        }
        (Some(_), None) | (None, Some(_)) => Err(invalid(
            "near_latitude and near_longitude must be given together".to_owned(),
            "Supply both, or neither to search the whole country.",
        )),
        (None, None) if args.within_km.is_some() => Err(invalid(
            "within_km needs a point to measure from, and no near_latitude and near_longitude \
             were given"
                .to_owned(),
            "Supply near_latitude and near_longitude with within_km, or drop within_km to \
             search the whole country.",
        )),
        (None, None) => Ok(None),
    }
}

/// The caveat owed by an answer read through `map` on `today` (days since 1970-01-01), if
/// any: none within [`MAP_FRESH_DAYS`] of its `validated` date, its age past that, and a
/// date after today is said to be one, because it proves nothing about when the map was
/// checked (review CORR-08).
fn map_age_caveat(map: &ResourceMap, today: u64) -> Option<Caveat> {
    match map.days_since_validated(today) {
        Some(days) if days <= MAP_FRESH_DAYS => None,
        Some(days) => Some(Caveat::PartialCoverage {
            detail: format!(
                "the resources this answer reads were last checked against the portal on {}, \
                 {days} days ago; a resource the portal added or replaced since is not read",
                map.validated
            ),
        }),
        None => Some(Caveat::PartialCoverage {
            detail: format!(
                "the resources this answer reads are recorded as checked against the portal \
                 on {}, a date that has not come yet, so when they were last checked is not \
                 known; a resource the portal added or replaced since is not read",
                map.validated
            ),
        }),
    }
}

/// The merged, validated rows of one collection, before any filter of a call is applied.
///
/// What the portal read produced, held so that a call following `next_offset` is served
/// from it instead of reading every pinned resource again (#157). Keyed on portal and
/// collection, never on the query, the point, the offset or the limit: those are applied to
/// the rows after, per call.
#[derive(Debug, Serialize, Deserialize)]
pub struct Listing {
    places: Vec<Place>,
    /// Datasets read and validated.
    read: Vec<String>,
    /// Resources that did not answer or whose columns drifted, described.
    unavailable: Vec<String>,
    /// Resources read only in part, described.
    short: Vec<String>,
    /// Whether any text had to be altered on its way in.
    sanitised: bool,
    /// Rows left out for want of a name or a usable coordinate, by dataset.
    dropped: std::collections::BTreeMap<String, DropTally>,
}

impl Listing {
    /// Whether the read reached the end of every resource. Only a complete one is kept.
    fn is_complete(&self) -> bool {
        self.unavailable.is_empty() && self.short.is_empty()
    }

    /// A rough weight for the cache's byte budget: the strings and the inline sizes.
    fn approximate_bytes(&self) -> usize {
        let place = |p: &Place| {
            std::mem::size_of::<Place>()
                + p.name.len()
                + p.venue.as_ref().map_or(0, String::len)
                + p.category.as_ref().map_or(0, String::len)
                + p.source_dataset.len()
        };
        let text = |v: &Vec<String>| v.iter().map(String::len).sum::<usize>();
        std::mem::size_of::<Self>()
            + self.places.iter().map(place).sum::<usize>()
            + text(&self.read)
            + text(&self.unavailable)
            + text(&self.short)
            + self.dropped.keys().map(String::len).sum::<usize>()
    }
}

/// Cached listings: one per portal and collection, a handful in all.
pub type ListingCache = tn_cache::Cache<Listing>;

/// The most the held listings may weigh together: the transport stops, 10,902 rows, are the
/// largest and weigh about a megabyte, so this holds every collection with room to spare.
const LISTINGS_BYTES: usize = 32 * 1024 * 1024;

/// A cache for [`find_in`]: five minutes, and nothing served after a failed refresh.
#[must_use]
pub fn listing_cache() -> ListingCache {
    tn_cache::Cache::in_memory_within(
        tn_cache::policy::presets::place_listings().with_max_entries(16),
        tn_cache::ByteBudget::new(LISTINGS_BYTES, Listing::approximate_bytes),
    )
}

/// Say *why* a pinned resource did not answer, when the portal itself refused (#205).
///
/// A `datastore_search` the portal rejected is either a resource that no longer exists
/// ([`DriftSignal::MappedResourceMissing`]) or one that stopped being a DataStore table
/// ([`DriftSignal::DatastoreDeactivated`]); the transport and the portal's own words for
/// the two are the same, so one `resource_show` tells them apart. Asked only after a
/// rejection, never after an outage, and once per refresh of the listing, so a healthy
/// portal costs no request.
async fn signal_mapped_failure(
    client: &CkanClient,
    resource: &MappedResource,
    error: &tn_ckan_client::CkanError,
    counters: &tn_observability::Metrics,
) {
    if !matches!(error, tn_ckan_client::CkanError::Api { .. }) {
        return;
    }
    let portal = client.portal().to_owned();
    match client.resource_show(&resource.resource_id).await {
        Ok(shown) if !shown.datastore_active => {
            tn_observability::DriftSignal::DatastoreDeactivated {
                portal,
                resource_id: resource.resource_id.clone(),
            }
            .emit(counters);
        }
        Ok(_) => {}
        Err(shown) => {
            if ToolFailure::from(shown).kind() == tn_mcp_common::ToolErrorKind::NotFound {
                tn_observability::DriftSignal::MappedResourceMissing {
                    portal,
                    referenced_by: resource.dataset.clone(),
                    resource_id: resource.resource_id.clone(),
                }
                .emit(counters);
            }
        }
    }
}

/// Read every pinned resource of a collection, page by page, into one listing.
async fn read_listing(
    client: Arc<CkanClient>,
    resources: Vec<MappedResource>,
    counters: Option<&tn_observability::Metrics>,
) -> Listing {
    // Names, venues and categories are typed by whoever published the resource.
    // One sanitiser for the whole read, so a single dirty field anywhere in the
    // merged result is enough to raise the caveat at the end.
    let mut clean = Sanitiser::new(Budget::default());

    let mut places = Vec::new();
    let mut read = Vec::new();
    let mut unavailable = Vec::new();

    let mut short = Vec::new();
    let mut dropped: std::collections::BTreeMap<String, DropTally> =
        std::collections::BTreeMap::new();

    'resources: for resource in &resources {
        let mut offset: u32 = 0;
        let mut validated = false;

        loop {
            let page = match client
                .datastore_search(&resource.resource_id, ROWS_PER_PAGE, offset)
                .await
            {
                Ok(page) => page,
                Err(e) => {
                    // Reported, not absorbed. The caller needs to know their answer
                    // is short by however many rows this resource holds.
                    tracing::warn!(
                        resource = %resource.resource_id,
                        dataset = %resource.dataset,
                        offset,
                        error = %e,
                        "a pinned resource did not answer"
                    );
                    if offset == 0 {
                        // Nothing arrived at all: the resource is unavailable.
                        unavailable.push(validate(resource, None).describe());
                        if let Some(counters) = counters {
                            signal_mapped_failure(&client, resource, &e, counters).await;
                        }
                    } else {
                        // Some pages did arrive, and those rows are good. Keeping
                        // them and saying how far the read got beats discarding a
                        // usable partial answer — but it is a *partial* answer and
                        // must never be presented as anything else.
                        short.push(format!(
                            "`{}` stopped answering after {offset} rows; the rest of it is \
                             missing from this result",
                            resource.dataset
                        ));
                    }
                    continue 'resources;
                }
            };

            // The columns the map expects, checked against what arrived. A resource
            // that answers with a different schema is drift, and returning zero
            // rows from it would look like "there are none".
            //
            // First page only: the schema is a property of the resource, and
            // re-deriving it per page would let a mid-read drift pass unnoticed on
            // page one and abort the read on page two with rows already banked.
            if !validated {
                let live: Vec<String> = page.fields.iter().map(|f| f.id.clone()).collect();
                let verdict = validate(resource, Some(&live));
                if !verdict.health.is_usable() {
                    // The verdict names the column the portal now serves, in the portal's
                    // own spelling, so it is cleaned before a model or a log reads it
                    // (SEC-10). What is removed is invisible, so the name an operator
                    // needs to update the map is still there.
                    let described = clean.text(&verdict.describe());
                    tracing::warn!(dataset = %resource.dataset, "{described}");
                    unavailable.push(described);
                    continue 'resources;
                }
                read.push(resource.dataset.clone());
                validated = true;
            }

            let returned = u32::try_from(page.records.len()).unwrap_or(u32::MAX);
            for row in &page.records {
                match place_from_row(row, resource, &mut clean) {
                    Ok(place) => places.push(place),
                    // Counted, not skipped: a caller counting places is short by exactly
                    // these, and the result says how many and why (#158).
                    Err(reason) => dropped
                        .entry(resource.dataset.clone())
                        .or_default()
                        .add(reason),
                }
            }

            offset = offset.saturating_add(returned);

            // A short page is the end of the resource. Checked before `total`,
            // because `total` is optional and a portal that omits it would
            // otherwise page forever against a `None`.
            if returned < ROWS_PER_PAGE {
                break;
            }
            if let Some(total) = page.total
                && u64::from(offset) >= total
            {
                break;
            }
            if offset >= MAX_ROWS_PER_RESOURCE {
                let of = page
                    .total
                    .map_or_else(|| "an unstated number of".to_owned(), |t| t.to_string());
                short.push(format!(
                    "`{}` was read to the {MAX_ROWS_PER_RESOURCE}-row ceiling, of {of} \
                     rows; the remainder is not in this result",
                    resource.dataset
                ));
                break;
            }
        }
    }

    Listing {
        places,
        read,
        unavailable,
        short,
        sanitised: clean.changed(),
        dropped,
    }
}

/// Read one collection and return the places matching `args`, measuring the resource
/// map's age from today.
///
/// # Errors
///
/// Only when the resource map itself cannot load, which is a build-time fault.
pub async fn find_in(
    client: &Arc<CkanClient>,
    map: &ResourceMap,
    portal: crate::PortalId,
    collection: &str,
    args: &FindArgs,
    cache: &ListingCache,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let today = tn_cache::Clock::now_unix(&tn_cache::SystemClock) / 86_400;
    find_in_on(client, map, portal, collection, args, cache, today).await
}

/// Read one collection and return the places matching `args`, on `today` (days since
/// 1970-01-01): the day the map's age is measured from, passed in so a test can stand on
/// day 30 and day 31.
///
/// # Errors
///
/// Only when the resource map itself cannot load, which is a build-time fault.
/// A portal that will not answer for one resource is reported in
/// [`Places::resources_unavailable`], not raised — the other resources
/// still have answers.
pub(crate) async fn find_in_on(
    client: &Arc<CkanClient>,
    map: &ResourceMap,
    portal: crate::PortalId,
    collection: &str,
    args: &FindArgs,
    cache: &ListingCache,
    today: u64,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let profile = crate::profile::PortalProfile::of(portal);

    let near = origin(args)?;
    let within_km = args.within_km.unwrap_or(25.0);
    let limit = FOUND.resolve_usize(args.limit);
    let needle = args.query.as_deref().map(fold);

    // The listing, not the answer: the read is the same whatever is asked of it, and the
    // portal is read again only when the held one is older than the window or a resource
    // did not answer. Concurrent callers share one read (single-flight).
    let key = tn_mcp_common::cache_key(&format!("places-{}-{collection}", portal.as_str()))?;
    let resources: Vec<MappedResource> = map.collection(collection).into_iter().cloned().collect();
    let reading = Arc::clone(client);
    let counters = cache.counters();
    let cached = cache
        .get_or_refresh(&key, || async move {
            Ok::<_, ToolFailure>(read_listing(reading, resources, counters.as_deref()).await)
        })
        .await?;
    let age = tn_mcp_common::CacheAge::new(cached.freshness.age(), cached.freshness.is_stale());
    let listing = cached.value;
    if !listing.is_complete() {
        // An answer that was short is not held: the next call reads again.
        let _ = cache.invalidate(&key).await;
    }

    let mut places = Vec::new();
    for found in &listing.places {
        let mut place = found.clone();
        if let Some(needle) = &needle
            && !fold(&place.name).contains(needle)
        {
            continue;
        }
        if let Some(origin) = near {
            let distance = distance_km(origin, (place.latitude, place.longitude));
            if distance > within_km {
                continue;
            }
            place.distance_km = Some((distance * 100.0).round() / 100.0);
        }
        places.push(place);
    }
    let read = listing.read.clone();
    let unavailable = listing.unavailable.clone();
    let short = listing.short.clone();

    // Nearest first when a point was given, otherwise by name, and ties broken down to
    // every field a place has: a total order, so the same rows sort the same way on every
    // call whatever order the portal sent them in. Paging depends on it — `next_offset` is
    // a position in this order — and by name alone two places called `Dar Ben Abdallah`
    // could swap between calls, so one page showed a place twice and the other never
    // (review CORR-01).
    let tiebreak = |a: &Place, b: &Place| {
        fold(&a.name)
            .cmp(&fold(&b.name))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.source_dataset.cmp(&b.source_dataset))
            .then_with(|| a.latitude.total_cmp(&b.latitude))
            .then_with(|| a.longitude.total_cmp(&b.longitude))
            .then_with(|| a.venue.cmp(&b.venue))
            .then_with(|| a.category.cmp(&b.category))
    };
    if near.is_some() {
        places.sort_by(|a, b| {
            a.distance_km
                .unwrap_or(f64::MAX)
                .total_cmp(&b.distance_km.unwrap_or(f64::MAX))
                .then_with(|| tiebreak(a, b))
        });
    } else {
        places.sort_by(tiebreak);
    }

    let matched = places.len();
    let offset = args.offset.unwrap_or(0) as usize;
    let (truncated, next_offset) = tn_mcp_common::page(&mut places, offset, limit)?;

    let mut envelope = ResultEnvelope::from_cache(
        Places {
            portal: portal.as_str(),
            collection: collection.to_owned(),
            places,
            matched,
            next_offset,
            map_validated_at: map.validated.clone(),
            resources_read: read,
            resources_unavailable: unavailable.clone(),
        },
        portal.as_str(),
        profile.base_url,
        tn_cache::Clock::now_unix(&tn_cache::SystemClock),
        age,
    )
    // Rows merged from several resources, and a distance calculated here: derived (#179,
    // ADR-0001), and said field by field (#184).
    .derived()
    .with_field_classes(if near.is_some() {
        PLACE_FIELD_CLASSES_WITH_POINT
    } else {
        PLACE_FIELD_CLASSES
    });

    // Keyed on the portal, not hardcoded: openculture serves no HTTPS and
    // transport does, and saying "plaintext" about a portal that is not would
    // be as wrong as staying silent about one that is.
    if profile.is_plaintext() {
        envelope = envelope.with_caveat(Caveat::PlaintextTransport {
            host: profile.host().to_owned(),
        });
    }

    if let Some(caveat) = truncated {
        envelope = envelope.with_caveat(caveat);
    }
    // Free text that found nothing: say which language to try next (ADR-0003, #360).
    if matched == 0
        && let Some(hint) = args
            .query
            .as_deref()
            .and_then(tn_mcp_common::no_match_caveat)
    {
        envelope = envelope.with_caveat(hint);
    }
    if offset > 0 && !(unavailable.is_empty() && short.is_empty()) {
        envelope = envelope.with_caveat(tn_mcp_common::unsteady_listing());
    }

    // A map unchecked for a month is said to be, with how long: the answer reads only the
    // resources pinned on that date, and one the portal added since is not among them
    // (TOOL-26).
    if let Some(caveat) = map_age_caveat(map, today) {
        envelope = envelope.with_caveat(caveat);
    }

    // Names, venues and categories are free text from a government portal.
    // Said always, because untrusted is the resting state of this data.
    envelope = envelope.with_caveat(Caveat::PortalSourcedText);
    // And this says the rarer, stronger thing: text actually had to be altered.
    if listing.sanitised {
        envelope = envelope.with_caveat(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
    }

    // A resource that answered but not to the end. Distinct from `unavailable`:
    // those rows are missing because nothing came back, these are missing
    // because the read stopped, and a caller filtering by name or distance
    // cannot tell the difference from the result alone.
    for reason in short {
        envelope = envelope.with_caveat(Caveat::PartialCoverage { detail: reason });
    }

    // Rows the read dropped for want of a name or a point: counted per dataset, with the
    // reason, so that a count of places is not silently short (#158).
    if let Some(caveat) = dropped_caveat(&listing.dropped) {
        envelope = envelope.with_caveat(caveat);
    }

    // The same fact as `resources_unavailable`, said again where a model that
    // reads only caveats will see it.
    for reason in unavailable {
        envelope = envelope.with_caveat(Caveat::PartialCoverage { detail: reason });
    }

    Ok(envelope)
}

/// Search the culture portal's pinned resources.
///
/// # Errors
///
/// As [`find_in`].
pub async fn find(
    client: &Arc<CkanClient>,
    collection: &str,
    args: &FindArgs,
    cache: &ListingCache,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let map = ResourceMap::openculture()
        .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
    find_in(
        client,
        &map,
        crate::PortalId::Openculture,
        collection,
        args,
        cache,
    )
    .await
}

/// Search the transport portal's pinned stop resources.
///
/// # Errors
///
/// As [`find_in`].
pub async fn find_transport(
    client: &Arc<CkanClient>,
    args: &FindArgs,
    cache: &ListingCache,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let map = ResourceMap::transport()
        .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
    find_in(
        client,
        &map,
        crate::PortalId::Transport,
        "stops",
        args,
        cache,
    )
    .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn both_place_finders_document_the_window_they_apply() {
        // `find_cultural_places` and `find_transport_points` share `FindArgs`,
        // so they share one description and one window.
        let stated = tn_mcp_common::documented::<FindArgs>("limit")
            .expect("`limit` is an argument of `FindArgs`");
        assert!(
            FOUND.is_stated_by(&stated),
            "the place finders say `{stated}`, but return {} unasked and {} at most",
            FOUND.default_size(),
            FOUND.max_size()
        );
    }

    /// [`super::place_from_row`] with a throwaway sanitiser.
    ///
    /// Shadows the real one for the tests that are about coordinates and column
    /// names rather than about cleaning. The tests that *are* about cleaning
    /// call the real function with a sanitiser they can then interrogate.
    fn place_from_row(
        row: &serde_json::Map<String, serde_json::Value>,
        resource: &MappedResource,
    ) -> Option<Place> {
        super::place_from_row(row, resource, &mut Sanitiser::default()).ok()
    }

    fn row(pairs: &[(&str, serde_json::Value)]) -> serde_json::Map<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn nabeul() -> MappedResource {
        ResourceMap::openculture()
            .unwrap()
            .get("dffa2305-86b9-4edc-bcc3-7ae04905bccf")
            .cloned()
            .expect("the Nabeul festivals resource")
    }

    // ------------------------------------------------------------ distance

    #[test]
    fn the_distance_between_tunis_and_sousse_is_about_right() {
        // Roughly 120 km by great circle. A formula with a transposed
        // latitude and longitude would give a wildly different number, which
        // is what this is really checking.
        let tunis = (36.8065, 10.1815);
        let sousse = (35.8254, 10.6360);
        let km = distance_km(tunis, sousse);
        assert!((110.0..130.0).contains(&km), "{km} km");
    }

    #[test]
    fn distance_to_the_same_point_is_zero() {
        assert!(distance_km((36.8, 10.2), (36.8, 10.2)) < 0.001);
    }

    // ------------------------------------------------------- row mapping

    #[test]
    fn a_row_maps_through_the_portals_own_column_names() {
        // Including `Non_ de _ festivals` and `Lattitude`, verbatim.
        let place = place_from_row(
            &row(&[
                ("Non_ de _ festivals", "Festival de Nabeul".into()),
                ("Lattitude", 36.45.into()),
                ("Longitude", 10.73.into()),
                ("Espace", "Théâtre de plein air".into()),
                ("Categoris", "Musique".into()),
            ]),
            &nabeul(),
        )
        .expect("maps");

        assert_eq!(place.name, "Festival de Nabeul");
        assert!((place.latitude - 36.45).abs() < f64::EPSILON);
        assert_eq!(place.venue.as_deref(), Some("Théâtre de plein air"));
        assert_eq!(place.category.as_deref(), Some("Musique"));
        assert_eq!(
            place.source_dataset,
            "geolocalisation-des-festivals-d-ete-nabeul-2019"
        );
    }

    #[test]
    fn degrees_minutes_seconds_parse_to_decimal() {
        // The form `la-liste-des-monuments-tunisiens-classes-en-2020` uses for
        // all 929 of its rows. A decimal-only parser dropped every one, and the
        // tool still returned a plausible 281 results from elsewhere — which is
        // why the live count, not a unit test, is what caught it.
        let bardo = parse_dms("36°55'3.90\"N").expect("parses");
        assert!((bardo - 36.9183).abs() < 0.001, "{bardo}");

        // Spacing after the degree sign is real in this data.
        let spaced = parse_dms("10° 9'27.93\"E").expect("parses");
        assert!((spaced - 10.1577).abs() < 0.001, "{spaced}");
    }

    #[test]
    fn a_southern_or_western_hemisphere_marker_negates() {
        // Tunisia is north and east, so these are errors rather than places —
        // but negating correctly means such a row fails the bounds check
        // instead of landing at a mirrored position inside the country.
        let south = parse_dms("36°55'3.90\"S").expect("parses");
        assert!(south < 0.0, "{south}");
        let west = parse_dms("10°17'7.12\"W").expect("parses");
        assert!(west < 0.0, "{west}");
    }

    #[test]
    fn a_dms_value_with_missing_parts_still_parses() {
        // Degrees alone, and degrees with minutes.
        assert!((parse_dms("36°").unwrap() - 36.0).abs() < 1e-9);
        assert!((parse_dms("36°30'").unwrap() - 36.5).abs() < 1e-9);
    }

    #[test]
    fn a_dms_coordinate_arrives_through_the_row_mapper() {
        // The path that matters: the map pins `Latitude`, the portal sends DMS.
        let monuments = ResourceMap::openculture()
            .unwrap()
            .get("f776cced-8bd4-410c-a464-079f57b5b1c9")
            .cloned()
            .expect("the monuments resource");
        let place = place_from_row(
            &row(&[
                ("Nom_monument", "برج الرابطة".into()),
                ("Latitude", "36°48'7.28\"N".into()),
                ("Longitude", "10° 9'27.93\"E".into()),
            ]),
            &monuments,
        )
        .expect("a DMS row must map");
        assert!(
            (place.latitude - 36.8020).abs() < 0.001,
            "{}",
            place.latitude
        );
    }

    #[test]
    fn the_name_fallback_is_used_when_the_first_column_is_empty() {
        // 239 of the 302 national museums have an empty French name and a
        // populated Arabic one. Without the fallback, four fifths of them
        // vanish from a result that still looks reasonable.
        let musees = ResourceMap::openculture()
            .unwrap()
            .get("649bd78e-95ed-4820-9a83-0b5ececce7ec")
            .cloned()
            .expect("the museums resource");

        let french_empty = place_from_row(
            &row(&[
                ("musse_name_f", "".into()),
                ("musee_name_a", "المتحف الوطني بباردو".into()),
                ("lattitude", "36.851066".into()),
                ("longitude", "10.134020".into()),
            ]),
            &musees,
        )
        .expect("the Arabic name should be used");
        assert_eq!(french_empty.name, "المتحف الوطني بباردو");

        // And the French one still wins when it is there.
        let both = place_from_row(
            &row(&[
                ("musse_name_f", "Bardo Musee National".into()),
                ("musee_name_a", "المتحف الوطني بباردو".into()),
                ("lattitude", "36.851066".into()),
                ("longitude", "10.134020".into()),
            ]),
            &musees,
        )
        .expect("maps");
        assert_eq!(both.name, "Bardo Musee National");
    }

    /// A coordinate reads through the shared decimal reader (#314): a comma is the point, a
    /// non-finite or percent text is no place, and a leading zero in a minute is fine.
    #[test]
    fn a_coordinate_text_reads_through_the_shared_decimal_reader() {
        let read = |text: &str| coordinate(Some(&serde_json::Value::from(text)));
        assert_eq!(read("36,8"), Some(36.8));
        assert_eq!(read("36,123"), Some(36.123));
        assert_eq!(read("NaN"), None);
        assert_eq!(read("inf"), None);
        assert_eq!(read("36%"), None);
        assert!(read("36°05'03,5\"N").is_some_and(|d| (d - 36.084_306).abs() < 1e-5));
    }

    #[test]
    fn a_coordinate_sent_as_a_string_still_parses() {
        // CKAN types these `numeric`, but a spreadsheet import can leave text.
        let place = place_from_row(
            &row(&[
                ("Non_ de _ festivals", "X".into()),
                ("Lattitude", "36,45".into()), // comma decimal separator
                ("Longitude", " 10.73 ".into()),
            ]),
            &nabeul(),
        )
        .expect("maps");
        assert!((place.latitude - 36.45).abs() < 1e-9);
        assert!((place.longitude - 10.73).abs() < 1e-9);
    }

    #[test]
    fn a_row_with_no_name_is_skipped_rather_than_named_empty() {
        for name in [serde_json::Value::Null, "".into(), "   ".into()] {
            let mapped = place_from_row(
                &row(&[
                    ("Non_ de _ festivals", name.clone()),
                    ("Lattitude", 36.45.into()),
                    ("Longitude", 10.73.into()),
                ]),
                &nabeul(),
            );
            assert!(mapped.is_none(), "{name:?} should not become a place");
        }
    }

    #[test]
    fn a_row_with_no_coordinates_is_skipped_rather_than_placed_at_zero() {
        // (0, 0) is in the Gulf of Guinea. A museum plotted there is worse
        // than a museum left out.
        let mapped = place_from_row(
            &row(&[
                ("Non_ de _ festivals", "X".into()),
                ("Lattitude", serde_json::Value::Null),
                ("Longitude", 10.73.into()),
            ]),
            &nabeul(),
        );
        assert!(mapped.is_none());
    }

    #[test]
    fn coordinates_outside_tunisia_are_rejected() {
        // Usually a transposed pair: (10.73, 36.45) is in the Indian Ocean.
        let mapped = place_from_row(
            &row(&[
                ("Non_ de _ festivals", "Transposed".into()),
                ("Lattitude", 10.73.into()),
                ("Longitude", 36.45.into()),
            ]),
            &nabeul(),
        );
        assert!(mapped.is_none(), "a transposed pair should not be plotted");
    }

    #[test]
    fn a_valid_tunisian_coordinate_at_the_edges_is_kept() {
        // Tabarka in the north-west and Remada in the south are both real.
        for (latitude, longitude) in [(36.95, 8.75), (32.32, 10.40)] {
            let mapped = place_from_row(
                &row(&[
                    ("Non_ de _ festivals", "Edge".into()),
                    ("Lattitude", latitude.into()),
                    ("Longitude", longitude.into()),
                ]),
                &nabeul(),
            );
            assert!(mapped.is_some(), "({latitude}, {longitude}) is in Tunisia");
        }
    }

    // ------------------------------------------------------- sanitisation

    #[test]
    fn a_bidi_override_in_a_name_is_removed_and_recorded() {
        // The portal is a spreadsheet upload from twenty-four governorates.
        // A right-to-left override in a name renders the rest of a model's
        // context in a different order from the one it parses in.
        let mut clean = Sanitiser::default();
        let place = super::place_from_row(
            &row(&[
                ("Non_ de _ festivals", "Festival\u{202e}gnp.exe".into()),
                ("Lattitude", 36.45.into()),
                ("Longitude", 10.73.into()),
                ("Espace", "Théâtre\u{2066} de plein air".into()),
            ]),
            &nabeul(),
            &mut clean,
        )
        .expect("maps");

        assert_eq!(place.name, "Festivalgnp.exe");
        assert_eq!(place.venue.as_deref(), Some("Théâtre de plein air"));
        assert!(clean.changed(), "the caveat has to be raised for this row");
    }

    #[test]
    fn a_name_made_only_of_overrides_is_skipped_rather_than_returned_blank() {
        // Cleaning happens before the emptiness check. If it did not, this row
        // would arrive as a place called "" at a real coordinate.
        let mut clean = Sanitiser::default();
        let mapped = super::place_from_row(
            &row(&[
                ("Non_ de _ festivals", "\u{202e}\u{200b}".into()),
                ("Lattitude", 36.45.into()),
                ("Longitude", 10.73.into()),
            ]),
            &nabeul(),
            &mut clean,
        );
        assert_eq!(mapped.unwrap_err(), Dropped::NoName);
    }

    #[test]
    fn an_over_long_name_is_capped_at_the_budget() {
        // No cap existed on this path until 2026-08-04: a resource returning a
        // megabyte in one cell would have spent the caller's whole context.
        let budget = Budget::default();
        let cap = budget.max_text_chars;
        let mut clean = Sanitiser::new(budget);

        let place = super::place_from_row(
            &row(&[
                ("Non_ de _ festivals", "و".repeat(cap * 2).into()),
                ("Lattitude", 36.45.into()),
                ("Longitude", 10.73.into()),
            ]),
            &nabeul(),
            &mut clean,
        )
        .expect("maps");

        assert_eq!(place.name.chars().count(), cap);
        assert!(clean.changed());
    }

    #[test]
    fn ordinary_arabic_and_french_names_are_untouched() {
        // The other half of the guarantee: a filter that mangles legitimate
        // text is worse than no filter, because it is silent.
        let mut clean = Sanitiser::default();
        let place = super::place_from_row(
            &row(&[
                ("Non_ de _ festivals", "مهرجان قرطاج الدولي".into()),
                ("Lattitude", 36.45.into()),
                ("Longitude", 10.73.into()),
                ("Espace", "Théâtre romain d'El Jem".into()),
            ]),
            &nabeul(),
            &mut clean,
        )
        .expect("maps");

        assert_eq!(place.name, "مهرجان قرطاج الدولي");
        assert_eq!(place.venue.as_deref(), Some("Théâtre romain d'El Jem"));
        assert!(!clean.changed(), "nothing here needed cleaning");
    }

    // ------------------------------------------------------------ folding

    #[test]
    fn search_ignores_accents_and_case() {
        assert_eq!(fold("Musée National"), "musee national");
        assert!(fold("Théâtre de Carthage").contains("theatre"));
    }

    // ---------------------------------------------------------- arguments

    #[test]
    fn half_a_coordinate_is_refused_rather_than_ignored() {
        // Ignoring it would silently widen a radius search to the whole
        // country, which looks like a working answer. Checked before any
        // request, so this needs no portal.
        let only_latitude = FindArgs {
            offset: None,
            query: None,
            near_latitude: Some(36.8),
            near_longitude: None,
            within_km: None,
            limit: None,
        };
        let failure = origin(&only_latitude).expect_err("half a coordinate is not a location");
        assert!(failure.to_string().contains("together"), "{failure}");

        let only_longitude = FindArgs {
            near_latitude: None,
            near_longitude: Some(10.2),
            ..only_latitude
        };
        assert!(origin(&only_longitude).is_err());
    }

    fn args_near(lat: Option<f64>, lon: Option<f64>, km: Option<f64>) -> FindArgs {
        FindArgs {
            query: None,
            near_latitude: lat,
            near_longitude: lon,
            within_km: km,
            limit: None,
            offset: None,
        }
    }

    /// #284: the ranges were schema attributes a client may ignore; they are enforced.
    #[test]
    fn out_of_range_coordinates_and_radius_are_invalid_arguments() {
        for (args, said) in [
            (args_near(Some(100.0), Some(10.0), None), "near_latitude"),
            (args_near(Some(-91.0), Some(10.0), None), "near_latitude"),
            (args_near(Some(36.8), Some(181.0), None), "near_longitude"),
            (args_near(Some(f64::NAN), Some(10.0), None), "near_latitude"),
            (args_near(Some(36.8), Some(10.0), Some(-1.0)), "within_km"),
            (
                args_near(Some(36.8), Some(10.0), Some(f64::INFINITY)),
                "within_km",
            ),
        ] {
            let failure = origin(&args).expect_err("refused");
            assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
            assert!(failure.to_string().contains(said), "{said}: {failure}");
        }
        assert_eq!(
            origin(&args_near(Some(36.8), Some(10.2), Some(0.0))).unwrap(),
            Some((36.8, 10.2))
        );
    }

    #[test]
    fn a_radius_without_a_point_is_refused_not_ignored() {
        let failure = origin(&args_near(None, None, Some(10.0))).expect_err("refused");
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
        assert!(failure.to_string().contains("within_km"), "{failure}");
    }

    /// #284: a component left out is refused, never shifted into its neighbour's place.
    #[test]
    fn a_garbled_dms_component_is_refused_rather_than_shifted() {
        // Minutes omitted: the seconds used to be read as minutes (10.4655 for 10.0077).
        assert_eq!(parse_dms("36°'3.9\"N"), None);
        assert_eq!(parse_dms("10°'27.93\"E"), None);
        // Unparseable, empty or out-of-range components.
        assert_eq!(parse_dms("36°x'3.9\"N"), None);
        assert_eq!(parse_dms("36°55'\"N"), None);
        assert_eq!(parse_dms("36°75'3.9\"N"), None);
        assert_eq!(parse_dms("36°55'61\"N"), None);
        // Symbols out of order, a prefixed letter, two letters, a foreign letter.
        assert_eq!(parse_dms("36'55°3\""), None);
        assert_eq!(parse_dms("N36°55'3.9\""), None);
        assert_eq!(parse_dms("36°55'3.9\"NE"), None);
        assert_eq!(parse_dms("36°55'3.9\"X"), None);
        assert_eq!(parse_dms("36°55'3.9\"1°"), None);
        assert_eq!(parse_dms("36°55'3.9\"'"), None);
        // Valid cells parse to the same values as before.
        assert!((parse_dms("36°55'3.90\"N").unwrap() - 36.9183).abs() < 0.001);
        assert!((parse_dms("10° 9'27.93\"E").unwrap() - 10.1577).abs() < 0.001);
        assert!((parse_dms("36°55'3.9").unwrap() - 36.9177).abs() < 0.001);
        assert!(parse_dms("36°55'3.90\"S").unwrap() < 0.0);
        // A space before the hemisphere letter was accepted before and still is.
        assert!((parse_dms("36° 55' 3.90\" N").unwrap() - 36.9183).abs() < 0.001);
        assert!(parse_dms("10°17'7.12\"O").unwrap() < 0.0);
        // Through the cell reader, a refused cell has no coordinate.
        assert_eq!(coordinate(Some(&serde_json::json!("36°'3.9\"N"))), None);
    }

    #[test]
    fn both_halves_or_neither_are_accepted() {
        let neither = FindArgs {
            offset: None,
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: None,
        };
        assert_eq!(origin(&neither).unwrap(), None);

        let both = FindArgs {
            near_latitude: Some(36.8),
            near_longitude: Some(10.2),
            ..neither
        };
        assert_eq!(origin(&both).unwrap(), Some((36.8, 10.2)));
    }

    /// Every pinned resource must fit inside the ceiling, on every map.
    ///
    /// The defect this replaces was not a coding error. It was a constant whose
    /// justification — *"the largest pinned resource has 929 rows"* — was true when
    /// written and stopped being true when a second portal's map was pointed at the
    /// same function, with nothing in the tree able to notice. `find_transport_stops`
    /// then read 2,137 of 10,902 stops and said nothing.
    ///
    /// So the relationship between the maps and the ceiling is asserted rather than
    /// commented. Adding an `ONS` resource with 30,000 rows now fails here, at
    /// `cargo test`, instead of shipping and quietly caveating a fifth of an answer.
    ///
    /// Reaching the ceiling is still handled — the caveat is real and the live suite
    /// exercises it — but it is a runtime backstop against a portal that *grew*, not a
    /// budget the maps are allowed to be written past.
    #[test]
    fn no_pinned_resource_declares_more_rows_than_one_read_will_take() {
        let maps = [
            ("openculture", ResourceMap::openculture()),
            ("transport", ResourceMap::transport()),
        ];
        let ceiling = u64::from(MAX_ROWS_PER_RESOURCE);
        let mut checked = 0_usize;

        for (name, map) in maps {
            let map = map.unwrap_or_else(|e| panic!("the {name} map must parse: {e}"));
            for resource in &map.resources {
                checked += 1;
                assert!(
                    resource.rows_when_surveyed <= ceiling,
                    "{name}: `{}` declares {} rows, past the {ceiling}-row ceiling. \
                     Either raise MAX_ROWS_PER_RESOURCE deliberately — and say what \
                     that costs the portal in requests — or accept that this resource \
                     is read in part and record why.",
                    resource.dataset,
                    resource.rows_when_surveyed
                );
            }
        }

        // A map that stopped parsing, or a collection that emptied, would make every
        // assertion above vacuously true.
        assert!(
            checked >= 14,
            "only {checked} pinned resources were checked"
        );
    }

    /// A loopback DataStore portal holding `count` stops in one resource, and a map that
    /// pins it, last validated on `validated`.
    async fn stops_portal(count: u32, validated: &str) -> (Arc<CkanClient>, ResourceMap) {
        let records: Vec<serde_json::Value> = (0..count)
            .map(|i| {
                serde_json::json!({
                    "_id": i + 1,
                    "nom": format!("Arrêt {i:03}"),
                    "lat": 36.8 + f64::from(i) * 0.0001,
                    "lon": 10.18,
                })
            })
            .collect();
        stops_portal_holding(records, validated).await
    }

    /// The same, holding exactly `records`, in the order given.
    async fn stops_portal_holding(
        records: Vec<serde_json::Value>,
        validated: &str,
    ) -> (Arc<CkanClient>, ResourceMap) {
        let (client, map, _) = counted_stops_portal(records, validated).await;
        (client, map)
    }

    /// The same, and the count of requests the portal has answered.
    async fn counted_stops_portal(
        records: Vec<serde_json::Value>,
        validated: &str,
    ) -> (
        Arc<CkanClient>,
        ResourceMap,
        Arc<std::sync::atomic::AtomicUsize>,
    ) {
        let count = records.len() as u32;
        let body = serde_json::json!({
            "success": true,
            "result": {
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "nom", "type": "text" },
                    { "id": "lat", "type": "numeric" },
                    { "id": "lon", "type": "numeric" },
                ],
                "records": records,
                "total": count,
            },
        });
        let (base, requests) = crate::server::tests::routing_portal_counted(vec![(
            "datastore_search",
            body.to_string(),
        )])
        .await;
        let client = Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ));
        let map = ResourceMap {
            portal: "transport".to_owned(),
            surveyed: "2026-08-03".to_owned(),
            validated: validated.to_owned(),
            resources: vec![crate::resource_map::MappedResource {
                collection: "stops".to_owned(),
                dataset: "stops".to_owned(),
                resource_id: "c7b11fad-3da8-4f67-a8da-c7ef33cd1233".to_owned(),
                title: "Stops".to_owned(),
                rows_when_surveyed: u64::from(count),
                columns: [("name", "nom"), ("latitude", "lat"), ("longitude", "lon")]
                    .into_iter()
                    .map(|(field, column)| (field.to_owned(), column.to_owned()))
                    .collect(),
                map_file: "test.toml".to_owned(),
            }],
        };
        (client, map, requests)
    }

    /// #205: a pinned resource the portal refuses is told apart, by one `resource_show`
    /// after the refusal, as withdrawn or as no longer a DataStore table, and each is a
    /// drift signal; a refusal that is neither (an outage) is not.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_refused_pinned_resource_is_a_drift_signal_of_the_right_kind() {
        let refusal = serde_json::json!({
            "success": false,
            "error": { "__type": "Not Found Error", "message": "Resource was not found." },
        })
        .to_string();
        let args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: None,
            offset: None,
        };
        for (shown, expected_signals) in [
            // The resource is gone.
            (refusal.clone(), 1_u64),
            // The resource is there and is a plain file now.
            (
                serde_json::json!({ "success": true, "result": {
                    "id": "c7b11fad-3da8-4f67-a8da-c7ef33cd1233", "datastore_active": false
                }})
                .to_string(),
                1,
            ),
            // The resource is there and still a table: whatever refused the rows, it is
            // not something this check can name.
            (
                serde_json::json!({ "success": true, "result": {
                    "id": "c7b11fad-3da8-4f67-a8da-c7ef33cd1233", "datastore_active": true
                }})
                .to_string(),
                0,
            ),
        ] {
            let (_, map, _) = counted_stops_portal(Vec::new(), "2999-01-01").await;
            let base = crate::server::tests::routing_portal(vec![
                ("resource_show", shown),
                ("datastore_search", refusal.clone()),
            ])
            .await;
            let client = Arc::new(crate::server::tests::loopback_client_with(
                &base,
                tn_ckan_client::Capabilities {
                    datastore: true,
                    ..tn_ckan_client::Capabilities::default()
                },
            ));
            let metrics = Arc::new(tn_observability::Metrics::new());
            let cache = listing_cache().counted_in(Arc::clone(&metrics));
            let _ = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &cache,
            )
            .await;
            assert_eq!(
                metrics.snapshot().drift_signals,
                expected_signals,
                "after a refusal and `resource_show` = {base}"
            );
        }
    }

    /// #157: following `next_offset` through a three-page listing reads the portal once.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_listing_paged_three_times_is_read_from_the_portal_once() {
        let records: Vec<serde_json::Value> = (0..250)
            .map(|i| {
                serde_json::json!({
                    "_id": i + 1,
                    "nom": format!("Arrêt {i:03}"),
                    "lat": 36.8 + f64::from(i) * 0.0001,
                    "lon": 10.18,
                })
            })
            .collect();
        let (client, map, requests) = counted_stops_portal(records, "2999-01-01").await;
        let cache = listing_cache();
        let mut args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(100),
            offset: None,
        };
        let mut seen = 0;
        let mut pages = 0;
        loop {
            let found = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &cache,
            )
            .await
            .expect("a page");
            seen += found.data.places.len();
            pages += 1;
            match found.data.next_offset {
                Some(next) => args.offset = Some(next),
                None => break,
            }
        }
        assert_eq!((pages, seen), (3, 250));
        // One resource of 250 rows is one request. Three pages read it once, not three times.
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// Callers that arrive together share one read (single-flight), whatever they ask.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn simultaneous_callers_share_one_read_of_the_listing() {
        let (client, map, requests) = counted_stops_portal(
            (0..5)
                .map(|i| {
                    serde_json::json!({
                        "_id": i + 1, "nom": format!("Arrêt {i}"), "lat": 36.8, "lon": 10.18,
                    })
                })
                .collect(),
            "2999-01-01",
        )
        .await;
        let cache = listing_cache();
        let ask = |query: &str| FindArgs {
            query: Some(query.to_owned()),
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(10),
            offset: None,
        };
        let (a, b, c) = (ask("Arrêt 1"), ask("Arrêt 2"), ask("Arrêt 3"));
        let (a, b, c) = tokio::join!(
            find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &a,
                &cache
            ),
            find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &b,
                &cache
            ),
            find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &c,
                &cache
            ),
        );
        for answer in [a, b, c] {
            assert_eq!(answer.expect("an answer").data.matched, 1);
        }
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// A different query is a different page of the same held listing, not a new read,
    /// and a listing that was read only in part is not held.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_filter_changes_the_page_not_the_read_and_a_short_read_is_not_held() {
        let (client, map, requests) = counted_stops_portal(
            (0..5)
                .map(|i| {
                    serde_json::json!({
                        "_id": i + 1, "nom": format!("Arrêt {i}"), "lat": 36.8, "lon": 10.18,
                    })
                })
                .collect(),
            "2999-01-01",
        )
        .await;
        let cache = listing_cache();
        let ask = |query: Option<&str>| FindArgs {
            query: query.map(str::to_owned),
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(10),
            offset: None,
        };
        for query in [None, Some("Arrêt 3"), Some("arret 4")] {
            find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &ask(query),
                &cache,
            )
            .await
            .expect("an answer");
        }
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);

        // A map that names a column the portal does not serve reads nothing, and says so
        // every time: nothing is held for it.
        let mut drifted = map.clone();
        if let Some(resource) = drifted.resources.first_mut() {
            resource
                .columns
                .insert("name".to_owned(), "absent".to_owned());
        }
        let cache = listing_cache();
        let before = requests.load(std::sync::atomic::Ordering::SeqCst);
        for _ in 0..2 {
            find_in(
                &client,
                &drifted,
                crate::PortalId::Transport,
                "stops",
                &ask(None),
                &cache,
            )
            .await
            .expect("an answer");
        }
        assert_eq!(
            requests.load(std::sync::atomic::Ordering::SeqCst) - before,
            2,
            "a read with an unavailable resource must be repeated, not held"
        );
    }

    /// #158: rows the read drops are counted, by reason, in the result.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn dropped_rows_are_counted_with_their_reasons() {
        let row = |id: u32, name: serde_json::Value, lat: serde_json::Value, lon: f64| serde_json::json!({ "_id": id, "nom": name, "lat": lat, "lon": lon });
        let records = vec![
            row(1, "Arrêt un".into(), 36.8.into(), 10.18),
            row(2, "Arrêt deux".into(), 36.81.into(), 10.18),
            row(3, "".into(), 36.8.into(), 10.18),
            row(4, serde_json::Value::Null, 36.8.into(), 10.18),
            row(5, "Arrêt cinq".into(), "pas un nombre".into(), 10.18),
            row(6, "Arrêt six".into(), serde_json::Value::Null, 10.18),
            row(7, "Arrêt sept".into(), 36.8.into(), 110.18),
            row(8, "Arrêt huit".into(), 0.0.into(), 0.0),
            row(9, "Arrêt neuf".into(), 0.0.into(), 0.0),
        ];
        let (client, map) = stops_portal_holding(records, "2999-01-01").await;
        let args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(50),
            offset: None,
        };
        let found = find_in(
            &client,
            &map,
            crate::PortalId::Transport,
            "stops",
            &args,
            &listing_cache(),
        )
        .await
        .expect("an answer");
        assert_eq!(found.data.matched, 2);
        let note = found
            .caveats
            .iter()
            .find_map(|c| match c {
                Caveat::PartialCoverage { detail } if detail.contains("left out") => {
                    Some(detail.clone())
                }
                _ => None,
            })
            .expect("a caveat naming the dropped rows");
        assert!(note.contains("7 row(s)"), "{note}");
        assert!(note.contains("2 with no usable name"), "{note}");
        assert!(note.contains("2 with no usable coordinates"), "{note}");
        assert!(
            note.contains("3 with coordinates outside Tunisia"),
            "{note}"
        );
        assert!(note.contains("`stops`"), "{note}");
    }

    /// A listing with nothing dropped says nothing of dropped rows.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_listing_that_drops_nothing_says_nothing_of_it() {
        let (client, map) = stops_portal(3, "2999-01-01").await;
        let args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(50),
            offset: None,
        };
        let found = find_in(
            &client,
            &map,
            crate::PortalId::Transport,
            "stops",
            &args,
            &listing_cache(),
        )
        .await
        .expect("an answer");
        assert!(!found.caveats.iter().any(|c| matches!(
            c,
            Caveat::PartialCoverage { detail } if detail.contains("left out")
        )));
    }

    /// Every answer says when its map was last checked, and an answer from a map a month
    /// unchecked says how old it is (TOOL-26). Transport's map was last validated on
    /// 2026-10-05, the last week its portal answered, and its answers said nothing of it.
    ///
    /// Stood on a chosen day, so the boundary itself is tested: thirty days old is fresh,
    /// thirty-one is not, and a date after today is not "fresh" either (review TEST-07,
    /// CORR-08). The test used a date in 2999 for "fresh", which took the future-date path
    /// and never reached the threshold.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_answer_says_when_its_map_was_last_checked() {
        let args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(5),
            offset: None,
        };
        let note = |found: &ResultEnvelope<Places>| {
            found.caveats.iter().find_map(|caveat| match caveat {
                Caveat::PartialCoverage { detail }
                    if detail.contains("checked against the portal") =>
                {
                    Some(detail.clone())
                }
                _ => None,
            })
        };
        let validated = tn_http::iso_date_to_days("2026-10-05").expect("a date");
        let (client, map) = stops_portal(3, "2026-10-05").await;
        let on = |day: u64| {
            let (client, map, args) = (client.clone(), map.clone(), &args);
            let cache = listing_cache();
            async move {
                find_in_on(
                    &client,
                    &map,
                    crate::PortalId::Transport,
                    "stops",
                    args,
                    &cache,
                    day,
                )
                .await
                .expect("the stops answer")
            }
        };

        let same_day = on(validated).await;
        assert_eq!(same_day.data.map_validated_at, "2026-10-05");
        assert_eq!(
            note(&same_day),
            None,
            "a map checked today was called stale"
        );
        assert_eq!(
            note(&on(validated + 30).await),
            None,
            "thirty days is still fresh"
        );
        let late = note(&on(validated + 31).await).expect("thirty-one days is not fresh");
        assert!(late.contains("31 days ago"), "{late}");
        let future = note(&on(validated - 1).await).expect("a date not yet reached");
        assert!(future.contains("has not come yet"), "{future}");
    }

    /// A listing longer than one page is read whole by following `next_offset`, with
    /// nothing seen twice and nothing missed (TOOL-20). Before, 200 was the most any call
    /// could return, against 10,902 transport stops, and nothing reached the rest.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_long_listing_pages_through_without_overlap() {
        let (client, map) = stops_portal(250, "2999-01-01").await;
        let mut seen = Vec::new();
        let mut offset = None;
        let mut calls = 0;
        loop {
            let args = FindArgs {
                query: None,
                near_latitude: None,
                near_longitude: None,
                within_km: None,
                limit: Some(100),
                offset,
            };
            let found = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &listing_cache(),
            )
            .await
            .expect("the stops answer");
            calls += 1;
            assert_eq!(found.data.matched, 250, "matched counts the whole listing");
            // Named, so a `source_dataset` is not read against the national catalog (review
            // API-07).
            assert_eq!(found.data.portal, crate::PortalId::Transport.as_str());
            seen.extend(found.data.places.iter().map(|p| p.name.clone()));
            match found.data.next_offset {
                Some(next) => offset = Some(next),
                None => break,
            }
            assert!(calls < 10, "next_offset never ran out");
        }
        assert_eq!(calls, 3, "250 places at 100 a page is three pages");
        assert_eq!(seen.len(), 250, "a place was missed or repeated");
        let distinct: std::collections::BTreeSet<&String> = seen.iter().collect();
        assert_eq!(distinct.len(), 250, "a place came back on two pages");

        // Past the last place is the caller's mistake, not an empty listing.
        let args = FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(100),
            offset: Some(250),
        };
        let past = find_in(
            &client,
            &map,
            crate::PortalId::Transport,
            "stops",
            &args,
            &listing_cache(),
        )
        .await
        .expect_err("an offset past the end");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
    }

    /// The same rows come out in the same order whatever order the portal sends them in,
    /// including places that share a name (review CORR-01). Sorted by name alone, two
    /// stops called `Bab Saadoun` kept the portal's order, which no request fixes, and a
    /// page boundary between them could show one twice and the other never.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn places_that_share_a_name_sort_the_same_way_every_time() {
        let rows: Vec<serde_json::Value> = (0..12_u32)
            .map(|i| {
                serde_json::json!({
                    "_id": i + 1,
                    "nom": if i % 3 == 0 { "Bab Saadoun".to_owned() } else { format!("Arrêt {i:02}") },
                    // Two stops at each point, so distances tie as well as names.
                    "lat": 36.8 + f64::from(i / 2) * 0.001,
                    "lon": 10.18,
                })
            })
            .collect();
        let mut reversed = rows.clone();
        reversed.reverse();
        let order = |found: ResultEnvelope<Places>| -> Vec<(String, String)> {
            found
                .data
                .places
                .into_iter()
                .map(|p| (p.name, format!("{:.4}", p.latitude)))
                .collect()
        };
        let mut answers = Vec::new();
        for (records, near) in [
            (rows.clone(), None),
            (reversed.clone(), None),
            (rows, Some((36.8, 10.18))),
            (reversed, Some((36.8, 10.18))),
        ] {
            let (client, map) = stops_portal_holding(records, "2999-01-01").await;
            let args = FindArgs {
                query: None,
                near_latitude: near.map(|(lat, _)| lat),
                near_longitude: near.map(|(_, lon)| lon),
                // A radius without a point is refused (#284), so only with one.
                within_km: near.map(|_| 50.0),
                limit: Some(100),
                offset: None,
            };
            let found = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &listing_cache(),
            )
            .await
            .expect("the stops answer");
            answers.push(order(found));
        }
        let [by_name, by_name_reversed, by_distance, by_distance_reversed] = answers.as_slice()
        else {
            panic!("four answers were asked for");
        };
        assert_eq!(
            by_name, by_name_reversed,
            "by name, the portal's order leaked through"
        );
        assert_eq!(
            by_distance, by_distance_reversed,
            "by distance, the portal's order leaked through"
        );
    }

    /// #184: a lookup with a point declares `distance_km` as calculated and the rows as
    /// merged; a lookup without one declares the rows only, because no distance is there.
    #[tokio::test]
    async fn place_results_declare_their_calculated_and_merged_fields() {
        let rows: Vec<serde_json::Value> = (0..3)
            .map(|i| {
                serde_json::json!({
                    "nom": format!("Arrêt {i}"),
                    "lat": 36.8 + f64::from(i) * 0.001,
                    "lon": 10.18,
                })
            })
            .collect();
        for (near, expected) in [
            (None, vec![("places[]", "merged")]),
            (
                Some((36.8, 10.18)),
                vec![
                    ("places[]", "merged"),
                    ("places[].distance_km", "calculated"),
                ],
            ),
        ] {
            let (client, map) = stops_portal_holding(rows.clone(), "2999-01-01").await;
            let args = FindArgs {
                query: None,
                near_latitude: near.map(|(lat, _)| lat),
                near_longitude: near.map(|(_, lon)| lon),
                within_km: None,
                limit: Some(10),
                offset: None,
            };
            let found = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &listing_cache(),
            )
            .await
            .expect("the stops answer");
            let json = serde_json::to_value(&found).expect("serialises");
            let declared: Vec<(String, String)> = json
                .get("field_classes")
                .and_then(serde_json::Value::as_array)
                .expect("field_classes is present")
                .iter()
                .map(|e| {
                    (
                        e["path"].as_str().expect("path").to_owned(),
                        e["class"].as_str().expect("class").to_owned(),
                    )
                })
                .collect();
            let expected: Vec<(String, String)> = expected
                .into_iter()
                .map(|(p, c)| (p.to_owned(), c.to_owned()))
                .collect();
            assert_eq!(declared, expected);
            let has_distance = found.data.places.iter().all(|p| p.distance_km.is_some());
            assert_eq!(has_distance, near.is_some());
        }
    }

    /// #234: a distance is rounded to two decimals of a kilometre, and is the only number
    /// this product rounds; a coordinate is returned as read.
    #[allow(clippy::indexing_slicing)] // indexes JSON the test just built
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_distance_is_rounded_to_hundredths_of_a_kilometre() {
        let rows: Vec<serde_json::Value> = (0..4)
            .map(|i| {
                serde_json::json!({
                    "nom": format!("Arrêt {i}"),
                    "lat": 36.8 + f64::from(i) * 0.00137,
                    "lon": 10.18,
                })
            })
            .collect();
        let (client, map) = stops_portal_holding(rows, "2999-01-01").await;
        let args = FindArgs {
            query: None,
            near_latitude: Some(36.8),
            near_longitude: Some(10.18),
            within_km: None,
            limit: Some(10),
            offset: None,
        };
        let found = find_in(
            &client,
            &map,
            crate::PortalId::Transport,
            "stops",
            &args,
            &listing_cache(),
        )
        .await
        .expect("an answer");
        let json = serde_json::to_value(&found).expect("serialises");
        let places = json["data"]["places"].as_array().expect("places");
        assert_eq!(places.len(), 4);
        for place in places {
            let km = place["distance_km"].as_f64().expect("a distance");
            assert!(
                (km * 100.0 - (km * 100.0).round()).abs() < 1e-9,
                "{km} is not a whole number of hundredths"
            );
        }
        // The coordinate is not rounded: 36.8 + 3 * 0.00137.
        let last = places.last().expect("a last place")["latitude"]
            .as_f64()
            .expect("latitude");
        assert!((last - (36.8 + 3.0 * 0.00137)).abs() < 1e-12, "{last}");
    }

    /// #203: a column the portal renames changes what the answer holds, never what the
    /// answer is made of. The keys of a place and the fields of the answer are named by
    /// this product; when the portal renames a mapped column the resource is not read
    /// and is reported in `resources_unavailable` with the column that moved. The page
    /// that lists which fields are which is `docs/04-ops-reference/TOOL-REFERENCE.md`,
    /// "Which fields the interface owns".
    #[allow(clippy::indexing_slicing)] // indexes JSON the test just built
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_renamed_upstream_column_changes_source_owned_values_only() {
        async fn answer(name_column: &str, venue_column: &str) -> serde_json::Value {
            let record = |i: u32| {
                let mut r = serde_json::Map::new();
                r.insert(name_column.to_owned(), format!("Arrêt {i}").into());
                r.insert(venue_column.to_owned(), "Tunis".into());
                r.insert("lat".to_owned(), (36.8 + f64::from(i) * 0.001).into());
                r.insert("lon".to_owned(), 10.18.into());
                serde_json::Value::Object(r)
            };
            let body = serde_json::json!({ "success": true, "result": {
                "fields": [
                    { "id": name_column, "type": "text" },
                    { "id": venue_column, "type": "text" },
                    { "id": "lat", "type": "numeric" },
                    { "id": "lon", "type": "numeric" },
                ],
                "records": [record(1), record(2)],
                "total": 2,
            }});
            let base =
                crate::server::tests::routing_portal(vec![("datastore_search", body.to_string())])
                    .await;
            let client = Arc::new(crate::server::tests::loopback_client_with(
                &base,
                tn_ckan_client::Capabilities {
                    datastore: true,
                    ..tn_ckan_client::Capabilities::default()
                },
            ));
            // The map is the pinned one: it names the columns as the portal spelled them
            // when the map was last checked.
            let map = ResourceMap {
                portal: "transport".to_owned(),
                surveyed: "2026-08-03".to_owned(),
                validated: "2999-01-01".to_owned(),
                resources: vec![crate::resource_map::MappedResource {
                    collection: "stops".to_owned(),
                    dataset: "stops".to_owned(),
                    resource_id: "c7b11fad-3da8-4f67-a8da-c7ef33cd1233".to_owned(),
                    title: "Stops".to_owned(),
                    rows_when_surveyed: 2,
                    columns: [
                        ("name", "nom"),
                        ("venue", "commune"),
                        ("latitude", "lat"),
                        ("longitude", "lon"),
                    ]
                    .into_iter()
                    .map(|(field, column)| (field.to_owned(), column.to_owned()))
                    .collect(),
                    map_file: "test.toml".to_owned(),
                }],
            };
            let args = FindArgs {
                query: None,
                near_latitude: None,
                near_longitude: None,
                within_km: None,
                limit: Some(10),
                offset: None,
            };
            let found = find_in(
                &client,
                &map,
                crate::PortalId::Transport,
                "stops",
                &args,
                &listing_cache(),
            )
            .await
            .expect("an answer");
            serde_json::to_value(&found).expect("serialises")
        }
        fn keys(value: &serde_json::Value) -> Vec<String> {
            value
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect()
        }

        let before = answer("nom", "commune").await;
        let place_keys = keys(&before["data"]["places"][0]);
        assert_eq!(before["data"]["places"][0]["venue"], "Tunis");
        assert_eq!(before["data"]["places"][0]["name"], "Arrêt 1");
        assert!(before["data"].get("resources_unavailable").is_none());

        // Any mapped column the portal renames makes the resource drifted: it is not read
        // (zero rows from it would look like "there are none") and it is reported
        // unavailable, naming the column that is gone or its new spelling, which is the drift signal.
        // The fields of the answer are the ones it always had, `resources_unavailable`
        // being the one that is left out when empty.
        let mut with_unavailable = keys(&before["data"]);
        with_unavailable.push("resources_unavailable".to_owned());
        with_unavailable.sort();
        for (name_column, venue_column, gone) in [
            ("nom", "ville", "the `venue` column `commune` is gone"),
            (
                "nom_arret",
                "commune",
                "the `name` column was `nom` and is now `nom_arret`",
            ),
        ] {
            let renamed = answer(name_column, venue_column).await;
            assert_eq!(keys(&renamed["data"]), with_unavailable);
            assert_eq!(renamed["data"]["matched"], 0);
            assert!(
                renamed["data"]["places"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
            );
            let unavailable = renamed["data"]["resources_unavailable"].to_string();
            assert!(
                unavailable.contains(gone),
                "the drift signal names the column: {unavailable}"
            );
        }
        // A place's keys (those it has a value for; an empty one is left out) were
        // fixed above, before any rename, and are this product's names.
        assert_eq!(
            place_keys,
            ["latitude", "longitude", "name", "source_dataset", "venue"]
        );
    }
}
