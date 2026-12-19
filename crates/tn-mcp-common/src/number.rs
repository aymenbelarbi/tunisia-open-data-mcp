//! The one grammar that decides whether text is a number, and what it was when it was not.
//!
//! Five places used to turn portal text into a number, each with its own rule: the
//! spreadsheet cells, the climate readings, the INS values, the place coordinates and the
//! Interior capitals. They disagreed about `NaN`, about `1,234` and about a space between
//! the thousands, so the same text read differently depending on the tool (#314). This
//! module is the single answer, and every one of those places calls it.
//!
//! The rules are those of ADR-0002 item 9: only unambiguous forms are read, and the
//! ambiguous ones are refused rather than guessed. A refusal is a [`Reject`] with a name,
//! never a silent `None`, so a caller can count and report what it did not read. The text
//! the source wrote is always the caller's to keep; nothing here replaces it.
//!
//! # The grammar
//!
//! After trimming, and after Arabic-Indic digits are read as the digits they are:
//!
//! - an optional sign, digits, at most one decimal separator (`.` or `,`);
//! - optionally, thousands grouped in threes by a space, a no-break space (U+00A0) or a
//!   narrow no-break space (U+202F): `4 069 681`, `1 234,5`;
//! - a single comma followed by exactly three digits after one to three (`1,234`), and any
//!   number that mixes or repeats `.` and `,` (`1.234,5`, `1,234,567`), is [`Reject::Ambiguous`];
//! - `12%` is [`Reject::Percent`]: it is a share, not the number 12, and is never converted;
//! - `NaN`, `inf` and `infinity` (any case, with a sign) are [`Reject::NonFinite`], and so is
//!   a run of digits too long for a finite double;
//! - a string of digits with a leading zero (`01`, `007`) is a code, [`Reject::Code`];
//! - nothing else is a number, including an exponent (`1E3`): [`Reject::NotANumber`].
//!
//! [`read_decimal`] is the narrower reading for a field that is a decimal by its nature
//! (a coordinate), where a comma is a decimal point whatever follows it.

/// Why text was not read as a number. The name is part of what a caller may report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    /// Nothing but whitespace.
    Empty,
    /// Digits and separators that can be read two ways (`1,234`, `1.234,5`): not resolved.
    Ambiguous,
    /// A percent cell (`12%`): a share of something, not the number written before the sign.
    Percent,
    /// `NaN`, an infinity, or digits too many for a finite double.
    NonFinite,
    /// A string of digits with a leading zero: an identifier, not a quantity (`01`, `007`).
    Code,
    /// Anything else: other characters, an exponent, a stray separator.
    NotANumber,
}

impl Reject {
    /// A stable name for the reason, for caveats and tests.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Ambiguous => "ambiguous",
            Self::Percent => "percent",
            Self::NonFinite => "non_finite",
            Self::Code => "code",
            Self::NotANumber => "not_a_number",
        }
    }
}

/// How a piece of text reads under the grammar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberRead {
    /// A finite number. `whole` is true when it was written with no decimal separator and
    /// fits an `i64`, so a column of these is an integer column.
    Number {
        /// The value.
        value: f64,
        /// Written without a decimal separator, and exactly representable as an integer.
        whole: bool,
    },
    /// Not read, and why.
    Rejected(Reject),
}

impl NumberRead {
    /// The value, when there is one.
    #[must_use]
    pub const fn value(self) -> Option<f64> {
        match self {
            Self::Number { value, .. } => Some(value),
            Self::Rejected(_) => None,
        }
    }

    /// The reason, when there is no value.
    #[must_use]
    pub const fn reject(self) -> Option<Reject> {
        match self {
            Self::Number { .. } => None,
            Self::Rejected(reason) => Some(reason),
        }
    }
}

const SEPARATORS: [char; 3] = [' ', '\u{a0}', '\u{202f}'];

