//! `read_grid_values`: what the grid of a publisher holds at one point.
//!
//! `table` says which grids there are, `period` which of their months and years are asked for,
//! `address` which file holds the point, `store` reads the cell, and this module puts the values
//! together. Nothing is worked out between cells, over cells or over time (ADR-0036).

pub(crate) mod address;
pub(crate) mod period;
pub(crate) mod store;
pub(crate) mod table;

use std::collections::BTreeMap;

use futures::stream::{self, StreamExt as _};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::Coordinate;
use tn_mcp_common::terms::SourceTerms;
use tn_mcp_common::{CacheAge, Caveat, FieldClass, ResultEnvelope, ToolErrorKind, ToolFailure};

use self::period::{Asked, Period, asked, month_of};
use self::store::{Found, Store, Value, valued};
pub use self::table::GridLayer;
use self::table::{Layer, Measure, ReadBy, layers};
use crate::evidence::question::{EvidenceArgs, IndicatorId};
use crate::next::ReadyCall;
use crate::point::in_tunisia;
use crate::sources::{SourceRecord, day_unix};

/// How many months or years one call reads.
pub(crate) const MAX_STEPS: usize = 12;

/// How many steps back the newest file is looked for. The slowest of these publishers is two
/// months behind.
const NEWEST_WITHIN: usize = 4;

/// How many cells are read at once. The pace of each publisher is kept by its client; this keeps
/// the queue for it short.
const AT_ONCE: usize = 4;

/// Where every grid was compared with another reader: the capital, the aquifer of a study in the
/// north, the centre, the west, the gulf, the desert, and a lake and a forest, without which the
/// grids of water and of trees would hold nothing but zeros.
#[doc(hidden)]
pub const TEST_POINTS: [(&str, f64, f64); 8] = [
    ("Tunis", 36.806, 10.181),
    ("Ras Jebel", 37.215, 10.12),
    ("Kairouan", 35.678, 10.096),
    ("Gafsa", 34.425, 8.784),
    ("Gabes", 33.881, 10.098),
    ("Sahara", 31.5, 9.5),
    ("Ichkeul", 37.165, 9.67),
    ("Kroumirie", 36.7234, 8.7789),
];

/// The ids of the layers of the table.
#[doc(hidden)]
pub fn grid_ids() -> impl Iterator<Item = &'static str> {
    layers().iter().map(|layer| layer.id.as_str())
}

/// Arguments of `read_grid_values`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadGridArgs {
    /// The layer to read. `list_geographic_layers` with `kind` `grids` says what each holds.
    pub layer: GridLayer,
    /// Latitude of the point, in decimal degrees.
    pub latitude: f64,
    /// Longitude of the point, in decimal degrees.
    pub longitude: f64,
    /// For a layer with a map a month or a year: the first one, `2025-03` or `2025`. Alone it is
    /// that month or year. Omit for the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub from: Option<String>,
    /// The last one. At most 12 are read; `next_from` of the answer says where to go on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub to: Option<String>,
}

/// What a number of an answer is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MeasureRecord {
    /// Its name, as in `values`.
    pub measure: String,
    /// What it is.
    pub holds: String,
    /// Its unit. Absent for a class.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Why there is no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Absent {
    /// The publisher left the cell empty: cloud, sea, or nothing known.
    NoData,
    /// The layer does not reach this point.
    Outside,
    /// The publisher has no file for this place or this time.
    NoFile,
    /// The publisher did not answer. Ask again later.
    NotRead,
}

/// One value.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CellValue {
    /// Which of `measures` it is.
    pub measure: String,
    /// The month or year. Only for a layer with steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    /// The number in the cell, or the code of its class. Absent when there is none: see `absent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// What the code means.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Why there is no value. It is not zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub absent: Option<Absent>,
    /// The file or the service it was read from.
    pub address: String,
    /// The day the publisher's site says the file last changed. The date of the data is in `data`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_date: Option<String>,
}

/// What a grid holds at a point.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct GridValues {
    /// The layer that was read.
    pub layer: String,
    /// What it holds.
    pub holds: String,
    /// The side of a cell in metres, about. It says how much ground one value stands for, and
    /// not how right it is.
    pub cell_metres: u32,
    /// What time the values are about.
    pub data: String,
    /// Where it has values.
    pub coverage: String,
    /// What it cannot tell.
    pub limits: String,
    /// What each number is.
    pub measures: Vec<MeasureRecord>,
    /// The values of the cell that holds the point, oldest first.
    pub values: Vec<CellValue>,
    /// The `from` of the next call, when more months or years were asked for than one call reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_from: Option<String>,
    /// A call that goes on from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_call: Option<ReadyCall>,
    /// The source that `source_id` names.
    pub sources: Vec<SourceRecord>,
    /// The source of every value, in `sources`.
    pub source_id: String,
}

