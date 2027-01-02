//! Which source answers a question, which one checks it, and why the others are left out (#770).
//!
//! [`plan`] is a pure function. It is given what there is ([`Offer`]) and what is asked
//! ([`Request`]), and it reads no clock, no network and no file. The same request always gets the
//! same plan, and the golden plans of the conformance suite show what a change of a rule changes.
//!
//! The rules, in the order in which they are applied:
//!
//! 1. **Gates.** A source that does not cover the place, the time, the size or the purpose, or
//!    that costs more than may be read, is refused, and the plan names the gate.
//! 2. **Order.** For what a body has decided or registered, a Tunisian source comes first. For
//!    what is measured, the kind of evidence comes first, and a Tunisian source only among
//!    equals. Then the score, then the newer data, then the name.
//! 3. **Check.** A second source is read when one is wanted and one exists that was made from
//!    something else.
//! 4. **Stop.** What adds nothing is not read.

use std::cmp::Ordering;

use crate::catalog::{
    Authority, Evidence, OfferRow, ReadAs, Source, independent, source as source_named,
};
use crate::coordinate::Coordinate;
use crate::extent::{Extent, Region, TUNISIA};
use crate::indicator::{Indicator, Kind, SamePeriod, indicator};
use crate::period::{Every, Period, Series, Span};

/// The most reads of one plan: a layer of places, or a cell of one file (ADR-0036).
pub const MAX_READS: u32 = 24;
/// The most cells of grids among them.
pub const MAX_CELLS: u32 = 16;
/// The most months or years of one layer.
pub const MAX_STEPS: u32 = 12;
/// How many months or years of an indicator that is shown beside the one asked about.
const STEPS_BESIDE: u32 = 3;
/// How many indicators are shown beside the one asked about.
pub const MAX_BESIDE: usize = 5;
/// How many links a plan gives.
pub const MAX_LINKS: usize = 5;
/// A trend needs this many dates made by one method.
const DATES_OF_A_TREND: u32 = 3;
/// How many of its own steps a source may be behind before its newest value is old.
const STEPS_BEFORE_OLD: u32 = 3;
/// A point has no width. For the score it is taken to be this wide.
const WIDTH_OF_A_POINT_M: f64 = 1_000.0;

/// What time a source is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// One state: of these years or months, or of today when none is stated.
    Once(Option<Span>),
    /// One value that is itself a rate of change over these years.
    Rate(Span),
    /// A series.
    Steps(Series),
    /// A list of events since this year or month.
    Events(Period),
}

/// How a source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    /// From a table or a grid in this program.
    Recorded,
    /// As a layer of places.
    Features,
    /// As the cell of a grid that holds a point.
    Grid,
    /// Not by this program.
    Link,
}

/// What one source has for one indicator.
#[derive(Debug, Clone)]
pub struct Offer {
    /// The source.
    pub source: &'static Source,
    /// The layer of this program, when it is read through one.
    pub layer: Option<String>,
    /// The indicator it answers.
    pub indicator: String,
    /// For a grid: which number of the cell.
    pub measure: Option<String>,
    /// What it holds.
    pub holds: String,
    /// How it is read.
    pub access: Access,
    /// The side of a cell, about. Only for what has one value for each cell, which is read at a
    /// point.
    pub cell_metres: Option<u32>,
    /// The time it is about.
    pub time: Time,
    /// The area it covers.
    pub covers: Region,
    /// Whether the publisher is told where the point is.
    pub sends_place: bool,
    /// The source whose outlines say which of its units holds a point.
    pub point_by: Option<&'static Source>,
    /// Why it says something of a point only, as the first half of a sentence. `None` for what
    /// answers for a unit too.
    pub only_at_a_point: Option<String>,
}

impl Offer {
    /// Its name in a plan: the layer, or the source when there is no layer.
    #[must_use]
    pub fn id(&self) -> &str {
        self.layer.as_deref().unwrap_or(&self.source.id)
    }

