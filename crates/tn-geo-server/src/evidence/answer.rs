//! `get_geographic_evidence`: the answer, with every source, comparison, gap and read behind it.
//!
//! One value is built, and the text in `summary` is written from that value (#772). So a number
//! cannot be in the text and not in the fields.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::catalog::Source;
use tn_geo::compare::{Compared, compare};
use tn_geo::confidence::{self, Checked, Facts};
use tn_geo::period::Span;
use tn_geo::route::{self, Access, Check, National, Step, Time, length};
use tn_mcp_common::terms::SourceTerms;
use tn_mcp_common::{CacheAge, Caveat, FieldClass, ResultEnvelope, ToolFailure};

use super::findings::{self, Confidence, Finding, Item};
use super::gather::{Failed, Gathered, Got, Stores, gather};
use super::plan::{
    AreaOfInterest, LinkedSource, RejectedSource, Role, Score, TimePeriod, rejected, second_source,
};
use super::question::{Asked, EvidenceArgs, Purpose, SourcesArgs, ThemeId, Where};
use super::reading::{Reading, placed_by, sends_position};
use super::summary;
use crate::features::ReadFrom;
use crate::features::store::Origin;
use crate::grids::table::ReadBy;
use crate::next::ReadyCall;
use crate::server::SERVER;
use crate::sources::{Authority, Evidence, RecordedSource, SourceRecord, day_unix};

/// The most findings of an answer. The places of lists that stand beside the answer are the
/// first to be left out, and a finding of the source that answers never is.
pub(super) const MOST_FINDINGS: usize = 30;

/// The most calls an answer proposes.
const MOST_NEXT_CALLS: usize = 3;

/// The sentence on a Tunisian site that did not answer (ADR-0037).
const SILENT_IN_TUNISIA: &str =
    "This site answers from inside Tunisia and often refuses connections from abroad.";

/// What was asked, as it was understood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Query {
    /// The indicator.
    pub indicator: String,
    /// The question it stands for.
    pub asks: String,
    /// What the answer is for.
    // The values are in the input schema.
    #[schemars(with = "String")]
    pub purpose: Purpose,
    /// When a second source is read.
    #[schemars(with = "String")]
    pub corroborate: super::question::Corroborate,
}

/// How a source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccessMethod {
    /// From a table or a map that this server holds.
    FixedReference,
    /// From the publisher's file or service of places and zones.
    LiveFeatures,
    /// From the cell of a publisher's grid.
    GridValues,
}

/// One source of the answer.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct EvidenceSource {
    /// The id that findings name: a layer of this server, or the source itself.
    pub dataset_id: String,
    /// The source, as `find_geographic_sources` names it.
    pub source_id: String,
    /// The title its publisher gives it.
    pub title: String,
    /// Who publishes it.
    pub publisher: String,
    /// Whether a Tunisian public body answers for it. It says nothing of quality.
    pub authority: Authority,
    /// What kind of body the publisher is.
    pub publisher_kind: String,
    /// How its content was obtained.
    pub method: Evidence,
    /// What it is in the answer.
    pub role: Role,
    /// Why it was chosen.
    pub why_selected: String,
    /// How well it fits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<Score>,
    /// Whether it was made from other things than the source that answers. Absent for that source
    /// itself, and when it is not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub independent: Option<bool>,
    /// How it was read.
    pub access_method: AccessMethod,
    /// Set when the publisher did not answer and a dated copy did.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_a_copy: bool,
    /// Set when the publisher was told where the point is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub position_was_sent: bool,
    /// Where a person can see it.
    pub source_url: String,
    /// The ground one of its values stands for. Absent for a list of places.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    /// Its edition or date.
    pub dataset_version: String,
    /// When it was read: a time for a source asked on the day, a day for what this server holds.
    pub retrieved_at: String,
    /// The reference system its publisher keeps it in. Positions in this answer are on WGS 84.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_crs: Option<String>,
    /// What the publisher says of reuse, or `none stated`.
    pub licence: String,
    /// The line to cite.
    pub attribution: String,
    /// What it cannot tell.
    pub limitations: Vec<String>,
}

/// Whether the sources agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Agreement {
    /// An independent source gives the same, within the tolerance.
    Agree,
    /// An independent source gives something else.
    Differ,
    /// There is an independent source, and its values cannot be set against these.
    NotComparable,
    /// No independent source has a value.
    SingleSource,
}

/// What came of setting two values side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonResult {
    /// They are at most `tolerance` apart.
    Agree,
    /// They are further apart.
    Differ,
    /// They cannot be compared: see `reasons`.
    NotComparable,
}