/// Arabic-Indic digits (U+0660..=U+0669) and extended Arabic-Indic digits (U+06F0..=U+06F9)
/// as ASCII digits, the Arabic decimal separator (U+066B) as `.` and the Arabic thousands
/// separator (U+066C) as `,`, and the Arabic percent sign (U+066A) as `%`. Borrowed when
/// the text has none of them.
fn ascii_digits(text: &str) -> std::borrow::Cow<'_, str> {
    let arabic = |c: char| matches!(c, '\u{660}'..='\u{669}' | '\u{6f0}'..='\u{6f9}' | '\u{66a}'..='\u{66c}');
    if !text.contains(arabic) {
        return std::borrow::Cow::Borrowed(text);
    }
    text.chars()
        .map(|c| match c {
            '\u{660}'..='\u{669}' => char::from(b'0' + (c as u32 - 0x660) as u8),
            '\u{6f0}'..='\u{6f9}' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
            '\u{66a}' => '%',
            '\u{66b}' => '.',
            '\u{66c}' => ',',
            other => other,
        })
        .collect::<String>()
        .into()
}

/// A number written with spaces between its thousands: `1 234`, `12 345,5`.
///
/// The groups must be the shape of thousands, one to three digits and then groups of
/// exactly three, so `2020 2021` is not read as one number. `None` when the text has no
/// such separator or is not shaped like that.
fn strip_thousands(text: &str) -> Option<String> {
    if !text.contains(SEPARATORS) {
        return None;
    }
    let (integer, rest) = match text.find([',', '.']) {
        Some(at) => text.split_at(at),
        None => (text, ""),
    };
    let unsigned = integer.strip_prefix(['-', '+']).unwrap_or(integer);
    let mut groups = unsigned.split(SEPARATORS);
    let first = groups.next()?;
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut digits = first.to_owned();
    for group in groups {
        if group.len() != 3 || !group.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.push_str(group);
    }
    let sign = &integer[..integer.len() - unsigned.len()];
    Some(format!("{sign}{digits}{rest}"))
}

/// `NaN`, `inf` and `infinity`, with or without a sign, in any case.
fn names_a_non_finite(text: &str) -> bool {
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    ["nan", "inf", "infinity"]
        .iter()
        .any(|name| unsigned.eq_ignore_ascii_case(name))
}

/// Read text as a number under the grammar in the module documentation.
#[must_use]
pub fn read_number(text: &str) -> NumberRead {
    use NumberRead::Rejected;
    let folded = ascii_digits(text);
    let t = folded.trim();
    if t.is_empty() {
        return Rejected(Reject::Empty);
    }
    if names_a_non_finite(t) {
        return Rejected(Reject::NonFinite);
    }
    if let Some(body) = t.strip_suffix('%')
        && !matches!(
            read_number(body),
            Rejected(Reject::Empty | Reject::NotANumber)
        )
    {
        return Rejected(Reject::Percent);
    }
    let grouped = strip_thousands(t);
    let spaced = grouped.is_some();
    let t = grouped.as_deref().unwrap_or(t);
    let unsigned = t.strip_prefix(['-', '+']).unwrap_or(t);
    if unsigned.is_empty()
        || !unsigned
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b',' || b == b'.')
        || !unsigned.bytes().any(|b| b.is_ascii_digit())
    {
        return Rejected(Reject::NotANumber);
    }
    let commas = unsigned.bytes().filter(|b| *b == b',').count();
    let dots = unsigned.bytes().filter(|b| *b == b'.').count();
    if (commas > 0 && dots > 0) || commas > 1 || dots > 1 {
        // Several separators: only a thousands shape is worth flagging.
        let mut groups: Vec<&str> = unsigned.split([',', '.']).collect();
        let first = groups.remove(0);
        let last = groups.pop().unwrap_or_default();
        let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
        let mixed = commas > 0 && dots > 0;
        let shaped = (1..=3).contains(&first.len())
            && !first.starts_with('0')
            && digits(first)
            && groups.iter().all(|g| g.len() == 3 && digits(g))
            && digits(last)
            && (last.len() == 3 || (mixed && !last.is_empty()));
        return Rejected(if shaped && !spaced {
            Reject::Ambiguous
        } else {
            Reject::NotANumber
        });
    }
    let (integer, fraction) = match unsigned.find([',', '.']) {
        Some(at) => (
            &unsigned[..at],
            Some((&unsigned[at..=at], &unsigned[at + 1..])),
        ),
        None => (unsigned, None),
    };
    if integer.len() > 1 && integer.starts_with('0') {
        return Rejected(if fraction.is_none() {
            Reject::Code
        } else {
            Reject::NotANumber
        });
    }
    if let Some((separator, digits)) = fraction {
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Rejected(Reject::NotANumber);
        }
        if separator == ","
            && !spaced
            && digits.len() == 3
            && (1..=3).contains(&integer.len())
            && !integer.starts_with('0')
        {
            return Rejected(Reject::Ambiguous);
        }
    } else if integer.is_empty() || !integer.bytes().all(|b| b.is_ascii_digit()) {
        return Rejected(Reject::NotANumber);
    }
    let normalised = t.replace(',', ".");
    match normalised.parse::<f64>() {
        Ok(value) if value.is_finite() => NumberRead::Number {
            value,
            whole: fraction.is_none() && normalised.parse::<i64>().is_ok(),
        },
        _ => Rejected(Reject::NonFinite),
    }
}

