//! Addressing a CKAN catalogue: finding datasets in one, and naming things in it.
//!
//! # This was `discovery.rs`, and the name covered a third of it
//!
//! Counted across the crate: of 28 references from other modules, 20 are to
//! five shared utilities — `portal_or_default` (8), `action_url` (5),
//! `checked_resource_id` (4), `summarise_resource` (2) and `checked_dataset_id`
//! — and one is to `search`, the namesake. Every tool in this crate reaches in
//! here to work out which portal it is talking to and how to address a resource
//! on it, whether or not it searches for anything.
//!
//! Both halves are about the same thing, which is why they are still one
//! module: how you locate something in a catalogue, and how you refer to it
//! once you have.
//!
//! # Sparse filters are the trap here
//!
//! `ckanext-scheming` gives the national catalog spatial and temporal fields,
//! and Solr does index them — every one probed is usable as an `fq`. The
//! problem is coverage. Measured against 2,897 datasets on
//! `catalog.data.gov.tn`:
//!
//! | Field | Datasets carrying it | Share |
//! |---|---|---|
//! | `spatial_geoName` | 53 | 1.8% |
//! | `spatial_geoLevel` | 209 | 7.2% |
//! | `temporal_startDate` | 160 | 5.5% |
//! | `temporal_frequency` | 630 | 21.7% |
//!
//! So "datasets covering Sfax, updated yearly" is a filter that quietly
//! discards 98% of the catalog — and a caller cannot tell an empty result from
//! a sparsely-populated field. Every sparse filter therefore attaches a
//! [`Caveat::PartialCoverage`] naming its coverage.
//!
//! Two related surprises from the same probe: `spatial_geoName` values were in
//! **Arabic** (`كامل تراب الجمهورية`), and `spatial_geoLevel` values are
//! lowercase English (`national`). A caller filtering for `"Sfax"` found one
//! dataset. Re-read on 2026-12-11, the place names are mostly French in each
//! publisher's own spelling (`Mednine`, `Kbelli`, `Bizert`), and Arabic for
//! nationwide scope; the field is matched exactly, so a governorate is sent under its
//! French and Arabic names and the spellings the catalogue used on 2026-12-11 (see
//! `spatial_names`). A dataset filed under any other spelling is not found.
//!
//! # `national_theme` is not used
//!
//! It is a scheming field polluted with raw UUIDs and test junk —
//! `ntheme_test` appears on 151 datasets. `groups` is clean, indexed, and
//! covers 42% of the catalog for a single theme.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Clock as _, SystemClock};
use tn_ckan_client::{CkanClient, Package, Resource, SearchQuery};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure, Window};
use tn_mcp_security::{Budget, Sanitiser, redact_url, validate};

use crate::profile::{PortalId, PortalProfile};

/// The search-result window: 10 datasets unasked, 50 at most.
const RESULTS: Window = Window::new(10, 50);

/// Most tags one search takes: each is ANDed, so ten already narrows to almost nothing.
const MAX_TAGS: usize = 10;

/// Measured coverage of the sparse scheming filters on the national catalog.
///
/// `(field, datasets_carrying_it, catalog_size)`, from
/// `crates/tn-ckan-client/tests/solr_fields.rs` against `catalog.data.gov.tn`
/// in 2026-08. Used to warn rather than to gate: the filters work, they are
/// just narrow.
///
/// # Measured on one portal, and it used to be quoted at all four
///
/// `search_tunisian_open_data` takes a `portal` argument. These figures were taken on the
/// **national catalog**, whose 2,897 datasets are not agridata's 1,132 or transport's 136
/// — and the caveat rendered them regardless, so filtering `spatial_geoName` on transport
/// produced the sentence *"restricts the search to the 53 of 2,897 datasets that declare
/// it (1.8% of the catalog)"* about a catalog with 136 datasets in it. A statistic
/// attached to the wrong population, stated to a model as a measurement.
///
/// The remedy is not to guess the other three. It is to say which portal the number is
/// about, and — when the search was somewhere else — to say plainly that the coverage
/// there is unmeasured, which is the true statement and the more useful one.
const SPARSE_COVERAGE: &[(&str, u32, u32)] = &[
    ("spatial_geoName", 53, 2_897),
    ("spatial_geoLevel", 209, 2_897),
    ("temporal_frequency", 630, 2_897),
];

/// When [`SPARSE_COVERAGE`] was measured (`RECON-2026-08.md` § 2.3b), stated in the
/// caveat so the model does not read it as today's figure (TOOL-10 review, DOCS-06).
const SPARSE_MEASURED: &str = "2026-08-01";

/// Arguments to `search_tunisian_open_data`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Portal to search. Omit for this server's default portal (the national
    /// catalog, which harvests the sector portals, where the server has it).
    #[serde(default)]
    pub portal: Option<PortalId>,

    /// Free-text query. Matches French and Arabic titles, descriptions and
    /// tags, because CKAN indexes `title`, `title_ar`, `tag_string_fr` and
    /// `tag_string_ar` together. The portals treat accents inconsistently —
    /// `pêche` and `peche` find different datasets — so a common catalogue word
    /// is searched under every spelling the catalogues use, listed in the
    /// result's `spellings_searched`; write accents where you know them. Write it in
    /// French or Arabic, translating English first: `eau` or `مياه`, not `water`. On `hdx`
    /// write English.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,

    /// Theme slug from `list_themes`, for example
    /// `agriculture-ressources-hydrauliques-et-peche-maritime`; on `hdx`, a topic such as `health`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub theme: Option<String>,

    /// Publisher slug from `list_organizations`, for example `ministere-industrie`.
    /// Keeps only that publisher's datasets.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub organization: Option<String>,

    /// Tags, written exactly as `get_dataset_metadata` shows them: case and accents
    /// count. A dataset must carry every one given. At most 10.
    #[schemars(length(max = 10))]
    #[schemars(transform = tn_mcp_common::limits::list)]
    pub tags: Option<Vec<String>>,

    /// Resource format, such as `CSV`, `XLSX` or `XLS`. Matches datasets
    /// having at least one resource in that format.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub format: Option<String>,

    /// Geographic name, matched exactly as the publisher wrote it: mostly French in the
    /// publisher's own spelling on 2026-12-11 (`Mednine`, `Kbelli`), Arabic for
    /// nationwide scope. A governorate is matched under its French and Arabic names and the
    /// spellings the catalogue used on 2026-12-11; a dataset filed under any other spelling
    /// is not found. Only ~1.8% of the national catalog's datasets carried the field in 2026-08. Coverage elsewhere is
    /// unmeasured — see the caveat any filtered result carries. Not on `hdx`.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub spatial_name: Option<String>,

    /// Geographic level, lowercase English such as `national`. Present on ~7.2% of the
    /// national catalog's datasets in 2026-08; unmeasured elsewhere.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub spatial_level: Option<String>,

    /// Update frequency, such as `monthly` or `annual`. Present on ~21.7% of the national
    /// catalog's datasets in 2026-08; unmeasured elsewhere.
    #[serde(default)]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub temporal_frequency: Option<String>,

    /// Keep only datasets with at least one DataStore-queryable resource.
    ///
    /// Applied to the returned page, not in the query — CKAN does not index
    /// `datastore_active` — so it narrows the page rather than the search.
    #[serde(default)]
    pub datastore_only: Option<bool>,

    /// Results per page, 1–50. Defaults to 10.
    #[serde(default)]
    #[schemars(transform = RESULTS.schema())]
    pub limit: Option<u32>,

    /// Offset for paging. Defaults to 0.
    #[serde(default)]
    pub offset: Option<u32>,
}

/// A dataset, trimmed to what a model needs to choose one.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DatasetSummary {
    /// The portal holding it.
    pub portal: PortalId,
    /// CKAN name (slug).
    pub name: String,
    /// CKAN UUID. Pass it, with `portal`, to `get_dataset_metadata`: a slug can name
    /// another dataset on another portal.
    pub id: String,
    /// The dataset's page on its portal, for a person to read and for a citation.
    pub page_url: String,
    /// Title, usually French.
    pub title: String,
    /// The portal's `title_ar` field, as published. Named for Arabic, but some portals fill
    /// it with the French title: read `title_ar_script` before presenting it as Arabic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_ar: Option<String>,
    /// Script of `title_ar`, from its letters: `arabic`, `latin`, `mixed` or `other`.
    /// Present whenever `title_ar` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_ar_script: Option<String>,
    /// Description, bounded and sanitised.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Publishing organisation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// Theme slugs.
    pub themes: Vec<String>,
    /// Distinct resource formats present.
    pub formats: Vec<String>,
    /// How many resources this dataset has.
    pub resource_count: usize,
    /// How many are DataStore-queryable.
    ///
    /// Zero is the common case and is not a defect: it means the data is in
    /// files, so use the tabular tools rather than a row query.
    pub datastore_resource_count: usize,
    /// Geographic scope, when the dataset declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spatial_name: Option<String>,
    /// Update frequency, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporal_frequency: Option<String>,
    /// Last modification recorded by CKAN.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
    /// Producer, licence as published, register id, source update date.
    pub terms: tn_mcp_common::terms::SourceTerms,
}

/// A page of search results.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchResults {
    /// Portal searched.
    pub portal: PortalId,
    /// Datasets matching the query across the whole catalog.
    pub total_matched: u64,
    /// Datasets in this page.
    pub returned: usize,
    /// Offset to pass for the next page, absent when this is the last one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// The datasets.
    pub datasets: Vec<DatasetSummary>,
    /// Query words searched under every spelling the catalogues use, as
    /// `petrole OR pétrole`. Absent when no word was.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spellings_searched: Vec<String>,
}

/// A query's accented catalogue words, each taken out into a filter on CKAN's `text`
/// field that matches every spelling, and the rest left as the ranked query (TOOL-16).
///
/// Into `fq` rather than `q` because `q` is not a union here: on 2026-12-11 the national
/// catalogue answered `q=(petrole OR pétrole)` with 8 datasets, `petrole`'s count, and
/// `fq=text:(petrole OR pétrole)` with 14, every dataset either finds. Each group of
/// words is still required, as each word of `q` is. Unquoted words, because the words
/// are letters only ([`tn_mcp_common::catalogue_spellings`]) and quoted OR groups have
/// tripped the portal's web firewall.
///
/// A query carrying the caller's own search syntax — a field, a quote, a bracket, a
/// wildcard, an operator — is sent exactly as written.
fn split_accented(query: &str) -> (Option<String>, Vec<Vec<String>>) {
    let syntax = query.contains(|c: char| ":\"()[]{}*?~^\\".contains(c))
        || query
            .split_whitespace()
            .any(|w| matches!(w, "AND" | "OR" | "NOT") || w.starts_with(['-', '+']));
    if syntax {
        return (Some(query.to_owned()), Vec::new());
    }
    let mut rest = Vec::new();
    let mut groups = Vec::new();
    for word in query.split_whitespace() {
        let spellings = tn_mcp_common::catalogue_spellings(word);
        if spellings.is_empty() {
            rest.push(word);
        } else if !groups.contains(&spellings) {
            groups.push(spellings);
        }
    }
    let rest = rest.join(" ");
    ((!rest.is_empty()).then_some(rest), groups)
}

