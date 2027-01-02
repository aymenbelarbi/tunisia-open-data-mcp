//! A month or a year, and how often a source has something new.
//!
//! A question is asked by month or by year, and a layer has one file a month or a year. Both are
//! compared as months counted from year 0, so that no clock and no calendar library is needed
//! (#770).

use std::borrow::Cow;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use tn_mcp_common::date::days_in_month;

/// How often a layer has a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Every {
    /// One a day.
    Day,
    /// One for five days.
    FiveDays,
    /// Three a month.
    TenDays,
    /// One a month.
    Month,
    /// One a year.
    Year,
}

impl Every {
    /// As it is written in an answer.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::FiveDays => "five days",
            Self::TenDays => "ten days",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// How many months apart two of them are. 0 for what comes more than once a month.
    #[must_use]
    pub const fn months(self) -> u32 {
        match self {
            Self::Day | Self::FiveDays | Self::TenDays => 0,
            Self::Month => 1,
            Self::Year => 12,
        }
    }
}

/// A month, or a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Period {
    year: u16,
    /// 1 to 12.
    month: Option<u8>,
}

impl Period {
    /// `2026` or `2026-11`.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let (year, month) = match text.trim().split_once('-') {
            Some((year, month)) => (year, Some(month)),
            None => (text.trim(), None),
        };
        let digits = |text: &str, length| {
            text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())
        };
        if !digits(year, 4) || month.is_some_and(|month| !digits(month, 2)) {
            return None;
        }
        let month = match month {
            Some(month) => Some(month.parse().ok().filter(|m| (1..=12).contains(m))?),
            None => None,
        };
        Some(Self {
            year: year.parse().ok()?,
            month,
        })
    }

    /// As it is written in an answer.
    #[must_use]
    pub fn written(self) -> String {
        match self.month {
            Some(month) => format!("{}-{month:02}", self.year),
            None => self.year.to_string(),
        }
    }

    /// The year.
    #[must_use]
    pub const fn year(self) -> u16 {
        self.year
    }

    /// The month, 1 to 12. `None` for a year.
    #[must_use]
    pub const fn month(self) -> Option<u8> {
        self.month
    }

    /// The last day of the month.
    #[must_use]
    pub fn last_day(self) -> u8 {
        days_in_month(self.year, self.month.unwrap_or(12))
    }

    /// The first step of `every` in this period.
    #[must_use]
    pub const fn first(self, every: Every) -> Self {
        let month = match every {
            Every::Year => None,
            _ => match self.month {
                Some(month) => Some(month),
                None => Some(1),
            },
        };
        Self {
            year: self.year,
            month,
        }
    }

    /// The last step of `every` in this period.
    #[must_use]
    pub const fn last(self, every: Every) -> Self {
        let month = match every {
            Every::Year => None,
            _ => match self.month {
                Some(month) => Some(month),
                None => Some(12),
            },
        };
        Self {
            year: self.year,
            month,
        }
    }

    /// The step after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        match self.month {
            Some(12) => Self {
                year: self.year.saturating_add(1),
                month: Some(1),
            },
            Some(month) => Self {
                year: self.year,
                month: Some(month + 1),
            },
            None => Self {
                year: self.year.saturating_add(1),
                month: None,
            },
        }
    }

    /// The month it begins with, counted from year 0.
    #[must_use]
    pub fn first_month(self) -> u32 {
        u32::from(self.year) * 12 + u32::from(self.month.unwrap_or(1)).saturating_sub(1)
    }

    /// The month it ends with, counted from year 0.
    #[must_use]
    pub fn last_month(self) -> u32 {
        u32::from(self.year) * 12 + u32::from(self.month.unwrap_or(12)).saturating_sub(1)
    }

    /// The month with this count from year 0.
    #[must_use]
    pub fn of_month(count: u32) -> Self {
        Self {
            year: u16::try_from(count / 12).unwrap_or(u16::MAX),
            month: u8::try_from(count % 12 + 1).ok(),
        }
    }

    /// The step before this one.
    #[must_use]
    pub const fn before(self) -> Self {
        match self.month {
            Some(1) => Self {
                year: self.year.saturating_sub(1),
                month: Some(12),
            },
            Some(month) => Self {
                year: self.year,
                month: Some(month.saturating_sub(1)),
            },
            None => Self {
                year: self.year.saturating_sub(1),
                month: None,
            },
        }
    }
}

