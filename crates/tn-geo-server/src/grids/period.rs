//! Which months or years of a layer a caller asks for.

use tn_mcp_common::ToolFailure;

pub(crate) use tn_geo::period::{Every, Period};

/// What a caller asks of a layer with steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The newest step the publisher has, which is at or before this one.
    Newest(Period),
    /// These steps, and the first one that was left out because there were too many.
    Steps {
        steps: Vec<Period>,
        left_out: Option<Period>,
    },
}

/// The steps between `from` and `to` of a layer that has one for each `every` since `first`, and
/// none after `last`.
///
/// A year asked of a monthly layer is its twelve months, and a month asked of a yearly one is its
/// year.
///
/// # Errors
///
/// An `invalid_arguments` failure that names the argument and what would do.
pub(crate) fn asked(
    from: Option<&str>,
    to: Option<&str>,
    every: Every,
    (first, last): (Period, Period),
    ceiling: usize,
) -> Result<Asked, ToolFailure> {
    let read = |name: &str, text: Option<&str>| {
        text.map(|text| {
            Period::read(text).ok_or_else(|| {
                ToolFailure::invalid_arguments(format!("`{name}` must be a year or a month"))
                    .suggesting("Write it as `2025` or `2025-03`.")
            })
        })
        .transpose()
    };
    let (from, to) = (read("from", from)?, read("to", to)?);
    let (from, to) = match (from, to) {
        (None, None) => return Ok(Asked::Newest(last)),
        (None, Some(_)) => {
            return Err(ToolFailure::invalid_arguments("`to` needs `from`")
                .suggesting("Give both, or `from` alone for one month or year."));
        }
        (Some(from), to) => (from.first(every), to.unwrap_or(from).last(every)),
    };
    if from > to {
        return Err(
            ToolFailure::invalid_arguments("`from` is after `to`").suggesting("Exchange the two.")
        );
    }
    if to < first || from > last {
        return Err(ToolFailure::invalid_arguments(format!(
            "this layer has nothing for that time: it goes from {} to {} at the latest",
            first.written(),
            last.written()
        ))
        .suggesting("Ask for a time inside that, or leave out `from` and `to` for the newest."));
    }
    let mut steps = Vec::new();
    let mut step = from.max(first);
    let to = to.min(last);
    while step <= to && steps.len() < ceiling {
        steps.push(step);
        step = step.next();
    }
    Ok(Asked::Steps {
        steps,
        left_out: (step <= to).then_some(step),
    })
}

/// The month of the time `unix`, in seconds since 1970.
pub(crate) fn month_of(unix: u64) -> Option<Period> {
    Period::read(tn_mcp_common::rfc3339_utc(unix).get(..7)?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::*;

    fn period(text: &str) -> Period {
        Period::read(text).expect("a period")
    }

    fn steps(from: Option<&str>, to: Option<&str>, every: Every) -> (Vec<String>, Option<String>) {
        let bounds = match every {
            Every::Year => (period("2017"), period("2026")),
            _ => (period("2017-01"), period("2026-12")),
        };
        match asked(from, to, every, bounds, 12).expect("steps") {
            Asked::Steps { steps, left_out } => (
                steps.into_iter().map(Period::written).collect(),
                left_out.map(Period::written),
            ),
            Asked::Newest(last) => (vec![format!("newest to {}", last.written())], None),
        }
    }

    #[test]
    fn a_year_of_a_monthly_layer_is_its_months_and_a_month_of_a_yearly_one_its_year() {
        let (months, left) = steps(Some("2025"), None, Every::Month);
        assert_eq!(months.len(), 12);
        assert_eq!(months.first().map(String::as_str), Some("2025-01"));
        assert_eq!(left, None);
        let (years, _) = steps(Some("2020-05"), Some("2022-01"), Every::Year);
        assert_eq!(years, ["2020", "2021", "2022"]);
        assert_eq!(
            steps(None, None, Every::Month).0,
            ["newest to 2026-12".to_owned()]
        );
    }

    #[test]
    fn more_steps_than_the_ceiling_are_cut_and_the_next_one_is_named() {
        let (months, left) = steps(Some("2024-11"), Some("2026-06"), Every::Month);
        assert_eq!(months.len(), 12);
        assert_eq!(months.last().map(String::as_str), Some("2025-10"));
        assert_eq!(left.as_deref(), Some("2025-11"));
        // What is before the first file or after the last is not counted.
        let (months, left) = steps(Some("2016-06"), Some("2017-02"), Every::Month);
        assert_eq!(months, ["2017-01", "2017-02"]);
        assert_eq!(left, None);
    }

    #[test]
    fn what_cannot_be_answered_says_what_would_do() {
        let bounds = (period("2017-01"), period("2026-12"));
        for (from, to, says) in [
            (Some("last year"), None, "`from` must be"),
            (Some("2025"), Some("soon"), "`to` must be"),
            (None, Some("2025"), "`to` needs `from`"),
            (Some("2025"), Some("2024"), "`from` is after `to`"),
            (Some("1999"), None, "from 2017-01 to 2026-12"),
            (Some("2031"), None, "from 2017-01 to 2026-12"),
        ] {
            let refused = asked(from, to, Every::Month, bounds, 12).expect_err("nothing to answer");
            assert!(refused.message().contains(says), "{}", refused.message());
        }
    }

    #[test]
    fn the_month_of_a_time_is_the_month_in_utc() {
        // 2027-01-02, and the last second of 2026.
        assert_eq!(month_of(1_798_848_000), Some(period("2027-01")));
        assert_eq!(month_of(1_798_761_599), Some(period("2026-12")));
    }
}
