//! How much weight a value can bear: one of three words, and the rule that gave it (#771).
//!
//! No percentage. A number would say that somebody had measured how often such a value is right,
//! and nobody has. The rule is in the answer, so a reader who weighs the facts otherwise can.

use crate::catalog::{Authority, Evidence};
use crate::indicator::Kind;

/// Below this share of the place, a value says too little of it.
const ENOUGH_OF_THE_PLACE: f64 = 0.8;

/// The word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Word {
    /// Say it with its reason, or not at all.
    Low,
    /// Say it with its source.
    Medium,
    /// It can be relied on for what it is.
    High,
}

/// What came of the second source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// None was wanted.
    NotWanted,
    /// One was wanted, and none that was made from something else has a value.
    Missing,
    /// It agrees.
    Agrees,
    /// It differs.
    Differs,
    /// It cannot be compared.
    NotComparable,
}

/// What decides the word of one value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facts {
    /// Whether there is a value.
    pub has_value: bool,
    /// Whether the source stands in for a better one that could not be read.
    pub is_substitute: bool,
    /// What came of the second source.
    pub checked: Checked,
    /// How much of the place the source covers, from 0 to 1.
    pub coverage: f64,
    /// Whether its newest value is older than three of its own steps.
    pub is_old: bool,
    /// What kind of fact it is.
    pub kind: Kind,
    /// Who answers for it.
    pub authority: Authority,
    /// How it was obtained.
    pub evidence: Evidence,
    /// Whether outlines that are not the legal limits say which unit it belongs to.
    pub placed_by_outlines: bool,
    /// Whether it is one cell that was read inside a unit that was asked about.
    pub one_cell_of_a_unit: bool,
}

/// The rule that gave the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// Low: there is no value.
    NoValue,
    /// Low: the source planned first could not be read.
    Substitute,
    /// Low: an independent source says something else.
    CheckDiffers,
    /// Low: less than four fifths of the place is covered.
    PartOfThePlace,
    /// Low: the newest value is old.
    Old,
    /// Low: a model that nothing independent supports.
    UncheckedModel,
    /// Medium: an estimate between measurements.
    Interpolated,
    /// Medium: a model that an independent source agrees with.
    CheckedModel,
    /// Medium: the second source cannot be compared.
    CheckNotComparable,
    /// Medium: a second source was wanted, and none that is independent has a value.
    Unchecked,
    /// Medium: made from other data.
    Derived,
    /// Medium: it would be high, and outlines that are not the legal limits tie it to the place.
    PlacedByOutlines,
    /// Medium: it would be high for its cell, and the question is about a whole unit.
    OneCellOfAUnit,
    /// High: what a Tunisian body decided or registered, from its own table.
    NationalRecord,
    /// High: a measurement or an observation that an independent source agrees with.
    Checked,
    /// High: a measurement or an observation, for a purpose that needs no second one.
    Measured,
}

impl Rule {
    /// Every rule.
    pub const ALL: [Self; 16] = [
        Self::NoValue,
        Self::Substitute,
        Self::CheckDiffers,
        Self::PartOfThePlace,
        Self::Old,
        Self::UncheckedModel,
        Self::Interpolated,
        Self::CheckedModel,
        Self::CheckNotComparable,
        Self::Unchecked,
        Self::Derived,
        Self::PlacedByOutlines,
        Self::OneCellOfAUnit,
        Self::NationalRecord,
        Self::Checked,
        Self::Measured,
    ];

    /// The word it gives.
    #[must_use]
    pub const fn word(self) -> Word {
        match self {
            Self::NoValue
            | Self::Substitute
            | Self::CheckDiffers
            | Self::PartOfThePlace
            | Self::Old
            | Self::UncheckedModel => Word::Low,
            Self::Interpolated
            | Self::CheckedModel
            | Self::CheckNotComparable
            | Self::Unchecked
            | Self::Derived
            | Self::PlacedByOutlines
            | Self::OneCellOfAUnit => Word::Medium,
            Self::NationalRecord | Self::Checked | Self::Measured => Word::High,
        }
    }