/// The value of `text` under [`read_number`], or `None` for any reject.
#[must_use]
pub fn parse_number(text: &str) -> Option<f64> {
    read_number(text).value()
}

/// Read text that is a decimal by its nature: a coordinate, or a part of one.
///
/// Where the field can only be a decimal number, a comma is a decimal point and `36,123` is
/// 36.123: the column says what the digits cannot. Everything else is as strict as
/// [`read_number`]: a sign, digits and at most one separator, Arabic-Indic digits read, a
/// leading zero allowed (`05` minutes), no grouping, no exponent, no `NaN`.
#[must_use]
pub fn read_decimal(text: &str) -> NumberRead {
    use NumberRead::Rejected;
    let folded = ascii_digits(text);
    let t = folded.trim();
    if t.is_empty() {
        return Rejected(Reject::Empty);
    }
    if names_a_non_finite(t) {
        return Rejected(Reject::NonFinite);
    }
    let unsigned = t.strip_prefix(['-', '+']).unwrap_or(t);
    let separators = unsigned
        .bytes()
        .filter(|b| matches!(b, b',' | b'.'))
        .count();
    let digits = unsigned.bytes().filter(u8::is_ascii_digit).count();
    if separators > 1
        || digits == 0
        || digits + separators != unsigned.len()
        || unsigned.ends_with([',', '.'])
    {
        return Rejected(Reject::NotANumber);
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(value) if value.is_finite() => NumberRead::Number {
            value,
            whole: separators == 0 && t.parse::<i64>().is_ok(),
        },
        _ => Rejected(Reject::NonFinite),
    }
}

/// The value of `text` under [`read_decimal`], or `None`.
#[must_use]
pub fn parse_decimal(text: &str) -> Option<f64> {
    read_decimal(text).value()
}

