//! Observations, and the two operations that return them.
//!
//! # The request schema, and where it came from
//!
//! Not from guessing. Eight rounds of that produced nothing, because the portal
//! answers `Success` with an empty `<Series/>` for *any* `QueryMessage`: it
//! ignores children it does not recognise rather than rejecting them, so a
//! wrong schema and an empty result look identical.
//!
//! The portal documents its own API at `http://dataportal.ins.tn/en/Api`, and
//! the user guide points there. Transcribing that page took one request:
//!
//! ```xml
//! <QueryMessage SourceId='C_NSO'>
//!   <Period From='2000' To='2014' Frequency='Y|M'></Period>
//!   <DataWhere>
//!     <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element>27523489</Element></Dimension>
//!     <Dimension Id='RDS_DICT_REGIONS_NSO'><Element>0</Element></Dimension>
//!   </DataWhere>
//! </QueryMessage>
//! ```
//!
//! `SourceId` is an **attribute**, unlike `GetDimensionElements` where the
//! parameters are child elements. `Frequency` is a mask, not one value:
//! `'Y|M'`. Dates are `yyyy` for annual and `m.yyyy` for monthly data.
//!
//! # Absence has two meanings and one representation
//!
//! `GetData` returns `<Series State="Success"/>` — sixty-three bytes, no
//! `<Set>` elements — for *every* kind of nothing. Measured, all identical:
//!
//! | Request | `GetData` |
//! |---|---|
//! | Period outside the data range | `Success`, 0 sets |
//! | Element id that does not exist | `Success`, 0 sets |
//! | Element id that is a grouping node | `Success`, 0 sets |
//! | Cube id that does not exist | `Success`, 0 sets |
//!
//! The specification requires "empty cube" and "no data for this selection" to
//! be distinguishable, and `GetData` alone cannot do it. **`GetDataBorders`
//! can**: it reports `0..0` for a selection that has no data at all, and a real
//! range for one that does. So [`DataBorders::is_empty`] is what separates
//! *"widen your window"* from *"that selection does not exist"*, and
//! [`Series::interpret`] pairs the two into one answer.
//!
//! # An unknown dimension id returns the entire cube
//!
//! The sharpest edge here. A `<Dimension Id='…'>` the cube does not have is not
//! rejected — the constraint is silently dropped. Measured on `C_NSO`: one
//! mistyped dimension id turned a 15-observation request into **251,141
//! observations and 29 MB**.
//!
//! That is a typo away at all times, so [`Selection::validate_against`] refuses
//! a dimension id the cube does not declare, before the request is sent. The
//! check is not defensive programming for its own sake: without it the failure
//! mode is a multi-megabyte response that a model then tries to read.
//!
//! # Attribution is not in the response
//!
//! `GetData` carries no `SOURCES`, `METHODOLOGY`, `TIMESTAMP` or `COMMENT` —
//! only the dimension coordinates and `UNITS`. Confirmed by probing for each.
//!
//! So the spec's *"no observation payload without source attribution"* cannot
//! be satisfied from a `GetData` response alone. It is satisfied instead from
//! the indicator element's own metadata, which is fetched before any
//! observation and is therefore available as a required field rather than a
//! remembered step. See [`crate::Attribution`].

use std::collections::BTreeMap;

use quick_xml::events::Event;

use crate::error::InsError;
use crate::xml::reject_dtd;

/// How often a value is measured.
///
/// The portal prefixes every period with one of these, `YEARS:2000`. Only
/// `YEARS` has been observed on this portal. The API page says the service
/// "currently provides annual and monthly data". Another tag is preserved
/// verbatim rather than guessed at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    /// `YEARS:2000`.
    Annual,
    /// `MONTHS:…`. Documented by the portal; not yet observed here. Pinned only by
    /// hand-built fixtures (`getdata_monthly_handbuilt.xml`, #263).
    Monthly,
    /// `QUARTERS:n.yyyy`, `n` from 1 to 4.
    ///
    /// Reconnaissance-required: not verified by this project. This project has never
    /// observed the form. It is assumed from the two forms it recorded, `YEARS:yyyy` and
    /// `MONTHS:m.yyyy`, and is pinned here only by a hand-built fixture
    /// (`getdata_quarterly_handbuilt.xml`).
    Quarterly,
    /// Anything else, kept as sent.
    ///
    /// A variant rather than an error: a frequency we have not seen is a reason
    /// to report the label unparsed, not to drop an observation the portal was
    /// willing to give.
    Other(String),
}

impl Frequency {
    /// The word an argument or a sentence uses for this grain; another tag as sent.
    pub(crate) fn word(&self) -> &str {
        match self {
            Self::Annual => "annual",
            Self::Quarterly => "quarterly",
            Self::Monthly => "monthly",
            Self::Other(tag) => tag,
        }
    }

    fn parse(tag: &str) -> Self {
        match tag {
            "YEARS" => Self::Annual,
            "MONTHS" => Self::Monthly,
            "QUARTERS" => Self::Quarterly,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// When an observation was measured.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Period {
    /// How often, from the prefix.
    pub frequency: Frequency,
    /// The period itself — `2000` for annual data.
    pub label: String,
    /// Exactly as the portal wrote it, `YEARS:2000`.
    ///
    /// Kept because the parsed halves are a convenience and this is the fact.
    pub raw: String,
}

impl Period {
    /// Split `YEARS:2000` into its parts.
    ///
    /// A period with no separator keeps the whole string as its label and an
    /// `Other("")` frequency, rather than failing: the value is still real.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.split_once(':') {
            Some((tag, label)) => Self {
                frequency: Frequency::parse(tag),
                label: label.to_owned(),
                raw: raw.to_owned(),
            },
            None => Self {
                frequency: Frequency::Other(String::new()),
                label: raw.to_owned(),
                raw: raw.to_owned(),
            },
        }
    }
}

/// One measured value.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Observation {
    /// When.
    pub period: Period,
    /// Which cell: dimension id to element key, e.g.
    /// `RDS_DICT_INDICATORS_NSO` to `27523489`.
    ///
    /// A map rather than named fields, because the dimensions differ per cube
    /// and hard-coding `C_NSO`'s three would make this type portal-specific.
    pub coordinates: BTreeMap<String, String>,
    /// The value, when it parses as a number.
    pub value: Option<f64>,
    /// The value exactly as sent — `9031580.0000000000`.
    ///
    /// Kept alongside the parsed number because the portal's own formatting
    /// carries its notion of precision, and because a value that fails to parse
    /// must still be reportable rather than silently dropped.
    pub raw_value: String,
}

/// A `GetData` response.
#[derive(Debug, Clone, Default, serde::Serialize, schemars::JsonSchema)]
pub struct Series {
    /// Every value returned, in the order the portal sent them.
    pub observations: Vec<Observation>,
}

impl Series {
    /// How many values.
    #[must_use]
    pub fn len(&self) -> usize {
        self.observations.len()
    }

    /// Whether the portal returned nothing.
    ///
    /// On its own this does **not** mean the selection is wrong — see the
    /// module documentation and [`Self::interpret`].
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.observations.is_empty()
    }

    /// The grains present, each once: annual, quarterly, monthly, then other tags.
    #[must_use]
    pub fn frequencies(&self) -> Vec<Frequency> {
        let mut seen: Vec<Frequency> = Vec::new();
        for observation in &self.observations {
            if !seen.contains(&observation.period.frequency) {
                seen.push(observation.period.frequency.clone());
            }
        }
        seen.sort_by_key(|frequency| match frequency {
            Frequency::Annual => (0, String::new()),
            Frequency::Quarterly => (1, String::new()),
            Frequency::Monthly => (2, String::new()),
            Frequency::Other(tag) => (3, tag.clone()),
        });
        seen
    }

    /// Every distinct dimension seen across the observations.
    #[must_use]
    pub fn dimensions(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = self
            .observations
            .iter()
            .flat_map(|o| o.coordinates.keys().map(String::as_str))
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen
    }

    /// What an empty result means, given what the borders say.
    ///
    /// The one place the two operations are combined, so no caller has to
    /// remember that `GetData` cannot answer this by itself.
    #[must_use]
    pub fn interpret(&self, borders: &DataBorders) -> Outcome {
        if !self.is_empty() {
            return Outcome::Data;
        }
        if borders.is_empty() {
            Outcome::NoSuchSelection
        } else {
            Outcome::OutsideRange {
                available_from: borders.start,
                available_to: borders.finish,
            }
        }
    }
}

/// What came back that the request did not ask for (#261).
///
/// The portal drops a constraint it does not understand, so a response can hold
/// coordinates or periods outside the selection. Nothing here rejects them: the
/// caller is told, and the observations stay as the portal sent them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestMismatch {
    /// Per constrained dimension, the element keys returned that were not requested.
    pub unexpected: BTreeMap<String, std::collections::BTreeSet<String>>,
    /// Period labels returned outside the requested window.
    pub periods_outside_window: std::collections::BTreeSet<String>,
    /// How many observations carry at least one of the above.
    pub observations: usize,
}

impl RequestMismatch {
    /// Whether the response stayed inside the request.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.observations == 0
    }
}

impl Series {
    /// Compare every observation with the selection and window that were sent.
    ///
    /// A coordinate is compared only for a dimension the selection constrained and only
    /// when the observation carries it; a period only when a year can be read from its
    /// label ([`label_year`]), against the window's years.
    #[must_use]
    pub fn compare_with_request(
        &self,
        selection: &Selection,
        window: Option<(i64, i64)>,
    ) -> RequestMismatch {
        let mut mismatch = RequestMismatch::default();
        for observation in &self.observations {
            let mut outside = false;
            for (dimension, wanted) in &selection.dimensions {
                if let Some(element) = observation.coordinates.get(dimension)
                    && !wanted.contains(element)
                {
                    mismatch
                        .unexpected
                        .entry(dimension.clone())
                        .or_default()
                        .insert(element.clone());
                    outside = true;
                }
            }
            if let Some((from, to)) = window
                && let Some(year) = label_year(&observation.period.label)
                && (i64::from(year) < from || i64::from(year) > to)
            {
                mismatch
                    .periods_outside_window
                    .insert(observation.period.label.clone());
                outside = true;
            }
            if outside {
                mismatch.observations += 1;
            }
        }
        mismatch
    }
}