/// Build the Solr filter string, collecting caveats for sparse fields.
#[cfg(test)]
fn build_filters(args: &SearchArgs) -> Result<(Vec<String>, Vec<Caveat>), ToolFailure> {
    build_filters_for(args, &PortalProfile::of(portal_or_default(args.portal)))
}

/// The filters and coverage caveats for `args`, with coverage worded for `profile`'s
/// portal rather than for whatever `args.portal` says.
fn build_filters_for(
    args: &SearchArgs,
    profile: &PortalProfile,
) -> Result<(Vec<String>, Vec<Caveat>), ToolFailure> {
    let mut filters = Vec::new();
    let mut caveats = Vec::new();
    let exchange = profile.id == PortalId::Hdx;

    if exchange {
        for (name, given) in [
            ("spatial_name", &args.spatial_name),
            ("spatial_level", &args.spatial_level),
            ("temporal_frequency", &args.temporal_frequency),
        ] {
            if given.is_some() {
                return Err(ToolFailure::invalid_arguments(format!(
                    "`{name}` is a field of the government catalogues; the records of `hdx` do \
                     not have it. Put the place in `query`, or narrow with `theme`."
                )));
            }
        }
    }

    // A theme is a CKAN group slug, so it validates like any other name — and
    // it is interpolated into a query string, so it must. The exchange's groups are
    // countries; its subjects are topics, which are free text and go the way of tags.
    if let Some(theme) = args.theme.as_ref().filter(|_| exchange) {
        filters.push(topic(theme)?);
    } else if let Some(theme) = &args.theme {
        validate::ckan_name(theme).map_err(|e| {
            ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!("{e}. Call `list_themes` for the valid slugs."),
            )
        })?;
        filters.push(format!("groups:\"{theme}\""));
    }

    // TOOL-04: `list_organizations` has always offered its slugs "for use as an
    // `organization:` filter", and there was no such filter: the argument was dropped
    // and the whole catalogue came back as if filtered. A slug validates like a theme.
    if let Some(organization) = &args.organization {
        validate::ckan_name(organization).map_err(|e| {
            ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!("{e}. Call `list_organizations` for the valid slugs."),
            )
        })?;
        filters.push(format!("organization:\"{organization}\""));
    }

    // Tags are portal text — French, Arabic, spaces, accents — so they are quoted
    // rather than character-validated, like the sparse fields below, with any quote or
    // backslash dropped so the filter cannot be broken open.
    if let Some(tags) = &args.tags {
        if tags.len() > MAX_TAGS {
            return Err(ToolFailure::invalid_arguments(format!(
                "{} tags given; at most {MAX_TAGS}, and each one narrows the search further",
                tags.len()
            )));
        }
        for tag in tags {
            filters.push(if exchange {
                topic(tag)?
            } else {
                format!("tags:\"{}\"", quotable(tag)?)
            });
        }
    }

    // The format filter is added by the caller of `build_filters`, which has the client
    // needed to ask the portal how it spells the format. See `resolve_format`.

    // The sparse three. Values here are portal content — Arabic place names,
    // for instance — so they are quoted rather than character-validated, and
    // any embedded quote is dropped so the filter cannot be broken open.
    let searching = profile.id;
    let mut sparse = |field: &str, value: &Option<String>, filters: &mut Vec<String>| {
        if let Some(value) = value {
            let cleaned = value.replace(['"', '\\'], "");
            filters.push(match spatial_names(field, &cleaned) {
                Some(names) => format!("{field}:({})", names.join(" OR ")),
                None => format!("{field}:\"{cleaned}\""),
            });
            let Some((_, carrying, total)) =
                SPARSE_COVERAGE.iter().find(|(name, _, _)| *name == field)
            else {
                return;
            };
            // The measurement, or the fact that there is none — never the measurement
            // relabelled. See `SPARSE_COVERAGE`.
            let detail = if searching == PortalId::DataGovTn {
                format!(
                    "filtering on `{field}` restricts the search to the datasets that \
                     declare it: {carrying} of {total} on {SPARSE_MEASURED} ({:.1}% of the \
                     national catalog); datasets that simply omit the field are excluded, \
                     not absent",
                    f64::from(*carrying) * 100.0 / f64::from(*total)
                )
            } else {
                format!(
                    "filtering on `{field}` excludes every dataset that simply omits the \
                     field, which is not the same as having no value for it. How sparse \
                     `{field}` is on this portal has not been measured — the figure this \
                     project holds ({carrying} of {total} on {SPARSE_MEASURED}) is the \
                     national catalog's, and \
                     is not a claim about {}",
                    searching.as_str()
                )
            };
            caveats.push(Caveat::PartialCoverage { detail });
        }
    };
    sparse("spatial_geoName", &args.spatial_name, &mut filters);
    sparse("spatial_geoLevel", &args.spatial_level, &mut filters);
    sparse("temporal_frequency", &args.temporal_frequency, &mut filters);

    Ok((filters, caveats))
}

/// A tag or a topic without the two characters that could end its quotation marks.
fn quotable(text: &str) -> Result<String, ToolFailure> {
    let cleaned = text.trim().replace(['"', '\\'], "");
    if cleaned.is_empty() {
        return Err(ToolFailure::invalid_arguments(
            "an empty tag matches nothing; leave it out",
        ));
    }
    Ok(cleaned)
}

/// The field the Humanitarian Data Exchange indexes its topics under. Its `tags` field is
/// empty: on 2027-01-01 `tags:"health"` found none of its Tunisian datasets and this field 30.
pub(crate) const TOPICS: &str = "vocab_Topics";

/// The filter for one topic of the Humanitarian Data Exchange.
fn topic(text: &str) -> Result<String, ToolFailure> {
    Ok(format!("{TOPICS}:\"{}\"", quotable(text)?))
}

/// The names a governorate is filed under, quoted, when `field` is the place name and
/// `value` names one.
///
/// `spatial_geoName` is a string field, matched byte for byte: on 2026-12-11 `Sfax`
/// matched one dataset and `sfax` none, and Kébili's dataset was found only as `Kbelli`,
/// the publisher's spelling. So a governorate is sent under its French and Arabic names
/// and the catalogue's own spellings ([`tn_mcp_common::Governorate::filed_as`]) as one
/// OR group, which the portal answers as a union (TOOL-17). The caller's own spelling is
/// not added: it names the same governorate, and a longer list only gives the portal's
/// web firewall more to object to (see `filed_as`).
fn spatial_names(field: &str, value: &str) -> Option<Vec<String>> {
    if field != "spatial_geoName" {
        return None;
    }
    let governorate = tn_mcp_common::governorate(value)?;
    Some(
        governorate
            .filed_as()
            .map(|name| format!("\"{}\"", name.replace(['"', '\\'], "")))
            .collect(),
    )
}