/// A count: a whole number that fits a `u32`, written as digits (a leading zero allowed:
/// `05`) or as grouped thousands (`1 234`). A decimal, a negative, a percent and an
/// ambiguous `1,234` are not counts.
#[must_use]
pub fn parse_count(text: &str) -> Option<u32> {
    let whole = |read: NumberRead| match read {
        NumberRead::Number { value, whole: true }
            if value >= 0.0 && value <= f64::from(u32::MAX) =>
        {
            Some(value as u32)
        }
        _ => None,
    };
    whole(read_decimal(text)).or_else(|| whole(read_number(text)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn read(text: &str) -> Result<f64, Reject> {
        match read_number(text) {
            NumberRead::Number { value, .. } => Ok(value),
            NumberRead::Rejected(reason) => Err(reason),
        }
    }

    /// Every shape the grammar names, each with a value or a named reason. The first block
    /// is what the spreadsheet grammar did before it moved here, unchanged.
    #[test]
    fn each_shape_has_one_outcome() {
        let cases: &[(&str, Result<f64, Reject>)] = &[
            ("30.5", Ok(30.5)),
            ("12,5", Ok(12.5)),
            ("-0,5", Ok(-0.5)),
            ("+7", Ok(7.0)),
            ("0", Ok(0.0)),
            ("0,123", Ok(0.123)),
            ("  42  ", Ok(42.0)),
            // Grouping by spaces: the group fixes the comma as the decimal separator.
            ("4 069 681", Ok(4_069_681.0)),
            ("4\u{a0}069\u{a0}681", Ok(4_069_681.0)),
            ("4\u{202f}069\u{202f}681", Ok(4_069_681.0)),
            ("1 234,5", Ok(1234.5)),
            // Arabic-Indic digits and separators.
            ("\u{663}\u{664}", Ok(34.0)),
            ("\u{6f3}\u{6f4}", Ok(34.0)),
            ("\u{663}\u{66b}\u{665}", Ok(3.5)),
            (
                "\u{661}\u{66c}\u{662}\u{663}\u{664}",
                Err(Reject::Ambiguous),
            ),
            // Ambiguous: refused, never guessed.
            ("1,234", Err(Reject::Ambiguous)),
            ("1,234,567", Err(Reject::Ambiguous)),
            ("1.234,5", Err(Reject::Ambiguous)),
            ("1,234.5", Err(Reject::Ambiguous)),
            // Percent cells.
            ("12%", Err(Reject::Percent)),
            ("12,5 %", Err(Reject::Percent)),
            ("\u{661}\u{662}\u{66a}", Err(Reject::Percent)),
            // Non-finite.
            ("NaN", Err(Reject::NonFinite)),
            ("inf", Err(Reject::NonFinite)),
            ("-Infinity", Err(Reject::NonFinite)),
            // Codes and the rest.
            ("01", Err(Reject::Code)),
            ("007", Err(Reject::Code)),
            ("1E3", Err(Reject::NotANumber)),
            ("1e3", Err(Reject::NotANumber)),
            ("12.05.2020", Err(Reject::NotANumber)),
            ("2020 2021", Err(Reject::NotANumber)),
            ("abc", Err(Reject::NotANumber)),
            ("%", Err(Reject::NotANumber)),
            ("-", Err(Reject::NotANumber)),
            ("", Err(Reject::Empty)),
            ("   ", Err(Reject::Empty)),
        ];
        for (text, expected) in cases {
            assert_eq!(read(text), *expected, "{text:?}");
        }
    }

    #[test]
    fn a_whole_number_is_marked_whole() {
        assert_eq!(
            read_number("4 069 681"),
            NumberRead::Number {
                value: 4_069_681.0,
                whole: true
            }
        );
        assert_eq!(
            read_number("12,5"),
            NumberRead::Number {
                value: 12.5,
                whole: false
            }
        );
    }

    #[test]
    fn a_run_of_digits_too_long_for_a_double_is_not_finite() {
        let huge = "9".repeat(400);
        assert_eq!(read(&huge), Err(Reject::NonFinite));
    }

    #[test]
    fn reject_names_are_stable() {
        let names: Vec<&str> = [
            Reject::Empty,
            Reject::Ambiguous,
            Reject::Percent,
            Reject::NonFinite,
            Reject::Code,
            Reject::NotANumber,
        ]
        .iter()
        .map(|r| r.as_str())
        .collect();
        assert_eq!(
            names,
            [
                "empty",
                "ambiguous",
                "percent",
                "non_finite",
                "code",
                "not_a_number"
            ]
        );
    }

    #[test]
    fn a_count_is_a_whole_non_negative_number() {
        let cases: &[(&str, Option<u32>)] = &[
            ("24", Some(24)),
            ("05", Some(5)),
            ("0", Some(0)),
            (" 264 ", Some(264)),
            ("1 234", Some(1234)),
            ("\u{662}\u{664}", Some(24)),
            ("24,5", None),
            ("-3", None),
            ("1,234", None),
            ("12%", None),
            ("NaN", None),
            ("5000000000", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_count(text), *expected, "{text:?}");
        }
    }

    #[test]
    fn a_decimal_field_reads_a_comma_as_the_point() {
        let cases: &[(&str, Option<f64>)] = &[
            ("36.8", Some(36.8)),
            ("36,8", Some(36.8)),
            ("36,123", Some(36.123)),
            ("-5", Some(-5.0)),
            ("05", Some(5.0)),
            ("3,90", Some(3.9)),
            ("\u{663}\u{666}\u{66b}\u{668}", Some(36.8)),
            ("1 234", None),
            ("1,2,3", None),
            ("1,", None),
            (".", None),
            ("NaN", None),
            ("inf", None),
            ("1e3", None),
            ("12%", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_decimal(text), *expected, "{text:?}");
        }
    }
}
