//! From what was read to findings: one value, one count or one place, each with its unit, its
//! date, what it stands for and where it is from.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::compare::Side;
use tn_geo::confidence::{self, Word};
use tn_geo::containing::{Containing, Relation};
use tn_geo::distance::published_km;
use tn_geo::divisions::{self, Division, Level};
use tn_geo::indicator::{Indicator, indicator};
use tn_geo::normalise::{self, NoValue};
use tn_geo::period::{Period, Span};
use tn_geo::route::{self, Step, Time, length};
use tn_mcp_common::script_label;

use super::gather::Got;
use super::plan::{Role, TimePeriod};
use super::question::{Asked, Purpose, Where};
use super::reading::delegation_at;
use crate::features::read::Value as Detail;
use crate::features::table::Answer;
use crate::features::{FeatureRecord, InLayer, PointKind};
use crate::grids::store::{Found, Value};
use crate::grids::table::Measure;
use crate::grids::{Cells, class};
use crate::sources::Evidence;

/// How many places of the list that answers are shown, and how many when the places themselves
/// are asked for.
const SHOWN: usize = 5;
const SHOWN_WHEN_ASKED: usize = 10;
/// How many of a list that stands beside the answer.
const SHOWN_BESIDE: usize = 3;
/// A change is counted as one when its publisher gives a chance of at most this that there is
/// none.
const SURE: f64 = 0.01;

/// How much weight a value can bear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// It can be relied on for what it is.
    High,
    /// Say it with its source.
    Medium,
    /// Say it with its reason, or not at all.
    Low,
}

impl From<Word> for Confidence {
    fn from(word: Word) -> Self {
        match word {
            Word::High => Self::High,
            Word::Medium => Self::Medium,
            Word::Low => Self::Low,
        }
    }
}

/// Why a finding has no value. It is never 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoValueReason {
    /// The publisher left the cell empty: cloud, water, or nothing known.
    NoData,
    /// The publisher left the cell empty, and the point is in no delegation: at sea or abroad.
    AtSea,
    /// The layer does not reach this point.
    Outside,
    /// The publisher has no file for this place or this time.
    NoFile,
    /// The publisher did not answer. Ask again later.
    NotRead,
}

impl From<NoValue> for NoValueReason {
    fn from(reason: NoValue) -> Self {
        match reason {
            NoValue::Empty => Self::NoData,
            NoValue::AtSea => Self::AtSea,
            NoValue::Outside => Self::Outside,
            NoValue::NoFile => Self::NoFile,
            NoValue::NotRead => Self::NotRead,
        }
    }
}

/// The same as a sentence.
pub(super) const fn why(reason: NoValueReason) -> &'static str {
    match reason {
        NoValueReason::NoData => NoValue::Empty.sentence(),
        NoValueReason::AtSea => NoValue::AtSea.sentence(),
        NoValueReason::Outside => NoValue::Outside.sentence(),
        NoValueReason::NoFile => NoValue::NoFile.sentence(),
        NoValueReason::NotRead => NoValue::NotRead.sentence(),
    }
}

/// What the position of a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PositionKind {
    /// The point that was asked about.
    Asked,
    /// The publisher's own position for a place.
    Published,
    /// A place that stands for a line, an area or a unit. Not a place to go to.
    Representative,
}

/// Where a finding is, in decimal degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct Position {
    /// Degrees north.
    pub latitude: f64,
    /// Degrees east.
    pub longitude: f64,
    /// What this position is.
    pub point_kind: PositionKind,
}

/// How far from the truth a value can be, in its own unit.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Uncertainty {
    /// The number the publisher states.
    pub value: f64,
    /// What that number means.
    pub means: String,
}

