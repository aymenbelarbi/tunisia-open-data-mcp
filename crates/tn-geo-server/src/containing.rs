//! `find_containing_areas`: the governorate and delegation a point is in.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::containing::{self, Containing, Match, NEAR_A_BORDER_M, Relation};
use tn_geo::distance::published_km;
use tn_geo::divisions::{self, Division};
use tn_mcp_common::terms::SourceTerms;
use tn_mcp_common::{Caveat, FieldClass, ResultEnvelope, ToolFailure};

use crate::areas::{AreaRef, FindAreasArgs};
use crate::next::ReadyCall;
use crate::point;
use crate::sources::{RecordedSource, SourceRecord};

/// The levels that have outlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutlinedLevel {
    /// Governorates only.
    Governorate,
    /// Delegations only.
    Delegation,
}

/// Arguments of `find_containing_areas`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ContainingArgs {
    /// Latitude of the point in decimal degrees, 29 to 38.5 in Tunisia.
    #[schemars(range(min = -90.0, max = 90.0))]
    pub latitude: f64,
    /// Longitude of the point in decimal degrees, 6 to 13.7 in Tunisia.
    #[schemars(range(min = -180.0, max = 180.0))]
    pub longitude: f64,
    /// Only this level. Omit for both. Sectors have no outlines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<OutlinedLevel>,
}

/// What a unit is to the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AreaRelation {
    /// The point is in it.
    Inside,
    /// The point is exactly on its border.
    OnBorder,
    /// The point is outside it, within 1 km of its border.
    Beside,
    /// The point is in no unit and beside none, and this is the nearest.
    Nearest,
}

impl From<Relation> for AreaRelation {
    fn from(relation: Relation) -> Self {
        match relation {
            Relation::Inside => Self::Inside,
            Relation::OnBorder => Self::OnBorder,
            Relation::Beside => Self::Beside,
        }
    }
}

/// A unit and what it is to the point.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ContainingArea {
    /// The statistics institute's code.
    pub code: String,
    /// Its French name.
    pub name_fr: String,
    /// Its Arabic name.
    pub name_ar: String,
    /// What it is to the point.
    pub relation: AreaRelation,
    /// Kilometres from the point to the nearest place on the border of this delegation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_distance_km: Option<f64>,
    /// The governorate of a delegation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governorate: Option<AreaRef>,
    /// The source of the outline, in `sources`.
    pub source_id: String,
}

impl ContainingArea {
    fn delegation(found: &Match, relation: AreaRelation) -> Self {
        Self {
            border_distance_km: Some(published_km(found.to_border_m)),
            governorate: divisions::division(found.division.governorate()).map(AreaRef::from),
            ..Self::governorate(found.division, relation)
        }
    }

    fn governorate(division: &Division, relation: AreaRelation) -> Self {
        Self {
            code: division.code.to_owned(),
            name_fr: division.french_name().to_owned(),
            name_ar: division.arabic_name().to_owned(),
            relation,
            border_distance_km: None,
            governorate: None,
            source_id: RecordedSource::Outlines.id().to_owned(),
        }
    }
}

/// The units that hold a point, lie on its border, or lie beside it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ContainingAreas {
    /// Whether the point is on a border or within 1 km of one. Then no single unit is the
    /// answer: name each that is listed.
    pub near_border: bool,
    /// The governorates, the one that holds the point first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governorates: Option<Vec<ContainingArea>>,
    /// The delegations, the one that holds the point first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delegations: Option<Vec<ContainingArea>>,
    /// The call that gives the census's record of the delegation. Absent near a border and at
    /// sea, where no single one is the answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_call: Option<ReadyCall>,
    /// What to know before this is used.
    pub notes: Vec<String>,
    /// Who drew the outlines, then who gives the codes and the names.
    pub sources: Vec<SourceRecord>,
}

/// The fields this server works out: no outline carries them.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("near_border", FieldClass::Calculated),
    ("governorates[]", FieldClass::Calculated),
    ("delegations[].relation", FieldClass::Calculated),
    ("delegations[].border_distance_km", FieldClass::Calculated),
    ("delegations[].code", FieldClass::Merged),
    ("delegations[].name_fr", FieldClass::Merged),
    ("delegations[].name_ar", FieldClass::Merged),
    ("delegations[].governorate", FieldClass::Merged),
];

