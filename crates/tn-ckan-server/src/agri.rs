//! Finding agridata's crop and water tables — not normalising them.
//!
//! # What the survey decided
//!
//! MCP-02 § 5 asks for `getcropproduction` and `getwaterresources` returning
//! normalised `CropProductionRecord` / `WaterResourceRecord` structs. Surveying
//! the corpus those would have to be built from says that cannot be done
//! honestly.
//!
//! Measured 2026-08-03 across every DataStore-active resource matching
//! `production`, `eau`, `barrage` or `peche`
//! (`fixtures/ckan/agridata_domain_schemas.json`):
//!
//! | | |
//! |---|---|
//! | Resources | **360** |
//! | Distinct schemas | **309** |
//! | Largest cluster | 12 resources, 187 rows |
//!
//! Nine of ten resources have a schema shared with nothing else. The crop and
//! unit are encoded in *column names* — `Production lait bovin (tonne)`,
//! `Amande_production_tonne`, `lmsHt lmbdhwr@ mn lqmH lSlb` — several tables
//! are pivots with years as columns, and some are transliterated Arabic. A
//! normalised record over that would need 309 mappings, most covering one
//! resource, and would quietly drop whatever it failed to map.
//!
//! # So these tools return where the data is, not what it says
//!
//! They answer "which queryable tables cover this subject, and what columns
//! will I get" — then the caller reads the one they want with
//! `query_tabular_dataset`. That is one extra round trip and no invented
//! taxonomy, against a normalised answer that would be wrong in ways nobody
//! could see.
//!
//! The filter is the useful part: DataStore-active, non-empty, **and** carrying
//! a resolvable year and place column, so what comes back is queryable rather
//! than merely present. **178 of the 360 pass it**, a figure pinned by
//! `the_survey_agrees_on_how_many_tables_are_queryable` so that loosening the
//! resolver shows up as a number rather than as a quietly different result set.
//!
//! # Why not pin a resource map
//!
//! [`crate::places`] and the transport stops pin resources because a handful
//! of them hold nearly all the rows. Here the top fifteen cover barely half,
//! and keyword classification is unreliable — `la-production-des-cereales`
//! lands in "water" on a naive title match, because its columns mention
//! irrigation. A pinned subset would answer "crop production in Bizerte" from
//! whichever tables happened to be pinned, with no way for the caller to know
//! what was missing. Reporting the whole matched set is the honest shape.

use std::sync::Arc;

use futures::StreamExt as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_ckan_client::{CkanClient, DatastoreQuery, SearchQuery};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser};

use crate::columns::{Field, fold, resolve};
use crate::profile::PortalId;

/// Datasets to pull per request from the catalogue before filtering.
///
/// Generous, because the filter below discards most of them: the cost that matters is the
/// per-resource schema fetch, which [`INSPECT_LIMIT`] bounds.
///
/// # This used to be the whole read, and the subjects are larger than it
///
/// One request of 200, and `datasets_matched` reported `found.count` — the true Solr
/// total, which for crop production is **403**. So the answer stated 403 and the tool had
/// looked at 200 of them, and the caveat offered as the remedy said *"narrow with `query`
/// to reach them"*.
///
/// `query` cannot reach them. It is not sent to Solr: it is applied by `matches()` to the
/// titles of the datasets that already came back, so narrowing filters the same 200. The
/// datasets past that row were unreachable through any argument the tool accepts, while
/// the result named their existence.
const SEARCH_ROWS: u32 = 200;

/// The most datasets pulled from the catalogue across all pages.
///
/// Sized so every subject this tool serves is read whole today — the largest is 403 — with
/// room to grow, and a hard stop so a subject that becomes enormous costs a bounded number
/// of requests. At [`SEARCH_ROWS`] that is at most five, and only the first is paid when a
/// subject is small.
///
/// Reaching it is not silent: the caller is told how many matched and how many were
/// considered.
const MAX_SEARCH_ROWS: u32 = 1_000;

/// Resources whose schema is fetched in one call.
///
/// One request each, so this is the tool's real cost. Twenty-five at the
/// portal client's 5 rps is a few seconds; the caller narrows with `query`
/// when they want more of a large subject. Whatever is left over is reported,
/// never silently dropped.
const INSPECT_LIMIT: usize = 25;

