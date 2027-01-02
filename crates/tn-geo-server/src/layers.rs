//! `list_geographic_layers`: what this program reads, and from whom.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::divisions::{self, Level};
use tn_geo::{TUNISIA, containing};
use tn_mcp_common::ResultEnvelope;

use crate::features::Category;
use crate::features::table::layers as feature_layers;
use crate::grids::table::layers as grid_layers;
use crate::server::SERVER;
use crate::sources::{RecordedSource, SourceRecord};

/// What a layer is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LayerKind {
    /// Units with codes and names, and no shape.
    Units,
    /// Outlines of units.
    Outlines,
    /// Places and zones, each with a position.
    Features,
    /// A value for each cell of the ground.
    Grids,
}

/// Arguments of `list_geographic_layers`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ListLayersArgs {
    /// Only layers of this kind. Omit for all.
    #[serde(default)]
    pub kind: Option<LayerKind>,
}

/// One layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Layer {
    /// Its id.
    pub layer: String,
    /// What it is made of.
    pub kind: LayerKind,
    /// What its records are.
    pub holds: String,
    /// The `category` to ask for. Only for a layer of features.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub category: Option<Category>,
    /// How many records it has, or had on `checked_on`. A grid has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub records: Option<usize>,
    /// What a grid gives for a point. Only for a grid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<GridFacts>,
    /// The day it was last compared with its publisher. Only for a layer that is read from there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_on: Option<String>,
    /// The day a later check got no answer. Absent when the last check was answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_answer_on: Option<String>,
    /// Where it has records.
    pub coverage: String,
    /// What it cannot tell.
    pub limits: String,
    /// The tool that answers from it.
    pub read_with: String,
    /// Its source, in `sources`.
    pub source_id: String,
}

/// What a grid gives for a point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct GridFacts {
    /// Its numbers, each with its unit. Codes have a word in the answer.
    pub measures: Vec<String>,
    /// The side of a cell in metres, about.
    pub cell_metres: u32,
    /// What time the values are about.
    pub data: String,
    /// `month` or `year` for a layer with a map for each, which `from` and `to` select.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
    /// The first of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
}

/// The layers of this program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LayerList {
    /// How many.
    pub count: usize,
    /// The layers.
    pub layers: Vec<Layer>,
    /// The sources that `source_id` names.
    pub sources: Vec<SourceRecord>,
}

/// Every layer. What is said of a source comes from the head of its file, and the counts from
/// its rows.
fn all() -> Vec<Layer> {
    let count = |level| divisions::inside(None, level).count();
    let outlines = containing::areas().map_or(0, |areas| areas.units().count());
    let recorded = [
        Layer {
            layer: "administrative-units".to_owned(),
            kind: LayerKind::Units,
            holds: format!(
                "{} governorates, {} delegations and {} sectors of the {}, with codes and with \
                 names in French and Arabic",
                count(Level::Governorate),
                count(Level::Delegation),
                count(Level::Sector),
                divisions::EDITION
            ),
            category: None,
            records: Some(divisions::divisions().len()),
            grid: None,
            checked_on: None,
            no_answer_on: None,
            coverage: "the whole country".to_owned(),
            limits: "No shapes, and no municipalities: the ministry's list of them names no \
                     delegation."
                .to_owned(),
            read_with: "find_administrative_areas".to_owned(),
            source_id: RecordedSource::Census.id().to_owned(),
        },
        Layer {
            layer: "delegation-outlines".to_owned(),
            kind: LayerKind::Outlines,
            holds: "the outline of each delegation, tied to the code of the census".to_owned(),
            category: None,
            records: Some(outlines),
            grid: None,
            checked_on: None,
            no_answer_on: None,
            coverage: format!("the land and the islands, inside {}", TUNISIA.wording()),
            limits: "Simplified and for illustration, not the legal limits. Within 1 km of a \
                     border the units on both sides are given. Sectors are not drawn."
                .to_owned(),
            read_with: "find_containing_areas".to_owned(),
            source_id: RecordedSource::Outlines.id().to_owned(),
        },
    ];
    recorded
        .into_iter()
        .chain(feature_layers().iter().map(|layer| Layer {
            layer: layer.id.clone(),
            kind: LayerKind::Features,
            holds: layer.holds.clone(),
            category: Some(layer.category),
            records: Some(layer.records as usize),
            grid: None,
            checked_on: Some(layer.looked_on.clone()),
            no_answer_on: layer.no_answer_on.clone(),
            coverage: layer.coverage.clone(),
            limits: layer.limits.clone(),
            read_with: "find_geographic_features".to_owned(),
            source_id: layer.source.clone(),
        }))
        .chain(grid_layers().iter().map(|layer| Layer {
            layer: layer.id.clone(),
            kind: LayerKind::Grids,
            holds: layer.holds.clone(),
            category: None,
            records: None,
            grid: Some(facts(layer)),
            checked_on: Some(layer.looked_on.clone()),
            no_answer_on: layer.no_answer_on.clone(),
            coverage: layer.coverage.clone(),
            limits: layer.limits.clone(),
            read_with: "read_grid_values".to_owned(),
            source_id: layer.source.clone(),
        }))
        .collect()
}