/// The fields that are not the publisher's own values.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("values[].value", FieldClass::Transformed),
    ("values[].class", FieldClass::Transformed),
    ("values[].file_date", FieldClass::Transformed),
];

/// One cell to read.
#[derive(Debug, Clone, Copy)]
struct Job {
    measure: &'static Measure,
    period: Option<Period>,
}

/// What came of it.
type Outcome = (Job, Result<Found, ToolFailure>);

fn layer_called(name: &str) -> Result<&'static Layer, ToolFailure> {
    layers()
        .iter()
        .find(|layer| layer.id == name)
        .ok_or_else(|| {
            let ids: Vec<&str> = layers().iter().map(|layer| layer.id.as_str()).collect();
            ToolFailure::invalid_arguments("`layer` is not one of this server's grids")
                .suggesting(format!("The grids are {}.", ids.join(", ")))
        })
}

/// The steps to read, as the caller and the publisher's calendar have them.
fn steps(layer: &Layer, args: &ReadGridArgs, now: u64) -> Result<Option<Asked>, ToolFailure> {
    let given = |text: &Option<String>| {
        text.as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let (from, to) = (given(&args.from), given(&args.to));
    let Some(steps) = &layer.steps else {
        if from.is_some() || to.is_some() {
            return Err(ToolFailure::invalid_arguments(format!(
                "`{}` is one map and not a series; it is about {}",
                layer.id, layer.data
            ))
            .suggesting("Leave out `from` and `to`."));
        }
        return Ok(None);
    };
    let last = month_of(now)
        .and_then(|today| steps.newest_possible(today))
        .ok_or_else(|| {
            ToolFailure::new(
                ToolErrorKind::Internal,
                format!("no step of {} is over", layer.id),
            )
        })?;
    asked(
        from.as_deref(),
        to.as_deref(),
        steps.every,
        (steps.first(), last),
        MAX_STEPS,
    )
    .map(Some)
}

/// What of a layer is read.
#[derive(Clone, Copy)]
struct Part {
    layer: &'static Layer,
    measures: &'static [Measure],
}

impl Part {
    fn whole(layer: &'static Layer) -> Self {
        Self {
            layer,
            measures: &layer.measure,
        }
    }
}

/// Read every measure of `part` for each of `periods`.
async fn read(
    store: &Store,
    part: Part,
    place: Coordinate,
    periods: &[Option<Period>],
) -> Vec<Outcome> {
    let layer = part.layer;
    let jobs: Vec<Job> = periods
        .iter()
        .flat_map(|period| {
            part.measures.iter().map(|measure| Job {
                measure,
                period: *period,
            })
        })
        .collect();
    let address = |job: &Job| {
        address::address(
            &job.measure.url,
            layer.tile.as_ref(),
            layer.decimals,
            place,
            job.period,
        )
    };
    if layer.read == ReadBy::Point {
        return answered(
            store,
            jobs.into_iter().map(|job| (job, address(&job))).collect(),
        )
        .await;
    }
    stream::iter(jobs)
        .map(|job| async move {
            let found = store.cell(layer, job.measure, address(&job), place).await;
            (job, found)
        })
        .buffered(AT_ONCE)
        .collect()
        .await
}

/// Ask a service for one point: once for each address, however many of its numbers are wanted.
async fn answered(store: &Store, jobs: Vec<(Job, String)>) -> Vec<Outcome> {
    let mut answers: BTreeMap<String, Result<serde_json::Value, ToolFailure>> = BTreeMap::new();
    for (_, address) in &jobs {
        if !answers.contains_key(address) {
            answers.insert(address.clone(), store.point(address).await);
        }
    }
    jobs.into_iter()
        .map(|(job, address)| {
            let found = match answers.get(&address) {
                Some(Ok(answer)) => Ok(Found {
                    value: pointed(answer, job.measure),
                    address,
                    file_date: None,
                    age: CacheAge::NOW,
                }),
                Some(Err(failure)) => Err(failure.clone()),
                None => Err(ToolFailure::new(
                    ToolErrorKind::Internal,
                    "a service was not asked",
                )),
            };
            (job, found)
        })
        .collect()
}

/// The number of a service's answer. One of them writes its numbers as text.
fn pointed(answer: &serde_json::Value, measure: &Measure) -> Value {
    let number = measure
        .pointer
        .as_deref()
        .and_then(|pointer| answer.pointer(pointer))
        .and_then(|value| match value {
            serde_json::Value::String(text) => text.trim().parse().ok(),
            other => other.as_f64(),
        });
    number.map_or(Value::NoData, |number| valued(number, measure))
}

/// The answer of `read_grid_values`.
///
/// # Errors
///
/// An `invalid_arguments` failure for a layer that is not one, a point outside Tunisia and a time
/// that the layer does not have. When no value could be read: why the first could not.
pub(crate) async fn values_at(
    store: &Store,
    args: &ReadGridArgs,
) -> Result<ResultEnvelope<GridValues>, ToolFailure> {
    let layer = layer_called(&args.layer.0)?;
    let place = in_tunisia(args.latitude, args.longitude)?;
    let (outcomes, left_out) = match steps(layer, args, store.now())? {
        None => (read(store, Part::whole(layer), place, &[None]).await, None),
        Some(Asked::Steps { steps, left_out }) => {
            let steps: Vec<Option<Period>> = steps.into_iter().map(Some).collect();
            (
                read(store, Part::whole(layer), place, &steps).await,
                left_out,
            )
        }
        Some(Asked::Newest(last)) => {
            let (found, _) = newest(store, Part::whole(layer), place, last, NEWEST_WITHIN).await;
            (found, None)
        }
    };
    let failed = outcomes
        .iter()
        .filter_map(|(_, found)| found.as_ref().err());
    if failed.clone().count() == outcomes.len()
        && let Some(first) = failed.clone().next()
    {
        return Err(first.clone());
    }
    let next_call = next_call(layer, args, left_out)?;
    Ok(envelope(layer, outcomes, left_out, next_call, store.now()))
}

/// Which maps of a layer one number is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Maps {
    /// The only one.
    One,
    /// The newest, looked for among this many, the last possible one first.
    Newest(Period, usize),
    /// Every one from the first to the last.
    Between(Period, Period),
}

