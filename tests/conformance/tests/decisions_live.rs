//! The numbers that closed decisions, re-run against the portals.
//!
//! ```sh
//! cargo test -p tn-conformance --features live-tests --test decisions_live -- --ignored --nocapture
//! ```
//!
//! # The asymmetry this exists to close
//!
//! This repository guards what it *built* to the point of pedantry. The tool
//! surface is pinned by a golden file that fails the build on a rename;
//! `documented_counts.rs` walks every document and fails on a tool count that
//! does not match the tree; `derived_docs.rs` refuses a hand-edited inventory;
//! `resource_host_survey_live.rs` fails on a new resource host.
//!
//! **What it did not build had nothing.** A count that justified *not* building
//! a tool was written once, in prose, and never re-run. Nothing in
//! `cargo test --workspace` would have noticed it stopped being true.
//!
//! A 2026-08-17 sweep tested 50 such claims: **13 refuted, 18 partly wrong**.
//! Two refusals had to be withdrawn outright. See
//! `docs/07-reference/REVERIFY-2026-08-17.md`, and issue #62 for this argument
//! at length.
//!
//! # Every decision here carries the query that produced it, in full
//!
//! That is the point, and it is what was missing. This file's own first live
//! run made the case better than the argument does: two of the checks it then
//! had failed, and **both failures were in the checks, not in the portals**.
//!
//! This sentence used to state how many checks there are. It has been wrong
//! three times — *five*, then *six*, then *seven* — each time because a check
//! was added and the prose was not. A doc comment cannot count the `#[test]`
//! attributes below it, so the number is gone rather than corrected a fourth
//! time. **A figure nothing can check does not belong in a file about figures
//! nothing can check.**
//!
//! - `listagriculturalcooperatives` was reopened on "14 datasets across 13 of
//!   24 governorates". The prose named the query that *failed* — unaccented
//!   `cooperative`, which returns 1 — and never named the one that produced 14.
//!   Written a day later, this file guessed `SMSA`. `SMSA` returns 5. The
//!   figure comes from [`COOPERATIVES`], and nothing said so.
//! - `searchpetroleumcontracts` was refused on "64 datasets, 0 DataStore-active
//!   resources, 174 PDFs". `MCP-08 § 0` records the query as
//!   `text:petrole OR text:hydrocarbure OR …`. **The `…` is not recoverable.**
//!   No disjunction reconstructed here returns 64, and the nearest honest one
//!   returns 32 datasets with *two* active resources, not zero.
//!
//! So every query below is a complete, literal CKAN `q`, and [`Decision::check`]
//! prints the `curl` that reproduces it. A number with no query is not evidence;
//! a number with an abbreviated query is not evidence either.
//!
//! # Why these are `text:`-qualified rather than folded spellings
//!
//! CKAN's bare `q` searches a narrow default field with AND-ish
//! minimum-should-match, so `a OR b` is *narrower* than `a` alone. Only
//! `text:`-qualified terms union — `MCP-08 § 0` records this, having nearly
//! closed that server as "no data" on the strength of it.
//!
//! An earlier draft of this file worked around the missing queries by asking
//! each spelling separately and taking the largest count. That is a lower bound
//! on the union, and it undercounts exactly like the accent bug it was written
//! to fix: max(`petrole`, `pétrole`, `hydrocarbure`) is 18, the union is 32.
//!
//! # Tolerances, and why some of them are exact
//!
//! These are live portals with changing content, so a count that moves by one
//! is weather rather than a finding. Each decision states what movement matters:
//!
//! - [`Tolerance::Within`] — a ratio. Catalogue growth is normal.
//! - [`Tolerance::Exact`] — any movement is a finding. Reserved for figures that
//!   are *revisit triggers* rather than measurements: a subject with no
//!   queryable resources going non-zero is precisely the event that reopens the
//!   decision not to build a tool over it.
//!
//! # Skipping is not passing
//!
//! A portal that does not answer skips, green, with the reason on stdout — the
//! convention `crates/tn-ckan-server/tests/common/mod.rs` sets out. **A skipped
//! run is not evidence the decisions still hold.**
//!
//! # What this does not cover
//!
//! `registre.data.gov.tn` and `openbaladiati.tn` are parked and have no client
//! in this workspace, so their triggers stay shell snippets in
//! `REVERIFY-2026-08-17.md` § 7. Stated rather than quietly omitted: this suite
//! is not the whole of the re-check.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::collections::{BTreeMap, BTreeSet};

