//! `find_geographic_sources`: which source answers a question, and why the others do not.
//!
//! Nothing is read. The plan is worked out from the tables of this program by
//! [`tn_geo::route`], and each of its steps is a call that can be made as it is.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::catalog::Source;
use tn_geo::period::Span;
use tn_geo::route::{self, Check, National, Plan, Step};
use tn_mcp_common::{FieldClass, ResultEnvelope, ToolFailure};

use super::question::{Asked, Purpose, SourcesArgs, Where};
use super::reading::{Reading, placed_by, sends_position, times};
use crate::areas::AreaRef;
use crate::next::ReadyCall;
use crate::offers::offers;
use crate::server::SERVER;
use crate::sources::{Authority, SourceRecord};

/// What kind of place a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    /// Tunisia and its waters.
    Country,
    /// A governorate or a delegation.
    Unit,
    /// A point.
    Point,
}

/// The place a question is about.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct AreaOfInterest {
    /// What kind of place it is.
    pub kind: PlaceKind,
    /// The unit, for a governorate or a delegation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<AreaRef>,
    /// The point that was asked about, or a place inside the unit at which cells are read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    /// Its longitude.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// How far around the point places are looked for, in kilometres.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within_km: Option<f64>,
    /// The surface of the unit in square kilometres, measured on the World Bank's outlines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub square_km: Option<f64>,
}

impl AreaOfInterest {
    pub(super) fn of(place: &Where) -> Self {
        let point = place.point();
        let empty = Self {
            kind: PlaceKind::Country,
            unit: None,
            latitude: point.map(|at| at.latitude()),
            longitude: point.map(|at| at.longitude()),
            within_km: None,
            square_km: None,
        };
        match place {
            Where::Country => empty,
            Where::Unit(unit) => Self {
                kind: PlaceKind::Unit,
                unit: Some(AreaRef::from(unit.division)),
                square_km: Some((unit.square_km * 10.0).round() / 10.0),
                ..empty
            },
            Where::Point(_, within_km) => Self {
                kind: PlaceKind::Point,
                within_km: Some(*within_km),
                ..empty
            },
        }
    }
}

/// The time a question is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TimePeriod {
    /// The first day.
    pub start: String,
    /// The last day.
    pub end: String,
}

impl TimePeriod {
    pub(super) fn of(span: Span) -> Self {
        let (start, end) = tn_geo::normalise::days(span);
        Self { start, end }
    }
}

/// What a source is in an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// It gives the answer.
    Primary,
    /// It was made from something else and checks the answer.
    Corroborating,
    /// It helps to understand the answer, and is no check of it.
    Contextual,
}

impl From<route::Role> for Role {
    fn from(role: route::Role) -> Self {
        match role {
            route::Role::Primary => Self::Primary,
            route::Role::Corroborating => Self::Corroborating,
            route::Role::Contextual => Self::Contextual,
        }
    }
}

/// What a source did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    /// It does not cover the place.
    Area,
    /// It has nothing of that time.
    Time,
    /// Its cells are too large.
    Resolution,
    /// It cannot serve that purpose.
    Purpose,
    /// It needs more reads than are left.
    Cost,
    /// It fits, and another source already answers.
    AddsNothing,
}

impl From<route::Gate> for Gate {
    fn from(gate: route::Gate) -> Self {
        match gate {
            route::Gate::Area => Self::Area,
            route::Gate::Time => Self::Time,
            route::Gate::Resolution => Self::Resolution,
            route::Gate::Purpose => Self::Purpose,
            route::Gate::Cost => Self::Cost,
            route::Gate::AddsNothing => Self::AddsNothing,
        }
    }
}

/// How well a source fits a question, out of 100. It orders sources of one kind, and says
/// nothing of how right their values are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Score {
    /// The five parts together.
    pub total: u32,
    /// Up to 30: how small its cells are against the place.
    pub spatial: u32,
    /// Up to 25: how near its data are to the time.
    pub time: u32,
    /// Up to 20: how much of the place it covers.
    pub coverage: u32,
    /// Up to 15: whether its publisher states terms of reuse.
    pub terms: u32,
    /// Up to 10: how few reads it needs.
    pub cost: u32,
}

impl From<route::Score> for Score {
    fn from(score: route::Score) -> Self {
        Self {
            total: score.total(),
            spatial: score.spatial,
            time: score.time,
            coverage: score.coverage,
            terms: score.terms,
            cost: score.cost,
        }
    }
}

