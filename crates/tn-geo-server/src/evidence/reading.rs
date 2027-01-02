//! How one step of a plan is read: by which tool, and with which arguments.
//!
//! The plan of `find_geographic_sources` shows a step as a call of that tool.
//! `get_geographic_evidence` runs the same arguments through the same functions, so the two
//! cannot drift apart.

use tn_geo::Coordinate;
use tn_geo::catalog::{self, Source};
use tn_geo::containing::Relation;
use tn_geo::divisions::Division;
use tn_geo::normalise;
use tn_geo::period::Period;
use tn_geo::route::{Access, Step, Time};
use tn_mcp_common::ToolFailure;

use super::question::{Asked, Where};
use crate::areas::{AreaLevel, FindAreasArgs};
use crate::containing::{ContainingArgs, OutlinedLevel};
use crate::features::table::{Layer as FeatureLayer, layers as feature_layers};
use crate::features::{Category, FindFeaturesArgs};
use crate::grids::table::GridLayer;
use crate::grids::{Maps, ReadGridArgs};
use crate::next::ReadyCall;
use crate::sources::RecordedSource;

/// How many maps are tried for the newest one: the last finished month or year, and the one
/// before it.
const NEWEST_AMONG: usize = 2;

/// The indicator of the unit itself, which a point has without a table of figures.
const ADMINISTRATIVE_UNIT: &str = "administrative_unit";

/// What one step reads.
#[derive(Debug)]
pub(super) enum Reading {
    /// Units of the census table.
    Units(FindAreasArgs),
    /// The unit that holds a point.
    Containing(ContainingArgs),
    /// A layer of places and zones.
    Features(&'static FeatureLayer, FindFeaturesArgs),
    /// A number of a grid.
    Cells {
        layer: String,
        measure: String,
        maps: Maps,
        at: Coordinate,
        args: ReadGridArgs,
    },
    /// Nothing: a point is needed, and the question gives none.
    NeedsPoint,
}

impl Reading {
    /// What `step` reads to answer `asked`.
    ///
    /// # Errors
    ///
    /// An `internal` failure when the step names a layer that no table has.
    pub(super) fn of(step: &Step<'_>, asked: &Asked) -> Result<Self, ToolFailure> {
        let offer = step.offer;
        let unknown = || ToolFailure::internal(format!("no way to read {}", offer.id()));
        if let (Some(layer), Some(measure)) = (&offer.layer, &offer.measure) {
            let Some(at) = asked.place.point() else {
                return Ok(Self::NeedsPoint);
            };
            let (maps, named) = match step.times {
                None => (Maps::One, None),
                Some(times) if times.newest => {
                    let Time::Steps(series) = offer.time else {
                        return Err(unknown());
                    };
                    let last = series.newest_possible(asked.request.today);
                    (Maps::Newest(last.unwrap_or(times.last), NEWEST_AMONG), None)
                }
                Some(times) => (
                    Maps::Between(times.first, times.last),
                    Some((times.first, times.last)),
                ),
            };
            return Ok(Self::Cells {
                layer: layer.clone(),
                measure: measure.clone(),
                maps,
                at,
                args: ReadGridArgs {
                    layer: GridLayer(layer.clone()),
                    latitude: at.latitude(),
                    longitude: at.longitude(),
                    from: named.map(|(first, _)| first.written()),
                    to: named.map(|(_, last)| last.written()),
                },
            });
        }
        if let Some(id) = &offer.layer {
            let layer = feature_layers()
                .iter()
                .find(|layer| layer.id == *id)
                .ok_or_else(unknown)?;
            return Ok(Self::Features(layer, features(layer.category, asked)));
        }
        if offer.source.id == RecordedSource::Census.id() {
            return Ok(match &asked.place {
                Where::Point(at, _) => match delegation_at(*at) {
                    // The figure stands with the unit that holds the point.
                    Some(delegation) if offer.indicator != ADMINISTRATIVE_UNIT => {
                        Self::Units(FindAreasArgs {
                            query: Some(delegation.code.to_owned()),
                            ..FindAreasArgs::default()
                        })
                    }
                    _ => Self::Containing(containing(*at, None)),
                },
                Where::Unit(unit) => Self::Units(FindAreasArgs {
                    query: Some(unit.division.code.to_owned()),
                    ..FindAreasArgs::default()
                }),
                Where::Country => Self::Units(FindAreasArgs {
                    level: Some(AreaLevel::Governorate),
                    ..FindAreasArgs::default()
                }),
            });
        }
        if offer.source.id == RecordedSource::Outlines.id() {
            return Ok(asked.place.point().map_or(Self::NeedsPoint, |at| {
                Self::Containing(containing(at, Some(OutlinedLevel::Delegation)))
            }));
        }
        Err(unknown())
    }

