//! The interior-ministry server against the real portal.
//!
//! Gated behind `live-tests` and excluded from the default run: this crawls 21
//! listing pages of a ministry CMS, and the fixtures in `src/interieur.rs`
//! already cover the parsing. What fixtures cannot cover is whether the portal
//! still serves the shape they were recorded from.
//!
//! ```sh
//! cargo test -p tn-html-crawl --features live-tests --test interieur_live -- --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{
    DatasetArgs, DivisionArgs, EXPECTED_DATASETS, FRENCH_PLACEHOLDER, InterieurClient,
    InterieurMcpServer, LISTING_PAGES, Locale, PORTAL_TYPOS, SearchArgs, parse_detail,
    parse_detail_in, parse_listing,
};
use tn_mcp_common::ToolErrorKind;

/// The whole catalogue, crawled and searched.
#[tokio::test]
#[ignore = "crawls opendata.interieur.gov.tn; run deliberately"]
async fn the_catalogue_crawls_and_matches_the_recorded_total() {
    let server = InterieurMcpServer::new().expect("server builds");
    let result = server
        .search_interior_datasets(Parameters(SearchArgs::default()))
        .await
        .expect("the catalogue should crawl");
    let data = &result.0.data;

    // 210 was recorded on 2026-08-01 in issue #33 and again on 2026-08-15. A
    // change is drift worth investigating rather than a reason to relax this.
    assert_eq!(
        data.total_in_catalogue, 210,
        "the catalogue size moved; re-read the listing and update EXPECTED_DATASETS"
    );
    // Every dataset appears exactly once: the listing carries 142 extra
    // `/infographie:1` links that are the same pages, and counting them would
    // show 352.
    let slugs: std::collections::BTreeSet<&String> =
        data.datasets.iter().map(|d| &d.slug).collect();
    assert_eq!(slugs.len(), data.datasets.len(), "slugs must not repeat");

    assert!(
        !data.available_types.is_empty() && !data.available_producers.is_empty(),
        "the filter vocabularies come from the crawl and should not be empty"
    );
    assert!(
        result.0.source.url.is_some(),
        "every result names where it came from"
    );
}

/// An Arabic word finds datasets by their Arabic titles (TOOL-18). The portal publishes
/// the same catalogue in Arabic under the same slugs; on 2026-12-11 its access-to-
/// information reports were titled `تقرير … حول النفاذ إلى المعلومة`.
#[tokio::test]
#[ignore = "crawls both locales of opendata.interieur.gov.tn; run deliberately"]
async fn an_arabic_word_finds_datasets_by_their_arabic_titles() {
    let server = InterieurMcpServer::new().expect("server builds");
    let found = server
        .search_interior_datasets(Parameters(SearchArgs {
            query: Some("النفاذ".to_owned()),
            limit: Some(50),
            ..SearchArgs::default()
        }))
        .await
        .expect("an Arabic query is answered");
    let data = &found.0.data;
    println!("النفاذ: {} of {}", data.matched, data.total_in_catalogue);
    assert!(data.matched >= 1, "no Arabic title contains النفاذ");
    for dataset in &data.datasets {
        let title_ar = dataset.title_ar.as_deref().expect("an Arabic title");
        assert!(title_ar.contains("النفاذ"), "{title_ar}");
    }
}

/// A filter narrows, and the vocabulary it offers actually works.
#[tokio::test]
#[ignore = "crawls opendata.interieur.gov.tn; run deliberately"]
async fn a_filter_from_the_offered_vocabulary_returns_fewer_and_only_those() {
    let server = InterieurMcpServer::new().expect("server builds");
    let all = server
        .search_interior_datasets(Parameters(SearchArgs::default()))
        .await
        .expect("crawls");
    let wanted = all
        .0
        .data
        .available_types
        .first()
        .expect("the catalogue states at least one type")
        .clone();

    let filtered = server
        .search_interior_datasets(Parameters(SearchArgs {
            dataset_type: Some(wanted.clone()),
            limit: Some(200),
            ..SearchArgs::default()
        }))
        .await
        .expect("crawls");

    assert!(
        filtered.0.data.matched > 0,
        "`{wanted}` should match something"
    );
    assert!(
        filtered.0.data.matched < all.0.data.total_in_catalogue,
        "a filter that matches everything is not a filter"
    );
    for dataset in &filtered.0.data.datasets {
        assert_eq!(dataset.dataset_type.as_ref(), Some(&wanted));
    }
}