use tn_ckan_client::{CkanClient, CkanClientConfig, SearchQuery};
use tn_html_crawl::{InterieurMcpServer, SearchArgs};

/// The query that returns the 14 cooperative datasets, recorded because it was
/// not: `SMSA` returns 5 and unaccented `cooperative` returns 1.
///
/// It works because every one of the 14 is titled some variant of *Sociétés
/// **Mutuelles** de Services Agricoles*, which is the term Tunisian law uses.
const COOPERATIVES: &str = "text:mutuelle";

/// The petroleum *contracts* — the subject `searchpetroleumcontracts` names.
///
/// Narrower than the wider petroleum subject on purpose. The refusal is about
/// contracts, and these are the concession instruments themselves.
const CONTRACTS: &str = "text:concession AND text:hydrocarbures";

/// The wider petroleum subject, as an explicit union.
const PETROLEUM: &str = "text:petrole OR text:pétrole OR text:hydrocarbure";

/// Useful addresses, as an explicit union.
const ADDRESSES: &str = "text:adresse OR text:adresses";

/// What movement in a recorded figure is a finding.
#[derive(Debug, Clone, Copy)]
enum Tolerance {
    /// Any change at all. For revisit triggers — see the module note.
    Exact,
    /// A proportion of the recorded value, either direction.
    Within(f64),
}

/// One number that closed a decision.
struct Decision {
    /// The decision this figure supports, in the words the doc uses.
    closed: &'static str,
    /// Where it is recorded, so a failure names the file to edit.
    recorded_in: &'static str,
    /// The portal host, so the failure can print a runnable command.
    portal: &'static str,
    /// **The query, complete.** Without it the number cannot be checked.
    query: &'static str,
    /// What is being counted — datasets, or resources of some kind.
    unit: &'static str,
    /// What was measured, and when.
    was: u64,
    /// What movement matters.
    tolerance: Tolerance,
}

impl Decision {
    /// Compare `now` against the record, and explain rather than merely fail.
    fn check(&self, now: u64) {
        let ok = match self.tolerance {
            Tolerance::Exact => now == self.was,
            Tolerance::Within(ratio) => {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "catalogue counts are in the thousands at most"
                )]
                let (was, now) = (self.was as f64, now as f64);
                let allowed = (was * ratio).max(2.0);
                (now - was).abs() <= allowed
            }
        };

        println!(
            "  {}  {} — was {}, now {}   [{}]",
            if ok { "ok   " } else { "MOVED" },
            self.unit,
            self.was,
            now,
            self.query
        );

        assert!(
            ok,
            "\n\
             A figure that closed a decision has moved.\n\n\
             \x20 decision : {}\n\
             \x20 recorded : {} — says {} {}\n\
             \x20 measured : {} {}\n\n\
             Reproduce it:\n\n\
             \x20 {}\n\n\
             This is not a test failure to silence by editing the number. The number \
             is the *evidence* for a decision, so the decision is what needs \
             revisiting — and then the document, with today's date and this query \
             beside it.\n",
            self.closed,
            self.recorded_in,
            self.was,
            self.unit,
            now,
            self.unit,
            self.curl()
        );
    }

    /// The command a reader can paste to check the figure themselves.
    fn curl(&self) -> String {
        format!(
            "curl -sS --get 'https://{}/api/3/action/package_search' \\\n\
             \x20   --data-urlencode 'q={}' --data 'rows=0'",
            self.portal, self.query
        )
    }
}

/// Connect, or report why not and let the caller skip.
async fn portal(which: &str) -> Option<CkanClient> {
    let built = match which {
        "catalog.agridata.tn" => CkanClientConfig::agridata(),
        _ => CkanClientConfig::data_gov_tn(),
    };
    let config = match built {
        Ok(c) => c,
        Err(e) => {
            println!("{which}: cannot configure a client ({e}); skipping");
            return None;
        }
    };
    match CkanClient::connect(config).await {
        Ok(client) => Some(client),
        Err(e) => {
            println!("{which} is not answering ({e}); skipping rather than failing");
            None
        }
    }
}

