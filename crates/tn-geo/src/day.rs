//! Days and times as the publishers write them, in one form.
//!
//! A map service gives milliseconds since 1970, a list in French gives `04/05/2007`, and a third
//! gives `2016-08-07 00:00:00`. An answer writes each as `2007-05-04`, or with the time in UTC.
//! What is in none of these forms stays as it was written: `Pending (Force Majeur)` is an answer.

use tn_mcp_common::date::days_in_month;

/// The day of `text`: from `31/12/2026`, `2026-12-31`, or either followed by a time.
#[must_use]
pub fn written(text: &str) -> Option<String> {
    let text = text.trim();
    let first = text
        .split([' ', 'T'])
        .next()
        .filter(|first| first.len() == 10)?;
    let rest = text.get(10..).unwrap_or_default();
    // A remark after the day changes what it says: `26/09/2016  (Force Majeur)`.
    if !rest
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | 'T' | 'Z' | ':' | '.'))
    {
        return None;
    }
    let parts = |separator: char| -> Option<[u16; 3]> {
        let mut parts = first.split(separator).map(|part| part.parse().ok());
        let read = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(read)
    };
    let (year, month, day) = match (parts('/'), parts('-')) {
        (Some([day, month, year]), _) => (year, month, day),
        (None, Some([year, month, day])) => (year, month, day),
        (None, None) => return None,
    };
    let (month, day) = (u8::try_from(month).ok()?, u8::try_from(day).ok()?);
    ((1800..2200).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day))
    .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The time of `milliseconds` since 1970 in UTC, `2026-12-31T05:04:03Z`. Before 1970 they are
/// negative. `None` outside the years 1800 to 2200.
#[must_use]
pub fn of_milliseconds(milliseconds: i64) -> Option<String> {
    let seconds = milliseconds.div_euclid(1_000);
    let (days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Civil date from a day count, after Howard Hinnant's `civil_from_days`.
    let z = days.checked_add(719_468)?;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (1800..2200).contains(&year).then(|| {
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            second / 3_600,
            second / 60 % 60,
            second % 60
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_in_either_order_and_a_remark_keeps_it_from_being_one() {
        for (text, day) in [
            ("04/05/2007", Some("2007-05-04")),
            (" 14/11/2022 ", Some("2022-11-14")),
            ("2016-08-07 00:00:00", Some("2016-08-07")),
            ("2016-08-07T00:00:00Z", Some("2016-08-07")),
            ("29/02/2024", Some("2024-02-29")),
            ("29/02/2023", None),
            ("13/13/2023", None),
            ("26/09/2016  (Force Majeur)", None),
            ("Pending (Force Majeur)", None),
            ("2014", None),
            ("", None),
        ] {
            assert_eq!(written(text).as_deref(), day, "{text}");
        }
    }

    #[test]
    fn milliseconds_are_a_time_on_either_side_of_1970() {
        for (milliseconds, time) in [
            (0, Some("1970-01-01T00:00:00Z")),
            (2_019_600_000_000, Some("2033-12-31T00:00:00Z")),
            (-1_000, Some("1969-12-31T23:59:59Z")),
            (1_709_210_096_789, Some("2024-02-29T12:34:56Z")),
            (i64::MAX, None),
        ] {
            assert_eq!(
                of_milliseconds(milliseconds).as_deref(),
                time,
                "{milliseconds}"
            );
        }
    }
}