    /// Why, as a part of a sentence.
    #[must_use]
    pub const fn because(self) -> &'static str {
        match self {
            Self::NoValue => "there is no value",
            Self::Substitute => "the source that comes first could not be read",
            Self::CheckDiffers => "an independent source gives a different value",
            Self::PartOfThePlace => "the source covers less than four fifths of the place",
            Self::Old => "the newest value is more than three steps old",
            Self::UncheckedModel => "it is a model, and no independent source supports it",
            Self::Interpolated => "it is an estimate between measurements",
            Self::CheckedModel => "it is a model, and an independent source agrees",
            Self::CheckNotComparable => "the second source cannot be compared with it",
            Self::Unchecked => {
                "a second source was wanted, and none made from other data has a value"
            }
            Self::Derived => "it was made from other data",
            Self::PlacedByOutlines => {
                "the outlines that tie it to the place are not the legal limits"
            }
            Self::OneCellOfAUnit => {
                "it is the value of one cell, and the question is about a whole unit"
            }
            Self::NationalRecord => "it is the record of a Tunisian public body",
            Self::Checked => "an independent source agrees",
            Self::Measured => "it was measured or observed, and no second source is needed",
        }
    }
}

/// The rule for one value. The first that applies, from the most serious.
#[must_use]
pub fn rule(facts: &Facts) -> Rule {
    let of_the_source = of_the_source(facts);
    match of_the_source.word() {
        Word::High if facts.placed_by_outlines => Rule::PlacedByOutlines,
        Word::High if facts.one_cell_of_a_unit => Rule::OneCellOfAUnit,
        _ => of_the_source,
    }
}

fn of_the_source(facts: &Facts) -> Rule {
    if !facts.has_value {
        return Rule::NoValue;
    }
    if facts.is_substitute {
        return Rule::Substitute;
    }
    if facts.checked == Checked::Differs {
        return Rule::CheckDiffers;
    }
    if facts.coverage < ENOUGH_OF_THE_PLACE {
        return Rule::PartOfThePlace;
    }
    if facts.is_old {
        return Rule::Old;
    }
    let is_own_record = facts.kind == Kind::Identity
        && facts.authority == Authority::National
        && facts.evidence == Evidence::AdministrativeRecord;
    if is_own_record {
        return Rule::NationalRecord;
    }
    match (facts.evidence, facts.checked) {
        (Evidence::Model, Checked::Agrees) => Rule::CheckedModel,
        (Evidence::Model, _) => Rule::UncheckedModel,
        (Evidence::Interpolated, _) => Rule::Interpolated,
        (_, Checked::NotComparable) => Rule::CheckNotComparable,
        (_, Checked::Missing) => Rule::Unchecked,
        (Evidence::DirectMeasurement | Evidence::SatelliteObservation, Checked::Agrees) => {
            Rule::Checked
        }
        (Evidence::DirectMeasurement | Evidence::SatelliteObservation, _) => Rule::Measured,
        (Evidence::AdministrativeRecord | Evidence::DerivedProduct, _) => Rule::Derived,
    }
}

