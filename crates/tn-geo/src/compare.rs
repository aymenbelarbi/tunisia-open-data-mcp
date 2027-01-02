//! Whether two values can be compared, and whether they agree (#771, ADR-0036).
//!
//! Two publishers can map the same thing and mean different ones: another year, another class,
//! a cell a hundred times as large. Five tests come first, and the first that fails is named.
//! What passes them is compared with one subtraction. Neither value is changed, and the result
//! never decides which of the two comes first.

use crate::catalog::Evidence;
use crate::indicator::{Indicator, SamePeriod};
use crate::period::Span;

/// How many times as wide one cell can be as the other.
const WIDEST: u32 = 10;

/// One side of a comparison.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side<'a> {
    /// The indicator it is a value of.
    pub indicator: &'a str,
    /// The number, in `unit`. `None` for a class and where there is no value.
    pub value: Option<f64>,
    /// Its unit. `None` for a class.
    pub unit: Option<&'a str>,
    /// The time it is about.
    pub time: Option<Span>,
    /// The side of the cell it stands for. `None` for a place, a unit or a list of places.
    pub cell_metres: Option<u32>,
    /// How far from the truth the publisher says it can be.
    pub uncertainty: Option<f64>,
    /// How it was obtained.
    pub evidence: Evidence,
    /// For a height: what it is counted from.
    pub counted_from: Option<&'a str>,
}

/// What two values have to pass to be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Test {
    /// They are of one indicator.
    Indicator,
    /// Both are numbers in one unit. Two lists of classes are two units.
    Unit,
    /// They are about one time, by the rule of the indicator.
    Time,
    /// They stand for places of similar size: two cells, one at most ten times as wide. Two
    /// lists do not pass, because no two publishers of this program give a place one code.
    Size,
    /// A publisher or this project states how far apart two of them can be.
    Tolerance,
}

impl Test {
    /// Why the two cannot be compared when this test fails, as a sentence.
    #[must_use]
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::Indicator => "They are not values of the same thing.",
            Self::Unit => {
                "They are not two numbers in one unit: a class, or no value at all, cannot be \
                 subtracted."
            }
            Self::Time => "They are about different times.",
            Self::Size => {
                "They stand for places of different size, or for two lists without a common code."
            }
            Self::Tolerance => {
                "Nobody states how far apart two such values can be and still agree."
            }
        }
    }

    /// As it is written in an answer.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Indicator => "indicator",
            Self::Unit => "unit",
            Self::Time => "time",
            Self::Size => "size",
            Self::Tolerance => "tolerance",
        }
    }
}

/// What can explain a difference. A closed list: each is a fact about the two sources, and none
/// says which of them is right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// They are about different dates.
    Date,
    /// Their cells differ in size.
    CellSize,
    /// One is a model and the other is not.
    Model,
    /// Their heights are counted from different surfaces.
    CountedFrom,
    /// None of these is the case, so the two publishers may mean different things by it.
    Definition,
}

impl Reason {
    /// As a part of a sentence.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Date => "they are of different dates",
            Self::CellSize => "their cells differ in size",
            Self::Model => "one is a model and the other is not",
            Self::CountedFrom => "their heights are counted from different surfaces",
            Self::Definition => "the two publishers may define it differently",
        }
    }
}

/// The result.
#[derive(Debug, Clone, PartialEq)]
pub enum Compared {
    /// The difference is at most the tolerance.
    Agree {
        /// The second minus the first, without its sign.
        difference: f64,
        /// How far apart they can be.
        tolerance: f64,
    },
    /// It is more.
    Differ {
        /// The second minus the first, without its sign.
        difference: f64,
        /// How far apart they can be.
        tolerance: f64,
        /// What can explain it.
        reasons: Vec<Reason>,
    },
    /// A test failed.
    NotComparable(Test),
}

