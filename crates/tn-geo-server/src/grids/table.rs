//! The table of grids, `resources/grids.toml` (#754).

use std::borrow::Cow;
use std::sync::LazyLock;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use tn_geo::extent::Region;
use tn_geo::period::{Series, Span};

use super::address::Tile;

/// How a layer is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReadBy {
    /// A few bytes of the publisher's file.
    Part,
    /// The whole file.
    Whole,
    /// A service that answers for one point.
    Point,
    /// A file in `recorded/`.
    Recorded,
}

/// One number of a cell.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Measure {
    pub name: String,
    /// The indicator it answers. None for a number that only helps to read another.
    pub serves: Option<String>,
    /// The year or years of its values. None for a layer with steps.
    pub about: Option<Span>,
    pub holds: String,
    /// Its unit. None for a code.
    pub unit: Option<String>,
    /// The publisher's words for each code. Empty for a number.
    #[serde(default)]
    pub classes: Vec<(i64, String)>,
    /// The address of its file or service, a template.
    pub url: String,
    /// Which number of the cell, from 1.
    #[serde(default = "first")]
    pub value: u32,
    /// Where a service puts it in its answer.
    pub pointer: Option<String>,
    /// What stands for "no value" in a file that does not say so itself.
    pub no_data: Option<f64>,
    /// What a number of the file is multiplied by, where the file does not say so itself.
    pub scale: Option<f64>,
    /// For a height: the surface it is counted from.
    pub counted_from: Option<String>,
    /// How far from the truth the publisher says a value can be.
    pub uncertainty: Option<Uncertainty>,
}

/// How far from the truth a value can be, in the unit of the value.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Uncertainty {
    pub value: f64,
    /// What that number means, as its publisher defines it.
    pub means: String,
}

const fn first() -> u32 {
    1
}

/// One layer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Layer {
    pub id: String,
    /// Its entry in [`tn_geo::catalog`].
    pub source: String,
    pub holds: String,
    pub coverage: String,
    pub limits: String,
    pub read: ReadBy,
    /// How finely a service for one point is told where it is.
    #[serde(default)]
    pub decimals: usize,
    /// Why it says nothing of the place inside a unit, as the first half of a sentence.
    pub only_at_a_point: Option<String>,
    pub cell_metres: u32,
    pub data: String,
    /// How a new edition shows. For the maintainer: no answer carries it, and the tests read it.
    changes: String,
    pub looked_on: String,
    /// The day a later look got no answer.
    pub no_answer_on: Option<String>,
    /// The area it covers.
    #[serde(default, rename = "box")]
    pub area: Region,
    /// For a layer with one file for each month or year.
    pub steps: Option<Series>,
    pub tile: Option<Tile>,
    pub measure: Vec<Measure>,
}

impl Layer {
    /// The address of its first measure, a template.
    pub(crate) fn address(&self) -> &str {
        self.measure.first().map_or("", |measure| &measure.url)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    layer: Vec<Layer>,
}

const TABLE: &str = include_str!("../../resources/grids.toml");

fn read(text: &str) -> Result<Vec<Layer>, toml::de::Error> {
    toml::from_str::<Table>(text).map(|table| table.layer)
}

/// Every layer, in the order of the table. Empty only in a build whose tests fail.
pub(crate) fn layers() -> &'static [Layer] {
    static LAYERS: LazyLock<Vec<Layer>> = LazyLock::new(|| read(TABLE).unwrap_or_default());
    &LAYERS
}

/// The id of a layer of the table. Its schema lists them, so the table is the only list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GridLayer(pub(crate) String);

impl JsonSchema for GridLayer {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "GridLayer".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let ids: Vec<&str> = layers().iter().map(|layer| layer.id.as_str()).collect();
        json_schema!({ "type": "string", "enum": ids })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::collections::BTreeSet;

    use tn_geo::period::Every;

    use super::*;

    /// What makes an address the address of a picture and not of values.
    const PICTURES: [&str; 8] = [
        "getmap", "/wms", "/wmts", "{z}", ".png", ".jpg", "/tiles/", "/export",
    ];

    /// A number in a unit that nobody converts would have no value in an answer.
    #[test]
    fn a_number_that_serves_an_indicator_can_be_given_in_its_unit() {
        for layer in layers() {
            for measure in &layer.measure {
                let Some(indicator) = measure
                    .serves
                    .as_deref()
                    .and_then(tn_geo::indicator::indicator)
                else {
                    assert!(measure.serves.is_none(), "{} {}", layer.id, measure.name);
                    continue;
                };
                match (&measure.unit, &indicator.unit) {
                    (Some(from), Some(to)) => assert!(
                        tn_geo::normalise::convert(1.0, from, to).is_some(),
                        "{} {}: {from} to {to}",
                        layer.id,
                        measure.name
                    ),
                    // A class has no unit, and neither has what it answers.
                    (None, None) => assert!(!measure.classes.is_empty(), "{}", layer.id),
                    (from, to) => unreachable!("{} {}: {from:?} {to:?}", layer.id, measure.name),
                }
            }
        }
    }