/// One dataset, read end to end.
#[tokio::test]
#[ignore = "crawls opendata.interieur.gov.tn; run deliberately"]
async fn a_dataset_reads_with_its_own_column_names() {
    let server = InterieurMcpServer::new().expect("server builds");
    let search = server
        .search_interior_datasets(Parameters(SearchArgs {
            limit: Some(60),
            ..SearchArgs::default()
        }))
        .await
        .expect("crawls");

    // NOT the first six. The listing is newest-first and the newest datasets
    // are all the ministry's own access-to-information reports — type
    // "Documents", which publish a PDF and no table at all. The first draft of
    // this test read those six and concluded the parser was broken.
    //
    // So this skips the Documents and reads what is left, which is where the
    // statistical tables live.
    let candidates: Vec<_> = search
        .0
        .data
        .datasets
        .iter()
        .filter(|d| d.dataset_type.as_deref() != Some("Documents"))
        .take(6)
        .collect();
    assert!(
        !candidates.is_empty(),
        "the first 25 datasets are all Documents; widen the search"
    );

    let mut read_a_table = false;
    for dataset in candidates {
        let detail = server
            .get_interior_dataset(Parameters(DatasetArgs {
                slug: dataset.slug.clone(),
                ..Default::default()
            }))
            .await
            .expect("a slug from the listing must resolve");
        let detail = &detail.0.data;
        assert_eq!(detail.slug, dataset.slug);
        assert!(!detail.title.is_empty());

        if let Some(table) = detail.tables.first() {
            assert!(!table.columns.is_empty(), "a table needs column names");
            read_a_table = true;
            break;
        }
    }
    assert!(
        read_a_table,
        "no non-Documents dataset published a table; that is a shape change"
    );
}

/// The soft-404, against the live portal.
#[tokio::test]
#[ignore = "crawls opendata.interieur.gov.tn; run deliberately"]
async fn a_slug_the_portal_does_not_know_is_refused_rather_than_returned_empty() {
    // The portal answers HTTP 200 with its home page here. Without the route
    // check this returns a dataset made of the home page's markup.
    let server = InterieurMcpServer::new().expect("server builds");
    let outcome = server
        .get_interior_dataset(Parameters(DatasetArgs {
            slug: "this-dataset-does-not-exist-abcxyz-99".to_owned(),
            ..Default::default()
        }))
        .await;

    let Err(failure) = outcome else {
        panic!("the portal's home page must not be returned as a dataset");
    };
    assert_eq!(failure.kind(), ToolErrorKind::NotFound);
}

// -------------------------------------------------- the administrative hierarchy

/// The hierarchy, joined live, with the disagreement still there.
///
/// The offline tests in `src/divisions.rs` prove the join against four recorded
/// pages. This proves the four pages are still the ones the portal serves — and
/// in particular that the **disagreement has not been quietly fixed**, because
/// if it were, the tool's whole two-figure shape would be over-engineering that
/// should be reconsidered rather than kept.
#[tokio::test]
#[ignore = "reads four pages on opendata.interieur.gov.tn; run deliberately"]
async fn the_administrative_hierarchy_joins_and_still_contradicts_itself() {
    let server = InterieurMcpServer::new().expect("server builds");
    let result = server
        .get_administrative_divisions(Parameters(DivisionArgs {
            governorate: None,
            include_delegation_names: None,
        }))
        .await
        .expect("the four division datasets should read");
    let data = &result.0.data;

    assert_eq!(
        data.total_governorates, 24,
        "the republic has 24 governorates"
    );
    assert_eq!(data.governorates.len(), 24);

    // Every governorate joined across all four sources. A name that fails to
    // join comes back with holes rather than an error, so this is what catches
    // it.
    for row in &data.governorates {
        assert!(row.delegations_counted.is_some(), "{}: no count", row.name);
        assert!(row.delegations_listed.is_some(), "{}: no listing", row.name);
        assert!(row.imadas.is_some(), "{}: no imada count", row.name);
        assert!(row.latitude.is_some(), "{}: no capital", row.name);
        assert!(
            !row.delegation_names.is_empty(),
            "{}: no delegation names",
            row.name
        );
    }

    // All four answered, so every total is present. `Some` rather than a bare
    // number is the whole of #64's O-1: the tool now serves three sources of
    // four, and a total that is `None` says *"that dataset did not answer"*
    // where a zero would have said "it publishes nothing".
    assert_eq!(
        data.sources_unavailable,
        Vec::<String>::new(),
        "all four division datasets should be answering"
    );
    assert_eq!(data.sources.len(), 4, "{:?}", data.sources);
    assert_eq!(data.delegations_listed_total, Some(264));
    assert_eq!(data.delegations_counted_total, Some(274));
    assert_eq!(data.imadas_total, Some(2084));

    assert!(
        !data.disagreements.is_empty(),
        "the two delegation datasets agree now. That is good news for the portal and a \
         reason to re-read this tool: it returns two figures because they did not, and if \
         they do, the shape is carrying weight it no longer needs."
    );
    for disagreement in &data.disagreements {
        assert_eq!(
            disagreement.figures.len(),
            2,
            "{}: a disagreement names every source that states a figure",
            disagreement.subject
        );
    }

    // The caveat is the part a model reads. A caller who quotes one delegation
    // total without saying which dataset it came from is the failure this tool
    // exists to prevent, so the envelope has to say so.
    let caveats = format!("{:?}", result.0.caveats);
    assert!(
        caveats.contains("264") && caveats.contains("274"),
        "both figures belong in the caveat, not only in the payload: {caveats}"
    );
}