    /// An offer that stands with the source itself: of a recorded table or of a link. `None` for
    /// a source that is read through the table of its layers, and for a row with two times.
    #[must_use]
    pub fn of_source(source: &'static Source, row: &OfferRow) -> Option<Self> {
        let time = match (row.steps, row.about) {
            (Some(series), None) => Time::Steps(series),
            (None, about) => Time::Once(about),
            (Some(_), Some(_)) => return None,
        };
        Some(Self {
            source,
            layer: None,
            indicator: row.indicator.clone(),
            measure: None,
            holds: row.holds.clone(),
            access: match source.read {
                ReadAs::Recorded => Access::Recorded,
                ReadAs::Link => Access::Link,
                ReadAs::Features | ReadAs::Grid => return None,
            },
            cell_metres: row.cell_metres,
            time,
            covers: row.area,
            sends_place: false,
            point_by: row.point_by.as_deref().and_then(source_named),
            only_at_a_point: row.only_at_a_point.clone(),
        })
    }

    /// The last day of its data, as a count of months, for the order of two that are equal.
    fn newest_month(&self, today: Period) -> u32 {
        match self.time {
            Time::Once(None) | Time::Events(_) => today.first_month(),
            Time::Once(Some(about)) | Time::Rate(about) => about.last().last_month(),
            Time::Steps(series) => series.newest(today).map_or(0, Period::last_month),
        }
    }
}

/// Where a question is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    extent: Extent,
    /// The side of a square as large as the unit. `None` for a point.
    width_metres: Option<f64>,
    /// Whether it gives a point at which a grid can be read.
    has_point: bool,
}

impl Place {
    /// A point.
    #[must_use]
    pub fn point(at: Coordinate) -> Option<Self> {
        Some(Self {
            extent: Extent::between(
                (at.latitude(), at.latitude()),
                (at.longitude(), at.longitude()),
            )?,
            width_metres: None,
            has_point: true,
        })
    }

    /// A unit, from the box around it and its surface.
    #[must_use]
    pub fn unit(extent: Extent, square_km: f64) -> Self {
        Self {
            extent,
            width_metres: Some(square_km.max(0.0).sqrt() * 1_000.0),
            has_point: true,
        }
    }

    const fn is_a_point(&self) -> bool {
        self.width_metres.is_none()
    }

    /// The country.
    #[must_use]
    pub fn country(square_km: f64) -> Self {
        Self {
            has_point: false,
            ..Self::unit(TUNISIA, square_km)
        }
    }
}

/// What the answer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Which places there are and where.
    Locate,
    /// A value or a fact.
    Measure,
    /// A value set against another source's.
    Compare,
    /// A change over time.
    Trend,
    /// A value, with what helps to understand it.
    Context,
}

/// When a second source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corroborate {
    /// Not.
    Never,
    /// When the purpose or the first source calls for it.
    WhenUseful,
    /// Whenever there is one.
    Always,
}

/// A question.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// What is asked.
    pub indicator: &'a Indicator,
    /// Where.
    pub place: Place,
    /// When. `None` for the newest.
    pub when: Option<Span>,
    /// The month it is now.
    pub today: Period,
    /// What for.
    pub purpose: Purpose,
    /// The largest cell that will do, in metres.
    pub largest_cell_metres: Option<u32>,
    /// Whether a second source is wanted.
    pub corroborate: Corroborate,
    /// The most reads, at most [`MAX_READS`].
    pub max_reads: u32,
}

/// What a source did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    /// It passes, and adds nothing to what is read.
    AddsNothing,
}

impl Gate {
    /// As it is written in an answer.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::Time => "time",
            Self::Resolution => "resolution",
            Self::Purpose => "purpose",
            Self::Cost => "cost",
            Self::AddsNothing => "adds_nothing",
        }
    }
}

/// How well a source fits a question, from 0 to 100, in five parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// Up to 30: how small its cells are against the place.
    pub spatial: u32,
    /// Up to 25: how near its data are to the time.
    pub time: u32,
    /// Up to 20: how much of the place it covers.
    pub coverage: u32,
    /// 15 when its publisher states terms, else 8.
    pub terms: u32,
    /// Up to 10: how few reads it needs.
    pub cost: u32,
}

impl Score {
    /// The five parts together.
    #[must_use]
    pub const fn total(&self) -> u32 {
        self.spatial + self.time + self.coverage + self.terms + self.cost
    }
}

/// What a source is in an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// It gives the answer.
    Primary,
    /// It was made from something else and is compared with the answer.
    Corroborating,
    /// It helps to understand the answer, and is no check of it.
    Contextual,
}

/// The months or years a step reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    /// The first.
    pub first: Period,
    /// The last.
    pub last: Period,
    /// How many.
    pub count: u32,
    /// How many that were asked for are not read.
    pub left_out: u32,
    /// Whether nobody asked for a time, so that the newest one will do and an older one is tried
    /// when it is not there yet.
    pub newest: bool,
}