    #[test]
    fn the_table_reads_and_each_layer_is_whole() {
        let table = read(TABLE).expect("the table of grids");
        let ids: BTreeSet<&str> = table.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids.len(), table.len());
        for layer in &table {
            let id = &layer.id;
            for text in [
                &layer.holds,
                &layer.coverage,
                &layer.limits,
                &layer.data,
                &layer.changes,
            ] {
                assert!(!text.trim().is_empty(), "{id}");
            }
            assert!(layer.cell_metres > 0 && layer.looked_on.len() == 10, "{id}");
            let silent = layer.no_answer_on.as_ref();
            assert!(silent.is_none_or(|day| *day > layer.looked_on), "{id}");
            let source = tn_geo::catalog::source(&layer.source).expect("a source of the table");
            assert_eq!(source.read, tn_geo::catalog::ReadAs::Grid, "{id}");
            if let Some(steps) = &layer.steps {
                assert_eq!(steps.from, steps.first(), "{id}");
                assert!(steps.late > 0, "{id}: no publisher is never late");
            }
            let names: BTreeSet<&str> = layer.measure.iter().map(|m| m.name.as_str()).collect();
            assert_eq!(names.len(), layer.measure.len(), "{id}");
            assert!(!names.is_empty(), "{id}");
            for measure in &layer.measure {
                let name = &measure.name;
                // A number has a unit and a code has words: never both, never neither.
                assert_eq!(
                    measure.unit.is_none(),
                    !measure.classes.is_empty(),
                    "{id} {name}"
                );
                assert_eq!(
                    measure.pointer.is_some(),
                    layer.read == ReadBy::Point,
                    "{id} {name}"
                );
                let codes: BTreeSet<i64> = measure.classes.iter().map(|(code, _)| *code).collect();
                assert_eq!(codes.len(), measure.classes.len(), "{id} {name}");
                assert!(
                    measure.value >= 1 && !measure.holds.is_empty(),
                    "{id} {name}"
                );
            }
        }
    }

    #[test]
    fn every_grid_source_has_a_layer() {
        for source in tn_geo::catalog::sources() {
            if source.read == tn_geo::catalog::ReadAs::Grid {
                assert!(
                    layers().iter().any(|l| l.source == source.id),
                    "{}",
                    source.id
                );
            }
        }
    }

    /// The path before the first slot of every address is fixed by the table, its host is on the
    /// list, and each slot is one that the program fills with a number.
    #[test]
    fn every_address_is_on_the_list_of_hosts_and_has_only_slots_that_are_filled() {
        let hosts = tn_http::HostAllowlist::geographic();
        for layer in layers().iter().filter(|l| l.read != ReadBy::Recorded) {
            for measure in &layer.measure {
                let url = &measure.url;
                let fixed = url.split('{').next().unwrap_or(url);
                let parsed = url::Url::parse(fixed).expect("an address");
                assert!(hosts.check(&parsed).is_ok(), "{url}");
                let tile: &[&str] = match &layer.tile {
                    None => &[],
                    Some(Tile::Degrees(_)) => &["west", "south", "north"],
                    Some(Tile::Zone {}) => &["zone", "band"],
                    Some(Tile::Metres(_)) => &["x", "y"],
                };
                // No slot is filled for what comes more often than once a month.
                let steps: &[&str] = match layer.steps.as_ref().map(|steps| steps.every) {
                    Some(Every::Year) => &["year"],
                    Some(Every::Month) => &["year", "month", "last"],
                    _ => &[],
                };
                let point: &[&str] = match layer.read {
                    ReadBy::Point => &["latitude", "longitude"],
                    _ => &[],
                };
                let slots: BTreeSet<&str> = url
                    .split('{')
                    .skip(1)
                    .map(|slot| slot.split(['}', ':']).next().unwrap_or(slot))
                    .collect();
                for slot in &slots {
                    assert!(
                        tile.contains(slot) || steps.contains(slot) || point.contains(slot),
                        "{url}: nothing fills {slot}"
                    );
                }
                assert_eq!(
                    !tile.is_empty(),
                    slots.iter().any(|s| tile.contains(s)),
                    "{url}"
                );
                assert_eq!(layer.steps.is_some(), slots.contains("year"), "{url}");
                assert_eq!(layer.steps.is_some(), !steps.is_empty(), "{url}");
                assert_eq!(
                    point.len(),
                    slots.iter().filter(|s| point.contains(s)).count()
                );
            }
        }
    }

    /// A host that no layer needs any more is one that the program could still be sent to.
    #[test]
    fn every_host_of_the_list_serves_a_layer() {
        let grids = layers()
            .iter()
            .filter(|layer| layer.read != ReadBy::Recorded)
            .flat_map(|layer| &layer.measure)
            .map(|measure| measure.url.as_str());
        let features = crate::features::table::layers()
            .iter()
            .map(|layer| layer.address());
        let asked: BTreeSet<&str> = grids
            .chain(features)
            .filter_map(|address| address.split("://").nth(1)?.split('/').next())
            .collect();
        for host in tn_http::geo_hosts() {
            assert!(asked.contains(host), "no layer is read from {host}");
        }
    }

    /// A colour of a picture is not a value (ADR-0030).
    #[test]
    fn no_address_is_of_a_picture() {
        for layer in layers() {
            for measure in &layer.measure {
                let url = measure.url.to_lowercase();
                for picture in PICTURES {
                    assert!(!url.contains(picture), "{}: {url}", layer.id);
                }
            }
        }
    }

    /// Who is told where the point is has to be known to who asks (ADR-0030).
    #[test]
    fn a_layer_that_sends_the_point_says_so_and_how_finely() {
        for layer in layers() {
            let sends = layer.read == ReadBy::Point;
            let says = format!(
                "sent to the publisher, rounded to {} decimals",
                layer.decimals
            );
            assert_eq!(layer.limits.contains(&says), sends, "{}", layer.id);
            assert_eq!(layer.decimals > 0, sends, "{}", layer.id);
        }
    }

    #[test]
    fn the_schema_lists_the_ids_of_the_table() {
        let schema = serde_json::to_value(schemars::schema_for!(GridLayer)).expect("a schema");
        let listed = schema
            .get("enum")
            .and_then(serde_json::Value::as_array)
            .expect("a list");
        assert_eq!(listed.len(), layers().len());
    }
}
