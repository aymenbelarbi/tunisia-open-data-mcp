//! Dimension elements — a tree, not a list — and how to find one in it.
//!
//! # The indicator dimension is hierarchical
//!
//! `RDS_DICT_INDICATORS_NSO` returns **7,361 elements arranged as a tree**,
//! 1,266 of which have children, nested up to seven deep under 21 top-level
//! themes:
//!
//! ```text
//! Agriculture
//!   Données structurelles
//!     Superficie agricole utilisée totale (SAU)   ← a real indicator
//! ```
//!
//! That matters for search. `Nord` occurs as a bare name in several branches,
//! so a flat match returns something plausible and wrong; the path is what
//! makes a result identifiable, and every match carries it.
//!
//! # Attribution lives here
//!
//! Each indicator element carries `SOURCES`, `METHODOLOGY`, `UNIT` and
//! `COMMENT`. That is the whole basis for the family's rule that no observation
//! may be published without attribution: the attribution is *dimension*
//! metadata, so it is available before any data is fetched, and
//! [`Attribution`] can be required by the type system rather than remembered.

use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

use crate::error::InsError;
use crate::xml;

const OP: &str = "GetDimensionElements";

/// How deeply elements may nest in one dimension before the response is refused.
///
/// Measured, not guessed: the deepest recorded INS dimension is the indicator dictionary,
/// seven levels (`fixtures/ins/dimension_indicators_sample.xml`, and the live tree it was
/// sampled from); the region dimension is five. Thirty-two is more than four times that.
/// The cap is what keeps the per-node paths [`Element::walk`] builds small (#258).
const MAX_ELEMENT_DEPTH: usize = 32;

/// How many elements one dimension may hold before the response is refused.
///
/// The largest recorded INS dimension is the indicator dictionary, 7,361 elements; the
/// region dimension is 2,374. A hundred thousand is more than thirteen times the largest,
/// and still far below the half-million or more that fit inside the 32 MiB response cap.
const MAX_ELEMENTS: usize = 100_000;

/// Where a number came from.
///
/// Constructed only from a real element's metadata, so an observation carrying
/// one cannot have been invented.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attribution {
    /// The publishing body, as the portal states it.
    ///
    /// Often a ministry — `Ministère de l'Agriculture` — and sometimes empty
    /// on a grouping node, which is why [`Element::is_measurable`] exists.
    pub sources: Option<String>,
    /// Unit of measure.
    pub unit: Option<String>,
    /// Methodological note.
    pub methodology: Option<String>,
    /// Free-text comment.
    pub comment: Option<String>,
    /// Last update, as published (`dd/mm/yyyy hh:mm:ss`).
    pub timestamp: Option<String>,
}

impl Attribution {
    /// Whether this carries a nameable source.
    #[must_use]
    pub fn has_source(&self) -> bool {
        self.sources.as_ref().is_some_and(|s| !s.trim().is_empty())
    }

    /// A single line naming the origin, for display beside a figure.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        match self.sources.as_deref() {
            Some(s) if !s.trim().is_empty() => parts.push(format!("Source: {}", xml::tidy(s))),
            _ => parts.push("Source: not stated by the portal".to_owned()),
        }
        if let Some(unit) = self.unit.as_deref().filter(|u| !u.trim().is_empty()) {
            parts.push(format!("unit: {}", xml::tidy(unit)));
        }
        if let Some(ts) = self.timestamp.as_deref().filter(|t| !t.trim().is_empty()) {
            // Labelled: the portal's TIMESTAMP is when the indicator's dictionary entry was
            // last edited, not the vintage of any figure, and its `dd/mm/yyyy` form reads
            // two ways for the first twelve days of a month (review U08-F09).
            parts.push(format!(
                "indicator metadata last edited {}",
                metadata_edit_time(ts)
            ));
        }
        parts.join("; ")
    }
}

/// The portal's `dd/mm/yyyy hh:mm:ss` as ISO 8601 without a zone (`yyyy-mm-ddThh:mm:ss`),
/// followed by what is not known about it.
///
/// The portal states no time zone and none is assumed, so none is written. The day-first
/// order was read off recorded values with a day above twelve (`18/12/2025`, `21/04/2016`).
/// A value that is not in that shape is relayed as the portal sent it, still labelled.
fn metadata_edit_time(raw: &str) -> String {
    let raw = xml::tidy(raw);
    let iso = (|| {
        let (date, time) = raw.split_once(' ')?;
        let mut d = date.split('/');
        let (day, month, year) = (d.next()?, d.next()?, d.next()?);
        if d.next().is_some() {
            return None;
        }
        let numeric = |v: &str, len: usize| v.len() == len && v.bytes().all(|b| b.is_ascii_digit());
        let mut t = time.split(':');
        let (h, m, sec) = (t.next()?, t.next()?, t.next()?);
        if t.next().is_some()
            || !numeric(day, 2)
            || !numeric(month, 2)
            || !numeric(year, 4)
            || !numeric(h, 2)
            || !numeric(m, 2)
            || !numeric(sec, 2)
        {
            return None;
        }
        Some(format!("{year}-{month}-{day}T{h}:{m}:{sec}"))
    })();
    match iso {
        Some(iso) => format!("{iso} (no time zone stated)"),
        None => format!("{raw} (as published)"),
    }
}

