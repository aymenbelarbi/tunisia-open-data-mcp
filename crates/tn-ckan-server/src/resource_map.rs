//! The committed resource map, and checking it still matches the portal.
//!
//! `docs/06-runbooks/resource-map.md` sets four rules. Each shapes something here:
//!
//! | Rule | How |
//! |---|---|
//! | Never guess field names in production code | Every column in `resources/openculture.toml` was read from a live `datastore_search` |
//! | Keep raw and normalised names visible in the mapping file | The TOML is the source of truth and spells both out; nothing is derived at load time |
//! | Fail clearly when a mapped resource disappears | [`Validation`] reports it by name, and says which collection loses what |
//! | Keep the mapping file small and reviewable | Nine resources of the portal's eighty-seven, chosen because they answer "where is it and what is it called" |
//!
//! # Why the map is data and the resolver is a check
//!
//! [`crate::columns`] can work out which column is which. It would have been
//! tempting to skip the file and resolve everything at run time — but then the
//! mapping would exist only as inference, invisible to review, and a portal
//! change would alter behaviour with nothing to diff.
//!
//! So the file is authoritative and the resolver is the *validator*: when a
//! pinned column stops existing, the resolver looks at the live schema and says
//! what it probably became. That turns "the mapping broke" into "the mapping
//! broke, and `Lattitude` is now spelled `Latitude`", which is the difference
//! between a bug report and a fix.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::columns::Field;

/// The committed map for the culture portal.
///
/// Compiled in rather than read from disk: a binary that needs a companion file
/// beside it is a binary that fails half-installed, and this file is small
/// enough that shipping it costs nothing.
const OPENCULTURE_TOML: &str = include_str!("../resources/openculture.toml");
/// The transport portal's committed map.
const TRANSPORT_TOML: &str = include_str!("../resources/transport.toml");

/// One pinned resource and its column mapping.
#[derive(Debug, Clone, Deserialize)]
pub struct MappedResource {
    /// Which tool serves it — `sites` or `events`.
    pub collection: String,
    /// Dataset slug, for a human reading the file.
    pub dataset: String,
    /// The DataStore resource this maps.
    pub resource_id: String,
    /// Human title, as published.
    pub title: String,
    /// How many rows the survey saw.
    ///
    /// Not a constraint — row counts change legitimately. It is here so a
    /// reviewer can see the scale of what is pinned, and so a resource that
    /// drops from 929 rows to 3 is noticeable.
    pub rows_when_surveyed: u64,
    /// Normalised field name to the column the portal actually uses.
    ///
    /// Keyed by the normalised name so the file reads as *"the name column is
    /// called `Non_ de _ festivals`"*, which is the direction a reviewer
    /// checks it in.
    pub columns: BTreeMap<String, String>,
    /// The map file this resource was loaded from, e.g. `transport.toml`.
    ///
    /// Not in the TOML — stamped at load, because a resource cannot state which file it
    /// is in. It exists so [`Validation::describe`] can name the file an operator has to
    /// edit: that sentence said `resources/openculture.toml` unconditionally, and
    /// `find_transport_stops` validates five transport resources through the same
    /// function. A pinned transport resource vanishing told the operator to go and edit
    /// the culture portal's map, which does not mention it.
    #[serde(skip)]
    pub map_file: String,
}

impl MappedResource {
    /// The portal's column for a normalised field.
    #[must_use]
    pub fn column(&self, field: Field) -> Option<&str> {
        self.columns.get(field.as_str()).map(String::as_str)
    }

    /// Every field this resource maps, in a stable order.
    #[must_use]
    pub fn fields(&self) -> Vec<Field> {
        let mut found: Vec<Field> = self
            .columns
            .keys()
            .filter_map(|k| Field::parse(k))
            .collect();
        found.sort_unstable();
        found
    }
}