/// The answer of `find_containing_areas`.
///
/// # Errors
///
/// An `invalid_arguments` failure for a point that is not in Tunisia or its waters.
pub(crate) fn find(args: &ContainingArgs) -> Result<ResultEnvelope<ContainingAreas>, ToolFailure> {
    let point = point::in_tunisia(args.latitude, args.longitude)?;
    let outlines = containing::areas()
        .ok_or_else(|| ToolFailure::internal("the recorded outlines could not be read"))?;
    answer(&outlines.containing(point), args.level)
}

/// The record of the one delegation that holds the point.
fn next_call(found: &Containing) -> Result<Option<ReadyCall>, ToolFailure> {
    let [one] = found.delegations.as_slice() else {
        return Ok(None);
    };
    if near_border(found) {
        return Ok(None);
    }
    let record = FindAreasArgs {
        query: Some(one.division.code.to_owned()),
        ..FindAreasArgs::default()
    };
    ReadyCall::of("find_administrative_areas", &record).map(Some)
}

fn answer(
    found: &Containing,
    level: Option<OutlinedLevel>,
) -> Result<ResultEnvelope<ContainingAreas>, ToolFailure> {
    let source = RecordedSource::Outlines;

    let mut delegations: Vec<ContainingArea> = found
        .delegations
        .iter()
        .map(|m| ContainingArea::delegation(m, m.relation.into()))
        .collect();
    let mut governorates: Vec<ContainingArea> = found
        .governorates
        .iter()
        .map(|(division, relation)| ContainingArea::governorate(division, (*relation).into()))
        .collect();

    if let Some(nearest) = &found.nearest {
        delegations.push(ContainingArea::delegation(nearest, AreaRelation::Nearest));
        governorates.extend(
            divisions::division(nearest.division.governorate())
                .map(|g| ContainingArea::governorate(g, AreaRelation::Nearest)),
        );
    }

    let data = ContainingAreas {
        near_border: near_border(found),
        governorates: (level != Some(OutlinedLevel::Delegation)).then_some(governorates),
        delegations: (level != Some(OutlinedLevel::Governorate)).then_some(delegations),
        next_call: next_call(found)?,
        notes: notes(found),
        sources: [source, RecordedSource::Census]
            .into_iter()
            .filter_map(RecordedSource::record)
            .collect(),
    };
    let envelope =
        ResultEnvelope::for_portal(data, source.id(), source.url(), source.retrieved_unix())
            .with_field_classes(FIELD_CLASSES)
            .with_terms(
                SourceTerms::for_portal(source.id())
                    .with_contributing([source.id(), RecordedSource::Census.id()])
                    .derived(),
            );
    Ok(match not_drawn(&found.not_drawn) {
        Some(caveat) => envelope.with_caveat(caveat),
        None => envelope,
    })
}

fn near_border(found: &Containing) -> bool {
    found
        .delegations
        .iter()
        .any(|m| m.relation != Relation::Inside || m.to_border_m <= NEAR_A_BORDER_M)
}

/// What the outlines are, as every answer that uses them says it.
pub(crate) const OUTLINES_ARE: &str = "According to the World Bank's outlines, which are \
     simplified and for illustration. They are not the legal limits.";

/// What to know before the unit of a point is used.
pub(crate) fn notes(found: &Containing) -> Vec<String> {
    let mut notes = vec![OUTLINES_ARE.to_owned()];
    if found.nearest.is_some() {
        notes.push(
            "The point is in no delegation: it is at sea or outside the country. `nearest` is the \
             closest one and does not hold it."
                .to_owned(),
        );
    } else if near_border(found) {
        notes.push(
            "The point is within 1 km of a border of these outlines, so it can be on either side."
                .to_owned(),
        );
    }
    notes.extend(found.differences.iter().map(|d| {
        format!(
            "{} puts this area in {} ({}), and these outlines put it in {} ({}): name both.",
            sentence_case(d.body),
            d.other.french_name(),
            d.other.code,
            d.drawn.french_name(),
            d.drawn.code
        )
    }));
    notes
}

/// `text` with its first letter in upper case, to begin a sentence.
pub(crate) fn sentence_case(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
        .unwrap_or_default()
}