/// One node of a dimension.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Element {
    /// Numeric key, used when selecting.
    pub key: String,
    /// Short name.
    pub name: String,
    /// Long name, when the portal gives one.
    pub full_name: Option<String>,
    /// ISO code, on region elements.
    pub iso: Option<String>,
    /// Provenance metadata.
    pub attribution: Attribution,
    /// Whether the portal gives this element a formula, from its `ISCALCULATED` attribute
    /// (which the dictionary labels `Formule`): `Some(true)` when the attribute holds text,
    /// `Some(false)` when it is empty, `None` when the element carries none. In the recorded
    /// region dimension the root and the macro-regions hold a formula; in the recorded
    /// indicator sample the attribute is empty on every element.
    #[serde(default)]
    pub calculated: Option<bool>,
    /// Nested elements.
    pub children: Vec<Element>,
}

impl Element {
    /// Whether this node is likely to carry numbers rather than group others.
    ///
    /// A leaf with a unit is measurable; a node with children is a heading.
    /// The distinction saves a caller from selecting `Agriculture` and being
    /// puzzled by an empty series.
    #[must_use]
    pub fn is_measurable(&self) -> bool {
        self.children.is_empty()
    }

    /// Every node in this subtree, with its path from the root.
    ///
    /// Depth first, a parent before its children and siblings in document order — the
    /// order search ties are broken in. Walked with a stack rather than recursion, so a deep
    /// tree cannot exhaust ours (#258); each node carries its own copy of its path, so the
    /// cost grows with depth times size, which the parser's depth cap keeps small.
    pub fn walk(&self) -> Vec<(Vec<&str>, &Self)> {
        let mut out = Vec::new();
        let mut path: Vec<&str> = Vec::new();
        let mut pending: Vec<(usize, &Self)> = vec![(0, self)];
        while let Some((depth, element)) = pending.pop() {
            path.truncate(depth);
            path.push(&element.name);
            out.push((path.clone(), element));
            pending.extend(
                element
                    .children
                    .iter()
                    .rev()
                    .map(|child| (depth + 1, child)),
            );
        }
        out
    }

    /// Every node in this subtree, in the order [`Element::walk`] gives, without paths.
    ///
    /// For the lookups that need no path: linear in the tree's size whatever its depth.
    #[must_use]
    pub fn nodes(&self) -> Vec<&Self> {
        let mut out = Vec::new();
        let mut pending: Vec<&Self> = vec![self];
        while let Some(element) = pending.pop() {
            out.push(element);
            pending.extend(element.children.iter().rev());
        }
        out
    }
}

/// Dropped with a stack rather than recursion.
///
/// The derived drop would recurse once per level, so a tree nested deeply enough ends the
/// process with a stack overflow, which no panic containment can catch (#258). This takes
/// every descendant out before it is dropped, so each one drops with no children.
impl Drop for Element {
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.children);
        while let Some(mut element) = pending.pop() {
            pending.append(&mut element.children);
        }
    }
}

/// A whole dimension.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionElements {
    /// Dimension id, when the portal echoes it.
    pub id: Option<String>,
    /// Display name.
    pub name: Option<String>,
    /// Attribute names the portal declared, kept so drift is visible.
    pub attributes: Vec<String>,
    /// Top-level elements.
    pub roots: Vec<Element>,
}

impl DimensionElements {
    /// About how many bytes this dimension holds in memory: every element's strings,
    /// inline and on the heap.
    ///
    /// For a cache's byte budget (CODE-15). An estimate — allocator overhead is not
    /// counted — that grows with the tree: the indicator dictionary is 2.3 MB on the wire.
    /// Walked with a stack rather than recursion, so a deep tree cannot exhaust ours.
    #[must_use]
    pub fn approximate_bytes(&self) -> usize {
        use std::mem::size_of;

        fn text(value: Option<&String>) -> usize {
            value.map_or(0, String::capacity)
        }

        let mut total = size_of::<Self>()
            .saturating_add(text(self.id.as_ref()))
            .saturating_add(text(self.name.as_ref()))
            .saturating_add(self.attributes.iter().fold(0_usize, |sum, name| {
                sum.saturating_add(size_of::<String>())
                    .saturating_add(name.capacity())
            }))
            .saturating_add(self.roots.capacity().saturating_mul(size_of::<Element>()));
        let mut pending: Vec<&Element> = self.roots.iter().collect();
        while let Some(element) = pending.pop() {
            let about = &element.attribution;
            total = total
                .saturating_add(element.key.capacity())
                .saturating_add(element.name.capacity())
                .saturating_add(text(element.full_name.as_ref()))
                .saturating_add(text(element.iso.as_ref()))
                .saturating_add(text(about.sources.as_ref()))
                .saturating_add(text(about.unit.as_ref()))
                .saturating_add(text(about.methodology.as_ref()))
                .saturating_add(text(about.comment.as_ref()))
                .saturating_add(text(about.timestamp.as_ref()))
                .saturating_add(
                    element
                        .children
                        .capacity()
                        .saturating_mul(size_of::<Element>()),
                );
            pending.extend(element.children.iter());
        }
        total
    }
}

