//! How many rows a tool returns when the caller does not say.
//!
//! # The answer that was being re-decided ten times
//!
//! Every tool taking a `limit` wrote the same line with different numbers:
//!
//! ```text
//! let limit = args.limit.unwrap_or(50).clamp(1, 200) as usize;
//! ```
//!
//! Ten sites across seven files, six distinct literal pairs. The *literals*
//! should differ — a tool reading 929 monument rows and a tool describing 25
//! agridata schemas want different windows, and those numbers belong next to
//! the tool. The **arithmetic** should not be retyped, and neither should the
//! decision about what `limit: 0` means.
//!
//! This is the same shape as three defects already fixed in this project: the
//! accent fold copied three times with a bug in one, five envelope helpers of
//! which two forgot the source URL, and the sanitiser that five modules
//! skipped. Each was one answer re-decided per tool until it stopped agreeing
//! with itself.
//!
//! # `limit: 0` clamps to one, and that is deliberately preserved
//!
//! Not because it is obviously right — a caller sending `0` more likely means
//! "no limit" or made a mistake, and one row is a strange answer to either.
//! Because it is what all ten sites already did, and changing the behaviour of
//! ten tools while consolidating them would hide a semantic change inside a
//! refactor. The behaviour is now stated in one place and pinned by
//! [`tests::zero_clamps_to_one_rather_than_falling_back_to_the_default`], so
//! changing it later is a decision someone makes on purpose.

/// The row window a tool offers: what it returns unasked, and its ceiling.
///
/// ```
/// use tn_mcp_common::Window;
///
/// const SITES: Window = Window::new(50, 200);
/// assert_eq!(SITES.resolve(None), 50);        // unasked
/// assert_eq!(SITES.resolve(Some(10)), 10);    // asked, inside the window
/// assert_eq!(SITES.resolve(Some(9_999)), 200); // asked for more than exists
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    default: u32,
    max: u32,
}

impl Window {
    /// A window with `default` unasked and `max` as the ceiling.
    ///
    /// # Panics
    ///
    /// If `default` is outside `1..=max`, which would mean a tool's documented
    /// default is not a value it will actually return. `const` so this fires at
    /// compile time wherever the window is a constant — which is every current
    /// caller.
    #[must_use]
    pub const fn new(default: u32, max: u32) -> Self {
        assert!(
            default >= 1 && default <= max,
            "a tool's default must be a value it can actually return"
        );
        Self { default, max }
    }

    /// The window a caller gets, as `u32`.
    #[must_use]
    pub const fn resolve(self, requested: Option<u32>) -> u32 {
        match requested {
            None => self.default,
            Some(n) if n < 1 => 1,
            Some(n) if n > self.max => self.max,
            Some(n) => n,
        }
    }

    /// The window a caller gets, as `usize`.
    ///
    /// Eight of the ten call sites this replaced ended in `as usize`, and two
    /// did not. Offering both stops the cast being re-added by hand.
    #[must_use]
    pub fn resolve_usize(self, requested: Option<u32>) -> usize {
        self.resolve(requested) as usize
    }

    /// What this tool returns when the caller does not ask.
    #[must_use]
    pub const fn default_size(self) -> u32 {
        self.default
    }

    /// The most this tool will return.
    #[must_use]
    pub const fn max_size(self) -> u32 {
        self.max
    }

    /// Write this window into the schema of the argument it governs (TOOL-11).
    ///
    /// `minimum: 1`, `maximum`, and `default`: the numbers the code uses, from the
    /// constant the code uses, so the schema cannot state a limit the tool does not
    /// apply. Until M11 every one of these arguments advertised `minimum: 0`, no
    /// maximum and `default: null`, and the real bounds lived only in prose — so a
    /// client that validates, or a model that reads schemas rather than sentences,
    /// asked for a thousand rows and got five hundred without being told.
    ///
    /// This is the schema the tool is declared with. The one a client is shown leaves
    /// `minimum` and `maximum` out and states the range in the description, because a value
    /// outside it is answered and not refused ([`crate::surface::advertised`], #538).
    ///
    /// ```ignore
    /// /// Rows to return, 1–500. Defaults to 50.
    /// #[serde(default)]
    /// #[schemars(transform = ROWS.schema())]
    /// pub limit: Option<u32>,
    /// ```
    ///
    /// A function returning the transform rather than the window itself, because the
    /// attribute takes `&mut` of its expression, and of a `const` that is a lint.
    pub fn schema(self) -> impl FnMut(&mut schemars::Schema) {
        move |schema: &mut schemars::Schema| {
            schema.insert("minimum".to_owned(), 1.into());
            schema.insert("maximum".to_owned(), self.max.into());
            schema.insert("default".to_owned(), self.default.into());
        }
    }