/// The word of an answer: the lowest among the values its summary uses. `Low` when it uses none.
#[must_use]
pub fn overall(rules: impl IntoIterator<Item = Rule>) -> Word {
    rules.into_iter().map(Rule::word).min().unwrap_or(Word::Low)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// A value that a satellite saw, for a purpose that needs no second source.
    const SEEN: Facts = Facts {
        has_value: true,
        is_substitute: false,
        checked: Checked::NotWanted,
        coverage: 1.0,
        is_old: false,
        kind: Kind::Physical,
        authority: Authority::External,
        evidence: Evidence::SatelliteObservation,
        placed_by_outlines: false,
        one_cell_of_a_unit: false,
    };

    #[test]
    fn each_rule_has_a_case_and_each_case_one_rule() {
        let record = Facts {
            kind: Kind::Identity,
            authority: Authority::National,
            evidence: Evidence::AdministrativeRecord,
            ..SEEN
        };
        let of = |evidence, checked| Facts {
            evidence,
            checked,
            ..SEEN
        };
        use Checked::{Agrees, Differs, Missing, NotComparable, NotWanted};
        use Evidence::{DerivedProduct, DirectMeasurement, Interpolated, Model};
        let satellite = Evidence::SatelliteObservation;
        let cases = [
            (
                Facts {
                    has_value: false,
                    ..record
                },
                Rule::NoValue,
            ),
            (
                Facts {
                    is_substitute: true,
                    ..record
                },
                Rule::Substitute,
            ),
            (
                Facts {
                    checked: Differs,
                    ..record
                },
                Rule::CheckDiffers,
            ),
            (of(satellite, Differs), Rule::CheckDiffers),
            (
                Facts {
                    coverage: 0.79,
                    ..record
                },
                Rule::PartOfThePlace,
            ),
            (
                Facts {
                    is_old: true,
                    ..SEEN
                },
                Rule::Old,
            ),
            (of(Model, NotWanted), Rule::UncheckedModel),
            (of(Model, Missing), Rule::UncheckedModel),
            (of(Model, NotComparable), Rule::UncheckedModel),
            (of(Model, Agrees), Rule::CheckedModel),
            (of(Interpolated, Agrees), Rule::Interpolated),
            (of(satellite, NotComparable), Rule::CheckNotComparable),
            (of(satellite, Missing), Rule::Unchecked),
            (of(DerivedProduct, Missing), Rule::Unchecked),
            (of(DerivedProduct, NotWanted), Rule::Derived),
            (record, Rule::NationalRecord),
            (
                Facts {
                    checked: Missing,
                    ..record
                },
                Rule::NationalRecord,
            ),
            (
                Facts {
                    coverage: 0.8,
                    ..record
                },
                Rule::NationalRecord,
            ),
            (
                Facts {
                    placed_by_outlines: true,
                    ..record
                },
                Rule::PlacedByOutlines,
            ),
            // What is not high without the outlines keeps its own reason.
            (
                Facts {
                    placed_by_outlines: true,
                    ..of(DerivedProduct, NotWanted)
                },
                Rule::Derived,
            ),
            (
                Facts {
                    one_cell_of_a_unit: true,
                    ..of(satellite, Agrees)
                },
                Rule::OneCellOfAUnit,
            ),
            (of(satellite, Agrees), Rule::Checked),
            (of(DirectMeasurement, NotWanted), Rule::Measured),
            // A foreign register is not the record of the body that decides.
            (
                Facts {
                    authority: Authority::External,
                    ..record
                },
                Rule::Derived,
            ),
            // And a Tunisian table of a measured thing is not a decision.
            (
                Facts {
                    kind: Kind::Physical,
                    ..record
                },
                Rule::Derived,
            ),
        ];
        for (facts, expected) in &cases {
            assert_eq!(rule(facts), *expected, "{facts:?}");
        }
        let seen: BTreeSet<Rule> = cases.iter().map(|(_, rule)| *rule).collect();
        assert_eq!(seen, BTreeSet::from(Rule::ALL));
    }

    #[test]
    fn an_answer_is_as_sure_as_the_least_sure_value_it_uses() {
        assert!(Word::Low < Word::Medium && Word::Medium < Word::High);
        assert_eq!(overall([Rule::Checked, Rule::Derived]), Word::Medium);
        assert_eq!(overall([Rule::Checked, Rule::Substitute]), Word::Low);
        assert_eq!(overall([Rule::NationalRecord]), Word::High);
        assert_eq!(overall([]), Word::Low);
    }

    #[test]
    fn every_rule_says_why_in_its_own_words() {
        let words: BTreeSet<&str> = Rule::ALL.iter().map(|rule| rule.because()).collect();
        assert_eq!(words.len(), Rule::ALL.len());
    }
}
