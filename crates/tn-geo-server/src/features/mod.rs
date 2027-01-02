//! `find_geographic_features`: what a publisher maps near a point, in a unit, or by name.
//!
//! `table` says which layers there are, `store` gets one, `read` turns it into records, and
//! this module answers the question from the records.

pub mod offline;
pub mod read;
pub(crate) mod store;
pub(crate) mod table;
pub mod watch;

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::area::{Area, Position};
use tn_geo::distance::published_km;
use tn_geo::nearby::MAX_RADIUS_KM;
use tn_geo::{Coordinate, Shape, containing};
use tn_mcp_common::terms::SourceTerms;
use tn_mcp_common::{
    Caveat, FieldClass, ResultEnvelope, ToolFailure, Window, fold, next_offset, script_label,
    slice_page,
};
use tn_mcp_security::{Budget, Sanitiser};

use self::read::{Feature, LeftOut, Value};
use self::store::{LayerRead, Origin, Store};
pub use self::table::Category;
use crate::areas::{AreaRef, parent};
use crate::evidence::question::{EvidenceArgs, IndicatorId};
use crate::next::ReadyCall;
use crate::point::in_tunisia;
use crate::sources::{RecordedSource, SourceRecord};

/// How many features an answer lists.
pub(crate) const FEATURES: Window = Window::new(50, 200);

/// The radius when a caller gives a point and none.
const DEFAULT_RADIUS_KM: f64 = 25.0;

/// Arguments of `find_geographic_features`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FindFeaturesArgs {
    /// What to look for.
    pub category: Category,
    /// Latitude of the point to search around, in decimal degrees. Needs `near_longitude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_latitude: Option<f64>,
    /// Longitude of the point to search around, in decimal degrees. Needs `near_latitude`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_longitude: Option<f64>,
    /// Radius around the point in kilometres, up to 1,000. Defaults to 25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_km: Option<f64>,
    /// Only inside this governorate or delegation, by name or code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub within: Option<String>,
    /// Words of the name or of a detail, in French or Arabic (translate English ones). Every word
    /// must be there. Case and accents do not matter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// For `earthquake` and `burnt_area`: only from this day on, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from_date: Option<String>,
    /// For the same two: only up to this day, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to_date: Option<String>,
    /// How many to return, 1–200. Defaults to 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = FEATURES.schema())]
    pub limit: Option<u32>,
    /// How many to skip: the `next_offset` an answer gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

impl FindFeaturesArgs {
    /// A question for every feature of a category.
    pub(crate) const fn all(category: Category) -> Self {
        Self {
            category,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            within: None,
            query: None,
            from_date: None,
            to_date: None,
            limit: None,
            offset: None,
        }
    }
}

/// What the publisher draws for a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DrawnAs {
    /// A point.
    Point,
    /// One or more lines.
    Line,
    /// An outline.
    Area,
}

/// What `latitude` and `longitude` of a feature are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointKind {
    /// The publisher's own position for it.
    Published,
    /// A place on or in it that stands for it, or a position that the publisher gives to three
    /// features or more. Not a place to go to.
    Representative,
}

/// One feature.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FeatureRecord {
    /// Its name as published, in French or in the publisher's language. Absent when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its Arabic name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ar: Option<String>,
    /// The script `name_ar` is written in: `arabic`, `latin`, `mixed` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_ar_script: Option<String>,
    /// Decimal degrees.
    pub latitude: f64,
    /// Decimal degrees.
    pub longitude: f64,
    /// Whether that position is the publisher's.
    pub point_kind: PointKind,
    /// What the publisher draws. The outline itself is not returned.
    pub drawn_as: DrawnAs,
    /// Kilometres from the point asked about to the nearest place on it; 0 inside an area.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_km: Option<f64>,
    /// Whether the point asked about is inside it. Only for an area.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds_point: Option<bool>,
    /// Kilometres from this position to the governorate its publisher names for it, when more than
    /// 5. The position or the name is wrong.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off_governorate_km: Option<f64>,
    /// The day or time of an event, in UTC.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// What else the publisher says of it. A unit is at the end of a name: `_m3`, `_ha`, `_km2`.
    #[schemars(with = "serde_json::Map<String, serde_json::Value>")]
    pub details: BTreeMap<&'static str, serde_json::Value>,
    /// The layer it is from, in `layers`.
    pub layer: String,
    /// Its source, in `sources`.
    pub source_id: String,
}