/// One number of a layer at one place, for an answer that brings several sources together.
#[derive(Debug)]
pub(crate) struct Cells {
    pub layer: &'static Layer,
    pub measure: &'static Measure,
    /// Oldest first. Without a period for a layer that is one map.
    pub values: Vec<(Option<Period>, Result<Found, ToolFailure>)>,
    /// How many maps were looked at.
    pub reads: usize,
}

/// Read the number `measure` of the layer `id` at `place`.
///
/// # Errors
///
/// When every read failed: why the first did. A layer or a number that the table does not have is
/// an `internal` failure, because the caller is this program.
pub(crate) async fn cells(
    store: &Store,
    (id, measure): (&str, &str),
    place: Coordinate,
    maps: Maps,
) -> Result<Cells, ToolFailure> {
    let layer = layer_called(id)?;
    let at = layer
        .measure
        .iter()
        .position(|known| known.name == measure)
        .ok_or_else(|| ToolFailure::internal(format!("{id} has no number {measure}")))?;
    let measures = layer.measure.get(at..=at).unwrap_or_default();
    let part = Part { layer, measures };
    let (outcomes, looked_at) = match maps {
        Maps::One => (read(store, part, place, &[None]).await, 1),
        Maps::Newest(last, most) => newest(store, part, place, last, most).await,
        Maps::Between(first, last) => {
            let steps: Vec<Option<Period>> =
                std::iter::successors(Some(first), |step| Some(step.next()))
                    .take_while(|step| *step <= last)
                    .take(MAX_STEPS)
                    .map(Some)
                    .collect();
            (read(store, part, place, &steps).await, steps.len())
        }
    };
    let none_read = outcomes.iter().all(|(_, found)| found.is_err());
    if none_read && let Some((_, Err(first))) = outcomes.first() {
        return Err(first.clone());
    }
    let measure = measures
        .first()
        .ok_or_else(|| ToolFailure::internal(format!("{id} has no number")))?;
    Ok(Cells {
        layer,
        measure,
        values: outcomes
            .into_iter()
            .map(|(job, found)| (job.period, found))
            .collect(),
        reads: looked_at,
    })
}

/// The newest step that the publisher has a file for, among the last `most`, and how many of
/// them were looked at.
async fn newest(
    store: &Store,
    part: Part,
    place: Coordinate,
    last: Period,
    most: usize,
) -> (Vec<Outcome>, usize) {
    let mut step = last;
    let mut outcomes = Vec::new();
    let mut looked_at = 0;
    while looked_at < most {
        looked_at += 1;
        outcomes = read(store, part, place, &[Some(step)]).await;
        let none = outcomes
            .iter()
            .all(|(_, found)| matches!(found, Ok(found) if found.value == Value::NoFile));
        if !none {
            break;
        }
        step = step.before();
    }
    (outcomes, looked_at)
}

/// One value of an answer.
fn record((job, found): &Outcome) -> CellValue {
    let empty = CellValue {
        measure: job.measure.name.clone(),
        period: job.period.map(Period::written),
        value: None,
        class: None,
        absent: None,
        address: String::new(),
        file_date: None,
    };
    let Ok(found) = found else {
        return CellValue {
            absent: Some(Absent::NotRead),
            address: job.measure.url.clone(),
            ..empty
        };
    };
    let (value, absent) = match found.value {
        Value::Number(number) => (Some(number), None),
        Value::NoData => (None, Some(Absent::NoData)),
        Value::Outside => (None, Some(Absent::Outside)),
        Value::NoFile => (None, Some(Absent::NoFile)),
    };
    CellValue {
        value,
        class: value.and_then(|code| class(job.measure, code)),
        absent,
        address: found.address.clone(),
        file_date: found.file_date.map(day),
        ..empty
    }
}