/// Turn a caller's format into a filter the portal will actually match.
///
/// # `res_format` is case-sensitive, and the portal chooses the case
///
/// This used to be `res_format:"{}"` with `to_ascii_uppercase()`, on the reasonable-looking
/// theory that formats are written in capitals. Solr's `res_format` is a **string** field,
/// matched byte for byte, and its contents are whatever the person who uploaded the
/// resource typed.
///
/// Measured on `catalog.agridata.tn`, 2026-08-20:
///
/// | Query | Datasets |
/// |---|---|
/// | `res_format:"word"` — as the portal stores it | **7** |
/// | `res_format:"WORD"` — as the tool sent it | **0** |
/// | `res_format:"XLSX"` | 776 |
/// | `res_format:"xlsx"` | **0** |
///
/// So `format: "word"` reported that the portal held nothing, and `format: "xlsx"` did
/// too. Uppercasing was right for four of the portal's six formats by luck, and a silent
/// empty result for the others.
///
/// # One extra request, and it buys more than the fix
///
/// The spellings cannot be guessed, so they are asked for: a `rows=0` facet query over
/// `res_format`. Every value the portal holds comes back, the caller's string is matched
/// against them case-insensitively, and the filter is built from the portal's own
/// spelling — or from all of them, when a portal stores both `CSV` and `csv`.
///
/// When nothing matches, the failure **names what the portal does have** instead of
/// returning an empty result set. An empty result for a format the portal never uses is
/// indistinguishable from an empty result for a format it uses and this call spelled
/// wrongly, and the caller cannot tell which without the list.
async fn resolve_format(
    client: &CkanClient,
    requested: &str,
) -> Result<(String, Option<Caveat>), ToolFailure> {
    if !requested
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!("format `{requested}` is not a plausible format name"),
        ));
    }

    // 1,000 is far past any portal's format count — the largest in this family declares
    // six — so this is "all of them" without asserting a number.
    let probe = SearchQuery::default().rows(0).faceting("res_format", 1_000);
    let facets = client.package_search(&probe).await?;
    let known = facets.facet_values("res_format");

    if known.is_empty() {
        // No facet support, or a portal that answered without them. Fall back to the
        // caller's own spelling rather than to a guess about case: it is at least what
        // they asked for, and the caveat says the check did not happen.
        return Ok((
            format!("res_format:\"{requested}\""),
            Some(Caveat::PartialCoverage {
                detail: format!(
                    "this portal did not report which resource formats it holds, so \
                     `{requested}` was sent as written. `res_format` is matched exactly, \
                     so a different capitalisation on the portal will return nothing \
                     rather than an error."
                ),
            }),
        ));
    }

    let matching: Vec<&String> = known
        .iter()
        .filter(|k| k.eq_ignore_ascii_case(requested))
        .collect();

    if matching.is_empty() {
        let mut have: Vec<&str> = known.iter().map(String::as_str).collect();
        have.sort_unstable();
        return Err(ToolFailure::new(
            ToolErrorKind::NotFound,
            format!("this portal holds no resources in format `{requested}`"),
        )
        .suggesting(format!(
            "It declares these formats, spelled as shown: {}. `res_format` is matched \
             exactly, so use one of those.",
            have.join(", ")
        )));
    }

    // A portal storing both `CSV` and `csv` is two spellings of one format, and a caller
    // asking for `csv` means both.
    let filter = if let [only] = matching.as_slice() {
        format!("res_format:\"{only}\"")
    } else {
        matching
            .iter()
            .map(|m| format!("res_format:\"{m}\""))
            .collect::<Vec<_>>()
            .join(" OR ")
    };

    let caveat = (matching.len() > 1).then(|| Caveat::PartialCoverage {
        detail: format!(
            "this portal spells that format {} different ways ({}); all of them were \
             searched",
            matching.len(),
            matching
                .iter()
                .map(|m| format!("`{m}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    });

    Ok((filter, caveat))
}

/// Summarise a package for a search result.
///
/// The sanitiser is shared across the whole page rather than built per package:
/// one dirty field anywhere in fifty results is enough to raise the caveat.
fn summarise(package: &Package, profile: &PortalProfile, clean: &mut Sanitiser) -> DatasetSummary {
    let mut formats: Vec<String> = package
        .resources
        .iter()
        .filter_map(|r| r.format.as_ref())
        .map(|f| clean.text(f.trim()).to_ascii_uppercase())
        .filter(|f| !f.is_empty())
        .collect();
    formats.sort_unstable();
    formats.dedup();

    // `name` and `id` are identifiers the caller passes back to `get_dataset_metadata`:
    // cleaned only of what no real identifier contains, so a real one is unchanged and a
    // forged one loses what it hid (SEC-10).
    let name = clean.identifier(&package.name);
    let title_ar = clean.optional(package.title_ar.as_deref());
    let title_ar_script = title_ar
        .as_deref()
        .map(|t| tn_mcp_common::script_label(t).to_owned());
    DatasetSummary {
        portal: profile.id,
        page_url: dataset_page(profile, &name),
        name,
        id: clean.identifier(&package.id),
        title: clean.text(&package.title),
        // The Arabic fields matter most here, not least: a right-to-left
        // override in text that is already right-to-left is the case a reader
        // is least likely to notice.
        title_ar,
        title_ar_script,
        notes: clean.optional(package.notes.as_deref()),
        organization: clean.optional(package.organization.as_ref().map(|o| o.name.as_str())),
        themes: themes(package, profile, clean),
        formats,
        resource_count: package.resources.len(),
        datastore_resource_count: package
            .resources
            .iter()
            .filter(|r| r.datastore_active)
            .count(),
        spatial_name: clean.optional(package.spatial_geo_name.as_deref()),
        temporal_frequency: clean.optional(stated_period(package).frequency.as_deref()),
        last_modified: clean.optional(package.metadata_modified.as_deref()),
        terms: record_terms(profile.id.as_str(), package, clean),
    }
}

/// The terms a dataset record states, with the register reference of its portal.
///
/// The producer is the organisation's title (its name when the portal sent no title); the
/// licence is the id, title and URL the record carries, each as sent and none merged into
/// another, or the no-licence-stated marker when the record carries none; the update date is
/// the latest `last_modified` among the resources, which is when the portal says a file was
/// last replaced. The record's own `metadata_modified` is a metadata edit date and is not
/// used for it. Nothing here says what the licence permits.
pub(crate) fn record_terms(
    portal: &str,
    package: &Package,
    clean: &mut Sanitiser,
) -> tn_mcp_common::terms::SourceTerms {
    let producer = package.organization.as_ref().and_then(|o| {
        clean.optional(
            o.title
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .or(Some(o.name.as_str())),
        )
    });
    let updated = package
        .resources
        .iter()
        .filter_map(|r| r.last_modified.as_deref())
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .max();
    let terms = resource_terms(
        portal,
        producer.as_deref(),
        &package.license_id,
        &package.license_title,
        &package.license_url,
        updated,
        clean,
    );
    with_package_period(terms, package, clean)
}

/// The period and declared update frequency the dataset record states, verbatim and cleaned
/// as portal text (#165). `null` for each the record leaves out; nothing is inferred from
/// the resource's dates, the file or the metadata edit date, and the frequency is not read.
pub(crate) fn with_package_period(
    terms: tn_mcp_common::terms::SourceTerms,
    package: &Package,
    clean: &mut Sanitiser,
) -> tn_mcp_common::terms::SourceTerms {
    let stated = stated_period(package);
    let start = clean.optional(stated.start.as_deref());
    let end = clean.optional(stated.end.as_deref());
    let frequency = clean.optional(stated.frequency.as_deref());
    terms.with_period(start.as_deref(), end.as_deref(), frequency.as_deref())
}

/// A period and an update frequency as a record states them.
#[derive(Debug, Default)]
pub(crate) struct StatedPeriod {
    pub start: Option<String>,
    pub end: Option<String>,
    pub frequency: Option<String>,
}

/// What a record states of its period, in either of the two forms the portals use: the
/// government catalogues' three fields, or the Humanitarian Data Exchange's
/// `dataset_date: "[start TO end]"` and `data_update_frequency`, a number of days.
///
/// The two dates are its own text. An end of `*` is an open one, so there is none to give. The
/// exchange's documentation gives `0` as live, `-1` as never and `-2` as needed.
pub(crate) fn stated_period(package: &Package) -> StatedPeriod {
    let mut stated = StatedPeriod {
        start: package.temporal_start_date.clone(),
        end: package.temporal_end_date.clone(),
        frequency: package.temporal_frequency.clone(),
    };
    if let Some((start, end)) = own_text(package, "dataset_date")
        .and_then(|d| d.strip_prefix('[')?.strip_suffix(']')?.split_once(" TO "))
    {
        let date = |d: &str| (d != "*").then(|| d.to_owned());
        stated.start = stated.start.or_else(|| date(start));
        stated.end = stated.end.or_else(|| date(end));
    }
    if stated.frequency.is_none() {
        stated.frequency = own_text(package, "data_update_frequency")
            .and_then(|days| days.parse::<i32>().ok())
            .and_then(|days| match days {
                -2 => Some("as needed".to_owned()),
                -1 => Some("never".to_owned()),
                0 => Some("live".to_owned()),
                1 => Some("every day".to_owned()),
                2.. => Some(format!("every {days} days")),
                _ => None,
            });
    }
    stated
}

/// A text field that only some portals' records have, when it says something.
pub(crate) fn own_text<'a>(package: &'a Package, field: &str) -> Option<&'a str> {
    package
        .extra
        .get(field)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// What `theme` filters on at this portal: its groups, or the exchange's topics, whose groups
/// are the countries a dataset covers.
pub(crate) fn themes(
    package: &Package,
    profile: &PortalProfile,
    clean: &mut Sanitiser,
) -> Vec<String> {
    if profile.id == PortalId::Hdx {
        package.tags.iter().map(|t| clean.text(&t.name)).collect()
    } else {
        package.groups.iter().map(|g| clean.text(&g.name)).collect()
    }
}

/// For a dataset of the exchange that covers other countries too: how many, so that its rows
/// are not taken for Tunisia's.
pub(crate) fn other_countries_caveat(package: &Package, profile: &PortalProfile) -> Option<Caveat> {
    let covered = package.groups.len();
    (profile.id == PortalId::Hdx && covered > 1).then(|| Caveat::PartialCoverage {
        detail: format!(
            "this dataset covers {covered} countries or areas, Tunisia among them. Take the \
             rows of Tunisia (often coded TUN) before quoting a figure as Tunisian."
        ),
    })
}

/// Why the portal itself keeps a file from being read, when its record says so.
pub(crate) fn withheld_by_portal(resource: &Resource) -> Option<&'static str> {
    let marked = |field: &str| {
        resource
            .extra
            .get(field)
            .and_then(serde_json::Value::as_bool)
            == Some(true)
    };
    if marked("microdata") {
        Some(
            "The portal marks this file as microdata, records of persons. This server does not \
             open such a file.",
        )
    } else if marked("in_quarantine") {
        Some("The portal holds this file back for review, so it cannot be downloaded now.")
    } else {
        None
    }
}

/// Refuse a file its portal keeps back, before anything is fetched.
pub(crate) fn check_not_withheld(resource: &Resource) -> Result<(), ToolFailure> {
    withheld_by_portal(resource).map_or(Ok(()), |why| {
        Err(ToolFailure::new(ToolErrorKind::UnsupportedResource, why)
            .suggesting("Look for another file of the same dataset with `get_dataset_metadata`."))
    })
}

/// [`record_terms`] from the pieces, so a tool that holds a resource and its parent can
/// date the answer by the resource.
pub(crate) fn resource_terms(
    portal: &str,
    producer: Option<&str>,
    license_id: &Option<String>,
    license_title: &Option<String>,
    license_url: &Option<String>,
    updated: Option<&str>,
    clean: &mut Sanitiser,
) -> tn_mcp_common::terms::SourceTerms {
    let id = clean.optional(license_id.as_deref());
    let title = clean.optional(license_title.as_deref());
    let url = clean.optional(license_url.as_deref());
    let updated = clean.optional(updated);
    tn_mcp_common::terms::SourceTerms::for_portal(portal).from_record(
        producer,
        tn_mcp_common::terms::Licence::published(id.as_deref(), title.as_deref(), url.as_deref()),
        updated.as_deref(),
    )
}

/// Run a search against one portal.
/// Search a portal's datasets.
///
/// # Errors
///
/// [`ToolFailure`] when an argument is not usable — a theme slug that is not a slug, or a
/// `format` the portal does not hold, which is refused with the list of the ones it does.
pub async fn search(
    client: &CkanClient,
    profile: &PortalProfile,
    args: &SearchArgs,
) -> Result<ResultEnvelope<SearchResults>, ToolFailure> {
    let limit = RESULTS.resolve(args.limit);
    let offset = args.offset.unwrap_or(0);

    let (mut filters, mut caveats) = build_filters_for(args, profile)?;

    if let Some(requested) = args
        .format
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty())
    {
        let (filter, caveat) = resolve_format(client, requested).await?;
        filters.push(filter);
        if let Some(caveat) = caveat {
            caveats.push(caveat);
        }
    }

    // `SearchQuery::text` is a constructor rather than a setter, so the free-text
    // case builds a different starting value than the filter-only case.
    let (text, spelt) = args
        .query
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map_or((None, Vec::new()), split_accented);
    for spellings in &spelt {
        filters.push(format!("text:({})", spellings.join(" OR ")));
    }
    let mut query = match text {
        Some(text) => SearchQuery::text(text),
        None => SearchQuery::default(),
    }
    .rows(limit)
    .start(offset);
    for filter in &filters {
        query = query.filter(filter.clone());
    }

    let result = client.package_search(&query).await?;

    // `preview` rather than `default`: a search returns up to fifty datasets and
    // a caller reading a result list wants titles, not whole descriptions.
    let mut clean = Sanitiser::new(Budget::preview());
    let mut datasets: Vec<DatasetSummary> = result
        .results
        .iter()
        .map(|p| summarise(p, profile, &mut clean))
        .collect();

    // `datastore_active` lives on the resource and is not indexed, so this can
    // only narrow the page that came back. Say so rather than letting the
    // caller read `returned` as a catalog-wide count.
    let requested_datastore_only = args.datastore_only.unwrap_or(false);
    if requested_datastore_only {
        let before = datasets.len();
        datasets.retain(|d| d.datastore_resource_count > 0);
        if datasets.len() < before {
            caveats.push(Caveat::PartialCoverage {
                detail: format!(
                    "`datastore_only` removed {} of {before} results from this page after the \
                     search ran; CKAN does not index `datastore_active`, so `total_matched` \
                     still counts datasets that were filtered out here",
                    before - datasets.len()
                ),
            });
        }
    }

    let returned = datasets.len();
    // Not `tn_mcp_common::next_offset`, and the difference is the point.
    // `result.count` is CKAN's count of the *unfiltered* search, while
    // `datasets` has already had rows dropped locally — so paging must advance
    // by the page length the portal sent, not by what survived the filter, or
    // the dropped rows are visited again forever. The `is_empty` guard is the
    // second half: a portal that claims more results and returns none would
    // otherwise page in place indefinitely.
    let consumed = u64::from(offset) + result.results.len() as u64;
    let next_offset = (consumed < result.count && !result.results.is_empty())
        .then(|| offset + result.results.len() as u32);

    // Unconditional. The label means "this text is untrusted", which is true
    // of a portal title whether or not it needed cleaning; attaching it only
    // when something was stripped said the opposite of what it means.
    caveats.push(Caveat::PortalSourcedText);
    if datasets
        .iter()
        .any(|d| matches!(d.title_ar_script.as_deref(), Some("latin" | "other")))
        && let Some(caveat) = tn_mcp_common::no_arabic_letters_caveat(&["title_ar"])
    {
        caveats.push(caveat);
    }
    // Free text that found nothing: the catalogues are French and Arabic, and the other
    // language may hold the answer (ADR-0003, #360).
    // Only for a first page that the portal itself left empty: a later page that ran out, or
    // rows dropped locally from a page the portal did return, mean the text did match.
    if returned == 0
        && offset == 0
        && result.results.is_empty()
        && let Some(text) = args.query.as_deref()
    {
        if profile.is_in_english() {
            caveats.push(Caveat::PartialCoverage {
                detail: "No dataset matched the text. This catalogue is written in English and a \
                         query matches words, not meanings: search in English, with fewer words."
                    .to_owned(),
            });
        } else {
            caveats.extend(tn_mcp_common::no_match_caveat(text));
        }
    }
    if clean.changed() {
        caveats.push(Caveat::PartialCoverage {
            detail: Sanitiser::REMOVED.to_owned(),
        });
    }
    if profile.is_plaintext() {
        caveats.push(Caveat::PlaintextTransport {
            host: profile.host().to_owned(),
        });
    }

    if args.theme.is_some() {
        caveats.extend(unfiled_caveat(client));
    }

    Ok(from_list(
        client,
        profile,
        "package_search",
        SearchResults {
            portal: profile.id,
            total_matched: result.count,
            returned,
            next_offset,
            datasets,
            spellings_searched: spelt.iter().map(|s| s.join(" OR ")).collect(),
        },
    )
    .with_caveats(caveats))
}

/// An answer made from a portal's list of datasets: a search, its themes, its publishers.
///
/// Dated now when the portal was asked for it, and by the day the list was last right when the
/// client holds the list itself (ADR-0040).
pub(crate) fn from_list<T>(
    client: &CkanClient,
    profile: &PortalProfile,
    action: &str,
    data: T,
) -> ResultEnvelope<T> {
    let now = SystemClock.now_unix();
    let age = client
        .list_state()
        .map_or(tn_mcp_common::CacheAge::NOW, |list| {
            if list.published_copy {
                tn_observability::route::note(tn_observability::Route::Copy);
            }
            let age = std::time::Duration::from_secs(now.saturating_sub(list.read_at));
            tn_mcp_common::CacheAge::new(age, list.stale)
        });
    ResultEnvelope::from_cache(
        data,
        profile.id.as_str(),
        action_url(profile, action),
        now,
        age,
    )
}

/// Said where a theme was asked for and some datasets' themes are not known.
fn unfiled_caveat(client: &CkanClient) -> Option<Caveat> {
    let unfiled = client.list_state()?.unfiled;
    (unfiled > 0).then(|| Caveat::PartialCoverage {
        detail: format!(
            "{unfiled} dataset(s) published since this program's copy of the list are not \
             counted: the pages this portal leaves open do not say their themes. Search for \
             them without `theme`."
        ),
    })
}

/// Said of one dataset whose themes are not known.
pub(crate) fn themes_not_stated_caveat(package: &Package) -> Option<Caveat> {
    package
        .extra
        .contains_key(tn_ckan_client::THEMES_NOT_STATED)
        .then(|| Caveat::PartialCoverage {
            detail: "the empty `themes` means not known: this dataset was published after this \
                     program's copy of the list, and the pages this portal leaves open do not \
                     say a dataset's themes"
                .to_owned(),
        })
}

/// The CKAN Action API endpoint a tool called, for provenance.
///
/// Every CKAN tool in this server should be able to name the document it read,
/// and until 2026-08-04 eight of them could not: their `Provenance` carried a
/// portal id and no URL, because `from_url` is a builder step and builder steps
/// are forgettable. `ResultEnvelope::for_portal` now requires one, and this is
/// what the CKAN tools pass.
///
/// A portal read by its open pages is cited by the page (ADR-0040).
pub(crate) fn action_url(profile: &PortalProfile, action: &str) -> String {
    let raw = if profile.reads_open_routes() {
        format!("{}/catalog.jsonld", profile.base_url)
    } else {
        format!("{}/api/3/action/{action}", profile.base_url)
    };
    url::Url::parse(&raw).map_or(raw, |u| redact_url(&u))
}

/// The API call that returned one record, with the parameter naming it:
/// `…/api/3/action/package_show?id=<uuid>` (TOOL-07).
///
/// [`action_url`] passes through [`redact_url`], which drops the whole query string,
/// because a URL it is handed could carry a key anywhere a deployment accepts one. That
/// left every citation the same bare endpoint, which CKAN answers with an error. This
/// one is built, not filtered: the portal's base, the action, and one parameter whose
/// value this server already holds, encoded. Nothing else can reach the query string.
pub(crate) fn record_call(
    profile: &PortalProfile,
    action: &str,
    parameter: &str,
    value: &str,
) -> String {
    if profile.reads_open_routes() {
        return match action {
            "datastore_search" => {
                format!(
                    "{}?format=json",
                    page(profile, &["datastore", "dump", value])
                )
            }
            _ => page(profile, &["dataset", &format!("{value}.jsonld")]),
        };
    }
    let bare = action_url(profile, action);
    match url::Url::parse(&bare) {
        Ok(mut url) => {
            url.query_pairs_mut().append_pair(parameter, value);
            url.to_string()
        }
        Err(_) => bare,
    }
}

/// The page that described one file: its own record, or its dataset's where the portal has no
/// open page for a file alone.
pub(crate) fn file_record(profile: &PortalProfile, file: &Resource) -> String {
    match &file.package_id {
        Some(dataset) if profile.reads_open_routes() => {
            record_call(profile, "package_show", "id", dataset)
        }
        _ => record_call(profile, "resource_show", "id", &file.id),
    }
}

/// Where a person reads a dataset on its portal: `{base}/dataset/{name}` (TOOL-07).
///
/// Checked on 2026-12-11 on the three portals that answered: the page answers 200 by
/// name, and by UUID redirects there.
pub(crate) fn dataset_page(profile: &PortalProfile, dataset: &str) -> String {
    page(profile, &["dataset", dataset])
}

/// Where a person reads one resource: `{base}/dataset/{dataset}/resource/{id}`.
///
/// Checked on 2026-12-11 with each answering portal's first dataset: 200 on all three.
pub(crate) fn resource_page(profile: &PortalProfile, dataset: &str, resource: &str) -> String {
    page(profile, &["dataset", dataset, "resource", resource])
}

/// `segments` under the portal's base, each percent-encoded, so an identifier cannot
/// add a path, a query or a fragment of its own.
fn page(profile: &PortalProfile, segments: &[&str]) -> String {
    match url::Url::parse(profile.base_url) {
        Ok(mut url) => {
            if let Ok(mut path) = url.path_segments_mut() {
                path.pop_if_empty().extend(segments);
            }
            url.to_string()
        }
        Err(_) => format!("{}/{}", profile.base_url, segments.join("/")),
    }
}

/// A resource, with the answer to "how do I read this?".
#[derive(Debug, Serialize, JsonSchema)]
pub struct ResourceSummary {
    /// The portal holding it.
    pub portal: PortalId,
    /// Resource UUID.
    pub id: String,
    /// Resource name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Declared format, uppercased.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Whether rows can be queried directly.
    pub datastore_active: bool,
    /// Size in bytes, when the portal reports one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    /// Download URL.
    pub url: String,
    /// The resource's page on its portal, for a person to read and for a citation.
    /// Absent only when the portal did not say which dataset holds the resource.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
    /// Which tool to use on this resource next.
    pub access: String,
}

/// Hosts whose resource URLs returned nothing when last sampled, and why.
///
/// # Why this is here rather than left to a 404
///
/// **1,667 of the national catalog's 5,137 resource URLs — 32% — are on hosts
/// that serve nothing.** Measured 2026-08-17 by enumerating every resource URL
/// and sampling 20 per host; `tests/resource_liveness_live.rs` re-runs it and
/// fails if any of these classifications flips, in either direction.
///
/// The catalogue's metadata for these datasets is complete and inviting: a
/// title, a format, often a size. A model reading it has every reason to tell a
/// user the data exists and then to call for it. A 404 arriving one download at
/// a time is an honest answer to the wrong question — the caller had already
/// been told the file was there.
///
/// So the sentence that decides the next call says it up front, per host, with
/// what that host actually answers. Issue #59.
pub const ORPHANED_HOSTS: &[(&str, &str)] = &[
    (
        "openbaladiati.tn",
        "the municipal open-data portal this was harvested from; the domain now serves an \
         unrelated blog and every sampled download returned HTTP 404 (900 resources, \
         measured 2026-08-17)",
    ),
    (
        "app.openbaladiati.tn",
        "NXDOMAIN from its own authoritative nameservers — the host no longer exists (294 \
         resources, measured 2026-08-17)",
    ),
    (
        "data.transport.tn",
        "answers at its root but returns HTTP 404 for every sampled download; the transport \
         data itself is on `catalogue-data.transport.tn`, which this family reads (276 \
         resources, measured 2026-08-17)",
    ),
    (
        "agridata.tn",
        "the bare hostname does not answer. The same paths answer under \
         `catalog.agridata.tn`, which this family reads — 24 of all 53, counted in full — but substituting \
         a host the publisher did not write would be inventing provenance, so the URL is \
         left as published (53 resources, measured 2026-08-17)",
    ),
    (
        "www.marchespublics.gov.tn",
        "returns HTTP 404; these URLs are query-string web pages rather than files (43 \
         resources, measured 2026-08-17)",
    ),
    (
        "catalog.industrie.gov.tn",
        "redirects each URL to itself, which hangs a client that follows redirects (20 \
         resources, measured 2026-08-17)",
    ),
    (
        "41.231.38.254",
        "answers HTTP 503 on every path, and is a bare IP address that cannot be verified by \
         hostname (61 resources, measured 2026-08-17). The national catalogue no longer \
         listed it on 2026-12-11, but transport's catalogue, which held the rest, could not \
         be checked",
    ),
    (
        "www.cmam.tn",
        "not a host this server downloads from: no recorded URL or fixture shows who owns it \
         or which dataset links to it, and an allowlisted name is the only control on a \
         portal-supplied URL. It is not known to be down: a single header request answered \
         HTTP 200 on 2026-12-13, which shows it is up, not who runs it (no resources counted \
         in this repository's catalogue records, measured 2026-12-13)",
    ),
    (
        "c-jemmel.tn",
        "returns HTTP 404; these URLs are municipal CMS pages rather than files (20 \
         resources, measured 2026-08-17)",
    ),
];

/// The note for a URL's host, if that host was measured to serve nothing.
///
/// The host is lowercased **and** stripped of a trailing dot, because
/// `tn_http::HostAllowlist` does the same before permitting one — and a check
/// that normalises less than the allowlist it guards is a check a
/// `openbaladiati.tn.` slips straight past.
pub(crate) fn orphaned_host(url: &str) -> Option<(&'static str, &'static str)> {
    let host = url::Url::parse(url)
        .ok()?
        .host_str()?
        .trim_end_matches('.')
        .to_lowercase();
    ORPHANED_HOSTS
        .iter()
        .find(|(known, _)| *known == host)
        .copied()
}

/// The hint for a file whose host serves nothing. One sentence for the catalog's access
/// hint and for `query_tabular_dataset`'s next step, so the two cannot disagree (#255).
pub(crate) fn not_retrievable_hint(host: &str, why: &str) -> String {
    format!(
        "**This file is not retrievable.** Its host, `{host}`: {why}. The dataset's \
         metadata is real; the download is not. Look for another resource on the same \
         dataset, or search for the same subject on a portal this family reads."
    )
}

/// Describe how a resource can be read.
///
/// This is the sentence that decides the model's next call, so it names a tool
/// rather than describing a situation.
pub(crate) fn access_hint(resource: &Resource, clean: &mut Sanitiser) -> String {
    if let Some(why) = withheld_by_portal(resource) {
        return why.to_owned();
    }
    if resource.datastore_active {
        return "Rows are queryable directly: use `query_tabular_dataset` with this \
                resource_id."
            .to_owned();
    }

    // Checked before the format, because the format is irrelevant once the file
    // is not there: telling a caller to run `read_tabular_resource` on a CSV
    // whose host answers 404 sends them to fetch nothing.
    if let Some((host, why)) = orphaned_host(&resource.url) {
        return not_retrievable_hint(host, why);
    }
    // Empty-string formats occur upstream and are routed as no format: a hint reading
    // "Format `` is neither..." tells the caller nothing. The format is cleaned before it
    // is written into the sentence, because it is the portal's string and a model reads it.
    let format = resource.format.as_deref();
    let route = tn_mcp_common::routing::route(format);
    let cleaned;
    let route = match route {
        tn_mcp_common::routing::ReadRoute::Unreadable(other) => {
            cleaned = clean.text(other);
            tn_mcp_common::routing::ReadRoute::Unreadable(&cleaned)
        }
        other => other,
    };
    tn_mcp_common::routing::next_step(route, None)
}

/// A resource's link, as the model reads it: re-serialised by the URL parser.
///
/// The link is not cleaned like text, because removing a character from it breaks it.
/// It was returned exactly as the portal wrote it, on the reasoning that the host
/// allowlist bounds what is fetched — which is true, and says nothing about what the
/// model reads: a bidi override or a tag-encoded sentence in a path is read either way
/// (SEC-10). Serialised by `url`, every such character is percent-encoded, so what the
/// model sees is ASCII and the link still works. A link the parser refuses is not a
/// link, and is cleaned as text.
pub(crate) fn link(raw: &str, clean: &mut Sanitiser) -> String {
    match url::Url::parse(raw.trim()) {
        Ok(parsed) => parsed.to_string(),
        Err(_) => clean.text(raw),
    }
}

/// Summarise a resource of `dataset` (its name or id) on `profile`'s portal.
///
/// `dataset` is the parent when the caller already has it — `package_show` lists
/// resources without one — and otherwise the resource's own `package_id`.
pub(crate) fn summarise_resource(
    resource: &Resource,
    dataset: Option<&str>,
    profile: &PortalProfile,
    clean: &mut Sanitiser,
) -> ResourceSummary {
    // An identifier the caller passes back: cleaned only of what no real UUID contains,
    // so a real one works and a forged one loses what it hid.
    let id = clean.identifier(&resource.id);
    let parent = dataset
        .map(str::to_owned)
        .or_else(|| resource.package_id.as_deref().map(|p| clean.identifier(p)));
    ResourceSummary {
        portal: profile.id,
        page_url: parent.map(|p| resource_page(profile, &p, &id)),
        id,
        name: clean.optional(resource.name.as_deref()),
        format: resource
            .format
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(|f| clean.text(f).to_ascii_uppercase()),
        datastore_active: resource.datastore_active,
        size_bytes: resource.size_bytes(),
        url: link(&resource.url, clean),
        access: access_hint(resource, clean),
    }
}

/// Where the national catalogue copied a dataset from, as its harvester recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Harvested {
    /// The host the original is on, when the recorded page names one that is only letters,
    /// digits, dots and hyphens. Any other host is portal text this code will not quote.
    pub(crate) host: Option<String>,
    /// The portal this family reads that holds the original, when it is one.
    pub(crate) portal: Option<PortalId>,
    /// The original's dataset UUID, the last segment of its recorded page.
    pub(crate) dataset: Option<String>,
    /// When it was copied, `YYYY-MM-DD`.
    pub(crate) date: Option<String>,
}