/// Where the records of a layer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadFrom {
    /// The publisher's file or service.
    Publisher,
    /// A dated copy in this program: the publisher did not answer, or its file is too large to
    /// read for a question. The caveat says which.
    Copy,
}

/// A layer that was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LayerUsed {
    /// Its id.
    pub layer: String,
    /// What it holds.
    pub holds: String,
    /// Where it has records.
    pub coverage: String,
    /// What it cannot tell.
    pub limits: String,
    /// How many records it has that can be placed on a map.
    pub records: usize,
    /// How many records were left out: no position, one outside Tunisia, or no name where one is
    /// needed.
    pub left_out: usize,
    /// How many answer the question.
    pub matched: usize,
    /// Whether the publisher answered.
    pub read_from: ReadFrom,
    /// Its source, in `sources`.
    pub source_id: String,
}

/// A layer that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LayerMissing {
    /// Its id.
    pub layer: String,
    /// What it holds.
    pub holds: String,
    /// Why there is nothing from it.
    pub reason: String,
}

/// The features that answer a question.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FeaturesFound {
    /// What was looked for.
    // The values are in the input schema. A second list of them costs every client 300 bytes.
    #[schemars(with = "String")]
    pub category: Category,
    /// The governorate or delegation that `within` was read as.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<AreaRef>,
    /// The features: nearest first with a point, newest first for events, else as published.
    pub features: Vec<FeatureRecord>,
    /// How many there are before the limit, over all layers.
    pub matched: usize,
    /// Offset for the next page, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// The layers that were read.
    pub layers: Vec<LayerUsed>,
    /// The layers that could not be read. What they hold is missing from `features`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers_unavailable: Vec<LayerMissing>,
    /// A call that goes on from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_call: Option<ReadyCall>,
    /// What to know before this is used.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The sources that `source_id` names.
    pub sources: Vec<SourceRecord>,
}

/// The fields that are not the publisher's own values.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("features[].latitude", FieldClass::Calculated),
    ("features[].longitude", FieldClass::Calculated),
    ("features[].distance_km", FieldClass::Calculated),
    ("features[].holds_point", FieldClass::Calculated),
    ("features[].off_governorate_km", FieldClass::Calculated),
    ("features[].date", FieldClass::Transformed),
    ("features[].details", FieldClass::Transformed),
];

/// What a caller asked, checked.
struct Question {
    near: Option<(Coordinate, f64)>,
    within: Option<Unit>,
    words: Vec<String>,
    /// The first and the last day of an event, both included.
    days: (Option<String>, Option<String>),
}

/// A unit and its outlines.
struct Unit {
    named: AreaRef,
    areas: Vec<&'static Area>,
}

/// A feature that answers the question: where it is in its layer, and how far.
struct Hit<'a> {
    read: usize,
    row: usize,
    feature: &'a Feature,
    metres: Option<f64>,
}