/// The day of a time.
fn day(unix: u64) -> String {
    tn_mcp_common::rfc3339_utc(unix).chars().take(10).collect()
}

/// What the publisher calls a code. A code it has no word for is said to have none.
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
pub(crate) fn class(measure: &Measure, code: f64) -> Option<String> {
    if measure.classes.is_empty() {
        return None;
    }
    let named = measure
        .classes
        .iter()
        .find(|(known, _)| *known as f64 == code);
    Some(named.map_or_else(
        || "a code that the publisher's legend does not explain".to_owned(),
        |(_, name)| name.clone(),
    ))
}

/// The months or years that are left. When none are, the first number of the layer asked of the
/// tool that checks it against another source.
fn next_call(
    layer: &Layer,
    args: &ReadGridArgs,
    left_out: Option<Period>,
) -> Result<Option<ReadyCall>, ToolFailure> {
    if let Some(from) = left_out {
        let rest = ReadGridArgs {
            from: Some(from.written()),
            ..args.clone()
        };
        return ReadyCall::of("read_grid_values", &rest).map(Some);
    }
    let Some(indicator) = layer.measure.iter().find_map(|one| one.serves.clone()) else {
        return Ok(None);
    };
    let question = EvidenceArgs {
        latitude: Some(args.latitude),
        longitude: Some(args.longitude),
        from: args.from.clone(),
        to: args.to.clone(),
        ..EvidenceArgs::about(IndicatorId(indicator))
    };
    ReadyCall::of("get_geographic_evidence", &question).map(Some)
}

/// The answer with its provenance. It is as old as the oldest part of it that came from memory.
fn envelope(
    layer: &'static Layer,
    outcomes: Vec<Outcome>,
    left_out: Option<Period>,
    next_call: Option<ReadyCall>,
    now: u64,
) -> ResultEnvelope<GridValues> {
    let mut caveats = Vec::new();
    for (job, found) in &outcomes {
        if let Err(failure) = found {
            let when = job
                .period
                .map(|period| format!(" of {}", period.written()))
                .unwrap_or_default();
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "`{}`{when} could not be read: {}",
                    job.measure.name,
                    failure.message()
                ),
            });
        }
    }
    let age = outcomes
        .iter()
        .filter_map(|(_, found)| found.as_ref().ok())
        .fold(CacheAge::NOW, |age, found| age.older(found.age));
    if age.is_stale() {
        caveats.push(Caveat::Stale {
            age_seconds: age.age().as_secs(),
        });
    }
    let values: Vec<CellValue> = outcomes.iter().map(record).collect();
    if left_out.is_some() {
        caveats.push(Caveat::Truncated {
            returned: values.len(),
            limit: MAX_STEPS * layer.measure.len(),
        });
    }
    let read_on = match layer.read {
        ReadBy::Recorded => day_unix(&layer.looked_on),
        _ => age.fetched_at(now),
    };
    let source = tn_geo::catalog::source(&layer.source);
    let sources = source
        .map(|source| match layer.read {
            ReadBy::Recorded => SourceRecord::looked_at(source, &source.address, &layer.looked_on),
            _ => SourceRecord::read_at(source, &source.address, read_on),
        })
        .into_iter()
        .collect();
    let terms_ref = source
        .and_then(|source| source.terms_ref.as_deref())
        .unwrap_or_default();
    let address = values
        .iter()
        .find(|value| value.absent != Some(Absent::NotRead))
        .map_or_else(|| layer.address().to_owned(), |value| value.address.clone());
    let found = GridValues {
        layer: layer.id.clone(),
        holds: layer.holds.clone(),
        cell_metres: layer.cell_metres,
        data: layer.data.clone(),
        coverage: layer.coverage.clone(),
        limits: layer.limits.clone(),
        measures: layer
            .measure
            .iter()
            .map(|measure| MeasureRecord {
                measure: measure.name.clone(),
                holds: measure.holds.clone(),
                unit: measure.unit.clone(),
            })
            .collect(),
        values,
        next_from: left_out.map(Period::written),
        next_call,
        sources,
        source_id: layer.source.clone(),
    };
    let envelope = ResultEnvelope::for_portal(found, terms_ref, &address, read_on)
        .with_field_classes(FIELD_CLASSES)
        .with_terms(SourceTerms::for_portal(terms_ref));
    caveats
        .into_iter()
        .fold(envelope, ResultEnvelope::with_caveat)
}