/// The subject a tool searches for, and the terms that find it.
///
/// Terms are the portal's French, and deliberately broad — the year/place
/// filter downstream does the discriminating, so a false positive here costs
/// one schema fetch rather than a wrong answer.
///
/// # Every term is `text:`-qualified, and that is not decoration
///
/// The first version of this module shipped `production OR peche OR recolte OR
/// rendement` and **returned nothing**. CKAN's bare `q` searches a narrow
/// default field with AND-ish minimum-should-match, so a bare `A OR B` is
/// *narrower* than `A` alone — measured on agridata:
///
/// | Query | Datasets |
/// |---|---|
/// | `production` | 387 |
/// | `production OR peche` | 50 |
/// | `text:production OR text:peche` | **403** |
///
/// `text` is Solr's catch-all field, and qualifying every term is what makes
/// `OR` mean union. The terms below are asserted against that expectation by
/// `every_subject_qualifies_its_terms`, because this failed silently once: the
/// tool answered, the answer was empty, and nothing said why.
#[derive(Debug, Clone, Copy)]
pub struct Subject {
    /// Name used in messages.
    pub label: &'static str,
    /// Free-text terms, `text:`-qualified so Solr unions them.
    pub terms: &'static str,
    /// A property of *this subject* that belongs in every result.
    ///
    /// Added for the cooperatives subject, where the honest statement is about
    /// coverage rather than about schemas: 13 of 24 governorates publish one,
    /// and a total taken from the tables reads as a national figure unless the
    /// result says otherwise. The generic caveats below describe the corpus and
    /// what this call skipped; none of them can say that.
    pub caveat: Option<&'static str>,
}

/// What the agridata schema survey found, as quoted in the result caveat that says the
/// tables are not reconciled. The caveat is built from these numbers, so a re-survey changes
/// one place (#264).
#[derive(Debug, Clone, Copy)]
pub struct SchemaSurvey {
    /// Distinct schemas among the surveyed resources.
    pub distinct_schemas: u32,
    /// Resources surveyed.
    pub resources: u32,
    /// When, as `YYYY-MM-DD`.
    pub measured: &'static str,
}

/// The survey behind "these tables are not reconciled with one another".
pub const SCHEMA_SURVEY: SchemaSurvey = SchemaSurvey {
    distinct_schemas: 309,
    resources: 360,
    measured: "2026-08-03",
};

/// What the cooperatives survey found, as quoted in [`COOPERATIVES`]' caveat. The caveat is a
/// `const` string and cannot be formatted from these; `the_cooperatives_caveat_quotes_its_survey`
/// fails when the two differ (#264).
#[derive(Debug, Clone, Copy)]
pub struct CooperativeSurvey {
    /// Governorates that published a cooperative dataset.
    pub governorates: u32,
    /// Governorates in Tunisia.
    pub governorates_in_total: u32,
    /// Datasets in the subject.
    pub datasets: u32,
    /// Tables returned among them.
    pub tables: u32,
    /// Producing organisations among those.
    pub organisations: u32,
    /// When, as `YYYY-MM-DD`.
    pub measured: &'static str,
}

/// The survey behind [`COOPERATIVES`]' caveat.
pub const COOPERATIVE_SURVEY: CooperativeSurvey = CooperativeSurvey {
    governorates: 13,
    governorates_in_total: 24,
    datasets: 16,
    tables: 9,
    organisations: 6,
    measured: "2026-08-17",
};

/// Crop, livestock and fisheries output. 403 datasets, measured 2026-08-03.
pub const CROP_PRODUCTION: Subject = Subject {
    label: "crop production",
    terms: "text:production OR text:peche OR text:recolte OR text:rendement",
    caveat: None,
};

/// Water: dams, aquifers, irrigation, supply. 191 datasets, measured 2026-08-03.
pub const WATER_RESOURCES: Subject = Subject {
    label: "water resources",
    terms: "text:eau OR text:barrage OR text:nappe OR text:irrigation OR text:puits",
    caveat: None,
};

/// Agricultural cooperatives — SMSA. 16 datasets, measured 2026-08-17.
///
/// # This subject is here because one word cost two wrong decisions
///
/// `listagriculturalcooperatives` was refused twice on the grounds that the
/// portal holds **one** cooperative dataset. It does, under `q=cooperative`.
/// The subject is titled in a different word entirely: every one of the
/// fourteen is some variant of *Sociétés **Mutuelles** de Services Agricoles*,
/// the term Tunisian law uses. Measured 2026-08-17:
///
/// | Query | Datasets |
/// |---|---|
/// | `cooperative` | 1 |
/// | `coopérative` | 3 |
/// | `SMSA` | 5 |
/// | `text:mutuelle` | **14** |
/// | the union below | **16** |
///
/// A caller — human or model — asking about Tunisian agricultural cooperatives
/// will type *cooperative*. That is the whole reason this tool exists rather
/// than leaving the subject to `search_tunisian_open_data`: the obvious query
/// returns a fourteenth of the data and nothing says so.
///
/// `text:smsa` currently adds nothing over `text:mutuelle` — Solr's catch-all
/// indexes both from the same titles — and is kept anyway, because a future
/// dataset named only `SMSA` would otherwise be invisible for the same reason
/// the others were. Recorded rather than pruned.
///
/// **`GDA` is deliberately not here.** *Groupements de Développement Agricole*
/// are a different legal form, and adding `text:gda` takes the subject from 16
/// datasets to 37 — a different question wearing this one's name. Issue #61.
pub const COOPERATIVES: Subject = Subject {
    label: "agricultural cooperatives",
    terms: "text:mutuelle OR text:smsa OR text:cooperative OR text:coopérative",
    caveat: Some(
        "coverage is regional, not national: on 2026-08-17, 13 of Tunisia's 24 governorates \
         published a cooperative dataset, each through its own CRDA, and the rest none. **The \
         tables returned here are a smaller subset again** — only those keyed by a period and \
         an area are offered, the dropped ones are counted in another caveat, and the window \
         may cut further. Measured 2026-08-17: 16 datasets in the subject, 9 tables returned, \
         6 producing organisations among them. So a total summed across these tables is \
         neither a national figure nor a figure for all thirteen governorates; the \
         `organization` on each table is the coverage you actually have.",
    ),
};

