//! The table of layers, `resources/features.toml`.

use std::sync::LazyLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_tabular::TabularFormat;

/// What a layer's records are.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Schools.
    School,
    /// Small reservoirs behind an earth dam.
    HillLake,
    /// Where the agriculture ministry measures rain.
    RainfallStation,
    /// Maisons de la culture.
    CulturalCentre,
    /// Public libraries.
    Library,
    /// Public buildings of the city of Sousse: administration, health, worship, sport, markets.
    PublicFacility,
    /// Gardens and squares of the city of Sousse.
    GreenSpace,
    /// Quarters of the city of Sousse.
    Quarter,
    /// Named streets of the city of Sousse.
    Street,
    /// Shared-taxi stations of the city of Sousse.
    SharedTaxiStation,
    /// Zones of the 2008 urban plan of Sousse.
    PlanningZone,
    /// Permits to look for oil and gas.
    HydrocarbonPermit,
    /// Concessions that produce oil or gas.
    HydrocarbonConcession,
    /// Blocks that the state company offers.
    HydrocarbonOpenBlock,
    /// Internal waters, territorial sea, contiguous zone and exclusive economic zone.
    MaritimeZone,
    /// Aquifers shared with Algeria or Libya.
    SharedAquifer,
    /// Recorded earthquakes, since 1900.
    Earthquake,
    /// Faults of the European seismic hazard model.
    Fault,
    /// Burnt areas seen from satellites, since 2016.
    BurntArea,
}

/// How long an answer of the publisher is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refresh {
    /// A file or a map that changes rarely.
    Daily,
    /// A catalogue of events.
    Hourly,
}

/// How a value is passed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReadAs {
    /// As it is written.
    #[default]
    Text,
    /// As a number, where it is one.
    Number,
    /// As a day, `2026-12-31`, where it is one.
    Day,
    /// As a time in UTC, where it is one.
    Time,
}

/// A column that is passed on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Detail {
    /// The publisher's name of the column. [`super::read::ALTITUDE`] is the third coordinate.
    pub from: String,
    /// Other spellings, where the services of one layer differ.
    #[serde(default)]
    pub or: Vec<String>,
    /// Its name in the answer.
    #[serde(rename = "as")]
    pub name: String,
    /// How it is read.
    #[serde(default)]
    pub read: ReadAs,
}

/// The column of the day of an event.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DateColumn {
    pub from: String,
    pub read: ReadAs,
}

/// Records this program does not pass on: those whose column begins with one of these words.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Withheld {
    pub from: String,
    /// Folded: no capitals and no accents.
    pub begins: Vec<String>,
}

/// A table of points that the publisher posts as one file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File {
    pub url: String,
    format: String,
    pub latitude: String,
    pub longitude: String,
}

impl File {
    /// The format of the file. `None` for a name the reader does not know, which the tests of
    /// the table refuse.
    pub(crate) fn format(&self) -> Option<TabularFormat> {
        TabularFormat::parse(&self.format).ok()
    }
}

/// A map service that answers GeoJSON.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Service {
    /// One address for each part of the layer.
    pub urls: Vec<String>,
    /// How many pages are read of a part that the service cuts.
    #[serde(default = "one")]
    pub pages: u32,
}

const fn one() -> u32 {
    1
}

/// One layer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Layer {
    pub id: String,
    pub category: Category,
    /// Its entry in [`tn_geo::catalog`].
    pub source: String,
    pub holds: String,
    pub coverage: String,
    pub limits: String,
    pub refresh: Refresh,
    /// The file of its dated copy in `recorded/`.
    pub copy: Option<String>,
    /// How many records it had on `looked_on`.
    pub records: u32,
    pub looked_on: String,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    /// Texts that stand for "no name".
    #[serde(default)]
    pub unnamed: Vec<String>,
    /// Whether a record without a name is left out.
    #[serde(default)]
    pub needs_name: bool,
    pub date: Option<DateColumn>,
    #[serde(default)]
    pub withheld: Vec<Withheld>,
    #[serde(default)]
    pub details: Vec<Detail>,
    /// The detail that names the governorate of a record. Its position is checked against it.
    pub governorate: Option<String>,
    pub file: Option<File>,
    pub service: Option<Service>,
}

impl Layer {
    /// The address it is read from, without the query of a service.
    pub(crate) fn address(&self) -> &str {
        let full = match (&self.file, &self.service) {
            (Some(file), _) => file.url.as_str(),
            (None, Some(service)) => service.urls.first().map_or("", String::as_str),
            (None, None) => "",
        };
        full.split('?').next().unwrap_or(full)
    }