/// Datasets matching `q`, or `None` if the portal did not answer.
async fn count(client: &CkanClient, q: &str) -> Option<u64> {
    let query = SearchQuery {
        q: Some(q.to_owned()),
        rows: 0,
        ..SearchQuery::default()
    };
    match client.package_search(&query).await {
        Ok(result) => Some(result.count),
        Err(e) => {
            println!("  query `{q}` failed ({e})");
            None
        }
    }
}

/// Every resource under `q`, as `(total, DataStore-active)`.
///
/// The subsets guarded here are tens of datasets, so one page holds them and
/// the count is over the whole subject rather than a sample. A query widened
/// past `rows` would silently start measuring a prefix, so each caller asserts
/// the dataset count first, through a [`Decision`].
async fn resources(client: &CkanClient, q: &str, rows: u32) -> Option<(usize, u64)> {
    let query = SearchQuery {
        q: Some(q.to_owned()),
        rows,
        ..SearchQuery::default()
    };
    let result = match client.package_search(&query).await {
        Ok(result) => result,
        Err(e) => {
            println!("  resource sweep for `{q}` failed ({e})");
            return None;
        }
    };
    let all: Vec<_> = result.results.iter().flat_map(|p| &p.resources).collect();
    let active = all.iter().filter(|r| r.datastore_active).count() as u64;
    Some((all.len(), active))
}

// ------------------------------------------------------------------ MCP-02

/// The cooperative count, which was wrong and reopened the tool.
///
/// Recorded as one dataset. Re-measured 2026-08-17 as 14 across 13 of 24
/// governorates under [`COOPERATIVES`].
///
/// The spread is asserted as well as the count, because the spread is what the
/// decision turns on: a tool called `list_agricultural_cooperatives` covering
/// one governorate is the thing the original refusal was right about.
#[tokio::test]
#[ignore = "counts datasets on catalog.agridata.tn"]
async fn the_agricultural_cooperative_subset_is_the_size_the_record_claims() {
    let host = "catalog.agridata.tn";
    let Some(client) = portal(host).await else {
        return;
    };
    let decision = Decision {
        closed: "listagriculturalcooperatives was refused, then reopened as #61",
        recorded_in: "docs/01-program/COMPATIBILITY.md § MCP-02",
        portal: host,
        query: COOPERATIVES,
        unit: "datasets",
        was: 14,
        tolerance: Tolerance::Within(0.4),
    };
    let Some(now) = count(&client, COOPERATIVES).await else {
        return;
    };
    decision.check(now);

    let query = SearchQuery {
        q: Some(COOPERATIVES.to_owned()),
        rows: 100,
        ..SearchQuery::default()
    };
    let Ok(result) = client.package_search(&query).await else {
        println!("  the title sweep failed; skipping the governorate spread");
        return;
    };
    let governorates: BTreeSet<String> = result
        .results
        .iter()
        .filter_map(|p| governorate_in(&p.title))
        .collect();
    println!(
        "  {} governorates named: {}",
        governorates.len(),
        governorates
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    );

    assert!(
        governorates.len() >= 8,
        "The cooperative datasets now name {} of Tunisia's 24 governorates, down from \
         13. The refusal that #61 withdrew was that this subject covers one governorate \
         and a national tool would promise more than it delivers. Below a national \
         spread that refusal starts being right again, so #61 needs re-arguing rather \
         than this floor lowering.",
        governorates.len()
    );
}

/// The governorate a dataset title names, if it names one.
///
/// Titles are inconsistent — `-Gouvernorat de Sfax`, `Gouvernorat Kébili`,
/// `gouvernorat de Tunis` — so this takes the first word after the marker and
/// tolerates a missing article. It feeds a floor assertion, never an exact
/// count, because the parse is heuristic and the portal's titles are prose.
fn governorate_in(title: &str) -> Option<String> {
    let lower = title.to_lowercase();
    let at = lower.find("gouvernorat")?;
    lower
        .get(at + "gouvernorat".len()..)?
        .split_whitespace()
        .find(|word| !matches!(*word, "de" | "du" | "des" | "d'" | "-" | "|"))
        .map(|word| word.trim_matches(['-', ',', '(', ')', '«', '»']).to_owned())
        .filter(|word| !word.is_empty())
}

