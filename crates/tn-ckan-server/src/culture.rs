//! Cultural sites and events, from the pinned resources.
//!
//! # What these tools add over `search_tunisian_open_data`
//!
//! The generic search returns *datasets*. Someone asking "which museums are
//! near Sousse" does not want a dataset called
//! `geolocalisation-musees-sites-sousse-fr`; they want the museums. Getting
//! from one to the other means knowing which resource holds the rows, which
//! column is the name, and that the latitude column is spelled `lattitude`.
//!
//! That knowledge lives in `resources/openculture.toml`, measured rather than
//! guessed. These two tools are what it is for.
//!
//! # Why two tools and not one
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

use rmcp::handler::server::wrapper::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_ckan_client::CkanClient;
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::columns::Field;
use crate::resource_map::{MappedResource, ResourceMap, validate};

/// How many rows to pull from each pinned resource.
///
/// The largest pinned resource has 929 rows and the whole map is 1,519, so this
/// reads everything rather than paging. Fetching the lot once and filtering
/// locally is fewer requests to a portal that 503s than paging would be.
const ROWS_PER_RESOURCE: u32 = 1_000;

/// The result window shared by both tools.
///
/// 200 covers the largest pinned resource's 929 rows only in part, which is the
/// point: a caller asking "what museums are near here" wants the nearest few,
/// and the ordering already puts those first.
const FOUND: Window = Window::new(50, 200);

/// Arguments shared by both tools.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindArgs {
    /// Substring to match against the name, case- and accent-insensitively.
    ///
    /// Omit to list everything. Matching is substring rather than exact
    /// because these names are free text — `Musée national du Bardo` will not
    /// be typed the way it is stored.
    #[serde(default)]
    pub query: Option<String>,
    /// Latitude of a point to search near, in decimal degrees.
    ///
    /// Both `near_latitude` and `near_longitude` must be given, or neither.
    #[serde(default)]
    pub near_latitude: Option<f64>,
    /// Longitude of a point to search near, in decimal degrees.
    #[serde(default)]
    pub near_longitude: Option<f64>,
    /// How far from that point to look, in kilometres. Defaults to 25.
    #[serde(default)]
    pub within_km: Option<f64>,
    /// How many results to return, 1–200. Defaults to 50.
    #[serde(default)]
    pub limit: Option<u32>,
}

/// One placed row: a named thing with coordinates.
///
/// Culture and transport share this because the shape is genuinely the same —
/// a name, a point, an optional venue and category, and the dataset it came
/// from. The geo handling underneath (DMS parsing, Tunisia bounds, haversine
/// ordering) is worth having once rather than twice.
#[derive(Debug, Clone, Serialize, JsonSchema)]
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

/// What a find tool returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Places {
    /// Which collection was searched.
    pub collection: String,
    /// Rows matching, nearest first when a point was given.
    pub places: Vec<Place>,
    /// How many matched before the limit was applied.
    pub matched: usize,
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
            if let Ok(decimal) = text.replace(',', ".").parse::<f64>() {
                return Some(decimal);
            }
            parse_dms(text)
        }
        _ => None,
    }
}