fn facts(layer: &crate::grids::table::Layer) -> GridFacts {
    GridFacts {
        measures: layer
            .measure
            .iter()
            .map(|measure| match &measure.unit {
                Some(unit) => format!("{} ({unit})", measure.name),
                None => format!("{} (class)", measure.name),
            })
            .collect(),
        cell_metres: layer.cell_metres,
        data: layer.data.clone(),
        every: layer.steps.map(|steps| steps.every.word().to_owned()),
        first: layer.steps.map(|steps| steps.from.written()),
    }
}

/// The sources of the layers listed, each once: a recorded one as its file states it, another as
/// it was when its layer was last compared with the publisher.
fn sources(layers: &[Layer]) -> Vec<SourceRecord> {
    tn_geo::catalog::sources()
        .iter()
        .filter_map(|source| {
            let layer = layers.iter().find(|layer| layer.source_id == source.id)?;
            if let Some(recorded) = RecordedSource::ALL.iter().find(|r| r.id() == source.id) {
                return recorded.record();
            }
            Some(SourceRecord::looked_at(
                source,
                &source.address,
                layer.checked_on.as_deref().unwrap_or_default(),
            ))
        })
        .collect()
}

/// The answer of `list_geographic_layers`, given at `now` in seconds since 1970.
pub(crate) fn list(args: &ListLayersArgs, now: u64) -> ResultEnvelope<LayerList> {
    let layers: Vec<Layer> = all()
        .into_iter()
        .filter(|layer| args.kind.is_none_or(|kind| layer.kind == kind))
        .collect();
    let list = LayerList {
        count: layers.len(),
        sources: sources(&layers),
        layers,
    };
    ResultEnvelope::for_server(list, SERVER, now)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn every_source_has_a_layer_and_every_layer_has_records_and_a_source() {
        let listed = list(&ListLayersArgs::default(), 0).data;
        assert_eq!(listed.count, listed.layers.len());
        for source in tn_geo::catalog::sources() {
            // What this program only links to has no layer here.
            assert_eq!(
                listed.sources.iter().any(|s| s.id == source.id),
                source.read != tn_geo::catalog::ReadAs::Link,
                "{}",
                source.id
            );
        }
        for source in &listed.sources {
            assert!(source.retrieved_at.len() == 10, "{}", source.id);
        }
        for layer in &listed.layers {
            let grid = layer.kind == LayerKind::Grids;
            assert_eq!(grid, layer.grid.is_some(), "{}", layer.layer);
            assert_eq!(grid, layer.records.is_none(), "{}", layer.layer);
            assert_ne!(layer.records, Some(0), "{}", layer.layer);
            assert!(
                listed.sources.iter().any(|s| s.id == layer.source_id),
                "{}",
                layer.layer
            );
            let features = layer.kind == LayerKind::Features;
            assert_eq!(features, layer.category.is_some(), "{}", layer.layer);
            assert_eq!(
                features || grid,
                layer.checked_on.is_some(),
                "{}",
                layer.layer
            );
        }
    }

    #[test]
    fn a_kind_keeps_its_own_layers_and_their_sources() {
        let listed = list(
            &ListLayersArgs {
                kind: Some(LayerKind::Outlines),
            },
            0,
        )
        .data;
        assert_eq!(listed.count, 1);
        assert_eq!(listed.sources.len(), 1);
        assert_eq!(
            listed.sources.first().map(|s| s.id.as_str()),
            Some("worldbank-boundaries")
        );
    }

    #[test]
    fn the_counts_are_those_of_the_files() {
        let listed = list(&ListLayersArgs::default(), 0).data;
        let units = listed
            .layers
            .iter()
            .find(|l| l.kind == LayerKind::Units)
            .expect("the units");
        assert!(units.holds.contains("24 governorates, 279 delegations"));
        let outlines = listed
            .layers
            .iter()
            .find(|l| l.kind == LayerKind::Outlines)
            .expect("the outlines");
        assert_eq!(outlines.records, Some(279));
    }
}