    /// Whether a parameter description states this window.
    ///
    /// The description is what the model reads; the window is what the code
    /// does. Nothing makes them agree — the numbers are typed twice, once in a
    /// doc comment and once in a constant — so a tool that advertises
    /// `1–200, defaults to 50` while returning at most 100 is a plain drift
    /// bug, and an invisible one: the caller is told a limit that is not the
    /// limit.
    ///
    /// The check is deliberately loose. It asks whether both numbers appear in
    /// the text as whole numbers, not that the prose has any particular shape,
    /// because the descriptions are written for a reader and should stay free
    /// to be. It will not catch a description that names the right numbers in
    /// the wrong roles; it does catch every case where one of them was changed
    /// and the other was not, which is the failure that actually happens.
    #[must_use]
    pub fn is_stated_by(self, description: &str) -> bool {
        let numbers: Vec<u32> = description
            .split(|c: char| !c.is_ascii_digit())
            .filter(|run| !run.is_empty())
            .filter_map(|run| run.parse().ok())
            .collect();
        numbers.contains(&self.default) && numbers.contains(&self.max)
    }
}

/// The offset a caller passes to get the next page, or `None` at the end.
///
/// # Why the cast is `try_from` and not `as`
///
/// Three tools computed this and two of them wrote `(offset + returned) as u32`,
/// which wraps: a collection of more than `u32::MAX` rows would page back to a
/// small offset and loop forever. `tn-html-crawl`'s interior server had already
/// worked that out and written the saturating form. Nothing in this family
/// currently holds four billion rows, so neither version is reachable today —
/// which is exactly why the wrong one survived in two places, and why taking the
/// safe one costs nothing.
///
/// # Two sites deliberately do not use this
///
/// `tn-ckan-server`'s `discovery.rs` advances by the *pre-filter* page length,
/// because CKAN's `count` is of the unfiltered result and the rows this tool
/// drops still consumed offsets; it also guards on the page being non-empty, so
/// a portal that returns nothing while claiming more does not produce an
/// infinite pager. And `rows.rs`'s DataStore path has an `Option<u64>` total —
/// DataStore does not always report one — where absent must mean "no next page
/// offered", not "compute one from a zero".
///
/// # Examples
///
/// ```
/// use tn_mcp_common::next_offset;
///
/// assert_eq!(next_offset(0, 50, 200), Some(50));
/// assert_eq!(next_offset(150, 50, 200), None);   // exactly consumed
/// assert_eq!(next_offset(0, 0, 0), None);        // nothing to page through
/// ```
#[must_use]
pub fn next_offset(offset: usize, returned: usize, total: usize) -> Option<u32> {
    let consumed = offset.saturating_add(returned);
    (consumed < total).then(|| u32::try_from(consumed).unwrap_or(u32::MAX))
}

/// An `offset` at or past the end of the answer it pages through.
///
/// Refused rather than answered with nothing. An empty page reads as "this selection has
/// no data", which is a claim about the portal; an offset past the end is a fact about the
/// request, and `read_pdf_resource` already refused the same mistake for `from_page` with
/// the page count (TOOL-20 review, CORR-10). The message also says why a `next_offset` that
/// was valid on the previous call can be past the end now: every tool that pages rebuilds
/// its answer from the portal on each call, and the portal may return less.
///
/// Converts into a [`crate::ToolFailure`] of kind `invalid_arguments`, so a tool says `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "`offset` is {offset}, but this answer has {total} item(s), so no page starts there. \
     Start again from offset 0: the answer is rebuilt from the portal on every call, and \
     may be shorter than the one an earlier `next_offset` came from"
)]
pub struct PastTheEnd {
    /// The offset the caller sent.
    pub offset: usize,
    /// How many items the answer has, before paging.
    pub total: usize,
}

impl From<PastTheEnd> for crate::ToolFailure {
    fn from(past: PastTheEnd) -> Self {
        Self::invalid_arguments(past.to_string())
    }
}

/// Refuse an `offset` that starts no page of `total` items. Offset 0 always starts one,
/// even of an empty answer: that is a first call, and its emptiness is the answer.
///
/// # Errors
///
/// [`PastTheEnd`] when `offset > 0` and `offset >= total`.
///
/// # Examples
///
/// ```
/// use tn_mcp_common::check_offset;
///
/// assert!(check_offset(0, 0).is_ok());
/// assert!(check_offset(4, 5).is_ok());
/// assert!(check_offset(5, 5).is_err());
/// assert!(check_offset(1, 0).is_err());
/// ```
pub const fn check_offset(offset: usize, total: usize) -> Result<(), PastTheEnd> {
    if offset > 0 && offset >= total {
        Err(PastTheEnd { offset, total })
    } else {
        Ok(())
    }
}