/// One thing to read.
#[derive(Debug, Clone)]
pub struct Step<'a> {
    /// What is read.
    pub offer: &'a Offer,
    /// What for.
    pub role: Role,
    /// Which months or years. `None` for what is not a series.
    pub times: Option<Times>,
    /// The most reads it takes.
    pub reads: u32,
    /// How well it fits.
    pub score: Score,
    /// How much of the place it covers, from 0 to 1.
    pub coverage: f64,
    /// Whether its newest value is older than three of its own steps.
    pub is_old: bool,
    /// Whether it was made from something else than the first source. `None` when that is not
    /// known, and for the first source itself.
    pub independent: Option<bool>,
    /// Whether it needs a point and the question gives none.
    pub needs_point: bool,
    /// Why it was chosen, as a sentence.
    pub why: String,
}

/// A source that was not chosen.
#[derive(Debug, Clone)]
pub struct Refusal<'a> {
    /// The source.
    pub offer: &'a Offer,
    /// What it did not pass.
    pub gate: Gate,
    /// Why, as a sentence.
    pub reason: String,
}

/// Whether a second source was wanted, and whether one is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// None was wanted.
    NotWanted,
    /// One is read.
    Read(Wanted),
    /// One was wanted, and none that is independent can be read.
    Missing(Wanted),
}

/// Why a second source was wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// The caller asked for it.
    Asked,
    /// The purpose is to compare or to see a change.
    Purpose,
    /// The first source is a model.
    Model,
    /// The first source covers only a part of the place.
    Part,
    /// The newest value of the first source is old.
    Old,
}

impl Wanted {
    /// As a part of a sentence.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Asked => "the caller asked for one",
            Self::Purpose => "a comparison or a change over time needs one",
            Self::Model => "the first source is a model",
            Self::Part => "the first source covers only a part of the place",
            Self::Old => "the newest value of the first source is old",
        }
    }
}

/// What Tunisian bodies have for the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum National {
    /// One of their sources gives the answer or the check.
    Read,
    /// They have one that this program does not read. It is among the links.
    Linked,
    /// They have one, and it did not pass a gate or was not needed.
    Refused,
    /// None that may be read was found.
    None,
}

/// What to read for a question, and what was left out.
#[derive(Debug, Clone)]
pub struct Plan<'a> {
    /// What to read: the first source, the check when there is one, then what stands beside.
    pub steps: Vec<Step<'a>>,
    /// Sources that fit and that this program does not read.
    pub links: Vec<&'a Offer>,
    /// Every other source of the indicator, with the reason.
    pub refused: Vec<Refusal<'a>>,
    /// Whether a second source was wanted and is read.
    pub check: Check,
    /// What Tunisian bodies have for it.
    pub national: National,
    /// The most reads of all steps.
    pub reads: u32,
}

impl<'a> Plan<'a> {
    /// The source that gives the answer.
    #[must_use]
    pub fn primary(&self) -> Option<&Step<'a>> {
        self.with(Role::Primary)
    }

    /// The source that checks it.
    #[must_use]
    pub fn corroborating(&self) -> Option<&Step<'a>> {
        self.with(Role::Corroborating)
    }

    fn with(&self, role: Role) -> Option<&Step<'a>> {
        self.steps.iter().find(|step| step.role == role)
    }
}

/// What may still be read.
#[derive(Debug, Clone, Copy)]
struct Left {
    reads: u32,
    cells: u32,
}

/// For whom the gates are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// The indicator that was asked about. A month that was asked for by name is looked for even
    /// where it is not counted on yet.
    TheAnswer,
    /// One that is shown beside it: at most [`STEPS_BESIDE`] months or years, and the newest one
    /// where there is none of the time that was asked about.
    Context,
}

impl Left {
    const fn of(max_reads: u32) -> Self {
        let reads = if max_reads < MAX_READS {
            max_reads
        } else {
            MAX_READS
        };
        Self {
            reads,
            cells: if reads < MAX_CELLS { reads } else { MAX_CELLS },
        }
    }

    fn for_access(self, access: Access) -> u32 {
        match access {
            Access::Recorded | Access::Link => u32::MAX,
            Access::Features => self.reads,
            Access::Grid => self.reads.min(self.cells),
        }
    }