/// One thing to read.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlannedStep {
    /// What the source is in the answer.
    pub role: Role,
    /// The indicator it is read for. Beside the one asked about, others can be shown.
    pub indicator: String,
    /// The layer, or the source when it has no layer.
    pub dataset_id: String,
    /// What it holds.
    pub holds: String,
    /// The call that reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<ReadyCall>,
    /// Set when it has to be read at a point and the question gives none. Ask again with one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_point: bool,
    /// Set when the publisher is told where the point is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sends_position: bool,
    /// The most layers and cells it takes. 0 for what this server holds.
    pub reads: u32,
    /// The first month or year it reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The last one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// How many months or years were asked for and are not read: the oldest ones.
    #[serde(skip_serializing_if = "is_zero")]
    pub left_out: u32,
    /// How well it fits.
    pub score: Score,
    /// Why it was chosen.
    pub why_selected: String,
    /// The source, in `sources`.
    pub source_id: String,
    /// The source of the outlines that tie it to the place, in `sources`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_by: Option<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
pub(super) const fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl PlannedStep {
    fn of(step: &Step<'_>, asked: &Asked) -> Result<Self, ToolFailure> {
        let call = Reading::of(step, asked)?.call()?;
        let times = times(step);
        Ok(Self {
            role: step.role.into(),
            indicator: step.offer.indicator.clone(),
            dataset_id: step.offer.id().to_owned(),
            holds: step.offer.holds.clone(),
            needs_point: call.is_none(),
            call,
            sends_position: sends_position(step, &asked.place),
            reads: step.reads,
            from: times.map(|(first, _)| first.written()),
            to: times.map(|(_, last)| last.written()),
            left_out: step.times.map_or(0, |times| times.left_out),
            score: step.score.into(),
            why_selected: step.why.clone(),
            source_id: step.offer.source.id.clone(),
            placed_by: placed_by(step, &asked.place).map(|source| source.id.clone()),
        })
    }
}

/// A source that fits and that this server does not read. Give the address to the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LinkedSource {
    /// Its id.
    pub dataset_id: String,
    /// The title its publisher gives it.
    pub title: String,
    /// Who publishes it.
    pub publisher: String,
    /// Whether a Tunisian public body answers for it.
    pub authority: Authority,
    /// What it holds.
    pub holds: String,
    /// Where a person can see it.
    pub address: String,
    /// Why this server does not read it, and what to know before using it.
    pub not_read: String,
}

impl LinkedSource {
    pub(super) fn of(offer: &route::Offer) -> Self {
        let source = offer.source;
        Self {
            dataset_id: source.id.clone(),
            title: source.title.clone(),
            publisher: source.publisher.clone(),
            authority: source.authority.into(),
            holds: offer.holds.clone(),
            address: source.address.clone(),
            not_read: source.not_read.clone().unwrap_or_default(),
        }
    }
}

/// A source that was not chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RejectedSource {
    /// The layer, or the source when it has no layer.
    pub dataset_id: String,
    /// What it did not pass.
    pub gate: Gate,
    /// Why.
    pub reason: String,
}

/// The sources that were not chosen. One whose outlines place the answer is used, so it is not
/// among them.
pub(super) fn rejected(plan: &Plan<'_>, asked: &Asked) -> Vec<RejectedSource> {
    let used: Vec<&str> = plan
        .steps
        .iter()
        .filter_map(|step| placed_by(step, &asked.place))
        .map(|source| source.id.as_str())
        .collect();
    plan.refused
        .iter()
        .filter(|refusal| !used.contains(&refusal.offer.id()))
        .map(|refusal| RejectedSource {
            dataset_id: refusal.offer.id().to_owned(),
            gate: refusal.gate.into(),
            reason: refusal.reason.clone(),
        })
        .collect()
}

/// Whether a second source is read to check the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecondSource {
    /// None is needed.
    NotWanted,
    /// One is read.
    Read,
    /// One is needed, and none that was made from something else can be read.
    Missing,
}

/// What Tunisian public bodies have for a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NationalSource {
    /// One of their sources is read.
    Read,
    /// They have one that this server does not read: see `links`.
    Linked,
    /// They have one, and it was not chosen: see `rejected_sources`.
    Refused,
    /// This server knows of none that may be read.
    None,
}

impl From<National> for NationalSource {
    fn from(national: National) -> Self {
        match national {
            National::Read => Self::Read,
            National::Linked => Self::Linked,
            National::Refused => Self::Refused,
            National::None => Self::None,
        }
    }
}

/// The plan for one indicator.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct IndicatorPlan {
    /// The indicator.
    pub indicator: String,
    /// The question it stands for.
    pub asks: String,
    /// The unit of its values. Absent for a class and for a list of places.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What to read, the source that answers first. Empty when this server reads none.
    pub steps: Vec<PlannedStep>,
    /// Sources that fit and that this server does not read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkedSource>,
    /// Every other source, with the reason.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rejected_sources: Vec<RejectedSource>,
    /// Whether a second source checks the first.
    pub second_source: SecondSource,
    /// Why one is needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_source_because: Option<String>,
    /// What Tunisian public bodies have for it.
    pub national_source: NationalSource,
    /// The most layers and cells that are read for it.
    pub reads: u32,
}

pub(super) fn second_source(check: Check) -> (SecondSource, Option<&'static str>) {
    match check {
        Check::NotWanted => (SecondSource::NotWanted, None),
        Check::Read(wanted) => (SecondSource::Read, Some(wanted.words())),
        Check::Missing(wanted) => (SecondSource::Missing, Some(wanted.words())),
    }
}