impl Question {
    fn read(args: &FindFeaturesArgs) -> Result<(Self, Vec<String>), ToolFailure> {
        let given = |text: &Option<String>| {
            text.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        };
        let mut notes = Vec::new();
        let near = match (args.near_latitude, args.near_longitude) {
            (Some(latitude), Some(longitude)) => {
                let asked = args.within_km.unwrap_or(DEFAULT_RADIUS_KM);
                if !(asked.is_finite() && asked > 0.0) {
                    return Err(ToolFailure::invalid_arguments(format!(
                        "`within_km` must be a number above 0; got {asked}"
                    )));
                }
                if asked > MAX_RADIUS_KM {
                    notes.push(format!(
                        "`within_km` was brought down to {MAX_RADIUS_KM}, which covers the country."
                    ));
                }
                Some((in_tunisia(latitude, longitude)?, asked.min(MAX_RADIUS_KM)))
            }
            (None, None) if args.within_km.is_some() => {
                return Err(ToolFailure::invalid_arguments(
                    "`within_km` needs a point: `near_latitude` and `near_longitude`",
                ));
            }
            (None, None) => None,
            _ => {
                return Err(ToolFailure::invalid_arguments(
                    "a point needs both `near_latitude` and `near_longitude`",
                ));
            }
        };
        let within = given(&args.within)
            .map(|name| -> Result<Unit, ToolFailure> {
                let division = parent(&name)?;
                let areas = containing::areas().map_or_else(Vec::new, |a| a.of(division.code));
                if areas.is_empty() {
                    return Err(ToolFailure::invalid_arguments(format!(
                        "this server has no outline of {} ({})",
                        division.french_name(),
                        division.code
                    ))
                    .suggesting("Ask around a point with `near_latitude` and `near_longitude`."));
                }
                Ok(Unit {
                    named: AreaRef::from(division),
                    areas,
                })
            })
            .transpose()?;
        let day = |name: &str, text: &Option<String>| {
            given(text)
                .map(|text| {
                    if table::of(args.category).all(|layer| layer.date.is_none()) {
                        return Err(ToolFailure::invalid_arguments(format!(
                            "`{name}` is for events: the records of this category have no date"
                        ))
                        .suggesting(format!("Drop `{name}`.")));
                    }
                    tn_geo::day::written(&text).ok_or_else(|| {
                        ToolFailure::invalid_arguments(format!(
                            "`{name}` is not a day written as YYYY-MM-DD: {text}"
                        ))
                    })
                })
                .transpose()
        };
        let days = (
            day("from_date", &args.from_date)?,
            day("to_date", &args.to_date)?,
        );
        if let (Some(from), Some(to)) = &days
            && from > to
        {
            return Err(
                ToolFailure::invalid_arguments("`from_date` is after `to_date`")
                    .suggesting("Exchange the two."),
            );
        }
        let words = given(&args.query)
            .map(|query| fold(&query).split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default();
        Ok((
            Self {
                near,
                within,
                words,
                days,
            },
            notes,
        ))
    }

    /// Metres to the feature when it answers the question: `Some(None)` without a point.
    fn admits(&self, feature: &Feature) -> Option<Option<f64>> {
        if !happened_within(feature.date.as_deref(), &self.days) {
            return None;
        }
        if let Some(unit) = &self.within
            && !unit
                .areas
                .iter()
                .any(|area| area.position_of(feature.place) != Position::Outside)
        {
            return None;
        }
        if !self.words.is_empty() && !says(feature, &self.words) {
            return None;
        }
        match self.near {
            None => Some(None),
            Some((point, km)) => feature.shape.metres_within(point, km * 1_000.0).map(Some),
        }
    }
}

/// Whether an event is of these days. One without a date is not, when a day is asked for.
fn happened_within(date: Option<&str>, (from, to): &(Option<String>, Option<String>)) -> bool {
    // A time in UTC begins with its day.
    let day = date.map(|date| date.get(..10).unwrap_or(date));
    let after = |from: &String| day.is_some_and(|day| day >= from.as_str());
    let before = |to: &String| day.is_some_and(|day| day <= to.as_str());
    from.as_ref().is_none_or(after) && to.as_ref().is_none_or(before)
}

/// Whether the names and the texts of a feature hold every word.
fn says(feature: &Feature, words: &[String]) -> bool {
    let mut all = String::new();
    let details = feature.details.iter().filter_map(|(_, value)| match value {
        Value::Text(text) => Some(text.as_str()),
        Value::Number(_) => None,
    });
    for text in feature
        .name
        .iter()
        .chain(&feature.name_ar)
        .map(String::as_str)
        .chain(details)
    {
        all.push_str(&fold(text));
        all.push(' ');
    }
    words.iter().all(|word| all.contains(word.as_str()))
}

/// The answer of `find_geographic_features`.
///
/// # Errors
///
/// An `invalid_arguments` failure for half a point, a point outside Tunisia, a unit that is not
/// one, a date for a category without dates and an offset past the end. When no layer of the
/// category could be read: why the first could not.
pub(crate) async fn find(
    store: &Store,
    args: &FindFeaturesArgs,
) -> Result<ResultEnvelope<FeaturesFound>, ToolFailure> {
    let (question, mut notes) = Question::read(args)?;
    let asked: Vec<_> = table::of(args.category).collect();
    let answers = futures::future::join_all(asked.iter().map(|layer| store.read(layer))).await;

    let mut read: Vec<LayerRead> = Vec::new();
    let mut missing: Vec<LayerMissing> = Vec::new();
    let mut first_failure = None;
    for (layer, answer) in asked.iter().zip(answers) {
        match answer {
            Ok(layer) => read.push(layer),
            Err(failure) => {
                missing.push(LayerMissing {
                    layer: layer.id.clone(),
                    holds: layer.holds.clone(),
                    reason: failure.message().to_owned(),
                });
                first_failure.get_or_insert(failure);
            }
        }
    }
    if read.is_empty()
        && let Some(failure) = first_failure
    {
        return Err(failure);
    }

    let (hits, matched_per_layer) = hits(&question, &read);
    let offset = args.offset.unwrap_or(0) as usize;
    let shown = slice_page(&hits, offset, FEATURES.resolve_usize(args.limit))?;
    let mut clean = Sanitiser::new(Budget::default());
    let features: Vec<FeatureRecord> = shown
        .iter()
        .map(|hit| record(hit, &read, &mut clean))
        .collect();

    notes.extend(what_to_know(&question, &read, &features, hits.len()));
    let sources = sources(&read, question.within.is_some(), store.now());
    let layers = read
        .iter()
        .zip(&matched_per_layer)
        .map(|(layer, matched)| LayerUsed {
            layer: layer.layer.id.clone(),
            holds: layer.layer.holds.clone(),
            coverage: layer.layer.coverage.clone(),
            limits: layer.layer.limits.clone(),
            records: layer.data.features.len(),
            left_out: layer.data.without(),
            matched: *matched,
            read_from: match layer.origin {
                Origin::Publisher(_) => ReadFrom::Publisher,
                Origin::Copy(..) => ReadFrom::Copy,
            },
            source_id: layer.layer.source.clone(),
        })
        .collect();
    let caveats = caveats(&read, &missing, &clean);
    let next_offset = next_offset(offset, features.len(), hits.len());
    let found = FeaturesFound {
        category: args.category,
        within: question.within.map(|unit| unit.named),
        next_offset,
        next_call: next_call(args, next_offset)?,
        matched: hits.len(),
        features,
        layers,
        layers_unavailable: missing,
        notes,
        sources,
    };
    Ok(envelope(found, &read, caveats, store.now()))
}

/// The next page. At the end, the same place asked of the tool that says how sure it is and what
/// is missing, which takes no words of a name and no days.
fn next_call(
    args: &FindFeaturesArgs,
    next_offset: Option<u32>,
) -> Result<Option<ReadyCall>, ToolFailure> {
    if let Some(offset) = next_offset {
        let page = FindFeaturesArgs {
            offset: Some(offset),
            ..args.clone()
        };
        return ReadyCall::of("find_geographic_features", &page).map(Some);
    }
    if args.query.is_some() || args.from_date.is_some() || args.to_date.is_some() {
        return Ok(None);
    }
    let question = EvidenceArgs {
        within: args.within.clone(),
        latitude: args.near_latitude,
        longitude: args.near_longitude,
        within_km: args.within_km,
        ..EvidenceArgs::about(IndicatorId(args.category.word().to_owned()))
    };
    ReadyCall::of("get_geographic_evidence", &question).map(Some)
}

/// The features of the layers that answer the question, in the order of an answer, and how many
/// of each layer.
fn hits<'a>(question: &Question, read: &'a [LayerRead]) -> (Vec<Hit<'a>>, Vec<usize>) {
    let mut hits: Vec<Hit<'a>> = Vec::new();
    let mut matched_per_layer = Vec::with_capacity(read.len());
    for (n, layer) in read.iter().enumerate() {
        let before = hits.len();
        hits.extend(
            layer
                .data
                .features
                .iter()
                .enumerate()
                .filter_map(|(row, feature)| {
                    Some(Hit {
                        read: n,
                        row,
                        feature,
                        metres: question.admits(feature)?,
                    })
                }),
        );
        matched_per_layer.push(hits.len() - before);
    }
    if question.near.is_some() {
        hits.sort_by(|a, b| {
            let km = |hit: &Hit<'_>| hit.metres.map_or(f64::INFINITY, published_km);
            km(a)
                .total_cmp(&km(b))
                .then((a.read, a.row).cmp(&(b.read, b.row)))
        });
    } else {
        // Newest first. Records without a date keep the publisher's order.
        hits.sort_by(|a, b| {
            b.feature
                .date
                .cmp(&a.feature.date)
                .then((a.read, a.row).cmp(&(b.read, b.row)))
        });
    }
    (hits, matched_per_layer)
}