// ------------------------------------------------------------------ MCP-08

/// Petroleum **contracts** have no queryable resource, which is the refusal.
///
/// `Exact` on the queryable count. Zero is a **revisit trigger**, not a
/// measurement — the moment the portal loads one of these concessions into the
/// DataStore, `searchpetroleumcontracts` becomes worth reconsidering.
///
/// Measured 2026-08-17: 12 datasets, 15 resources, 14 of them PDF, 0 active.
#[tokio::test]
#[ignore = "counts datasets and resources on catalog.data.gov.tn"]
async fn petroleum_contracts_still_have_no_queryable_resource() {
    let host = "catalog.data.gov.tn";
    let Some(client) = portal(host).await else {
        return;
    };

    let Some(now) = count(&client, CONTRACTS).await else {
        return;
    };
    Decision {
        closed: "searchpetroleumcontracts not built — the contracts are PDFs, not rows",
        recorded_in: "docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md § 0",
        portal: host,
        query: CONTRACTS,
        unit: "datasets",
        was: 12,
        tolerance: Tolerance::Within(0.5),
    }
    .check(now);

    let Some((total, active)) = resources(&client, CONTRACTS, 100).await else {
        return;
    };
    println!("  {active} of {total} contract resources are DataStore-active");
    Decision {
        closed: "searchpetroleumcontracts not built — a tool returning rows would have none",
        recorded_in: "docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md § 0",
        portal: host,
        query: CONTRACTS,
        unit: "DataStore-active resources",
        was: 0,
        tolerance: Tolerance::Exact,
    }
    .check(active);
}

/// The wider petroleum subject: two queryable resources, and neither is a contract.
///
/// Recorded on 2026-08-03 as 64 datasets and 0 active, under a query written
/// `text:petrole OR text:hydrocarbure OR …`. The elision cannot be recovered and
/// no reconstruction returns 64, so this re-anchors on a union stated in full.
///
/// The two active resources are a barrel-price series and a filling-station
/// list. They are why the refusal is now recorded against [`CONTRACTS`]: the
/// wider subject was never entirely file-only, and saying it was overstated a
/// case that did not need overstating.
#[tokio::test]
#[ignore = "counts datasets and resources on catalog.data.gov.tn"]
async fn the_wider_petroleum_subject_is_still_almost_entirely_files() {
    let host = "catalog.data.gov.tn";
    let Some(client) = portal(host).await else {
        return;
    };

    let Some(now) = count(&client, PETROLEUM).await else {
        return;
    };
    Decision {
        closed: "the MCP-08 petroleum row — a subject well represented but barely queryable",
        recorded_in: "docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md § 0",
        portal: host,
        query: PETROLEUM,
        unit: "datasets",
        was: 32,
        tolerance: Tolerance::Within(0.4),
    }
    .check(now);

    let Some((total, active)) = resources(&client, PETROLEUM, 100).await else {
        return;
    };
    println!("  {active} of {total} petroleum resources are DataStore-active");
    Decision {
        closed: "the MCP-08 petroleum row — read with read_tabular_resource and read_pdf_resource",
        recorded_in: "docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md § 0",
        portal: host,
        query: PETROLEUM,
        unit: "DataStore-active resources",
        was: 2,
        tolerance: Tolerance::Exact,
    }
    .check(active);
}