/// Every subject a tool searches for.
///
/// A list rather than three constants named at each call site: the term-shape
/// guard used to enumerate the subjects itself, so a third subject would have
/// escaped it silently. That is the inclusion-list failure this repository has
/// now hit three times, and the fix is the same each time — iterate the source
/// of truth.
pub const SUBJECTS: [Subject; 3] = [CROP_PRODUCTION, WATER_RESOURCES, COOPERATIVES];

/// The table window.
///
/// Its ceiling is [`INSPECT_LIMIT`] rather than a number of its own: a caller
/// cannot be given more tables than the tool fetched schemas for, so the two
/// must not be able to drift apart.
const TABLES: Window = Window::new(10, INSPECT_LIMIT as u32);

/// Arguments to the two discovery tools.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct DataArgs {
    /// Narrow by substring against the dataset title, case-insensitively.
    ///
    /// The subject terms are broad on purpose; this is how a caller gets from
    /// "water" to "barrages in Bizerte". Titles are French, sometimes Arabic:
    /// `barrage`, not `dam`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,

    /// How many tables to describe, 1–25. Defaults to 10.
    #[serde(default)]
    #[schemars(transform = TABLES.schema())]
    pub limit: Option<u32>,
    /// Where to resume: the `next_offset` a result gave. It counts resources, not tables.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// One queryable table, with the columns a caller will actually receive.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DataTable {
    /// Dataset slug, for `get_dataset_metadata`.
    pub dataset: String,
    /// The portal's title for it.
    pub title: String,
    /// The publisher, usually a regional CRDA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Resource UUID — pass this to `query_tabular_dataset`.
    pub resource_id: String,
    /// Rows the portal reports.
    pub rows: u64,
    /// Every column, verbatim. Use these spellings in a filter; they are not
    /// normalised and several carry the portal's own typos.
    pub columns: Vec<String>,
    /// The column holding the period, if one resolved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year_column: Option<String>,
    /// The column holding the administrative area, if one resolved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_column: Option<String>,
    /// The remaining columns — the measures.
    ///
    /// Their names carry the crop and the unit, because that is where this
    /// portal puts them: `Production lait bovin (tonne)`.
    pub measure_columns: Vec<String>,
}

/// What the discovery tools return.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DataTables {
    /// `agridata`: pass it as `portal` with these ids.
    pub portal: &'static str,
    /// The tables, largest first.
    pub tables: Vec<DataTable>,
    /// How many datasets the subject search matched.
    pub datasets_matched: u64,
    /// How many of those this call actually retrieved and looked at.
    ///
    /// Equal to [`Self::datasets_matched`] in the ordinary case. Lower when the subject
    /// is bigger than the read ceiling — and that difference is the fact the answer used
    /// to omit: `datasets_matched` was reported from Solr's count while one page of 200
    /// was read, so the result named 403 datasets and had seen 200 of them, with nothing
    /// distinguishing the two numbers because only one of them was there.
    pub datasets_considered: usize,
    /// How many resources this call accounted for, from `offset`: each had its schema read.
    pub inspected: usize,
    /// How many of those were queryable and are returned here.
    pub returned: usize,
    /// The `offset` that continues after the last resource inspected, absent when none is
    /// left. It counts resources because each call reads at most 25 schemas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// What to do next.
    pub next_step: String,
}

/// Case- and accent-insensitive substring test, for the `query` argument.
///
/// Titles on this portal are shouted as often as not — `PÉRIMÈTRES IRRIGUÉS` —
/// which is why the shared [`fold`] has to handle an uppercase accent.
fn matches(haystack: &str, needle: &str) -> bool {
    fold(haystack).contains(&fold(needle))
}

/// Split a resource's columns into year, place and measures.
///
/// Separated from the request so the classification is testable against the
/// recorded survey rather than against the portal's mood.
#[must_use]
pub(crate) fn classify(columns: &[String]) -> (Option<String>, Option<String>, Vec<String>) {
    let year = resolve(Field::Year, columns);
    let place = resolve(Field::Place, columns);
    let measures = columns
        .iter()
        .filter(|c| Some(*c) != year.as_ref() && Some(*c) != place.as_ref())
        .cloned()
        .collect();
    (year, place, measures)
}

/// Whether a table is worth returning: queryable, and keyed by time and place.
///
/// A table with no year or no place is not useless — it is just not something
/// this tool can promise anything about, and `search_tunisian_open_data` will
/// still find it.
#[must_use]
pub(crate) fn is_queryable(
    rows: u64,
    year: Option<&String>,
    place: Option<&String>,
    measures: usize,
) -> bool {
    rows > 0 && year.is_some() && place.is_some() && measures > 0
}