/// What one layer has for a question, for an answer that brings several sources together.
#[derive(Debug)]
pub(crate) struct InLayer {
    read: [LayerRead; 1],
    /// The features that answer, in the order of `find_geographic_features`: the row of each and
    /// its metres from the point.
    hits: Vec<(usize, Option<f64>)>,
}

impl InLayer {
    /// The layer, and where it was read.
    pub(crate) const fn read(&self) -> &LayerRead {
        let [read] = &self.read;
        read
    }

    /// The features that answer, in order.
    pub(crate) fn features(&self) -> impl ExactSizeIterator<Item = (usize, Option<&Feature>)> {
        self.hits
            .iter()
            .enumerate()
            .map(|(n, (row, _))| (n, self.read().data.features.get(*row)))
    }

    /// The records of some of them, by their place in the order, and what there is to say of
    /// the layer and of their texts.
    pub(crate) fn records(
        &self,
        which: impl IntoIterator<Item = usize>,
    ) -> (Vec<FeatureRecord>, Vec<Caveat>) {
        let mut clean = Sanitiser::new(Budget::default());
        let records = which
            .into_iter()
            .filter_map(|n| self.hits.get(n))
            .filter_map(|(row, metres)| {
                let hit = Hit {
                    read: 0,
                    row: *row,
                    feature: self.read().data.features.get(*row)?,
                    metres: *metres,
                };
                Some(record(&hit, &self.read, &mut clean))
            })
            .collect();
        (records, caveats(&self.read, &[], &clean))
    }