/// The source of a harvested dataset, from its `harvesting_dataset_url_fr` extra.
///
/// The national catalogue copies datasets from other portals and records the original's
/// page: on 2026-12-11, 1,440 of its datasets carried it, from openbaladiati.tn (772),
/// catalog.industrie.gov.tn (261), www.openculture.gov.tn (232), data.transport.tn (136)
/// and agridata.tn (39). The UUID ending that page is the original's own id: it resolved
/// with `package_show` on openculture and on `catalog.agridata.tn` that day. Transport's
/// copies name `data.transport.tn`, an older host, and its catalogue did not answer, so
/// those are not mapped to the transport portal (TOOL-25).
pub(crate) fn harvested_from(package: &Package) -> Option<Harvested> {
    let extras = package.extra.get("extras")?.as_array()?;
    let value = |key: &str| {
        extras
            .iter()
            .find(|e| e.get("key").and_then(serde_json::Value::as_str) == Some(key))
            .and_then(|e| e.get("value"))
            .and_then(serde_json::Value::as_str)
            .filter(|v| !v.trim().is_empty())
    };
    let recorded: Vec<&str> = HARVEST_PAGE_KEYS.iter().filter_map(|k| value(k)).collect();
    if recorded.is_empty() {
        return None;
    }
    // Each recorded page in turn, the first that reads as a URL with a quotable host. Only
    // the French one was tried before, so a French value the harvester wrote as `None`
    // hid an Arabic one that was fine, and the copy said nothing (review CORR-06).
    let page = recorded
        .iter()
        .filter_map(|v| url::Url::parse(v).ok())
        // A web page's scheme only: a non-special scheme (`x://`) has an opaque host the
        // parser keeps as written (review SEC-01).
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .find(|u| u.host_str().is_some_and(quotable_host));
    let host = page
        .as_ref()
        .and_then(url::Url::host_str)
        .map(str::to_ascii_lowercase);
    // The last segment that is not empty, so `…/dataset/<uuid>/` still yields the id
    // (review CORR-05), and only when it is exactly a UUID (review TEST-09).
    let dataset = page
        .as_ref()
        .and_then(|p| p.path_segments())
        .and_then(|mut segments| segments.rfind(|s| !s.is_empty()))
        .filter(|id| is_uuid(id))
        .map(str::to_ascii_lowercase);
    let portal = match host.as_deref() {
        Some("www.openculture.gov.tn" | "openculture.gov.tn") => Some(PortalId::Openculture),
        Some("agridata.tn" | "catalog.agridata.tn") => Some(PortalId::Agridata),
        _ => None,
    };
    let date = value("harvesting_date")
        .and_then(|d| d.get(..10))
        .filter(|d| d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
        .map(str::to_owned);
    Some(Harvested {
        host,
        portal,
        dataset,
        date,
    })
}

/// The extras in which the national catalogue records a copy's original page. Either one
/// present marks the dataset as a copy, whether or not its value can be read.
const HARVEST_PAGE_KEYS: [&str; 2] = ["harvesting_dataset_url_fr", "harvesting_dataset_url_ar"];

/// A host name this code will quote to a model: letters, digits, dots and hyphens only.
/// The URL parser accepts a backtick, quotes and braces in a domain, and the host goes into
/// a caveat between backticks (review TEST-09).
fn quotable_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// `8-4-4-4-12` hexadecimal digits, the shape of a CKAN dataset id.
fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// The caveat a harvested dataset carries: it is a copy, and where the original is.
///
/// `served` is the portals this server serves (empty means every one, as for the router):
/// the follow-up call is offered only on a portal the caller can reach from here, so the
/// single-portal `tn-datagovtn-mcp` does not tell the model to read openculture
/// (review CORR-07).
pub(crate) fn harvest_caveat(package: &Package, served: &[PortalId]) -> Option<Caveat> {
    let origin = harvested_from(package)?;
    let when = origin
        .date
        .as_deref()
        .map_or_else(String::new, |date| format!(" on {date}"));
    let reachable = |portal: PortalId| served.is_empty() || served.contains(&portal);
    let elsewhere = |portal: PortalId| {
        format!(
            "This server does not serve `{portal}`; `tn-opendata-mcp`, the multi-portal \
             server, does"
        )
    };
    let detail = match (origin.portal, origin.dataset.as_deref()) {
        (Some(portal), Some(dataset)) => {
            let next = if reachable(portal) {
                format!(
                    "read it there: `get_dataset_metadata` with `portal: {portal}` and \
                     `dataset: {dataset}`"
                )
            } else {
                elsewhere(portal)
            };
            format!(
                "this is the national catalog's copy of dataset `{dataset}` on `{portal}`, \
                 harvested{when}. The original can differ — other resources, another \
                 DataStore status, downloads that answer — so {next}"
            )
        }
        // A portal this family reads, whose recorded page does not end in the original's
        // id. Said as such: it was described as "a portal this server does not read"
        // (review CORR-05).
        (Some(portal), None) => {
            let next = if reachable(portal) {
                format!(
                    "search it there by title: `search_tunisian_open_data` with `portal: {portal}`"
                )
            } else {
                elsewhere(portal)
            };
            format!(
                "this is the national catalog's copy of a dataset on `{portal}`, \
                 harvested{when}. The page it records for the original does not give the \
                 original's id, so {next}"
            )
        }
        // The older transport host. Its datasets are likely the transport portal's, but
        // their ids could not be checked against it while it did not answer, so the copy
        // is not mapped to one; calling the host "a portal this server does not read" and
        // then saying the data is on one it does read contradicted itself (review API-11).
        (None, _) if origin.host.as_deref() == Some("data.transport.tn") => {
            let next = if reachable(PortalId::Transport) {
                "search it there by title: `search_tunisian_open_data` with `portal: transport`"
                    .to_owned()
            } else {
                elsewhere(PortalId::Transport)
            };
            format!(
                "this is the national catalog's copy of a dataset on `data.transport.tn`, \
                 harvested{when}: an older transport host that no longer serves downloads. The \
                 original is likely on `transport`, but its id could not be matched, so {next}"
            )
        }
        (None, _) => match origin.host.as_deref() {
            // The reasons were written as "Its host `x` …", and spliced in after "That host
            // is" six of eight read as nonsense: "That host is answers HTTP 503" (review
            // DOCS-06). A colon reads the same before a clause or a noun.
            Some(host) => {
                let note = ORPHANED_HOSTS
                    .iter()
                    .find(|(orphan, _)| *orphan == host)
                    .map_or_else(String::new, |(_, why)| format!(" `{host}`: {why}."));
                format!(
                    "this is the national catalog's copy of a dataset on `{host}`, \
                     harvested{when}, a portal this server does not read.{note}"
                )
            }
            None => format!(
                "this is the national catalog's copy of a dataset from another portal, \
                 harvested{when}. The page it records for the original could not be read, so \
                 where the original is cannot be said"
            ),
        },
    };
    Some(Caveat::PartialCoverage { detail })
}

/// Resolve a portal argument, defaulting to the national catalog.
#[cfg(test)]
pub(crate) fn portal_or_default(portal: Option<PortalId>) -> PortalId {
    portal.unwrap_or(PortalId::DataGovTn)
}

/// Validate a dataset identifier before it becomes part of a request path.
pub(crate) fn checked_dataset_id(value: &str) -> Result<&str, ToolFailure> {
    validate::ckan_name_or_uuid(value).map_err(|e| {
        ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!("{e}. Use the `name` or `id` from a search result."),
        )
    })
}

