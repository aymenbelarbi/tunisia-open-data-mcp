//! Collective taxi lines, from a dataset that lost its header row twenty times.
//!
//! # What the survey found, and how it changed the tool
//!
//! MCP-04 § 5 asks for `findtaxilines`, answering "which taxi lines depart from
//! governorate A" and "what is the origin and destination for line L". The
//! second question cannot be answered, and the survey is why.
//!
//! `taxis-collectifs` has **21 resources, 20 DataStore-active**, and every one
//! of the twenty has *exactly one column whose name is the first taxi line's
//! description*. The header row was consumed into the column name, once per
//! governorate file — not on one resource, as `KNOWN-LIMITATIONS.md` used to
//! say, but on all of them.
//!
//! ```text
//! column: "lkhT.shbw wdy llyl-lmnTq@ lSn`y@ bqSr ls`yd-mstshf~ lTfl bb s`d"
//! row 1 : "سوق الدواب-حي النسمة(عبر مفترق حي 20 مارس و شارع إبن بطوطة)"
//! ```
//!
//! So there is no origin column, no destination column and no line id — one
//! free-text blob per row, sometimes Arabic script, sometimes French, sometimes
//! a numbered list with embedded newlines. **Splitting those on `-` to
//! manufacture origin and destination is exactly what this project refuses to
//! do for PDF tables**: it would produce fields nobody can check against the
//! source.
//!
//! # What is answerable
//!
//! The governorate is in the *resource title*, not the data, and it is reliable
//! — 19 of them parse. So: text search over line descriptions, scoped by
//! governorate, returning the portal's text verbatim.
//!
//! # The header row is data, and skipping it loses a line
//!
//! Because the header was consumed, each resource's column *name* is a real
//! taxi line that no row contains. Reading only the rows silently drops one
//! line per governorate — twenty lines. They are returned, flagged
//! [`TaxiLine::from_consumed_header`], so a caller can see why that one looks
//! different from the rest.
//!
//! Six of the twenty resources hold **zero rows**. They are named in a caveat
//! rather than quietly contributing nothing.
//!
//! Evidence: `fixtures/ckan/transport_taxi_schemas.json`.

use std::sync::Arc;

use futures::StreamExt as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_ckan_client::{CkanClient, DatastoreQuery};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::columns::fold;
use crate::profile::PortalId;

/// The dataset holding every governorate's file.
const DATASET: &str = "taxis-collectifs";

/// Rows pulled from one resource in a call.
///
/// The largest resource surveyed holds 266 rows and the whole dataset 1,251, so
/// this reads everything with room to spare — and the cap is still stated when
/// it bites, because a portal that grows should not silently truncate.
const ROWS_PER_RESOURCE: u32 = 500;

/// The most line files one call reads (#362).
///
/// The dataset holds 21 files today, 20 of them DataStore-active, and a call makes one
/// request for the dataset and one per file it reads. Without a cap a dataset that grew
/// would grow every call with it. Twice today's count leaves room for a portal that adds
/// governorates; files past the cap are named in a caveat, never dropped silently. A
/// governorate filter narrows the files before the cap applies.
const MAX_LINE_FILES: usize = 40;

/// The line window.
///
/// The whole dataset is 1,251 lines, held in the files of 13 of the 19 governorates that
/// have one, so 200 is roughly "one governorate's worth" — the granularity a caller
/// asking about taxi routes actually works at.
const LINES: Window = Window::new(50, 200);

/// Arguments to `find_taxi_lines`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TaxiArgs {
    /// Substring to match against the line description, case- and
    /// accent-insensitively.
    ///
    /// Matched against the portal's text as sent. That text is Arabic script on
    /// most governorates and French on some, so a Latin query will not find an
    /// Arabic-only line and vice versa — search in the language the file uses, and
    /// never in English.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,

    /// Governorate to restrict to, e.g. `Sfax` or `صفاقس`: French, Arabic, a common Latin
    /// spelling, or an ISO 3166-2:TN code (`TN-61`). Each line says in `match_kind` how it
    /// matched. A name that is not a governorate matches only by whole words, so `Tunisie`
    /// is not `Tunis`.
    ///
    /// Taken from the resource title, not from the rows: the data itself does
    /// not name its governorate.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub governorate: Option<String>,

    /// How many lines to return, 1–200. Defaults to 50.
    #[serde(default)]
    #[schemars(transform = LINES.schema())]
    pub limit: Option<u32>,
    /// Lines to skip: the `next_offset` a result gave.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// One collective-taxi line, as the portal wrote it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TaxiLine {
    /// The line, verbatim. Usually a route: stops separated by dashes.
    ///
    /// **Not parsed into origin and destination.** The portal publishes one
    /// free-text field, and splitting it would invent structure that cannot be
    /// checked against the source.
    pub description: String,
    /// The governorate, from the resource title.
    pub governorate: Option<String>,
    /// The institute's code for that governorate, from the gazetteer (#224), not from the
    /// portal. Absent when the title names no governorate the gazetteer knows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ins_code: Option<String>,
    /// The ISO 3166-2:TN code of the same governorate, from the same gazetteer row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso_code: Option<String>,
    /// How the `governorate` filter matched this line's governorate: `code`, `name`, `alias`
    /// or `words` (#228). Absent when no governorate filter was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_kind: Option<&'static str>,
    /// The resource this came from.
    pub source_resource: String,
    /// True when this line was recovered from the resource's *column name*.
    ///
    /// The header row was consumed upstream, so one real line per governorate
    /// lives there instead of in the rows. Flagged rather than hidden: it is
    /// the same data, arrived by a different route.
    pub from_consumed_header: bool,
}