    /// Whether the publisher answered.
    pub(crate) const fn read_from(&self) -> ReadFrom {
        match self.read().origin {
            Origin::Publisher(_) => ReadFrom::Publisher,
            Origin::Copy(..) => ReadFrom::Copy,
        }
    }

    /// The source, as it was read.
    pub(crate) fn source(&self, now: u64) -> Option<SourceRecord> {
        sources(&self.read, false, now).pop()
    }

    /// When it was read, in seconds since 1970.
    pub(crate) fn read_on(&self, now: u64) -> u64 {
        read_on(self.read(), now)
    }
}

/// Ask one layer.
///
/// # Errors
///
/// As [`find`], for this layer alone.
pub(crate) async fn in_layer(
    store: &Store,
    layer: &'static table::Layer,
    args: &FindFeaturesArgs,
) -> Result<InLayer, ToolFailure> {
    let (question, _) = Question::read(args)?;
    let read = [store.read(layer).await?];
    let hits = hits(&question, &read)
        .0
        .iter()
        .map(|hit| (hit.row, hit.metres))
        .collect();
    Ok(InLayer { read, hits })
}

/// When a layer was read from its publisher, or the day of its copy.
fn read_on(layer: &LayerRead, now: u64) -> u64 {
    match &layer.origin {
        Origin::Publisher(age) => age.fetched_at(now),
        Origin::Copy(copy, _) => crate::sources::day_unix(&copy.head.retrieved),
    }
}

fn record(hit: &Hit<'_>, read: &[LayerRead], clean: &mut Sanitiser) -> FeatureRecord {
    let feature = hit.feature;
    let (layer, source_id) = read.get(hit.read).map_or_else(Default::default, |layer| {
        (layer.layer.id.clone(), layer.layer.source.clone())
    });
    let name_ar = clean.optional(feature.name_ar.as_deref());
    let drawn_as = match &feature.shape {
        Shape::Point(_) => DrawnAs::Point,
        Shape::Lines(_) => DrawnAs::Line,
        Shape::Area(_) => DrawnAs::Area,
    };
    FeatureRecord {
        name: clean.optional(feature.name.as_deref()),
        name_ar_script: name_ar.as_deref().map(|name| script_label(name).to_owned()),
        name_ar,
        latitude: feature.place.latitude(),
        longitude: feature.place.longitude(),
        point_kind: if feature.shape.is_a_point() && !feature.shared {
            PointKind::Published
        } else {
            PointKind::Representative
        },
        drawn_as,
        distance_km: hit.metres.map(published_km),
        holds_point: (drawn_as == DrawnAs::Area)
            .then(|| hit.metres.map(|metres| metres <= 0.0))
            .flatten(),
        off_governorate_km: feature.astray.map(published_km),
        date: feature.date.clone(),
        details: feature
            .details
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    Value::Number(number) => serde_json::json!(number),
                    Value::Text(text) => serde_json::Value::String(clean.text(text)),
                };
                (*name, value)
            })
            .collect(),
        layer,
        source_id,
    }
}

