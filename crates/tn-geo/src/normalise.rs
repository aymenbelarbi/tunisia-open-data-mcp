//! Values of several publishers in one unit, one way to write a time, and a reason where there is
//! no value (#771).
//!
//! Nothing here fills a gap. A conversion is a multiplication that is written down, and the
//! publisher's own number stands beside the converted one in the answer (ADR-0036). Coordinates
//! are converted in [`crate::projection`], on the way to the cell and never on the way back: an
//! answer gives the point that was asked, in degrees on WGS 84.

use crate::period::{Period, Span};

/// What a number in the first unit is multiplied by to be in the second.
///
/// Only what a source of the tables needs. A test of the tables fails when a grid that serves an
/// indicator has a unit that is neither the indicator's nor in this list.
const CONVERSIONS: &[(&str, &str, f64)] = &[
    // The yearly water map counts from 0 to 1, and the other one in percent.
    ("1", "%", 100.0),
];

/// `value` in the unit `to`. `None` where no conversion is known.
#[must_use]
pub fn convert(value: f64, from: &str, to: &str) -> Option<f64> {
    if from == to {
        return Some(value);
    }
    CONVERSIONS
        .iter()
        .find(|(known, into, _)| *known == from && *into == to)
        .map(|(_, _, times)| value * times)
}

/// The first and the last day of a time, as ISO 8601 writes them: `2026-11-01` and `2026-11-30`.
#[must_use]
pub fn days(time: Span) -> (String, String) {
    let month = |period: Period, otherwise: u8| period.month().unwrap_or(otherwise);
    let (first, last) = (time.first(), time.last());
    (
        format!("{}-{:02}-01", first.year(), month(first, 1)),
        format!(
            "{}-{:02}-{:02}",
            last.year(),
            month(last, 12),
            last.last_day()
        ),
    )
}

/// Why there is no value. It is said, and never written as 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoValue {
    /// The publisher left the cell empty: clouds, water or a border.
    Empty,
    /// The publisher left the cell empty, and the point is in no delegation: at sea or abroad.
    AtSea,
    /// The point is outside the grid.
    Outside,
    /// The publisher has no file for that place, month or year.
    NoFile,
    /// The publisher did not answer.
    NotRead,
}

impl NoValue {
    /// As it is written in an answer.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Empty => "no_data",
            Self::AtSea => "at_sea",
            Self::Outside => "outside",
            Self::NoFile => "no_file",
            Self::NotRead => "not_read",
        }
    }

    /// As a sentence.
    #[must_use]
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::Empty => "The publisher gives no value for this cell.",
            Self::AtSea => {
                "The publisher gives no value for this cell, and the point is in no delegation: it \
                 is at sea or abroad."
            }
            Self::Outside => "The point is outside what the publisher maps.",
            Self::NoFile => "The publisher has no file for this time.",
            Self::NotRead => "The publisher did not answer. Ask again later.",
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn a_number_is_converted_by_a_rule_that_is_written_down_or_not_at_all() {
        assert_eq!(convert(0.25, "1", "%"), Some(25.0));
        assert_eq!(convert(-7.5, "m", "m"), Some(-7.5));
        assert_eq!(convert(0.25, "1", "mm"), None);
        assert_eq!(convert(25.0, "%", "1"), None);
    }

    #[test]
    fn a_time_is_written_with_its_first_and_last_day() {
        let of = |text: &str| days(Span::read(text).expect("a span"));
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(of("2026-11"), pair("2026-11-01", "2026-11-30"));
        assert_eq!(of("2024-02"), pair("2024-02-01", "2024-02-29"));
        assert_eq!(of("2001..2017"), pair("2001-01-01", "2017-12-31"));
        assert_eq!(of("2024-11..2025"), pair("2024-11-01", "2025-12-31"));
    }

    #[test]
    fn every_reason_has_its_own_word() {
        let all = [
            NoValue::Empty,
            NoValue::AtSea,
            NoValue::Outside,
            NoValue::NoFile,
            NoValue::NotRead,
        ];
        let words: std::collections::BTreeSet<&str> = all.iter().map(|why| why.word()).collect();
        assert_eq!(words.len(), all.len());
        assert!(all.iter().all(|why| why.sentence().ends_with('.')));
    }
}