/// One value, one count or one place.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    /// The indicator it answers.
    pub indicator: String,
    /// The layer or source it is from, in `sources`.
    pub dataset_id: String,
    /// What that source is in the answer.
    pub role: Role,
    /// The publisher's number, in `unit`. Absent for a class, a count and a place, and when there
    /// is none: see `no_value_reason`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// The unit of `value`. `1` is a number without a unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The publisher's number before it was brought to `unit`. Only when it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_value: Option<f64>,
    /// The publisher's unit, for `native_value`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_unit: Option<String>,
    /// The publisher's class, where the map has classes and no numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// How many records this server counted. `interpretation` says which.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// The name of a place or a unit, as published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its Arabic name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    /// The script `name_ar` is written in: `arabic`, `latin`, `mixed` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ar_script: Option<String>,
    /// What else the publisher says of a place. A unit is at the end of a name: `_m3`, `_ha`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<serde_json::Map<String, serde_json::Value>>")]
    pub details: Option<BTreeMap<&'static str, serde_json::Value>>,
    /// Kilometres from the point asked about to the nearest place on it; 0 inside an area.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_km: Option<f64>,
    /// Where it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry: Option<Position>,
    /// Why there is no value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_value_reason: Option<NoValueReason>,
    /// The day, month or years it is about. Absent for what a list holds today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observation_date: Option<String>,
    /// The same as a first and a last day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observation_period: Option<TimePeriod>,
    /// How it was obtained.
    pub method: Evidence,
    /// The ground it stands for.
    pub spatial_support: String,
    /// The share of the place that the source covers, when it is not all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage_fraction: Option<f64>,
    /// How far from the truth it can be, where the publisher says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncertainty: Option<Uncertainty>,
    /// How much weight it can bear.
    pub confidence: Confidence,
    /// The rule that gave that word.
    pub confidence_rule: String,
    /// What the number or the record is.
    pub interpretation: String,
    /// The file or the service a cell was read from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

impl Finding {
    /// Whether it says anything.
    pub(super) const fn has_value(&self) -> bool {
        self.no_value_reason.is_none()
    }
}

/// A finding, and what it is compared by. A place of a list is no value to compare.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub finding: Finding,
    pub side: Option<Side<'static>>,
}

/// What the findings of one step need to know of it.
struct Of<'a> {
    step: &'a Step<'static>,
    asked: &'a Asked,
    indicator: &'static Indicator,
}

/// The findings of a step. Empty only when it has to be read at a point and there is none.
pub(super) fn of(step: &Step<'static>, got: &Got, asked: &Asked) -> Vec<Item> {
    let Some(indicator) = indicator(&step.offer.indicator) else {
        return Vec::new();
    };
    let of = Of {
        step,
        asked,
        indicator,
    };
    match got {
        Got::Cells(cells) => of.cells(cells),
        Got::Features(found) => match &found.read().layer.answer {
            Some(answer) => of.rates(found, answer),
            None => of.places(found),
        },
        Got::Units(units) => of.units(units),
        Got::Containing(found) => of.containing(found),
        Got::NeedsPoint => Vec::new(),
    }
}