/// Compare `a` with `b` by the rules of `indicator`.
#[must_use]
pub fn compare(indicator: &Indicator, a: &Side<'_>, b: &Side<'_>) -> Compared {
    if a.indicator != b.indicator || a.indicator != indicator.id {
        return Compared::NotComparable(Test::Indicator);
    }
    let (Some(one), Some(other)) = (a.value, b.value) else {
        return Compared::NotComparable(Test::Unit);
    };
    if a.unit.is_none() || a.unit != b.unit {
        return Compared::NotComparable(Test::Unit);
    }
    if !same_time(indicator.same_period, a.time, b.time) {
        return Compared::NotComparable(Test::Time);
    }
    let (Some(cell), Some(other_cell)) = (a.cell_metres, b.cell_metres) else {
        return Compared::NotComparable(Test::Size);
    };
    if cell.max(other_cell) > cell.min(other_cell).saturating_mul(WIDEST) {
        return Compared::NotComparable(Test::Size);
    }
    // The larger of what the publishers state and what this project measured.
    let stated = [
        a.uncertainty,
        b.uncertainty,
        indicator.tolerance.as_ref().map(|own| own.value),
    ];
    let Some(tolerance) = stated.into_iter().flatten().reduce(f64::max) else {
        return Compared::NotComparable(Test::Tolerance);
    };
    let difference = (other - one).abs();
    if difference <= tolerance {
        return Compared::Agree {
            difference,
            tolerance,
        };
    }
    let known = [
        (a.time != b.time, Reason::Date),
        (cell != other_cell, Reason::CellSize),
        (
            (a.evidence == Evidence::Model) != (b.evidence == Evidence::Model),
            Reason::Model,
        ),
        (a.counted_from != b.counted_from, Reason::CountedFrom),
    ];
    let mut reasons: Vec<Reason> = known
        .into_iter()
        .filter_map(|(is_so, reason)| is_so.then_some(reason))
        .collect();
    if reasons.is_empty() {
        reasons.push(Reason::Definition);
    }
    Compared::Differ {
        difference,
        tolerance,
        reasons,
    }
}