/// Two values side by side. Neither is changed, and the first one stays the answer.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Comparison {
    /// The source that answers.
    pub first: String,
    /// The other one.
    pub second: String,
    /// The time the first value is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observation_date: Option<String>,
    /// What came of it.
    pub result: ComparisonResult,
    /// How far apart they are, without a sign. Worked out by this server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difference: Option<f64>,
    /// How far apart they can be and still agree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<f64>,
    /// The unit of both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Whether the two were made from different things. Absent when that is not known. Only then
    /// does one check the other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub independent: Option<bool>,
    /// What can explain a difference, or why they cannot be compared.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
}

/// What the sources say of each other.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Validation {
    /// Whether they agree.
    pub cross_source_agreement: Agreement,
    /// Each pair that was set side by side.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comparisons: Vec<Comparison>,
    /// Each difference, as a sentence.
    pub discrepancies: Vec<String>,
    /// How values are compared.
    pub methodology: String,
}

/// A source that did not answer, and the one that took its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Substitution {
    /// The source that comes first by the rules.
    pub planned: String,
    /// The one that was read.
    pub used: String,
    /// What happened to the first.
    pub reason: String,
}

/// What the answer cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Cost {
    /// The layers and cells that were looked at. One that this server still had in memory counts.
    pub reads: u32,
    /// The most that were allowed.
    pub ceiling: u32,
}

/// A call that goes on from here.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct NextCall {
    /// What it gives.
    pub why: String,
    /// The call.
    #[serde(flatten)]
    pub call: ReadyCall,
}

/// An answer with the evidence for it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct GeographicEvidence {
    /// The answer as text: what was found, what it was compared with, how sure it is and what is
    /// missing. Every number in it is also in a field below.
    pub summary: String,
    /// What was asked.
    pub query: Query,
    /// Where.
    pub area_of_interest: AreaOfInterest,
    /// When. Absent when the newest was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_period: Option<TimePeriod>,
    /// How sure the answer is: the lowest word among the values of the source that answers.
    pub overall_confidence: Confidence,
    /// What was found, the source that answers first.
    pub findings: Vec<Finding>,
    /// What the sources say of each other.
    pub validation: Validation,
    /// What is missing.
    pub gaps: Vec<String>,
    /// What to know before this is used.
    pub limitations: Vec<String>,
    /// The sources that were read.
    pub sources: Vec<EvidenceSource>,
    /// Sources that fit and that this server does not read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkedSource>,
    /// Every other source, with the reason.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rejected_sources: Vec<RejectedSource>,
    /// Sources that did not answer and were replaced.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub substitutions: Vec<Substitution>,
    /// What it cost.
    pub cost: Cost,
    /// What can be asked next.
    pub next_calls: Vec<NextCall>,
}

/// The fields that are not the publishers' own values.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("summary", FieldClass::Calculated),
    ("area_of_interest", FieldClass::Calculated),
    ("overall_confidence", FieldClass::Calculated),
    ("findings[].value", FieldClass::Transformed),
    ("findings[].class", FieldClass::Transformed),
    ("findings[].count", FieldClass::Calculated),
    ("findings[].details", FieldClass::Transformed),
    ("findings[].distance_km", FieldClass::Calculated),
    ("findings[].geometry", FieldClass::Calculated),
    ("findings[].observation_date", FieldClass::Transformed),
    ("findings[].observation_period", FieldClass::Calculated),
    ("findings[].coverage_fraction", FieldClass::Calculated),
    ("findings[].confidence", FieldClass::Calculated),
    ("findings[].confidence_rule", FieldClass::Calculated),
    ("findings[].interpretation", FieldClass::Calculated),
    ("validation", FieldClass::Calculated),
];

/// The answer of `get_geographic_evidence`.
///
/// # Errors
///
/// As [`super::gather::gather`] for a question that cannot be answered, and an
/// `invalid_arguments` failure that names an argument and what would do.
pub(crate) async fn evidence(
    stores: Stores<'_>,
    args: &EvidenceArgs,
) -> Result<ResultEnvelope<GeographicEvidence>, ToolFailure> {
    let now = stores.features.now();
    let asked = Asked::read(args, now)?;
    let gathered = gather(stores, &asked).await?;
    Answer {
        args,
        asked: &asked,
        gathered: &gathered,
        now,
    }
    .envelope()
}

/// What an answer is made from.
struct Answer<'a> {
    args: &'a EvidenceArgs,
    asked: &'a Asked,
    gathered: &'a Gathered,
    now: u64,
}