/// The page of `items` that starts at `offset` and holds at most `limit`, refusing an
/// `offset` that starts no page (#154).
///
/// The one way a tool that holds its whole answer in memory cuts a window out of it, so
/// that the past-the-end rule of [`check_offset`] is written once: a tool that wrote
/// `.skip(offset).take(limit)` itself answered an offset past the end with an empty
/// success, where the others refused it. A conformance test fails on that spelling.
///
/// # Errors
///
/// [`PastTheEnd`] under the rule of [`check_offset`].
///
/// # Examples
///
/// ```
/// use tn_mcp_common::slice_page;
///
/// let items = [1, 2, 3, 4, 5];
/// assert_eq!(slice_page(&items, 3, 5).unwrap(), [4, 5]);
/// assert_eq!(slice_page(&items, 0, 2).unwrap(), [1, 2]);
/// assert!(slice_page(&items, 5, 2).is_err());
/// ```
pub fn slice_page<T>(items: &[T], offset: usize, limit: usize) -> Result<&[T], PastTheEnd> {
    check_offset(offset, items.len())?;
    let rest = items.get(offset..).unwrap_or_default();
    Ok(rest.get(..limit).unwrap_or(rest))
}

/// A schema transform for a row window: every cell is text, a number, a boolean or `null`.
///
/// For `#[schemars(transform = tn_mcp_common::cell_rows)]` on a
/// `Vec<Vec<serde_json::Value>>` whose cells `tn_tabular::mcp::cell_to_json` wrote: that
/// function writes nothing else. Left to the derive, the cell schema is a bare `true`,
/// which says "any value", and a client that maps tool schemas onto a stricter dialect
/// expects a schema object there (#516). A type list, not a union, as everywhere else in
/// these schemas.
pub fn cell_rows(schema: &mut schemars::Schema) {
    if let Some(serde_json::Value::Object(row)) = schema.get_mut("items") {
        row.insert(
            "items".to_owned(),
            serde_json::json!({ "type": ["string", "number", "boolean", "null"] }),
        );
    }
}