/// A workaround must not outlive the defect it works around.
///
/// `divisions::PORTAL_TYPOS` names `Tatouine`, which the shared gazetteer carries as an alias — the coordinates dataset's
/// spelling of Tataouine, one letter short — onto the key the other three
/// datasets produce. Folding cannot reach it and no fuzzy match should, so it
/// is written down; and a written-down workaround needs something that notices
/// when it stops being needed.
///
/// **The check that claimed to be that lived offline and read a recorded
/// fixture.** That file contains `Tatouine` and always will, so nothing the
/// ministry does could ever have failed it. The offline test now says what it
/// actually checks; this one asks the portal.
///
/// If this fails, the ministry has fixed the spelling: delete the
/// `PORTAL_TYPOS` entry rather than relaxing the test.
#[tokio::test]
#[ignore = "reads four pages on opendata.interieur.gov.tn; run deliberately"]
async fn every_worked_around_misspelling_is_still_one_the_portal_publishes() {
    let server = InterieurMcpServer::new().expect("server builds");
    let result = server
        .get_administrative_divisions(Parameters(DivisionArgs {
            governorate: None,
            include_delegation_names: Some(false),
        }))
        .await
        .expect("the four division datasets should read");

    // Since #64 O-1 this tool answers from three sources of four, so an absent
    // spelling has two possible causes and this test must tell them apart: the
    // ministry fixed the typo, or the dataset carrying it did not answer. The
    // known misspelling lives in the coordinates dataset — if that source is
    // missing, failing here would prescribe deleting a workaround that is
    // still needed, on evidence about availability rather than spelling.
    if !result.0.data.sources_unavailable.is_empty() {
        println!(
            "not all four division datasets answered ({:?}); a missing spelling would say \
             nothing about the portal's spelling, so skipping rather than concluding",
            result.0.data.sources_unavailable
        );
        return;
    }

    // Every spelling the join saw, folded the way the workaround is written:
    // `also_spelled` is exactly the set of names that differ from the one the
    // spine chose, which is where a misspelling in another source lands.
    let spellings: Vec<String> = result
        .0
        .data
        .governorates
        .iter()
        .flat_map(|g| {
            std::iter::once(g.name.clone())
                .chain(g.also_spelled.iter().cloned())
                .chain(g.capital.clone())
        })
        .map(|s| tn_mcp_common::fold(&s).replace(' ', ""))
        .collect();

    // The no-op check (`misspelling != meant`, and that `key_of` routes through
    // the entry) is compile-time knowledge and lives in the offline test in
    // `divisions.rs`, not behind a network fetch.
    for misspelling in PORTAL_TYPOS {
        assert!(
            spellings.iter().any(|name| name.contains(misspelling)),
            "no interior dataset publishes `{misspelling}` any more. Delete that \
             `PORTAL_TYPOS` entry and the gazetteer alias — the portal has fixed the spelling and the workaround is \
             now mapping a string nothing emits. Spellings seen: {spellings:?}"
        );
    }
}