    /// The columns that must be there, each with its other spellings.
    pub(crate) fn columns(&self) -> impl Iterator<Item = (&str, &[String])> {
        let only = |name| (name, [].as_slice());
        self.name
            .iter()
            .chain(&self.name_ar)
            .map(String::as_str)
            .chain(self.date.as_ref().map(|date| date.from.as_str()))
            .chain(self.withheld.iter().map(|withheld| withheld.from.as_str()))
            .chain(
                self.file
                    .iter()
                    .flat_map(|f| [f.latitude.as_str(), f.longitude.as_str()]),
            )
            .map(only)
            .chain(
                self.details
                    .iter()
                    .filter(|d| d.from != super::read::ALTITUDE)
                    .map(|d| (d.from.as_str(), d.or.as_slice())),
            )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    layer: Vec<Layer>,
}

const TABLE: &str = include_str!("../../resources/features.toml");

fn read(text: &str) -> Result<Vec<Layer>, toml::de::Error> {
    toml::from_str::<Table>(text).map(|table| table.layer)
}

/// Every layer, in the order of the table. Empty only in a build whose tests fail.
pub(crate) fn layers() -> &'static [Layer] {
    static LAYERS: LazyLock<Vec<Layer>> = LazyLock::new(|| read(TABLE).unwrap_or_default());
    &LAYERS
}

/// The layers of a category.
pub(crate) fn of(category: Category) -> impl Iterator<Item = &'static Layer> {
    layers()
        .iter()
        .filter(move |layer| layer.category == category)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn the_table_reads_and_each_layer_is_whole() {
        let table = read(TABLE).expect("the table of layers");
        let ids: BTreeSet<&str> = table.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids.len(), table.len());
        for layer in &table {
            let id = &layer.id;
            assert!(layer.file.is_some() != layer.service.is_some(), "{id}");
            assert!(layer.records > 0 && layer.looked_on.len() == 10, "{id}");
            for text in [&layer.holds, &layer.coverage, &layer.limits] {
                assert!(!text.trim().is_empty(), "{id}");
            }
            let source = tn_geo::catalog::source(&layer.source).expect("a source of the table");
            assert_eq!(source.read, tn_geo::catalog::ReadAs::Features, "{id}");
            let named: BTreeSet<&str> = layer.details.iter().map(|d| d.name.as_str()).collect();
            assert_eq!(named.len(), layer.details.len(), "{id}");
            assert!(!layer.needs_name || layer.name.is_some(), "{id}");
            if let Some(file) = &layer.file {
                assert!(file.format().is_some(), "{id}");
            }
            if let Some(governorate) = &layer.governorate {
                assert!(named.contains(governorate.as_str()), "{id}");
            }
            for word in layer.withheld.iter().flat_map(|w| &w.begins) {
                assert_eq!(*word, tn_mcp_common::fold(word), "{id}");
            }
        }
    }

    /// A source with no layer would be listed and never answer; a category with none would be
    /// offered in the schema and always fail.
    #[test]
    fn every_source_and_every_category_has_a_layer() {
        for source in tn_geo::catalog::sources() {
            if source.read == tn_geo::catalog::ReadAs::Features {
                assert!(
                    layers().iter().any(|l| l.source == source.id),
                    "{}",
                    source.id
                );
            }
        }
        let schema = schemars::schema_for!(Category);
        let text = serde_json::to_string(&schema).expect("a schema");
        let used: BTreeSet<Category> = layers().iter().map(|l| l.category).collect();
        for category in &used {
            let word = serde_json::to_string(category).expect("a word");
            assert!(text.contains(&word), "{word}");
        }
        assert_eq!(text.matches("\"const\"").count(), used.len(), "{text}");
    }

    /// The caller's point must not reach a publisher: no address has a place to put it.
    #[test]
    fn every_address_is_whole_and_on_the_list_of_hosts() {
        let hosts = tn_http::HostAllowlist::geographic();
        for layer in layers() {
            let urls = layer
                .file
                .iter()
                .map(|f| &f.url)
                .chain(layer.service.iter().flat_map(|service| service.urls.iter()));
            for url in urls {
                assert!(!url.contains(['{', '}']), "{url}");
                let url = url::Url::parse(url).expect("an address");
                assert!(hosts.check(&url).is_ok(), "{url}");
            }
        }
    }
}