/// The findings of one step.
struct Told<'a> {
    step: &'a Step<'static>,
    items: Vec<Item>,
}

impl Answer<'_> {
    fn steps(&self) -> impl Iterator<Item = (&Step<'static>, Option<&Got>)> {
        self.gathered
            .plan
            .steps
            .iter()
            .zip(self.gathered.got.iter().map(Option::as_ref))
    }

    /// The steps that gave something, each with what it gave.
    fn read(&self) -> impl Iterator<Item = (&Step<'static>, &Got)> {
        self.steps()
            .filter_map(|(step, got)| Some((step, got?)))
            .filter(|(_, got)| !matches!(got, Got::NeedsPoint))
    }

    fn envelope(&self) -> Result<ResultEnvelope<GeographicEvidence>, ToolFailure> {
        let mut told: Vec<Told<'_>> = self
            .read()
            .map(|(step, got)| Told {
                step,
                items: findings::of(step, got, self.asked),
            })
            .collect();
        let comparisons = self.comparisons(&told);
        let rules = self.judge(&mut told, &comparisons);
        let mut limitations = self.limitations();
        let (findings, left_out) = fitting(told);
        if left_out > 0 {
            limitations.push(format!(
                "{left_out} places of the lists beside the answer are not given, to keep it short."
            ));
        }
        let next_calls = self.next_calls(&findings)?;
        let plan = &self.gathered.plan;
        let mut evidence = GeographicEvidence {
            summary: String::new(),
            query: Query {
                indicator: self.asked.indicator.id.clone(),
                asks: self.asked.indicator.asks.clone(),
                purpose: self.asked.purpose,
                corroborate: self.asked.corroborate,
            },
            area_of_interest: AreaOfInterest::of(&self.asked.place),
            time_period: self.asked.when.map(TimePeriod::of),
            overall_confidence: confidence::overall(rules).into(),
            validation: self.validation(comparisons, &findings),
            findings,
            gaps: self.gaps(),
            limitations,
            sources: self.sources(),
            links: plan
                .links
                .iter()
                .map(|offer| LinkedSource::of(offer))
                .collect(),
            rejected_sources: rejected(plan, self.asked),
            substitutions: self.substitutions(),
            cost: Cost {
                reads: self.gathered.reads,
                ceiling: self.asked.request.max_reads,
            },
            next_calls,
        };
        evidence.summary = summary::of(&evidence);
        Ok(self.with_provenance(evidence))
    }

    /// Each value of the first source beside the value of every other source of the same
    /// indicator, at the same time where there is one.
    fn comparisons(&self, told: &[Told<'_>]) -> Vec<(Comparison, Compared)> {
        let Some(first) = told
            .iter()
            .find(|told| told.step.role == route::Role::Primary)
        else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for other in told.iter().filter(|other| {
            other.step.role != route::Role::Primary
                && other.step.offer.indicator == first.step.offer.indicator
        }) {
            for item in first.items.iter().filter(|item| item.finding.has_value()) {
                let Some(side) = &item.side else { continue };
                let values = || {
                    other
                        .items
                        .iter()
                        .filter(|other| other.finding.has_value())
                        .filter_map(|other| other.side.as_ref())
                };
                // The one of the same time, or else the first: then the reason is the time.
                let Some(beside) = values()
                    .find(|beside| beside.time == side.time)
                    .or_else(|| values().next())
                else {
                    continue;
                };
                let compared = compare(self.asked.indicator, side, beside);
                all.push((
                    comparison(first.step, other.step, &item.finding, &compared),
                    compared,
                ));
            }
        }
        all
    }

    /// Give every finding its word, and return the rules behind the values of the source that
    /// answers.
    fn judge(
        &self,
        told: &mut [Told<'_>],
        comparisons: &[(Comparison, Compared)],
    ) -> Vec<confidence::Rule> {
        let is_substitute = self
            .gathered
            .failed
            .iter()
            .any(|failed| failed.role == route::Role::Primary);
        let mut rules = Vec::new();
        for told in told {
            let step = told.step;
            let is_first = step.role == route::Role::Primary;
            let id = step.offer.id();
            for item in &mut told.items {
                let of_this: Vec<&Compared> = comparisons
                    .iter()
                    .filter(|(pair, _)| pair.independent == Some(true))
                    .filter(|(pair, _)| {
                        if is_first {
                            pair.observation_date == item.finding.observation_date
                        } else {
                            pair.second == id
                        }
                    })
                    .map(|(_, compared)| compared)
                    .collect();
                let checked = match step.role {
                    route::Role::Contextual => Checked::NotWanted,
                    _ => checked(&of_this, self.gathered.plan.check),
                };
                let source = step.offer.source;
                let has_value = item.finding.has_value();
                let rule = findings::judge(
                    &mut item.finding,
                    &Facts {
                        has_value,
                        is_substitute: is_first && is_substitute,
                        checked,
                        coverage: step.coverage,
                        is_old: step.is_old,
                        kind: self.asked.indicator.kind,
                        authority: source.authority,
                        evidence: source.evidence,
                        one_cell_of_a_unit: step.offer.cell_metres.is_some()
                            && matches!(self.asked.place, Where::Unit(_)),
                        placed_by_outlines: step.offer.cell_metres.is_none()
                            && placed_by(step, &self.asked.place).is_some(),
                    },
                );
                if is_first && has_value {
                    rules.push(rule);
                }
            }
        }
        rules
    }

    fn validation(
        &self,
        comparisons: Vec<(Comparison, Compared)>,
        findings: &[Finding],
    ) -> Validation {
        let independent: Vec<ComparisonResult> = comparisons
            .iter()
            .filter(|(pair, _)| pair.independent == Some(true))
            .map(|(pair, _)| pair.result)
            .collect();
        let cross_source_agreement = if independent.contains(&ComparisonResult::Differ) {
            Agreement::Differ
        } else if independent.contains(&ComparisonResult::Agree) {
            Agreement::Agree
        } else if independent.is_empty() {
            Agreement::SingleSource
        } else {
            Agreement::NotComparable
        };
        let comparisons: Vec<Comparison> = comparisons.into_iter().map(|(pair, _)| pair).collect();
        let value = |id: &str, date: Option<&String>| {
            findings
                .iter()
                .filter(|finding| finding.dataset_id == id)
                .find(|finding| date.is_none() || finding.observation_date.as_ref() == date)
                .and_then(|finding| finding.value)
        };
        let discrepancies = comparisons
            .iter()
            .filter(|pair| pair.result == ComparisonResult::Differ)
            .filter_map(|pair| {
                let unit = pair.unit.as_deref().map_or("", summary::unit);
                let first = value(&pair.first, pair.observation_date.as_ref())?;
                Some(format!(
                    "`{}` gives {}{unit}, and `{}` is {}{unit} away from it, more than the {}{unit} \
                     at which the two would still agree. What can explain it: {}.",
                    pair.first,
                    summary::number(first),
                    pair.second,
                    summary::number(pair.difference?),
                    summary::number(pair.tolerance?),
                    pair.reasons.join(", ")
                ))
            })
            .collect();
        let mut methodology = "Two values are compared when they are in one unit, of one time and \
             for places of similar size, and when somebody states how far apart they can be. \
             Nothing is averaged, filled in or corrected, and a difference does not change which \
             source answers."
            .to_owned();
        if let Some(own) = &self.asked.indicator.tolerance {
            methodology.push_str(&format!(
                " Here they agree up to {}{} apart, because {}.",
                summary::number(own.value),
                self.asked
                    .indicator
                    .unit
                    .as_deref()
                    .map_or("", summary::unit),
                own.because
            ));
        }
        Validation {
            cross_source_agreement,
            comparisons,
            discrepancies,
            methodology,
        }
    }

    fn gaps(&self) -> Vec<String> {
        let plan = &self.gathered.plan;
        let mut gaps = Vec::new();
        for failed in &self.gathered.failed {
            gaps.push(did_not_answer(failed));
        }
        if plan.primary().is_none() {
            gaps.push(if plan.links.is_empty() {
                let reasons: Vec<String> = plan
                    .refused
                    .iter()
                    .filter(|refusal| refusal.offer.indicator == self.asked.indicator.id)
                    .map(|refusal| format!("`{}`: {}", refusal.offer.id(), refusal.reason))
                    .collect();
                format!(
                    "No source of this server answers this here. {}",
                    reasons.join(" ")
                )
            } else {
                "This server reads no source for this. Those under `links` have it.".to_owned()
            });
        }
        match plan.national {
            National::Linked => gaps.push(
                "A Tunisian public body publishes this, and this server does not read it: see \
                 `links`."
                    .to_owned(),
            ),
            National::None if self.asked.indicator.national_expected => gaps.push(
                "No source of a Tunisian public body that this server may read covers this."
                    .to_owned(),
            ),
            _ => {}
        }
        if let (_, Some(because)) = second_source(plan.check)
            && matches!(plan.check, Check::Missing(_))
            && plan.primary().is_some()
        {
            gaps.push(format!(
                "A second source is needed, because {because}, and none that was made from other \
                 data can be read."
            ));
        }
        for (step, got) in self.steps() {
            let id = step.offer.id();
            if let Some(times) = step.times.filter(|times| times.left_out > 0) {
                gaps.push(format!(
                    "`{id}` was read from {} on. {} earlier ones were asked for and are not read.",
                    times.first.written(),
                    times.left_out
                ));
            }
            if step.role != route::Role::Contextual
                && let Some(missing) = self.asked.when.and_then(|when| not_covered(step, when))
            {
                gaps.push(missing);
            }
            match got {
                Some(Got::NeedsPoint) => gaps.push(format!(
                    "`{id}` is read at a place, and the question names none."
                )),
                None => gaps.push(format!(
                    "`{id}` was not read: too few reads were left after another source failed."
                )),
                Some(_) => {}
            }
        }
        gaps
    }

    fn limitations(&self) -> Vec<String> {
        let mut limitations = self.asked.notes.clone();
        let reads_cells = self.read().any(|(_, got)| matches!(got, Got::Cells(_)));
        if let (Where::Unit(unit), true) = (&self.asked.place, reads_cells) {
            limitations.push(format!(
                "A value of a grid is that of one cell at a place inside {}, and not of the whole \
                 unit.",
                unit.division.french_name()
            ));
        }
        let lists_by_outline = self.read().any(|(_, got)| matches!(got, Got::Features(_)))
            && matches!(self.asked.place, Where::Unit(_));
        if lists_by_outline {
            limitations.push(
                "What is inside the unit was decided with the World Bank's outlines, which are \
                 not the legal limits. Near a border a place can be counted on the wrong side."
                    .to_owned(),
            );
        }
        for (step, got) in self.read() {
            match got {
                Got::Containing(found) => {
                    for note in crate::containing::notes(found) {
                        if !limitations.contains(&note) {
                            limitations.push(note);
                        }
                    }
                }
                Got::Units(_) if matches!(self.asked.place, Where::Point(..)) => limitations.push(
                    "The figure is that of the whole delegation that holds the point, by the \
                     World Bank's outlines."
                        .to_owned(),
                ),
                Got::Units(_)
                    if matches!(self.asked.place, Where::Country)
                        && self.asked.indicator.unit.is_some() =>
                {
                    limitations.push(
                        "The figures are those of each governorate. No total is worked out."
                            .to_owned(),
                    );
                }
                Got::Features(found) => {
                    let layer = found.read();
                    if let Origin::Copy(copy, why) = &layer.origin {
                        let mut sentence = format!(
                            "`{}` is from a copy of {}: {why}.",
                            step.offer.id(),
                            copy.head.retrieved
                        );
                        if layer.layer.is_on_a_tunisian_site() {
                            sentence.push(' ');
                            sentence.push_str(SILENT_IN_TUNISIA);
                        }
                        limitations.push(sentence);
                    }
                }
                _ => {}
            }
        }
        limitations
    }

    /// The sources that were read, each once for each thing it is in the answer.
    fn sources(&self) -> Vec<EvidenceSource> {
        let mut sources: Vec<EvidenceSource> = Vec::new();
        for (step, got) in self.read() {
            let of_this = self.source(step, got);
            if !sources
                .iter()
                .any(|known| known.dataset_id == of_this.dataset_id)
            {
                sources.push(of_this);
            }
        }
        let outlines = self
            .read()
            .find_map(|(step, _)| placed_by(step, &self.asked.place));
        if let (Some(outlines), Some(record)) = (outlines, RecordedSource::Outlines.record())
            && !sources.iter().any(|known| known.dataset_id == outlines.id)
        {
            let limit = crate::containing::OUTLINES_ARE.to_owned();
            sources.push(EvidenceSource {
                role: Role::Contextual,
                why_selected: "Its outlines tie what was read to the place.".to_owned(),
                score: None,
                access_method: AccessMethod::FixedReference,
                limitations: vec![limit],
                ..described(outlines, &outlines.id, record)
            });
        }
        sources
    }

    fn source(&self, step: &Step<'static>, got: &Got) -> EvidenceSource {
        let source = step.offer.source;
        let at = tn_mcp_common::rfc3339_utc(self.retrieved(got));
        let (record, limits, from_a_copy) = match got {
            Got::Cells(cells) => {
                let record = if cells.layer.read == ReadBy::Recorded {
                    SourceRecord::looked_at(source, &source.address, &cells.layer.looked_on)
                } else {
                    SourceRecord::looked_at(source, &source.address, &at)
                };
                (record, Some(cells.layer.limits.clone()), false)
            }
            Got::Features(found) => (
                found
                    .source(self.now)
                    .unwrap_or_else(|| SourceRecord::looked_at(source, &source.address, &at)),
                Some(found.read().layer.limits.clone()),
                matches!(found.read_from(), ReadFrom::Copy)
                    && step.offer.access != Access::Recorded,
            ),
            Got::Units(_) | Got::Containing(_) | Got::NeedsPoint => (
                RecordedSource::ALL
                    .iter()
                    .find(|recorded| recorded.id() == source.id)
                    .and_then(|recorded| recorded.record())
                    .unwrap_or_else(|| SourceRecord::looked_at(source, &source.address, &at)),
                (source.id == RecordedSource::Outlines.id())
                    .then(|| crate::containing::OUTLINES_ARE.to_owned()),
                false,
            ),
        };
        EvidenceSource {
            role: step.role.into(),
            why_selected: step.why.clone(),
            score: Some(step.score.into()),
            independent: step.independent,
            access_method: match step.offer.access {
                Access::Recorded | Access::Link => AccessMethod::FixedReference,
                Access::Features => AccessMethod::LiveFeatures,
                Access::Grid => AccessMethod::GridValues,
            },
            from_a_copy,
            position_was_sent: sends_position(step, &self.asked.place),
            resolution: step
                .offer
                .cell_metres
                .map(|metres| format!("cells of about {}", length(metres))),
            limitations: limits.into_iter().collect(),
            ..described(source, step.offer.id(), record)
        }
    }

    /// When what a step gave was read, in seconds since 1970.
    fn retrieved(&self, got: &Got) -> u64 {
        match got {
            Got::Cells(cells) if cells.layer.read == ReadBy::Recorded => {
                day_unix(&cells.layer.looked_on)
            }
            Got::Cells(cells) => age(cells).fetched_at(self.now),
            Got::Features(found) => found.read_on(self.now),
            Got::Units(_) => RecordedSource::Census.retrieved_unix(),
            Got::Containing(_) => RecordedSource::Outlines.retrieved_unix(),
            Got::NeedsPoint => self.now,
        }
    }

    fn substitutions(&self) -> Vec<Substitution> {
        let plan = &self.gathered.plan;
        self.gathered
            .failed
            .iter()
            .filter_map(|failed| {
                let used = plan.steps.iter().find(|step| {
                    step.role == failed.role && step.offer.indicator == failed.offer.indicator
                })?;
                Some(Substitution {
                    planned: failed.offer.id().to_owned(),
                    used: used.offer.id().to_owned(),
                    reason: failed.failure.message().to_owned(),
                })
            })
            .collect()
    }

    /// What can be asked next, the most useful first.
    fn next_calls(&self, findings: &[Finding]) -> Result<Vec<NextCall>, ToolFailure> {
        const AGAIN: &str = "get_geographic_evidence";
        let mut next = Vec::new();
        let mut add = |why: String, call: ReadyCall| next.push(NextCall { why, call });
        let plan = &self.gathered.plan;
        let primary = plan.primary();
        if let Some(times) = primary
            .and_then(|step| step.times)
            .filter(|times| times.left_out > 0)
            && self.args.from.is_some()
        {
            let earlier = EvidenceArgs {
                to: Some(times.first.before().written()),
                ..self.args.clone()
            };
            add(
                format!("The time before {}.", times.first.written()),
                ReadyCall::of(AGAIN, &earlier)?,
            );
        }
        let shown = findings
            .iter()
            .filter(|finding| finding.role == Role::Primary && finding.count.is_none())
            .count();
        if let Some((step, Got::Features(found))) = self
            .read()
            .find(|(step, _)| step.role == route::Role::Primary)
            && found.features().len() > shown
            && let Some(call) = Reading::of(step, self.asked)?.call()?
        {
            add(
                format!("The list itself, of {} records.", found.features().len()),
                call,
            );
        }
        if self
            .gathered
            .failed
            .iter()
            .any(|failed| failed.role == route::Role::Primary)
        {
            add(
                "The same question later, when the source that comes first may answer.".to_owned(),
                ReadyCall::of(AGAIN, self.args)?,
            );
        }
        let is_checkable = plan.check == Check::NotWanted
            && primary.is_some_and(|primary| {
                plan.refused.iter().any(|refusal| {
                    refusal.gate == route::Gate::AddsNothing
                        && refusal.offer.indicator == primary.offer.indicator
                        && refusal.offer.access != Access::Link
                        && refusal.offer.source.is_independent_of(primary.offer.source)
                })
            });
        if is_checkable {
            let checked = EvidenceArgs {
                corroborate: Some(super::question::Corroborate::Always),
                ..self.args.clone()
            };
            add(
                "The same with a second source that checks the first.".to_owned(),
                ReadyCall::of(AGAIN, &checked)?,
            );
        }
        if primary.is_some()
            && self.asked.purpose != Purpose::Context
            && !self.asked.indicator.beside.is_empty()
        {
            let wider = EvidenceArgs {
                purpose: Some(Purpose::Context),
                ..self.args.clone()
            };
            add(
                format!(
                    "The same with what helps to understand it: {}.",
                    self.asked.indicator.beside.join(", ")
                ),
                ReadyCall::of(AGAIN, &wider)?,
            );
        }
        let subject = SourcesArgs {
            indicator: None,
            theme: Some(ThemeId(self.asked.indicator.theme.word().to_owned())),
            ..SourcesArgs::from(self.args)
        };
        add(
            "What else can be asked of this subject here.".to_owned(),
            ReadyCall::of("find_geographic_sources", &subject)?,
        );
        next.truncate(MOST_NEXT_CALLS);
        Ok(next)
    }

    fn caveats(&self, evidence: &GeographicEvidence) -> Vec<Caveat> {
        let mut caveats: Vec<Caveat> = Vec::new();
        for failed in &self.gathered.failed {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "`{}` could not be read: {}",
                    failed.offer.id(),
                    failed.failure.message()
                ),
            });
        }
        for (step, got) in self.read() {
            match got {
                Got::Cells(cells) => {
                    for (period, found) in &cells.values {
                        if let Err(failure) = found {
                            let when = period
                                .map(|period| format!(" of {}", period.written()))
                                .unwrap_or_default();
                            caveats.push(Caveat::PartialCoverage {
                                detail: format!(
                                    "`{}`{when} could not be read: {}",
                                    step.offer.id(),
                                    failure.message()
                                ),
                            });
                        }
                    }
                    let age = age(cells);
                    if age.is_stale() {
                        caveats.push(Caveat::Stale {
                            age_seconds: age.age().as_secs(),
                        });
                    }
                }
                Got::Features(found) => {
                    let shown = evidence
                        .findings
                        .iter()
                        .filter(|finding| finding.dataset_id == step.offer.id())
                        .count();
                    caveats.extend(found.records(0..shown).1);
                }
                _ => {}
            }
            if let Some(times) = step.times.filter(|times| times.left_out > 0) {
                caveats.push(Caveat::Truncated {
                    returned: times.count as usize,
                    limit: times.count as usize,
                });
            }
        }
        let mut once: Vec<Caveat> = Vec::new();
        for caveat in caveats {
            if !once.contains(&caveat) {
                once.push(caveat);
            }
        }
        once
    }

    /// The answer as old as the oldest thing in it, under the terms of every source it used.
    fn with_provenance(&self, evidence: GeographicEvidence) -> ResultEnvelope<GeographicEvidence> {
        let caveats = self.caveats(&evidence);
        let refs: Vec<&str> = self
            .read()
            .flat_map(|(step, _)| [Some(step.offer.source), placed_by(step, &self.asked.place)])
            .flatten()
            .filter_map(|source| source.terms_ref.as_deref())
            .collect();
        let oldest = self.read().map(|(_, got)| self.retrieved(got)).min();
        let envelope = match (refs.first(), evidence.sources.first(), oldest) {
            (Some(first), Some(source), Some(oldest)) => {
                let address = source.source_url.clone();
                let terms = SourceTerms::for_portal(first)
                    .with_contributing(refs.iter().copied())
                    .derived();
                ResultEnvelope::for_portal(evidence, *first, &address, oldest).with_terms(terms)
            }
            _ => ResultEnvelope::for_server(evidence, SERVER, self.now),
        };
        caveats.into_iter().fold(
            envelope.with_field_classes(FIELD_CLASSES),
            ResultEnvelope::with_caveat,
        )
    }
}