/// A page of search hits, and how many there were in total.
///
/// The count is why this is a type rather than a bare `Vec`. `search` ranks every node in
/// the dimension and then takes the first `limit`, and the number it discarded used to go
/// with them — so a caller asking for five of two hundred matches got five, in a shape
/// indistinguishable from a dimension that contained exactly five. This family has already
/// fixed that same silence at the tabular column cap and twice in the CKAN tools; carrying
/// the total is what makes the caveat possible rather than optional.
#[derive(Debug, Clone, Default)]
pub struct SearchHits {
    /// The hits, best first, at most `limit` of them.
    pub matches: Vec<Match>,
    /// How many nodes matched before `limit` was applied.
    pub total_matched: usize,
}

impl SearchHits {
    /// How many matches `limit` cut off, or `None` if it cut off nothing.
    #[must_use]
    pub const fn dropped(&self) -> Option<usize> {
        let dropped = self.total_matched.saturating_sub(self.matches.len());
        if dropped == 0 { None } else { Some(dropped) }
    }
}

/// A search hit, with enough context to identify it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Match {
    /// Numeric key to select with.
    pub key: String,
    /// The element's own name.
    pub name: String,
    /// Full path from the top-level theme, joined with ` > `.
    ///
    /// Not decoration. `Nord` appears in several branches; the path is what
    /// distinguishes them.
    pub path: String,
    /// Whether it is a leaf that plausibly carries numbers.
    pub measurable: bool,
    /// How many direct children the element has; 0 for a leaf.
    #[serde(default)]
    pub children: usize,
    /// [`Element::calculated`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculated: Option<bool>,
    /// Where its numbers come from.
    pub attribution: Attribution,
    /// The institute's governorate code, when this element is one of the 24 governorates of
    /// the gazetteer (#224): the element's key, confirmed by the gazetteer and by the ISO
    /// attribute the element carries. Absent for every other element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ins_code: Option<String>,
    /// The ISO 3166-2:TN code of that governorate, as the element's `ISO` attribute states it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iso_code: Option<String>,
}

/// The gazetteer's governorate for an element, when its key and its `ISO` attribute both say so.
///
/// Both, because a key alone is only a number in some dimension: `11` names Tunis in the
/// region dimension and may name anything elsewhere. The attribute exists only on regions.
fn governorate_of(element: &Element) -> Option<&'static tn_mcp_common::Governorate> {
    let iso = element.iso.as_deref()?;
    tn_mcp_common::governorate_by_ins_code(&element.key).filter(|g| g.iso_code == iso)
}

impl DimensionElements {
    /// Total nodes, including groupings.
    #[must_use]
    pub fn len(&self) -> usize {
        self.roots.iter().map(|r| r.nodes().len()).sum()
    }

    /// Whether the dimension is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    /// Find an element by exact key.
    ///
    /// One walk of the tree, stopped at the first match and allocating only its stack. For
    /// one key; to look up many, build [`DimensionElements::key_index`] once (#198).
    #[must_use]
    pub fn by_key(&self, key: &str) -> Option<&Element> {
        let mut pending: Vec<&Element> = self.roots.iter().rev().collect();
        while let Some(element) = pending.pop() {
            if element.key == key {
                return Some(element);
            }
            pending.extend(element.children.iter().rev());
        }
        None
    }

    /// Every element by its key, for many lookups in one dimension.
    ///
    /// Built in one walk; a key that occurs twice maps to the element [`Self::by_key`] would
    /// find, the first in walk order. Naming the coordinates of an observation answer with
    /// one walk per observation cost the dimension's size times the number of observations
    /// (about 630 ms for 9,774 coordinates on the region dimension); with this index it costs
    /// one walk plus one hash lookup per observation (#198).
    #[must_use]
    pub fn key_index(&self) -> std::collections::HashMap<&str, &Element> {
        let mut index = std::collections::HashMap::new();
        for root in &self.roots {
            for element in root.nodes() {
                index.entry(element.key.as_str()).or_insert(element);
            }
        }
        index
    }