impl IndicatorPlan {
    fn of(asked: &Asked) -> Result<Self, ToolFailure> {
        let plan = route::plan(offers(), &asked.request);
        let (second_source, because) = second_source(plan.check);
        Ok(Self {
            indicator: asked.indicator.id.clone(),
            asks: asked.indicator.asks.clone(),
            unit: asked.indicator.unit.clone(),
            steps: plan
                .steps
                .iter()
                .map(|step| PlannedStep::of(step, asked))
                .collect::<Result<_, _>>()?,
            links: plan
                .links
                .iter()
                .map(|offer| LinkedSource::of(offer))
                .collect(),
            rejected_sources: rejected(&plan, asked),
            second_source,
            second_source_because: because.map(str::to_owned),
            national_source: plan.national.into(),
            reads: plan.reads,
        })
    }

    /// The source that answers and the links, for a list of the indicators of a theme. What was
    /// left out is named only where nothing else is.
    fn short(mut self) -> Self {
        self.steps.retain(|step| step.role == Role::Primary);
        self.reads = self.steps.iter().map(|step| step.reads).sum();
        if !(self.steps.is_empty() && self.links.is_empty()) {
            self.rejected_sources.clear();
        }
        self
    }
}

/// Which sources answer a question.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SourcePlan {
    /// Where the question is about.
    pub area_of_interest: AreaOfInterest,
    /// When it is about. Absent for the newest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_period: Option<TimePeriod>,
    /// What the answer is for.
    // The values are in the input schema.
    #[schemars(with = "String")]
    pub purpose: Purpose,
    /// A plan for the indicator, or for each indicator of the theme.
    pub plans: Vec<IndicatorPlan>,
    /// The most layers and cells that one call of `get_geographic_evidence` reads.
    pub ceiling: u32,
    /// The call that carries the plan out. Absent for a theme, and when nothing can be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_call: Option<ReadyCall>,
    /// What to know before this is used.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The sources that `source_id` and `placed_by` name.
    pub sources: Vec<SourceRecord>,
}

/// The fields that this server works out.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("area_of_interest", FieldClass::Calculated),
    ("time_period", FieldClass::Calculated),
    ("plans", FieldClass::Calculated),
    ("next_call", FieldClass::Calculated),
];

/// The sources the plans name, each once, as they were when they were last checked.
fn sources(plans: &[IndicatorPlan]) -> Vec<SourceRecord> {
    let named = |source: &&Source| {
        plans
            .iter()
            .flat_map(|plan| &plan.steps)
            .any(|step| step.source_id == source.id || step.placed_by.as_ref() == Some(&source.id))
    };
    tn_geo::catalog::sources()
        .iter()
        .filter(named)
        .map(|source| SourceRecord::looked_at(source, &source.address, &source.verified))
        .collect()
}

/// The answer of `find_geographic_sources`, given at `now` in seconds since 1970.
///
/// # Errors
///
/// An `invalid_arguments` failure that names the argument and what would do.
pub fn plan_at(args: &SourcesArgs, now: u64) -> Result<ResultEnvelope<SourcePlan>, ToolFailure> {
    let (indicators, is_theme) = args.indicators()?;
    let first = indicators
        .first()
        .ok_or_else(|| ToolFailure::internal("a theme without an indicator"))?;
    let question = args.evidence(first);
    let asked = Asked::read(&question, now)?;
    let plans = indicators
        .iter()
        .map(|indicator| {
            let plan = IndicatorPlan::of(&asked.about(indicator))?;
            Ok(if is_theme { plan.short() } else { plan })
        })
        .collect::<Result<Vec<IndicatorPlan>, ToolFailure>>()?;
    let readable = plans
        .iter()
        .flat_map(|plan| &plan.steps)
        .any(|step| step.call.is_some());
    let mut notes = asked.notes.clone();
    if is_theme {
        notes.push(
            "For each indicator only the source that answers first is given. Ask with `indicator` \
             for the second source and for the reasons."
                .to_owned(),
        );
    }
    if plans
        .iter()
        .flat_map(|plan| &plan.steps)
        .any(|step| step.needs_point)
    {
        notes.push(
            "A step with `needs_point` reads one cell: ask with `latitude` and `longitude`, or \
             with `within`."
                .to_owned(),
        );
    }
    let plan = SourcePlan {
        area_of_interest: AreaOfInterest::of(&asked.place),
        time_period: asked.when.map(TimePeriod::of),
        purpose: asked.purpose,
        ceiling: asked.request.max_reads,
        next_call: (readable && !is_theme)
            .then(|| ReadyCall::of("get_geographic_evidence", &question))
            .transpose()?,
        notes,
        sources: sources(&plans),
        plans,
    };
    Ok(ResultEnvelope::for_server(plan, SERVER, now).with_field_classes(FIELD_CLASSES))
}