/// The caveat for delegations that exist and that the outlines do not draw.
fn not_drawn(missing: &[&'static Division]) -> Option<Caveat> {
    if missing.is_empty() {
        return None;
    }
    let named: Vec<String> = missing
        .iter()
        .map(|d| format!("{} ({})", d.french_name(), d.code))
        .collect();
    Some(Caveat::PartialCoverage {
        detail: format!(
            "the outlines are older than these delegations and draw them as part of others: {}",
            named.join(", ")
        ),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing)]

    use super::*;

    fn at(latitude: f64, longitude: f64) -> ContainingAreas {
        find(&ContainingArgs {
            latitude,
            longitude,
            level: None,
        })
        .expect("an answer")
        .data
    }

    fn named(areas: Option<&Vec<ContainingArea>>) -> Vec<(&str, AreaRelation)> {
        areas
            .into_iter()
            .flatten()
            .map(|a| (a.code.as_str(), a.relation))
            .collect()
    }

    #[test]
    fn a_city_gets_its_delegation_and_its_governorate() {
        // The Great Mosque of Kairouan.
        let found = at(35.6814, 10.1039);
        assert_eq!(
            named(found.governorates.as_ref()).first(),
            Some(&("41", AreaRelation::Inside))
        );
        let delegations = found.delegations.as_ref().expect("delegations");
        assert_eq!(delegations[0].relation, AreaRelation::Inside);
        assert!(delegations[0].code.starts_with("41"));
        assert_eq!(
            delegations[0].governorate.as_ref().map(|g| g.code.as_str()),
            Some("41")
        );
        assert!(delegations[0].border_distance_km.is_some());
    }

    #[test]
    fn near_a_border_every_side_is_listed_and_the_answer_says_so() {
        let outlines = containing::areas().expect("outlines");
        // A point of the land whose two nearest units are both within a kilometre.
        let (latitude, longitude) = (36.8000, 10.1800);
        let found = at(latitude, longitude);
        let delegations = found.delegations.as_ref().expect("delegations");
        assert!(delegations.len() > 1, "{delegations:?}");
        assert!(found.near_border);
        assert!(found.notes.iter().any(|n| n.contains("either side")));
        assert_eq!(
            delegations
                .iter()
                .filter(|d| d.relation == AreaRelation::Inside)
                .count(),
            1
        );
        assert!(outlines.units().count() > delegations.len());
    }

    #[test]
    fn a_point_at_sea_gets_the_nearest_unit_and_is_not_put_in_it() {
        let found = at(36.0, 12.5);
        assert!(!found.near_border);
        assert_eq!(
            named(found.delegations.as_ref())
                .iter()
                .map(|(_, r)| *r)
                .collect::<Vec<_>>(),
            [AreaRelation::Nearest]
        );
        assert_eq!(named(found.governorates.as_ref()).len(), 1);
        assert!(found.notes.iter().any(|n| n.contains("does not hold it")));
    }

    #[test]
    fn where_a_public_body_draws_otherwise_a_note_names_both_delegations() {
        let found = at(35.7853, 10.6437);
        let note = found.notes.last().expect("a note");
        assert!(note.starts_with("The city of Sousse puts this area in Sousse Sidi Abdelhamid"));
        assert!(note.contains("(3154)") && note.contains("(3166)"), "{note}");
    }

    #[test]
    fn a_level_leaves_the_other_out() {
        let only = |level| {
            find(&ContainingArgs {
                latitude: 35.6814,
                longitude: 10.1039,
                level: Some(level),
            })
            .expect("an answer")
            .data
        };
        let governorates = only(OutlinedLevel::Governorate);
        assert!(governorates.governorates.is_some() && governorates.delegations.is_none());
        let delegations = only(OutlinedLevel::Delegation);
        assert!(delegations.governorates.is_none() && delegations.delegations.is_some());
    }

    #[test]
    fn delegations_newer_than_the_outlines_are_named_in_a_caveat() {
        assert_eq!(not_drawn(&[]), None);
        let newer: Vec<_> = divisions::newer_delegations("51").collect();
        let Some(Caveat::PartialCoverage { detail }) = not_drawn(&newer) else {
            unreachable!("there are newer delegations in this governorate")
        };
        assert!(detail.contains("(5162)"), "{detail}");
    }

    #[test]
    fn every_answer_says_whose_outlines_these_are() {
        for (latitude, longitude) in [(35.6814, 10.1039), (36.8, 10.18), (36.0, 12.5)] {
            let found = at(latitude, longitude);
            assert!(found.notes[0].contains("World Bank's outlines"));
            let sources: Vec<&str> = found.sources.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(sources, ["worldbank-boundaries", "ins"]);
        }
    }
}
