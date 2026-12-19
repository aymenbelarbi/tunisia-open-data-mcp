//! The five states a value can be in when it is not an ordinary value (ADR-0002 item 8).
//!
//! The three forms a source uses to say "nothing here" (a JSON null, a blank cell, a word
//! such as `n/a`) used to mean three things to the caller, and the tools did not say which.
//! A value that is not ordinary now carries a `value_state` beside its raw text; an
//! ordinary value carries none.
//!
//! - [`ValueState::Missing`]: no field, no row, or a JSON null.
//! - [`ValueState::Empty`]: present and blank: a blank cell, blank text, an empty INS set.
//! - [`ValueState::NotApplicable`] and [`ValueState::Suppressed`]: only when a source
//!   documents that meaning for a marker. No source recorded in this repository does, so
//!   nothing here returns either; they exist so the vocabulary is complete.
//! - [`ValueState::Unknown`]: a marker the source writes whose meaning it does not document
//!   (`n/a`, `N/A`, `null`, `-`).
//!
//! Which states each source family has been observed to emit is in
//! `docs/07-reference/value-states.md`, with one fixture per observation and `not observed`
//! where none exists.

use serde::Serialize;

/// A value's state, when it is not an ordinary value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValueState {
    /// No field, no row, or a JSON null.
    Missing,
    /// Present and blank.
    Empty,
    /// Documented by the source as not applicable. Not emitted yet: no source documents it.
    NotApplicable,
    /// Documented by the source as withheld. Not emitted yet: no source documents it.
    Suppressed,
    /// A marker the source writes and does not explain.
    Unknown,
}

impl ValueState {
    /// Every state, in the order the ADR lists them.
    pub const ALL: [Self; 5] = [
        Self::Missing,
        Self::Empty,
        Self::NotApplicable,
        Self::Suppressed,
        Self::Unknown,
    ];

    /// The wire name, matching the `serde` representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Empty => "empty",
            Self::NotApplicable => "not_applicable",
            Self::Suppressed => "suppressed",
            Self::Unknown => "unknown",
        }
    }
}

/// The words a source writes in place of a value without saying what they mean.
const UNDOCUMENTED_MARKERS: [&str; 3] = ["n/a", "null", "-"];

/// The state of a piece of text, or `None` for text that is an ordinary value.
///
/// Blank text is [`ValueState::Empty`]. `n/a`, `N/A`, `null` and `-` (any case, trimmed) are
/// [`ValueState::Unknown`]. Nothing is ever classed `not_applicable` or `suppressed`: that
/// needs a source that documents the marker. Text that is not a marker, a number or not, is
/// `None`: this does not decide whether text is a number (that is [`crate::number`]).
#[must_use]
pub fn classify_text(text: &str) -> Option<ValueState> {
    let t = text.trim();
    if t.is_empty() {
        return Some(ValueState::Empty);
    }
    UNDOCUMENTED_MARKERS
        .iter()
        .any(|marker| t.eq_ignore_ascii_case(marker))
        .then_some(ValueState::Unknown)
}

/// The state of a JSON value: `null` is missing, a string is classed as [`classify_text`].
#[must_use]
pub fn classify_json(value: &serde_json::Value) -> Option<ValueState> {
    match value {
        serde_json::Value::Null => Some(ValueState::Missing),
        serde_json::Value::String(text) => classify_text(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn text_is_classed_by_what_it_says_and_not_by_what_it_might_mean() {
        let cases: &[(&str, Option<ValueState>)] = &[
            ("", Some(ValueState::Empty)),
            ("   ", Some(ValueState::Empty)),
            ("n/a", Some(ValueState::Unknown)),
            ("N/A", Some(ValueState::Unknown)),
            (" null ", Some(ValueState::Unknown)),
            ("-", Some(ValueState::Unknown)),
            ("12", None),
            ("1,234", None),
            ("NaN", None),
            ("Tunis", None),
            ("--", None),
        ];
        for (text, expected) in cases {
            assert_eq!(classify_text(text), *expected, "{text:?}");
        }
    }

    #[test]
    fn json_null_is_missing_and_a_blank_string_is_empty() {
        use serde_json::json;
        assert_eq!(classify_json(&json!(null)), Some(ValueState::Missing));
        assert_eq!(classify_json(&json!("")), Some(ValueState::Empty));
        assert_eq!(classify_json(&json!("N/A")), Some(ValueState::Unknown));
        assert_eq!(classify_json(&json!(0)), None);
        assert_eq!(classify_json(&json!("0")), None);
    }

    #[test]
    fn no_text_is_ever_not_applicable_or_suppressed() {
        for text in [
            "n/a",
            "N.A.",
            "s",
            "x",
            "confidential",
            "suppressed",
            "—",
            "*",
        ] {
            assert!(
                !matches!(
                    classify_text(text),
                    Some(ValueState::NotApplicable | ValueState::Suppressed)
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn names_match_the_wire_form() {
        for state in ValueState::ALL {
            let wire = serde_json::to_string(&state).unwrap();
            assert_eq!(wire, format!("\"{}\"", state.as_str()));
        }
    }
}
