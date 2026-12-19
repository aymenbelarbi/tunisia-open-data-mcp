//! Dates and timestamps read as values, so they are compared as dates and not as text.
//!
//! Climate readings used to be filtered by comparing the portal's text against the caller's
//! bound with a constructed end (` 23:59:59`), which is exact only for one shape of text:
//! `YYYY-MM-DD HH:MM:SS`. A `T` separator sorts after the space and would have cut off the
//! last day (#314). Here a date is read once, its shape is checked, and the comparison is
//! between values.
//!
//! # Time basis
//!
//! A timestamp is a **wall-clock reading as published**: no time zone is assumed, applied or
//! converted. A trailing `Z` is accepted and read as the same wall-clock, because that is the
//! shape a model writes by default; an explicit offset (`+01:00`) is a shape this reader does
//! not accept, since honouring it would mean converting. Fractional seconds are accepted and
//! dropped.
//!
//! # Shapes
//!
//! `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, then optionally a space or `T` and `HH:MM` or `HH:MM:SS`.
//! Months, days (by month and leap year), hours, minutes and seconds are range-checked.

use std::fmt;

/// A wall-clock instant. Fields are in order of significance, so the derived ordering is
/// chronological.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    /// Calendar year, `0000..=9999`.
    pub year: u16,
    /// Month, `1..=12`.
    pub month: u8,
    /// Day of the month.
    pub day: u8,
    /// Hour, `0..=23`.
    pub hour: u8,
    /// Minute, `0..=59`.
    pub minute: u8,
    /// Second, `0..=59`.
    pub second: u8,
}

/// How much of a date the text gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precision {
    /// `YYYY`.
    Year,
    /// `YYYY-MM`.
    Month,
    /// `YYYY-MM-DD`.
    Day,
    /// A time of day was given.
    Time,
}

/// A date read from text, with the precision it was written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadDate {
    /// The instant, with unwritten parts at their first value (`2019` is 2019-01-01 00:00:00).
    pub start: Timestamp,
    /// How much was written.
    pub precision: Precision,
}

/// Why text was not read as a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateReject {
    /// Nothing but whitespace.
    Empty,
    /// Not one of the accepted shapes (`2019/01/01`, `01-01-2019`, an offset).
    Shape,
    /// The shape is right but a part is out of range (`2019-02-30`, `25:00:00`).
    OutOfRange,
}

impl DateReject {
    /// A stable name for the reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Shape => "shape",
            Self::OutOfRange => "out_of_range",
        }
    }
}

impl fmt::Display for DateReject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ReadDate {
    /// The last instant the written date covers: a year ends on 31 December at 23:59:59, a
    /// month on its last day, a day at 23:59:59. A date with a time of day is that second.
    #[must_use]
    pub fn end(self) -> Timestamp {
        let s = self.start;
        match self.precision {
            Precision::Year => Timestamp {
                month: 12,
                day: 31,
                hour: 23,
                minute: 59,
                second: 59,
                ..s
            },
            Precision::Month => Timestamp {
                day: days_in_month(s.year, s.month),
                hour: 23,
                minute: 59,
                second: 59,
                ..s
            },
            Precision::Day => Timestamp {
                hour: 23,
                minute: 59,
                second: 59,
                ..s
            },
            Precision::Time => s,
        }
    }
}

/// Days in a month of the proleptic Gregorian calendar.
#[must_use]
pub fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
    }
}

/// `digits` ASCII digits at the front of `text`, as a number, and the rest.
fn take(text: &str, digits: usize) -> Option<(u32, &str)> {
    let head = text.get(..digits)?;
    if !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((head.parse().ok()?, &text[digits..]))
}