    fn after(self, step: &Step<'_>) -> Self {
        Self {
            reads: self.reads.saturating_sub(step.reads),
            cells: if step.offer.access == Access::Grid {
                self.cells.saturating_sub(step.reads)
            } else {
                self.cells
            },
        }
    }
}

/// What to read for `request`, out of `offers`.
///
/// The offers can be in any order.
#[must_use]
pub fn plan<'a>(offers: impl IntoIterator<Item = &'a Offer>, request: &Request<'_>) -> Plan<'a> {
    let offers: Vec<&Offer> = offers.into_iter().collect();
    let offers = offers.as_slice();
    let left = Left::of(request.max_reads);
    let (mut passed, mut refused) = sieve(offers, request, left, For::TheAnswer);
    let links: Vec<&Offer> = take_links(&mut passed);
    let mut steps: Vec<Step<'a>> = Vec::new();
    let mut check = Check::NotWanted;

    if !passed.is_empty() {
        let mut primary = passed.remove(0);
        primary.role = Role::Primary;
        primary.why = why_first(&primary, passed.first(), request);
        let mut left = left.after(&primary);
        if let Some(wanted) = wants_check(&primary, request) {
            check = Check::Missing(wanted);
            let others = std::mem::take(&mut passed);
            let mut beside: Option<Step<'a>> = None;
            for other in others {
                if is_what_places(&other, &primary, request) {
                    refused.push(Refusal {
                        offer: other.offer,
                        gate: Gate::AddsNothing,
                        reason: format!(
                            "Its outlines already say where the point is for {}.",
                            primary.offer.id()
                        ),
                    });
                    continue;
                }
                let apart = independence(&primary, &other);
                let needed = matches!(check, Check::Missing(_)) && apart == Some(true);
                if !needed {
                    // Shown, and said to be no check: only the best one.
                    if apart != Some(true) && beside.is_none() {
                        beside = Some(other);
                    } else {
                        refused.push(nothing_added(other, &primary));
                    }
                    continue;
                }
                match same_time(&other, &primary, request, left) {
                    Ok(mut second) => {
                        second.role = Role::Corroborating;
                        second.independent = Some(true);
                        second.why = format!(
                            "A second source, made from something else, because {}.",
                            wanted.words()
                        );
                        left = left.after(&second);
                        check = Check::Read(wanted);
                        steps.push(second);
                    }
                    Err(refusal) => refused.push(refusal),
                }
            }
            if let Some(other) = beside {
                if matches!(check, Check::Missing(_))
                    && left.for_access(other.offer.access) >= other.reads
                {
                    let step = Step {
                        role: Role::Contextual,
                        independent: independence(&primary, &other),
                        why: not_a_check(&other, &primary),
                        ..other
                    };
                    left = left.after(&step);
                    steps.push(step);
                } else {
                    refused.push(nothing_added(other, &primary));
                }
            }
        } else {
            refused.extend(passed.drain(..).map(|other| nothing_added(other, &primary)));
        }
        if request.purpose == Purpose::Context {
            let found = what_stands_beside(offers, request, &primary, left);
            steps.extend(found.steps);
            refused.extend(found.refused);
            steps.insert(0, primary);
            return finish(
                steps,
                [links, found.links].concat(),
                refused,
                check,
                request,
            );
        }
        steps.insert(0, primary);
    }
    finish(steps, links, refused, check, request)
}

fn finish<'a>(
    steps: Vec<Step<'a>>,
    mut links: Vec<&'a Offer>,
    mut refused: Vec<Refusal<'a>>,
    check: Check,
    request: &Request<'_>,
) -> Plan<'a> {
    let asked = |offer: &Offer| {
        offer.indicator == request.indicator.id && offer.source.authority == Authority::National
    };
    let national = if steps
        .iter()
        .any(|step| step.role != Role::Contextual && asked(step.offer))
    {
        National::Read
    } else if links.iter().any(|offer| asked(offer)) {
        National::Linked
    } else if refused.iter().any(|refusal| asked(refusal.offer)) {
        National::Refused
    } else {
        National::None
    };
    for offer in links.split_off(links.len().min(MAX_LINKS)) {
        refused.push(Refusal {
            offer,
            gate: Gate::AddsNothing,
            reason: format!("{MAX_LINKS} links that fit better are given."),
        });
    }
    refused.sort_by(|a, b| {
        let asked = |r: &Refusal<'_>| r.offer.indicator != request.indicator.id;
        asked(a)
            .cmp(&asked(b))
            .then_with(|| a.offer.id().cmp(b.offer.id()))
            .then_with(|| a.offer.indicator.cmp(&b.offer.indicator))
    });
    Plan {
        reads: steps.iter().map(|step| step.reads).sum(),
        steps,
        links,
        refused,
        check,
        national,
    }
}

