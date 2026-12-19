//! CKAN data shapes.
//!
//! Two rules govern this module, both learned from measurement:
//!
//! 1. **Tolerate variance.** These types must deserialise across CKAN 2.5.3 (openculture
//!    until its upgrade to 2.11.7, by 2026-12-11), 2.9.7, 2.10.4 and 2.11.7 with different
//!    extension sets. Almost every field is optional with a default,
//!    and unrecognised fields are preserved rather than dropped.
//! 2. **Keep the raw payload.** The per-MCP specs require raw source fields to stay
//!    available alongside normalised ones, so every type carries an `extra` map.
//!
//! # Fields the original specs missed
//!
//! `ckanext-scheming` adds genuinely useful metadata the specs' data model ignored —
//! `spatial_*` and `temporal_*` make real geographic and time filtering possible.
//!
//! Arabic content lives in **flat sibling fields** (`title_ar`, `notes_ar`), not in
//! language dicts. `ckanext-fluent` is installed on some portals but `*_translated` is
//! null throughout, so titles are plain strings.
//!
//! `national_theme` is deliberately **not** modelled as a usable facet: its values are raw
//! UUIDs mixed with literal test data (`ntheme_test` on 151 datasets). Use groups instead.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The envelope every CKAN Action API response is wrapped in.
///
/// The explicit bounds stop serde's derive from demanding `T: Default` merely because
/// `result` carries `#[serde(default)]`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(bound(
    deserialize = "T: serde::Deserialize<'de>",
    serialize = "T: serde::Serialize"
))]
pub struct CkanEnvelope<T> {
    /// Link to the endpoint's own help text.
    #[serde(default)]
    pub help: Option<String>,
    /// Whether the call succeeded.
    pub success: bool,
    /// The payload. Absent when `success` is false.
    #[serde(default)]
    pub result: Option<T>,
    /// The failure detail. Absent when `success` is true.
    #[serde(default)]
    pub error: Option<CkanApiError>,
}

/// CKAN's structured error object.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CkanApiError {
    /// CKAN's error class, e.g. `Not Found Error`.
    #[serde(rename = "__type", default)]
    pub error_type: Option<String>,
    /// Human-readable message.
    #[serde(default)]
    pub message: Option<String>,
    /// Anything else CKAN attached.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A paginated `package_search` result.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PackageSearchResult {
    /// Total matches, which may far exceed the returned page.
    #[serde(default)]
    pub count: u64,
    /// The page of datasets.
    #[serde(default)]
    pub results: Vec<Package>,
    /// Facet counts, when requested.
    #[serde(default)]
    pub search_facets: Map<String, Value>,
}