/// Read text as a date or timestamp.
///
/// # Errors
///
/// [`DateReject`] naming why the text is not one.
pub fn read_date(text: &str) -> Result<ReadDate, DateReject> {
    let text = text.trim();
    if text.is_empty() {
        return Err(DateReject::Empty);
    }
    let text = text.strip_suffix('Z').unwrap_or(text);
    let (year, rest) = take(text, 4).ok_or(DateReject::Shape)?;
    let mut precision = Precision::Year;
    let (mut month, mut day) = (1_u32, 1_u32);
    let (mut hour, mut minute, mut second) = (0_u32, 0_u32, 0_u32);
    let mut rest = rest;
    if let Some(after) = rest.strip_prefix('-') {
        let (m, after) = take(after, 2).ok_or(DateReject::Shape)?;
        month = m;
        precision = Precision::Month;
        rest = after;
        if let Some(after) = rest.strip_prefix('-') {
            let (d, after) = take(after, 2).ok_or(DateReject::Shape)?;
            day = d;
            precision = Precision::Day;
            rest = after;
            if let Some(after) = rest.strip_prefix([' ', 'T']) {
                let (h, after) = take(after, 2).ok_or(DateReject::Shape)?;
                let after = after.strip_prefix(':').ok_or(DateReject::Shape)?;
                let (mi, after) = take(after, 2).ok_or(DateReject::Shape)?;
                hour = h;
                minute = mi;
                precision = Precision::Time;
                rest = after;
                if let Some(after) = rest.strip_prefix(':') {
                    let (s, after) = take(after, 2).ok_or(DateReject::Shape)?;
                    second = s;
                    rest = after;
                    if let Some(fraction) = rest.strip_prefix('.') {
                        if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                            return Err(DateReject::Shape);
                        }
                        rest = "";
                    }
                }
            }
        }
    }
    if !rest.is_empty() {
        return Err(DateReject::Shape);
    }
    let year = u16::try_from(year).map_err(|_| DateReject::OutOfRange)?;
    if !(1..=12).contains(&month) {
        return Err(DateReject::OutOfRange);
    }
    let month = month as u8;
    if day < 1
        || day > u32::from(days_in_month(year, month))
        || hour > 23
        || minute > 59
        || second > 59
    {
        return Err(DateReject::OutOfRange);
    }
    Ok(ReadDate {
        start: Timestamp {
            year,
            month,
            day: day as u8,
            hour: hour as u8,
            minute: minute as u8,
            second: second as u8,
        },
        precision,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn at(y: u16, mo: u8, d: u8, h: u8, mi: u8, s: u8) -> Timestamp {
        Timestamp {
            year: y,
            month: mo,
            day: d,
            hour: h,
            minute: mi,
            second: s,
        }
    }

    #[test]
    fn each_accepted_shape_reads_to_one_instant() {
        let cases: &[(&str, Timestamp, Precision)] = &[
            ("2019", at(2019, 1, 1, 0, 0, 0), Precision::Year),
            ("2019-06", at(2019, 6, 1, 0, 0, 0), Precision::Month),
            ("2019-06-30", at(2019, 6, 30, 0, 0, 0), Precision::Day),
            (
                "2019-06-30 08:15:01",
                at(2019, 6, 30, 8, 15, 1),
                Precision::Time,
            ),
            (
                "2019-06-30T08:15:01",
                at(2019, 6, 30, 8, 15, 1),
                Precision::Time,
            ),
            (
                "2019-06-30T08:15:01Z",
                at(2019, 6, 30, 8, 15, 1),
                Precision::Time,
            ),
            (
                "2019-06-30T08:15:01.250",
                at(2019, 6, 30, 8, 15, 1),
                Precision::Time,
            ),
            (
                "2019-06-30 08:15",
                at(2019, 6, 30, 8, 15, 0),
                Precision::Time,
            ),
            ("  2019-06-30  ", at(2019, 6, 30, 0, 0, 0), Precision::Day),
        ];
        for (text, start, precision) in cases {
            let read = read_date(text).expect(text);
            assert_eq!((read.start, read.precision), (*start, *precision), "{text}");
        }
    }

    #[test]
    fn a_wrong_shape_or_range_has_a_named_reason() {
        let cases: &[(&str, DateReject)] = &[
            ("", DateReject::Empty),
            ("2019/01/01", DateReject::Shape),
            ("01-01-2019", DateReject::Shape),
            ("2019-1-1", DateReject::Shape),
            ("2019-06-30T08:15:01+01:00", DateReject::Shape),
            ("2019-06-30 8:15:01", DateReject::Shape),
            ("yesterday", DateReject::Shape),
            ("2019-13", DateReject::OutOfRange),
            ("2019-02-29", DateReject::OutOfRange),
            ("2019-06-31", DateReject::OutOfRange),
            ("2019-06-30 24:00:00", DateReject::OutOfRange),
            ("2019-06-30 08:60:00", DateReject::OutOfRange),
        ];
        for (text, reason) in cases {
            assert_eq!(read_date(text).unwrap_err(), *reason, "{text}");
        }
        assert!(read_date("2020-02-29").is_ok());
    }

    #[test]
    fn the_end_of_a_period_is_its_last_second() {
        let end = |text: &str| read_date(text).unwrap().end();
        assert_eq!(end("2019"), at(2019, 12, 31, 23, 59, 59));
        assert_eq!(end("2019-02"), at(2019, 2, 28, 23, 59, 59));
        assert_eq!(end("2020-02"), at(2020, 2, 29, 23, 59, 59));
        assert_eq!(end("2019-06-30"), at(2019, 6, 30, 23, 59, 59));
        assert_eq!(end("2019-06-30 08:00:00"), at(2019, 6, 30, 8, 0, 0));
    }

    #[test]
    fn instants_order_chronologically_whatever_the_separator() {
        let a = read_date("2019-06-30T23:00:00").unwrap().start;
        let b = read_date("2019-06-30 23:59:59").unwrap().start;
        let c = read_date("2019-07-01").unwrap().start;
        assert!(a < b && b < c);
        // As text, `T` sorts after the space and reverses the first pair's relation to a bound.
        assert!("2019-06-30T23:00:00" > "2019-06-30 23:59:59");
    }
}