/// The age of the oldest cell.
fn age(cells: &crate::grids::Cells) -> CacheAge {
    cells
        .values
        .iter()
        .filter_map(|(_, found)| found.as_ref().ok())
        .fold(CacheAge::NOW, |age, found| age.older(found.age))
}

/// A source without what it is in an answer.
fn described(source: &Source, id: &str, record: SourceRecord) -> EvidenceSource {
    EvidenceSource {
        dataset_id: id.to_owned(),
        source_id: source.id.clone(),
        title: record.title,
        publisher: record.publisher,
        authority: record.authority,
        publisher_kind: source.publisher_kind.clone(),
        method: record.evidence,
        role: Role::Contextual,
        why_selected: String::new(),
        score: None,
        independent: None,
        access_method: AccessMethod::FixedReference,
        from_a_copy: false,
        position_was_sent: false,
        source_url: record.url,
        resolution: None,
        dataset_version: record.edition,
        retrieved_at: record.retrieved_at,
        native_crs: source.crs.clone(),
        licence: record.terms,
        attribution: record.attribution,
        limitations: Vec::new(),
    }
}

fn comparison(
    first: &Step<'static>,
    second: &Step<'static>,
    finding: &Finding,
    compared: &Compared,
) -> Comparison {
    let words = |reasons: &[tn_geo::compare::Reason]| {
        reasons
            .iter()
            .map(|reason| reason.words().to_owned())
            .collect()
    };
    let (result, difference, tolerance, reasons) = match compared {
        Compared::Agree {
            difference,
            tolerance,
        } => (
            ComparisonResult::Agree,
            Some(*difference),
            Some(*tolerance),
            Vec::new(),
        ),
        Compared::Differ {
            difference,
            tolerance,
            reasons,
        } => (
            ComparisonResult::Differ,
            Some(*difference),
            Some(*tolerance),
            words(reasons),
        ),
        Compared::NotComparable(test) => (
            ComparisonResult::NotComparable,
            None,
            None,
            vec![test.sentence().to_owned()],
        ),
    };
    Comparison {
        first: first.offer.id().to_owned(),
        second: second.offer.id().to_owned(),
        observation_date: finding.observation_date.clone(),
        result,
        difference: difference.map(rounded),
        tolerance,
        unit: difference.and(finding.unit.clone()),
        independent: second.independent,
        reasons,
    }
}