/// The energy and mining figures measure a **group title**, not a subject.
///
/// `text:energie` and `text:mine` both match the CKAN group
/// *"Industrie, Mines et Energie"* through Solr's catch-all field, which is why
/// both land on the same number. Recorded as 278 and 276 as though they were
/// two subject counts; they are one group.
///
/// This asserts the *artifact*, because that is what the record now says. If
/// the two ever diverge, the group has been renamed or split and the figures in
/// `COMPATIBILITY.md` mean something different again.
#[tokio::test]
#[ignore = "counts datasets on catalog.data.gov.tn"]
async fn the_energy_and_mining_counts_are_still_the_same_group_seen_twice() {
    let Some(client) = portal("catalog.data.gov.tn").await else {
        return;
    };
    let (Some(energy), Some(mining)) = (
        count(&client, "text:energie").await,
        count(&client, "text:mine").await,
    ) else {
        return;
    };

    println!("  text:energie={energy}  text:mine={mining}");
    let spread = energy.abs_diff(mining);
    assert!(
        spread <= 5,
        "`text:energie` returns {energy} and `text:mine` returns {mining}. Recorded, these \
         two converge because both match the group title \"Industrie, Mines et Energie\" \
         through Solr's catch-all `text` field — they are one group counted twice, not \
         two subjects. A spread of {spread} means that is no longer what they measure, \
         and COMPATIBILITY.md § MCP-08 needs re-deriving rather than re-numbering."
    );
}

/// Useful addresses: the row whose figures reproduced.
///
/// 49 datasets and 26 DataStore-active resources, against 53 and 26 recorded on
/// 2026-08-03. The active count is the one the decision rests on — this subject
/// is queryable, and `read_tabular_resource` is what reaches it.
#[tokio::test]
#[ignore = "counts datasets and resources on catalog.data.gov.tn"]
async fn the_useful_addresses_subset_is_still_queryable_through_the_generic_tools() {
    let host = "catalog.data.gov.tn";
    let Some(client) = portal(host).await else {
        return;
    };
    let Some(now) = count(&client, ADDRESSES).await else {
        return;
    };
    Decision {
        closed: "getusefuladdresses not built — served by search + read_tabular_resource",
        recorded_in: "docs/01-program/COMPATIBILITY.md § MCP-08",
        portal: host,
        query: ADDRESSES,
        unit: "datasets",
        was: 49,
        tolerance: Tolerance::Within(0.3),
    }
    .check(now);

    let Some((total, active)) = resources(&client, ADDRESSES, 100).await else {
        return;
    };
    println!("  {active} of {total} address resources are DataStore-active");
    assert!(
        active > 0,
        "No address resource is DataStore-active. `getusefuladdresses` was refused \
         because the generic pair already reaches this subject — `search_tunisian_open_data` \
         to find it and `read_tabular_resource` to read it. At zero that is no longer \
         true and the refusal needs re-arguing."
    );
}

// ------------------------------------------------------------------ MCP-06

/// The terms that find the interior portal's road-safety subset.
///
/// Written out for the reason this whole file exists. The refusal said "39
/// datasets whose coverage ends in 2013 for thirteen of them" and named no way
/// to find them, so it was unfalsifiable — the same defect that cost two wrong
/// decisions elsewhere in this file.
///
/// Deliberately narrower than it could be: a bare `route` also matches
/// *"Transactions cadre pour l'équipement des communes … entretien des routes"*,
/// which is municipal procurement rather than road safety. Folding is applied,
/// so the unaccented forms here match the portal's accented titles.
const ROAD_SAFETY: [&str; 6] = [
    "accident",
    "securite routiere",
    "police de la circulation",
    "garde de la circulation",
    "infractions routieres",
    "accidents routiers",
];