    /// Search names and full names, case- and accent-insensitively.
    ///
    /// Returns matches ranked by how closely they match, **never** a single
    /// silent best guess: with 7,361 indicators, answering the wrong question
    /// confidently is the failure mode that matters.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> SearchHits {
        self.search_under(None, query, limit).unwrap_or_default()
    }

    /// [`Self::search`] over the elements below the one with the key `parent`, at any
    /// depth, or over the whole dimension for `None`. `None` when no element has that key.
    #[must_use]
    pub fn search_under(
        &self,
        parent: Option<&str>,
        query: &str,
        limit: usize,
    ) -> Option<SearchHits> {
        let needle = fold(query);
        let scope: Vec<(Vec<&str>, &Element)> = match parent {
            None => self.roots.iter().flat_map(Element::walk).collect(),
            Some(key) => {
                let (above, element) = self.located(key)?;
                element
                    .walk()
                    .into_iter()
                    .skip(1)
                    .map(|(below, node)| {
                        let mut path = above.clone();
                        path.extend(below.into_iter().skip(1));
                        (path, node)
                    })
                    .collect()
            }
        };
        if needle.is_empty() {
            return Some(SearchHits::default());
        }

        // A hit is ranked on what the scan already holds; the answer's `Match`, with its
        // cloned attribution and joined path, is built only for the hits returned. A broad
        // query on the 7,361-element indicator dimension matches thousands of elements and
        // returns twenty (#198).
        let mut hits: Vec<(u8, usize, Vec<&str>, &Element)> = Vec::new();
        for (path, element) in scope {
            let name = fold(&element.name);
            let full = element.full_name.as_deref().map(fold).unwrap_or_default();

            // Rank: exact name, then name prefix, then name contains, then
            // full-name contains. Leaves outrank headings at equal rank.
            let rank = if name == needle {
                0
            } else if name.starts_with(&needle) {
                1
            } else if name.contains(&needle) {
                2
            } else if full.contains(&needle) {
                3
            } else {
                continue;
            };
            let rank = rank * 2 + u8::from(!element.is_measurable());
            hits.push((rank, element.name.len(), path, element));
        }

        // Stable: equal ranks keep the walk's order.
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let total_matched = hits.len();
        Some(SearchHits {
            matches: hits
                .into_iter()
                .take(limit)
                .map(|(_, _, path, element)| match_of(&path, element))
                .collect(),
            total_matched,
        })
    }

    /// The direct children of the element with the key `parent`, or the top level for
    /// `None`, in the portal's order. `total_matched` counts them all. `None` when no
    /// element has that key.
    #[must_use]
    pub fn children_of(&self, parent: Option<&str>, limit: usize) -> Option<SearchHits> {
        let (above, children): (Vec<&str>, &[Element]) = match parent {
            None => (Vec::new(), &self.roots),
            Some(key) => {
                let (path, element) = self.located(key)?;
                (path, &element.children)
            }
        };
        Some(SearchHits {
            matches: children
                .iter()
                .take(limit)
                .map(|child| {
                    let mut path = above.clone();
                    path.push(&child.name);
                    match_of(&path, child)
                })
                .collect(),
            total_matched: children.len(),
        })
    }

    /// The first element with `key`, as [`Self::by_key`] finds it, with its path of names
    /// from the top level down to itself.
    fn located(&self, key: &str) -> Option<(Vec<&str>, &Element)> {
        let found = self.by_key(key)?;
        self.roots
            .iter()
            .flat_map(Element::walk)
            .find(|(_, element)| std::ptr::eq(*element, found))
    }

    /// Resolve a query to exactly one element, or fail with suggestions.
    ///
    /// # Errors
    ///
    /// [`InsError::NotFound`] when nothing matches, **and also when the best
    /// match is not an exact one** — the suggestions are returned instead. A
    /// statistic attributed to the wrong indicator is worse than no statistic.
    pub fn resolve(&self, query: &str, kind: &'static str) -> Result<Match, InsError> {
        let matches = self.search(query, 5).matches;
        if let Some(first) = matches.first()
            && fold(&first.name) == fold(query)
        {
            return Ok(first.clone());
        }
        Err(InsError::NotFound {
            kind,
            query: query.to_owned(),
            suggestions: matches
                .iter()
                .map(|m| format!("{} [{}]", m.path, m.key))
                .collect(),
        })
    }
}

/// Build an element from its start tag.
fn element_from(e: &quick_xml::events::BytesStart<'_>) -> Element {
    Element {
        key: xml::attr(e, "KEY"),
        name: xml::attr(e, "NAME"),
        full_name: xml::opt_attr(e, "FULLNAME"),
        iso: xml::opt_attr(e, "ISO"),
        attribution: Attribution {
            sources: xml::opt_attr(e, "SOURCES"),
            unit: xml::opt_attr(e, "UNIT"),
            methodology: xml::opt_attr(e, "METHODOLOGY"),
            comment: xml::opt_attr(e, "COMMENT"),
            timestamp: xml::opt_attr(e, "TIMESTAMP"),
        },
        calculated: e
            .attributes()
            .flatten()
            .find(|a| a.key.as_ref() == "ISCALCULATED")
            .map(|a| !a.value.trim().is_empty()),
        children: Vec::new(),
    }
}

/// The hit an element makes, given its path of names from the top level down to itself.
fn match_of(path: &[&str], element: &Element) -> Match {
    Match {
        key: element.key.clone(),
        name: xml::tidy(&element.name),
        path: path.join(" > "),
        measurable: element.is_measurable(),
        children: element.children.len(),
        calculated: element.calculated,
        attribution: element.attribution.clone(),
        ins_code: governorate_of(element).map(|g| g.ins_code.to_owned()),
        iso_code: governorate_of(element).map(|g| g.iso_code.to_owned()),
    }
}

/// Lowercase and strip the accents French indicator names are full of.
use tn_mcp_common::fold;

