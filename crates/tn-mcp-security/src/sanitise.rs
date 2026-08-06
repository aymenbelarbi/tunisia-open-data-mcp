//! Passing portal text through [`Budget::sanitize_text`] without having to
//! remember to.
//!
//! # Why this type exists rather than a free function
//!
//! `Budget::sanitize_text` has been available since the security crate landed,
//! and an audit on 2026-08-04 found it applied in **three** modules out of the
//! nine that return portal-authored text. `SECURITY-MODEL.md` meanwhile stated,
//! as a control, that portal free text "is capped and stripped of control
//! characters **and** labelled `portal_sourced_text`".
//!
//! Two of those tools even attached the label and skipped the treatment.
//!
//! Nothing was wrong with the function. What was wrong is that using it is a
//! decision each tool made separately, and a decision made per tool is a
//! decision that will eventually be made wrongly — the same shape as the three
//! copies of the accent fold, one of which carried a bug the other two shared.
//!
//! [`Sanitiser`] turns it into a thing you hold. You build one, every
//! portal-authored string goes through [`Sanitiser::text`], and at the end
//! [`Sanitiser::changed`] tells you whether to attach a caveat. Forgetting a
//! field is still possible; forgetting the *mechanism* is not, because the
//! result cannot be assembled without it.
//!
//! # Example
//!
//! ```
//! use tn_mcp_security::{Budget, Sanitiser};
//!
//! let mut clean = Sanitiser::new(Budget::default());
//!
//! // Arabic and French survive untouched.
//! assert_eq!(clean.text("Musée du Bardo"), "Musée du Bardo");
//! assert_eq!(clean.text("سوق الدواب"), "سوق الدواب");
//! assert!(!clean.changed());
//!
//! // A right-to-left override does not, and the change is recorded.
//! assert_eq!(clean.text("report\u{202e}fdp.exe"), "reportfdp.exe");
//! assert!(clean.changed());
//! ```

use crate::budget::Budget;

/// Sanitises portal-authored text and remembers whether it had to.
///
/// Cheap to construct and to clone; holds only a [`Budget`] and a flag.
#[derive(Debug, Clone)]
pub struct Sanitiser {
    budget: Budget,
    changed: bool,
}

impl Sanitiser {
    /// What to say in a caveat when [`changed`](Self::changed) is true.
    ///
    /// One wording, held here rather than in each server, so the five modules
    /// that report this do not each invent a slightly different sentence for
    /// the same event. Kept as a plain `&str` because the caveat type lives in
    /// `tn-mcp-common` and this crate deliberately does not depend on it.
    pub const REMOVED: &'static str = "control characters, bidi overrides or over-long text were removed from at least one \
         portal-authored field before returning it";

    /// A sanitiser over one budget.
    #[must_use]
    pub const fn new(budget: Budget) -> Self {
        Self {
            budget,
            changed: false,
        }
    }

    /// Clean one portal-authored string.
    ///
    /// Control characters and bidi overrides are removed and the text is capped
    /// at the budget's `max_text_chars`; either records a change.
    #[must_use]
    pub fn text(&mut self, text: &str) -> String {
        let (out, changed) = self.budget.sanitize_text(text);
        self.changed |= changed;
        out
    }

    /// Clean an optional field, keeping `None` as `None`.
    ///
    /// A blank field is not the same as an absent one, so an empty string that
    /// arrives as `Some("")` stays `Some("")` — the caller decides what a blank
    /// means, and this type does not get to turn one into the other.
    #[must_use]
    pub fn optional(&mut self, text: Option<&str>) -> Option<String> {
        text.map(|t| self.text(t))
    }

    /// Clean every string inside a JSON value, keys included.
    ///
    /// CKAN returns DataStore rows as raw JSON objects, and a server that
    /// forwards them field by field has to know which fields are strings — a
    /// thing it cannot know, because the columns are whatever the resource has.
    /// Walking the value is the only version of this that stays true when the
    /// portal adds a column.
    ///
    /// Numbers, booleans and nulls pass through untouched. Nesting deeper than
    /// [`MAX_JSON_DEPTH`](Self::MAX_JSON_DEPTH) is replaced with `null` and
    /// recorded as a change, so a pathologically nested document costs bounded
    /// stack rather than unbounded.
    #[must_use]
    pub fn json(&mut self, value: &serde_json::Value) -> serde_json::Value {
        self.json_at(value, 0)
    }