/// Why a `GetData` request produced what it produced.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// INS returned values for the selection, or, with `availability_only`, reports data
    /// for it. With `frequency`, the answer can still hold no value: none of the grain asked
    /// for, or, for `quarterly`, none returned at all although INS reports data for the
    /// selection. A caveat then says so.
    Data,
    /// The selection has data, but not in the requested window.
    ///
    /// Actionable: the caller should widen the period. With `frequency: quarterly` the range
    /// can be that of the quarters returned, and the years asked for can fall in a gap
    /// inside it.
    OutsideRange {
        /// First period with data.
        available_from: i64,
        /// Last period with data.
        available_to: i64,
    },
    /// The selection has no data at all — a wrong element, a grouping node, or
    /// a cube that does not exist.
    ///
    /// Not actionable by widening the window, which is precisely why it must
    /// not be reported as [`Self::OutsideRange`].
    NoSuchSelection,
}

/// A `GetDataBorders` response: the period a selection covers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct DataBorders {
    /// Year of the first period with data.
    pub start: i64,
    /// Year of the last period with data.
    pub finish: i64,
    /// The first period exactly as the portal wrote it: `2000`, or `m.yyyy` for a monthly
    /// cube. `start` is the year read from it.
    pub start_raw: String,
    /// The last period exactly as the portal wrote it.
    pub finish_raw: String,
}

/// The year in a borders value: a plain integer, or the year of an `m.yyyy` label.
fn border_year(raw: &str) -> Option<i64> {
    raw.parse().ok().or_else(|| label_year(raw).map(i64::from))
}

impl DataBorders {
    /// Whether the selection has no data at all.
    ///
    /// The portal signals this as `0..0` rather than as an error or an empty
    /// document. Measured against a nonexistent element id, a grouping node and
    /// a nonexistent cube — all three return `<Start>0</Start><Finish>0</Finish>`.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.start == 0 && self.finish == 0
    }
}

/// Parse a `<Series>` document.
///
/// # Errors
///
/// - [`InsError::DtdRefused`] if the document declares a DTD.
/// - [`InsError::PortalStatus`] if `State` is not `Success` — `IncorrectRequest`
///   is what a `QueryMessage` with no `DataWhere` gets.
/// - [`InsError::Malformed`] if the XML does not parse.
pub fn parse_series(xml: &str) -> Result<Series, InsError> {
    reject_dtd(xml, "GetData")?;
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut series = Series::default();
    let mut pending: Option<Observation> = None;
    let mut text = String::new();
    let mut root_seen = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == "Series" => {
                let state = crate::xml::attr(&e, "State");
                crate::xml::check_status(&state, "GetData")?;
                root_seen = true;
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == "Series" => {
                // `<Series State="Success"/>` — a well-formed nothing.
                let state = crate::xml::attr(&e, "State");
                crate::xml::check_status(&state, "GetData")?;
                return Ok(series);
            }
            Ok(Event::Start(e)) if e.name().as_ref() == "Set" => {
                pending = Some(observation_from(&e));
                text.clear();
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == "Set" => {
                // A `<Set/>` with no text is a coordinate with no value: kept,
                // with `value: None`, because "the portal listed this cell and
                // gave nothing" is different from "this cell was not mentioned".
                series.observations.push(observation_from(&e));
            }
            Ok(Event::Text(t)) if pending.is_some() => {
                text.push_str(&t.xml10_content());
            }
            Ok(Event::End(e)) if e.name().as_ref() == "Set" => {
                if let Some(mut observation) = pending.take() {
                    observation.raw_value = text.trim().to_owned();
                    // The shared grammar (#314): finite only, so `NaN`, `inf` and `infinity`
                    // (which Rust's own parser accepts, and which serde writes as `null`, so
                    // the value and its text both vanished: review CORR-02) are no value; a
                    // comma decimal and space-grouped thousands read; an ambiguous `1,234`
                    // is no value rather than 1.234. No value means `raw_value` carries what
                    // the portal sent.
                    observation.value = tn_mcp_common::number::parse_number(&observation.raw_value);
                    series.observations.push(observation);
                }
                text.clear();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => {
                return Err(InsError::Malformed {
                    operation: "GetData",
                    detail: e.to_string(),
                });
            }
        }
    }

    crate::xml::require_root(root_seen, "Series", "GetData")?;
    Ok(series)
}

/// Read a `<Set>`'s attributes into coordinates.
///
/// `Period` is lifted out; every other attribute is a dimension coordinate.
/// Treating them positionally would break the moment a cube declares its
/// dimensions in a different order, which is not something we control.
fn observation_from(event: &quick_xml::events::BytesStart<'_>) -> Observation {
    let mut coordinates = BTreeMap::new();
    let mut period = Period::parse("");

    for attribute in event.attributes().flatten() {
        let key = attribute.key.as_ref().to_owned();
        let raw = &attribute.value;
        let value = quick_xml::escape::unescape(raw)
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_else(|_| raw.to_string());

        if key == "Period" {
            period = Period::parse(&value);
        } else {
            coordinates.insert(key, value);
        }
    }

    Observation {
        period,
        coordinates,
        value: None,
        raw_value: String::new(),
    }
}

/// Parse a `<Borders>` document.
///
/// # Errors
///
/// As [`parse_series`], except that this document reports its status in
/// `Status` rather than `State` — a difference in the portal, not a typo here.
pub fn parse_borders(xml: &str) -> Result<DataBorders, InsError> {
    reject_dtd(xml, "GetDataBorders")?;
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut start: Option<String> = None;
    let mut finish: Option<String> = None;
    let mut field: Option<&'static str> = None;
    let mut root_seen = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.name().as_ref() {
                "Borders" => {
                    // `Status`, not `State`. `GetData` uses the other one.
                    let status = crate::xml::attr(&e, "Status");
                    crate::xml::check_status(&status, "GetDataBorders")?;
                    root_seen = true;
                }
                "Start" => field = Some("start"),
                "Finish" => field = Some("finish"),
                _ => {}
            },
            Ok(Event::Text(t)) => {
                if let Some(which) = field.take() {
                    let text = t.xml10_content().trim().to_owned();
                    if which == "start" {
                        start = Some(text);
                    } else {
                        finish = Some(text);
                    }
                }
            }
            Ok(Event::End(_)) => field = None,
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => {
                return Err(InsError::Malformed {
                    operation: "GetDataBorders",
                    detail: e.to_string(),
                });
            }
        }
    }

    // Before the Start/Finish check, not after: a document with neither is far more
    // likely to be one that never had a <Borders> root than a <Borders> missing its
    // numbers, and "no <Start>/<Finish> pair" would send an operator looking at the wrong
    // half of the response.
    crate::xml::require_root(root_seen, "Borders", "GetDataBorders")?;

    match (start, finish) {
        (Some(start_raw), Some(finish_raw)) => {
            // The text is kept as sent. A value that reads as neither form is refused with
            // that text, not dropped: the borders say what exists, and a guess would not.
            let years = (border_year(&start_raw), border_year(&finish_raw));
            let (Some(start), Some(finish)) = years else {
                return Err(InsError::Malformed {
                    operation: "GetDataBorders",
                    detail: format!(
                        "<Start> `{start_raw}` and <Finish> `{finish_raw}` are not both a year \
                         (`yyyy`) or a month and year (`m.yyyy`)"
                    ),
                });
            };
            Ok(DataBorders {
                start,
                finish,
                start_raw,
                finish_raw,
            })
        }
        _ => Err(InsError::Malformed {
            operation: "GetDataBorders",
            detail: "response carried no <Start>/<Finish> pair".to_owned(),
        }),
    }
}

/// What to ask for: one cube, and one or more elements per dimension.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    /// Cube id, e.g. `C_NSO`.
    pub cube: String,
    /// Dimension id to the element keys wanted from it.
    pub dimensions: BTreeMap<String, Vec<String>>,
}

impl Selection {
    /// A selection over one cube.
    #[must_use]
    pub fn new(cube: impl Into<String>) -> Self {
        Self {
            cube: cube.into(),
            dimensions: BTreeMap::new(),
        }
    }

    /// Constrain one dimension to one element.
    #[must_use]
    pub fn with(mut self, dimension: impl Into<String>, element: impl Into<String>) -> Self {
        self.dimensions
            .entry(dimension.into())
            .or_default()
            .push(element.into());
        self
    }

    /// Refuse dimension ids the cube does not declare.
    ///
    /// **This is a safety check, not tidiness.** An unrecognised
    /// `<Dimension Id>` is not rejected by the portal — the constraint is
    /// silently dropped and the whole cube comes back. Measured on `C_NSO`:
    /// one mistyped dimension id turned a 15-observation request into 251,141
    /// observations and 29 MB, with `State="Success"` throughout.
    ///
    /// # Errors
    ///
    /// [`InsError::NotFound`] naming the dimension, and listing what the cube
    /// does have — a caller who mistyped one id should not have to go and look
    /// the others up.
    pub fn validate_against(&self, available: &[String]) -> Result<(), InsError> {
        for id in self.dimensions.keys() {
            if !available.iter().any(|a| a == id) {
                return Err(InsError::NotFound {
                    kind: "dimension",
                    query: format!(
                        "{id} is not a dimension of {}. Sending it anyway would drop \
                         the filter and return the entire cube",
                        self.cube
                    ),
                    // The cube's real dimensions, so a mistyped id does not
                    // cost a round trip to find out what was meant.
                    suggestions: available.to_vec(),
                });
            }
        }
        Ok(())
    }

    /// The `<DataWhere>` block.
    #[must_use]
    pub fn data_where(&self) -> String {
        let mut out = String::from("<DataWhere>");
        for (dimension, elements) in &self.dimensions {
            out.push_str(&format!("<Dimension Id='{}'>", escape(dimension)));
            for element in elements {
                out.push_str(&format!("<Element>{}</Element>", escape(element)));
            }
            out.push_str("</Dimension>");
        }
        out.push_str("</DataWhere>");
        out
    }

    /// A `GetData` request body.
    ///
    /// `period` is `(from, to)` in the portal's format: `yyyy` for annual data,
    /// `m.yyyy` for monthly. Omitting it asks for everything the selection has.
    #[must_use]
    pub fn get_data_request(&self, period: Option<(&str, &str)>) -> String {
        let period = period.map_or_else(String::new, |(from, to)| {
            // `Y|M` is a mask, as the portal's own example writes it. Asking for
            // `Y` alone would return nothing for a monthly cube, which looks
            // exactly like a wrong selection.
            format!(
                "<Period From='{}' To='{}' Frequency='Y|M'></Period>",
                escape(from),
                escape(to)
            )
        });
        format!(
            "<QueryMessage SourceId='{}'>{period}{}</QueryMessage>",
            escape(&self.cube),
            self.data_where()
        )
    }