/// A difference without the noise of a subtraction of two decimal numbers.
fn rounded(number: f64) -> f64 {
    (number * 1_000_000.0).round() / 1_000_000.0
}

/// What an independent source said of a value.
fn checked(comparisons: &[&Compared], check: Check) -> Checked {
    let any = |is: fn(&Compared) -> bool| comparisons.iter().any(|compared| is(compared));
    if any(|compared| matches!(compared, Compared::Differ { .. })) {
        Checked::Differs
    } else if any(|compared| matches!(compared, Compared::Agree { .. })) {
        Checked::Agrees
    } else if !comparisons.is_empty() {
        Checked::NotComparable
    } else if check == Check::NotWanted {
        Checked::NotWanted
    } else {
        Checked::Missing
    }
}

/// The findings in the order of the steps, at most [`MOST_FINDINGS`], and how many were left out.
fn fitting(told: Vec<Told<'_>>) -> (Vec<Finding>, usize) {
    let mut findings: Vec<Finding> = told
        .into_iter()
        .flat_map(|told| told.items)
        .map(|item| item.finding)
        .collect();
    let all = findings.len();
    while findings.len() > MOST_FINDINGS {
        let Some(last) = findings.iter().rposition(|finding| {
            finding.role == Role::Contextual && finding.name.is_some() && finding.count.is_none()
        }) else {
            break;
        };
        findings.remove(last);
    }
    let left_out = all - findings.len();
    (findings, left_out)
}