fn what_to_know(
    question: &Question,
    read: &[LayerRead],
    shown: &[FeatureRecord],
    matched: usize,
) -> Vec<String> {
    let mut notes = Vec::new();
    if matched == 0 {
        notes.push(
            "Nothing in these layers answers this. That is a fact about the layers and not about \
             the place: see `coverage` and `limits` of each."
                .to_owned(),
        );
    }
    if read.len() > 1 {
        notes.push(
            "Several layers were read and nothing was merged: one place can be in two of them."
                .to_owned(),
        );
    }
    if shown.iter().any(|f| f.drawn_as != DrawnAs::Point) {
        let mut note = "A line or an area has one position here that stands for it.".to_owned();
        if shown.iter().any(|f| f.distance_km.is_some()) {
            note.push_str(" `distance_km` is to the nearest place on it.");
        }
        notes.push(note);
    }
    if shown
        .iter()
        .any(|f| f.drawn_as == DrawnAs::Point && f.point_kind == PointKind::Representative)
    {
        notes.push(
            "Some positions are given to three features or more: the publisher placed them \
             together, in a town for example."
                .to_owned(),
        );
    }
    if shown.iter().any(|f| f.off_governorate_km.is_some()) {
        notes.push(
            "A feature with `off_governorate_km` lies far outside the governorate its publisher \
             names: do not give it as the nearest without saying so."
                .to_owned(),
        );
    }
    if question.within.is_some() {
        notes.push(
            "`within` was applied with the World Bank's outlines, which are not the legal limits. \
             Near a border a feature can be listed on the wrong side."
                .to_owned(),
        );
    }
    for layer in read {
        if let Origin::Copy(copy, _) = &layer.origin {
            notes.push(format!(
                "`{}` is from a copy of {}. Say so when you use it.",
                layer.layer.id, copy.head.retrieved
            ));
        }
        if let Some(count) = layer.data.left_out.get(&LeftOut::TooMany) {
            notes.push(format!(
                "`{}` has {count} more records than this server keeps.",
                layer.layer.id
            ));
        }
    }
    notes
}

fn sources(read: &[LayerRead], outlines: bool, now: u64) -> Vec<SourceRecord> {
    let mut sources: Vec<SourceRecord> = read
        .iter()
        .filter_map(|layer| {
            let source = tn_geo::catalog::source(&layer.layer.source)?;
            Some(match &layer.origin {
                Origin::Publisher(age) => {
                    SourceRecord::read_at(source, layer.layer.address(), age.fetched_at(now))
                }
                Origin::Copy(copy, _) => SourceRecord::copied(source, &copy.head),
            })
        })
        .collect();
    if outlines {
        sources.extend(RecordedSource::Outlines.record());
    }
    sources
}

fn caveats(read: &[LayerRead], missing: &[LayerMissing], clean: &Sanitiser) -> Vec<Caveat> {
    let mut caveats: Vec<Caveat> = missing
        .iter()
        .map(|layer| Caveat::PartialCoverage {
            detail: format!(
                "`{}` could not be read, so {} are missing: {}",
                layer.layer, layer.holds, layer.reason
            ),
        })
        .collect();
    for layer in read {
        match &layer.origin {
            Origin::Copy(copy, why) => caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "`{}` is from a copy of {} and not from the publisher today ({why})",
                    layer.layer.id, copy.head.retrieved
                ),
            }),
            Origin::Publisher(age) if age.is_stale() => caveats.push(Caveat::Stale {
                age_seconds: age.age().as_secs(),
            }),
            Origin::Publisher(_) => {}
        }
        if layer.data.cut {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "the service behind `{}` holds more records than it gave",
                    layer.layer.id
                ),
            });
        }
        if let Some(host) = &layer.plaintext {
            caveats.push(Caveat::PlaintextTransport { host: host.clone() });
        }
    }
    caveats.extend(tn_mcp_common::text_caveats(clean));
    caveats
}

/// The answer with its provenance: the first layer is named, the others contribute, and the
/// answer is as old as the oldest of them.
fn envelope(
    found: FeaturesFound,
    read: &[LayerRead],
    caveats: Vec<Caveat>,
    now: u64,
) -> ResultEnvelope<FeaturesFound> {
    let refs: Vec<&str> = read
        .iter()
        .filter_map(|layer| tn_geo::catalog::source(&layer.layer.source))
        .filter_map(|source| source.terms_ref.as_deref())
        .chain(
            found
                .within
                .is_some()
                .then_some(RecordedSource::Outlines.id()),
        )
        .collect();
    let first = refs.first().copied().unwrap_or_default();
    let address = read.first().map_or("", |layer| layer.layer.address());
    let oldest = read
        .iter()
        .map(|layer| read_on(layer, now))
        .min()
        .unwrap_or(now);
    let terms = SourceTerms::for_portal(first).with_contributing(refs.iter().copied());
    let envelope = ResultEnvelope::for_portal(found, first, address, oldest)
        .with_field_classes(FIELD_CLASSES)
        .with_terms(terms);
    caveats
        .into_iter()
        .fold(envelope, ResultEnvelope::with_caveat)
}
