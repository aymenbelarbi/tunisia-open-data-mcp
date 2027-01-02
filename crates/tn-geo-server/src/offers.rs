//! Every source of this program as the planner sees it: which indicator it answers, for what
//! area and time, and how it is read (#769).
//!
//! The facts are in three tables: `grids.toml`, `features.toml`, and for what is recorded or only
//! linked, `sources.toml`. Nothing is repeated here, so a new row of a table is an offer.

use std::sync::LazyLock;

use tn_geo::catalog::{self, ReadAs, Source};
use tn_geo::route::{Access, Offer, Time};

use crate::features::{self, table::Layer as FeatureLayer};
use crate::grids::table::{self as grids, Layer as GridLayer, Measure, ReadBy};

/// Every offer, in the order of the tables.
pub(crate) fn offers() -> &'static [Offer] {
    static OFFERS: LazyLock<Vec<Offer>> = LazyLock::new(|| {
        let of_sources = catalog::sources().iter().flat_map(|source| {
            source
                .offers
                .iter()
                .filter_map(|row| Offer::of_source(source, row))
        });
        let of_features = features::table::layers().iter().filter_map(of_features);
        let of_grids = grids::layers().iter().flat_map(|layer| {
            layer
                .measure
                .iter()
                .filter_map(|measure| of_grid(layer, measure))
        });
        of_sources.chain(of_features).chain(of_grids).collect()
    });
    &OFFERS
}

fn source_of(id: &str, read: ReadAs) -> Option<&'static Source> {
    catalog::source(id).filter(|source| source.read == read)
}

fn of_features(layer: &FeatureLayer) -> Option<Offer> {
    let time = match (layer.since, layer.about, &layer.answer) {
        (Some(since), None, None) => Time::Events(since),
        (None, Some(about), Some(_)) => Time::Rate(about),
        (None, Some(about), None) => Time::Once(Some(about)),
        (None, None, None) => Time::Once(None),
        _ => return None,
    };
    Some(Offer {
        source: source_of(&layer.source, ReadAs::Features)?,
        layer: Some(layer.id.clone()),
        indicator: layer.category.word().to_owned(),
        measure: None,
        holds: layer.holds.clone(),
        access: if layer.summary.is_some() {
            Access::Recorded
        } else {
            Access::Features
        },
        cell_metres: None,
        time,
        covers: layer.area,
        sends_place: false,
        point_by: None,
        only_at_a_point: None,
    })
}

/// `None` also for a number that serves no indicator.
fn of_grid(layer: &GridLayer, measure: &Measure) -> Option<Offer> {
    let time = match (layer.steps, measure.about) {
        (Some(series), None) => Time::Steps(series),
        (None, Some(about)) => Time::Once(Some(about)),
        _ => return None,
    };
    Some(Offer {
        source: source_of(&layer.source, ReadAs::Grid)?,
        layer: Some(layer.id.clone()),
        indicator: measure.serves.clone()?,
        measure: Some(measure.name.clone()),
        holds: measure.holds.clone(),
        access: if layer.read == ReadBy::Recorded {
            Access::Recorded
        } else {
            Access::Grid
        },
        cell_metres: Some(layer.cell_metres),
        time,
        covers: layer.area,
        sends_place: layer.read == ReadBy::Point,
        point_by: None,
        only_at_a_point: layer.only_at_a_point.clone(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::collections::BTreeSet;

    use tn_geo::indicator::{indicator, indicators};

    use super::*;

    /// A row that could not be read as an offer would be a source that no plan ever names.
    #[test]
    fn every_row_of_the_three_tables_is_an_offer() {
        let rows: usize = catalog::sources().iter().map(|s| s.offers.len()).sum();
        let serving = grids::layers()
            .iter()
            .flat_map(|layer| &layer.measure)
            .filter(|measure| measure.serves.is_some())
            .count();
        assert_eq!(
            offers().len(),
            rows + features::table::layers().len() + serving
        );
        for source in catalog::sources() {
            assert!(
                offers().iter().any(|offer| offer.source.id == source.id),
                "{}",
                source.id
            );
        }
    }

    #[test]
    fn every_offer_answers_an_indicator_and_every_indicator_has_one() {
        for offer in offers() {
            assert!(
                indicator(&offer.indicator).is_some(),
                "{} {}",
                offer.id(),
                offer.indicator
            );
        }
        for indicator in indicators() {
            assert!(
                offers().iter().any(|offer| offer.indicator == indicator.id),
                "{}",
                indicator.id
            );
        }
    }

    /// The indicators of the places are the categories, so that a plan's step is a call.
    #[test]
    fn two_offers_of_one_layer_are_two_indicators() {
        let mut seen = BTreeSet::new();
        for offer in offers() {
            assert!(
                seen.insert((offer.id(), offer.indicator.as_str())),
                "{} answers {} twice",
                offer.id(),
                offer.indicator
            );
        }
    }

    /// Every layer of a grid answers something, or it would be read by nobody who asks the
    /// planner.
    #[test]
    fn every_grid_serves_an_indicator() {
        for layer in grids::layers() {
            assert!(
                layer.measure.iter().any(|measure| measure.serves.is_some()),
                "{}",
                layer.id
            );
            for measure in &layer.measure {
                if measure.serves.is_some() {
                    assert_ne!(
                        layer.steps.is_some(),
                        measure.about.is_some(),
                        "{}",
                        layer.id
                    );
                }
                // The planner compares values in the unit of the indicator.
                if let Some(served) = measure.serves.as_deref().and_then(indicator)
                    && measure.classes.is_empty()
                {
                    assert!(served.unit.is_some(), "{} {}", layer.id, measure.name);
                }
            }
        }
    }
}