/// Find the queryable tables covering one subject.
///
/// # Errors
///
/// [`ToolFailure`] when the portal will not answer the catalogue search. A
/// resource whose schema cannot be read is skipped and counted, not fatal.
pub async fn find_tables(
    client: &Arc<CkanClient>,
    cache: &crate::fanout::FanOutCache,
    subject: Subject,
    args: &DataArgs,
) -> Result<ResultEnvelope<DataTables>, ToolFailure> {
    let limit = TABLES.resolve_usize(args.limit);

    // This tool's entire output is portal-authored strings — the column names
    // *are* the answer, because the crop and the unit are written into them.
    // That makes it the one place in the family where skipping this would hand
    // a model the most free text and the least structure.
    let mut clean = Sanitiser::new(Budget::default());

    // Paged to the subject's real size. See `SEARCH_ROWS`.
    let mut found = client
        .package_search(&SearchQuery {
            q: Some(subject.terms.to_owned()),
            rows: SEARCH_ROWS,
            ..SearchQuery::default()
        })
        .await?;
    let matched_in_catalogue = found.count;
    while (found.results.len() as u64) < matched_in_catalogue
        && found.results.len() < MAX_SEARCH_ROWS as usize
    {
        let start = u32::try_from(found.results.len()).unwrap_or(u32::MAX);
        let page = client
            .package_search(&SearchQuery {
                q: Some(subject.terms.to_owned()),
                rows: SEARCH_ROWS,
                start,
                ..SearchQuery::default()
            })
            .await?;
        if page.results.is_empty() {
            // A portal that reports a count it will not paginate to. Stopping here beats
            // looping: the shortfall is reported below either way.
            break;
        }
        found.results.extend(page.results);
    }
    let considered = found.results.len();

    // Candidates before any schema is fetched: the title filter is free and
    // the schema fetch is not.
    let mut candidates: Vec<(&str, &str, Option<String>, &str)> = Vec::new();
    for package in &found.results {
        if let Some(needle) = args.query.as_deref()
            && !matches(&package.title, needle)
            && !matches(&package.name, needle)
        {
            continue;
        }
        for resource in package.resources.iter().filter(|r| r.datastore_active) {
            candidates.push((
                package.name.as_str(),
                package.title.as_str(),
                package.organization.as_ref().map(|o| o.name.clone()),
                resource.id.as_str(),
            ));
        }
    }

    // Paged over candidates, not over tables (review CORR-04). Each call reads at most
    // `INSPECT_LIMIT` schemas, and `limit` reaches the same number, so paging over the tables
    // one call found could never get past the 25th candidate: every resource after it was
    // unreachable by any offset. Now `offset` is a position in this list and each call
    // carries on from where the last stopped. The list is put in a fixed order first, by
    // dataset and resource id, so a position names the same resource on every call; the
    // catalogue's own order is by relevance and is not promised to repeat.
    candidates.sort_by(|a, b| (a.0, a.3).cmp(&(b.0, b.3)));
    let total_candidates = candidates.len();
    let offset = args.offset.unwrap_or(0) as usize;
    tn_mcp_common::check_offset(offset, total_candidates)?;
    let window: Vec<_> = candidates
        .into_iter()
        .skip(offset)
        .take(INSPECT_LIMIT)
        .collect();

    // One cached, single-flighted schema read per candidate, at most `FAN_OUT_CONCURRENCY`
    // at a time and within `FAN_OUT_BUDGET` (#160). The reads are consumed in order and
    // lazily: once `limit` tables are collected the loop stops, and the candidates after
    // them are never read (at most the reads already in flight are wasted). `limit=0`
    // asks for the schema and the row count without a single row.
    let schema_query = DatastoreQuery::new(0);
    let ids: Vec<String> = window
        .iter()
        .map(|(_, _, _, id)| (*id).to_owned())
        .collect();
    let deadline = tokio::time::Instant::now() + crate::fanout::FAN_OUT_BUDGET;
    let schemas = crate::fanout::read_each(
        client,
        cache,
        crate::fanout::Kind {
            portal: "agridata",
            name: "schema",
        },
        &schema_query,
        &ids,
        deadline,
    );
    let mut schemas = std::pin::pin!(schemas);

    let mut tables = Vec::new();
    let mut unreadable_reads: Vec<crate::fanout::LegFailure> = Vec::new();
    let mut age = tn_mcp_common::CacheAge::NOW;
    let mut not_queryable = 0_usize;
    // Candidates accounted for. Stops short of the window when `limit` tables are found:
    // the next call starts at the first candidate this one did not report on, so none is
    // skipped, though its schema may have been fetched here too.
    let mut accounted = 0_usize;
    let mut filled = false;
    for (dataset, title, organization, resource_id) in window {
        if tables.len() == limit {
            filled = true;
            break;
        }
        let Some(schema) = schemas.next().await else {
            break;
        };
        accounted += 1;
        let page = match schema {
            Ok(leg) => {
                age = age.older(leg.age);
                leg.page
            }
            Err(failure) => {
                unreadable_reads.push(failure);
                continue;
            }
        };
        // Cleaned before `classify`, not after, so the year and place columns
        // this tool names are the same strings it returns in `columns`.
        let columns: Vec<String> = page
            .fields
            .iter()
            .filter(|f| f.id != "_id")
            .map(|f| clean.text(&f.id))
            .collect();
        let (year_column, place_column, measure_columns) = classify(&columns);
        // A resource that will not say how many rows it has is treated as
        // empty rather than as unknown: offering a table whose size cannot be
        // stated would put the caller in front of a query with no budget.
        let rows = page.total.unwrap_or(0);
        if !is_queryable(
            rows,
            year_column.as_ref(),
            place_column.as_ref(),
            measure_columns.len(),
        ) {
            not_queryable += 1;
            continue;
        }
        tables.push(DataTable {
            dataset: clean.text(dataset),
            title: clean.text(title),
            organization: clean.optional(organization.as_deref()),
            // Cleaned only of what no real UUID contains, so a real one is an
            // unchanged query and a forged one loses what it hid (SEC-10).
            resource_id: clean.identifier(resource_id),
            rows,
            columns,
            year_column,
            place_column,
            measure_columns,
        });
    }

    // Largest first within the page: on this portal a bigger table is almost always the
    // fuller one, and a caller scanning the head of the list should meet it. Ties broken
    // down to the resource id, so the same page always reads the same way.
    tables.sort_by(|a, b| {
        b.rows
            .cmp(&a.rows)
            .then_with(|| a.dataset.cmp(&b.dataset))
            .then_with(|| a.resource_id.cmp(&b.resource_id))
    });
    let inspected = accounted;
    let resume = offset.saturating_add(accounted);
    let unread = total_candidates.saturating_sub(resume);
    let next_offset = (unread > 0).then(|| u32::try_from(resume).unwrap_or(u32::MAX));
    // Said when the page filled before the window ran out, so a caller does not read
    // `returned == limit` as "that is all of them".
    let truncation = filled.then_some(Caveat::Truncated {
        returned: tables.len(),
        limit,
    });
    let returned = tables.len();

    let unreadable = unreadable_reads.len();
    let mut result = PortalId::Agridata.envelope_aged(
        DataTables {
            portal: PortalId::Agridata.as_str(),
            tables,
            datasets_matched: matched_in_catalogue,
            datasets_considered: considered,
            inspected,
            returned,
            next_offset,
            next_step:
                "Pass a resource_id to query_tabular_dataset with `portal: agridata`, using \
                    the column spellings exactly as returned here."
                    .to_owned(),
        },
        age,
    );

    // Column names, titles and organisation names are all written by whoever
    // published the resource, and this tool exists to hand them to a model.
    result = result.with_caveat(Caveat::PortalSourcedText);

    // What is true of this subject and of no other. The tool description may
    // not claim a property the result does not carry, and this is where a
    // subject-specific one is carried.
    if let Some(detail) = subject.caveat {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: detail.to_owned(),
        });
    }
    if clean.changed() {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{} — and this tool returns column names to be passed back to \
                 query_tabular_dataset, so a name that had to be cleaned may no longer \
                 match the resource's own spelling",
                Sanitiser::REMOVED
            ),
        });
    }

    // Tables found and then dropped for the window. This fires on the *default*
    // path — `TABLES` defaults to 10 while `INSPECT_LIMIT` admits 25 — and it
    // was missing entirely: both tools reported `returned` and said nothing
    // about what `returned` had been cut down from, so a caller with more than
    // ten queryable tables was told, by omission, that ten was all there was.
    // Every sibling tool announces this; these two did not.
    if let Some(caveat) = truncation {
        result = result.with_caveat(caveat);
    }
    // Free text that found nothing: say which language to try next (ADR-0003, #360).
    if returned == 0
        && offset == 0
        && let Some(hint) = args
            .query
            .as_deref()
            .and_then(tn_mcp_common::no_match_caveat)
    {
        result = result.with_caveat(hint);
    }

    // Everything this call did not look at, said out loud, with the argument that reaches
    // it. The subject search is broad and the corpus is 309 schemas deep; a caller who
    // thinks they have seen all the water tables would be wrong.
    if let Some(next) = next_offset {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unread} further DataStore resources matched `{}` and were not inspected by \
                 this call; pass `offset: {next}` to continue, or narrow with `query`",
                subject.label
            ),
        });
    }
    // A later page of a listing that came back short. The next page is computed from this
    // call's listing, and a resource that answers on one call and not the next moves the
    // rest along, so an item can be skipped or seen twice (review CORR-01).
    if offset > 0 && unreadable > 0 {
        result = result.with_caveat(tn_mcp_common::unsteady_listing());
    }
    // Datasets the *catalogue* holds that this call never pulled — distinct from `unread`,
    // which counts resources inside what was pulled. `query` is the remedy for `unread`
    // and is no remedy at all for this: it filters the datasets already in hand, so it
    // cannot reach a dataset the search never returned. Saying which is which is the
    // whole point.
    if (considered as u64) < matched_in_catalogue {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{matched_in_catalogue} datasets match `{}` on this portal and this call \
                 read {considered} of them, up to its {MAX_SEARCH_ROWS}-dataset ceiling. \
                 The rest were never retrieved, so no argument to this tool narrows to \
                 them; `search_tunisian_open_data` will find them by name",
                subject.label
            ),
        });
    }
    if not_queryable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{not_queryable} of the {inspected} resources inspected were dropped: empty, \
                 or with no column this tool could recognise as a period or an area. They \
                 still exist — search_tunisian_open_data will find them"
            ),
        });
    }
    if unreadable > 0 {
        result = result.with_caveat(Caveat::PartialCoverage {
            detail: format!(
                "{unreadable} of the {inspected} resources did not answer a schema query: {}",
                crate::fanout::omitted_sentence(&unreadable_reads)
            ),
        });
    }
    // The corpus itself is the caveat. 309 schemas across 360 resources is why
    // this tool describes tables instead of returning normalised records, and
    // a caller comparing two of these tables needs to know they were not
    // reconciled.
    result = result.with_caveat(Caveat::PartialCoverage {
        detail: format!(
            "these tables are not reconciled with one another: a survey on {} found {} \
             distinct schemas across {} resources, with the crop and the unit written into \
             column names rather than into a shared vocabulary",
            SCHEMA_SURVEY.measured, SCHEMA_SURVEY.distinct_schemas, SCHEMA_SURVEY.resources
        ),
    });

    Ok(result)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #264: the survey figures a caveat quotes are the ones held in the constants.
    #[test]
    fn the_cooperatives_caveat_quotes_its_survey() {
        let s = COOPERATIVE_SURVEY;
        let caveat = COOPERATIVES
            .caveat
            .expect("the cooperatives subject has one");
        for needle in [
            format!(
                "on {}, {} of Tunisia's {} governorates",
                s.measured, s.governorates, s.governorates_in_total
            ),
            format!(
                "Measured {}: {} datasets in the subject, {} tables returned, {} producing \
                 organisations",
                s.measured, s.datasets, s.tables, s.organisations
            ),
        ] {
            assert!(caveat.contains(&needle), "`{needle}` is not in: {caveat}");
        }
    }

    #[test]
    fn the_agridata_table_tools_document_the_window_they_apply() {
        // `list_agricultural_data` and `list_water_data` share `DataArgs`.
        let stated = tn_mcp_common::documented::<DataArgs>("limit")
            .expect("`limit` is an argument of `DataArgs`");
        assert!(
            TABLES.is_stated_by(&stated),
            "the agridata table tools say `{stated}`, but return {} unasked and {} at most",
            TABLES.default_size(),
            TABLES.max_size()
        );
    }

    /// A loopback agridata holding `count` datasets, each with one queryable table.
    async fn agridata_with(count: usize) -> Arc<CkanClient> {
        let results: Vec<serde_json::Value> = (0..count)
            .map(|i| {
                serde_json::json!({
                    "name": format!("production-{i:02}"),
                    "title": format!("Production {i:02}"),
                    "resources": [{
                        "id": format!("00000000-0000-4000-8000-0000000000{i:02}"),
                        "url": "http://example.invalid/r.csv",
                        "datastore_active": true,
                    }],
                })
            })
            .collect();
        let search = serde_json::json!({
            "success": true,
            "result": { "count": count, "results": results },
        });
        let schema = serde_json::json!({
            "success": true,
            "result": {
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "annee", "type": "text" },
                    { "id": "gouvernorat", "type": "text" },
                    { "id": "production_tonnes", "type": "numeric" },
                ],
                "records": [],
                "total": 12,
            },
        });
        let base = crate::server::tests::routing_portal(vec![
            ("package_search", search.to_string()),
            ("datastore_search", schema.to_string()),
        ])
        .await;
        Arc::new(crate::server::tests::loopback_client_unpaced(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ))
    }

    /// Following `next_offset` reaches every queryable resource, past the 25 schemas one
    /// call reads (review CORR-04). It paged over the tables one call had found, so with
    /// `limit` able to reach 25 there was nothing past the 25th resource any offset could
    /// get to.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn following_next_offset_reaches_every_resource() {
        let client = agridata_with(32).await;
        for limit in [7_u32, 25] {
            let mut seen = Vec::new();
            let mut offset = None;
            let mut calls = 0;
            loop {
                let args = DataArgs {
                    query: None,
                    limit: Some(limit),
                    offset,
                };
                let found = find_tables(&client, &crate::fanout::cache(), CROP_PRODUCTION, &args)
                    .await
                    .expect("the tables");
                calls += 1;
                // Named, so a `resource_id` is not queried on the national catalog (review
                // API-07).
                assert_eq!(found.data.portal, PortalId::Agridata.as_str());
                assert!(found.data.tables.len() <= limit as usize);
                seen.extend(found.data.tables.iter().map(|t| t.resource_id.clone()));
                match found.data.next_offset {
                    Some(next) => offset = Some(next),
                    None => break,
                }
                assert!(calls < 20, "next_offset never ran out");
            }
            let distinct: std::collections::BTreeSet<&String> = seen.iter().collect();
            assert_eq!(
                seen.len(),
                32,
                "limit {limit}: a table was missed or repeated"
            );
            assert_eq!(distinct.len(), 32, "limit {limit}: a table came back twice");
        }

        // A position past the last resource is the caller's mistake, said as one.
        let past = find_tables(
            &client,
            &crate::fanout::cache(),
            CROP_PRODUCTION,
            &DataArgs {
                query: None,
                limit: None,
                offset: Some(32),
            },
        )
        .await
        .expect_err("an offset past the end");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
        assert!(past.message().contains("32"), "{}", past.message());
    }

    #[test]
    fn the_table_window_cannot_promise_more_than_is_inspected() {
        // A caller cannot be handed more tables than schemas were fetched for.
        assert_eq!(TABLES.max_size() as usize, INSPECT_LIMIT);
    }

    /// Truncation here is the *default* outcome, not an edge case.
    ///
    /// `TABLES` defaults to 10 while `INSPECT_LIMIT` admits 25, so any subject
    /// with more than ten queryable tables loses the rest on a call with no
    /// `limit` argument at all. That is what made the missing caveat matter: not
    /// a rare path, the ordinary one.
    ///
    /// If the default is ever raised to meet the ceiling this fails, and whoever
    /// raises it should decide deliberately whether the caveat still has work to
    /// do rather than leaving a branch nothing reaches.
    #[test]
    fn the_default_window_is_smaller_than_what_gets_inspected() {
        assert!(
            (TABLES.default_size() as usize) < INSPECT_LIMIT,
            "the default window ({}) now covers everything inspected ({INSPECT_LIMIT}), so \
             truncation is unreachable by default",
            TABLES.default_size()
        );
    }

    /// Tables dropped for the window must be announced.
    ///
    /// Neither of these tools said so. They reported `returned` — computed
    /// *after* the truncation — beside `inspected`, which counts resources whose
    /// schema was read rather than tables found; with `is_queryable` filtering
    /// between the two, no combination of the returned fields lets a caller
    /// recover the dropped count. So the result read as complete.
    #[test]
    fn dropping_tables_for_the_window_produces_a_caveat() {
        // The default path: 25 inspected, 10 returned.
        let mut tables: Vec<usize> = (0..25).collect();
        let caveat = tn_mcp_common::truncate(&mut tables, 10).expect("fifteen tables were dropped");
        assert_eq!(tables.len(), 10, "the window was applied");
        match caveat {
            Caveat::Truncated { returned, limit } => {
                assert_eq!(returned, 10);
                assert_eq!(
                    limit, 10,
                    "`limit` is the cap applied, not the number found"
                );
            }
            other => panic!("expected Truncated, got {other:?}"),
        }

        // And no caveat when the window held everything — an unconditional one
        // would teach a model to ignore it.
        let mut tables: Vec<usize> = (0..8).collect();
        assert!(
            tn_mcp_common::truncate(&mut tables, 10).is_none(),
            "nothing was dropped, so nothing should be claimed"
        );
        assert_eq!(tables.len(), 8, "and nothing was removed");
    }

    fn cols(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_year_by_place_grid_classifies_into_three_parts() {
        let (year, place, measures) = classify(&cols(&[
            "Annee",
            "Delegation",
            "Production lait bovin (tonne)",
            "Viande ovin (tonne)",
        ]));
        assert_eq!(year.as_deref(), Some("Annee"));
        assert_eq!(place.as_deref(), Some("Delegation"));
        assert_eq!(measures.len(), 2, "the rest are measures");
    }

    #[test]
    fn the_measured_spellings_of_a_year_all_resolve() {
        // Every variant in fixtures/ckan/agridata_domain_schemas.json, with the
        // frequency it was seen at. `Date` holds a year here, unlike the
        // climate corpus where the same word holds a timestamp.
        for spelling in [
            "Annee",
            "annee",
            "ANNEE",
            "Date",
            "DATE",
            "Campagne agricole",
            "Campagne",
        ] {
            assert_eq!(
                classify(&cols(&[spelling, "Delegation", "Production"]))
                    .0
                    .as_deref(),
                Some(spelling),
                "`{spelling}` did not resolve as the year column"
            );
        }
    }

    #[test]
    fn the_measured_spellings_of_a_place_all_resolve() {
        for spelling in [
            "Delegation",
            "DELEGATION",
            "Gouvernorat",
            "gouvernorat",
            "GOUVERNORAT",
            "Nom de la nappe",
            // The portal's typo, kept verbatim.
            "Nom de la nappa",
            "zone",
            "Barrage",
        ] {
            assert_eq!(
                classify(&cols(&["Annee", spelling, "Production"]))
                    .1
                    .as_deref(),
                Some(spelling),
                "`{spelling}` did not resolve as the place column"
            );
        }
    }

    #[test]
    fn a_finer_grain_wins_when_a_table_carries_both() {
        // 39 resources carry `Delegation` and `Gouvernorat` together.
        // Resolving to the delegation loses nothing a caller cannot aggregate.
        let (_, place, _) = classify(&cols(&["Annee", "Gouvernorat", "Delegation", "Production"]));
        assert_eq!(place.as_deref(), Some("Delegation"));
    }

    #[test]
    fn a_table_with_no_period_or_no_area_is_not_offered() {
        // Not a judgement that it is useless — only that this tool cannot
        // promise anything about it. `search_tunisian_open_data` still finds it.
        let (y, p, m) = classify(&cols(&["societe", "nature_du_produit", "quantite_kilos"]));
        assert!(!is_queryable(187, y.as_ref(), p.as_ref(), m.len()));

        // And an empty table is never offered, however well shaped.
        let (y, p, m) = classify(&cols(&["Annee", "Delegation", "Production"]));
        assert!(is_queryable(10, y.as_ref(), p.as_ref(), m.len()));
        assert!(!is_queryable(0, y.as_ref(), p.as_ref(), m.len()));
    }

    #[test]
    fn a_pivot_table_keeps_its_years_as_measures() {
        // `['Annee', '2006', '2007', ...]` is real, on four resources. The
        // year columns are data, not schema; they stay in `measure_columns`
        // rather than being reshaped into something the portal did not send.
        let (year, _, measures) = classify(&cols(&["Annee", "2006", "2007", "2008"]));
        assert_eq!(year.as_deref(), Some("Annee"));
        assert_eq!(measures, cols(&["2006", "2007", "2008"]));
    }

    #[test]
    fn every_subject_qualifies_its_terms() {
        // The bug this catches shipped and returned nothing. CKAN's bare `q`
        // is AND-ish, so `production OR peche` matched 50 datasets where
        // `production` alone matched 387. Only `text:`-qualified terms union.
        //
        // A unit test cannot ask the portal, but it can assert the shape that
        // makes the query mean what the doc comment says it means.
        for subject in SUBJECTS {
            assert!(
                subject.terms.contains(" OR "),
                "`{}` is a single term; the union syntax is untested by this subject",
                subject.label
            );
            for term in subject.terms.split(" OR ") {
                assert!(
                    term.trim().starts_with("text:"),
                    "`{}` has an unqualified term `{term}` — a bare term makes Solr \
                     narrow the whole query instead of widening it",
                    subject.label
                );
                assert!(
                    term.trim().len() > "text:".len(),
                    "`{}` has an empty term",
                    subject.label
                );
            }
        }
    }

    #[test]
    fn the_query_filter_ignores_case_and_accents() {
        assert!(matches("Les grands barrages à Béja", "beja"));
        assert!(!matches("Production de tomate", "barrage"));
    }

    /// The classification must hold against the recorded corpus, not a sample.
    #[test]
    fn the_survey_agrees_on_how_many_tables_are_queryable() {
        let survey: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/agridata_domain_schemas.json"
        ))
        .expect("survey fixture");
        let resources = survey
            .get("resources")
            .and_then(serde_json::Value::as_array)
            .expect("resources");
        assert_eq!(
            resources.len(),
            360,
            "the fixture is not the survey it claims"
        );

        let mut queryable = 0;
        for r in resources {
            let columns: Vec<String> = r
                .get("fields")
                .and_then(serde_json::Value::as_array)
                .expect("fields")
                .iter()
                .filter_map(|f| f.as_str().map(ToOwned::to_owned))
                .collect();
            let (y, p, m) = classify(&columns);
            let rows = r
                .get("rows")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            if is_queryable(rows, y.as_ref(), p.as_ref(), m.len()) {
                queryable += 1;
            }
        }
        // Measured, and pinned so a resolver change that quietly narrows the
        // corpus shows up as a number rather than as a smaller result set.
        assert_eq!(
            queryable, 178,
            "178 of 360 surveyed resources were queryable; the resolver now says {queryable}"
        );
    }

    #[test]
    fn a_column_naming_a_kind_of_thing_is_not_mistaken_for_a_place() {
        // Two water tables are keyed by `Ressources` — surface water, ground
        // water — which is a *category*, not an area. A looser place list
        // accepts them and gains two resources; it also tells the caller that
        // `Ressources` is where the governorate is, which is false. Rejecting
        // them is the difference between 178 honest tables and 180 with two
        // mislabelled.
        let (year, place, _) = classify(&cols(&[
            "Annee",
            "Ressources",
            "Ressources disponibles (million m3/an)",
        ]));
        assert_eq!(year.as_deref(), Some("Annee"));
        assert_eq!(place, None, "`Ressources` is a kind of thing, not a place");
    }

    #[test]
    fn an_uppercase_accent_folds_like_a_lowercase_one() {
        // The bug this catches shipped: `to_ascii_lowercase` leaves `É` alone,
        // so `Évapotranspiration Horaire` — a real agridata measurement — could
        // not be reached by typing `evapotranspiration`.
        assert!(matches("PÉRIMÈTRES IRRIGUÉS", "perimetres"));
        assert!(matches(
            "Évapotranspiration journalière",
            "evapotranspiration"
        ));
        assert!(matches("BARRAGES À BÉJA", "beja"));
    }
}