/// A whole portal's map.
#[derive(Debug, Clone, Deserialize)]
pub struct ResourceMap {
    /// Portal identifier, matching [`crate::PortalId::as_str`].
    pub portal: String,
    /// When the mapping was measured.
    pub surveyed: String,
    /// When every pinned resource last answered with the columns mapped here, checked
    /// live by `resource_map_live`: `YYYY-MM-DD`. Stamped by
    /// `scripts/stamp-resource-map.sh` after a passing run, and returned with every answer
    /// as `map_validated_at` (TOOL-26).
    pub validated: String,
    /// The pinned resources.
    #[serde(default, rename = "resource")]
    pub resources: Vec<MappedResource>,
}

/// The map could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum MapError {
    /// The TOML did not parse, or a required key was missing.
    #[error("resource map for {portal} is malformed: {detail}")]
    Malformed {
        /// Which portal's map.
        portal: &'static str,
        /// What was wrong.
        detail: String,
    },
    /// A mapping names a field the code does not know.
    #[error(
        "resource map for {portal}: resource {resource_id} maps unknown field `{field}`; \
         known fields are {known}",
        known = known_fields()
    )]
    UnknownField {
        /// Which portal's map.
        portal: &'static str,
        /// The offending resource.
        resource_id: String,
        /// The unknown key.
        field: String,
    },
}

/// The keys a map may use, as the unknown-field message lists them.
///
/// Built from [`Field::ALL`], not typed out: the message once named five fields while the
/// enum had eight, so a maintainer who mistyped `year` was told it did not exist.
fn known_fields() -> String {
    Field::ALL.map(Field::as_str).join(", ")
}

impl ResourceMap {
    /// Load the culture portal's map.
    ///
    /// # Errors
    ///
    /// [`MapError`] if the committed TOML is malformed or names a field this
    /// build does not know. Both are build-time mistakes that a test catches
    /// before a release, which is why they are errors rather than warnings.
    pub fn openculture() -> Result<Self, MapError> {
        let mut map: Self = toml::from_str(OPENCULTURE_TOML).map_err(|e| MapError::Malformed {
            portal: "openculture",
            detail: e.to_string(),
        })?;
        map.check_fields("openculture")?;
        map.check_validated("openculture")?;
        map.stamp_source("openculture.toml");
        Ok(map)
    }

    /// Load the transport portal's stop map.
    ///
    /// # Errors
    ///
    /// As [`Self::openculture`].
    pub fn transport() -> Result<Self, MapError> {
        let mut map: Self = toml::from_str(TRANSPORT_TOML).map_err(|e| MapError::Malformed {
            portal: "transport",
            detail: e.to_string(),
        })?;
        map.check_fields("transport")?;
        map.check_validated("transport")?;
        map.stamp_source("transport.toml");
        Ok(map)
    }

    /// Record which file every resource came from.
    ///
    /// One line at each of the two load sites rather than a field in the TOML: the file
    /// name is a property of *where the map is*, and asking each entry to repeat it would
    /// be the two-copies-of-one-fact shape this repository keeps removing.
    fn stamp_source(&mut self, file: &'static str) {
        for resource in &mut self.resources {
            resource.map_file = file.to_owned();
        }
    }

    /// Refuse a map whose validation date is not a real `YYYY-MM-DD` date: a typo would
    /// otherwise reach every answer as the day the map was last checked.
    fn check_validated(&self, portal: &'static str) -> Result<(), MapError> {
        if tn_http::iso_date_to_days(&self.validated).is_none() {
            return Err(MapError::Malformed {
                portal,
                detail: format!(
                    "`validated = {:?}` is not a YYYY-MM-DD date",
                    self.validated
                ),
            });
        }
        Ok(())
    }

    /// Days since this map was last validated, on `today` (days since 1970-01-01).
    ///
    /// `None` when the date is after `today`. That is not "checked today": a map stamped
    /// with a future date would otherwise stay "fresh" until the calendar caught up, so a
    /// caller treats `None` as unchecked (review CORR-08).
    #[must_use]
    pub fn days_since_validated(&self, today: u64) -> Option<u64> {
        today.checked_sub(tn_http::iso_date_to_days(&self.validated)?)
    }

