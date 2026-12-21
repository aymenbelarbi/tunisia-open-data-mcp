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

    /// Clean a portal-authored identifier — a dataset or resource id, a dataset's name —
    /// that a caller will pass back.
    ///
    /// Only hidden formatting and control characters are removed, and nothing is cut
    /// short. No real CKAN identifier contains one: an id is a UUID and a name is lowercase
    /// letters, digits, `-` and `_`. So a real identifier comes back unchanged, and works,
    /// while one a hostile portal forged comes back without what it was hiding, recorded as
    /// a change like any other (SEC-10). Identifiers were returned exactly as the portal
    /// wrote them, on the reasoning that a mangled one is a broken call: true of a real
    /// identifier, which this never mangles, and no defence for a forged one.
    #[must_use]
    pub fn identifier(&mut self, raw: &str) -> String {
        let out: String = raw
            .chars()
            .filter(|c| {
                !crate::is_hidden_format(*c) && !c.is_control() && !crate::is_unicode_line_break(*c)
            })
            .collect();
        self.changed |= out.len() != raw.len();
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
    ///
    /// Keys are cleaned like any other portal text, which means **two distinct columns can
    /// clean to the same name** — `"Total"` and `"Total\u{202E}"` both become `Total`.
    /// Collecting those into a map keeps whichever came last, so a column disappeared with
    /// nothing recording that it had been there. See `Self::without_losing_a_key`.
    #[must_use]
    pub fn row(
        &mut self,
        row: &serde_json::Map<String, serde_json::Value>,
    ) -> serde_json::Map<String, serde_json::Value> {
        let mut out = serde_json::Map::with_capacity(row.len());
        for (key, value) in row {
            let key = self.text(key);
            let key = Self::without_losing_a_key(key, &out);
            let value = self.json_at(value, 1);
            out.insert(key, value);
        }
        debug_assert_eq!(out.len(), row.len(), "a key was lost");
        out
    }

    /// A name not already in `out`, by suffixing ` (2)`, ` (3)` … if it is.
    ///
    /// # Why not just let the later one win
    ///
    /// Because the caller cannot tell that it did. Sanitising a key is lossy on purpose —
    /// removing a bidi override is the whole point — and two portal columns whose names
    /// differ only in the characters being removed are indistinguishable afterwards. The
    /// map keeps one, and the row that comes back has fewer columns than the row that went
    /// in, with no error, no caveat naming it, and nothing in the shape to notice.
    ///
    /// The suffix is deliberately ugly. It is not a name the portal chose, and a caller
    /// reading `Total (2)` should be able to tell that.
    fn without_losing_a_key(
        key: String,
        out: &serde_json::Map<String, serde_json::Value>,
    ) -> String {
        if !out.contains_key(&key) {
            return key;
        }
        // `out.len() + 1` candidates against at most `out.len()` occupied names, so one is
        // always free; the `unwrap_or` is unreachable and keeps the function total without
        // a panic. It degrades to the old behaviour rather than to a crash.
        (2..=out.len() + 2)
            .map(|n| format!("{key} ({n})"))
            .find(|candidate| !out.contains_key(candidate))
            .unwrap_or(key)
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
                // Same collision as `row`, and the same remedy: a nested object's keys are
                // portal text too, and cleaning two of them alike would drop one.
                let mut out = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    let k = self.text(k);
                    let k = Self::without_losing_a_key(k, &out);
                    let v = self.json_at(v, depth + 1);
                    out.insert(k, v);
                }
                serde_json::Value::Object(out)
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

    /// #319: an identifier is one line, so the two Unicode line breaks are dropped from it,
    /// and dropping them is recorded as a change.
    #[test]
    fn an_identifier_loses_the_unicode_line_breaks() {
        let mut clean = Sanitiser::new(Budget::default());
        assert_eq!(clean.identifier("abc\u{2028}def\u{2029}"), "abcdef");
        assert!(clean.changed());
    }

    /// Two columns that clean to one name are both kept.
    ///
    /// The keys of a DataStore row are portal text and go through `text()` like everything
    /// else, so a bidi override in one of them is removed — and then two distinct columns
    /// have the same name. Collected into a map, the later one won and the earlier one was
    /// gone: fewer columns out than in, no error, no caveat naming it, and nothing in the
    /// shape for a caller to notice.
    #[test]
    fn two_columns_that_sanitise_alike_do_not_become_one() {
        let mut row = serde_json::Map::new();
        row.insert("Total".to_owned(), serde_json::json!(1));
        row.insert("Total\u{202E}".to_owned(), serde_json::json!(2));
        assert_eq!(row.len(), 2, "the portal really did send two columns");

        let mut clean = Sanitiser::new(Budget::default());
        let out = clean.row(&row);

        assert_eq!(
            out.len(),
            2,
            "a column was dropped by cleaning its name: {out:?}"
        );
        let values: Vec<&serde_json::Value> = out.values().collect();
        assert!(
            values.contains(&&serde_json::json!(1)) && values.contains(&&serde_json::json!(2)),
            "both values must survive, whatever the names became: {out:?}"
        );
    }

    /// The suffix does not itself collide with a real column of that name.
    #[test]
    fn a_portal_column_already_called_total_2_is_not_overwritten_either() {
        let mut row = serde_json::Map::new();
        row.insert("Total".to_owned(), serde_json::json!(1));
        row.insert("Total (2)".to_owned(), serde_json::json!(2));
        row.insert("Total\u{202E}".to_owned(), serde_json::json!(3));

        let mut clean = Sanitiser::new(Budget::default());
        let out = clean.row(&row);
        assert_eq!(out.len(), 3, "{out:?}");
    }

    /// Nested objects are the same problem, and must not need their own answer.
    #[test]
    fn a_nested_object_keeps_both_of_two_keys_that_clean_alike() {
        let value = serde_json::json!({
            "outer": { "Total": 1, "Total\u{202E}": 2 }
        });
        let mut clean = Sanitiser::new(Budget::default());
        let out = clean.json(&value);
        let inner = out
            .get("outer")
            .and_then(serde_json::Value::as_object)
            .expect("outer stays an object");
        assert_eq!(inner.len(), 2, "{inner:?}");
    }

    /// Ordinary rows are untouched: no suffix appears where nothing collided.
    #[test]
    fn a_row_whose_names_are_already_distinct_gets_no_suffixes() {
        let mut row = serde_json::Map::new();
        row.insert("gouvernorat".to_owned(), serde_json::json!("Ariana"));
        row.insert("population".to_owned(), serde_json::json!(576_088));

        let mut clean = Sanitiser::new(Budget::default());
        let out = clean.row(&row);
        assert_eq!(out.len(), 2);
        assert!(out.contains_key("gouvernorat"), "{out:?}");
        assert!(out.contains_key("population"), "{out:?}");
    }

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