/// One governorate, found under a spelling no dataset uses verbatim.
#[tokio::test]
#[ignore = "reads four pages on opendata.interieur.gov.tn; run deliberately"]
async fn a_governorate_is_found_without_its_accents_or_its_article() {
    let server = InterieurMcpServer::new().expect("server builds");
    // `El Kef` and `Le Kef` are how two of the portal's own datasets spell it,
    // and both found nothing before the matcher stripped the article from the
    // *query* as well as from the name.
    for typed in ["kef", "El Kef", "Le Kef", "kebili", "Kébili", "beja"] {
        let result = server
            .get_administrative_divisions(Parameters(DivisionArgs {
                governorate: Some(typed.to_owned()),
                include_delegation_names: Some(false),
            }))
            .await
            .unwrap_or_else(|e| panic!("`{typed}` should find a governorate: {e}"));
        let [only] = result.0.data.governorates.as_slice() else {
            panic!(
                "`{typed}` should name exactly one governorate, got {}",
                result.0.data.governorates.len()
            );
        };
        assert!(
            only.delegation_names.is_empty(),
            "`include_delegation_names: false` must be honoured"
        );
    }
}

/// A governorate that does not exist is an error naming the 24 that do.
#[tokio::test]
#[ignore = "reads four pages on opendata.interieur.gov.tn; run deliberately"]
async fn an_unknown_governorate_is_refused_rather_than_answered_with_nothing() {
    let server = InterieurMcpServer::new().expect("server builds");
    let outcome = server
        .get_administrative_divisions(Parameters(DivisionArgs {
            governorate: Some("Lombardy".to_owned()),
            include_delegation_names: None,
        }))
        .await;

    let Err(failure) = outcome else {
        panic!("an empty governorate list would read as a governorate with no data");
    };
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
}

// ------------------------------------------------------- the Arabic fallback

/// A dataset whose French page is a placeholder comes back with its data.
///
/// Before #63 this returned no table, no file, and the sentence *"the portal
/// holds only its metadata"* — for a dataset carrying 274 delegation rows one
/// locale away. The measurement behind it: 25 of the 210 French pages say the
/// French version is not written yet, 20 of those still offer a file, and five
/// offer neither while their Arabic page carries a real table.
#[tokio::test]
#[ignore = "reads both locales of one dataset on opendata.interieur.gov.tn"]
async fn a_dataset_with_no_french_version_is_read_in_arabic_rather_than_reported_empty() {
    let server = InterieurMcpServer::new().expect("server builds");
    let result = server
        .get_interior_dataset(Parameters(DatasetArgs {
            slug: "secteurs-territoriaux-par-gouvernorat-et-delegation".to_owned(),
            ..Default::default()
        }))
        .await
        .expect("the dataset should read");
    let data = &result.0.data;

    let table = data.tables.first().unwrap_or_else(|| {
        panic!(
            "no table. This dataset's French page is a placeholder and its Arabic page carries \
             274 delegation rows; an empty result here means the fallback stopped working and \
             the server is back to reporting published data as absent."
        )
    });
    println!("  {} rows, columns {:?}", table.rows.len(), table.columns);
    assert!(
        table.rows.len() > 200,
        "the imada table has one row per delegation — 274 on 2026-08-17, got {}",
        table.rows.len()
    );

    // The result must say the columns are Arabic. Handing a model `الولاية`
    // with no explanation, from a server whose every other answer is French, is
    // the failure this caveat exists for.
    let caveats: Vec<String> = result
        .0
        .caveats
        .iter()
        .map(tn_mcp_common::Caveat::describe)
        .collect();
    assert!(
        caveats.iter().any(|c| c.contains("Arabic")),
        "the locale switch must be stated: {caveats:?}"
    );
    assert!(
        data.source_page.contains("/ar/catalog/"),
        "provenance must name the page actually read, not the one asked for: {}",
        data.source_page
    );
}

