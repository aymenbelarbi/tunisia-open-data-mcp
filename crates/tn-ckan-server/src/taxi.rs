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

use rmcp::handler::server::wrapper::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Clock as _, SystemClock};
use tn_ckan_client::{CkanClient, DatastoreQuery};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::columns::fold;
use crate::profile::{PortalId, PortalProfile};

/// The dataset holding every governorate's file.
const DATASET: &str = "taxis-collectifs";

/// Rows pulled from one resource in a call.
///
/// The largest resource surveyed holds 266 rows and the whole dataset 1,251, so
/// this reads everything with room to spare — and the cap is still stated when
/// it bites, because a portal that grows should not silently truncate.
const ROWS_PER_RESOURCE: u32 = 500;

/// The line window.
///
/// The whole dataset is 1,251 lines across 24 governorates, so 200 is roughly
/// "one governorate's worth" — the granularity a caller asking about taxi
/// routes actually works at.
const LINES: Window = Window::new(50, 200);

/// Arguments to `find_taxi_lines`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TaxiArgs {
    /// Substring to match against the line description, case- and
    /// accent-insensitively.
    ///
    /// Matched against the portal's text as sent. That text is Arabic script on
    /// most governorates and French on some, so a Latin query will not find an
    /// Arabic-only line and vice versa — search in the language the file uses.
    #[serde(default)]
    pub query: Option<String>,

    /// Governorate to restrict to, e.g. `Sfax`. Substring, case-insensitive.
    ///
    /// Taken from the resource title, not from the rows: the data itself does
    /// not name its governorate.
    #[serde(default)]
    pub governorate: Option<String>,

    /// How many lines to return, 1–200. Defaults to 50.
    #[serde(default)]
    pub limit: Option<u32>,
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
    /// The resource this came from.
    pub source_resource: String,
    /// True when this line was recovered from the resource's *column name*.
    ///
    /// The header row was consumed upstream, so one real line per governorate
    /// lives there instead of in the rows. Flagged rather than hidden: it is
    /// the same data, arrived by a different route.
    pub from_consumed_header: bool,
}

/// What `find_taxi_lines` returns.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TaxiLines {
    /// The lines.
    pub lines: Vec<TaxiLine>,
    /// How many matched before the limit.
    pub matched: usize,
    /// Resources read.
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
    let lowered = fold(title);
    let at = lowered.find("gouvernorat")? + "gouvernorat".len();
    let rest = title.get(at..)?.trim_start();
    let rest = rest
        .strip_prefix("de ")
        .or_else(|| rest.strip_prefix("De "))
        .or_else(|| rest.strip_prefix("d'"))
        .or_else(|| rest.strip_prefix("d’"))
        .or_else(|| rest.strip_prefix("D'"))
        .unwrap_or(rest)
        .trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// Whether a line matches the caller's filters.
#[must_use]
pub(crate) fn keeps(line: &TaxiLine, query: Option<&str>, governorate: Option<&str>) -> bool {
    if let Some(needle) = query
        && !fold(&line.description).contains(&fold(needle))
    {
        return false;
    }
    if let Some(needle) = governorate {
        let Some(actual) = &line.governorate else {
            return false;
        };
        if !fold(actual).contains(&fold(needle)) {
            return false;
        }
    }
    true
}

/// Provenance for this tool.
fn envelope<T>(data: T) -> ResultEnvelope<T> {
    ResultEnvelope::for_portal(
        data,
        "transport",
        PortalProfile::of(PortalId::Transport).base_url,
        SystemClock.now_unix(),
    )
}