impl Of<'_> {
    /// A finding without a value, to be filled in.
    fn empty(&self, time: Option<Span>, spatial_support: String) -> Finding {
        Finding {
            indicator: self.indicator.id.clone(),
            dataset_id: self.step.offer.id().to_owned(),
            role: self.step.role.into(),
            value: None,
            unit: None,
            native_value: None,
            native_unit: None,
            class: None,
            count: None,
            name: None,
            name_ar: None,
            name_ar_script: None,
            details: None,
            distance_km: None,
            geometry: None,
            no_value_reason: None,
            observation_date: time.map(Span::written),
            observation_period: time.map(TimePeriod::of),
            method: self.step.offer.source.evidence.into(),
            spatial_support,
            coverage_fraction: (self.step.coverage < 1.0)
                .then(|| (self.step.coverage * 100.0).round() / 100.0),
            uncertainty: None,
            // Both are set when every source was read, because a second one decides them.
            confidence: Confidence::Low,
            confidence_rule: String::new(),
            interpretation: String::new(),
            address: None,
        }
    }

    fn side(
        &self,
        value: Option<f64>,
        unit: Option<&'static str>,
        time: Option<Span>,
    ) -> Side<'static> {
        Side {
            indicator: &self.indicator.id,
            value,
            unit,
            time,
            cell_metres: None,
            uncertainty: None,
            evidence: self.step.offer.source.evidence,
            counted_from: None,
        }
    }

    /// The time of a source that has one.
    const fn time(&self) -> Option<Span> {
        match self.step.offer.time {
            Time::Once(about) => about,
            Time::Rate(about) => Some(about),
            Time::Steps(_) | Time::Events(_) => None,
        }
    }

    fn cells(&self, cells: &Cells) -> Vec<Item> {
        cells
            .values
            .iter()
            .map(|(period, found)| {
                let time = period
                    .and_then(|period: Period| Span::new(period, period))
                    .or_else(|| self.time());
                self.cell(cells, time, found.as_ref().ok())
            })
            .collect()
    }

    fn cell(&self, cells: &Cells, time: Option<Span>, found: Option<&Found>) -> Item {
        let measure = cells.measure;
        let holds = match &self.asked.place {
            Where::Unit(unit) => format!("a place inside {}", unit.division.french_name()),
            Where::Country | Where::Point(..) => "the point".to_owned(),
        };
        let wide = length(cells.layer.cell_metres);
        let mut finding = self.empty(
            time,
            format!("the cell, about {wide} wide, that holds {holds}"),
        );
        finding.geometry = self.asked.place.point().map(|at| Position {
            latitude: at.latitude(),
            longitude: at.longitude(),
            point_kind: if matches!(self.asked.place, Where::Point(..)) {
                PositionKind::Asked
            } else {
                PositionKind::Representative
            },
        });
        finding.interpretation = crate::containing::sentence_case(&measure.holds) + ".";
        finding.address = Some(found.map_or_else(
            || cells.layer.address().to_owned(),
            |found| found.address.clone(),
        ));
        let mut side = self.side(None, None, time);
        side.cell_metres = Some(cells.layer.cell_metres);
        side.counted_from = measure.counted_from.as_deref();
        side.uncertainty = measure.uncertainty.as_ref().map(|stated| stated.value);
        match found.map(|found| &found.value) {
            Some(Value::Number(number)) => {
                self.number(&mut finding, &mut side, measure, *number);
            }
            other => {
                finding.no_value_reason = Some(self.why_none(other).into());
            }
        }
        Item {
            finding,
            side: Some(side),
        }
    }

    /// A number of a cell, in the unit of the indicator, or the class it stands for.
    fn number(
        &self,
        finding: &mut Finding,
        side: &mut Side<'static>,
        measure: &'static Measure,
        number: f64,
    ) {
        if let Some(name) = class(measure, number) {
            finding.class = Some(name);
            return;
        }
        let own = measure.unit.as_deref();
        let (value, unit) = match (own, self.indicator.unit.as_deref()) {
            (Some(own), Some(wanted)) => normalise::convert(number, own, wanted)
                .map_or((number, Some(own)), |value| (value, Some(wanted))),
            _ => (number, own),
        };
        if unit != own {
            finding.native_value = Some(number);
            finding.native_unit = own.map(str::to_owned);
        }
        finding.value = Some(value);
        finding.unit = unit.map(str::to_owned);
        finding.uncertainty = measure.uncertainty.as_ref().map(|stated| Uncertainty {
            value: stated.value,
            means: stated.means.clone(),
        });
        side.value = Some(value);
        side.unit = unit;
    }

    fn why_none(&self, found: Option<&Value>) -> NoValue {
        match found {
            None | Some(Value::Number(_)) => NoValue::NotRead,
            Some(Value::NoFile) => NoValue::NoFile,
            Some(Value::Outside) => NoValue::Outside,
            Some(Value::NoData) => {
                let on_land = self.asked.place.point().and_then(delegation_at).is_some();
                if on_land {
                    NoValue::Empty
                } else {
                    NoValue::AtSea
                }
            }
        }
    }

    /// Where the records of a list were looked for, as a part of a sentence.
    fn where_looked_for(&self) -> String {
        match &self.asked.place {
            Where::Country => "in Tunisia and its waters".to_owned(),
            Where::Unit(unit) => format!("inside {}", unit.division.french_name()),
            Where::Point(_, within_km) => format!("within {within_km} km of the point"),
        }
    }

    /// How many records of a layer there are, as a finding of its own.
    fn counted(&self, count: usize, time: Option<Span>, which: &str) -> Item {
        let mut finding = self.empty(time, self.where_looked_for());
        finding.count = Some(count);
        finding.interpretation = format!("Records {which}: {}.", self.step.offer.holds);
        #[allow(clippy::cast_precision_loss)]
        let side = self.side(Some(count as f64), Some("records"), time);
        Item {
            finding,
            side: Some(side),
        }
    }

    fn places(&self, found: &InLayer) -> Vec<Item> {
        let is_events = matches!(self.step.offer.time, Time::Events(_));
        let time = if is_events {
            self.asked.when
        } else {
            self.time()
        };
        let mut which = self.where_looked_for();
        if let Time::Events(since) = self.step.offer.time {
            let of = self.asked.when.map_or_else(
                || format!(" since {}", since.written()),
                |when| format!(", {}", when.written()),
            );
            which.push_str(&of);
        }
        let shown = match (self.step.role, self.asked.purpose) {
            (route::Role::Primary, Purpose::Locate) => SHOWN_WHEN_ASKED,
            (route::Role::Primary, _) => SHOWN,
            _ => SHOWN_BESIDE,
        };
        let (records, _) = found.records(0..shown);
        let mut items = vec![self.counted(found.features().len(), time, &which)];
        items.extend(records.into_iter().map(|record| {
            let mut finding = self.place(record);
            if finding.observation_date.is_none() {
                finding.observation_date = self.time().map(Span::written);
                finding.observation_period = self.time().map(TimePeriod::of);
            }
            Item {
                finding,
                side: None,
            }
        }));
        items
    }

    fn place(&self, record: FeatureRecord) -> Finding {
        let mut finding = self.empty(None, "one record".to_owned());
        finding.interpretation = match (record.holds_point, record.distance_km) {
            (Some(true), _) => "The point is inside it.".to_owned(),
            (_, Some(km)) => format!("It is {km} km from the point."),
            _ => format!("It is {}.", self.where_looked_for()),
        };
        if let Some(km) = record.off_governorate_km {
            finding.interpretation.push_str(&format!(
                " Its position is {km} km outside the governorate its publisher names, so one of \
                 the two is wrong."
            ));
        }
        finding.geometry = Some(Position {
            latitude: record.latitude,
            longitude: record.longitude,
            point_kind: match record.point_kind {
                PointKind::Published => PositionKind::Published,
                PointKind::Representative => PositionKind::Representative,
            },
        });
        finding.observation_date = record.date;
        finding.name = record.name;
        finding.name_ar = record.name_ar;
        finding.name_ar_script = record.name_ar_script;
        finding.distance_km = record.distance_km;
        finding.details = (!record.details.is_empty()).then_some(record.details);
        finding
    }

    /// The findings of a layer whose records are each a rate of change.
    fn rates(&self, found: &InLayer, answer: &Answer) -> Vec<Item> {
        let text = |n: usize, name: &str| {
            found.features().nth(n).and_then(|(_, feature)| {
                feature?
                    .details
                    .iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, value)| value)
            })
        };
        let number = |n: usize, name: &str| match text(n, name) {
            Some(Detail::Number(number)) => Some(*number),
            _ => None,
        };
        let trusted: Vec<(usize, f64)> = (0..found.features().len())
            .filter(|n| {
                matches!(text(*n, &answer.trusted.0), Some(Detail::Text(word)) if *word == answer.trusted.1)
            })
            .filter_map(|n| Some((n, number(n, &answer.detail)?)))
            .collect();
        let place = self.where_looked_for();
        if matches!(self.asked.place, Where::Point(..)) {
            let nearest: Vec<Item> = trusted
                .iter()
                .take(SHOWN_BESIDE)
                .filter_map(|(n, rate)| self.rate(found, *n, *rate, answer, &number))
                .collect();
            return if nearest.is_empty() {
                vec![self.counted(
                    0,
                    self.time(),
                    &format!("{place} that the publisher trusts"),
                )]
            } else {
                nearest
            };
        }
        let sure = |n: usize| number(n, &answer.chance).is_some_and(|chance| chance <= SURE);
        let count = |is_one: &dyn Fn(f64) -> bool| {
            trusted
                .iter()
                .filter(|(n, rate)| sure(*n) && is_one(*rate))
                .count()
        };
        let chance = format!("with a chance of at most {SURE} that there is no change");
        let of_those = |count: usize, side: &str| {
            let mut item = self.counted(count, self.time(), "");
            item.finding.interpretation = format!("Records {side} 0, {chance}.");
            item
        };
        let mut items = vec![
            self.counted(
                trusted.len(),
                self.time(),
                &format!("{place} that the publisher trusts"),
            ),
            of_those(count(&|rate| rate < 0.0), "below"),
            of_those(count(&|rate| rate > 0.0), "above"),
        ];
        let by_rate = |a: &&(usize, f64), b: &&(usize, f64)| a.1.total_cmp(&b.1);
        let lowest = trusted
            .iter()
            .filter(|(n, rate)| sure(*n) && *rate < 0.0)
            .min_by(by_rate);
        let highest = trusted
            .iter()
            .filter(|(n, rate)| sure(*n) && *rate > 0.0)
            .max_by(by_rate);
        for (extreme, word) in [(lowest, "lowest"), (highest, "highest")] {
            let Some(mut item) =
                extreme.and_then(|(n, rate)| self.rate(found, *n, *rate, answer, &number))
            else {
                continue;
            };
            item.finding.interpretation = format!("The {word} of those rates.");
            items.push(item);
        }
        items
    }

    fn rate(
        &self,
        found: &InLayer,
        n: usize,
        rate: f64,
        answer: &Answer,
        number: &dyn Fn(usize, &str) -> Option<f64>,
    ) -> Option<Item> {
        let record = found.records([n]).0.pop()?;
        let time = self.time();
        let mut finding = self.place(record);
        finding.observation_date = time.map(Span::written);
        finding.observation_period = time.map(TimePeriod::of);
        finding.spatial_support.clone_from(&answer.stands_for);
        finding.interpretation = crate::containing::sentence_case(&self.step.offer.holds) + ".";
        finding.value = Some(rate);
        finding.unit.clone_from(&self.indicator.unit);
        finding.uncertainty = number(n, &answer.error).map(|error| Uncertainty {
            value: error,
            means: "standard error of the rate, by the publisher".to_owned(),
        });
        // What stands in a field of its own is not said twice.
        if let Some(details) = &mut finding.details {
            details.retain(|name, _| {
                *name != answer.detail && *name != answer.error && *name != answer.trusted.0
            });
        }
        let mut side = self.side(Some(rate), self.indicator.unit.as_deref(), time);
        side.uncertainty = finding.uncertainty.as_ref().map(|stated| stated.value);
        Some(Item {
            finding,
            side: Some(side),
        })
    }

    /// Units of the census table, with their population when that is asked.
    fn units(&self, units: &[&'static Division]) -> Vec<Item> {
        let time = self.time();
        if let Some(unit) = self.indicator.unit.as_deref() {
            if units.is_empty() {
                let mut finding = self.empty(time, "no unit".to_owned());
                finding.no_value_reason = Some(NoValueReason::AtSea);
                finding.interpretation = "The point is in no delegation.".to_owned();
                return vec![Item {
                    finding,
                    side: None,
                }];
            }
            return units
                .iter()
                .map(|division| {
                    let mut finding = self.unit(division);
                    #[allow(clippy::cast_precision_loss)]
                    let people = division.population as f64;
                    finding.value = Some(people);
                    finding.unit = Some(unit.to_owned());
                    finding.interpretation = "People counted in the whole unit.".to_owned();
                    Item {
                        finding,
                        side: Some(self.side(Some(people), Some(unit), time)),
                    }
                })
                .collect();
        }
        if matches!(self.asked.place, Where::Country) {
            return [
                (Level::Governorate, "Governorates"),
                (Level::Delegation, "Delegations"),
                (Level::Sector, "Sectors"),
            ]
            .into_iter()
            .map(|(level, word)| {
                let count = divisions::inside(None, level).count();
                let mut item = self.counted(count, time, "");
                item.finding.interpretation = format!("{word} of the {}.", divisions::EDITION);
                item.side = None;
                item
            })
            .collect();
        }
        units
            .iter()
            .map(|division| {
                let mut finding = self.unit(division);
                finding.interpretation = format!(
                    "A {} of the {}.",
                    division.level.as_str(),
                    divisions::EDITION
                );
                Item {
                    finding,
                    side: Some(self.side(None, None, time)),
                }
            })
            .collect()
    }

    fn unit(&self, division: &'static Division) -> Finding {
        let level = division.level.as_str();
        let mut finding = self.empty(
            self.time(),
            format!("the {level} {}", division.french_name()),
        );
        finding.name = Some(division.french_name().to_owned());
        finding.name_ar = Some(division.arabic_name().to_owned());
        finding.name_ar_script = Some(script_label(division.arabic_name()).to_owned());
        let mut details = BTreeMap::from([
            ("level", serde_json::json!(level)),
            ("code", serde_json::json!(division.code)),
        ]);
        if let Some(above) =
            divisions::division(division.governorate()).filter(|above| above.code != division.code)
        {
            details.insert("governorate", serde_json::json!(above.french_name()));
            details.insert("governorate_code", serde_json::json!(above.code));
        }
        finding.details = Some(details);
        finding
    }

    /// The units that hold a point, by the outlines.
    fn containing(&self, found: &Containing) -> Vec<Item> {
        let time = self.time();
        if found.delegations.is_empty() {
            let mut finding = self.empty(time, "no unit".to_owned());
            finding.no_value_reason = Some(NoValueReason::AtSea);
            finding.interpretation = found.nearest.as_ref().map_or_else(
                || "The point is in no delegation.".to_owned(),
                |nearest| {
                    format!(
                        "The point is in no delegation. The nearest is {} ({}), {} km away.",
                        nearest.division.french_name(),
                        nearest.division.code,
                        published_km(nearest.to_border_m)
                    )
                },
            );
            return vec![Item {
                finding,
                side: None,
            }];
        }
        found
            .delegations
            .iter()
            .map(|unit| {
                let km = published_km(unit.to_border_m);
                let mut finding = self.unit(unit.division);
                finding.interpretation = match unit.relation {
                    Relation::Inside => {
                        format!("The point is inside it, {km} km from its border.")
                    }
                    Relation::OnBorder => "The point is on its border.".to_owned(),
                    Relation::Beside => {
                        format!("The point is outside it, {km} km from its border.")
                    }
                };
                Item {
                    finding,
                    side: Some(self.side(None, None, time)),
                }
            })
            .collect()
    }
}

/// Write the word of a finding and its rule.
pub(super) fn judge(finding: &mut Finding, facts: &confidence::Facts) -> confidence::Rule {
    let rule = confidence::rule(facts);
    finding.confidence = rule.word().into();
    finding.confidence_rule = crate::containing::sentence_case(rule.because()) + ".";
    rule
}