    /// Clean one DataStore record: portal-authored column names and values.
    #[must_use]
    pub fn row(
        &mut self,
        row: &serde_json::Map<String, serde_json::Value>,
    ) -> serde_json::Map<String, serde_json::Value> {
        row.iter()
            .map(|(key, value)| (self.text(key), self.json_at(value, 1)))
            .collect()
    }

    /// How deep [`json`](Self::json) will walk before replacing a value.
    ///
    /// Well above anything a DataStore row or a spreadsheet cell produces —
    /// both are flat — and far below the stack a recursive walk would need to
    /// exhaust.
    pub const MAX_JSON_DEPTH: usize = 32;

    fn json_at(&mut self, value: &serde_json::Value, depth: usize) -> serde_json::Value {
        match value {
            serde_json::Value::String(s) => serde_json::Value::String(self.text(s)),
            serde_json::Value::Array(items) if depth < Self::MAX_JSON_DEPTH => {
                serde_json::Value::Array(items.iter().map(|v| self.json_at(v, depth + 1)).collect())
            }
            serde_json::Value::Object(map) if depth < Self::MAX_JSON_DEPTH => {
                serde_json::Value::Object(
                    map.iter()
                        .map(|(k, v)| (self.text(k), self.json_at(v, depth + 1)))
                        .collect(),
                )
            }
            // Too deep to walk. Dropped rather than passed through uncleaned,
            // and recorded, because silently returning the raw sub-tree would
            // be the exact failure this type exists to prevent.
            serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                self.changed = true;
                serde_json::Value::Null
            }
            other => other.clone(),
        }
    }

    /// Fold another sanitiser's record into this one.
    ///
    /// Concurrent work needs a sanitiser each — one `&mut` cannot be shared
    /// across futures running at the same time — so the branches are merged
    /// when they rejoin. Without this the caller would forget a change made on
    /// a branch and omit the caveat that says so.
    pub fn absorb(&mut self, other: &Self) {
        self.changed |= other.changed;
    }

    /// Whether anything was removed or truncated so far.
    ///
    /// Attach `Caveat::PortalSourcedText` regardless — the text is untrusted
    /// whether or not it needed cleaning — and use this to say that cleaning
    /// actually happened, which is a different and more alarming fact.
    #[must_use]
    pub const fn changed(&self) -> bool {
        self.changed
    }

    /// The budget in force, for row and byte limits.
    #[must_use]
    pub const fn budget(&self) -> &Budget {
        &self.budget
    }
}