    /// A `GetDataBorders` request body. Never carries a period — the period is
    /// what it reports.
    #[must_use]
    pub fn get_data_borders_request(&self) -> String {
        format!(
            "<QueryMessage SourceId='{}'>{}</QueryMessage>",
            escape(&self.cube),
            self.data_where()
        )
    }
}

/// Escape a value for use in single-quoted XML attributes and in text.
///
/// Ids come from tool arguments, so they are untrusted even though they look
/// like identifiers. Interpolating one unescaped would let a caller close the
/// attribute and write their own elements into the request.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// A document that never mentions `<Series>` is a failure, not an empty series.
    ///
    /// This returned `Ok` with zero observations. The portal answers HTTP 200 for
    /// failures, so a `<Fault>` body, an HTML error page that happens to parse, or a
    /// renamed root all arrived here — and came back out as a statistics tool reporting
    /// that an indicator has no data. That is a claim about Tunisia, not a parse result.
    #[test]
    fn a_response_without_a_series_root_is_refused_rather_than_read_as_no_data() {
        for body in [
            r"<Fault><Reason>service unavailable</Reason></Fault>",
            r"<html><body>Maintenance</body></html>",
            r#"<Serie State="Success"><Set Period="2020">4</Set></Serie>"#,
        ] {
            let err = parse_series(body).expect_err(&format!("accepted: {body}"));
            assert!(
                matches!(
                    err,
                    InsError::Malformed {
                        operation: "GetData",
                        ..
                    }
                ),
                "{body} gave {err:?}"
            );
        }
    }

    /// The empty answer that *is* legitimate still goes through.
    ///
    /// Guarding the above with "anything with no observations is an error" would refuse
    /// `<Series State="Success"/>`, which the portal really does send for a coordinate
    /// that has no data. The distinction is whether the portal said so.
    #[test]
    fn a_series_root_that_is_genuinely_empty_is_still_accepted() {
        let series = parse_series(r#"<Series State="Success"/>"#).expect("well-formed nothing");
        assert!(series.observations.is_empty());
        let series =
            parse_series(r#"<Series State="Success"></Series>"#).expect("well-formed nothing");
        assert!(series.observations.is_empty());
    }

    /// `parse_borders` failed for the right reason only by accident.
    ///
    /// A missing `<Borders>` root also means no `<Start>`/`<Finish>`, so it errored — with
    /// a message sending an operator to look for two numbers inside an element that was
    /// never there.
    #[test]
    fn a_response_without_a_borders_root_says_that_is_what_is_missing() {
        let err = parse_borders(r"<Fault><Reason>down</Reason></Fault>").expect_err("accepted");
        let InsError::Malformed { detail, .. } = &err else {
            panic!("got {err:?}");
        };
        assert!(
            detail.contains("<Borders>"),
            "the message should name the element that is missing, not its children: {detail}"
        );
    }

    const SERIES: &str = include_str!("../../../fixtures/ins/getdata_series.xml");
    const EMPTY: &str = include_str!("../../../fixtures/ins/getdata_empty.xml");
    const INCORRECT: &str = include_str!("../../../fixtures/ins/getdata_incorrect_request.xml");
    const BORDERS: &str = include_str!("../../../fixtures/ins/getdataborders_range.xml");
    const BORDERS_NONE: &str = include_str!("../../../fixtures/ins/getdataborders_none.xml");

    // ------------------------------------------------------------- series

    #[test]
    fn the_recorded_series_parses_into_fifteen_annual_observations() {
        let series = parse_series(SERIES).expect("the recorded response parses");
        assert_eq!(series.len(), 15, "2000..2014 inclusive");
        assert!(!series.is_empty());

        let first = series.observations.first().expect("first");
        assert_eq!(first.period.frequency, Frequency::Annual);
        assert_eq!(first.period.label, "2000");
        assert_eq!(first.period.raw, "YEARS:2000");
    }

    #[test]
    fn values_are_parsed_but_the_portals_own_formatting_is_kept() {
        // The portal sends `9031580.0000000000`. The number is what a caller
        // computes with; the string is what it actually said, including its
        // notion of precision.
        let series = parse_series(SERIES).unwrap();
        let first = series.observations.first().unwrap();
        assert_eq!(first.raw_value, "9031580.0000000000");
        assert!((first.value.unwrap() - 9_031_580.0).abs() < f64::EPSILON);
    }

    #[test]
    fn coordinates_are_keyed_by_dimension_id_not_by_position() {
        // Cubes declare their dimensions in whatever order they like, and we do
        // not control that order.
        let series = parse_series(SERIES).unwrap();
        let first = series.observations.first().unwrap();
        assert_eq!(
            first
                .coordinates
                .get("RDS_DICT_INDICATORS_NSO")
                .map(String::as_str),
            Some("27523489")
        );
        assert_eq!(
            first
                .coordinates
                .get("RDS_DICT_REGIONS_NSO")
                .map(String::as_str),
            Some("0")
        );
        assert_eq!(
            first.coordinates.get("UNITS").map(String::as_str),
            Some("1")
        );
        // `Period` is lifted out rather than left among the coordinates.
        assert!(!first.coordinates.contains_key("Period"));
    }

    #[test]
    fn the_years_run_continuously_across_the_borders_range() {
        let series = parse_series(SERIES).unwrap();
        let years: Vec<&str> = series
            .observations
            .iter()
            .map(|o| o.period.label.as_str())
            .collect();
        assert_eq!(years.first(), Some(&"2000"));
        assert_eq!(years.last(), Some(&"2014"));
        assert_eq!(years.len(), 15);
    }

    #[test]
    fn the_dimensions_of_a_series_are_discoverable() {
        let series = parse_series(SERIES).unwrap();
        assert_eq!(
            series.dimensions(),
            ["RDS_DICT_INDICATORS_NSO", "RDS_DICT_REGIONS_NSO", "UNITS"]
        );
    }

    // -------------------------------------------------------------- empty

    #[test]
    fn an_empty_series_parses_rather_than_failing() {
        // `<Series State="Success"/>` is a well-formed answer meaning nothing,
        // and treating it as a parse error would turn "no data" into "broken".
        let series = parse_series(EMPTY).expect("empty is still success");
        assert!(series.is_empty());
        assert_eq!(series.len(), 0);
    }

    #[test]
    fn an_incorrect_request_is_an_error_not_an_empty_result() {
        // The one case the portal does reject: a QueryMessage with no
        // DataWhere. Reporting it as "no data" would send a caller looking for
        // data that was never asked for.
        let err = parse_series(INCORRECT).unwrap_err();
        assert!(
            matches!(err, InsError::PortalStatus { .. }),
            "expected a status error, got {err}"
        );
        assert!(err.to_string().contains("IncorrectRequest"), "{err}");
    }

    // ------------------------------------------------------------ borders

    #[test]
    fn borders_report_the_available_range() {
        let borders = parse_borders(BORDERS).expect("recorded borders parse");
        assert_eq!(borders.start, 2000);
        assert_eq!(borders.finish, 2014);
        assert!(!borders.is_empty());
    }

    #[test]
    fn borders_of_zero_mean_the_selection_has_no_data_at_all() {
        // Measured against a nonexistent element, a grouping node and a
        // nonexistent cube — all three answer 0..0.
        let borders = parse_borders(BORDERS_NONE).expect("recorded borders parse");
        assert_eq!(borders.start, 0);
        assert_eq!(borders.finish, 0);
        assert!(borders.is_empty());
    }

    // --------------------------------------------------------- the answer

    #[test]
    fn the_two_kinds_of_nothing_are_told_apart() {
        // The deliverable this module exists for. `GetData` returns exactly the
        // same 63 bytes for both, so the distinction can only come from pairing
        // it with the borders.
        let empty = parse_series(EMPTY).unwrap();

        let has_range = parse_borders(BORDERS).unwrap();
        assert_eq!(
            empty.interpret(&has_range),
            Outcome::OutsideRange {
                available_from: 2000,
                available_to: 2014
            },
            "data exists, just not in the requested window — widen it"
        );

        let no_range = parse_borders(BORDERS_NONE).unwrap();
        assert_eq!(
            empty.interpret(&no_range),
            Outcome::NoSuchSelection,
            "no data at any period — widening will not help"
        );
    }

    #[test]
    fn a_non_empty_series_is_data_whatever_the_borders_say() {
        let series = parse_series(SERIES).unwrap();
        let borders = parse_borders(BORDERS).unwrap();
        assert_eq!(series.interpret(&borders), Outcome::Data);
    }

    // ----------------------------------------------------- request shape

    #[test]
    fn the_request_matches_the_recorded_one() {
        // The fixture is the request that produced `getdata_series.xml`, so
        // this asserts the builder still generates what the portal answered.
        let recorded = include_str!("../../../fixtures/ins/getdata_series.request.xml");
        let built = Selection::new("C_NSO")
            .with("RDS_DICT_INDICATORS_NSO", "27523489")
            .with("RDS_DICT_REGIONS_NSO", "0")
            .get_data_request(Some(("2000", "2014")));
        assert_eq!(built, recorded.trim());
    }

    #[test]
    fn the_borders_request_matches_the_recorded_one() {
        let recorded = include_str!("../../../fixtures/ins/getdataborders_range.request.xml");
        let built = Selection::new("C_NSO")
            .with("RDS_DICT_INDICATORS_NSO", "27523489")
            .with("RDS_DICT_REGIONS_NSO", "0")
            .get_data_borders_request();
        assert_eq!(built, recorded.trim());
    }

    #[test]
    fn several_elements_of_one_dimension_are_listed_together() {
        // The portal's own example does this for RDS_DICT_FT_PRODUCTS.
        let request = Selection::new("C_NSO")
            .with("RDS_DICT_REGIONS_NSO", "11")
            .with("RDS_DICT_REGIONS_NSO", "12")
            .get_data_request(None);
        assert!(
            request.contains(
                "<Dimension Id='RDS_DICT_REGIONS_NSO'><Element>11</Element><Element>12</Element></Dimension>"
            ),
            "{request}"
        );
        assert!(!request.contains("<Period"), "no period was asked for");
    }

    #[test]
    fn the_frequency_is_a_mask_not_a_single_value() {
        // `Y` alone returns nothing for a monthly cube, which looks exactly
        // like a wrong selection — the failure this project keeps hitting.
        let request = Selection::new("C_NSO").get_data_request(Some(("2000", "2014")));
        assert!(request.contains("Frequency='Y|M'"), "{request}");
    }

    // -------------------------------------------------------- the footgun

    #[test]
    fn an_unknown_dimension_id_is_refused_before_the_request_is_sent() {
        // The sharpest edge on this portal: it does not reject an unknown
        // dimension id, it drops the constraint. One typo on C_NSO returned
        // 251,141 observations and 29 MB with State="Success".
        let available = vec![
            "RDS_DICT_INDICATORS_NSO".to_owned(),
            "RDS_DICT_REGIONS_NSO".to_owned(),
            "UNITS".to_owned(),
        ];
        let err = Selection::new("C_NSO")
            .with("RDS_DICT_INDICATORS_NSO", "27523489")
            .with("RDS_DICT_NOPE", "1")
            .validate_against(&available)
            .unwrap_err();

        assert!(matches!(err, InsError::NotFound { .. }), "{err}");
        let message = err.to_string();
        assert!(message.contains("RDS_DICT_NOPE"), "{message}");
        // And it lists what the cube does have, so a mistyped id does not cost
        // a second round trip to find out.
        assert!(message.contains("RDS_DICT_REGIONS_NSO"), "{message}");
        assert!(message.contains("entire cube"), "{message}");
    }

    #[test]
    fn a_valid_selection_passes_validation() {
        let available = vec![
            "RDS_DICT_INDICATORS_NSO".to_owned(),
            "RDS_DICT_REGIONS_NSO".to_owned(),
        ];
        assert!(
            Selection::new("C_NSO")
                .with("RDS_DICT_INDICATORS_NSO", "27523489")
                .validate_against(&available)
                .is_ok()
        );
    }

    #[test]
    fn ids_are_escaped_so_a_caller_cannot_write_their_own_request() {
        // Ids arrive as tool arguments. One that closes the attribute could
        // otherwise append elements of its own.
        let request = Selection::new("C_NSO'><Evil/><X SourceId='y")
            .with("D", "1'><Element>2")
            .get_data_request(None);
        assert!(!request.contains("<Evil/>"), "{request}");
        assert!(request.contains("&apos;"), "{request}");
    }

    // ------------------------------------------------------------- hostile

    #[test]
    fn a_dtd_is_refused_in_both_parsers() {
        let bomb =
            r#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><Series State="Success"/>"#;
        assert!(matches!(
            parse_series(bomb),
            Err(InsError::DtdRefused { .. })
        ));
        let bomb =
            r#"<!DOCTYPE x><Borders Status="Success"><Start>1</Start><Finish>2</Finish></Borders>"#;
        assert!(matches!(
            parse_borders(bomb),
            Err(InsError::DtdRefused { .. })
        ));
    }

    #[test]
    fn a_set_with_no_value_is_kept_rather_than_dropped() {
        // "The portal listed this cell and gave nothing" is a different fact
        // from "this cell was not mentioned", and only one of them is missing
        // data.
        let xml = r#"<Series State="Success"><Set Period="YEARS:2001" D="1"/></Series>"#;
        let series = parse_series(xml).unwrap();
        assert_eq!(series.len(), 1);
        let only = series.observations.first().unwrap();
        assert_eq!(only.value, None);
        assert_eq!(only.raw_value, "");
        assert_eq!(only.period.label, "2001");
    }

    #[test]
    fn a_non_numeric_value_is_reported_rather_than_dropped() {
        let xml = r#"<Series State="Success"><Set Period="YEARS:2001" D="1">n/a</Set></Series>"#;
        let series = parse_series(xml).unwrap();
        let only = series.observations.first().unwrap();
        assert_eq!(only.value, None);
        assert_eq!(only.raw_value, "n/a");
    }

    /// This test used `QUARTERS:2001Q1` as its example of an unseen tag. `QUARTERS` is now
    /// read as quarterly (#504) and the one form known for it is `n.yyyy`, so the unseen
    /// tag here is another one, and the old label is tested below as a quarter this code
    /// cannot date.
    #[test]
    fn an_unseen_frequency_is_preserved_rather_than_guessed() {
        let period = Period::parse("HALFYEARS:1.2001");
        assert_eq!(period.frequency, Frequency::Other("HALFYEARS".to_owned()));
        assert_eq!(period.label, "1.2001");
        assert_eq!(period.raw, "HALFYEARS:1.2001");
    }

    // ---------------------------------------------------------- quarterly (#504)
    //
    // The form is not verified by this project: see `Frequency::Quarterly`.

    const QUARTERLY: &str = include_str!("../../../fixtures/ins/getdata_quarterly_handbuilt.xml");

    #[test]
    fn a_quarter_reads_as_quarterly_with_the_bounds_of_its_three_months() {
        let series = parse_series(QUARTERLY).expect("the hand-built response parses");
        assert!(
            series
                .observations
                .iter()
                .all(|o| o.period.frequency == Frequency::Quarterly)
        );
        for (label, shown, start, end) in [
            ("1.2015", "2015-Q1", "2015-01-01", "2015-03-31"),
            ("2.2015", "2015-Q2", "2015-04-01", "2015-06-30"),
            ("3.2015", "2015-Q3", "2015-07-01", "2015-09-30"),
            ("4.2015", "2015-Q4", "2015-10-01", "2015-12-31"),
        ] {
            assert_eq!(display_label(&Frequency::Quarterly, label), shown);
            assert_eq!(
                period_bounds(&Frequency::Quarterly, label),
                Some((start.to_owned(), end.to_owned()))
            );
        }
    }

    /// Before #504 the label of any tag was read as `yyyy` or `m.yyyy`, so the first
    /// quarter of 2015 was dated January 2015 and the fourth April.
    #[test]
    fn a_label_that_is_not_a_year_a_month_or_a_quarter_has_no_bounds() {
        let other = Frequency::Other("HALFYEARS".to_owned());
        for (frequency, label) in [
            (&other, "1.2015"),
            (&other, "2015"),
            (&Frequency::Annual, "1.2015"),
            (&Frequency::Monthly, "2015"),
            (&Frequency::Monthly, "13.2015"),
            (&Frequency::Quarterly, "0.2015"),
            (&Frequency::Quarterly, "5.2015"),
            (&Frequency::Quarterly, "01.2015"),
            (&Frequency::Quarterly, "2001Q1"),
            (&Frequency::Quarterly, "2015"),
        ] {
            assert_eq!(
                period_bounds(frequency, label),
                None,
                "{frequency:?} {label}"
            );
            assert_eq!(display_label(frequency, label), label);
        }
    }

    #[test]
    fn the_first_days_of_years_months_and_quarters_sort_in_calendar_order() {
        let start = |frequency, label| period_bounds(&frequency, label).map(|(start, _)| start);
        let in_order = [
            start(Frequency::Annual, "2014"),
            start(Frequency::Quarterly, "1.2015"),
            start(Frequency::Monthly, "3.2015"),
            start(Frequency::Quarterly, "2.2015"),
            start(Frequency::Monthly, "10.2015"),
            start(Frequency::Annual, "2016"),
        ];
        assert!(in_order.iter().all(Option::is_some));
        assert!(
            in_order
                .iter()
                .zip(in_order.iter().skip(1))
                .all(|(a, b)| a < b),
            "{in_order:?}"
        );
    }

    #[test]
    fn a_period_with_no_separator_still_yields_a_label() {
        let period = Period::parse("2001");
        assert_eq!(period.label, "2001");
        assert_eq!(period.raw, "2001");
    }

    // ------------------------------------------------------------ monthly (#263)
    //
    // The fixtures below are hand-built, not recorded: the portal documents monthly data
    // and none has been observed (the portal refused this network on 2026-12-11). They
    // pin what this code does with the documented forms, which is not evidence of what the
    // portal sends.

    const MONTHLY: &str = include_str!("../../../fixtures/ins/getdata_monthly_handbuilt.xml");
    const MONTHLY_BORDERS: &str =
        include_str!("../../../fixtures/ins/getdataborders_monthly_handbuilt.xml");
    const MONTHLY_BORDERS_YEARS: &str =
        include_str!("../../../fixtures/ins/getdataborders_monthly_years_handbuilt.xml");

    #[test]
    fn the_monthly_series_fixture_keeps_its_labels_and_reads_as_monthly() {
        let series = parse_series(MONTHLY).expect("the hand-built response parses");
        assert_eq!(series.len(), 6);
        assert!(
            series
                .observations
                .iter()
                .all(|o| o.period.frequency == Frequency::Monthly)
        );
        let labels: Vec<&str> = series
            .observations
            .iter()
            .map(|o| o.period.label.as_str())
            .collect();
        assert_eq!(
            labels,
            ["12.2019", "1.2020", "2.2019", "10.2019", "2.2020", "3.2019"],
            "labels as the portal sent them"
        );
        assert_eq!(
            series.observations.first().map(|o| o.period.raw.as_str()),
            Some("MONTHS:12.2019")
        );
    }

    #[test]
    fn the_monthly_request_matches_the_hand_built_one() {
        let recorded = include_str!("../../../fixtures/ins/getdata_monthly_handbuilt.request.xml");
        let built = Selection::new("C_NSO")
            .with("RDS_DICT_INDICATORS_NSO", "27523489")
            .with("RDS_DICT_REGIONS_NSO", "0")
            .get_data_request(Some(("2019", "2020")));
        assert_eq!(built, recorded.trim());
    }

    #[test]
    fn the_quarterly_request_matches_the_hand_built_one() {
        // No `Period`: the windowed form's mask `Y|M` names no quarter.
        let built = Selection::new("C_NSO")
            .with("RDS_DICT_INDICATORS_NSO", "27523489")
            .with("RDS_DICT_REGIONS_NSO", "0")
            .get_data_request(None);
        let written = include_str!("../../../fixtures/ins/getdata_quarterly_handbuilt.request.xml");
        assert_eq!(built, written.trim());
    }

    #[test]
    fn monthly_borders_keep_their_text_and_give_the_year() {
        let borders = parse_borders(MONTHLY_BORDERS).expect("month-form borders parse");
        assert_eq!(
            (borders.start_raw.as_str(), borders.finish_raw.as_str()),
            ("1.2019", "3.2020")
        );
        assert_eq!((borders.start, borders.finish), (2019, 2020));
        assert!(!borders.is_empty());
    }

    #[test]
    fn year_form_borders_of_a_monthly_cube_keep_their_text_too() {
        let borders = parse_borders(MONTHLY_BORDERS_YEARS).expect("year-form borders parse");
        assert_eq!(
            (borders.start_raw.as_str(), borders.finish_raw.as_str()),
            ("2019", "2020")
        );
        assert_eq!((borders.start, borders.finish), (2019, 2020));
    }

    #[test]
    fn a_border_in_neither_form_is_refused_with_its_text() {
        let err = parse_borders(
            r#"<Borders Status="Success"><Start>Q1 2019</Start><Finish>2020</Finish></Borders>"#,
        )
        .unwrap_err();
        let InsError::Malformed { detail, .. } = &err else {
            panic!("got {err:?}");
        };
        assert!(detail.contains("Q1 2019"), "{detail}");
    }

    #[test]
    fn borders_without_a_range_are_malformed_not_silently_zero() {
        // Zero means "no data", which is a claim. A response that never said
        // so must not be turned into one.
        let err = parse_borders(r#"<Borders Status="Success"></Borders>"#).unwrap_err();
        assert!(matches!(err, InsError::Malformed { .. }), "{err}");
    }
}

// ---------------------------------------------------------------------------
// The attribution invariant
// ---------------------------------------------------------------------------

/// One series: an indicator at fixed elements of the cube's other dimensions, over time.
///
/// `MCP-03` §3 makes attribution a hard rule: *"Do not allow an observation
/// payload without source attribution."* [`Observation`] cannot satisfy that on
/// its own — `GetData` carries no attribution at all — so the rule is enforced
/// one level up, here, at the boundary where data leaves for a model.
///
/// The fields are private and there is no public constructor other than
/// [`AttributedSeries::build`], which fails unless every observation has an
/// attribution to attach. Emitting an unattributed value is therefore not
/// something a caller can forget to avoid; it is something they cannot express.
///
/// # One series, its provenance stated once (TOOL-15)
///
/// This used to be one object per value, each repeating the indicator's name, its
/// attribution line, its unit and a raw value with ten decimal places, with element keys
/// and no names. A 31-year series was 31 copies of the same provenance. The attribution
/// is still on every value: it is on the series every value belongs to. A [`Point`] can be
/// built on its own, since its fields are public, but no tool output holds one outside an
/// `AttributedLine`; `no_tool_can_emit_an_observation_without_attribution` checks every
/// output schema for that, rather than the type system (review DOCS-12).
#[derive(Debug, Clone, serde::Serialize, schemars::JsonSchema)]
pub struct AttributedLine {
    /// The indicator's element key.
    indicator_key: String,
    /// The indicator's name, so a value is readable without a second lookup.
    indicator: String,
    /// Who published it, as one line.
    ///
    /// Never empty. An indicator whose `SOURCES` is blank reports
    /// "Source: not stated by the portal" — an absent line would read as if no
    /// source were needed.
    attribution: String,
    /// Unit of measure, when the portal states one.
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
    /// ISO 4217 code of the currency `unit` names (`TND` for `Dt`, `DT` and `millime`), when
    /// it is one of those forms. A companion to `unit`, which stays as the portal wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    unit_currency: Option<&'static str>,
    /// `true` when `unit` is a sub-unit of that currency (the millime): values in it are
    /// not dinars and are never converted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unit_is_subunit: bool,
    /// The series' other coordinates: dimension id to element key, e.g.
    /// `RDS_DICT_REGIONS_NSO` to `0`. Pass a key back in `filters` to narrow to it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    coordinates: BTreeMap<String, String>,
    /// What each of those elements is called, where the cube's dimension names it:
    /// `RDS_DICT_REGIONS_NSO` to `Tunisie`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    coordinate_labels: BTreeMap<String, String>,
    /// The institute's code for the governorate the region coordinate names, from the
    /// gazetteer (#224). Absent when the region is not one of the 24 governorates (`0` is
    /// Tunisia), or the series has no region coordinate.
    #[serde(skip_serializing_if = "Option::is_none")]
    region_ins_code: Option<&'static str>,
    /// The ISO 3166-2:TN code of that governorate, from the same gazetteer row.
    #[serde(skip_serializing_if = "Option::is_none")]
    region_iso_code: Option<&'static str>,
    /// How often.
    frequency: Frequency,
    /// The values, oldest first when every period has a `period_start`; otherwise in the
    /// order the portal sent them.
    points: Vec<Point>,
}

/// Four digits, as a year.
fn four_digit_year(text: &str) -> Option<u32> {
    (text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// The number and year of an `n.yyyy` label, `n` from 1 to `most`, written with no more
/// digits than `most` has.
fn numbered(label: &str, most: u32) -> Option<(u32, u32)> {
    let (number, year) = label.split_once('.')?;
    let digits = if most > 9 { 2 } else { 1 };
    if number.is_empty() || number.len() > digits || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: u32 = number.parse().ok()?;
    ((1..=most).contains(&number)).then_some(())?;
    Some((number, four_digit_year(year)?))
}

/// The year a label falls in, when it reads as `yyyy` or `n.yyyy` (a month or a quarter).
///
/// For comparing with a year window and for reading `GetDataBorders`, where only the year
/// matters and no frequency is stated.
pub(crate) fn label_year(label: &str) -> Option<u32> {
    four_digit_year(label).or_else(|| numbered(label, 12).map(|(_, year)| year))
}

/// The first and last day a period covers, as ISO 8601 dates: `2014` is `2014-01-01` and
/// `2014-12-31`, month `2.2014` is `2014-02-01` and `2014-02-28` (#233), quarter `2.2014`
/// is `2014-04-01` and `2014-06-30`.
///
/// The label is read as the frequency says and in no other way: a label that is not a year,
/// a month or a quarter of that frequency has no bounds, because a date made up for a label
/// this code cannot read would be a guess. The bounds are companions to the label.
fn period_bounds(frequency: &Frequency, label: &str) -> Option<(String, String)> {
    let (year, first_month, last_month) = match frequency {
        Frequency::Annual => (four_digit_year(label)?, 1, 12),
        Frequency::Monthly => {
            let (month, year) = numbered(label, 12)?;
            (year, month, month)
        }
        Frequency::Quarterly => {
            let (quarter, year) = numbered(label, 4)?;
            (year, quarter * 3 - 2, quarter * 3)
        }
        Frequency::Other(_) => return None,
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last = match last_month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Some((
        format!("{year:04}-{first_month:02}-01"),
        format!("{year:04}-{last_month:02}-{last:02}"),
    ))
}

/// How a period is written in an answer: a readable quarter as `yyyy-Qn`, every other
/// label as the portal sent it.
fn display_label(frequency: &Frequency, label: &str) -> String {
    match (frequency, numbered(label, 4)) {
        (Frequency::Quarterly, Some((quarter, year))) => format!("{year:04}-Q{quarter}"),
        _ => label.to_owned(),
    }
}

/// What a unit text says about currency, from the forms the recorded INS data uses (#233):
/// `Dt` and `DT` are the Tunisian dinar and `millime(s)` is its sub-unit. Anything else is
/// `None`: no unit is guessed to be money, and no value is ever converted between a dinar
/// and a millime.
///
/// Returns the ISO 4217 code and whether the unit is a sub-unit of it.
fn currency_of_unit(unit: &str) -> Option<(&'static str, bool)> {
    match unit.trim() {
        "Dt" | "DT" => Some(("TND", false)),
        u if u.eq_ignore_ascii_case("millime") || u.eq_ignore_ascii_case("millimes") => {
            Some(("TND", true))
        }
        _ => None,
    }
}

/// Put a series' values oldest first, when every period can be read as a date.
///
/// Sorted by the first day of the period, not by the label's text: as text, `10.2014` comes
/// before `2.2014`, and a monthly series came out of order (review CORR-03). A series
/// holding a label this code cannot read keeps the portal's own order, which is more likely
/// right than any order this code could invent for it.
fn chronological(points: &mut [Point]) {
    if points.iter().all(|p| p.period_start.is_some()) {
        points.sort_by(|a, b| a.period_start.cmp(&b.period_start));
    }
}

/// One value of a series.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Point {
    /// The period: `2000` for annual data and `m.yyyy` for monthly, as the portal sent
    /// them. A quarter is written `yyyy-Qn`, from the portal's `n.yyyy`. A label of any
    /// other form is as sent.
    pub period: String,
    /// First day the period covers, ISO 8601, when the label reads as a year, a month or a
    /// quarter of the series' frequency. Absent for any other label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_start: Option<String>,
    /// Last day the period covers; as `period_start`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_end: Option<String>,
    /// The value, when it parses as a number.
    pub value: Option<f64>,
    /// The value exactly as sent, only when it does not parse as a number: a value that
    /// cannot be read is reported, not dropped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_value: Option<String>,
    /// Why there is no `value` when the text is blank (`empty`) or a bare marker such as `n/a`
    /// (`unknown`); absent for a value and for other text. ADR-0002 item 8.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_state: Option<tn_mcp_common::value_state::ValueState>,
}

impl AttributedLine {
    /// The attribution line. Never empty.
    #[must_use]
    pub fn attribution(&self) -> &str {
        &self.attribution
    }

    /// The indicator's name.
    #[must_use]
    pub fn indicator(&self) -> &str {
        &self.indicator
    }

    /// The values, oldest first when every period has a `period_start`; otherwise in the
    /// order the portal sent them.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The series' other coordinates, dimension id to element key.
    #[must_use]
    pub const fn coordinates(&self) -> &BTreeMap<String, String> {
        &self.coordinates
    }

    /// The names of those elements, where known.
    #[must_use]
    pub const fn coordinate_labels(&self) -> &BTreeMap<String, String> {
        &self.coordinate_labels
    }
}

/// What an indicator key resolves to, for attribution purposes.
#[derive(Debug, Clone)]
pub struct IndicatorAttribution {
    /// Display name.
    pub name: String,
    /// One-line attribution. Must not be empty.
    pub attribution: String,
    /// Unit of measure, if stated.
    pub unit: Option<String>,
}

/// The region dimension's id: its element keys for governorates are the gazetteer's INS codes.
const REGION_DIMENSION: &str = "RDS_DICT_REGIONS_NSO";

/// Element names for the coordinates of a result: `(dimension id, element key)` to name.
pub type CoordinateLabels = BTreeMap<(String, String), String>;

/// What makes two observations one series: the indicator key, the other coordinates,
/// and the frequency.
type SeriesKey = (String, Vec<(String, String)>, String);

/// Observations, grouped into series, every one of them attributed.
#[derive(Debug, Clone, serde::Serialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct AttributedSeries {
    /// The series, by indicator key and then by their other coordinates.
    series: Vec<AttributedLine>,
}

impl AttributedSeries {
    /// No series: the answer to a question about availability, which reads no value.
    pub(crate) const fn none() -> Self {
        Self { series: Vec::new() }
    }

    /// Group the observations into series and attach attribution to each, or fail.
    ///
    /// `attributions` maps an indicator element key to what is known about it,
    /// which the caller will already have from `GetDimensionElements` — the
    /// same request that produced the key being queried. `labels` names the elements of
    /// the other dimensions, where the caller could read them; a coordinate without one
    /// keeps its key alone.
    ///
    /// # Errors
    ///
    /// [`InsError::Malformed`] if any observation names an indicator with no
    /// attribution, or if an attribution line is empty. Failing is the point:
    /// the alternative is emitting a number with no provenance, which the spec
    /// forbids and which a model has no way to notice.
    ///
    /// `clean` is a required argument for the same reason attribution is a
    /// required field: this is the boundary where data leaves for a model, so
    /// it is the boundary that has to be able to state that nothing crossed it
    /// uncleaned. Period labels, dimension coordinates and raw values are all
    /// strings the portal chose.
    pub fn build(
        series: Series,
        indicator_dimension: &str,
        attributions: &BTreeMap<String, IndicatorAttribution>,
        labels: &CoordinateLabels,
        clean: &mut tn_mcp_security::Sanitiser,
    ) -> Result<Self, InsError> {
        // Keyed by indicator, then the other coordinates, then frequency: the order the
        // answer is read in, and the same on every call, so an offset pages through it.
        let mut grouped: BTreeMap<SeriesKey, AttributedLine> = BTreeMap::new();

        for observation in series.observations {
            let key = observation
                .coordinates
                .get(indicator_dimension)
                .ok_or_else(|| InsError::Malformed {
                    operation: "GetData",
                    detail: format!(
                        "an observation carries no `{indicator_dimension}` coordinate, so it \
                         cannot be attributed"
                    ),
                })?
                .clone();

            let known = attributions.get(&key).ok_or_else(|| InsError::Malformed {
                operation: "GetData",
                detail: format!(
                    "no attribution for indicator `{key}`; a value may not be returned \
                     without one"
                ),
            })?;

            if known.attribution.trim().is_empty() {
                return Err(InsError::Malformed {
                    operation: "GetData",
                    detail: format!("attribution for indicator `{key}` is empty"),
                });
            }

            // Cleaned after the key lookups above, so a coordinate that had to
            // be altered cannot silently miss its attribution — the lookup
            // used the portal's own spelling and the caller sees the cleaned
            // one, with a caveat saying cleaning happened.
            let mut coordinates = BTreeMap::new();
            let mut coordinate_labels = BTreeMap::new();
            for (dimension, element) in &observation.coordinates {
                if dimension == indicator_dimension {
                    continue;
                }
                if let Some(name) = labels.get(&(dimension.clone(), element.clone())) {
                    coordinate_labels.insert(clean.identifier(dimension), clean.text(name));
                }
                coordinates.insert(clean.identifier(dimension), clean.text(element));
            }
            let frequency = match &observation.period.frequency {
                Frequency::Other(tag) => Frequency::Other(clean.text(tag)),
                other => other.clone(),
            };
            // Filtered again here because `Observation` is public and can be built by
            // hand: a non-finite number would serialise as `null` and lose its text.
            let value = observation.value.filter(|v| v.is_finite());
            let bounds = period_bounds(&observation.period.frequency, &observation.period.label);
            let point = Point {
                period: clean.text(&display_label(
                    &observation.period.frequency,
                    &observation.period.label,
                )),
                period_start: bounds.as_ref().map(|(start, _)| start.clone()),
                period_end: bounds.map(|(_, end)| end),
                value,
                raw_value: value.is_none().then(|| clean.text(&observation.raw_value)),
                value_state: if value.is_none() {
                    tn_mcp_common::value_state::classify_text(&observation.raw_value)
                } else {
                    None
                },
            };

            // The key is the one the region dimension itself uses; the gazetteer's INS codes
            // are those keys (#224).
            let region = observation
                .coordinates
                .get(REGION_DIMENSION)
                .and_then(|key| tn_mcp_common::governorate_by_ins_code(key));
            let group = (
                key.clone(),
                coordinates.clone().into_iter().collect(),
                format!("{frequency:?}"),
            );
            grouped
                .entry(group)
                .or_insert_with(|| AttributedLine {
                    indicator_key: clean.identifier(&key),
                    indicator: clean.text(&known.name),
                    attribution: clean.text(&known.attribution),
                    unit: clean.optional(known.unit.as_deref()),
                    unit_currency: known
                        .unit
                        .as_deref()
                        .and_then(currency_of_unit)
                        .map(|(code, _)| code),
                    unit_is_subunit: known
                        .unit
                        .as_deref()
                        .and_then(currency_of_unit)
                        .is_some_and(|(_, sub)| sub),
                    region_ins_code: region.map(|g| g.ins_code),
                    region_iso_code: region.map(|g| g.iso_code),
                    coordinates,
                    coordinate_labels,
                    frequency,
                    points: Vec::new(),
                })
                .points
                .push(point);
        }

        let mut series: Vec<AttributedLine> = grouped.into_values().collect();
        for line in &mut series {
            chronological(&mut line.points);
        }
        Ok(Self { series })
    }

    /// How many values, across every series.
    #[must_use]
    pub fn len(&self) -> usize {
        self.series.iter().map(|line| line.points.len()).sum()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The series.
    #[must_use]
    pub fn series(&self) -> &[AttributedLine] {
        &self.series
    }

    /// One page of values: the first `offset` skipped, then `limit` kept, counted across
    /// the series in order, and no more than `max_series` series. A series cut by the
    /// window keeps its provenance.
    ///
    /// Returns the caveat owed when values remain after the page, and the offset of the
    /// next page, as [`tn_mcp_common::page`] does for a flat list.
    ///
    /// # Errors
    ///
    /// [`tn_mcp_common::PastTheEnd`] when `offset` starts no page, as for a flat list: an
    /// empty answer would read as a selection with no data (review CORR-10).
    pub fn page(
        self,
        offset: usize,
        limit: usize,
        max_series: usize,
    ) -> Result<(Self, Option<tn_mcp_common::Caveat>, Option<u32>), tn_mcp_common::PastTheEnd> {
        let total = self.len();
        tn_mcp_common::check_offset(offset, total)?;
        let mut skip = offset;
        let mut room = limit;
        let mut kept = Vec::new();
        for mut line in self.series {
            let points = line.points.len();
            if skip >= points {
                skip -= points;
                continue;
            }
            // Full on values, or on series: each series repeats its provenance, so a page
            // of many short ones is large whatever its value count (review API-03).
            if room == 0 || kept.len() == max_series {
                break;
            }
            line.points.drain(..skip);
            skip = 0;
            line.points.truncate(room);
            room -= line.points.len();
            kept.push(line);
        }
        let page = Self { series: kept };
        let returned = page.len();
        let consumed = offset.saturating_add(returned);
        let caveat =
            (consumed < total).then_some(tn_mcp_common::Caveat::Truncated { returned, limit });
        let next = tn_mcp_common::next_offset(offset, returned, total);
        Ok((page, caveat, next))
    }
}

#[cfg(test)]
mod attribution_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// [`AttributedSeries::build`] with a throwaway sanitiser and no labels.
    ///
    /// Shadows the real one for the tests about attribution rather than about
    /// cleaning; the cleaning tests call the real function.
    struct AttributedSeries;
    impl AttributedSeries {
        fn build(
            series: Series,
            indicator_dimension: &str,
            attributions: &BTreeMap<String, IndicatorAttribution>,
        ) -> Result<super::AttributedSeries, InsError> {
            super::AttributedSeries::build(
                series,
                indicator_dimension,
                attributions,
                &CoordinateLabels::new(),
                &mut tn_mcp_security::Sanitiser::default(),
            )
        }
    }

    const SERIES: &str = include_str!("../../../fixtures/ins/getdata_series.xml");
    const DIM: &str = "RDS_DICT_INDICATORS_NSO";

    fn known() -> BTreeMap<String, IndicatorAttribution> {
        let mut map = BTreeMap::new();
        map.insert(
            "27523489".to_owned(),
            IndicatorAttribution {
                name: "Superficie agricole utilisée totale (SAU)".to_owned(),
                attribution: "Source: Ministère de l'Agriculture".to_owned(),
                unit: Some("Hectare".to_owned()),
            },
        );
        map
    }

    /// `count` annual values of the recorded indicator, in the recorded file's shape.
    fn annual(count: u32) -> String {
        let sets: String = (0..count)
            .map(|i| {
                format!(
                    "<Set Period=\"YEARS:{}\" UNITS=\"1\" RDS_DICT_INDICATORS_NSO=\"27523489\" \
                     RDS_DICT_REGIONS_NSO=\"0\">{}.0000000000</Set>",
                    1984 + i,
                    9_000_000 + i * 1_000
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><Series State=\"Success\">{sets}</Series>"
        )
    }

    #[test]
    fn every_value_comes_out_in_an_attributed_series() {
        let series = parse_series(SERIES).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).expect("builds");

        assert_eq!(attributed.len(), 15);
        let [line] = attributed.series() else {
            panic!("one indicator at one region is one series");
        };
        assert!(
            !line.attribution().trim().is_empty(),
            "an unattributed value escaped"
        );
        assert!(line.indicator().contains("SAU"));
        assert_eq!(line.points().len(), 15);
        let periods: Vec<&str> = line.points().iter().map(|p| p.period.as_str()).collect();
        let mut sorted = periods.clone();
        sorted.sort_unstable();
        assert_eq!(periods, sorted, "a series reads oldest first");
    }

    /// Provenance once per series, not once per value, and small enough to read: a
    /// 31-year series in under 4 KB (TOOL-15). It was one object per value, each
    /// repeating the name, the attribution, the unit and a ten-decimal raw value.
    #[test]
    fn a_series_states_its_attribution_once_and_stays_small() {
        let series = parse_series(&annual(31)).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();
        let json = serde_json::to_string(&attributed).unwrap();
        assert_eq!(
            json.matches("Source: Ministère de l'Agriculture").count(),
            1,
            "the attribution is repeated: {json}"
        );
        assert!(
            json.len() < 4_096,
            "a 31-point series is {} bytes",
            json.len()
        );
        assert!(
            !json.contains("0000000000"),
            "a raw value that parsed is repeated beside its number"
        );
    }

    /// #224: a series for a governorate carries the gazetteer's two codes, a national series
    /// carries none, and the key is looked up in the region dimension only.
    #[test]
    fn a_governorate_series_carries_its_gazetteer_codes() {
        let xml = SERIES.replacen(
            "RDS_DICT_REGIONS_NSO=\"0\">9031580",
            "RDS_DICT_REGIONS_NSO=\"34\">9031580",
            1,
        );
        let attributed = super::AttributedSeries::build(
            parse_series(&xml).unwrap(),
            DIM,
            &known(),
            &CoordinateLabels::new(),
            &mut tn_mcp_security::Sanitiser::default(),
        )
        .unwrap();
        let json = serde_json::to_value(&attributed).unwrap();
        let lines = json.as_array().unwrap();
        let sfax = lines
            .iter()
            .find(|l| l.pointer("/coordinates/RDS_DICT_REGIONS_NSO") == Some(&"34".into()))
            .expect("the Sfax series");
        assert_eq!(sfax.get("region_ins_code"), Some(&"34".into()));
        assert_eq!(sfax.get("region_iso_code"), Some(&"TN-61".into()));
        let national = lines
            .iter()
            .find(|l| l.pointer("/coordinates/RDS_DICT_REGIONS_NSO") == Some(&"0".into()))
            .expect("the national series");
        assert!(national.get("region_ins_code").is_none());
        assert!(national.get("region_iso_code").is_none());
    }

    /// Each combination of the other coordinates is its own series, named where the
    /// cube's dimension names it.
    #[test]
    fn each_coordinate_combination_is_its_own_labelled_series() {
        let xml = SERIES.replacen(
            "RDS_DICT_REGIONS_NSO=\"0\">9031580",
            "RDS_DICT_REGIONS_NSO=\"11\">9031580",
            1,
        );
        let series = parse_series(&xml).unwrap();
        let mut labels = CoordinateLabels::new();
        labels.insert(
            ("RDS_DICT_REGIONS_NSO".to_owned(), "0".to_owned()),
            "Tunisie".to_owned(),
        );
        let attributed = super::AttributedSeries::build(
            series,
            DIM,
            &known(),
            &labels,
            &mut tn_mcp_security::Sanitiser::default(),
        )
        .unwrap();
        let [national, tunis] = attributed.series() else {
            panic!("two regions are two series: {:?}", attributed.series());
        };
        assert_eq!(national.points().len(), 14);
        assert_eq!(
            national
                .coordinate_labels()
                .get("RDS_DICT_REGIONS_NSO")
                .map(String::as_str),
            Some("Tunisie")
        );
        assert_eq!(tunis.points().len(), 1);
        assert_eq!(
            tunis
                .coordinates()
                .get("RDS_DICT_REGIONS_NSO")
                .map(String::as_str),
            Some("11")
        );
        assert!(
            tunis.coordinate_labels().is_empty(),
            "no name is invented for `11`"
        );
        assert!(
            !national.coordinates().contains_key(DIM),
            "the indicator is the series' key, not one of its coordinates"
        );
    }

    #[test]
    fn an_indicator_with_no_attribution_fails_the_whole_batch() {
        // The invariant. Returning the other fourteen values and dropping one
        // would be worse than failing: the caller would see a complete-looking
        // series that quietly lost a row.
        let series = parse_series(SERIES).unwrap();
        let err = AttributedSeries::build(series, DIM, &BTreeMap::new()).unwrap_err();
        assert!(err.to_string().contains("27523489"), "{err}");
        assert!(err.to_string().contains("without one"), "{err}");
    }

    #[test]
    fn an_empty_attribution_line_is_refused() {
        // A blank source is not attribution. Grouping nodes have blank
        // `SOURCES`, and their describe() renders "not stated by the portal"
        // rather than an empty string — so an empty line here means a caller
        // built the map wrongly.
        let series = parse_series(SERIES).unwrap();
        let mut map = known();
        if let Some(entry) = map.get_mut("27523489") {
            entry.attribution = "   ".to_owned();
        }
        let err = AttributedSeries::build(series, DIM, &map).unwrap_err();
        assert!(err.to_string().contains("is empty"), "{err}");
    }

    #[test]
    fn an_observation_missing_its_indicator_coordinate_is_refused() {
        // Would happen if the wrong dimension id were passed in. Attaching some
        // other indicator's attribution to it would be worse than failing.
        let series = parse_series(SERIES).unwrap();
        let err = AttributedSeries::build(series, "RDS_DICT_WRONG", &known()).unwrap_err();
        assert!(err.to_string().contains("cannot be attributed"), "{err}");
    }

    #[test]
    fn a_value_that_does_not_parse_keeps_what_the_portal_sent() {
        let xml = SERIES.replacen(">9031580.0000000000<", ">n/d<", 1);
        let series = parse_series(&xml).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();
        let point = attributed
            .series()
            .first()
            .and_then(|line| line.points().first())
            .cloned()
            .expect("a point");
        assert_eq!(point.value, None);
        assert_eq!(point.raw_value.as_deref(), Some("n/d"));
    }

    /// A series of the recorded indicator at the national level, one `<Set>` per
    /// (period, value), in the order given.
    fn sets(points: &[(&str, &str)]) -> String {
        let sets: String = points
            .iter()
            .map(|(period, value)| {
                format!(
                    "<Set Period=\"{period}\" UNITS=\"1\" RDS_DICT_INDICATORS_NSO=\"27523489\" \
                     RDS_DICT_REGIONS_NSO=\"0\">{value}</Set>"
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><Series State=\"Success\">{sets}</Series>"
        )
    }

    fn periods(attributed: &super::AttributedSeries) -> Vec<String> {
        attributed
            .series()
            .iter()
            .flat_map(|line| line.points().iter().map(|p| p.period.clone()))
            .collect()
    }

    /// #233: a period is returned as the portal wrote it and, beside it, as ISO dates, for the
    /// forms this code reads; any other label gets no dates rather than a guess. Each label
    /// is now read as its frequency says (#504). `QUARTERS:2001Q1` below is a quarter written
    /// in a form this code cannot date: it keeps its label and gets no bounds. It is not the
    /// `n.yyyy` form, which is tested with the quarterly fixture.
    #[test]
    fn a_period_keeps_its_label_and_gains_iso_bounds() {
        let bounds = |label: &str| {
            let frequency = if label.contains('.') {
                Frequency::Monthly
            } else {
                Frequency::Annual
            };
            period_bounds(&frequency, label)
        };
        assert_eq!(
            bounds("2014"),
            Some(("2014-01-01".to_owned(), "2014-12-31".to_owned()))
        );
        assert_eq!(
            bounds("2.2016"),
            Some(("2016-02-01".to_owned(), "2016-02-29".to_owned()))
        );
        assert_eq!(
            bounds("2.1900"),
            Some(("1900-02-01".to_owned(), "1900-02-28".to_owned()))
        );
        assert_eq!(
            bounds("12.2014"),
            Some(("2014-12-01".to_owned(), "2014-12-31".to_owned()))
        );
        for unreadable in ["2001Q1", "13.2014", "14", ""] {
            assert_eq!(bounds(unreadable), None, "{unreadable}");
        }
        let series = parse_series(&sets(&[("YEARS:2014", "1"), ("QUARTERS:2001Q1", "2")])).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();
        let json = serde_json::to_value(&attributed).unwrap();
        let points: Vec<&serde_json::Value> = json
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|l| l["points"].as_array().unwrap())
            .collect();
        let annual = points.iter().find(|p| p["period"] == "2014").unwrap();
        assert_eq!(annual["period_start"], "2014-01-01");
        assert_eq!(annual["period_end"], "2014-12-31");
        let other = points.iter().find(|p| p["period"] == "2001Q1").unwrap();
        assert!(other.get("period_start").is_none());
    }

    /// #233: `Dt` and `DT` are the dinar, `millime` is its sub-unit and is never converted;
    /// the unit text itself is unchanged. Nothing else is called a currency.
    #[test]
    fn a_dinar_unit_gets_a_currency_companion_and_a_millime_is_a_subunit() {
        assert_eq!(currency_of_unit("Dt"), Some(("TND", false)));
        assert_eq!(currency_of_unit("DT"), Some(("TND", false)));
        assert_eq!(currency_of_unit(" Millime "), Some(("TND", true)));
        assert_eq!(currency_of_unit("millimes"), Some(("TND", true)));
        for other in ["Hectare", "Million de dinars", "dinar", "1", ""] {
            assert_eq!(currency_of_unit(other), None, "{other}");
        }
        for (unit, code, sub) in [("DT", Some("TND"), false), ("millime", Some("TND"), true)] {
            let mut known = known();
            known.get_mut("27523489").unwrap().unit = Some(unit.to_owned());
            let series = parse_series(&sets(&[("YEARS:2014", "1")])).unwrap();
            let attributed = AttributedSeries::build(series, DIM, &known).unwrap();
            let json = serde_json::to_value(&attributed).unwrap();
            let line = json.get(0).unwrap();
            assert_eq!(line["unit"], unit, "the unit stays as the portal wrote it");
            assert_eq!(line.get("unit_currency").and_then(|v| v.as_str()), code);
            assert_eq!(line.get("unit_is_subunit").is_some(), sub);
        }
        // A unit that is not money carries neither companion.
        let series = parse_series(&sets(&[("YEARS:2014", "1")])).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();
        let json = serde_json::to_value(&attributed).unwrap();
        assert!(json.get(0).unwrap().get("unit_currency").is_none());
    }

    /// Oldest first whatever order the portal sent: the recorded file is already in
    /// order, so it could not show the sort working (review TEST-08).
    #[test]
    fn values_sent_newest_first_come_out_oldest_first() {
        let years: Vec<String> = (2000..2015).rev().map(|y| format!("YEARS:{y}")).collect();
        let points: Vec<(&str, &str)> = years.iter().map(|y| (y.as_str(), "1")).collect();
        let attributed =
            AttributedSeries::build(parse_series(&sets(&points)).unwrap(), DIM, &known()).unwrap();
        let expected: Vec<String> = (2000..2015).map(|y| y.to_string()).collect();
        assert_eq!(periods(&attributed), expected);
    }

    /// Months by date, not by text: as text `10.2014` sorts before `2.2014` (review
    /// CORR-03).
    #[test]
    fn monthly_values_are_ordered_by_date() {
        let xml = sets(&[
            ("MONTHS:1.2015", "1"),
            ("MONTHS:10.2014", "1"),
            ("MONTHS:2.2014", "1"),
        ]);
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        assert_eq!(periods(&attributed), ["2.2014", "10.2014", "1.2015"]);
    }

    #[test]
    fn the_monthly_series_is_ordered_oldest_first_by_year_then_month() {
        let attributed = AttributedSeries::build(
            parse_series(include_str!(
                "../../../fixtures/ins/getdata_monthly_handbuilt.xml"
            ))
            .unwrap(),
            DIM,
            &known(),
        )
        .unwrap();
        assert_eq!(
            periods(&attributed),
            ["2.2019", "3.2019", "10.2019", "12.2019", "1.2020", "2.2020"],
            "as text 10.2019 sorts before 2.2019 and 1.2020 before 2.2019"
        );
    }

    /// A label this code cannot read as a date leaves the portal's order alone, rather
    /// than ordering the series by a guess.
    #[test]
    fn a_series_with_an_unreadable_period_keeps_the_portals_order() {
        let xml = sets(&[("YEARS:2014", "1"), ("YEARS:S1", "1"), ("YEARS:2000", "1")]);
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        assert_eq!(periods(&attributed), ["2014", "S1", "2000"]);
    }

    /// `NaN` and `inf` parse as Rust numbers and serialise as `null`: kept as text instead
    /// (review CORR-02).
    #[test]
    fn a_value_that_is_not_a_finite_number_keeps_its_text() {
        let xml = sets(&[
            ("YEARS:2000", "NaN"),
            ("YEARS:2001", "inf"),
            ("YEARS:2002", "-Infinity"),
        ]);
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        let points: Vec<(Option<f64>, Option<String>)> = attributed
            .series()
            .iter()
            .flat_map(|line| line.points().iter().map(|p| (p.value, p.raw_value.clone())))
            .collect();
        assert_eq!(
            points,
            [
                (None, Some("NaN".to_owned())),
                (None, Some("inf".to_owned())),
                (None, Some("-Infinity".to_owned())),
            ]
        );
        let json = serde_json::to_string(&attributed).unwrap();
        assert!(json.contains("\"raw_value\":\"NaN\""), "{json}");
    }

    /// The shared number grammar reads INS values (#314): a comma decimal and a space
    /// grouping read, an ambiguous `1,234` and a percent cell are no value and keep their
    /// text, and a plain portal value is read as before.
    #[test]
    fn ins_values_read_under_the_shared_grammar() {
        let xml = sets(&[
            ("YEARS:2000", "9031580.0000000000"),
            ("YEARS:2001", "47,5"),
            ("YEARS:2002", "4 069 681"),
            ("YEARS:2003", "1,234"),
            ("YEARS:2004", "12%"),
        ]);
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        let points: Vec<(Option<f64>, Option<String>)> = attributed
            .series()
            .iter()
            .flat_map(|line| line.points().iter().map(|p| (p.value, p.raw_value.clone())))
            .collect();
        assert_eq!(
            points,
            [
                (Some(9_031_580.0), None),
                (Some(47.5), None),
                (Some(4_069_681.0), None),
                (None, Some("1,234".to_owned())),
                (None, Some("12%".to_owned())),
            ]
        );
    }

    /// A point with no value says why when the source's text says so (#358): a blank is
    /// `empty`, a bare `n/a` or `-` is `unknown`, and nothing is `not_applicable` or
    /// `suppressed`. An ordinary value and other text carry no state.
    #[test]
    fn a_point_with_no_value_carries_its_state() {
        let xml = sets(&[
            ("YEARS:2000", "12.5"),
            ("YEARS:2001", ""),
            ("YEARS:2002", "n/a"),
            ("YEARS:2003", "-"),
            ("YEARS:2004", "x"),
        ]);
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        let states: Vec<Option<&str>> = attributed
            .series()
            .iter()
            .flat_map(|line| {
                line.points()
                    .iter()
                    .map(|p| p.value_state.map(|s| s.as_str()))
            })
            .collect();
        assert_eq!(
            states,
            [None, Some("empty"), Some("unknown"), Some("unknown"), None]
        );
        let json = serde_json::to_string(&attributed).unwrap();
        assert!(json.contains("\"value_state\":\"empty\""), "{json}");
    }

    /// Paging across series of unequal length: a page that ends mid-series, a page that
    /// starts in one series and ends in the next, and an offset that skips whole series.
    /// The recorded file is one series and exercised none of these (review TEST-04).
    #[test]
    fn paging_crosses_and_skips_whole_series() {
        // Regions 0, 11 and 21: seven, five and three values, in that order.
        let xml = SERIES
            .replacen(
                "RDS_DICT_REGIONS_NSO=\"0\"",
                "RDS_DICT_REGIONS_NSO=\"11\"",
                5,
            )
            .replacen(
                "RDS_DICT_REGIONS_NSO=\"0\"",
                "RDS_DICT_REGIONS_NSO=\"21\"",
                3,
            );
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        let lengths: Vec<usize> = attributed
            .series()
            .iter()
            .map(|l| l.points().len())
            .collect();
        assert_eq!(lengths, [7, 5, 3]);

        let key = |a: &super::AttributedSeries| -> Vec<(String, String)> {
            a.series()
                .iter()
                .flat_map(|line| {
                    let region = line.coordinates().get("RDS_DICT_REGIONS_NSO").cloned();
                    line.points()
                        .iter()
                        .map(move |p| (region.clone().unwrap_or_default(), p.period.clone()))
                })
                .collect()
        };
        let whole = key(&attributed);

        // Every page size walks the whole sequence once, in order.
        for size in 1..=16 {
            let mut seen = Vec::new();
            let mut offset = 0;
            loop {
                let (page, _, next) = attributed.clone().page(offset, size, usize::MAX).unwrap();
                seen.extend(key(&page));
                match next {
                    Some(at) => offset = at as usize,
                    None => break,
                }
            }
            assert_eq!(seen, whole, "page size {size}");
        }

        // Skipping the first two series entirely lands on the third's first value.
        let (page, _, next) = attributed.clone().page(12, 2, usize::MAX).unwrap();
        assert_eq!(Some(key(&page).as_slice()), whole.get(12..14));
        assert_eq!(next, Some(14));
        // Starting late in one series and running into the next.
        let (page, _, _) = attributed.clone().page(5, 4, usize::MAX).unwrap();
        assert_eq!(Some(key(&page).as_slice()), whole.get(5..9));
        assert_eq!(page.series().len(), 2, "the window spans two series");
    }

    /// A page stops at `max_series` series even with values to spare, and the next page
    /// starts at the first value it left out (review API-03): a stratified answer is many
    /// short series, each repeating its provenance.
    #[test]
    fn a_page_of_short_series_stops_at_its_series_cap() {
        let xml = SERIES
            .replacen(
                "RDS_DICT_REGIONS_NSO=\"0\"",
                "RDS_DICT_REGIONS_NSO=\"11\"",
                5,
            )
            .replacen(
                "RDS_DICT_REGIONS_NSO=\"0\"",
                "RDS_DICT_REGIONS_NSO=\"21\"",
                3,
            );
        let attributed =
            AttributedSeries::build(parse_series(&xml).unwrap(), DIM, &known()).unwrap();
        let (page, caveat, next) = attributed.clone().page(0, 100, 2).unwrap();
        assert_eq!(page.series().len(), 2);
        assert_eq!(page.len(), 12, "seven and five values");
        assert_eq!(next, Some(12));
        assert!(
            caveat.is_some(),
            "a page cut by the series cap did not say so"
        );
        let (rest, caveat, next) = attributed.page(12, 100, 2).unwrap();
        assert_eq!(rest.len(), 3);
        assert_eq!((caveat, next), (None, None));
    }

    /// An offset past the end is refused, naming how many values there are, rather than
    /// answered with an empty series that reads as "no data" (review CORR-10).
    #[test]
    fn an_offset_past_the_end_is_refused() {
        let attributed =
            AttributedSeries::build(parse_series(SERIES).unwrap(), DIM, &known()).unwrap();
        let err = attributed.clone().page(15, 4, usize::MAX).unwrap_err();
        assert_eq!((err.offset, err.total), (15, 15));
        assert!(attributed.clone().page(14, 4, usize::MAX).is_ok());
        assert!(attributed.page(0, 4, usize::MAX).is_ok());
    }

    /// Paging walks the values across series in order, each once (TOOL-15): the answer
    /// was capped at 1,000 with nothing past the cap reachable.
    #[test]
    fn a_long_answer_pages_through_its_values_once_each() {
        let series = parse_series(SERIES).unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();

        let mut seen = Vec::new();
        let mut offset = 0;
        let mut calls = 0;
        loop {
            let (page, caveat, next) = attributed.clone().page(offset, 4, usize::MAX).unwrap();
            calls += 1;
            assert_eq!(
                caveat.is_some(),
                next.is_some(),
                "a cut page says so, and only then"
            );
            for line in page.series() {
                assert!(!line.attribution().is_empty(), "a page lost its provenance");
                seen.extend(line.points().iter().map(|p| p.period.clone()));
            }
            match next {
                Some(at) => offset = at as usize,
                None => break,
            }
        }
        assert_eq!(calls, 4, "15 values at 4 a page");
        let all: Vec<String> = attributed
            .series()
            .iter()
            .flat_map(|line| line.points().iter().map(|p| p.period.clone()))
            .collect();
        assert_eq!(seen, all, "a value was missed or repeated");

        let (whole, caveat, next) = attributed.page(0, 100, usize::MAX).unwrap();
        assert_eq!(whole.len(), 15);
        assert_eq!(
            (caveat, next),
            (None, None),
            "nothing was dropped, so nothing is claimed"
        );
    }

    /// #504: quarters are written `yyyy-Qn`, dated by their three months and put oldest first.
    #[test]
    fn a_quarterly_series_is_written_and_ordered_by_quarter() {
        let series = parse_series(include_str!(
            "../../../fixtures/ins/getdata_quarterly_handbuilt.xml"
        ))
        .unwrap();
        let attributed = AttributedSeries::build(series, DIM, &known()).unwrap();
        let line = attributed.series().first().expect("one series");
        assert_eq!(attributed.series().len(), 1);
        let periods: Vec<&str> = line.points().iter().map(|p| p.period.as_str()).collect();
        assert_eq!(
            periods,
            [
                "2015-Q1", "2015-Q2", "2015-Q3", "2015-Q4", "2016-Q1", "2016-Q2"
            ]
        );
        let second = line.points().get(1).expect("Q2");
        assert_eq!(second.period_start.as_deref(), Some("2015-04-01"));
        assert_eq!(second.period_end.as_deref(), Some("2015-06-30"));
    }
}