/// The fields of a taxi answer that are not the portal's own values (#184, #224): the lines of
/// several resources put into one list, the governorate read from each resource's title, the
/// gazetteer's codes joined to it, the way a governorate filter matched, and the flag for a
/// line recovered from a column name. `description` and `source_resource` are the portal's.
pub(crate) const TAXI_FIELD_CLASSES: &[(&str, tn_mcp_common::FieldClass)] = &[
    ("lines[]", tn_mcp_common::FieldClass::Merged),
    ("lines[].governorate", tn_mcp_common::FieldClass::Calculated),
    ("lines[].ins_code", tn_mcp_common::FieldClass::Merged),
    ("lines[].iso_code", tn_mcp_common::FieldClass::Merged),
    ("lines[].match_kind", tn_mcp_common::FieldClass::Calculated),
    (
        "lines[].from_consumed_header",
        tn_mcp_common::FieldClass::Calculated,
    ),
];

/// The derived fields the taxi tool declares, for the conformance inventory.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, tn_mcp_common::FieldClass)> {
    TAXI_FIELD_CLASSES
        .iter()
        .map(|(path, class)| ("find_taxi_lines", *path, *class))
        .collect()
}

/// The gazetteer's two codes for the governorate a title names, when it is one.
fn codes_of(governorate: Option<&str>) -> (Option<String>, Option<String>) {
    let found = governorate.and_then(tn_mcp_common::governorate);
    (
        found.map(|g| g.ins_code.to_owned()),
        found.map(|g| g.iso_code.to_owned()),
    )
}

/// What `find_taxi_lines` returns.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TaxiLines {
    /// The lines.
    pub lines: Vec<TaxiLine>,
    /// How many matched before the limit.
    pub matched: usize,
    /// Offset for the next page, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// Resources that answered and contributed at least their header line. Not the number
    /// attempted: a resource that did not answer, or that has no column to read a line
    /// from, is left out of it and is named in a caveat (#158).
    pub resources_read: usize,
    /// Governorates represented in the result.
    pub governorates: Vec<String>,
}

/// Pull the governorate out of a resource title.
///
/// Titles read `LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax`, with `de`,
/// `d'` or neither. 19 of the 21 resources parse; the rest return `None` rather
/// than a guess.
#[must_use]
pub(crate) fn governorate_of(title: &str) -> Option<String> {
    // # The offset has to come from the string it indexes
    //
    // This used to `fold(title)`, find `gouvernorat` in the folded copy, and slice the
    // **original** at that index. `fold` shifts byte offsets in three separate ways: it
    // trims leading whitespace, it lowercases (which can change a character's length),
    // and it maps two-byte accented characters onto one-byte ASCII. Any accent or leading
    // space before the word moves the original's offset away from the folded one.
    //
    // What that produces is not an error. `title.get(at..)` lands inside the word — so a
    // title reading `Réseau — Gouvernorat de Béja` yields a governorate of `at de Béja`,
    // or `None` when the shifted index is not a character boundary, and the line is
    // reported as having no governorate at all.
    //
    // Searched here in the original, case-insensitively. `gouvernorat` is pure ASCII, so
    // accent folding has nothing to do with *finding* it, and `i + NEEDLE.len()` is a
    // character boundary by construction.
    const NEEDLE: &str = "gouvernorat";
    let at = title
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| {
            title
                .as_bytes()
                .get(*i..i.saturating_add(NEEDLE.len()))
                .is_some_and(|window| window.eq_ignore_ascii_case(NEEDLE.as_bytes()))
        })
        .map(|i| i.saturating_add(NEEDLE.len()))?;
    let rest = title.get(at..)?.trim_start();
    // Case-insensitively, rather than by listing spellings. The list held `de `, `De `,
    // `d'`, `d’` and `D'` — five of the eight it would need — so `GOUVERNORAT DE SFAX`
    // came back as `DE SFAX`, a governorate name no filter will ever match. Enumerating
    // capitalisations is the same mistake as uppercasing `res_format`: the portal chooses
    // the case and there is no list that stays complete.
    let rest = ["de ", "d'", "d’"]
        .iter()
        .find_map(|prefix| {
            let head = rest.get(..prefix.len())?;
            head.eq_ignore_ascii_case(prefix)
                .then(|| rest.get(prefix.len()..))
                .flatten()
        })
        .unwrap_or(rest)
        .trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// Whether a line matches the caller's filters.
#[cfg(test)]
#[must_use]
pub(crate) fn keeps(line: &TaxiLine, query: Option<&str>, governorate: Option<&str>) -> bool {
    kept(line, query, governorate).is_some()
}