/// What can be read beside the answer: for each indicator that stands beside the one asked
/// about, the best source. Where none can be read, its links and the reasons are given.
struct Beside<'a> {
    steps: Vec<Step<'a>>,
    links: Vec<&'a Offer>,
    refused: Vec<Refusal<'a>>,
}

fn what_stands_beside<'a>(
    offers: &[&'a Offer],
    request: &Request<'_>,
    primary: &Step<'a>,
    mut left: Left,
) -> Beside<'a> {
    let mut found = Beside {
        steps: Vec::new(),
        links: Vec::new(),
        refused: Vec::new(),
    };
    let when = request.when;
    for other in request
        .indicator
        .beside
        .iter()
        .filter_map(|id| indicator(id))
    {
        if found.steps.len() == MAX_BESIDE {
            break;
        }
        let question = Request {
            indicator: other,
            // A place is set beside a value, and not a list of places beside one.
            purpose: Purpose::Measure,
            when,
            ..*request
        };
        let (mut passed, refused) = sieve(offers, &question, left, For::Context);
        let links = take_links(&mut passed);
        let Some(best) = passed.into_iter().next() else {
            found.links.extend(links.into_iter().take(1));
            found.refused.extend(refused);
            continue;
        };
        let apart = independence(primary, &best);
        let step = Step {
            role: Role::Contextual,
            independent: apart,
            why: if apart == Some(false) {
                format!(
                    "Shown beside the answer: {}. {}",
                    other.asks,
                    not_a_check(&best, primary)
                )
            } else {
                format!("Shown beside the answer: {}.", other.asks)
            },
            ..best
        };
        left = left.after(&step);
        found.steps.push(step);
    }
    found
}

/// Every offer of the indicator: those that pass the gates, best first, and the others with the
/// first gate that each did not pass.
fn sieve<'a>(
    offers: &[&'a Offer],
    request: &Request<'_>,
    left: Left,
    what_for: For,
) -> (Vec<Step<'a>>, Vec<Refusal<'a>>) {
    let mut passed = Vec::new();
    let mut refused = Vec::new();
    for &offer in offers
        .iter()
        .filter(|offer| offer.indicator == request.indicator.id)
    {
        match through_the_gates(offer, request, left, what_for) {
            Ok(step) => passed.push(step),
            Err(refusal) => refused.push(refusal),
        }
    }
    passed.sort_by(|a, b| order(a, b, request));
    (passed, refused)
}

/// Take the offers that are only links out of `passed`.
fn take_links<'a>(passed: &mut Vec<Step<'a>>) -> Vec<&'a Offer> {
    let (links, read) = std::mem::take(passed)
        .into_iter()
        .partition(|step| step.offer.access == Access::Link);
    *passed = read;
    let links: Vec<Step<'a>> = links;
    links.into_iter().map(|step| step.offer).collect()
}