impl PackageSearchResult {
    /// The distinct values the portal holds for one faceted field, as **it** spells them.
    ///
    /// CKAN nests these two levels deep — `search_facets.<field>.items[].name` — and
    /// returns nothing at all when the field was not requested or the portal has no
    /// `facet` support, which is why this yields an empty iterator rather than an error:
    /// a caller that cannot learn the spellings has to fall back, not fail.
    pub fn facet_values(&self, field: &str) -> Vec<String> {
        self.search_facets
            .get(field)
            .and_then(|f| f.get("items"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|i| i.get("name").and_then(Value::as_str))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Deserialise a field that is a plain value in practice, taking an explicit JSON `null`
/// as its default (#205).
///
/// `#[serde(default)]` covers a key that is missing, not one that is present and `null`: a
/// single null `title` or `datastore_active` made the whole response fail, so one dataset
/// the portal had half-filled took every other result on its page with it. Kept to the
/// fields that are always a string, a flag, a count or a list, so a portal that starts
/// sending null where it did not is not told apart from one that omits the key, and the
/// field-level fixtures in `tests/` say which fields.
fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// A CKAN dataset.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Package {
    /// Stable UUID.
    #[serde(default, deserialize_with = "null_default")]
    /// The dataset UUID. Both this and `name` are accepted wherever a dataset is named.
    pub id: String,
    /// URL slug.
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    /// Display title. A plain string on every portal measured.
    #[serde(default, deserialize_with = "null_default")]
    pub title: String,
    /// Arabic title, a flat sibling rather than a language dict.
    #[serde(default)]
    pub title_ar: Option<String>,
    /// Description.
    #[serde(default)]
    pub notes: Option<String>,
    /// Arabic description.
    #[serde(default)]
    pub notes_ar: Option<String>,
    /// When the *record* was created, ISO 8601 as CKAN stores it — not when the data was
    /// collected. The two differ by years on this family: the interior ministry's catalogue was
    /// loaded in 2016 and 187 of its datasets describe 2013–2015.
    #[serde(default)]
    pub metadata_created: Option<String>,
    /// When the record was last edited on the portal. A deploy or a bulk re-import moves this
    /// without the data changing, so it is not a freshness signal — `temporal_end_date` is the
    /// field that says what period the data covers.
    #[serde(default)]
    pub metadata_modified: Option<String>,
    /// Licence slug, e.g. `cc-by`. Frequently absent across this family; absence means the
    /// portal recorded none, never that the data is unlicensed.
    #[serde(default)]
    pub license_id: Option<String>,
    /// Human-readable licence name, when the portal carries one for the id above.
    #[serde(default)]
    pub license_title: Option<String>,
    /// The licence's URL as the portal sends it. Kept apart from the id and title, which it
    /// is never merged with. Absent on most records measured.
    #[serde(default)]
    pub license_url: Option<String>,
    /// The portal's own count of attached resources. Trusted for display only: compare
    /// `resources.len()`, which is what this client actually received.
    #[serde(default, deserialize_with = "null_default")]
    pub num_resources: u32,
    /// The publishing body. Absent on `package_search` results from some portals even when
    /// `package_show` carries it, so a missing value is not evidence of an unowned dataset.
    #[serde(default)]
    pub organization: Option<Organization>,
    /// CKAN groups — the theme vocabulary this family navigates by, in preference to the
    /// `national_theme` extra, which is polluted with UUIDs and test values.
    #[serde(default, deserialize_with = "null_default")]
    pub groups: Vec<Group>,
    /// Free-text tags. Uncontrolled, mixed French and Arabic, and not a substitute for
    /// `groups` when filtering.
    #[serde(default, deserialize_with = "null_default")]
    pub tags: Vec<Tag>,
    /// The attached files and endpoints. This, rather than `num_resources`, is what the
    /// client received.
    #[serde(default, deserialize_with = "null_default")]
    pub resources: Vec<Resource>,

    // --- ckanext-scheming additions, absent on portals without it ---
    /// Administrative level of the coverage, e.g. governorate.
    #[serde(rename = "spatial_geoLevel", default)]
    pub spatial_geo_level: Option<String>,
    /// Named place the dataset covers.
    #[serde(rename = "spatial_geoName", default)]
    pub spatial_geo_name: Option<String>,
    /// What kind of place `spatial_location_value` names, from the `ckanext-scheming`
    /// profile. Absent on portals without that extension.
    #[serde(rename = "spatial_locationType", default)]
    pub spatial_location_type: Option<String>,
    /// The place itself, paired with the type above. Free text, not a gazetteer code.
    #[serde(rename = "spatial_locationValue", default)]
    pub spatial_location_value: Option<String>,
    /// Start of the period covered.
    #[serde(rename = "temporal_startDate", default)]
    pub temporal_start_date: Option<String>,
    /// End of the period covered.
    #[serde(rename = "temporal_endDate", default)]
    pub temporal_end_date: Option<String>,
    /// How often the dataset is refreshed.
    #[serde(default)]
    pub temporal_frequency: Option<String>,

    /// Everything else the portal sent, preserved verbatim.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Package {
    /// Resources that can be queried row-by-row through the DataStore.
    ///
    /// Usually a minority: 192 of the national catalog's 5,157 resources — 3.7% —
    /// on a full enumeration, 2026-08-17.
    pub fn datastore_resources(&self) -> impl Iterator<Item = &Resource> {
        self.resources.iter().filter(|r| r.datastore_active)
    }

    /// Whether any resource is row-queryable.
    #[must_use]
    pub fn has_queryable_resource(&self) -> bool {
        self.datastore_resources().next().is_some()
    }
}

/// A file or API endpoint attached to a dataset.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Resource {
    /// The resource UUID — the identifier every row-reading tool in this family takes.
    /// The resource UUID — the identifier every row-reading tool in this family takes.
    #[serde(default, deserialize_with = "null_default")]
    pub id: String,
    /// The dataset this resource belongs to. Absent on resources embedded in a
    /// `package_show` response, where the parent is already known.
    #[serde(default)]
    pub package_id: Option<String>,
    /// Display name. Often empty, in which case the URL's final segment is all a caller
    /// has to go on.
    #[serde(default)]
    pub name: Option<String>,
    /// Arabic name, a flat sibling.
    #[serde(default)]
    pub name_ar: Option<String>,
    /// Free text written by the publisher. Portal-sourced, so it reaches a model behind the
    /// sanitiser and a `portal_sourced_text` caveat.
    #[serde(default)]
    pub description: Option<String>,
    /// Declared format, e.g. `CSV`, `XLSX`. Casing varies by portal.
    #[serde(default)]
    pub format: Option<String>,
    /// Download URL. **Untrusted**: it routinely points at a different portal, because the
    /// national catalog harvests its siblings. Always check it against the host allowlist.
    #[serde(default, deserialize_with = "null_default")]
    pub url: String,
    /// Whether rows are loaded into the DataStore and therefore queryable.
    ///
    /// The single most consequential field in this module: it decides whether a caller
    /// queries rows or falls back to downloading and parsing the file.
    #[serde(default, deserialize_with = "null_default")]
    pub datastore_active: bool,
    /// MIME type, when the portal recorded one. Less reliable than `format` here and not
    /// used for dispatch: several resources carry a MIME type contradicting their extension.
    #[serde(default)]
    pub mimetype: Option<String>,
    /// Declared size. CKAN is inconsistent about whether this is a number or a string, so
    /// it is kept raw; use [`Resource::size_bytes`].
    #[serde(default)]
    pub size: Option<Value>,
    /// When the *file* was last replaced, as the portal records it. Distinct from the
    /// dataset's `metadata_modified`, and often absent.
    #[serde(default)]
    pub last_modified: Option<String>,
    /// When the resource record was created on the portal.
    #[serde(default)]
    pub created: Option<String>,

    /// Everything else the portal sent.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Resource {
    /// Declared size in bytes, coping with CKAN reporting it as a number or a string.
    #[must_use]
    pub fn size_bytes(&self) -> Option<u64> {
        match self.size.as_ref()? {
            Value::Number(n) => n.as_u64(),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    /// Uppercased format, for matching without worrying about portal casing.
    #[must_use]
    pub fn normalised_format(&self) -> Option<String> {
        self.format
            .as_ref()
            .map(|f| f.trim().trim_start_matches('.').to_ascii_uppercase())
            .filter(|f| !f.is_empty())
    }
}

/// A publishing body.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Organization {
    /// The organisation UUID.
    #[serde(default, deserialize_with = "null_default")]
    pub id: String,
    /// URL slug — this is what an `organization:` search filter takes, not the title.
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    /// Display title, in French on every portal measured.
    #[serde(default)]
    pub title: Option<String>,
    /// Free text written by the publisher, and portal-sourced like any other.
    #[serde(default)]
    pub description: Option<String>,
    /// Everything else the portal sent, preserved verbatim.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A theme grouping.
///
/// Preferred over `national_theme` for navigation, which is polluted with UUIDs and test
/// data.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Group {
    /// The group UUID.
    #[serde(default, deserialize_with = "null_default")]
    pub id: String,
    /// Slug — the value `list_themes` returns and a `theme` filter takes.
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    /// Display title.
    #[serde(default)]
    pub title: Option<String>,
    /// Free text written by the publisher.
    #[serde(default)]
    pub description: Option<String>,
    /// Everything else the portal sent, preserved verbatim.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A free-text tag.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Tag {
    /// The tag UUID, when the portal assigns one. Free tags often have none.
    #[serde(default)]
    pub id: Option<String>,
    /// The tag itself, as written.
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    /// A prettier form, when the portal keeps one. Usually equal to `name`.
    #[serde(default)]
    pub display_name: Option<String>,
}

/// A page of DataStore rows.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DatastoreSearchResult {
    /// The resource these rows came from, echoed back by CKAN.
    #[serde(default)]
    pub resource_id: String,
    /// Column definitions, including CKAN's synthetic `_id`.
    #[serde(default)]
    pub fields: Vec<DatastoreField>,
    /// The rows, kept as raw objects because column names vary per resource.
    #[serde(default)]
    pub records: Vec<Map<String, Value>>,
    /// Total matching rows, when the portal reports it.
    #[serde(default)]
    pub total: Option<u64>,
}

/// A DataStore column.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DatastoreField {
    /// Column name, used verbatim.
    ///
    /// Do not reconstruct or normalise these: at least one portal has a field id
    /// containing a stray space (`Nombre_de _emprunteurs`), and one upstream table
    /// consumed its header row into the id.
    #[serde(default)]
    pub id: String,
    /// Declared type. Frequently `text` even for numeric data — agridata types every
    /// climate reading as text — so parse from the string rather than trusting this.
    #[serde(rename = "type", default)]
    pub field_type: String,
    /// The publisher's own field description (`info` in CKAN's DataStore), kept raw
    /// because portals vary in what they put there. Read it through [`Self::label`] and
    /// [`Self::notes`]; never invent a definition when it is absent.
    #[serde(default)]
    pub info: Option<Value>,
}