    /// Refuse a mapping that names a field the code cannot use.
    ///
    /// A typo in the TOML would otherwise be silent: the entry would load, the
    /// field would never resolve, and the tool would quietly omit a column.
    fn check_fields(&self, portal: &'static str) -> Result<(), MapError> {
        for resource in &self.resources {
            for key in resource.columns.keys() {
                if Field::parse(key).is_none() {
                    return Err(MapError::UnknownField {
                        portal,
                        resource_id: resource.resource_id.clone(),
                        field: key.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Every resource in one collection, in file order.
    #[must_use]
    pub fn collection(&self, name: &str) -> Vec<&MappedResource> {
        self.resources
            .iter()
            .filter(|r| r.collection == name)
            .collect()
    }

    /// The collections this map defines, sorted.
    #[must_use]
    pub fn collections(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .resources
            .iter()
            .map(|r| r.collection.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Look one resource up by id.
    #[must_use]
    pub fn get(&self, resource_id: &str) -> Option<&MappedResource> {
        self.resources.iter().find(|r| r.resource_id == resource_id)
    }
}

/// What a pinned resource looks like against the portal today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceHealth {
    /// Every mapped column is still there.
    Intact,
    /// The resource itself is gone.
    ///
    /// The failure `docs/06-runbooks/resource-map.md` singles out. A tool must say this
    /// rather than return an empty list, which reads as "there are no museums".
    Missing,
    /// The resource exists but a mapped column does not.
    Drifted {
        /// Normalised field whose column vanished.
        field: Field,
        /// What the map expected.
        expected: String,
        /// What the resolver thinks it became, if it can tell.
        ///
        /// The whole reason the resolver survives into production: a rename
        /// from `Lattitude` to `Latitude` is a one-line fix once someone knows
        /// that is what happened.
        likely_now: Option<String>,
    },
}

impl ResourceHealth {
    /// Whether the mapping still works.
    #[must_use]
    pub const fn is_usable(&self) -> bool {
        matches!(self, Self::Intact)
    }
}

/// One resource's verdict.
#[derive(Debug, Clone)]
pub struct Validation {
    /// Which resource.
    pub resource_id: String,
    /// Its dataset slug, for the message.
    pub dataset: String,
    /// The map file it came from, so the remedy names the file to edit.
    pub map_file: String,
    /// What is wrong, if anything.
    pub health: ResourceHealth,
}

impl Validation {
    /// A sentence an operator can act on.
    #[must_use]
    pub fn describe(&self) -> String {
        match &self.health {
            ResourceHealth::Intact => format!("{} is intact", self.dataset),
            ResourceHealth::Missing => format!(
                "{} ({}) no longer exists on the portal; \
                 remove it from resources/{} or repoint it",
                self.dataset, self.resource_id, self.map_file
            ),
            ResourceHealth::Drifted {
                field,
                expected,
                likely_now,
            } => match likely_now {
                Some(now) => format!(
                    "{}: the `{}` column was `{expected}` and is now `{now}`; \
                     update resources/{}",
                    self.dataset,
                    field.as_str(),
                    self.map_file
                ),
                None => format!(
                    "{}: the `{}` column `{expected}` is gone and nothing obvious replaced it; \
                     re-survey this resource",
                    self.dataset,
                    field.as_str()
                ),
            },
        }
    }
}

/// Check one mapping against a resource's live column list.
///
/// `live` is `None` when the resource could not be fetched at all.
#[must_use]
pub fn validate(resource: &MappedResource, live: Option<&[String]>) -> Validation {
    let health = match live {
        None => ResourceHealth::Missing,
        Some(columns) => {
            // Fields in a fixed order, so a resource with two drifted columns
            // reports the same one every time rather than whichever the map
            // iterated first.
            resource
                .fields()
                .into_iter()
                .find_map(|field| {
                    let expected = resource.column(field)?;
                    if columns.iter().any(|c| c == expected) {
                        return None;
                    }
                    Some(ResourceHealth::Drifted {
                        field,
                        expected: expected.to_owned(),
                        likely_now: crate::columns::resolve(field, columns),
                    })
                })
                .unwrap_or(ResourceHealth::Intact)
        }
    };

    Validation {
        resource_id: resource.resource_id.clone(),
        dataset: resource.dataset.clone(),
        map_file: resource.map_file.clone(),
        health,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The survey the map was written from, so the two can be checked against
    /// each other without a network.
    const SURVEY: &str = include_str!("../../../fixtures/ckan/openculture_datastore_schemas.json");
    /// The transport survey, same shape.
    const TRANSPORT_SURVEY: &str =
        include_str!("../../../fixtures/ckan/transport_datastore_schemas.json");

    /// The first row of every pinned resource, with its columns: also of the two that the four
    /// words of the survey do not find.
    const FIRST_ROWS: &str =
        include_str!("../../../fixtures/ckan/openculture/first_rows_2026-12-25.json");

    fn live_columns(resource_id: &str) -> Option<Vec<String>> {
        columns_from(SURVEY, resource_id).or_else(|| {
            let parsed: serde_json::Value = serde_json::from_str(FIRST_ROWS).expect("parses");
            let columns = parsed.get("tables")?.get(resource_id)?.get("columns")?;
            serde_json::from_value(columns.clone()).ok()
        })
    }

    fn transport_columns(resource_id: &str) -> Option<Vec<String>> {
        columns_from(TRANSPORT_SURVEY, resource_id)
    }

    fn columns_from(survey: &str, resource_id: &str) -> Option<Vec<String>> {
        let parsed: serde_json::Value = serde_json::from_str(survey).expect("fixture parses");
        parsed
            .get("resources")?
            .as_array()?
            .iter()
            .find(|r| r.get("resource_id").and_then(|v| v.as_str()) == Some(resource_id))
            .and_then(|r| r.get("fields"))
            .and_then(|f| f.as_array())
            .map(|fields| {
                fields
                    .iter()
                    .filter_map(|f| f.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                    .collect()
            })
    }

    fn columns(list: &[&str]) -> Vec<String> {
        list.iter().map(|c| (*c).to_owned()).collect()
    }

    // ----------------------------------------------------------- the file

    #[test]
    fn the_committed_map_loads() {
        let map = ResourceMap::openculture().expect("the committed map must parse");
        assert_eq!(map.portal, "openculture");
        assert_eq!(map.surveyed, "2027-01-02");
        assert_eq!(map.resources.len(), 11, "the map should stay small");
    }

    #[test]
    fn it_defines_exactly_the_two_collections_the_tools_use() {
        let map = ResourceMap::openculture().unwrap();
        assert_eq!(map.collections(), ["events", "sites"]);
        assert_eq!(map.collection("sites").len(), 7);
        assert_eq!(map.collection("events").len(), 4);
    }

    #[test]
    fn every_pinned_resource_can_be_placed_on_a_map() {
        // The point of these eleven. A cultural venue with no coordinates is not
        // something either tool can answer with.
        for resource in &ResourceMap::openculture().unwrap().resources {
            assert!(
                resource.column(Field::Name).is_some(),
                "{} has no name column",
                resource.dataset
            );
            assert!(
                resource.column(Field::Latitude).is_some()
                    && resource.column(Field::Longitude).is_some(),
                "{} has no coordinates",
                resource.dataset
            );
        }
    }

    #[test]
    fn resource_ids_are_unique() {
        // Two entries for one resource would double every row it contributes.
        let map = ResourceMap::openculture().unwrap();
        let mut ids: Vec<&str> = map
            .resources
            .iter()
            .map(|r| r.resource_id.as_str())
            .collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "a resource is pinned twice");
    }

    #[test]
    fn the_map_records_the_portals_spelling_not_a_corrected_one() {
        // If someone "fixes" these while tidying, every query silently returns
        // nothing — the column really is called `Non_ de _ festivals`.
        let map = ResourceMap::openculture().unwrap();
        let nabeul = map.get("dffa2305-86b9-4edc-bcc3-7ae04905bccf").unwrap();
        assert_eq!(nabeul.column(Field::Name), Some("Non_ de _ festivals"));
        assert_eq!(nabeul.column(Field::Latitude), Some("Lattitude"));
        assert_eq!(nabeul.column(Field::Category), Some("Categoris"));

        let musees = map.get("649bd78e-95ed-4820-9a83-0b5ececce7ec").unwrap();
        assert_eq!(musees.column(Field::Name), Some("musse_name_f"));

        let tozeur = map.get("36447c3b-4cbb-4da0-852e-8afb9f1d1a02").unwrap();
        assert_eq!(tozeur.column(Field::Name), Some("المهرجان"));
        assert_eq!(tozeur.column(Field::Latitude), Some("Y"));
    }

    // --------------------------------------------- the map vs the survey

    #[test]
    fn every_mapped_column_exists_in_the_recorded_survey() {
        // The mapping and the evidence it was written from must agree. This is
        // the offline half of revalidation; `resource_map_live.rs` does the
        // same against the portal.
        let map = ResourceMap::openculture().unwrap();
        for resource in &map.resources {
            let live = live_columns(&resource.resource_id)
                .unwrap_or_else(|| panic!("{} is not in the survey", resource.dataset));
            let verdict = validate(resource, Some(&live));
            assert!(verdict.health.is_usable(), "{}", verdict.describe());
        }
    }

    // ------------------------------------------------------- transport

    #[test]
    fn the_transport_map_loads_and_names_one_collection() {
        let map = ResourceMap::transport().unwrap();
        assert_eq!(map.collections(), vec!["stops"]);
        assert_eq!(map.resources.len(), 5);
    }

    #[test]
    fn every_transport_column_exists_in_the_recorded_survey() {
        // Same offline revalidation as openculture. Written from
        // `fixtures/ckan/transport_datastore_schemas.json`, checked against it.
        let map = ResourceMap::transport().unwrap();
        for resource in &map.resources {
            let live = transport_columns(&resource.resource_id)
                .unwrap_or_else(|| panic!("{} is not in the transport survey", resource.dataset));
            let verdict = validate(resource, Some(&live));
            assert!(verdict.health.is_usable(), "{}", verdict.describe());
        }
    }

    #[test]
    fn the_transport_map_records_the_portals_spelling() {
        // `Non de station` is the metro resource's real column name — the same
        // `Nom`/`Non` typo the culture portal has. Correcting it here would
        // return zero metro stops and look like the metro has none.
        let map = ResourceMap::transport().unwrap();
        let metro = map
            .get("15e96c6e-fab4-4bec-8d7e-8b81515d4ac7")
            .expect("the metro resource");
        assert_eq!(metro.column(Field::Name), Some("Non de station"));
    }

    #[test]
    fn the_null_coordinate_resource_is_not_pinned() {
        // `cartographie-des-stations-sntri` has 319 rows and columns named
        // `stop-lat`/`stop-lon` — it passes every structural check — and every
        // coordinate in it is null. Pinning it would add 319 rows that vanish
        // silently at the bounds check.
        let map = ResourceMap::transport().unwrap();
        assert!(
            !map.resources
                .iter()
                .any(|r| r.dataset.contains("cartographie-des-stations-sntri")),
            "the null-coordinate resource is pinned; its rows would disappear without trace"
        );
    }

    #[test]
    fn the_pinned_stop_count_is_the_measured_one() {
        // 10,902 is what the tool reference and the tool description claim. Derived
        // here rather than retyped, so a resource added or removed without
        // updating the prose fails.
        let map = ResourceMap::transport().unwrap();
        let total: u64 = map.resources.iter().map(|r| r.rows_when_surveyed).sum();
        assert_eq!(
            total, 10_902,
            "the claimed stop total no longer matches the map"
        );
    }

    // ------------------------------------------------------- validation

    #[test]
    fn a_vanished_resource_is_reported_as_missing_not_as_empty() {
        // The rule `docs/06-runbooks/resource-map.md` singles out. Returning an empty
        // list here would read as "Tunisia has no classified monuments".
        let map = ResourceMap::openculture().unwrap();
        let monuments = map.get("f776cced-8bd4-410c-a464-079f57b5b1c9").unwrap();

        let verdict = validate(monuments, None);
        assert_eq!(verdict.health, ResourceHealth::Missing);
        assert!(verdict.describe().contains("no longer exists"));
        assert!(verdict.describe().contains("openculture.toml"));
    }

    #[test]
    fn a_renamed_column_is_reported_with_what_it_probably_became() {
        // The reason the resolver survives into production. `Lattitude` being
        // corrected to `Latitude` upstream is the likeliest drift on this
        // portal, and saying so turns a bug report into a one-line fix.
        let map = ResourceMap::openculture().unwrap();
        let nabeul = map.get("dffa2305-86b9-4edc-bcc3-7ae04905bccf").unwrap();

        let corrected = columns(&[
            "_id",
            "Non_ de _ festivals",
            "Categoris",
            "Espace",
            "Latitude", // was `Lattitude`
            "Longitude",
        ]);
        let verdict = validate(nabeul, Some(&corrected));

        let ResourceHealth::Drifted {
            field,
            expected,
            likely_now,
        } = &verdict.health
        else {
            panic!("expected drift, got {:?}", verdict.health);
        };
        assert_eq!(*field, Field::Latitude);
        assert_eq!(expected, "Lattitude");
        assert_eq!(likely_now.as_deref(), Some("Latitude"));
        assert!(
            verdict.describe().contains("is now `Latitude`"),
            "{}",
            verdict.describe()
        );
    }

    #[test]
    fn a_column_that_vanished_without_replacement_says_so() {
        // Distinct from a rename, and needs a different action: someone has to
        // look at the resource rather than edit one line.
        let map = ResourceMap::openculture().unwrap();
        let nabeul = map.get("dffa2305-86b9-4edc-bcc3-7ae04905bccf").unwrap();

        let stripped = columns(&["_id", "Non_ de _ festivals", "Espace"]);
        let verdict = validate(nabeul, Some(&stripped));

        let ResourceHealth::Drifted { likely_now, .. } = &verdict.health else {
            panic!("expected drift");
        };
        assert_eq!(*likely_now, None);
        assert!(
            verdict.describe().contains("re-survey"),
            "{}",
            verdict.describe()
        );
    }

    #[test]
    fn drift_is_reported_for_the_same_field_every_time() {
        // Two broken columns should not produce a different message on each
        // run; an operator comparing two reports needs them comparable.
        let map = ResourceMap::openculture().unwrap();
        let nabeul = map.get("dffa2305-86b9-4edc-bcc3-7ae04905bccf").unwrap();
        let broken = columns(&["_id", "Non_ de _ festivals"]);

        let first = validate(nabeul, Some(&broken));
        for _ in 0..10 {
            let again = validate(nabeul, Some(&broken));
            assert_eq!(format!("{:?}", first.health), format!("{:?}", again.health));
        }
    }

    #[test]
    fn an_unknown_field_name_in_the_map_is_refused() {
        // A typo like `latitide` would otherwise load fine and silently drop a
        // column from every result.
        let broken = r#"
            portal = "openculture"
            surveyed = "2026-08-03"
            validated = "2026-08-03"
            [[resource]]
            collection = "sites"
            dataset = "x"
            resource_id = "abc"
            title = "X"
            rows_when_surveyed = 1
            columns = { name = "N", latitide = "L" }
        "#;
        let map: ResourceMap = toml::from_str(broken).expect("parses as TOML");
        let err = map.check_fields("openculture").unwrap_err();
        assert!(matches!(err, MapError::UnknownField { .. }), "{err}");
        assert!(err.to_string().contains("latitide"), "{err}");
        // And it names what the valid keys are, so the fix does not need a
        // trip to the source.
        assert!(err.to_string().contains("longitude"), "{err}");
    }

    /// The message lists every field, and a new field cannot be added without it.
    ///
    /// The match below has no wildcard arm, so a new variant of `Field` stops this test
    /// compiling until it is counted here; the count is then compared with `Field::ALL`,
    /// which is what the message is built from.
    #[test]
    fn the_unknown_field_message_lists_every_field() {
        const fn fields_counted(field: Field) -> usize {
            match field {
                Field::Name
                | Field::NameFallback
                | Field::Latitude
                | Field::Longitude
                | Field::Venue
                | Field::Category
                | Field::Year
                | Field::Place => 8,
            }
        }
        assert_eq!(
            Field::ALL.len(),
            fields_counted(Field::Name),
            "Field::ALL does not hold every variant of Field"
        );
        let message = MapError::UnknownField {
            portal: "openculture",
            resource_id: "abc".to_owned(),
            field: "yaer".to_owned(),
        }
        .to_string();
        for field in Field::ALL {
            let key = field.as_str();
            assert!(
                message
                    .split("known fields are ")
                    .nth(1)
                    .is_some_and(|list| list.split(", ").any(|listed| listed == key)),
                "the unknown-field message does not list `{key}`: {message}"
            );
        }
    }

    #[test]
    fn a_malformed_map_names_the_portal() {
        let err = toml::from_str::<ResourceMap>("this is not toml = = =")
            .map_err(|e| MapError::Malformed {
                portal: "openculture",
                detail: e.to_string(),
            })
            .unwrap_err();
        assert!(err.to_string().contains("openculture"), "{err}");
    }

    /// The remedy must name the file the operator has to open.
    ///
    /// `describe()` said `resources/openculture.toml` unconditionally, and
    /// `find_transport_stops` validates five *transport* resources through the same
    /// function. So a pinned transport resource disappearing told the operator to go and
    /// edit a file that does not mention it — the one sentence in this module whose whole
    /// job is to be actionable.
    #[test]
    fn a_vanished_resource_names_its_own_map_file() {
        for (map, expected) in [
            (ResourceMap::openculture(), "openculture.toml"),
            (ResourceMap::transport(), "transport.toml"),
        ] {
            let map = map.expect("the map parses");
            let resource = map.resources.first().expect("the map has resources");
            assert_eq!(resource.map_file, expected);

            let gone = validate(resource, None).describe();
            assert!(
                gone.contains(&format!("resources/{expected}")),
                "a vanished {expected} resource pointed at the wrong file: {gone}"
            );

            // And the drift arm, which carried the same hardcoded name.
            let drifted = validate(
                resource,
                Some(&["not_a_column_this_map_expects".to_owned()]),
            )
            .describe();
            assert!(
                drifted.contains(&format!("resources/{expected}")) || drifted.contains("re-survey"),
                "a drifted {expected} resource pointed at the wrong file: {drifted}"
            );
        }
    }

    /// Every committed map carries the date it was last checked against its portal, and
    /// a map without one, or with one that is not a date, does not load (TOOL-26).
    #[test]
    fn every_map_says_when_it_was_last_validated() {
        for map in [
            ResourceMap::openculture().expect("the culture map loads"),
            ResourceMap::transport().expect("the transport map loads"),
        ] {
            let days = tn_http::iso_date_to_days(&map.validated);
            assert!(
                days.is_some(),
                "{}: `validated = {:?}`",
                map.portal,
                map.validated
            );
            // Not before the map was written.
            assert!(
                days >= tn_http::iso_date_to_days(&map.surveyed),
                "{} was validated before it was surveyed",
                map.portal
            );
        }

        let undated = OPENCULTURE_TOML
            .lines()
            .filter(|line| !line.starts_with("validated = "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            toml::from_str::<ResourceMap>(&undated).is_err(),
            "a map with no `validated` date loaded"
        );

        let mut misdated: ResourceMap = toml::from_str(OPENCULTURE_TOML).unwrap();
        for wrong in ["2026-13-01", "2026-02-30", "11/12/2026", "2026-12-11 "] {
            misdated.validated = wrong.to_owned();
            assert!(
                matches!(
                    misdated.check_validated("openculture"),
                    Err(MapError::Malformed { .. })
                ),
                "`{wrong}` was taken as a date"
            );
        }
    }

    #[test]
    fn the_age_of_a_map_is_counted_in_days() {
        let mut map: ResourceMap = toml::from_str(OPENCULTURE_TOML).unwrap();
        map.validated = "2026-10-05".to_owned();
        let today = tn_http::iso_date_to_days("2026-12-11").unwrap();
        assert_eq!(map.days_since_validated(today), Some(67));
        // A date the clock has not reached is not an age.
        map.validated = "2027-01-01".to_owned();
        assert_eq!(map.days_since_validated(today), None);
    }
}