/// The text of a table, read by `read`.
fn read_as<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    read: impl Fn(&str) -> Option<T>,
    form: &str,
) -> Result<T, D::Error> {
    let text = Cow::<str>::deserialize(deserializer)?;
    read(&text).ok_or_else(|| D::Error::custom(format!("`{text}` is not {form}")))
}

impl<'de> Deserialize<'de> for Period {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_as(deserializer, Self::read, "a year or a month")
    }
}

/// From the beginning of one month or year to the end of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    first: Period,
    last: Period,
}

impl Span {
    /// From `first` to `last`. `None` when the last ends before the first begins.
    #[must_use]
    pub fn new(first: Period, last: Period) -> Option<Self> {
        (first.first_month() <= last.last_month()).then_some(Self { first, last })
    }

    /// `2024`, `2024-11`, or two of them with `..` between.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let (first, last) = text.split_once("..").unwrap_or((text, text));
        Self::new(Period::read(first)?, Period::read(last)?)
    }

    /// As it is written in a sentence: `2024`, or `2001 to 2017`.
    #[must_use]
    pub fn written(self) -> String {
        if self.first == self.last {
            self.first.written()
        } else {
            format!("{} to {}", self.first.written(), self.last.written())
        }
    }

    /// The month or year it begins with.
    #[must_use]
    pub const fn first(self) -> Period {
        self.first
    }

    /// The month or year it ends with.
    #[must_use]
    pub const fn last(self) -> Period {
        self.last
    }

    /// Whether the two have a month in common.
    #[must_use]
    pub fn meets(self, other: Self) -> bool {
        self.first.first_month() <= other.last.last_month()
            && other.first.first_month() <= self.last.last_month()
    }
}

impl<'de> Deserialize<'de> for Span {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_as(
            deserializer,
            Self::read,
            "a year, a month, or two of them with `..` between",
        )
    }
}

/// What has a value, or a file, for each month or year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    /// How often there is a new one.
    pub every: Every,
    /// The first.
    pub from: Period,
    /// The last, when it has ended.
    pub to: Option<Period>,
    /// How many months after its end one is counted on.
    #[serde(default)]
    pub late: u32,
}

impl Series {
    /// The first step.
    #[must_use]
    pub const fn first(&self) -> Period {
        self.from.first(self.every)
    }

    /// The newest step there can be in the month `today`: the last one that is over.
    #[must_use]
    pub fn newest_possible(&self, today: Period) -> Option<Period> {
        self.newest_after(today, 0)
    }

    /// The newest step that is counted on in the month `today`.
    #[must_use]
    pub fn newest(&self, today: Period) -> Option<Period> {
        self.newest_after(today, self.late)
    }

    fn newest_after(&self, today: Period, late: u32) -> Option<Period> {
        let newest = self.over(today, late)?;
        let newest = self
            .to
            .map_or(newest, |last| newest.min(last.last(self.every)));
        (newest >= self.first()).then_some(newest)
    }

    /// The last step that was over `late` months before `today`, whether or not the series had
    /// one.
    fn over(&self, today: Period, late: u32) -> Option<Period> {
        let today = today.first_month();
        Some(match self.every {
            // Something comes within the month.
            Every::Day | Every::FiveDays | Every::TenDays => {
                Period::of_month(today.checked_sub(late)?)
            }
            Every::Month => Period::of_month(today.checked_sub(late + 1)?),
            Every::Year => Period::of_month(today.checked_sub(late + 12)?).first(Every::Year),
        })
    }

    /// How many steps `earlier` is before the last step that was over when `today` began, had the
    /// series not ended.
    #[must_use]
    pub fn behind(&self, earlier: Period, today: Period) -> u32 {
        self.over(today, 0)
            .map_or(0, |newest| self.steps_between(earlier, newest))
    }

    /// How many steps there are from one to another: 0 from a step to itself.
    #[must_use]
    pub fn steps_between(&self, earlier: Period, later: Period) -> u32 {
        later.first_month().saturating_sub(earlier.first_month()) / self.every.months().max(1)
    }