/// The line's match-kind label when it matches the caller's filters (`""` with no governorate
/// filter), `None` when it does not.
fn kept(line: &TaxiLine, query: Option<&str>, governorate: Option<&str>) -> Option<&'static str> {
    if let Some(needle) = query
        && !fold(&line.description).contains(&fold(needle))
    {
        return None;
    }
    let mut label = "";
    if let Some(needle) = governorate {
        let actual = line.governorate.as_ref()?;
        // The resource titles name governorates in French; a caller may write Arabic
        // or a Latin spelling of it. `صفاقس` reaches `Sfax` (TOOL-17).
        // A typed match: the label says whether it was a code, a name, an alias or whole
        // words, and `Tunisie` is not `Tunis` (#228).
        match tn_mcp_common::match_place(actual, needle) {
            tn_mcp_common::PlaceMatch::Match(kind) => label = kind.as_str(),
            _ => return None,
        }
    }
    Some(label)
}

/// Search the collective-taxi lines.
///
/// # Errors
///
/// [`ToolFailure`] when the dataset cannot be read at all. A single resource
/// that will not answer is counted and reported, not fatal.
pub async fn find_lines(
    client: &Arc<CkanClient>,
    cache: &crate::fanout::FanOutCache,
    args: &TaxiArgs,
) -> Result<ResultEnvelope<TaxiLines>, ToolFailure> {
    let limit = LINES.resolve_usize(args.limit);
    // Every string below is portal-authored: route descriptions written by
    // twenty different governorate offices, in two scripts, at whatever length
    // they chose. It is the least structured text this family returns, and
    // until 2026-08-04 it was returned raw while carrying a caveat that said
    // it had been cleaned.
    let mut clean = Sanitiser::new(Budget::default());
    let package = client.package_show(DATASET).await?;

    let all: Vec<(&str, String, Option<String>)> = package
        .resources
        .iter()
        .filter(|r| r.datastore_active)
        .map(|r| {
            let title = r.name.clone().unwrap_or_default();
            let governorate = governorate_of(&title);
            (r.id.as_str(), title, governorate)
        })
        .collect();
    // The governorates the titles do name, for the caveat when a filter matches none.
    let mut known: Vec<String> = all.iter().filter_map(|(_, _, g)| g.clone()).collect();
    known.sort_unstable();
    known.dedup();
    let matches_filter = |governorate: &Option<String>| {
        args.governorate.as_deref().is_none_or(|needle| {
            governorate
                .as_ref()
                .is_some_and(|g| tn_mcp_common::same_place(g, needle))
        })
    };
    let attributed_match = all.iter().any(|(_, _, g)| g.is_some() && matches_filter(g));
    // Filtering by governorate before fetching turns twenty requests into one when the
    // caller named a governorate, which is the common case. A resource whose title names
    // no governorate (the recorded Djerba and Ben Guerdane lines, both Medenine) cannot be
    // ruled out by its title, so it is read too, its lines carry no governorate, and a
    // caveat names it: dropping it silently told a Medenine caller there were no lines
    // (#284). No title-to-governorate override is kept, which would go stale.
    let mut wanted: Vec<(&str, String, Option<String>)> = all
        .into_iter()
        .filter(|(_, _, governorate)| governorate.is_none() || matches_filter(governorate))
        .collect();
    // Bounded (#362): the files past the cap are counted and named below.
    let beyond_cap = wanted.split_off(wanted.len().min(MAX_LINE_FILES));

    // One cached, single-flighted read per line resource, at most `FAN_OUT_CONCURRENCY` at
    // a time and within `FAN_OUT_BUDGET` (#160). A resource that did not answer is counted
    // with the kind of failure.
    let query = DatastoreQuery::new(ROWS_PER_RESOURCE);
    let ids: Vec<String> = wanted.iter().map(|(id, _, _)| (*id).to_owned()).collect();
    let deadline = tokio::time::Instant::now() + crate::fanout::FAN_OUT_BUDGET;
    let pages: Vec<_> = crate::fanout::read_each(
        client,
        cache,
        crate::fanout::Kind {
            portal: "transport",
            name: "taxi-lines",
        },
        &query,
        &ids,
        deadline,
    )
    .collect()
    .await;

    let mut lines = Vec::new();
    let mut empty = Vec::new();
    let mut unreadable_reads: Vec<crate::fanout::LegFailure> = Vec::new();
    let mut age = tn_mcp_common::CacheAge::NOW;
    let mut no_column: Vec<String> = Vec::new();
    let mut unattributed: Vec<String> = Vec::new();
    let mut blank_rows = 0_usize;
    let mut read = 0_usize;
    let mut truncated = false;

    for ((_, title, governorate), page) in wanted.iter().zip(pages) {
        let page = match page {
            Ok(leg) => {
                age = age.older(leg.age);
                leg.page
            }
            Err(failure) => {
                unreadable_reads.push(failure);
                continue;
            }
        };
        let Some(column) = page
            .fields
            .iter()
            .map(|f| f.id.as_str())
            .find(|id| *id != "_id")
        else {
            // Named in a caveat, so cleaned like every other copy of the title (SEC-10).
            no_column.push(clean.text(title));
            continue;
        };
        read += 1;

        // The consumed header row, recovered. Without this, one real line per
        // governorate exists only as a column name and is never returned.
        let (ins_code, iso_code) = codes_of(governorate.as_deref());
        let mut header = TaxiLine {
            description: clean.text(column.trim()),
            governorate: clean.optional(governorate.as_deref()),
            ins_code: ins_code.clone(),
            iso_code: iso_code.clone(),
            match_kind: None,
            source_resource: clean.text(title),
            from_consumed_header: true,
        };
        // An unattributed resource is not filtered on a governorate it does not name.
        let filter = governorate.as_ref().and(args.governorate.as_deref());
        if governorate.is_none() && args.governorate.is_some() {
            unattributed.push(clean.text(title));
        }
        if let Some(label) = kept(&header, args.query.as_deref(), filter) {
            header.match_kind = (!label.is_empty()).then_some(label);
            lines.push(header);
        }

        if page.records.is_empty() {
            // Named in a caveat, so cleaned like every other copy of the title (SEC-10).
            empty.push(clean.text(title));
            continue;
        }
        if page.records.len() as u32 >= ROWS_PER_RESOURCE {
            truncated = true;
        }
        for record in &page.records {
            let text = record
                .get(column)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty());
            let Some(text) = text else {
                // Counted, not skipped: a row with no text in the line column is not a line.
                blank_rows += 1;
                continue;
            };
            let mut line = TaxiLine {
                description: clean.text(text),
                governorate: clean.optional(governorate.as_deref()),
                ins_code: ins_code.clone(),
                iso_code: iso_code.clone(),
                match_kind: None,
                source_resource: clean.text(title),
                from_consumed_header: false,
            };
            if let Some(label) = kept(&line, args.query.as_deref(), filter) {
                line.match_kind = (!label.is_empty()).then_some(label);
                lines.push(line);
            }
        }
    }

    let unreadable = unreadable_reads.len();
    let attempted = wanted.len();
    let resources_read = read;
    let matched = lines.len();
    // A total order, so `next_offset` names the same line on every call. Lines arrived in
    // the order of the resources' concurrent answers and of the portal's rows, neither of
    // which is promised to repeat (review CORR-01).
    lines.sort_by(|a, b| {
        a.source_resource
            .cmp(&b.source_resource)
            .then_with(|| a.governorate.cmp(&b.governorate))
            .then_with(|| b.from_consumed_header.cmp(&a.from_consumed_header))
            .then_with(|| a.description.cmp(&b.description))
    });
    let offset = args.offset.unwrap_or(0) as usize;
    let (over_limit, next_offset) = tn_mcp_common::page(&mut lines, offset, limit)?;

    let mut governorates: Vec<String> =
        lines.iter().filter_map(|l| l.governorate.clone()).collect();
    governorates.sort_unstable();
    governorates.dedup();

    // Merged from several resources, so derived (#179).
    let mut result = PortalId::Transport
        .envelope_aged(
            TaxiLines {
                lines,
                matched,
                next_offset,
                resources_read,
                governorates,
            },
            age,
        )
        .derived()
        .with_field_classes(TAXI_FIELD_CLASSES);

    // Free text that found nothing: say which language to try next (ADR-0003, #360).
    if matched == 0
        && let Some(hint) = args
            .query
            .as_deref()
            .and_then(tn_mcp_common::no_match_caveat)
    {
        result = result.with_caveat(hint);
    }

    // On every result, always. The column names on this dataset are not column
    // names — they are data that lost its row — and a caller comparing these
    // against a well-formed table needs to know that.
    result = result.with_caveat(Caveat::UncertainHeader {
        detail: "every queryable resource in `taxis-collectifs` consumed its header row \
                 into its column name, so there are no origin, destination or line-id \
                 fields. Each line is one free-text description, returned verbatim and \
                 never split. Measured over the 20 that are DataStore-active; the 21st \
                 is not, and was never examined"
            .to_owned(),
    });
    result = result.with_caveat(Caveat::PortalSourcedText);
    // Untrusted is the default and is said above. This says something stronger
    // and rarer: text actually had to be altered to be safe to return.
    if clean.changed() {
        // `Sanitiser::REMOVED`, not a sentence written here. The constant exists
        // so the modules "do not each invent a slightly different sentence for
        // the same event", and this was the one of nine that had — it said "at
        // least one line" where the other eight say "at least one
        // portal-authored field", describing the same sanitisation.
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
    }
    if !empty.is_empty() {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} of the {attempted} resources attempted hold no rows at all and \
                 contributed only their header line: {}",
                empty.len(),
                empty.join("; ")
            ),
        });
    }
    if !beyond_cap.is_empty() {
        let titles: Vec<String> = beyond_cap
            .iter()
            .map(|(_, title, _)| clean.text(title))
            .collect();
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} of the {} line files were not read, because one call reads at most \
                 {MAX_LINE_FILES}: {}",
                beyond_cap.len(),
                beyond_cap.len() + attempted,
                titles.join("; ")
            ),
        });
    }
    if unreadable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unreadable} of the {attempted} resources did not answer: {}",
                crate::fanout::omitted_sentence(&unreadable_reads)
            ),
        });
    }
    if !no_column.is_empty() {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} of the {attempted} resources attempted answered with no column to read a \
                 line from, so they contributed nothing and are not counted in \
                 `resources_read`: {}",
                no_column.len(),
                no_column.join("; ")
            ),
        });
    }
    if !unattributed.is_empty() {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} resource(s) whose title names no governorate were read and are included \
                 without attribution, so their lines may belong to any governorate: {}",
                unattributed.len(),
                unattributed.join("; ")
            ),
        });
    }
    if let Some(needle) = args.governorate.as_deref()
        && !attributed_match
    {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "no resource title names the governorate {:?}, so it was not matched by title (resources with no governorate in their title are still read); the \
                 titles name: {}",
                clean.text(needle),
                known.join("; ")
            ),
        });
    }
    if blank_rows > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{blank_rows} row(s) held no text in their line column and were left out"
            ),
        });
    }
    if offset > 0 && unreadable > 0 {
        result = result.with_caveat(tn_mcp_common::unsteady_listing());
    }
    if let Some(caveat) = over_limit {
        result = result.with_caveat(caveat);
    }
    if truncated {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "at least one resource returned the full {ROWS_PER_RESOURCE}-row read cap; \
                 older lines may exist beyond it"
            ),
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn find_taxi_lines_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<TaxiArgs>("limit")
            .expect("`limit` is an argument of `TaxiArgs`");
        assert!(
            LINES.is_stated_by(&stated),
            "find_taxi_lines says `{stated}`, but returns {} unasked and {} at most",
            LINES.default_size(),
            LINES.max_size()
        );
    }

    /// A loopback transport portal holding the taxi dataset: `resources` resources named
    /// after governorates, each answering with the same `rows` lines.
    async fn taxi_portal(resources: &[&str], rows: &[&str]) -> Arc<CkanClient> {
        let listed: Vec<serde_json::Value> = resources
            .iter()
            .enumerate()
            .map(|(i, title)| {
                serde_json::json!({
                    "id": format!("00000000-0000-4000-8000-0000000000{i:02}"),
                    "name": title,
                    "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                })
            })
            .collect();
        let package = serde_json::json!({
            "success": true,
            "result": { "name": DATASET, "title": "Taxis collectifs", "resources": listed },
        });
        let column = "Ligne Tunis - Ariana";
        let records: Vec<serde_json::Value> = rows
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let mut row = serde_json::Map::new();
                row.insert("_id".to_owned(), serde_json::json!(i + 1));
                row.insert(column.to_owned(), serde_json::json!(text));
                serde_json::Value::Object(row)
            })
            .collect();
        let page = serde_json::json!({
            "success": true,
            "result": {
                "fields": [{ "id": "_id", "type": "int" }, { "id": column, "type": "text" }],
                "records": records,
                "total": rows.len(),
            },
        });
        let base = crate::server::tests::routing_portal(vec![
            ("package_show", package.to_string()),
            ("datastore_search", page.to_string()),
        ])
        .await;
        Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ))
    }

    /// `offset` reaches `find_taxi_lines`' paging, the pages do not overlap, and the
    /// order does not depend on the order the resources answered in (review TEST-13,
    /// CORR-01: the lines were never sorted).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn taxi_lines_page_in_a_fixed_order() {
        let client = taxi_portal(
            &["Taxis Sfax", "Taxis Ariana", "Taxis Gabès"],
            &["Ligne C", "Ligne A", "Ligne B"],
        )
        .await;
        let call = |offset: Option<u32>| TaxiArgs {
            query: None,
            governorate: None,
            limit: Some(4),
            offset,
        };
        let first = find_lines(&client, &crate::fanout::cache(), &call(None))
            .await
            .expect("page one");
        assert_eq!(first.data.matched, 12, "three headers and nine rows");
        assert_eq!(first.data.next_offset, Some(4));
        let second = find_lines(&client, &crate::fanout::cache(), &call(Some(4)))
            .await
            .expect("page two");
        let third = find_lines(&client, &crate::fanout::cache(), &call(Some(8)))
            .await
            .expect("page three");
        assert_eq!(third.data.next_offset, None);
        let all: Vec<(String, String)> = [first, second, third]
            .into_iter()
            .flat_map(|page| page.data.lines)
            .map(|l| (l.source_resource, l.description))
            .collect();
        let mut sorted = all.clone();
        sorted.sort();
        assert_eq!(all.len(), 12);
        assert_eq!(
            all.iter().collect::<std::collections::BTreeSet<_>>().len(),
            12,
            "a line came back on two pages"
        );
        assert_eq!(
            all.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(),
            sorted.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(),
            "lines are grouped by resource in a fixed order"
        );

        let past = find_lines(&client, &crate::fanout::cache(), &call(Some(12)))
            .await
            .expect_err("past the end");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
    }

    /// The partial-coverage caveats of an answer.
    fn notes(found: &ResultEnvelope<TaxiLines>) -> Vec<String> {
        found
            .caveats
            .iter()
            .filter_map(|c| match c {
                Caveat::PartialCoverage { detail } => Some(detail.clone()),
                _ => None,
            })
            .collect()
    }

    /// #284: a governorate filter no longer drops a resource whose title names no
    /// governorate without saying so (the recorded Djerba line, which is Medenine's).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_governorate_filter_reads_and_names_resources_whose_title_names_none() {
        let client = taxi_portal(
            &[
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax",
                "LIGNES DES TAXIS COLLECTIFS - Djerba",
            ],
            &["Ligne A"],
        )
        .await;
        let args = TaxiArgs {
            query: None,
            governorate: Some("Medenine".to_owned()),
            limit: Some(50),
            offset: None,
        };
        let found = find_lines(&client, &crate::fanout::cache(), &args)
            .await
            .expect("an answer");
        assert!(
            found
                .data
                .lines
                .iter()
                .any(|l| l.source_resource.contains("Djerba") && l.governorate.is_none()),
            "the Djerba line is dropped: {:?}",
            found.data.lines
        );
        assert!(
            found
                .data
                .lines
                .iter()
                .all(|l| !l.source_resource.contains("Sfax")),
            "Sfax is another governorate"
        );
        let notes = notes(&found);
        assert!(
            notes
                .iter()
                .any(|n| n.contains("names no governorate") && n.contains("Djerba")),
            "{notes:?}"
        );
    }

    /// #224: each line carries the gazetteer's two codes for the governorate its resource
    /// title names, declared as merged, and a title the gazetteer cannot place carries none.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_line_carries_the_codes_of_its_governorate() {
        let client = taxi_portal(
            &[
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax",
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Beja",
            ],
            &["Ligne A"],
        )
        .await;
        let args = TaxiArgs {
            query: None,
            governorate: None,
            limit: Some(50),
            offset: None,
        };
        let found = find_lines(&client, &crate::fanout::cache(), &args)
            .await
            .expect("an answer");
        let pair = |governorate: &str| {
            let line = found
                .data
                .lines
                .iter()
                .find(|l| l.governorate.as_deref() == Some(governorate))
                .expect("a line of that governorate");
            (line.ins_code.clone(), line.iso_code.clone())
        };
        assert_eq!(
            pair("Sfax"),
            (Some("34".to_owned()), Some("TN-61".to_owned()))
        );
        assert_eq!(
            pair("Beja"),
            (Some("21".to_owned()), Some("TN-31".to_owned()))
        );
        let json = serde_json::to_value(&found).expect("serialises");
        assert_eq!(
            json.get("field_classes"),
            Some(&serde_json::json!([
                {"path": "lines[]", "class": "merged"},
                {"path": "lines[].governorate", "class": "calculated"},
                {"path": "lines[].ins_code", "class": "merged"},
                {"path": "lines[].iso_code", "class": "merged"},
                {"path": "lines[].match_kind", "class": "calculated"},
                {"path": "lines[].from_consumed_header", "class": "calculated"},
            ]))
        );
        assert_eq!(codes_of(Some("Djerba")), (None, None));
        assert_eq!(codes_of(None), (None, None));
    }

    /// #228: a governorate filter says how each line matched, matches by code, name and alias,
    /// and never merges `Tunisie` with `Tunis` or a delegation with its governorate.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_governorate_filter_labels_its_match_and_never_merges_places() {
        let client = taxi_portal(
            &[
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax",
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Beja",
            ],
            &["Ligne A"],
        )
        .await;
        let kinds = |needle: &str| {
            let client = client.clone();
            let args = TaxiArgs {
                query: None,
                governorate: Some(needle.to_owned()),
                limit: Some(50),
                offset: None,
            };
            async move {
                let found = find_lines(&client, &crate::fanout::cache(), &args)
                    .await
                    .expect("an answer");
                let mut kinds: Vec<_> = found
                    .data
                    .lines
                    .iter()
                    .map(|l| (l.governorate.clone(), l.match_kind))
                    .collect();
                kinds.sort();
                kinds.dedup();
                kinds
            }
        };
        let sfax = |kind| vec![(Some("Sfax".to_owned()), Some(kind))];
        assert_eq!(kinds("Sfax").await, sfax("name"));
        assert_eq!(kinds("صفاقس").await, sfax("name"));
        assert_eq!(kinds("Safaqis").await, sfax("alias"));
        assert_eq!(kinds("TN-61").await, sfax("code"));
        assert_eq!(kinds("34").await, sfax("code"));
        assert!(
            kinds("Sfax Sud").await.is_empty(),
            "a delegation is not its governorate"
        );
        assert!(kinds("Tunisie").await.is_empty());
    }

    /// #284: a governorate no title names answers with a caveat saying so and listing the
    /// governorates the titles do name.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_governorate_that_matches_no_resource_is_explained() {
        let client = taxi_portal(
            &[
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax",
                "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Ariana",
            ],
            &["Ligne A"],
        )
        .await;
        let args = TaxiArgs {
            query: None,
            governorate: Some("Kebili".to_owned()),
            limit: Some(50),
            offset: None,
        };
        let found = find_lines(&client, &crate::fanout::cache(), &args)
            .await
            .expect("an answer");
        assert_eq!(found.data.matched, 0);
        let notes = notes(&found);
        assert!(
            notes
                .iter()
                .any(|n| n.contains("no resource title names") && n.contains("Sfax")),
            "{notes:?}"
        );
    }

    /// #158: a resource with no column to read a line from is named in a caveat and is
    /// not counted in `resources_read`; rows with no text are counted.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_column_less_resource_is_reported_and_not_counted_as_read() {
        let ids: Vec<String> = (0..3)
            .map(|i| format!("00000000-0000-4000-8000-0000000000{i:02}"))
            .collect();
        let listed: Vec<serde_json::Value> = ids
            .iter()
            .zip(["Taxis Sfax", "Taxis Ariana", "Taxis Gabès"])
            .map(|(id, title)| {
                serde_json::json!({
                    "id": id, "name": title,
                    "url": "http://example.invalid/r.csv", "datastore_active": true,
                })
            })
            .collect();
        let package = serde_json::json!({
            "success": true,
            "result": { "name": DATASET, "title": "Taxis collectifs", "resources": listed },
        });
        let with_column = serde_json::json!({
            "success": true,
            "result": {
                "fields": [{ "id": "_id", "type": "int" }, { "id": "Ligne A", "type": "text" }],
                "records": [
                    { "_id": 1, "Ligne A": "Ligne B" },
                    { "_id": 2, "Ligne A": "   " },
                    { "_id": 3, "Ligne A": null },
                ],
                "total": 3,
            },
        });
        let without_column = serde_json::json!({
            "success": true,
            "result": { "fields": [{ "id": "_id", "type": "int" }], "records": [], "total": 0 },
        });
        let bare = ids.get(1).cloned().expect("an id");
        let base = crate::server::tests::answering_portal(move |line| {
            if line.contains("package_show") {
                package.to_string()
            } else if line.contains(&bare) {
                without_column.to_string()
            } else {
                with_column.to_string()
            }
        })
        .await;
        let client = Arc::new(crate::server::tests::loopback_client_with(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ));
        let args = TaxiArgs {
            query: None,
            governorate: None,
            limit: Some(50),
            offset: None,
        };
        let found = find_lines(&client, &crate::fanout::cache(), &args)
            .await
            .expect("an answer");
        assert_eq!(
            found.data.resources_read, 2,
            "one of the three has no column"
        );
        let notes: Vec<&str> = found
            .caveats
            .iter()
            .filter_map(|c| match c {
                Caveat::PartialCoverage { detail } => Some(detail.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            notes
                .iter()
                .any(|d| d.contains("no column") && d.contains("Taxis Ariana")),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|d| d.starts_with("4 row(s) held no text")),
            "two blank and two null rows over the two readable resources: {notes:?}"
        );
    }

    fn line(description: &str, governorate: Option<&str>) -> TaxiLine {
        TaxiLine {
            description: description.to_owned(),
            governorate: governorate.map(ToOwned::to_owned),
            ins_code: None,
            iso_code: None,
            match_kind: None,
            source_resource: "r".to_owned(),
            from_consumed_header: false,
        }
    }

    #[test]
    fn a_governorate_is_read_out_of_the_resource_title() {
        // The three spellings the portal actually uses.
        assert_eq!(
            governorate_of("LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax").as_deref(),
            Some("Sfax")
        );
        assert_eq!(
            governorate_of("LIGNES DES TAXIS COLLECTIFS - gouvernorat d'Ariana").as_deref(),
            Some("Ariana")
        );
        assert_eq!(
            governorate_of("LIGNES DES TAXIS COLLECTIFS - gouvernorat Ben Arous").as_deref(),
            Some("Ben Arous")
        );
    }

    #[test]
    fn a_title_naming_no_governorate_returns_none_rather_than_a_guess() {
        assert_eq!(governorate_of("Lignes des taxis collectifs"), None);
        assert_eq!(governorate_of(""), None);
    }

    #[test]
    fn a_query_matches_arabic_and_latin_as_the_portal_wrote_them() {
        let arabic = line("سوق الدواب-حي النسمة", Some("Zaghouan"));
        assert!(keeps(&arabic, Some("سوق الدواب"), None));
        assert!(!keeps(&arabic, Some("souk"), None));

        let french = line("LIGNE : BORJ TOUIL-ARIANA VIA RAOUED***", Some("Ariana"));
        assert!(keeps(&french, Some("raoued"), None), "case-insensitive");
        assert!(keeps(&french, Some("BORJ"), None));
    }

    #[test]
    fn a_governorate_filter_excludes_a_line_that_has_none() {
        // A resource whose title does not parse cannot be claimed for any
        // governorate. Including it in a filtered result would attribute a
        // Tunis line to Sfax.
        let unknown = line("quelque part", None);
        assert!(!keeps(&unknown, None, Some("Sfax")));
        assert!(keeps(&unknown, None, None), "unfiltered, it still counts");
    }

    /// The titles name governorates in French; a caller may not (TOOL-17).
    #[test]
    fn a_governorate_filter_matches_in_either_script() {
        let sfax = line("LIGNE : SFAX-SAKIET EZZIT", Some("Sfax"));
        for asked in ["Sfax", "sfax", "صفاقس", "Safaqis"] {
            assert!(keeps(&sfax, None, Some(asked)), "{asked}");
        }
        assert!(!keeps(&sfax, None, Some("سوسة")));
        let kef = line("LIGNE : KEF-DAHMANI", Some("Kef"));
        for asked in ["الكاف", "Le Kef", "El Kef", "kef"] {
            assert!(keeps(&kef, None, Some(asked)), "{asked}");
        }
    }

    /// Every governorate a recorded resource title names is one the shared table knows,
    /// so an Arabic filter reaches it. A title spelling the table lacked would leave
    /// that governorate reachable in French only.
    #[test]
    fn every_recorded_title_names_a_governorate_the_table_knows() {
        let survey: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/transport_taxi_schemas.json"
        ))
        .expect("survey fixture");
        let titles: Vec<&str> = survey
            .get("resources")
            .and_then(serde_json::Value::as_array)
            .expect("resources")
            .iter()
            .filter_map(|r| r.get("name").and_then(serde_json::Value::as_str))
            .collect();
        let parsed: Vec<String> = titles.iter().filter_map(|t| governorate_of(t)).collect();
        assert!(parsed.len() >= 19, "{parsed:?}");
        for name in &parsed {
            let known = tn_mcp_common::governorate(name)
                .unwrap_or_else(|| panic!("`{name}` is not in the governorate table"));
            let line = line("x", Some(name));
            assert!(keeps(&line, None, Some(known.arabic)), "{name}");
        }
    }

    #[test]
    fn the_survey_says_what_this_module_claims_it_says() {
        let survey: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/transport_taxi_schemas.json"
        ))
        .expect("survey fixture");

        let get = |k: &str| {
            survey
                .get(k)
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
        };
        assert_eq!(get("resource_count"), 21);
        assert_eq!(get("datastore_active"), 20);
        assert_eq!(get("empty_resources"), 6, "six resources hold no rows");
        assert_eq!(get("total_rows"), 1_251);

        let resources = survey
            .get("resources")
            .and_then(serde_json::Value::as_array)
            .expect("resources");
        // The finding this whole module is shaped by: one column, everywhere.
        for r in resources {
            if r.get("datastore_active") != Some(&serde_json::Value::Bool(true)) {
                continue;
            }
            let fields = r
                .get("fields")
                .and_then(serde_json::Value::as_array)
                .expect("fields");
            assert_eq!(
                fields.len(),
                1,
                "a resource with more than one column would mean the header was not \
                 consumed there, and this module's whole premise would need re-checking"
            );
        }
    }

    #[test]
    fn every_governorate_in_the_survey_parses_out_of_its_title() {
        let survey: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/transport_taxi_schemas.json"
        ))
        .expect("survey fixture");
        let resources = survey
            .get("resources")
            .and_then(serde_json::Value::as_array)
            .expect("resources");

        let mut parsed = 0;
        for r in resources {
            let Some(title) = r.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if let Some(found) = governorate_of(title) {
                parsed += 1;
                assert_eq!(
                    Some(found.as_str()),
                    r.get("governorate").and_then(serde_json::Value::as_str),
                    "`{title}` parses differently here than in the survey"
                );
            }
        }
        // 19 of 21 titles name a governorate. The two that do not are left
        // unattributed rather than assigned to a neighbour.
        assert_eq!(parsed, 19);
    }

    /// A byte offset taken from a folded copy does not index the original.
    ///
    /// `fold` trims, lowercases and maps two-byte accented characters onto one-byte
    /// ASCII. Each of those moves every offset after it, and the index was used to slice
    /// the *unfolded* title — so an accent or a leading space anywhere before
    /// `Gouvernorat` cut the name in the wrong place. Real transport titles carry both.
    ///
    /// The failures are not loud: a wrong slice reads as a governorate named `at de Béja`,
    /// and an index that is not a character boundary makes `get` return `None`, so the
    /// line comes back with no governorate rather than a wrong one.
    #[test]
    fn an_accent_before_the_word_does_not_shift_the_name() {
        // Two bytes of `é` before the word, so a folded offset is one byte short.
        assert_eq!(
            governorate_of("Réseau — Gouvernorat de Béja").as_deref(),
            Some("Béja")
        );
        // Two accents, two bytes lost.
        assert_eq!(
            governorate_of("Réseau régional — Gouvernorat de Sfax").as_deref(),
            Some("Sfax")
        );
        // `fold` also trims, so leading whitespace shifts by itself.
        assert_eq!(
            governorate_of("   Gouvernorat de Sfax").as_deref(),
            Some("Sfax")
        );
        // And the plain case still works.
        assert_eq!(
            governorate_of("Lignes du Gouvernorat de Sfax").as_deref(),
            Some("Sfax")
        );
        // Case-insensitively, which is what the fold was there for.
        assert_eq!(
            governorate_of("LIGNES DU GOUVERNORAT DE SFAX").as_deref(),
            Some("SFAX")
        );
        // A title without the word yields nothing rather than a slice of itself.
        assert_eq!(governorate_of("Taxis collectifs — Béja"), None);
    }
}
