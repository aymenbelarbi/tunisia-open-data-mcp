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

/// How many of the cells a call returned for one column are in each non-ordinary state.
///
/// A count is written only when it is not zero, and a column with nothing to count has no
/// entry at all. The states are counted per column and never tagged per cell: a tag on every
/// cell would multiply the size of every row. The raw cell stays exactly as the source wrote
/// it. `not_applicable` and `suppressed` stay zero until a source documents such a marker.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ValueStateCounts {
    /// Cells that are a JSON null.
    #[serde(skip_serializing_if = "is_zero")]
    pub missing: u32,
    /// Blank cells.
    #[serde(skip_serializing_if = "is_zero")]
    pub empty: u32,
    /// Cells a source documents as not applicable.
    #[serde(skip_serializing_if = "is_zero")]
    pub not_applicable: u32,
    /// Cells a source documents as withheld.
    #[serde(skip_serializing_if = "is_zero")]
    pub suppressed: u32,
    /// Cells holding a marker such as `n/a` or `-` that the source does not explain.
    #[serde(skip_serializing_if = "is_zero")]
    pub unknown: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl ValueStateCounts {
    /// Count one cell: `None` is an ordinary value and adds nothing.
    pub fn record(&mut self, state: Option<ValueState>) {
        let slot = match state {
            None => return,
            Some(ValueState::Missing) => &mut self.missing,
            Some(ValueState::Empty) => &mut self.empty,
            Some(ValueState::NotApplicable) => &mut self.not_applicable,
            Some(ValueState::Suppressed) => &mut self.suppressed,
            Some(ValueState::Unknown) => &mut self.unknown,
        };
        *slot = slot.saturating_add(1);
    }

    /// Whether no cell was in any state.
    #[must_use]
    pub fn is_clear(&self) -> bool {
        *self == Self::default()
    }

    /// `Some(self)` when at least one cell was in a state, else `None`.
    #[must_use]
    pub fn present(self) -> Option<Self> {
        (!self.is_clear()).then_some(self)
    }
}

/// The state of a cell of a spreadsheet or delimited file, as the tools return it: a blank
/// cell comes back as a JSON null, which here means `empty` (the cell is there and blank),
/// not `missing`. Text is classed as [`classify_text`]; a number or a boolean is ordinary.
#[must_use]
pub fn classify_table_cell(value: &serde_json::Value) -> Option<ValueState> {
    match value {
        serde_json::Value::Null => Some(ValueState::Empty),
        other => classify_json(other),
    }
}

/// Per-column counts for a call that has no column list to put them in, keyed by the name of
/// the returned field. Holds only the columns with at least one cell in a state.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct ValueStatesByColumn(pub std::collections::BTreeMap<String, ValueStateCounts>);

impl ValueStatesByColumn {
    /// Add a column's counts when it has any.
    pub fn insert(&mut self, column: &str, counts: ValueStateCounts) {
        if let Some(counts) = counts.present() {
            self.0.insert(column.to_owned(), counts);
        }
    }

    /// `Some(self)` when any column has an entry, else `None`.
    #[must_use]
    pub fn present(self) -> Option<Self> {
        (!self.0.is_empty()).then_some(self)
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

    #[test]
    fn counts_are_written_only_when_not_zero_and_a_clear_column_has_no_entry() {
        let mut counts = ValueStateCounts::default();
        assert!(counts.present().is_none());
        counts.record(None);
        counts.record(Some(ValueState::Empty));
        counts.record(Some(ValueState::Empty));
        counts.record(Some(ValueState::Unknown));
        assert_eq!(
            serde_json::to_string(&counts).unwrap(),
            r#"{"empty":2,"unknown":1}"#
        );
        let mut by = ValueStatesByColumn::default();
        by.insert("a", ValueStateCounts::default());
        assert!(by.clone().present().is_none());
        by.insert("b", counts);
        assert_eq!(
            serde_json::to_string(&by.present().unwrap()).unwrap(),
            r#"{"b":{"empty":2,"unknown":1}}"#
        );
    }

    #[test]
    fn a_blank_table_cell_is_empty_and_a_json_null_in_a_row_is_missing() {
        use serde_json::json;
        assert_eq!(classify_table_cell(&json!(null)), Some(ValueState::Empty));
        assert_eq!(classify_json(&json!(null)), Some(ValueState::Missing));
        assert_eq!(classify_table_cell(&json!("-")), Some(ValueState::Unknown));
        assert_eq!(classify_table_cell(&json!(3)), None);
    }
}