    /// The call that reads the same with one tool.
    pub(super) fn call(&self) -> Result<Option<ReadyCall>, ToolFailure> {
        Ok(Some(match self {
            Self::Units(args) => ReadyCall::of("find_administrative_areas", args)?,
            Self::Containing(args) => ReadyCall::of("find_containing_areas", args)?,
            Self::Features(_, args) => ReadyCall::of("find_geographic_features", args)?,
            Self::Cells { args, .. } => ReadyCall::of("read_grid_values", args)?,
            Self::NeedsPoint => return Ok(None),
        }))
    }
}

/// The delegation that holds a point.
pub(super) fn delegation_at(at: Coordinate) -> Option<&'static Division> {
    let found = tn_geo::containing::areas()?.containing(at);
    found
        .delegations
        .iter()
        .find(|found| found.relation != Relation::Beside)
        .map(|found| found.division)
}

const fn containing(at: Coordinate, level: Option<OutlinedLevel>) -> ContainingArgs {
    ContainingArgs {
        latitude: at.latitude(),
        longitude: at.longitude(),
        level,
    }
}

/// The features of a category at the place and the time that were asked about.
fn features(category: Category, asked: &Asked) -> FindFeaturesArgs {
    let all = FindFeaturesArgs::all(category);
    let in_time = match asked.when {
        Some(when) if crate::features::table::of(category).any(|layer| layer.date.is_some()) => {
            let (first, last) = normalise::days(when);
            FindFeaturesArgs {
                from_date: Some(first),
                to_date: Some(last),
                ..all
            }
        }
        _ => all,
    };
    match &asked.place {
        Where::Country => in_time,
        Where::Unit(unit) => FindFeaturesArgs {
            within: Some(unit.division.code.to_owned()),
            ..in_time
        },
        Where::Point(at, within_km) => FindFeaturesArgs {
            near_latitude: Some(at.latitude()),
            near_longitude: Some(at.longitude()),
            within_km: Some(*within_km),
            ..in_time
        },
    }
}

/// The source of the outlines that tie what a step reads to the place, when it needs them: a
/// record of the census has a code and no shape, and a unit has no border of its own in the
/// publisher's files.
pub(super) fn placed_by(step: &Step<'_>, place: &Where) -> Option<&'static Source> {
    let id = step.offer.source.id.as_str();
    let (census, outlines) = (RecordedSource::Census.id(), RecordedSource::Outlines.id());
    let needed = match place {
        Where::Country => false,
        Where::Unit(_) => id != census && id != outlines,
        Where::Point(..) => id == census,
    };
    needed.then(|| catalog::source(outlines)).flatten()
}

/// Where a plan shows that the publisher is told the point.
pub(super) fn sends_position(step: &Step<'_>, place: &Where) -> bool {
    step.offer.sends_place && step.offer.access == Access::Grid && matches!(place, Where::Point(..))
}

/// The first and the last month or year a step reads, as they are written in a call.
pub(super) fn times(step: &Step<'_>) -> Option<(Period, Period)> {
    step.times.map(|times| (times.first, times.last))
}