fn same_time(rule: SamePeriod, a: Option<Span>, b: Option<Span>) -> bool {
    match (rule, a, b) {
        (SamePeriod::Any, _, _) => true,
        // A sum over a year and a sum over one of its months are two different things.
        (SamePeriod::Month, Some(a), Some(b)) => a == b,
        (SamePeriod::Year, Some(a), Some(b)) => {
            a.first().year() <= b.last().year() && b.first().year() <= a.last().year()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use crate::indicator::indicator;

    fn known(id: &str) -> &'static Indicator {
        indicator(id).expect("an indicator")
    }

    fn time(text: &str) -> Option<Span> {
        Some(Span::read(text).expect("a span"))
    }

    /// The height at a point by the radar of 2011 to 2015.
    fn height() -> Side<'static> {
        Side {
            indicator: "elevation",
            value: Some(120.0),
            unit: Some("m"),
            time: time("2011..2015"),
            cell_metres: Some(30),
            uncertainty: Some(4.0),
            evidence: Evidence::SatelliteObservation,
            counted_from: Some("EGM2008"),
        }
    }

    fn rain(month: &str) -> Side<'static> {
        Side {
            indicator: "rainfall",
            value: Some(20.0),
            unit: Some("mm"),
            time: time(month),
            cell_metres: Some(5_000),
            uncertainty: Some(5.0),
            evidence: Evidence::Interpolated,
            counted_from: None,
        }
    }

    /// The one number that a comparison gives is the difference of the two it was given, and the
    /// tolerance is one of those that were stated.
    #[test]
    fn nothing_is_given_that_is_not_an_input_or_a_difference() {
        let elevation = known("elevation");
        let own = elevation.tolerance.as_ref().expect("a tolerance").value;
        for n in 0_u32..2_000 {
            let n = f64::from(n);
            let (one, other) = (n * 0.7 - 300.0, n * 0.69 - 290.0);
            let uncertainty = (n % 3.0 > 0.0).then_some(n % 40.0);
            let a = Side {
                value: Some(one),
                uncertainty,
                ..height()
            };
            let b = Side {
                value: Some(other),
                ..height()
            };
            let (Compared::Agree {
                difference,
                tolerance,
            }
            | Compared::Differ {
                difference,
                tolerance,
                ..
            }) = compare(elevation, &a, &b)
            else {
                unreachable!("two heights are compared");
            };
            assert!((difference - (one - other).abs()).abs() < 1e-12, "{n}");
            let stated = [a.uncertainty, b.uncertainty, Some(own)];
            assert!(stated.contains(&Some(tolerance)), "{n}: {tolerance}");
        }
    }

    #[test]
    fn two_heights_within_ten_metres_agree() {
        let other = Side {
            value: Some(111.5),
            time: time("2000"),
            uncertainty: None,
            counted_from: Some("EGM96"),
            ..height()
        };
        // The tolerance of the indicator is larger than what the publisher states.
        assert_eq!(
            compare(known("elevation"), &height(), &other),
            Compared::Agree {
                difference: 8.5,
                tolerance: 10.0
            }
        );
        // And a publisher who states more is taken at their word.
        let unsure = Side {
            value: Some(135.0),
            uncertainty: Some(20.0),
            ..height()
        };
        assert_eq!(
            compare(known("elevation"), &height(), &unsure),
            Compared::Agree {
                difference: 15.0,
                tolerance: 20.0
            }
        );
    }

    #[test]
    fn two_values_that_differ_are_given_the_facts_that_can_explain_it() {
        let reasons = |other: Side<'_>| match compare(known("elevation"), &height(), &other) {
            Compared::Differ {
                difference,
                tolerance,
                reasons,
            } => {
                assert!(difference > tolerance);
                reasons
            }
            result => unreachable!("{result:?}"),
        };
        let far = Side {
            value: Some(150.0),
            ..height()
        };
        assert_eq!(reasons(far), [Reason::Definition]);
        assert_eq!(
            reasons(Side {
                time: time("2000"),
                cell_metres: Some(90),
                evidence: Evidence::Model,
                counted_from: Some("EGM96"),
                ..far
            }),
            [
                Reason::Date,
                Reason::CellSize,
                Reason::Model,
                Reason::CountedFrom
            ]
        );
    }

    #[test]
    fn the_first_test_that_fails_is_named() {
        let november = rain("2026-11");
        let cases = [
            (
                Side {
                    indicator: "evapotranspiration",
                    ..november
                },
                Test::Indicator,
            ),
            (
                Side {
                    unit: Some("%"),
                    ..november
                },
                Test::Unit,
            ),
            // A class, and a cell without a value.
            (
                Side {
                    value: None,
                    unit: None,
                    ..november
                },
                Test::Unit,
            ),
            (
                Side {
                    value: None,
                    ..november
                },
                Test::Unit,
            ),
            (rain("2026-10"), Test::Time),
            (
                Side {
                    time: None,
                    ..november
                },
                Test::Time,
            ),
            (
                Side {
                    cell_metres: Some(100),
                    ..november
                },
                Test::Size,
            ),
            (
                Side {
                    cell_metres: None,
                    ..november
                },
                Test::Size,
            ),
        ];
        for (other, test) in cases {
            for (a, b) in [(&november, &other), (&other, &november)] {
                assert_eq!(
                    compare(known("rainfall"), a, b),
                    Compared::NotComparable(test),
                    "{a:?} {b:?}"
                );
            }
        }
        let unsure = Side {
            uncertainty: None,
            ..november
        };
        assert_eq!(
            compare(known("rainfall"), &unsure, &unsure),
            Compared::NotComparable(Test::Tolerance)
        );
    }

    #[test]
    fn a_year_meets_its_months_and_a_month_meets_only_itself() {
        use SamePeriod::{Any, Month, Year};
        let holds = |rule, a: &str, b: &str| same_time(rule, time(a), time(b));
        assert!(holds(Year, "2024-03", "2024-11"));
        assert!(holds(Year, "1984..2024", "2024"));
        assert!(!holds(Year, "1984..2024", "2025"));
        assert!(holds(Month, "2024-11", "2024-11"));
        // The rain of a year is not the rain of one of its months.
        assert!(!holds(Month, "2024", "2024-11"));
        assert!(!holds(Month, "2024-03", "2024-11"));
        assert!(holds(Any, "1990", "2024-11"));
        assert!(same_time(Any, None, None) && !same_time(Year, None, None));
    }

    /// Ten times as wide is the most.
    #[test]
    fn cells_of_similar_size_are_compared() {
        let wide = |cell_metres| Side {
            cell_metres: Some(cell_metres),
            ..height()
        };
        let result = |cell| compare(known("elevation"), &height(), &wide(cell));
        assert!(matches!(result(300), Compared::Agree { .. }));
        assert_eq!(result(301), Compared::NotComparable(Test::Size));
        assert_eq!(result(2), Compared::NotComparable(Test::Size));
    }
}