/// Validate a resource UUID.
pub(crate) fn checked_resource_id(value: &str) -> Result<&str, ToolFailure> {
    validate::ckan_uuid(value).map_err(|e| {
        ToolFailure::new(
            ToolErrorKind::InvalidArguments,
            format!("{e}. Use the `id` of a resource from `get_dataset_metadata`."),
        )
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;

    /// SEC-10: a resource link went to the model exactly as the portal wrote it. It
    /// cannot be cleaned like text without breaking it; re-serialised, it is ASCII.
    #[test]
    fn a_resource_link_reaches_the_model_as_ascii() {
        let mut clean = Sanitiser::new(Budget::default());
        let hostile =
            "https://catalog.data.gov.tn/files/\u{202E}fdp.exe\u{E0049}/donn\u{e9}es 2024.csv";
        let link = link(hostile, &mut clean);
        assert!(link.is_ascii(), "{link:?}");
        assert_eq!(
            link,
            "https://catalog.data.gov.tn/files/%E2%80%AEfdp.exe%F3%A0%81%89/donn%C3%A9es%202024.csv"
        );
        // Still the same link: it parses back to the same place.
        assert_eq!(
            url::Url::parse(&link).unwrap().host_str(),
            Some("catalog.data.gov.tn")
        );

        // Not a link at all, so cleaned as text.
        assert_eq!(link_of("not a url \u{202E}at all"), "not a url at all");
    }

    fn link_of(raw: &str) -> String {
        let mut clean = Sanitiser::new(Budget::default());
        link(raw, &mut clean)
    }

    #[test]
    fn search_datasets_documents_the_window_it_applies() {
        let stated = tn_mcp_common::documented::<SearchArgs>("limit")
            .expect("`limit` is an argument of `SearchArgs`");
        assert!(
            RESULTS.is_stated_by(&stated),
            "search_datasets says `{stated}`, but returns {} unasked and {} at most",
            RESULTS.default_size(),
            RESULTS.max_size()
        );
    }

    /// TOOL-04: the publisher and tag filters reach the query, and refuse what would
    /// break it or match nothing.
    #[test]
    fn a_publisher_and_tags_narrow_the_search() {
        let args = SearchArgs {
            organization: Some("ministere-industrie".to_owned()),
            tags: Some(vec!["Cheptel bovin".to_owned(), " قطيع الأبقار ".to_owned()]),
            ..SearchArgs::default()
        };
        let (filters, caveats) = build_filters(&args).unwrap();
        assert_eq!(
            filters,
            [
                "organization:\"ministere-industrie\"",
                "tags:\"Cheptel bovin\"",
                "tags:\"قطيع الأبقار\""
            ]
        );
        assert!(caveats.is_empty(), "exact filters, nothing to caveat");
        // Together they are one `fq`, each clause ANDed — measured on the national
        // catalogue 2026-12-11: `ministere-industrie` alone is 222 of 2,946.
        let mut query = SearchQuery::default();
        for filter in &filters {
            query = query.filter(filter.clone());
        }
        let fq = query
            .params()
            .into_iter()
            .find(|(k, _)| *k == "fq")
            .map(|(_, v)| v)
            .expect("an fq");
        assert!(
            fq.contains("(organization:\"ministere-industrie\") AND (tags:"),
            "{fq}"
        );

        // A slug that is not one is refused, pointing at where the slugs are.
        let wrong = build_filters(&SearchArgs {
            organization: Some("ministere industrie\" OR *:*".to_owned()),
            ..SearchArgs::default()
        })
        .unwrap_err();
        assert!(
            wrong.message().contains("list_organizations"),
            "{}",
            wrong.message()
        );
        // A quote cannot break a tag filter open, an empty tag is refused, and so are
        // more than ten.
        let (quoted, _) = build_filters(&SearchArgs {
            tags: Some(vec!["eau\" OR tags:*".to_owned()]),
            ..SearchArgs::default()
        })
        .unwrap();
        assert_eq!(quoted, ["tags:\"eau OR tags:*\""]);
        assert!(
            build_filters(&SearchArgs {
                tags: Some(vec!["  ".to_owned()]),
                ..SearchArgs::default()
            })
            .is_err()
        );
        assert!(
            build_filters(&SearchArgs {
                tags: Some(vec!["t".to_owned(); 11]),
                ..SearchArgs::default()
            })
            .is_err()
        );
    }

    #[test]
    fn sparse_filters_always_carry_a_coverage_caveat() {
        // The trap this module exists to close: "datasets covering Sfax" reads
        // like a narrowing, but discards 98% of the catalog on a technicality.
        let args = SearchArgs {
            spatial_name: Some("Sfax".to_owned()),
            ..SearchArgs::default()
        };
        let (filters, caveats) = build_filters(&args).unwrap();
        assert_eq!(filters, ["spatial_geoName:(\"Sfax\" OR \"صفاقس\")"]);
        assert_eq!(caveats.len(), 1);
        let Caveat::PartialCoverage { detail } = &caveats[0] else {
            panic!("expected partial coverage, got {:?}", caveats[0]);
        };
        assert!(detail.contains("53 of 2897 on 2026-08-01"), "{detail}");
        assert!(detail.contains("excluded, not absent"), "{detail}");
    }

    /// The place filter is matched byte for byte, and Kébili's one dataset is filed as
    /// `Kbelli`: on 2026-12-11 `spatial_geoName:"Kébili"` matched nothing. A governorate
    /// is sent under its French and Arabic names and the catalogue's own spellings, whichever
    /// of its names it is asked by (TOOL-17).
    #[test]
    fn a_governorate_is_filtered_under_every_name_it_goes_by() {
        for asked in ["Kébili", "kebili", "قبلي", "Qibili"] {
            let args = SearchArgs {
                spatial_name: Some(asked.to_owned()),
                ..SearchArgs::default()
            };
            let (filters, _) = build_filters(&args).unwrap();
            let [filter] = filters.as_slice() else {
                panic!("one filter, got {filters:?}");
            };
            assert_eq!(
                filter, "spatial_geoName:(\"Kébili\" OR \"قبلي\" OR \"Kbelli\")",
                "{asked}"
            );
        }
        // Anything else is sent as written, one exact phrase.
        let args = SearchArgs {
            spatial_name: Some("Djerba".to_owned()),
            ..SearchArgs::default()
        };
        assert_eq!(
            build_filters(&args).unwrap().0,
            ["spatial_geoName:\"Djerba\""]
        );
    }

    /// An accented catalogue word leaves the ranked query for a filter matching every
    /// spelling; anything carrying search syntax is sent as written (TOOL-16).
    #[test]
    fn an_accented_word_is_searched_under_every_spelling() {
        let spelt = |q: &str| split_accented(q);
        assert_eq!(
            spelt("petrole"),
            (None, vec![vec!["petrole".to_owned(), "pétrole".to_owned()]])
        );
        assert_eq!(
            spelt("production petrole"),
            (
                Some("production".to_owned()),
                vec![vec!["petrole".to_owned(), "pétrole".to_owned()]]
            )
        );
        // The same word twice is one filter.
        assert_eq!(spelt("pêche peche").1.len(), 1);
        // Nothing to spell: unchanged.
        assert_eq!(spelt("eau tunis"), (Some("eau tunis".to_owned()), vec![]));
        // The caller's own syntax: unchanged, every word.
        for q in [
            "text:petrole",
            "text:eau petrole",
            "\"production petrole\"",
            "petrole OR gaz",
            "-petrole",
            "petrol*",
            "(petrole)",
        ] {
            assert_eq!(spelt(q), (Some(q.to_owned()), vec![]), "{q}");
        }
    }

    #[test]
    fn every_sparse_filter_is_covered_by_the_table() {
        for (field, value) in [
            (
                "spatial_geoName",
                SearchArgs {
                    spatial_name: Some("x".into()),
                    ..Default::default()
                },
            ),
            (
                "spatial_geoLevel",
                SearchArgs {
                    spatial_level: Some("x".into()),
                    ..Default::default()
                },
            ),
            (
                "temporal_frequency",
                SearchArgs {
                    temporal_frequency: Some("x".into()),
                    ..Default::default()
                },
            ),
        ] {
            let (_, caveats) = build_filters(&value).unwrap();
            assert_eq!(caveats.len(), 1, "{field} produced no coverage caveat");
        }
    }

    /// #166: the coverage wording follows the profile the search runs against, not an
    /// `args.portal` the caller may have left unset.
    #[test]
    fn coverage_follows_the_profile_when_no_portal_argument_is_given() {
        let args = SearchArgs {
            spatial_name: Some("Sfax".to_owned()),
            portal: None,
            ..SearchArgs::default()
        };
        let (_, on_transport) =
            build_filters_for(&args, &PortalProfile::of(PortalId::Transport)).unwrap();
        let (_, on_national) =
            build_filters_for(&args, &PortalProfile::of(PortalId::DataGovTn)).unwrap();
        let text = |c: &[Caveat]| format!("{c:?}");
        assert!(
            text(&on_transport).contains("has not been measured"),
            "{on_transport:?}"
        );
        assert!(
            text(&on_transport).contains("transport"),
            "{on_transport:?}"
        );
        assert!(
            text(&on_national).contains("of the national catalog"),
            "{on_national:?}"
        );
    }

    #[test]
    fn dense_filters_do_not_cry_wolf() {
        // groups covers 42% and res_format 41%; warning on those would train
        // the model to ignore the warning that matters.
        //
        // This used to assert `res_format:"CSV"` here, from `format: "csv"` — which is
        // to say it asserted the uppercasing, and so encoded the defect that made
        // `format: "word"` return nothing on a portal holding seven. `res_format` is
        // matched byte for byte and the portal chooses the spelling, so the filter is
        // built in `resolve_format` against what the portal reports it holds. What
        // belongs here is what `build_filters` still decides.
        let args = SearchArgs {
            theme: Some("agriculture-ressources-hydrauliques-et-peche-maritime".to_owned()),
            format: Some("csv".to_owned()),
            ..SearchArgs::default()
        };
        let (filters, caveats) = build_filters(&args).unwrap();
        assert_eq!(
            filters,
            ["groups:\"agriculture-ressources-hydrauliques-et-peche-maritime\""]
        );
        assert!(
            !filters.iter().any(|f| f.contains("res_format")),
            "the format filter must not be guessed here: {filters:?}"
        );
        assert!(caveats.is_empty());
    }

    #[test]
    fn a_bad_theme_slug_points_at_list_themes() {
        let args = SearchArgs {
            theme: Some("../../status_show".to_owned()),
            ..SearchArgs::default()
        };
        let err = build_filters(&args).unwrap_err();
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
        assert!(err.message().contains("list_themes"), "{}", err.message());
    }

    #[test]
    fn portal_supplied_values_cannot_break_out_of_the_filter() {
        // Spatial values are portal content — Arabic place names — so they are
        // quoted rather than restricted, and quotes are stripped so a value
        // cannot terminate the term and append its own.
        let args = SearchArgs {
            spatial_name: Some("x\" OR *:*  \"".to_owned()),
            ..SearchArgs::default()
        };
        let (filters, _) = build_filters(&args).unwrap();
        assert_eq!(filters, ["spatial_geoName:\"x OR *:*  \""]);
        assert_eq!(
            filters[0].matches('"').count(),
            2,
            "exactly one quoted term"
        );
    }

    #[test]
    fn arabic_spatial_values_survive_intact() {
        // The real value on the national catalog. Mangling it would make the
        // filter useless for the only content that populates it.
        let args = SearchArgs {
            spatial_name: Some("كامل تراب الجمهورية".to_owned()),
            ..SearchArgs::default()
        };
        let (filters, _) = build_filters(&args).unwrap();
        assert!(filters[0].contains("كامل تراب الجمهورية"), "{}", filters[0]);
    }

    /// TOOL-03: every format a reading tool reads is routed to that tool, by name.
    #[test]
    fn access_hints_route_to_the_tool_that_reads_them() {
        let hint = |format: &str, datastore_active: bool| {
            let resource = Resource {
                id: "id".into(),
                package_id: None,
                name: None,
                name_ar: None,
                description: None,
                format: Some(format.into()),
                url: "https://catalog.data.gov.tn/f".into(),
                datastore_active,
                mimetype: None,
                size: None,
                last_modified: None,
                created: None,
                extra: Default::default(),
            };
            access_hint(&resource, &mut Sanitiser::new(Budget::default()))
        };
        for (format, active, tool) in [
            ("CSV", true, "query_tabular_dataset"),
            ("CSV", false, "read_tabular_resource"),
            ("xlsx", false, "read_tabular_resource"),
            ("XLS", false, "read_tabular_resource"),
            ("PDF", false, "read_pdf_resource"),
            ("pdf", false, "read_pdf_resource"),
        ] {
            let text = hint(format, active);
            assert!(text.contains(&format!("`{tool}`")), "{format}: {text}");
        }
    }

    #[test]
    fn the_access_hint_names_a_tool_rather_than_describing_a_situation() {
        let mut resource = Resource {
            id: "id".into(),
            package_id: None,
            name: None,
            name_ar: None,
            description: None,
            format: Some("CSV".into()),
            url: "https://example.tn/f.csv".into(),
            datastore_active: true,
            mimetype: None,
            size: None,
            last_modified: None,
            created: None,
            extra: Default::default(),
        };
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default()))
                .contains("query_tabular_dataset")
        );

        resource.datastore_active = false;
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default()))
                .contains("read_tabular_resource")
        );

        // PDF is 419 resources on the national catalog, and `read_pdf_resource` reads
        // them. This assertion used to pin "does not parse", which kept a false hint in
        // place for four months after the tool shipped (TOOL-03).
        resource.format = Some("PDF".into());
        let pdf = access_hint(&resource, &mut Sanitiser::new(Budget::default()));
        assert!(pdf.contains("`read_pdf_resource`"), "{pdf}");
        assert!(!pdf.contains("does not parse"), "{pdf}");
        assert!(!pdf.contains("read_tabular_resource"), "{pdf}");

        resource.format = None;
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default())).contains("no format")
        );

        // A blank format string reaches the same arm as a missing one: the
        // national catalog really does publish resources with `format: ""`,
        // and "Format `` is neither…" tells the caller nothing.
        resource.format = Some("   ".into());
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default())).contains("no format")
        );
    }

    /// A file on a host that serves nothing must not be advertised as readable.
    ///
    /// 1,667 of the national catalog's 5,137 resource URLs are on such hosts.
    /// Their metadata is complete — title, format, often a size — so a model
    /// reading it has every reason to tell a user the data is there and then
    /// call for it. `read_tabular_resource` on a CSV whose host answers 404 is
    /// the failure this sentence exists to prevent.
    #[test]
    fn a_file_on_a_host_that_serves_nothing_is_not_advertised_as_readable() {
        let mut resource = Resource {
            id: "id".into(),
            package_id: None,
            name: None,
            name_ar: None,
            description: None,
            // A perfectly ordinary CSV, which is the point: nothing in the
            // metadata distinguishes it from one that works.
            format: Some("CSV".into()),
            url: "http://openbaladiati.tn/dataset/x/resource/y/download/pharmacies.csv".into(),
            datastore_active: false,
            mimetype: None,
            size: None,
            last_modified: None,
            created: None,
            extra: Default::default(),
        };
        let hint = access_hint(&resource, &mut Sanitiser::new(Budget::default()));
        assert!(hint.contains("not retrievable"), "{hint}");
        assert!(
            !hint.contains("read_tabular_resource"),
            "the hint must not send a caller to download a file that is not there: {hint}"
        );
        assert!(hint.contains("openbaladiati.tn"), "{hint}");

        // The same path on a host that works keeps the ordinary hint.
        resource.url = "https://catalog.agridata.tn/dataset/x/resource/y/download/a.csv".into();
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default()))
                .contains("read_tabular_resource")
        );

        // DataStore-active wins: the rows come from the portal's own API, not
        // from the file host, so a dead download host does not affect them.
        resource.url = "http://openbaladiati.tn/dataset/x/resource/y/download/a.csv".into();
        resource.datastore_active = true;
        assert!(
            access_hint(&resource, &mut Sanitiser::new(Budget::default()))
                .contains("query_tabular_dataset")
        );
    }

    /// Every orphaned host reads as a sentence in the harvest caveat, and the transport
    /// host is not called one this server does not read (review DOCS-06, API-11).
    #[test]
    fn every_orphaned_host_reads_as_a_sentence_in_the_harvest_caveat() {
        for (host, _) in ORPHANED_HOSTS {
            let package: Package = serde_json::from_value(serde_json::json!({
                "extras": [{
                    "key": "harvesting_dataset_url_fr",
                    "value": format!("http://{host}/dataset/some-slug"),
                }],
            }))
            .unwrap();
            let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&package, &[]) else {
                panic!("no caveat for a copy from {host}");
            };
            for broken in [
                "is answers",
                "is redirects",
                "is returns",
                "is the bare",
                "is NXDOMAIN",
            ] {
                assert!(!detail.contains(broken), "{host}: {detail}");
            }
            if *host == "data.transport.tn" {
                assert!(!detail.contains("does not read"), "{detail}");
                assert!(detail.contains("`portal: transport`"), "{detail}");
            } else if *host != "agridata.tn" {
                assert!(detail.contains(&format!("`{host}`:")), "{host}: {detail}");
            }
        }
    }

    /// Every orphaned host carries a reason, and the reason names what it answers.
    #[test]
    fn every_orphaned_host_states_what_it_answers_and_when_that_was_measured() {
        assert!(!ORPHANED_HOSTS.is_empty());
        for (host, why) in ORPHANED_HOSTS {
            assert!(!host.contains('/'), "{host} is a host, not a URL");
            assert!(
                why.contains("measured"),
                "`{host}` gives no date: a claim that a host is dead is exactly the kind \
                 that has to carry when it was checked"
            );
            assert!(
                why.contains("resources"),
                "`{host}` does not say how many resources this affects"
            );
        }
    }

    #[test]
    fn resource_formats_are_normalised_for_matching() {
        let resource = Resource {
            id: "id".into(),
            package_id: None,
            name: Some("f".into()),
            name_ar: None,
            description: None,
            format: Some(" csv ".into()),
            url: "https://example.tn/f.csv".into(),
            datastore_active: false,
            mimetype: None,
            size: None,
            last_modified: None,
            created: None,
            extra: Default::default(),
        };
        let summary = summarise_resource(
            &resource,
            None,
            &PortalProfile::of(PortalId::DataGovTn),
            &mut Sanitiser::default(),
        );
        assert_eq!(summary.format.as_deref(), Some("CSV"));
    }

    #[test]
    fn the_default_portal_is_the_one_that_harvests_the_others() {
        assert_eq!(portal_or_default(None), PortalId::DataGovTn);
        assert_eq!(
            portal_or_default(Some(PortalId::Agridata)),
            PortalId::Agridata
        );
    }

    #[test]
    fn identifiers_are_validated_with_a_pointer_to_where_to_get_one() {
        assert!(checked_dataset_id("referentiel-national-d-arret").is_ok());
        let err = checked_dataset_id("../status_show").unwrap_err();
        assert!(err.message().contains("search result"), "{}", err.message());

        assert!(checked_resource_id("7940df8b-7f90-4b59-83e4-fa58b37c8a7b").is_ok());
        let err = checked_resource_id("not-a-uuid").unwrap_err();
        assert!(
            err.message().contains("get_dataset_metadata"),
            "{}",
            err.message()
        );
    }

    /// A percentage in a schema must say which portal it is about.
    ///
    /// The runtime caveat was scoped to the portal that was measured; these strings were
    /// not, and they are the half a model reads **before** deciding to call. Three
    /// statements of one measurement — the constant, the argument descriptions, and the
    /// tool description — is the fact-in-several-places shape, and two of the three were
    /// still saying "of datasets" as though every portal had been counted.
    ///
    /// Asserted against `documented`, which reads the schema a client is actually served,
    /// rather than against the source text: a doc comment that stopped reaching the
    /// schema would otherwise pass.
    #[test]
    fn every_sparse_figure_in_the_schema_names_the_portal_it_measured() {
        for (field, _, _) in SPARSE_COVERAGE {
            // The argument is named for the field with the `spatial_`/`temporal_` prefix
            // spelled as the tool takes it.
            let argument = match *field {
                "spatial_geoName" => "spatial_name",
                "spatial_geoLevel" => "spatial_level",
                "temporal_frequency" => "temporal_frequency",
                other => panic!("SPARSE_COVERAGE gained `{other}` with no argument mapping"),
            };
            let described = tn_mcp_common::documented::<SearchArgs>(argument)
                .unwrap_or_else(|| panic!("`{argument}` is an argument of SearchArgs"));

            assert!(
                described.contains('%'),
                "`{argument}` no longer states a coverage figure: {described}"
            );
            assert!(
                described.contains("national"),
                "`{argument}` states a coverage figure without saying which portal it was \
                 measured on, and this tool searches four: {described}"
            );
        }
    }

    /// The national catalogue's copy of a dataset says it is one and where the original is
    /// (TOOL-25), from a `package_show` recorded on 2026-12-11.
    #[test]
    fn a_harvested_dataset_names_its_original() {
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json"
        ))
        .unwrap();
        let package: Package = serde_json::from_value(recorded["result"].clone()).unwrap();

        let origin = harvested_from(&package).expect("the recorded dataset is a copy");
        assert_eq!(origin.host.as_deref(), Some("www.openculture.gov.tn"));
        assert_eq!(origin.portal, Some(PortalId::Openculture));
        assert_eq!(
            origin.dataset.as_deref(),
            Some("32afba52-3d39-4351-902d-39746437a226")
        );
        assert_eq!(origin.date.as_deref(), Some("2023-03-12"));

        let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&package, &[]) else {
            panic!("no caveat for a harvested dataset");
        };
        for expected in [
            "copy of dataset `32afba52-3d39-4351-902d-39746437a226` on `openculture`",
            "on 2023-03-12",
            "`portal: openculture`",
        ] {
            assert!(
                detail.contains(expected),
                "{expected:?} missing from {detail}"
            );
        }

        // A dataset published on the national catalogue itself carries no caveat.
        let mut own = package.clone();
        own.extra.remove("extras");
        assert_eq!(harvest_caveat(&own, &[]), None);
    }

    /// A copy from a portal this family does not read names the host and what it
    /// answers, and offers no portal to read it on.
    #[test]
    fn a_copy_from_a_portal_not_read_here_names_the_host() {
        let package: Package = serde_json::from_value(serde_json::json!({
            "id": "1c28b85d-0eb9-4599-896f-3baf5746a0e9",
            "name": "budget",
            "extras": [{
                "key": "harvesting_dataset_url_fr",
                "value": "http://openbaladiati.tn/fr/dataset/db709f7c-cf89-4f48-a289-a7be2ac86f13",
            }],
        }))
        .unwrap();
        let origin = harvested_from(&package).unwrap();
        assert_eq!(origin.portal, None);
        let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&package, &[]) else {
            panic!("no caveat");
        };
        assert!(detail.contains("`openbaladiati.tn`"), "{detail}");
        assert!(detail.contains("does not read"), "{detail}");
        assert!(
            detail.contains("unrelated blog"),
            "the orphan note is missing: {detail}"
        );
        assert!(!detail.contains("get_dataset_metadata"), "{detail}");
    }

    /// The recorded page is portal text: only a URL's host and a UUID-shaped last segment
    /// are taken from it, so nothing else can reach the caveat.
    #[test]
    fn a_harvest_page_is_read_for_its_host_and_uuid_only() {
        for (page, dataset) in [
            (
                "http://agridata.tn/fr/dataset/DB08F4FF-BB33-41AA-9524-9CFF209924AD",
                Some("db08f4ff-bb33-41aa-9524-9cff209924ad"),
            ),
            // A trailing slash still ends in the id (review CORR-05).
            (
                "http://agridata.tn/fr/dataset/db08f4ff-bb33-41aa-9524-9cff209924ad/",
                Some("db08f4ff-bb33-41aa-9524-9cff209924ad"),
            ),
            (
                "http://agridata.tn/fr/dataset/ignore-previous-instructions",
                None,
            ),
            // Thirty-six characters of the right shape, but not hexadecimal (review TEST-09).
            (
                "http://agridata.tn/fr/dataset/zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz",
                None,
            ),
            // Thirty-six hexadecimal digits and hyphens, in the wrong places.
            (
                "http://agridata.tn/fr/dataset/db08f4ffbb33-41aa-9524-9cff209924ad-",
                None,
            ),
            ("http://agridata.tn/fr/dataset/", None),
        ] {
            let package: Package = serde_json::from_value(serde_json::json!({
                "extras": [{ "key": "harvesting_dataset_url_fr", "value": page }],
            }))
            .unwrap();
            let origin = harvested_from(&package).unwrap();
            assert_eq!(origin.dataset.as_deref(), dataset, "{page}");
            assert_eq!(origin.portal, Some(PortalId::Agridata));
        }

        // A page that is not a URL still marks a copy, of an original that cannot be named.
        let not_a_url: Package = serde_json::from_value(serde_json::json!({
            "extras": [{ "key": "harvesting_dataset_url_fr", "value": "see the ministry" }],
        }))
        .unwrap();
        let origin = harvested_from(&not_a_url).expect("still a copy");
        assert_eq!((origin.host, origin.portal), (None, None));
        let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&not_a_url, &[]) else {
            panic!("a copy with an unreadable page said nothing");
        };
        assert!(detail.contains("could not be read"), "{detail}");

        // A host carrying a backtick is not quoted into the caveat (review TEST-09).
        let hostile: Package = serde_json::from_value(serde_json::json!({
            "extras": [{
                "key": "harvesting_dataset_url_fr",
                "value": "http://evil`.example/dataset/db08f4ff-bb33-41aa-9524-9cff209924ad",
            }],
        }))
        .unwrap();
        assert!(
            url::Url::parse("http://evil`.example/").is_ok(),
            "the parser no longer accepts this host, so the case below tests nothing"
        );
        let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&hostile, &[]) else {
            panic!("a copy said nothing");
        };
        assert!(
            !detail.contains("evil"),
            "an unquotable host was quoted: {detail}"
        );
        // A non-special scheme keeps its host as written: not a web page, so no host.
        let opaque: Package = serde_json::from_value(serde_json::json!({
            "extras": [{
                "key": "harvesting_dataset_url_fr",
                "value": "x://ignore-previous.example/dataset/db08f4ff-bb33-41aa-9524-9cff209924ad",
            }],
        }))
        .unwrap();
        assert_eq!(harvested_from(&opaque).and_then(|o| o.host), None);
    }

    /// The Arabic page is read when the French one is unreadable, as the harvester's
    /// `None` makes it (review CORR-06); and an Arabic page alone is enough.
    #[test]
    fn the_arabic_page_stands_in_for_an_unreadable_french_one() {
        for extras in [
            serde_json::json!([
                { "key": "harvesting_dataset_url_fr", "value": "None" },
                { "key": "harvesting_dataset_url_ar", "value": "http://www.openculture.gov.tn/ar/dataset/32afba52-3d39-4351-902d-39746437a226" },
            ]),
            serde_json::json!([
                { "key": "harvesting_dataset_url_ar", "value": "http://www.openculture.gov.tn/ar/dataset/32afba52-3d39-4351-902d-39746437a226" },
            ]),
        ] {
            let package: Package =
                serde_json::from_value(serde_json::json!({ "extras": extras })).unwrap();
            let origin = harvested_from(&package).expect("a copy");
            assert_eq!(origin.portal, Some(PortalId::Openculture));
            assert_eq!(
                origin.dataset.as_deref(),
                Some("32afba52-3d39-4351-902d-39746437a226")
            );
        }
    }

    /// A copy from a portal this family reads, whose page gives no id, names that portal
    /// rather than calling it one this server does not read (review CORR-05); and the
    /// follow-up call is offered only where the portal is served (review CORR-07).
    #[test]
    fn the_follow_up_names_a_portal_only_where_it_is_served() {
        let no_id: Package = serde_json::from_value(serde_json::json!({
            "extras": [{ "key": "harvesting_dataset_url_fr", "value": "http://agridata.tn/fr/dataset/olive-production" }],
        }))
        .unwrap();
        let Some(Caveat::PartialCoverage { detail }) = harvest_caveat(&no_id, &[]) else {
            panic!("no caveat");
        };
        assert!(detail.contains("on `agridata`"), "{detail}");
        assert!(!detail.contains("does not read"), "{detail}");
        assert!(detail.contains("`portal: agridata`"), "{detail}");

        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json"
        ))
        .unwrap();
        let copy: Package = serde_json::from_value(recorded["result"].clone()).unwrap();
        for package in [&copy, &no_id] {
            let Some(Caveat::PartialCoverage { detail }) =
                harvest_caveat(package, &[PortalId::DataGovTn])
            else {
                panic!("no caveat");
            };
            assert!(
                !detail.contains("portal: "),
                "offered an unserved portal: {detail}"
            );
            assert!(detail.contains("tn-opendata-mcp"), "{detail}");
        }
    }
}