/// Parse `36°55'3.90"N` into decimal degrees.
///
/// Tolerant of the spacing this portal uses — `10° 9'27.93"E` has a space after
/// the degree sign — and of a missing seconds or minutes part. The hemisphere
/// letter is honoured when present: `S` and `W` negate. Tunisia is north and
/// east, so a `S` here would be an error rather than a place, but negating
/// correctly means such a row fails the bounds check instead of landing at a
/// mirrored position.
fn parse_dms(text: &str) -> Option<f64> {
    // Split on the symbols rather than a regex: the parts are always in the
    // order degrees, minutes, seconds, and a stray symbol yields an empty
    // field which parses as zero rather than corrupting the result.
    let negative = text
        .chars()
        .last()
        .is_some_and(|c| matches!(c, 'S' | 's' | 'W' | 'w' | 'O' | 'o'));

    let digits: Vec<f64> = text
        .split(['°', '\'', '"', '\u{2032}', '\u{2033}'])
        .map(str::trim)
        .map(|part| {
            part.trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .trim()
                .replace(',', ".")
        })
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<f64>().ok())
        .collect();

    let degrees = *digits.first()?;
    let minutes = digits.get(1).copied().unwrap_or(0.0);
    let seconds = digits.get(2).copied().unwrap_or(0.0);

    // A DMS string with no degree symbol would already have parsed as decimal
    // above, so reaching here with one part means the symbols were present.
    let decimal = degrees.abs() + minutes / 60.0 + seconds / 3600.0;
    let signed = if negative || degrees < 0.0 {
        -decimal
    } else {
        decimal
    };
    Some(signed)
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
) -> Option<Place> {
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
        .or_else(|| text_at(resource.column(Field::NameFallback)))?;

    // Cleaned before the emptiness check rather than after: a "name" made
    // entirely of bidi overrides sanitises to nothing, and a blank name is a
    // skipped row, not a returned one.
    let name = clean.text(&raw_name);
    if name.trim().is_empty() {
        return None;
    }

    let latitude = coordinate(row.get(resource.column(Field::Latitude)?))?;
    let longitude = coordinate(row.get(resource.column(Field::Longitude)?))?;

    // Tunisia is roughly 30–38 N, 7–12 E. A coordinate outside that is a
    // transposed pair or a data-entry error, and plotting it would put a
    // Tunisian museum in the Indian Ocean.
    if !(29.0..=38.5).contains(&latitude) || !(6.0..=12.5).contains(&longitude) {
        tracing::debug!(
            resource = %resource.resource_id,
            latitude,
            longitude,
            "skipping a row whose coordinates fall outside Tunisia"
        );
        return None;
    }

    let text = |field: Field| text_at(resource.column(field));

    Some(Place {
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
/// [`ToolErrorKind::InvalidArguments`] when exactly one of the pair is present.
/// Ignoring the stray half would silently widen a radius search to the whole
/// country, which looks like a working answer.
fn origin(args: &FindArgs) -> Result<Option<(f64, f64)>, ToolFailure> {
    match (args.near_latitude, args.near_longitude) {
        (Some(latitude), Some(longitude)) => Ok(Some((latitude, longitude))),
        (Some(_), None) | (None, Some(_)) => Err(ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            "near_latitude and near_longitude must be given together",
        )
        .suggesting("Supply both, or neither to search the whole country.")),
        (None, None) => Ok(None),
    }
}

/// Read one collection and return the places matching `args`.
///
/// # Errors
///
/// Only when the resource map itself cannot load, which is a build-time fault.
/// A portal that will not answer for one resource is reported in
/// [`Places::resources_unavailable`], not raised — the other resources
/// still have answers.
pub async fn find_in(
    client: &Arc<CkanClient>,
    map: &ResourceMap,
    portal: crate::PortalId,
    collection: &str,
    args: &FindArgs,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let profile = crate::profile::PortalProfile::of(portal);

    let near = origin(args)?;
    let within_km = args.within_km.unwrap_or(25.0).max(0.0);
    let limit = FOUND.resolve_usize(args.limit);
    let needle = args.query.as_deref().map(fold);

    // Names, venues and categories are typed by whoever published the resource.
    // One sanitiser for the whole call, so a single dirty field anywhere in the
    // merged result is enough to raise the caveat at the end.
    let mut clean = Sanitiser::new(Budget::default());

    let mut places = Vec::new();
    let mut read = Vec::new();
    let mut unavailable = Vec::new();

    for resource in map.collection(collection) {
        let page = match client
            .datastore_search(&resource.resource_id, ROWS_PER_RESOURCE, 0)
            .await
        {
            Ok(page) => page,
            Err(e) => {
                // Reported, not absorbed. The caller needs to know their answer
                // is short by however many rows this resource holds.
                tracing::warn!(
                    resource = %resource.resource_id,
                    dataset = %resource.dataset,
                    error = %e,
                    "a pinned resource did not answer"
                );
                unavailable.push(validate(resource, None).describe());
                continue;
            }
        };

        // The columns the map expects, checked against what arrived. A resource
        // that answers with a different schema is drift, and returning zero
        // rows from it would look like "there are none".
        let live: Vec<String> = page.fields.iter().map(|f| f.id.clone()).collect();
        let verdict = validate(resource, Some(&live));
        if !verdict.health.is_usable() {
            tracing::warn!(dataset = %resource.dataset, "{}", verdict.describe());
            unavailable.push(verdict.describe());
            continue;
        }

        read.push(resource.dataset.clone());
        for row in &page.records {
            let Some(mut place) = place_from_row(row, resource, &mut clean) else {
                continue;
            };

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
    }

    // Nearest first when a point was given, otherwise by name — either way a
    // stable order, so paging and prompt caches behave.
    if near.is_some() {
        places.sort_by(|a, b| {
            a.distance_km
                .unwrap_or(f64::MAX)
                .total_cmp(&b.distance_km.unwrap_or(f64::MAX))
        });
    } else {
        places.sort_by(|a, b| fold(&a.name).cmp(&fold(&b.name)));
    }

    let matched = places.len();
    let truncated = matched > limit;
    places.truncate(limit);

    let mut envelope = ResultEnvelope::for_portal(
        Places {
            collection: collection.to_owned(),
            places,
            matched,
            resources_read: read,
            resources_unavailable: unavailable.clone(),
        },
        portal.as_str(),
        profile.base_url,
        tn_cache::Clock::now_unix(&tn_cache::SystemClock),
    );

    // Keyed on the portal, not hardcoded: openculture serves no HTTPS and
    // transport does, and saying "plaintext" about a portal that is not would
    // be as wrong as staying silent about one that is.
    if profile.is_plaintext() {
        envelope = envelope.with_caveat(Caveat::PlaintextTransport {
            host: profile.host().to_owned(),
        });
    }

    if truncated {
        envelope = envelope.with_caveat(Caveat::Truncated {
            returned: limit,
            limit,
        });
    }

    // Names, venues and categories are free text from a government portal.
    // Said always, because untrusted is the resting state of this data.
    envelope = envelope.with_caveat(Caveat::PortalSourcedText);
    // And this says the rarer, stronger thing: text actually had to be altered.
    if clean.changed() {
        envelope = envelope.with_caveat(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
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
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let map = ResourceMap::openculture()
        .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
    find_in(client, &map, crate::PortalId::Openculture, collection, args).await
}

/// Search the transport portal's pinned stop resources.
///
/// # Errors
///
/// As [`find_in`].
pub async fn find_transport(
    client: &Arc<CkanClient>,
    args: &FindArgs,
) -> Result<ResultEnvelope<Places>, ToolFailure> {
    let map = ResourceMap::transport()
        .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
    find_in(client, &map, crate::PortalId::Transport, "stops", args).await
}

/// [`find`], wrapped for a tool return.
///
/// # Errors
///
/// As [`find`].
pub(crate) async fn find_json(
    client: &Arc<CkanClient>,
    collection: &'static str,
    args: &FindArgs,
) -> Result<Json<ResultEnvelope<Places>>, ToolFailure> {
    find(client, collection, args).await.map(Json)
}

/// [`find_transport`], wrapped for a tool return.
///
/// # Errors
///
/// As [`find_transport`].
pub(crate) async fn find_transport_json(
    client: &Arc<CkanClient>,
    args: &FindArgs,
) -> Result<Json<ResultEnvelope<Places>>, ToolFailure> {
    find_transport(client, args).await.map(Json)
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
        super::place_from_row(row, resource, &mut Sanitiser::default())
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
        assert!(mapped.is_none());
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

    #[test]
    fn both_halves_or_neither_are_accepted() {
        let neither = FindArgs {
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
}
