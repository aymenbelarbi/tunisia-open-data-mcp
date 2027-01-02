//! `list_geographic_layers`: what this program holds, and from whom.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::divisions::{self, Level};
use tn_geo::{TUNISIA, containing};
use tn_mcp_common::ResultEnvelope;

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
    /// How many records it has.
    pub records: usize,
    /// Where it has records.
    pub coverage: String,
    /// What it cannot tell.
    pub limits: String,
    /// The tool that answers from it.
    pub read_with: String,
    /// Its source, in `sources`.
    pub source_id: String,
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
    vec![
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
            records: divisions::divisions().len(),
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
            records: outlines,
            coverage: format!("the land and the islands, inside {}", TUNISIA.wording()),
            limits: "Simplified and for illustration, not the legal limits. Within 1 km of a \
                     border the units on both sides are given. Sectors are not drawn."
                .to_owned(),
            read_with: "find_containing_areas".to_owned(),
            source_id: RecordedSource::Outlines.id().to_owned(),
        },
    ]
}

/// The answer of `list_geographic_layers`, given at `now` in seconds since 1970.
pub(crate) fn list(args: &ListLayersArgs, now: u64) -> ResultEnvelope<LayerList> {
    let layers: Vec<Layer> = all()
        .into_iter()
        .filter(|layer| args.kind.is_none_or(|kind| layer.kind == kind))
        .collect();
    let sources = RecordedSource::ALL
        .into_iter()
        .filter(|source| layers.iter().any(|layer| layer.source_id == source.id()))
        .filter_map(RecordedSource::record)
        .collect();
    let list = LayerList {
        count: layers.len(),
        layers,
        sources,
    };
    ResultEnvelope::for_server(list, SERVER, now)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn every_recorded_source_has_a_layer_and_every_layer_has_records() {
        let listed = list(&ListLayersArgs::default(), 0).data;
        assert_eq!(listed.count, listed.layers.len());
        for source in RecordedSource::ALL {
            assert!(
                listed.layers.iter().any(|l| l.source_id == source.id()),
                "no layer is listed for {}",
                source.id()
            );
            assert!(listed.sources.iter().any(|s| s.id == source.id()));
        }
        for layer in &listed.layers {
            assert!(layer.records > 0, "{}", layer.layer);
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
        assert_eq!(outlines.records, 279);
    }
}