/// Parse a `GetDimensionElements` response.
///
/// # Errors
///
/// [`InsError::DtdRefused`], [`InsError::PortalStatus`] or
/// [`InsError::Malformed`] — the last also when elements nest more than
/// 32 levels deep or number more than 100,000, which no real dimension comes near
/// and a hostile one would use to exhaust the stack or the memory of whatever walks it
/// (#258).
pub fn parse_dimension_elements(body: &str) -> Result<DimensionElements, InsError> {
    xml::reject_dtd(body, OP)?;

    let mut reader = quick_xml::reader::Reader::from_str(body);
    reader.config_mut().trim_text(false);

    let mut attributes = Vec::new();
    let mut roots: Vec<Element> = Vec::new();
    let mut stack: Vec<Element> = Vec::new();
    let mut id = None;
    let mut name = None;
    let mut root_seen = false;
    let mut count: usize = 0;
    let mut buf = Vec::new();

    // Counts one more element, nested `depth` levels down, and refuses past either cap.
    let mut admit = |depth: usize| -> Result<(), InsError> {
        count += 1;
        if depth > MAX_ELEMENT_DEPTH {
            return Err(InsError::Malformed {
                operation: OP,
                detail: format!(
                    "elements nest more than {MAX_ELEMENT_DEPTH} levels deep; \
                     no recorded INS dimension nests more than seven"
                ),
            });
        }
        if count > MAX_ELEMENTS {
            return Err(InsError::Malformed {
                operation: OP,
                detail: format!(
                    "more than {MAX_ELEMENTS} elements in one dimension; \
                     the largest recorded INS dimension has 7,361"
                ),
            });
        }
        Ok(())
    };

    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| InsError::Malformed {
                operation: OP,
                detail: e.to_string(),
            })?;

        match event {
            // `Empty` matters: a leaf element is `<Element .../>` and never
            // produces an `End`, so it must be closed here rather than waiting
            // for one that never arrives.
            Event::Empty(e) => {
                if e.name().as_ref() == "Element" {
                    admit(stack.len() + 1)?;
                    let leaf = element_from(&e);
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(leaf),
                        None => roots.push(leaf),
                    }
                } else if e.name().as_ref() == "Attribute" {
                    if let Some(a) = xml::opt_attr(&e, "Id") {
                        attributes.push(a);
                    }
                } else if e.name().as_ref() == "Dimension" {
                    xml::check_status(&xml::attr(&e, "Status"), OP)?;
                    root_seen = true;
                    id = xml::opt_attr(&e, "Id");
                    name = xml::opt_attr(&e, "Name").map(|n| xml::tidy(&n));
                }
            }
            Event::Start(e) => match e.name().as_ref() {
                "Dimension" => {
                    xml::check_status(&xml::attr(&e, "Status"), OP)?;
                    root_seen = true;
                    id = xml::opt_attr(&e, "Id");
                    name = xml::opt_attr(&e, "Name").map(|n| xml::tidy(&n));
                }
                "Attribute" => {
                    if let Some(a) = xml::opt_attr(&e, "Id") {
                        attributes.push(a);
                    }
                }
                "Element" => {
                    admit(stack.len() + 1)?;
                    stack.push(element_from(&e));
                }
                _ => {}
            },
            Event::End(e) if e.name().as_ref() == "Element" => {
                if let Some(done) = stack.pop() {
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(done),
                        None => roots.push(done),
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    xml::require_root(root_seen, "Dimension", OP)?;

    Ok(DimensionElements {
        id,
        name,
        attributes,
        roots,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #178: the sentence no longer prints the portal's `dd/mm/yyyy hh:mm:ss` unlabelled.
    #[test]
    fn the_attribution_labels_the_edit_time_and_writes_it_as_iso_8601() {
        let attribution = Attribution {
            sources: Some("Institut National de la Statistique".to_owned()),
            unit: Some("Million de dinars".to_owned()),
            methodology: None,
            comment: None,
            timestamp: Some("18/12/2025 14:18:45".to_owned()),
        };
        assert_eq!(
            attribution.describe(),
            "Source: Institut National de la Statistique; unit: Million de dinars; \
             indicator metadata last edited 2025-12-18T14:18:45 (no time zone stated)"
        );
        let odd = Attribution {
            timestamp: Some("soon".to_owned()),
            ..attribution
        };
        assert!(
            odd.describe()
                .ends_with("indicator metadata last edited soon (as published)")
        );
    }

    #[test]
    fn a_dimensions_weight_counts_every_level_of_its_tree() {
        // CODE-15: the dimension cache's byte budget weighs with this, and the indicator
        // tree is nested; a weigher that read only the roots would call it nearly free.
        fn element(name: &str, children: Vec<super::Element>) -> super::Element {
            super::Element {
                key: "1".to_owned(),
                name: name.to_owned(),
                full_name: None,
                iso: None,
                calculated: None,
                attribution: super::Attribution {
                    sources: None,
                    unit: None,
                    methodology: None,
                    comment: None,
                    timestamp: None,
                },
                children,
            }
        }
        let leaves = |n: usize| {
            (0..n)
                .map(|_| element(&"leaf".repeat(250), vec![]))
                .collect()
        };
        let dimension = |roots| super::DimensionElements {
            id: None,
            name: None,
            attributes: Vec::new(),
            roots,
        };
        let shallow = dimension(vec![element("root", vec![])]).approximate_bytes();
        let deep = dimension(vec![element(
            "root",
            vec![
                element("branch", leaves(100)),
                element("branch", leaves(100)),
            ],
        )])
        .approximate_bytes();
        // Two hundred leaves of a thousand bytes each, two levels down.
        assert!(deep >= shallow + 200_000, "{shallow} -> {deep}");
    }

    /// A truncated search says how much it left out.
    ///
    /// `search` ranks every node and then takes `limit`, and the discarded count went with
    /// them. `search_ins_indicators` has a caveat for *zero* matches and had none for this
    /// — the opposite silence, and the more misleading one, because an empty result
    /// announces itself while a truncated one is shaped exactly like a complete one.
    #[test]
    fn a_truncated_search_reports_how_many_it_left_out() {
        let ind = indicators();
        let all = ind.search("agricole", 1_000);
        assert!(
            all.total_matched > 3,
            "the fixture needs more than three `agricole` hits for this to test anything; \
             it has {}",
            all.total_matched
        );
        assert_eq!(
            all.dropped(),
            None,
            "nothing was cut off at a limit of 1000"
        );

        let capped = ind.search("agricole", 3);
        assert_eq!(capped.matches.len(), 3);
        assert_eq!(
            capped.total_matched, all.total_matched,
            "the total is what matched, not what was returned"
        );
        assert_eq!(capped.dropped(), Some(all.total_matched - 3));
    }

    /// An exact fit claims nothing was dropped.
    ///
    /// The edge that makes the caveat trustworthy: a guard that fires whenever
    /// `matches.len() == limit` would attach a truncation caveat to a complete answer,
    /// which tells a model to distrust something correct.
    #[test]
    fn a_search_that_exactly_fills_the_limit_does_not_claim_truncation() {
        let ind = indicators();
        let total = ind.search("agricole", 1_000).total_matched;
        let exact = ind.search("agricole", total);
        assert_eq!(exact.matches.len(), total);
        assert_eq!(
            exact.dropped(),
            None,
            "{total} of {total} is a complete answer, not a truncated one"
        );
    }

    /// A document with no `<Dimension>` came back as a dimension with no elements.
    ///
    /// Same shape as `parse_series`: the status attribute lives on the root, so a body
    /// without the root is never status-checked and never refused, and the caller is told
    /// the dimension is empty.
    #[test]
    fn a_response_without_a_dimension_root_is_refused_rather_than_read_as_empty() {
        for body in [
            r"<Fault><Reason>service unavailable</Reason></Fault>",
            r"<html><body>Maintenance</body></html>",
        ] {
            let err = parse_dimension_elements(body).expect_err(&format!("accepted: {body}"));
            assert!(
                matches!(err, InsError::Malformed { .. }),
                "{body} gave {err:?}"
            );
        }
    }

    /// A body of `depth` elements, each nested in the one before.
    fn nested_body(depth: usize) -> String {
        let mut body = String::with_capacity(depth * 40 + 64);
        body.push_str(r#"<Dimension Id="X" Status="Success">"#);
        for _ in 0..depth {
            body.push_str(r#"<Element KEY="1" NAME="n">"#);
        }
        for _ in 0..depth {
            body.push_str("</Element>");
        }
        body.push_str("</Dimension>");
        body
    }

    /// Runs `work` on a thread with a stack far smaller than a server worker's, so that
    /// recursion per level shows up as an abort at a depth a test can afford.
    fn on_a_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(work)
            .expect("spawn")
            .join()
            .expect("the work did not panic")
    }

    /// #258: a hundred thousand levels of nesting, about 3.5 MB and far inside the
    /// response cap, is refused with a typed error rather than parsed into a tree whose
    /// search or drop ends the process with a stack overflow.
    #[test]
    fn a_hundred_thousand_levels_of_nesting_are_refused_not_a_process_abort() {
        let detail = on_a_small_stack(|| {
            let body = nested_body(100_000);
            match parse_dimension_elements(&body) {
                Err(InsError::Malformed { detail, .. }) => detail,
                Err(other) => panic!("expected Malformed, got {other:?}"),
                Ok(parsed) => {
                    // Leak rather than drop: on the code this guards against, the drop
                    // itself would abort the test binary before the failure is reported.
                    let roots = parsed.roots.len();
                    std::mem::forget(parsed);
                    panic!("a 100,000-level dimension was accepted ({roots} root)");
                }
            }
        });
        assert!(
            detail.contains(&MAX_ELEMENT_DEPTH.to_string()),
            "the error should name the limit: {detail}"
        );
    }

    /// The depth cap is inclusive, and a tree at the cap is walked with its full path.
    #[test]
    fn a_dimension_nested_exactly_to_the_cap_parses_and_walks() {
        let parsed = parse_dimension_elements(&nested_body(MAX_ELEMENT_DEPTH)).unwrap();
        assert_eq!(parsed.len(), MAX_ELEMENT_DEPTH);
        let deepest = parsed
            .roots
            .first()
            .expect("one root")
            .walk()
            .into_iter()
            .map(|(path, _)| path.len())
            .max();
        assert_eq!(deepest, Some(MAX_ELEMENT_DEPTH));

        // One leaf below the cap is one level too many, written as an empty element.
        let mut too_deep = nested_body(MAX_ELEMENT_DEPTH);
        too_deep = too_deep.replacen(
            "</Element>",
            r#"<Element KEY="2" NAME="leaf"/></Element>"#,
            1,
        );
        assert!(matches!(
            parse_dimension_elements(&too_deep),
            Err(InsError::Malformed { .. })
        ));
    }

    /// A flat dimension wider than any real one is refused too: the walk's output and the
    /// cache's memory grow with the node count, and nothing else bounds it below 32 MiB.
    #[test]
    fn a_dimension_with_more_elements_than_the_cap_is_refused() {
        let mut body = String::from(r#"<Dimension Id="X" Status="Success">"#);
        for _ in 0..=MAX_ELEMENTS {
            body.push_str(r#"<Element KEY="1" NAME="n"/>"#);
        }
        body.push_str("</Dimension>");
        let err = parse_dimension_elements(&body).expect_err("accepted past the node cap");
        let InsError::Malformed { detail, .. } = &err else {
            panic!("expected Malformed, got {err:?}");
        };
        assert!(detail.contains(&MAX_ELEMENTS.to_string()), "{detail}");

        let at_cap = body.replacen(r#"<Element KEY="1" NAME="n"/>"#, "", 1);
        assert_eq!(
            parse_dimension_elements(&at_cap).unwrap().len(),
            MAX_ELEMENTS
        );
    }

    /// #258, the second half: whatever the parser lets through, nothing that reads or
    /// drops a tree recurses per level. A tree built directly, past any cap, is measured,
    /// searched by key and dropped on a small stack.
    #[test]
    fn a_deep_tree_is_counted_looked_up_and_dropped_without_recursion() {
        fn node(key: String, children: Vec<Element>) -> Element {
            Element {
                key,
                name: "n".to_owned(),
                full_name: None,
                iso: None,
                attribution: Attribution {
                    sources: None,
                    unit: None,
                    methodology: None,
                    comment: None,
                    timestamp: None,
                },
                calculated: None,
                children,
            }
        }
        on_a_small_stack(|| {
            let depth = 100_000;
            let mut tree = node(depth.to_string(), Vec::new());
            for level in (1..depth).rev() {
                tree = node(level.to_string(), vec![tree]);
            }
            let dimension = DimensionElements {
                id: None,
                name: None,
                attributes: Vec::new(),
                roots: vec![tree],
            };
            assert_eq!(dimension.len(), depth);
            assert!(dimension.by_key(&depth.to_string()).is_some());
            assert!(dimension.approximate_bytes() > depth);
            drop(dimension);
        });

        // `walk` builds a path per node, so it is exercised at a depth whose paths fit in
        // memory but whose recursion would not fit on this stack.
        on_a_small_stack(|| {
            let depth = 3_000;
            let mut tree = node(depth.to_string(), Vec::new());
            for level in (1..depth).rev() {
                tree = node(level.to_string(), vec![tree]);
            }
            let walked = tree.walk();
            assert_eq!(walked.len(), depth);
            assert_eq!(walked.last().map(|(path, _)| path.len()), Some(depth));
        });
    }

    /// The iterative walk keeps the recursive one's order — parent first, siblings in
    /// document order — because search breaks ties by it.
    #[test]
    fn the_walk_visits_a_parent_before_its_children_and_siblings_in_order() {
        let body = r#"<Dimension Id="X" Status="Success">
            <Element KEY="1" NAME="a">
              <Element KEY="2" NAME="b"><Element KEY="3" NAME="c"/></Element>
              <Element KEY="4" NAME="d"/>
            </Element>
            <Element KEY="5" NAME="e"/>
        </Dimension>"#;
        let parsed = parse_dimension_elements(body).unwrap();
        let walked: Vec<(String, String)> = parsed
            .roots
            .iter()
            .flat_map(Element::walk)
            .map(|(path, e)| (e.key.clone(), path.join("/")))
            .collect();
        assert_eq!(
            walked,
            [
                ("1", "a"),
                ("2", "a/b"),
                ("3", "a/b/c"),
                ("4", "a/d"),
                ("5", "e"),
            ]
            .map(|(k, p)| (k.to_owned(), p.to_owned()))
        );
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed.by_key("4").map(|e| e.name.as_str()), Some("d"));
    }

    const UNITS: &str = include_str!("../../../fixtures/ins/dimension_units.xml");
    const REGIONS: &str = include_str!("../../../fixtures/ins/dimension_regions.xml");
    const INDICATORS: &str = include_str!("../../../fixtures/ins/dimension_indicators_sample.xml");

    fn units() -> DimensionElements {
        parse_dimension_elements(UNITS).unwrap()
    }
    fn regions() -> DimensionElements {
        parse_dimension_elements(REGIONS).unwrap()
    }
    fn indicators() -> DimensionElements {
        parse_dimension_elements(INDICATORS).unwrap()
    }

    #[test]
    fn a_flat_dimension_parses_to_flat_roots() {
        let units = units();
        assert_eq!(units.id.as_deref(), Some("UNITS"));
        assert_eq!(units.roots.len(), 4);
        assert_eq!(
            units
                .roots
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["Unité", "Milliers", "Millions", "Milliards"]
        );
        assert!(units.roots.iter().all(Element::is_measurable));
    }

    #[test]
    fn the_indicator_dimension_is_a_tree_not_a_list() {
        // The finding that shaped this module: a flat parse would silently
        // lose 1,266 grouping nodes and all the paths that disambiguate names.
        let ind = indicators();
        assert!(ind.roots.len() >= 2, "expected top-level themes");

        let agriculture = ind
            .roots
            .iter()
            .find(|e| e.name == "Agriculture")
            .expect("Agriculture theme");
        assert!(
            !agriculture.children.is_empty(),
            "Agriculture must have children"
        );
        assert!(!agriculture.is_measurable(), "a heading is not measurable");

        let depth = agriculture
            .walk()
            .iter()
            .map(|(path, _)| path.len())
            .max()
            .unwrap_or(0);
        assert!(depth >= 4, "expected real nesting, got depth {depth}");
    }

    #[test]
    fn a_match_carries_the_path_that_makes_it_identifiable() {
        let ind = indicators();
        let hits = ind
            .search("Superficie agricole utilisée totale (SAU)", 5)
            .matches;
        let first = hits.first().expect("the SAU indicator");
        assert!(
            first.path.contains("Agriculture"),
            "path was {:?}",
            first.path
        );
        assert!(
            first.path.contains('>'),
            "expected a hierarchy in {:?}",
            first.path
        );
        assert!(first.measurable);
    }

    #[test]
    fn search_folds_accents_because_the_names_are_french() {
        let ind = indicators();
        // No accents typed, accented in the data.
        let hits = ind.search("superficie agricole irriguee", 5).matches;
        assert!(
            hits.iter().any(|m| m.name.contains("irriguée")),
            "accent folding failed: {:?}",
            hits.iter().map(|m| &m.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn leaves_outrank_headings_at_the_same_match_quality() {
        let ind = indicators();
        let hits = ind.search("agricole", 10).matches;
        assert!(!hits.is_empty());
        // A caller searching for a number wants the number, not the folder.
        let first_measurable = hits.iter().position(|m| m.measurable);
        let first_heading = hits.iter().position(|m| !m.measurable);
        if let (Some(m), Some(h)) = (first_measurable, first_heading) {
            assert!(m < h, "headings should not lead: {hits:#?}");
        }
    }

    #[test]
    fn resolve_refuses_to_guess_and_returns_suggestions() {
        // The exit criterion: fuzzy resolution returns suggestions, never a
        // silent guess. A statistic attributed to the wrong indicator is worse
        // than no statistic.
        let ind = indicators();
        let err = ind.resolve("superficie", "indicator").unwrap_err();
        let InsError::NotFound { suggestions, .. } = &err else {
            panic!("expected NotFound, got {err}");
        };
        assert!(!suggestions.is_empty(), "no suggestions offered");
        assert!(
            suggestions.iter().all(|s| s.contains('[')),
            "each suggestion must carry a selectable key: {suggestions:?}"
        );
    }

    #[test]
    fn an_exact_name_resolves() {
        let ind = indicators();
        let resolved = ind
            .resolve("Superficie agricole utilisée totale (SAU)", "indicator")
            .expect("exact names must resolve");
        assert!(!resolved.key.is_empty());
    }

    #[test]
    fn indicators_carry_the_attribution_the_family_requires() {
        let ind = indicators();
        let hits = ind.search("Superficie agricole irriguée totale", 3).matches;
        let m = hits.first().expect("a hit");
        assert!(
            m.attribution.has_source(),
            "this indicator has a real SOURCES value upstream"
        );
        let described = m.attribution.describe();
        assert!(described.starts_with("Source: "), "{described}");
        assert!(described.contains("Ministère"), "{described}");
    }

    #[test]
    fn a_missing_source_is_stated_rather_than_hidden() {
        // Grouping nodes have empty SOURCES. Saying "not stated" is honest;
        // omitting the line entirely would read as if none were needed.
        let attribution = Attribution {
            sources: None,
            unit: None,
            methodology: None,
            comment: None,
            timestamp: None,
        };
        assert!(!attribution.has_source());
        assert_eq!(attribution.describe(), "Source: not stated by the portal");
    }

    /// #224: a region hit that is one of the 24 governorates carries the institute's code and
    /// the ISO code; the country, a delegation and an indicator carry none; and every one of
    /// the 24 recorded governorate elements agrees with the gazetteer.
    #[test]
    fn a_governorate_hit_carries_its_codes_and_nothing_else_does() {
        let regions = regions();
        let sfax = regions.search("Gouvernorat de Sfax", 5).matches;
        let hit = sfax.first().expect("Sfax is found");
        assert_eq!(hit.key, "34");
        assert_eq!(hit.ins_code.as_deref(), Some("34"));
        assert_eq!(hit.iso_code.as_deref(), Some("TN-61"));
        let mut coded = 0;
        for element in regions.roots.iter().flat_map(Element::nodes) {
            if let Some(g) = governorate_of(element) {
                coded += 1;
                assert_eq!(Some(g.ins_code), Some(element.key.as_str()));
                assert_eq!(Some(g.iso_code), element.iso.as_deref());
            } else {
                assert!(
                    !element.name.starts_with("Gouvernorat"),
                    "`{}` is a governorate the gazetteer does not match",
                    element.name
                );
            }
        }
        assert_eq!(coded, 24);
        for other in ["Tunisie", "Délégation de Carthage"] {
            let hits = regions.search(other, 1).matches;
            let hit = hits.first().expect("found");
            assert_eq!(
                (hit.ins_code.as_deref(), hit.iso_code.as_deref()),
                (None, None)
            );
        }
        let hits = indicators().search("agricole", 1).matches;
        let indicator = hits.first().expect("found");
        assert!(indicator.ins_code.is_none() && indicator.iso_code.is_none());
    }

    #[test]
    fn regions_parse_with_their_iso_codes() {
        let regions = regions();
        let tunis = regions
            .roots
            .iter()
            .flat_map(Element::walk)
            .find(|(_, e)| e.name == "Gouvernorat de Tunis")
            .map(|(_, e)| e)
            .expect("Gouvernorat de Tunis");
        assert_eq!(tunis.iso.as_deref(), Some("TN-11"));
    }

    #[test]
    fn the_region_dimension_holds_the_whole_country_hierarchy() {
        let regions = regions();
        assert!(
            regions.len() > 2_000,
            "expected ~2374 region nodes, got {}",
            regions.len()
        );
        assert!(regions.by_key("0").is_some(), "key 0 is Tunisie");
    }

    #[test]
    fn an_empty_query_matches_nothing_rather_than_everything() {
        assert!(indicators().search("   ", 10).matches.is_empty());
    }
}