/// The road-safety subset is still an archive, not a feed.
///
/// `get_road_safety_statistics` is refused because a nationally-named,
/// present-tense tool would answer from a decade-old fragment. **That refusal
/// rests entirely on the dates**, so the dates are what this checks — and it
/// checks the direction that would reopen the decision: if the ministry
/// resumed publishing, the newest year would move and the tool would be worth
/// building.
///
/// Measured 2026-08-17 across all 210 catalogue titles: 41 datasets, 29 of them
/// naming 2013 or earlier, and **2015 is the newest year any title names**.
#[tokio::test]
#[ignore = "crawls the 21 listing pages of opendata.interieur.gov.tn"]
async fn the_road_safety_subset_is_still_an_archive_rather_than_a_feed() {
    let Ok(server) = InterieurMcpServer::new() else {
        println!("the interior server could not be built; skipping");
        return;
    };
    let Ok(result) = server
        .search_interior_datasets(rmcp::handler::server::wrapper::Parameters(SearchArgs {
            limit: Some(200),
            ..SearchArgs::default()
        }))
        .await
    else {
        println!("opendata.interieur.gov.tn is not answering; skipping rather than failing");
        return;
    };

    let titles: Vec<&str> = result
        .0
        .data
        .datasets
        .iter()
        .map(|d| d.title.as_str())
        .collect();
    let matching: Vec<&&str> = titles
        .iter()
        .filter(|title| {
            let folded = tn_mcp_common::fold(title);
            ROAD_SAFETY.iter().any(|term| folded.contains(term))
        })
        .collect();

    let newest = matching
        .iter()
        .filter_map(|title| year_in(title))
        .max()
        .unwrap_or(0);
    println!(
        "  {} road-safety datasets of {} crawled; newest year named in a title: {newest}",
        matching.len(),
        titles.len()
    );

    Decision {
        closed: "get_road_safety_statistics not built — a decade-old fragment under a \
                 present-tense name",
        recorded_in: "docs/01-program/COMPATIBILITY.md § MCP-06",
        portal: "opendata.interieur.gov.tn",
        query: "titles matching {accident, securite routiere, police/garde de la circulation, \
                infractions routieres, accidents routiers}, accent-folded",
        unit: "datasets",
        was: 41,
        tolerance: Tolerance::Within(0.3),
    }
    .check(matching.len() as u64);

    assert!(
        newest > 0 && newest <= 2016,
        "the newest road-safety dataset now names {newest}. The refusal is that this subject \
         is an archive — 2015 was the newest title on 2026-08-17, and thirteen years of \
         nothing is what makes a present-tense tool name misleading. If the ministry has \
         resumed publishing, `get_road_safety_statistics` is worth building and \
         COMPATIBILITY.md § MCP-06 needs re-arguing rather than this bound moving."
    );
}

/// The last four-digit year a title names, if it names one.
fn year_in(title: &str) -> Option<u32> {
    let bytes: Vec<char> = title.chars().collect();
    let mut newest = None;
    for window in bytes.windows(4) {
        let text: String = window.iter().collect();
        if text.chars().all(|c| c.is_ascii_digit())
            && let Ok(year) = text.parse::<u32>()
            && (1900..=2100).contains(&year)
        {
            newest = Some(newest.map_or(year, |n: u32| n.max(year)));
        }
    }
    newest
}

// ------------------------------------------------------------------ MCP-01

/// The DataStore coverage that justifies the whole tabular crate.
///
/// **Every resource, not a sample.** 215 of 5,241 (**4.10%**) on
/// `catalog.data.gov.tn`, enumerated 2026-12-21 at `rows=200`. The servers quote it from
/// `tn_ckan_server::NATIONAL_DATASTORE_COVERAGE`; when this run counts something else,
/// the constant and the documents `quoted_figures.rs` names are the places to change.
///
/// The figure this replaced was `73 / 971` = 7.5%, from a sample that
/// over-represented the queryable slice by a factor of two, and it had reached
/// fourteen documents and tool descriptions before anyone re-ran it.
///
/// **The first version of this test was a sample too**, and worse: 200 datasets
/// off the front of the catalogue gave 1.61%, wrong in the other direction, and
/// it printed that number while criticising 7.5%. Enumerating costs 26 requests
/// once a run — the price of the number meaning what it says.
///
/// The assertion is one-sided on purpose. The argument for putting file
/// ingestion in a shared crate needs coverage to be *small*; it does not care
/// whether the figure is 1.6 or 4.1. What would break the argument is coverage
/// climbing, and that is a design decision rather than a statistic.
#[tokio::test]
#[ignore = "enumerates every resource on catalog.data.gov.tn"]
async fn a_datastore_only_design_would_still_reach_almost_none_of_the_catalog() {
    let Some(client) = portal("catalog.data.gov.tn").await else {
        return;
    };

    let mut resources = 0_u64;
    let mut active = 0_u64;
    let mut start = 0_u32;
    loop {
        let query = SearchQuery {
            rows: 200,
            start,
            ..SearchQuery::default()
        };
        let Ok(page) = client.package_search(&query).await else {
            println!("the catalogue stopped answering at start={start}; skipping");
            return;
        };
        if page.results.is_empty() {
            break;
        }
        for package in &page.results {
            resources += package.resources.len() as u64;
            active += package
                .resources
                .iter()
                .filter(|r| r.datastore_active)
                .count() as u64;
        }
        start += 200;
        if u64::from(start) >= page.count {
            break;
        }
    }

    if resources == 0 {
        println!("no resources enumerated; skipping");
        return;
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "the catalogue holds a few thousand resources"
    )]
    let percent = (active as f64 / resources as f64) * 100.0;
    println!("  {active}/{resources} resources DataStore-active — {percent:.2}% (every resource)");

    assert!(
        percent < 25.0,
        "DataStore coverage is now {percent:.2}% of the whole catalogue ({active}/{resources}). \
         Measured at 4.10% on 2026-12-21, and the argument for putting file ingestion in a \
         shared crate — `read_tabular_resource`, the flagship path, RECON § 2.3 — rests on it \
         being small. At this level that argument needs re-making rather than re-measuring."
    );
}