impl DatastoreField {
    /// The publisher's label for the column, when `info.label` is a non-empty string.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.info_text("label")
    }

    /// The publisher's notes on the column, when `info.notes` is a non-empty string.
    #[must_use]
    pub fn notes(&self) -> Option<&str> {
        self.info_text("notes")
    }

    fn info_text(&self, key: &str) -> Option<&str> {
        self.info
            .as_ref()?
            .get(key)?
            .as_str()
            .filter(|text| !text.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// Every fixture must deserialise. This is the real test of version tolerance.
    #[test]
    fn package_search_deserialises_on_all_four_portals() {
        for (portal, raw) in [
            (
                "data-gov-tn",
                include_str!("../../../fixtures/ckan/data-gov-tn/package_search_rows1.json"),
            ),
            (
                "agridata",
                include_str!("../../../fixtures/ckan/agridata/package_search_rows1.json"),
            ),
            (
                "transport",
                include_str!("../../../fixtures/ckan/transport/package_search_rows1.json"),
            ),
            (
                "openculture",
                include_str!("../../../fixtures/ckan/openculture/package_search_rows1.json"),
            ),
        ] {
            let env: CkanEnvelope<PackageSearchResult> = serde_json::from_str(raw)
                .unwrap_or_else(|e| panic!("{portal} package_search failed to parse: {e}"));
            assert!(env.success, "{portal} reported success=false");
            let result = env
                .result
                .unwrap_or_else(|| panic!("{portal} had no result"));
            assert!(result.count > 0, "{portal} reported zero datasets");
            assert_eq!(result.results.len(), 1, "{portal} should return one row");
        }
    }

    /// The 2.5.3 fixture and the hand-built 2.11.7 one differ in the members CKAN dropped
    /// and added between them; both must read, and the resources must read the same way.
    #[test]
    fn openculture_package_search_reads_in_both_its_versions() {
        for (label, raw) in [
            (
                "2.5.3 (recorded)",
                include_str!("../../../fixtures/ckan/openculture/package_search_rows1.json"),
            ),
            (
                "2.11.7 (hand-built)",
                include_str!(
                    "../../../fixtures/ckan/openculture/package_search_rows1_2_11_7_handbuilt.json"
                ),
            ),
        ] {
            let env: CkanEnvelope<PackageSearchResult> =
                serde_json::from_str(raw).unwrap_or_else(|e| panic!("{label}: {e}"));
            let package = env
                .result
                .and_then(|r| r.results.into_iter().next())
                .unwrap_or_else(|| panic!("{label}: one package"));
            assert!(!package.title.is_empty(), "{label}");
            assert!(!package.resources.is_empty(), "{label}");
            assert!(
                package
                    .resources
                    .iter()
                    .all(|r| !r.id.is_empty() && !r.url.is_empty()),
                "{label}"
            );
        }
    }

    #[test]
    fn arabic_siblings_are_plain_strings_not_language_dicts() {
        let raw = include_str!("../../../fixtures/ckan/data-gov-tn/package_search_rows1.json");
        let env: CkanEnvelope<PackageSearchResult> = serde_json::from_str(raw).unwrap();
        let pkg = env
            .result
            .and_then(|r| r.results.into_iter().next())
            .expect("one package");
        // If this ever fails, ckanext-fluent has started emitting dicts and the model
        // needs revisiting.
        assert!(!pkg.title.is_empty(), "title should be a plain string");
        assert!(pkg.title_ar.is_some(), "expected a flat title_ar sibling");
    }

    #[test]
    fn raw_fields_survive_round_tripping() {
        let raw = include_str!("../../../fixtures/ckan/data-gov-tn/package_search_rows1.json");
        let env: CkanEnvelope<PackageSearchResult> = serde_json::from_str(raw).unwrap();
        let pkg = env
            .result
            .and_then(|r| r.results.into_iter().next())
            .expect("one package");
        // Fields we do not model explicitly must still be reachable.
        assert!(
            pkg.extra.contains_key("state") || pkg.extra.contains_key("type"),
            "unmodelled fields should be preserved in `extra`, got keys: {:?}",
            pkg.extra.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn resource_size_copes_with_numbers_and_strings() {
        let numeric = Resource {
            size: Some(Value::from(1234_u64)),
            ..Resource::default()
        };
        let textual = Resource {
            size: Some(Value::from("5678")),
            ..Resource::default()
        };
        let nonsense = Resource {
            size: Some(Value::from("not a number")),
            ..Resource::default()
        };
        assert_eq!(numeric.size_bytes(), Some(1234));
        assert_eq!(textual.size_bytes(), Some(5678));
        assert_eq!(nonsense.size_bytes(), None);
    }

    #[test]
    fn formats_normalise_across_portal_casing() {
        let mk = |f: &str| Resource {
            format: Some(f.to_owned()),
            ..Resource::default()
        };
        assert_eq!(mk("csv").normalised_format().as_deref(), Some("CSV"));
        assert_eq!(mk(".XLSX").normalised_format().as_deref(), Some("XLSX"));
        assert_eq!(
            mk("  GeoJSON ").normalised_format().as_deref(),
            Some("GEOJSON")
        );
        assert_eq!(mk("").normalised_format(), None);
    }
}