/// The fallback fires only where it is needed.
///
/// An ordinary French dataset must not pay a second request or come back with a
/// locale caveat. Five of 210 pages are affected; the other 205 must be
/// untouched by this change.
#[tokio::test]
#[ignore = "reads one ordinary dataset on opendata.interieur.gov.tn"]
async fn an_ordinary_dataset_is_still_read_in_french_and_says_nothing_about_locale() {
    let server = InterieurMcpServer::new().expect("server builds");
    let result = server
        .get_interior_dataset(Parameters(DatasetArgs {
            slug: "nombre-de-delegations-par-gouvernorat".to_owned(),
            ..Default::default()
        }))
        .await
        .expect("the dataset should read");

    assert!(
        result.0.data.source_page.contains("/fr/catalog/"),
        "an ordinary dataset is read in French: {}",
        result.0.data.source_page
    );
    let caveats: Vec<String> = result
        .0
        .caveats
        .iter()
        .map(tn_mcp_common::Caveat::describe)
        .collect();
    assert!(
        !caveats.iter().any(|c| c.contains("Arabic")),
        "no locale caveat belongs on a dataset that has a French version: {caveats:?}"
    );
}

// ------------------------------------------------- the census behind the prose

/// Pages carrying *"La version française n'est pas encore disponible"*.
const CARRYING_THE_SENTENCE: usize = 25;

/// The five whose French page carries the sentence **and** nothing else, with
/// the number of **data rows** their Arabic page publishes.
///
/// # Rows, not `<tr>`s
///
/// The first version of this measurement reported **19, 15, 15, 15 and 287**
/// rows, and every one of those five numbers was wrong. They were counts of
/// `<tr>` elements over the whole page. Each of these pages opens with a
/// 12-row metadata strip; every table spends a row on its column names; and
/// three of the five carry a stray one-row table besides. Counting markup
/// rather than data overstated the four small tables by more than tenfold
/// — 6, 1, 1 and 1 became 19, 15, 15, 15 — and it put **287** on the imada
/// table in four files while a fifth said 274.
///
/// The 274 is not a detail. It is one row per delegation, and it is the third
/// source that says 274 rather than 264 — the disagreement
/// `get_administrative_divisions` reports and refuses to resolve. A tie-breaker
/// quoted as 287 is not a tie-breaker.
///
/// Three of the five hold a **single** row: one wide month-total line, 12, 7
/// and 8 columns across. That is still data the server used to report as
/// absent, and it is worth stating plainly rather than leaving a reader to
/// infer four substantial tables from "15, 15, 15".
const ARABIC_ONLY: [(&str, usize); 5] = [
    (
        "activite-des-unites-de-la-garde-nationale-en-matiere-de-securite-publique-et-la-lutte-\
         contre-la-contrebande-et-le-passage-illicite-des-frontieres-durant-le-mois-d-octobre-2013",
        6,
    ),
    (
        "interventions-des-unites-de-la-protection-civile-pendant-le-mois-de-septembre-2013",
        1,
    ),
    (
        "formation-aux-unites-de-la-protection-civile-pendant-le-mois-de-septembre-2013",
        1,
    ),
    (
        "activites-preventives-des-unites-de-la-protection-civile-pendant-le-mois-de-septembre-2013",
        1,
    ),
    ("secteurs-territoriaux-par-gouvernorat-et-delegation", 274),
];

/// What the 210 French detail pages publish: table, file, or neither.
///
/// `REVERIFY-2026-08-17.md` § 3.1 states this census and
/// `get_interior_dataset` quotes the last figure at a caller.
const PUBLISH_A_TABLE: usize = 176;
const PUBLISH_A_FILE_AND_NO_TABLE: usize = 21;
const PUBLISH_NEITHER: usize = 13;