/// Search the collective-taxi lines.
///
/// # Errors
///
/// [`ToolFailure`] when the dataset cannot be read at all. A single resource
/// that will not answer is counted and reported, not fatal.
pub async fn find_lines(
    client: &Arc<CkanClient>,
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

    let wanted: Vec<(&str, String, Option<String>)> = package
        .resources
        .iter()
        .filter(|r| r.datastore_active)
        .map(|r| {
            let title = r.name.clone().unwrap_or_default();
            let governorate = governorate_of(&title);
            (r.id.as_str(), title, governorate)
        })
        // Filtering by governorate before fetching turns twenty requests into
        // one when the caller named a governorate, which is the common case.
        .filter(|(_, _, governorate)| {
            args.governorate.as_deref().is_none_or(|needle| {
                governorate
                    .as_ref()
                    .is_some_and(|g| fold(g).contains(&fold(needle)))
            })
        })
        .collect();

    let query = DatastoreQuery::new(ROWS_PER_RESOURCE);
    let pages = futures::future::join_all(
        wanted
            .iter()
            .map(|(id, _, _)| client.datastore_query(id, &query)),
    )
    .await;

    let mut lines = Vec::new();
    let mut empty = Vec::new();
    let mut unreadable = 0_usize;
    let mut truncated = false;

    for ((_, title, governorate), page) in wanted.iter().zip(pages) {
        let Ok(page) = page else {
            unreadable += 1;
            continue;
        };
        let Some(column) = page
            .fields
            .iter()
            .map(|f| f.id.as_str())
            .find(|id| *id != "_id")
        else {
            continue;
        };

        // The consumed header row, recovered. Without this, one real line per
        // governorate exists only as a column name and is never returned.
        let header = TaxiLine {
            description: clean.text(column.trim()),
            governorate: clean.optional(governorate.as_deref()),
            source_resource: clean.text(title),
            from_consumed_header: true,
        };
        if keeps(&header, args.query.as_deref(), args.governorate.as_deref()) {
            lines.push(header);
        }

        if page.records.is_empty() {
            empty.push(title.clone());
            continue;
        }
        if page.records.len() as u32 >= ROWS_PER_RESOURCE {
            truncated = true;
        }
        for record in &page.records {
            let Some(text) = record.get(column).and_then(serde_json::Value::as_str) else {
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let line = TaxiLine {
                description: clean.text(text),
                governorate: clean.optional(governorate.as_deref()),
                source_resource: clean.text(title),
                from_consumed_header: false,
            };
            if keeps(&line, args.query.as_deref(), args.governorate.as_deref()) {
                lines.push(line);
            }
        }
    }

    let resources_read = wanted.len();
    let matched = lines.len();
    let over_limit = matched > limit;
    lines.truncate(limit);

    let mut governorates: Vec<String> =
        lines.iter().filter_map(|l| l.governorate.clone()).collect();
    governorates.sort_unstable();
    governorates.dedup();

    let mut result = envelope(TaxiLines {
        lines,
        matched,
        resources_read,
        governorates,
    });

    // On every result, always. The column names on this dataset are not column
    // names — they are data that lost its row — and a caller comparing these
    // against a well-formed table needs to know that.
    result = result.with_caveat(Caveat::UncertainHeader {
        detail: "every resource in `taxis-collectifs` consumed its header row into its \
                 column name, so there are no origin, destination or line-id fields. Each \
                 line is one free-text description, returned verbatim and never split"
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
                "{} of the {resources_read} resources read hold no rows at all and \
                 contributed only their header line: {}",
                empty.len(),
                empty.join("; ")
            ),
        });
    }
    if unreadable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!("{unreadable} of the {resources_read} resources did not answer"),
        });
    }
    if over_limit {
        result = result.with_caveat(Caveat::Truncated {
            returned: limit,
            limit,
        });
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

/// [`find_lines`], wrapped for a tool return.
///
/// # Errors
///
/// As [`find_lines`].
pub(crate) async fn find_lines_json(
    client: &Arc<CkanClient>,
    args: &TaxiArgs,
) -> Result<Json<ResultEnvelope<TaxiLines>>, ToolFailure> {
    find_lines(client, args).await.map(Json)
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

    fn line(description: &str, governorate: Option<&str>) -> TaxiLine {
        TaxiLine {
            description: description.to_owned(),
            governorate: governorate.map(ToOwned::to_owned),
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
}