/// The five gates, in order. The first that is not passed gives the reason.
fn through_the_gates<'a>(
    offer: &'a Offer,
    request: &Request<'_>,
    left: Left,
    what_for: For,
) -> Result<Step<'a>, Refusal<'a>> {
    let refuse = |gate, reason| Refusal {
        offer,
        gate,
        reason,
    };
    let coverage = request.place.extent.covered_by(&offer.covers.extent());
    if coverage <= 0.0 {
        return Err(refuse(
            Gate::Area,
            format!("It covers {}.", offer.covers.words()),
        ));
    }
    if let Some(reason) = &offer.only_at_a_point
        && !request.place.is_a_point()
    {
        return Err(refuse(
            Gate::Area,
            format!("{reason}, and the question gives no point."),
        ));
    }
    let wanted =
        wanted_times(offer, request, what_for).map_err(|reason| refuse(Gate::Time, reason))?;
    if let Some(cell) = offer.cell_metres {
        let cell_is = format!(
            "One of its values stands for a cell about {} wide",
            length(cell)
        );
        if let Some(width) = request.place.width_metres
            && f64::from(cell) > width
        {
            return Err(refuse(
                Gate::Resolution,
                format!("{cell_is}, which is wider than the place asked about."),
            ));
        }
        if let Some(largest) = request.largest_cell_metres
            && cell > largest
        {
            return Err(refuse(
                Gate::Resolution,
                format!("{cell_is}, and at most {} was asked for.", length(largest)),
            ));
        }
    }
    if let Some(reason) = unfit(offer, request, wanted) {
        return Err(refuse(Gate::Purpose, reason));
    }
    let fewest = if request.purpose == Purpose::Trend && wanted.is_some() {
        DATES_OF_A_TREND
    } else {
        1
    };
    let may = left.for_access(offer.access);
    if may < fewest {
        return Err(refuse(
            Gate::Cost,
            format!("It needs {fewest} or more reads, and {may} are left."),
        ));
    }
    let most = match what_for {
        For::TheAnswer => MAX_STEPS,
        For::Context => STEPS_BESIDE,
    };
    let times = wanted.map(|times| cut(offer, times, most.min(may)));
    let reads = match (offer.access, times) {
        (Access::Recorded | Access::Link, _) => 0,
        // The newest file can be late, and then the one before it is read. No publisher was more
        // than one step late on the second of January, the worst day of a year for both kinds of
        // series (`docs/07-reference/GEO-GRID-CHECK-2027-01-02.md`).
        (Access::Grid, Some(times)) if times.newest => 2.min(may),
        (Access::Grid, Some(times)) => times.count,
        (Access::Grid | Access::Features, _) => 1,
    };
    let behind = behind(offer, request, times);
    Ok(Step {
        offer,
        role: Role::Contextual,
        times,
        reads,
        score: Score {
            spatial: spatial(offer, request),
            time: 25_u32.saturating_sub(5 * behind),
            coverage: twentieths(coverage),
            terms: if offer.source.states_terms() { 15 } else { 8 },
            cost: match reads {
                0 | 1 => 10,
                2..=4 => 7,
                5..=12 => 4,
                _ => 0,
            },
        },
        coverage,
        is_old: behind > STEPS_BEFORE_OLD && matches!(offer.time, Time::Steps(_)),
        independent: None,
        needs_point: offer.cell_metres.is_some() && !request.place.has_point,
        why: String::new(),
    })
}

/// The months or years of a series that answer the question, before any are cut. `None` for what
/// is not a series.
fn wanted_times(
    offer: &Offer,
    request: &Request<'_>,
    what_for: For,
) -> Result<Option<Times>, String> {
    let rule = request.indicator.same_period;
    let series = match offer.time {
        Time::Steps(series) => series,
        Time::Rate(_) => return Ok(None),
        Time::Once(_) if rule == SamePeriod::Any => return Ok(None),
        Time::Once(Some(about)) => {
            return match request.when {
                Some(when) if !about.meets(when) => {
                    Err(format!("It is about {}.", about.written()))
                }
                _ => Ok(None),
            };
        }
        Time::Once(None) => {
            return match request.when {
                Some(when) if when.last().last_month() < request.today.first_month() => {
                    Err("It gives the state of today and no earlier one.".to_owned())
                }
                _ => Ok(None),
            };
        }
        Time::Events(since) => {
            return match request.when {
                Some(when) if when.last().last_month() < since.first_month() => {
                    Err(format!("Its records begin in {}.", since.written()))
                }
                _ => Ok(None),
            };
        }
    };
    let Some(newest) = series.newest(request.today) else {
        return Err(format!("It begins in {}.", series.first().written()));
    };
    let times = |first, last, newest| Times {
        first,
        last,
        count: series.steps_between(first, last) + 1,
        left_out: 0,
        newest,
    };
    let Some(when) = request.when else {
        return Ok(Some(if request.purpose == Purpose::Trend {
            let first = series.back(newest, MAX_STEPS - 1).max(series.first());
            times(first, newest, false)
        } else {
            times(newest, newest, true)
        }));
    };
    if rule == SamePeriod::Month && series.every == Every::Year && when.first().month().is_some() {
        return Err("It has one value a year and none for a month.".to_owned());
    }
    let possible = match what_for {
        For::TheAnswer => series.newest_possible(request.today).unwrap_or(newest),
        For::Context => newest,
    };
    let first = when.first().first(series.every).max(series.first());
    let last = when.last().last(series.every).min(possible);
    if what_for == For::Context && first > possible {
        return Ok(Some(times(newest, newest, true)));
    }
    if first > last {
        return Err(if when.last() < series.first() {
            format!("Its values begin in {}.", series.first().written())
        } else if series.to.is_some() {
            format!("Its values end in {}.", possible.written())
        } else {
            "It has nothing of that time yet.".to_owned()
        });
    }
    Ok(Some(times(first, last, false)))
}