/// What a tool tells the model about one of its arguments.
///
/// The title and description schemars derived from the doc comment on
/// `property`, joined. Both halves, because schemars splits a doc comment at
/// its first blank line and puts the halves in different fields — so a guard
/// reading only `description` would miss the numbers in every doc comment that
/// has a second paragraph.
///
/// `None` when `T` has no such property — which, for a caller checking a
/// documented limit, means the field was renamed and the check is now looking
/// at nothing. A guard that passed in that case would be worse than no guard,
/// so this does not fall back to an empty string.
#[must_use]
pub fn documented<T: schemars::JsonSchema>(property: &str) -> Option<String> {
    let schema = schemars::schema_for!(T);
    let field = schema.as_value().get("properties")?.get(property)?;
    Some(
        ["title", "description"]
            .iter()
            .filter_map(|key| field.get(key).and_then(serde_json::Value::as_str))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const W: Window = Window::new(50, 200);

    /// #154: the one rule for every paged tool that holds its answer in memory.
    #[test]
    fn slice_page_follows_the_past_the_end_rule() {
        let items: Vec<u32> = (0..5).collect();
        assert_eq!(
            slice_page(&items, 4, 10).unwrap(),
            [4],
            "the last item starts a page"
        );
        assert!(slice_page(&items, 5, 10).is_err(), "at the end");
        assert!(slice_page(&items, 500, 10).is_err(), "far beyond");
        let none: [u32; 0] = [];
        assert!(
            slice_page(&none, 0, 10).unwrap().is_empty(),
            "an empty first page is the answer"
        );
        assert!(slice_page(&none, 1, 10).is_err());
        let refused = slice_page(&items, 9, 2).unwrap_err();
        assert_eq!((refused.offset, refused.total), (9, 5));
    }

    #[test]
    fn absent_yields_the_default() {
        assert_eq!(W.resolve(None), 50);
        assert_eq!(W.resolve_usize(None), 50);
    }

    #[test]
    fn a_request_inside_the_window_is_honoured_exactly() {
        for n in [1, 2, 49, 50, 51, 199, 200] {
            assert_eq!(W.resolve(Some(n)), n, "{n} is inside the window");
        }
    }

    #[test]
    fn a_request_beyond_the_ceiling_is_capped_rather_than_refused() {
        // Capping rather than erroring is what every site did, and it is right:
        // a caller asking for more than exists wants what exists, not a fault.
        assert_eq!(W.resolve(Some(201)), 200);
        assert_eq!(W.resolve(Some(u32::MAX)), 200);
    }

    #[test]
    fn zero_clamps_to_one_rather_than_falling_back_to_the_default() {
        // The behaviour of all ten sites this replaced, pinned rather than
        // quietly changed. See the module documentation: `0` arguably ought to
        // mean the default, and deciding that is a change to make on purpose
        // rather than inside a refactor.
        assert_eq!(W.resolve(Some(0)), 1);
        assert_ne!(W.resolve(Some(0)), W.resolve(None));
    }

    #[test]
    fn a_window_of_one_is_coherent() {
        const ONE: Window = Window::new(1, 1);
        assert_eq!(ONE.resolve(None), 1);
        assert_eq!(ONE.resolve(Some(0)), 1);
        assert_eq!(ONE.resolve(Some(99)), 1);
    }

    #[test]
    fn the_accessors_report_what_was_configured() {
        // Tool descriptions quote these numbers to the model. If they drifted
        // from the window, the description would advertise a limit the tool
        // does not have.
        assert_eq!(W.default_size(), 50);
        assert_eq!(W.max_size(), 200);
    }

    #[test]
    #[should_panic(expected = "a tool's default must be a value it can actually return")]
    fn a_default_above_the_ceiling_is_rejected() {
        // `Window::new(100, 50)` says "returns 100 by default, at most 50",
        // which is not a window. Caught at compile time for `const` callers.
        let _ = Window::new(100, 50);
    }

    #[test]
    #[should_panic(expected = "a tool's default must be a value it can actually return")]
    fn a_zero_default_is_rejected() {
        let _ = Window::new(0, 50);
    }

    #[test]
    fn a_description_naming_both_numbers_states_the_window() {
        assert!(W.is_stated_by("Rows to return, 1–200. Defaults to 50."));
        assert!(W.is_stated_by("At most 200; 50 unless you say otherwise."));
    }

    #[test]
    fn a_description_that_kept_the_old_ceiling_does_not() {
        // The drift this exists to catch: the constant was lowered, the doc
        // comment beside it was not, and the tool now advertises a limit it
        // will not honour.
        const NARROWED: Window = Window::new(50, 100);
        assert!(!NARROWED.is_stated_by("Rows to return, 1–200. Defaults to 50."));
    }

    #[test]
    fn a_number_is_not_matched_by_a_longer_one_containing_it() {
        // `5` must not be found inside `50`, or every guard passes vacuously.
        const FIVE: Window = Window::new(5, 200);
        assert!(!FIVE.is_stated_by("Rows to return, 1–200. Defaults to 50."));
        assert!(FIVE.is_stated_by("Rows to return, 1–200. Defaults to 5."));
    }

    #[derive(schemars::JsonSchema)]
    #[allow(dead_code)]
    struct Args {
        /// Rows to return, 1–200. Defaults to 50.
        ///
        /// A second paragraph, which schemars puts in a different field from
        /// the first — the reason `documented` reads both.
        limit: Option<u32>,
    }

    #[test]
    fn documented_reads_the_whole_doc_comment_not_just_its_tail() {
        let text = documented::<Args>("limit").expect("`limit` is a property of `Args`");
        assert!(text.contains("1–200"), "lost the first paragraph: {text}");
        assert!(text.contains("second paragraph"), "lost the rest: {text}");
        assert!(W.is_stated_by(&text));
    }

    #[derive(schemars::JsonSchema)]
    #[allow(dead_code)]
    struct Table {
        #[schemars(transform = cell_rows)]
        rows: Vec<Vec<serde_json::Value>>,
        untouched: Vec<Vec<serde_json::Value>>,
    }

    #[test]
    fn a_row_window_says_what_a_cell_is() {
        let schema = serde_json::to_value(schemars::schema_for!(Table)).expect("serialises");
        assert_eq!(
            schema.pointer("/properties/rows"),
            Some(&serde_json::json!({
                "type": "array",
                "items": {
                    "type": "array",
                    "items": { "type": ["string", "number", "boolean", "null"] }
                }
            })),
        );
        // What the derive writes without the transform, and the reason the transform exists.
        assert_eq!(
            schema.pointer("/properties/untouched/items/items"),
            Some(&serde_json::Value::Bool(true)),
        );
    }

    #[test]
    fn a_property_that_does_not_exist_yields_nothing_rather_than_nothing_to_check() {
        // A guard silently passing because the field it names was renamed would
        // be worse than no guard, so this is `None` and not an empty string.
        assert_eq!(documented::<Args>("offset"), None);
    }
}