/// Every figure in the placeholder story, re-derived from the portal.
///
/// Four files tell a caller *"25 of the 210 French pages say the translation is
/// not written, 20 of those still offer a file, five offer neither while their
/// Arabic page carries a real table"*, and a fifth states the census those sit
/// inside. Until now nothing could notice when any of those numbers stopped
/// being true — they were measured once and copied. This is #62's rule applied
/// to #63's own table: a figure that is quoted rather than re-run is an
/// assertion, not evidence.
///
/// It costs 210 detail fetches plus 21 listing pages plus five Arabic pages,
/// about 90 seconds **measured** — the 5 rps budget alone accounts for ~47 of
/// them and round-trip latency for the rest. That is why it is `#[ignore]`d
/// along with everything else here, and why it reads the pages directly rather
/// than through the server, whose cache would hide a change for an hour.
#[tokio::test]
#[ignore = "reads every one of the 210 interior detail pages; run deliberately"]
async fn the_documented_interior_census_and_its_arabic_row_counts_still_hold() {
    let client = InterieurClient::new().expect("client builds");
    let base = InterieurClient::base().expect("the host is a URL");

    let mut slugs: Vec<String> = Vec::new();
    for page in 1..=LISTING_PAGES {
        let html = client.listing_page(page).await.expect("a listing page");
        for row in parse_listing(&html).expect("the listing parses") {
            if !slugs.contains(&row.slug) {
                slugs.push(row.slug);
            }
        }
    }
    assert_eq!(
        slugs.len(),
        EXPECTED_DATASETS,
        "the catalogue moved; every proportion below is against 210"
    );

    let mut carrying = 0_usize;
    let mut empty_in_french: Vec<String> = Vec::new();
    let (mut with_table, mut file_only, mut neither) = (0_usize, 0_usize, 0_usize);
    for slug in &slugs {
        let html = client.dataset_page(slug).await.expect("a detail page");
        let detail = parse_detail(&html, slug, &base).expect("the detail page parses");

        if detail.tables.is_empty() {
            if detail.files.is_empty() {
                neither += 1;
            } else {
                file_only += 1;
            }
        } else {
            with_table += 1;
        }

        if !html.contains(FRENCH_PLACEHOLDER) {
            continue;
        }
        carrying += 1;
        if detail.tables.is_empty() && detail.files.is_empty() {
            empty_in_french.push(slug.clone());
        }
    }

    println!("  {with_table} publish a table, {file_only} a file and no table, {neither} neither");
    println!(
        "  {carrying} of {} carry the placeholder sentence",
        slugs.len()
    );
    println!(
        "  {} of those offer a file anyway, {} offer neither",
        carrying - empty_in_french.len(),
        empty_in_french.len()
    );

    assert_eq!(
        (with_table, file_only, neither),
        (
            PUBLISH_A_TABLE,
            PUBLISH_A_FILE_AND_NO_TABLE,
            PUBLISH_NEITHER
        ),
        "the census in REVERIFY-2026-08-17.md § 3.1 moved"
    );
    assert_eq!(
        carrying, CARRYING_THE_SENTENCE,
        "the number of untranslated pages moved; four files state it as 25"
    );
    // The caveat comment in `interieur_server.rs` says metadata-only is true of
    // eight pages: the 13 publishing nothing, less the 5 publishing in Arabic.
    // Printed, not asserted — given the two assertions above, `13 - 5 == 8` is
    // arithmetic, and an assertion that cannot fail independently of its
    // premises reads as a third check when it is a restatement of two.
    println!(
        "  so {} pages really are metadata-only — the figure the server's comment states",
        neither - empty_in_french.len()
    );

    // Set equality, not a subset: a sixth dataset going Arabic-only is served
    // automatically — the fallback is detected rather than listed — but it
    // makes the documented five wrong, which is a docs change nobody would
    // otherwise be prompted to make.
    let recorded: std::collections::BTreeSet<&str> =
        ARABIC_ONLY.iter().map(|(slug, _)| *slug).collect();
    let found: std::collections::BTreeSet<&str> =
        empty_in_french.iter().map(String::as_str).collect();
    assert_eq!(
        found, recorded,
        "the set of French-placeholder datasets with no French data moved"
    );

    for (slug, rows) in ARABIC_ONLY {
        let html = client
            .dataset_page_in(Locale::Arabic, slug)
            .await
            .expect("an Arabic detail page");
        let detail =
            parse_detail_in(&html, slug, &base, Locale::Arabic).expect("the Arabic page parses");
        let table = detail
            .tables
            .first()
            .unwrap_or_else(|| panic!("{slug} publishes no table in Arabic either"));
        println!(
            "  {rows:>3} rows expected, {:>3} found, {} columns — {slug}",
            table.rows.len(),
            table.header.len()
        );
        assert_eq!(
            table.rows.len(),
            rows,
            "{slug}: data rows, not `<tr>`s. This page holds {} `<tr>` elements in total \
             across its metadata strip, its header and its tables; if the number you were \
             expecting is one of those, you are counting the markup",
            html.matches("<tr").count()
        );
    }
}