/// Keep the newest `most` of the months or years.
fn cut(offer: &Offer, times: Times, most: u32) -> Times {
    let Time::Steps(series) = offer.time else {
        return times;
    };
    if times.count <= most {
        return times;
    }
    Times {
        first: series.back(times.last, most.saturating_sub(1)),
        count: most,
        left_out: times.count - most,
        ..times
    }
}

/// Why an offer cannot serve the purpose, if it cannot.
fn unfit(offer: &Offer, request: &Request<'_>, times: Option<Times>) -> Option<String> {
    match request.purpose {
        Purpose::Locate if offer.cell_metres.is_some() => {
            Some("It gives a value at a place, and no list of places.".to_owned())
        }
        Purpose::Trend => match (offer.time, times) {
            (Time::Once(_), _) => Some("It has one date, which shows no change.".to_owned()),
            (_, Some(times)) if times.count < DATES_OF_A_TREND => Some(format!(
                "A change over time needs {DATES_OF_A_TREND} dates by one method, and it has {}.",
                times.count
            )),
            _ => None,
        },
        _ => None,
    }
}

/// How many of its own steps the data of an offer are from the time asked about. For a single map
/// the step is a year.
fn behind(offer: &Offer, request: &Request<'_>, times: Option<Times>) -> u32 {
    if request.indicator.same_period == SamePeriod::Any {
        return 0;
    }
    match (offer.time, times) {
        (Time::Steps(series), Some(times)) => match request.when {
            None => series.behind(times.last, request.today),
            Some(when) => {
                let late = series.behind(times.last, request.today);
                late.min(series.steps_between(times.last, when.last().last(series.every)))
            }
        },
        (Time::Once(Some(about)) | Time::Rate(about), _) => {
            let wanted = request.when.map_or(request.today, Span::last).year();
            let (first, last) = (about.first().year(), about.last().year());
            u32::from(
                first
                    .saturating_sub(wanted)
                    .max(wanted.saturating_sub(last)),
            )
        }
        _ => 0,
    }
}

/// The spatial part of the score.
fn spatial(offer: &Offer, request: &Request<'_>) -> u32 {
    let Some(cell) = offer.cell_metres else {
        return 30;
    };
    let width = request.place.width_metres.unwrap_or(WIDTH_OF_A_POINT_M);
    let share = f64::from(cell) / width;
    [
        (0.1, 30),
        (0.2, 25),
        (0.4, 20),
        (0.6, 15),
        (0.8, 10),
        (1.0, 5),
    ]
    .into_iter()
    .find(|(most, _)| share <= *most)
    .map_or(0, |(_, points)| points)
}

/// A share from 0 to 1 as whole twentieths, rounded down.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn twentieths(share: f64) -> u32 {
    (share.clamp(0.0, 1.0) * 20.0).floor() as u32
}

/// Which of two comes first.
fn order(a: &Step<'_>, b: &Step<'_>, request: &Request<'_>) -> Ordering {
    let is_external = |step: &Step<'_>| step.offer.source.authority == Authority::External;
    let authority = || is_external(a).cmp(&is_external(b));
    let evidence = || a.offer.source.evidence.cmp(&b.offer.source.evidence);
    let by_kind = match request.indicator.kind {
        Kind::Identity => authority().then_with(evidence),
        Kind::Physical => evidence().then_with(authority),
    };
    by_kind
        .then_with(|| b.score.total().cmp(&a.score.total()))
        .then_with(|| {
            b.offer
                .newest_month(request.today)
                .cmp(&a.offer.newest_month(request.today))
        })
        .then_with(|| a.offer.id().cmp(b.offer.id()))
}