// -------------------------------------------- the accent trap, made mechanical

/// How many respellings of one query this will probe before it stops.
///
/// A cap, not a sample: [`respellings`] enumerates in a fixed order, so the
/// dropped variants are the tail of a deterministic list rather than a random
/// subset — and [`the_recorded_queries_are_not_beaten_by_their_own_accents`]
/// prints how many it dropped. A cap that truncates silently is the defect this
/// file exists about.
const MAX_RESPELLINGS: usize = 40;

/// Every single-accent respelling of a query's search terms.
///
/// The accent table itself is `tn_mcp_common::accent_variants`, beside `fold`.
/// It started here and `one_implementation.rs` failed the build for it —
/// *"these files carry their own accent map"* — which was the right call for a
/// reason its heuristic could not state: unfolding is one fact about French and
/// belongs wherever folding is.
///
/// What stays here is the CKAN half. Field prefixes (`text:`) and boolean
/// operators (`AND`, `OR`) are left alone: respelling those produces a query
/// that fails to parse rather than a query that finds more.
fn respellings(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let words: Vec<&str> = query.split_whitespace().collect();

    for (index, word) in words.iter().enumerate() {
        if matches!(*word, "AND" | "OR" | "NOT") {
            continue;
        }
        // `text:mutuelle` → prefix `text:`, term `mutuelle`.
        let (prefix, term) = word.split_once(':').map_or(("", *word), |(field, rest)| {
            (word.get(..field.len() + 1).unwrap_or_default(), rest)
        });

        for respelt in tn_mcp_common::accent_variants(term) {
            let rebuilt: Vec<String> = words
                .iter()
                .enumerate()
                .map(|(at, w)| {
                    if at == index {
                        format!("{prefix}{respelt}")
                    } else {
                        (*w).to_owned()
                    }
                })
                .collect();
            out.push(rebuilt.join(" "));
        }
    }
    out
}