impl Default for Sanitiser {
    /// A sanitiser over [`Budget::default`].
    fn default() -> Self {
        Self::new(Budget::default())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn clean_text_passes_through_and_records_nothing() {
        let mut clean = Sanitiser::default();
        assert_eq!(
            clean.text("Musée archéologique de Sousse"),
            "Musée archéologique de Sousse"
        );
        assert_eq!(clean.text("سوق الدواب-حي النسمة"), "سوق الدواب-حي النسمة");
        assert!(!clean.changed(), "nothing needed cleaning");
    }

    #[test]
    fn a_bidi_override_is_removed_and_remembered() {
        let mut clean = Sanitiser::default();
        assert_eq!(clean.text("report\u{202e}fdp.exe"), "reportfdp.exe");
        assert!(clean.changed());
    }

    #[test]
    fn the_flag_latches_across_calls() {
        // The point of holding state: one dirty field in a hundred still
        // produces a caveat, and a later clean field does not clear it.
        let mut clean = Sanitiser::default();
        drop(clean.text("fine"));
        drop(clean.text("dirty\u{202e}"));
        drop(clean.text("fine again"));
        assert!(
            clean.changed(),
            "a later clean field must not reset the flag"
        );
    }

    #[test]
    fn an_absent_field_stays_absent_and_a_blank_one_stays_blank() {
        let mut clean = Sanitiser::default();
        assert_eq!(clean.optional(None), None);
        assert_eq!(clean.optional(Some("")), Some(String::new()));
        assert_eq!(clean.optional(Some("Nabeul")), Some("Nabeul".to_owned()));
    }

    #[test]
    fn text_is_capped_at_the_budget_and_the_cap_counts_as_a_change() {
        // The second half of the control, and the half that was missing
        // entirely from the newest tools: a portal that returns a megabyte in
        // one field should not be able to spend the caller's whole context.
        let budget = Budget::preview();
        let cap = budget.max_text_chars;
        let mut clean = Sanitiser::new(budget);

        let long = "ب".repeat(cap * 3);
        let out = clean.text(&long);
        assert_eq!(out.chars().count(), cap, "capped at the budget");
        assert!(clean.changed(), "truncation is a change");
    }

    #[test]
    fn a_datastore_row_is_cleaned_in_its_keys_and_its_values() {
        // The shape `query_tabular_dataset` returns: column names and cell
        // values both come from the resource, and both were forwarded raw
        // until 2026-08-04.
        let mut clean = Sanitiser::default();
        let row: serde_json::Map<String, serde_json::Value> = serde_json::json!({
            "Gouvernorat\u{202e}": "Nabeul",
            "valeur": "12\u{202e}3",
            "count": 7,
            "flag": true,
            "missing": serde_json::Value::Null,
        })
        .as_object()
        .expect("an object")
        .clone();

        let out = clean.row(&row);
        assert!(out.contains_key("Gouvernorat"), "the key was cleaned");
        assert_eq!(out.get("valeur"), Some(&serde_json::json!("123")));
        // Non-strings are the data, not the text, and are untouched.
        assert_eq!(out.get("count"), Some(&serde_json::json!(7)));
        assert_eq!(out.get("flag"), Some(&serde_json::json!(true)));
        assert_eq!(out.get("missing"), Some(&serde_json::Value::Null));
        assert!(clean.changed());
    }

    #[test]
    fn a_clean_row_is_returned_unchanged_and_records_nothing() {
        let mut clean = Sanitiser::default();
        let row: serde_json::Map<String, serde_json::Value> =
            serde_json::json!({"Gouvernorat": "نابل", "valeur": 12.5})
                .as_object()
                .expect("an object")
                .clone();
        assert_eq!(clean.row(&row), row);
        assert!(!clean.changed());
    }

    #[test]
    fn nesting_past_the_depth_cap_is_dropped_rather_than_passed_through() {
        // A recursive walk over attacker-influenced JSON needs a floor. The
        // alternative to dropping is returning the sub-tree uncleaned, which
        // is the failure this type exists to prevent.
        let mut deep = serde_json::json!("leaf");
        for _ in 0..(Sanitiser::MAX_JSON_DEPTH + 5) {
            deep = serde_json::Value::Array(vec![deep]);
        }

        let mut clean = Sanitiser::default();
        let out = clean.json(&deep);
        assert!(clean.changed(), "hitting the cap is a change");

        // Walk down and confirm the bottom is `null`, not the original leaf.
        let mut cursor = &out;
        while let Some(inner) = cursor.as_array().and_then(|a| a.first()) {
            cursor = inner;
        }
        assert_eq!(cursor, &serde_json::Value::Null);
    }

    #[test]
    fn absorbing_a_branch_keeps_its_record() {
        // `list_climate_stations` reads seventeen stations concurrently, each
        // with its own sanitiser. A change on one branch has to reach the
        // caveat the caller sees.
        let mut main = Sanitiser::default();
        let mut branch = Sanitiser::default();
        drop(branch.text("dirty\u{202e}"));

        main.absorb(&branch);
        assert!(main.changed());

        // And a clean branch does not clear a dirty parent.
        let clean_branch = Sanitiser::default();
        main.absorb(&clean_branch);
        assert!(main.changed());
    }

    #[test]
    fn arabic_shaping_characters_survive() {
        // ZWNJ and ZWJ are meaningful in Arabic and Persian. Stripping them
        // would corrupt legitimate text, which is why the filter is a named
        // list rather than "anything unusual".
        let mut clean = Sanitiser::default();
        let shaped = "می\u{200c}رود";
        assert_eq!(clean.text(shaped), shaped);
        assert!(!clean.changed());
    }
}