/// Why the first source is the first, as a sentence: the rule that set it before the second.
fn why_first(first: &Step<'_>, second: Option<&Step<'_>>, request: &Request<'_>) -> String {
    let (own, national) = (first.offer.source, first.offer.source.authority);
    let Some(second) = second else {
        return "The only source that can be read for this.".to_owned();
    };
    let other = second.offer.id();
    let national_first = || format!("A Tunisian body answers for it, which comes before {other}.");
    let evidence_first = || {
        format!(
            "{} comes before {}, which {other} is.",
            capital(evidence_words(own.evidence)),
            evidence_words(second.offer.source.evidence)
        )
    };
    let differs = (
        national != second.offer.source.authority,
        own.evidence != second.offer.source.evidence,
    );
    match (request.indicator.kind, differs) {
        (Kind::Identity, (true, _)) | (Kind::Physical, (true, false)) => national_first(),
        (_, (_, true)) => evidence_first(),
        (_, (false, false)) if first.score.total() != second.score.total() => format!(
            "It fits better than {other}: {} points to {}.",
            first.score.total(),
            second.score.total()
        ),
        _ if first.offer.newest_month(request.today)
            != second.offer.newest_month(request.today) =>
        {
            format!("It fits as well as {other}, and its data are newer.")
        }
        _ => format!("It fits as well as {other}; the order of the names decides."),
    }
}

/// A kind of evidence in words.
#[must_use]
pub const fn evidence_words(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::AdministrativeRecord => "a public body's own record",
        Evidence::DirectMeasurement => "a measurement on the spot",
        Evidence::SatelliteObservation => "an observation from a satellite",
        Evidence::Interpolated => "an estimate between measurements",
        Evidence::Model => "a model",
        Evidence::DerivedProduct => "a product made from other data",
    }
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// Whether the outlines of `other` are what ties `first` to the point, so that the two would say
/// one thing twice.
fn is_what_places(other: &Step<'_>, first: &Step<'_>, request: &Request<'_>) -> bool {
    request.place.is_a_point()
        && first
            .offer
            .point_by
            .is_some_and(|source| source.id == other.offer.source.id)
}

/// Whether the two were made from different things. `None` when that is not known.
fn independence(first: &Step<'_>, other: &Step<'_>) -> Option<bool> {
    let (a, b) = (&first.offer.source.lineage, &other.offer.source.lineage);
    (!a.is_empty() && !b.is_empty()).then(|| independent(a, b))
}

fn not_a_check(other: &Step<'_>, first: &Step<'_>) -> String {
    match independence(first, other) {
        Some(false) => format!(
            "Made from the same data as {}, so it is no check of it.",
            first.offer.id()
        ),
        _ => format!(
            "What it was made from is not stated, so it is no check of {}.",
            first.offer.id()
        ),
    }
}

fn nothing_added<'a>(other: Step<'a>, first: &Step<'a>) -> Refusal<'a> {
    Refusal {
        offer: other.offer,
        gate: Gate::AddsNothing,
        reason: format!(
            "It fits, and {} already answers; {} points to {}.",
            first.offer.id(),
            other.score.total(),
            first.score.total()
        ),
    }
}

/// The second source at the time of the first, so that the two can be compared.
fn same_time<'a>(
    other: &Step<'a>,
    first: &Step<'a>,
    request: &Request<'_>,
    left: Left,
) -> Result<Step<'a>, Refusal<'a>> {
    let question = Request {
        when: first
            .times
            .filter(|times| !times.newest)
            .and_then(|times| Span::new(times.first, times.last))
            .or(request.when),
        ..*request
    };
    through_the_gates(other.offer, &question, left, For::TheAnswer)
}

/// Why a second source is wanted, if one is.
fn wants_check(first: &Step<'_>, request: &Request<'_>) -> Option<Wanted> {
    match request.corroborate {
        Corroborate::Never => None,
        Corroborate::Always => Some(Wanted::Asked),
        Corroborate::WhenUseful => {
            if matches!(request.purpose, Purpose::Compare | Purpose::Trend) {
                Some(Wanted::Purpose)
            } else if first.offer.source.evidence == Evidence::Model {
                Some(Wanted::Model)
            } else if first.coverage < 1.0 {
                Some(Wanted::Part)
            } else if first.is_old {
                Some(Wanted::Old)
            } else {
                None
            }
        }
    }
}

/// A length in words: `30 m`, `5 km`.
#[must_use]
pub fn length(metres: u32) -> String {
    if metres >= 1_000 && metres.is_multiple_of(100) {
        let km = f64::from(metres) / 1_000.0;
        format!("{km} km")
    } else {
        format!("{metres} m")
    }
}