/// What of the time asked for a series does not have, as a sentence.
fn not_covered(step: &Step<'_>, when: Span) -> Option<String> {
    let (Time::Steps(series), Some(times)) = (step.offer.time, step.times) else {
        return None;
    };
    let id = step.offer.id();
    let first = times.first.written();
    let last = times.last.written();
    let is_short_at_first =
        when.first().first(series.every) < times.first && times.first == series.first();
    let is_short_at_last = times.last < when.last().last(series.every);
    match (is_short_at_first, is_short_at_last) {
        (true, true) => Some(format!(
            "`{id}` has nothing before {first} and after {last}."
        )),
        (true, false) => Some(format!("`{id}` has nothing before {first}.")),
        (false, true) => Some(format!("`{id}` has nothing after {last}.")),
        (false, false) => None,
    }
}

/// A source that did not answer, with what is known of it.
fn did_not_answer(failed: &Failed) -> String {
    let source = failed.offer.source;
    let mut sentence = format!(
        "`{}`, of {}, did not answer. It was last checked on {}.",
        failed.offer.id(),
        source.publisher,
        source.verified
    );
    let is_in_tunisia = failed.offer.layer.as_ref().is_some_and(|id| {
        crate::features::table::layers()
            .iter()
            .any(|layer| layer.id == *id && layer.is_on_a_tunisian_site())
    });
    if is_in_tunisia {
        sentence.push(' ');
        sentence.push_str(SILENT_IN_TUNISIA);
    }
    sentence
}