    /// The step that many steps before `step`.
    #[must_use]
    pub fn back(&self, step: Period, steps: u32) -> Period {
        let months = steps.saturating_mul(self.every.months().max(1));
        Period::of_month(step.first_month().saturating_sub(months)).first(self.every)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    fn period(text: &str) -> Period {
        Period::read(text).expect("a period")
    }

    #[test]
    fn only_a_year_or_a_month_is_read() {
        for text in ["2026", "2026-01", " 2026-12 "] {
            assert!(Period::read(text).is_some(), "{text}");
        }
        for text in [
            "",
            "26",
            "2026-13",
            "2026-00",
            "2026-1",
            "2026-01-05",
            "2026/01",
            "+026",
            "２０２６",
        ] {
            assert!(Period::read(text).is_none(), "{text}");
        }
        assert_eq!(period("2024-02").last_day(), 29);
        assert_eq!(period("2026-02").last_day(), 28);
        assert_eq!(period("2026-12").next(), period("2027-01"));
        assert_eq!(period("2026-01").before(), period("2025-12"));
    }

    #[test]
    fn a_period_and_its_count_of_months_say_the_same() {
        for text in ["1984-01", "2026-12", "2027-01"] {
            let month = period(text);
            assert_eq!(month.first_month(), month.last_month());
            assert_eq!(Period::of_month(month.first_month()), month);
        }
        let year = period("2025");
        assert_eq!(year.last_month() - year.first_month(), 11);
        assert_eq!(Period::of_month(year.first_month()), period("2025-01"));
        assert_eq!(Period::of_month(year.last_month()), period("2025-12"));
    }
    #[test]
    fn a_span_is_one_period_or_two_in_order() {
        let span = |text: &str| Span::read(text).expect("a span");
        assert_eq!(span("2024").written(), "2024");
        assert_eq!(span("2001..2017").written(), "2001 to 2017");
        assert_eq!(span("2024-11..2025").written(), "2024-11 to 2025");
        for text in ["2017..2001", "2024..", "..2024", "2024-2025", "2001...2017"] {
            assert!(Span::read(text).is_none(), "{text}");
        }
        assert!(span("2024").meets(span("2024-12..2025")));
        assert!(!span("2024").meets(span("2025-01")));
    }

    #[test]
    fn a_wrong_text_in_a_table_is_refused_by_name() {
        let series = |text: &str| toml::from_str::<Series>(text);
        let good = series("every = 'month'\nfrom = '2018-01'\nlate = 1").expect("a series");
        assert_eq!(good.first(), period("2018-01"));
        let wrong = series("every = 'month'\nfrom = '2018-13'\nlate = 1").expect_err("no month");
        assert!(
            wrong
                .to_string()
                .contains("`2018-13` is not a year or a month")
        );
    }

    /// The newest step on the second of January, the day the grids were compared: the publishers
    /// had November and the year 2025.
    #[test]
    fn a_series_knows_its_newest_step_from_the_month_it_is_asked_in() {
        let series = |every, from: &str, late| Series {
            every,
            from: period(from),
            to: None,
            late,
        };
        let today = period("2027-01");
        let rain = series(Every::Month, "1981-01", 1);
        assert_eq!(rain.newest_possible(today), Some(period("2026-12")));
        assert_eq!(rain.newest(today), Some(period("2026-11")));
        assert_eq!(rain.behind(period("2026-11"), today), 1);
        assert_eq!(rain.back(period("2026-11"), 11), period("2025-12"));
        assert_eq!(rain.steps_between(period("2025-12"), period("2026-11")), 11);

        let cover = series(Every::Year, "2017", 1);
        assert_eq!(cover.newest_possible(today), Some(period("2026")));
        assert_eq!(cover.newest(today), Some(period("2025")));
        assert_eq!(cover.newest(period("2027-02")), Some(period("2026")));
        assert_eq!(cover.behind(period("2025"), today), 1);
        assert_eq!(cover.back(period("2025"), 2), period("2023"));

        let ended = Series {
            to: Some(period("2020")),
            ..rain
        };
        assert_eq!(ended.newest(today), Some(period("2020-12")));
        assert_eq!(ended.behind(period("2020-12"), today), 72);

        let daily = series(Every::Day, "2014-07", 0);
        assert_eq!(daily.newest(today), Some(today));
        assert_eq!(daily.newest(period("2014-06")), None);
        assert_eq!(rain.newest(period("1981-02")), None);
    }
}