/// **No recorded query is beaten by a respelling of its own terms.**
///
/// # The defect this is for
///
/// #62's second item — *"fold accents in measurement, not just at runtime"* —
/// was the last of its four left open, and the note on it said no guard existed
/// that could fail on the thing it names. That was wrong, and worth saying
/// plainly: the reasoning was that `fold` only *removes* accents, so folding a
/// query cannot discover the accented spelling the query missed. True, and
/// beside the point. **The portal can be asked instead.**
///
/// `listagriculturalcooperatives` was refused on *"the portal holds one
/// cooperative dataset"*. `q=cooperative` returns 1. `q=coopérative` returns 3.
/// `q=text:mutuelle` returns 14, and the tool exists. The defect is not that the
/// query had no accents — it is that **a differently-spelt query would have
/// returned more, and nobody ran it.**
///
/// So that is what this runs. For every query above, every single-accent
/// respelling of every search term, asserting the recorded query is no narrower
/// than any of them. Under `q=cooperative` this fails, naming `coopérative` and
/// the 1-versus-3. Under [`COOPERATIVES`] it passes, because `mutuelle` has no
/// accented respelling the portal indexes.
///
/// # Why it does not simply demand accent-free queries
///
/// [`PETROLEUM`] is `text:petrole OR text:pétrole OR text:hydrocarbure` — a
/// query that deliberately carries both spellings. Folding it would *narrow*
/// it. Any rule of the form "queries must be unaccented" would condemn the one
/// query in this file that got accents right. The property that actually
/// matters is breadth, and breadth is measurable.
#[tokio::test]
#[ignore = "runs ~80 extra searches across two portals; run deliberately"]
async fn the_recorded_queries_are_not_beaten_by_their_own_accents() {
    // **Each query against the portal it was measured on.** The first draft of
    // this test ran all four against `catalog.data.gov.tn` and passed — while
    // `COOPERATIVES` belongs to agridata, where `text:mutuelle` returns 14
    // against the national catalogue's 15. It measured a different portal from
    // the one the decision rests on, which is the error this whole file exists
    // to stop, committed inside the check written to stop it. Caught only
    // because two checks in this file printed different counts for one query.
    let queries = [
        ("COOPERATIVES", COOPERATIVES, "catalog.agridata.tn"),
        ("CONTRACTS", CONTRACTS, "catalog.data.gov.tn"),
        ("PETROLEUM", PETROLEUM, "catalog.data.gov.tn"),
        ("ADDRESSES", ADDRESSES, "catalog.data.gov.tn"),
    ];
    // Asked before any portal, so that an outage cannot hide it: queries without a respelling
    // would leave nothing to compare.
    assert!(
        queries
            .iter()
            .any(|(_, query, _)| !respellings(query).is_empty()),
        "no recorded query has an accent-bearing letter left, so this compares nothing"
    );

    let mut clients: BTreeMap<&str, CkanClient> = BTreeMap::new();
    for host in ["catalog.agridata.tn", "catalog.data.gov.tn"] {
        if let Some(client) = portal(host).await {
            clients.insert(host, client);
        }
    }

    let mut beaten: Vec<String> = Vec::new();
    let mut probed = 0_usize;
    let mut dropped = 0_usize;

    for (name, query, host) in queries {
        let Some(client) = clients.get(host) else {
            println!("{name}: {host} is not answering; skipping this query");
            continue;
        };
        let Some(recorded) = count(client, query).await else {
            println!("{name}: the portal did not answer; skipping this query");
            continue;
        };

        let variants = respellings(query);
        let skipped = variants.len().saturating_sub(MAX_RESPELLINGS);
        let probing: Vec<&String> = variants.iter().take(MAX_RESPELLINGS).collect();
        dropped += skipped;
        println!(
            "{name} on {host}: `{query}` → {recorded} datasets; probing {} respellings{}",
            probing.len(),
            if skipped > 0 {
                format!(", {skipped} past the cap not probed")
            } else {
                String::new()
            }
        );

        for variant in &probing {
            let Some(found) = count(client, variant.as_str()).await else {
                continue;
            };
            probed += 1;
            if found > recorded {
                println!("  BEATEN  `{variant}` → {found} > {recorded}");
                beaten.push(format!(
                    "  {name} on {host}: `{query}` returns {recorded}, but `{variant}` \
                     returns {found}"
                ));
            }
        }
    }

    println!("\n  {probed} respellings probed, {dropped} past the cap");

    assert!(
        beaten.is_empty(),
        "\nA recorded query is narrower than a respelling of its own terms:\n\n{}\n\n\
         This is the accent trap that closed `listagriculturalcooperatives` wrongly. \
         Recorded 2026-08-17: `q=cooperative` returned 1 and `q=coopérative` returned 3, so \
         a refusal written from the first number described a spelling rather than a subject. \
         (Both have since drifted — the catalogue is live — which is why the check runs the \
         queries instead of quoting them.) Widen the query to cover the spellings the portal \
         indexes — `{PETROLEUM}` is the shape — and re-record the figure it produces, in the \
         document the decision lives in.\n",
        beaten.join("\n")
    );

    // Silence of both portals is an outage, which the weekly run counts from the lines above.
    if probed == 0 {
        println!("no portal answered a respelling, so nothing was compared; skipping");
    }
}
