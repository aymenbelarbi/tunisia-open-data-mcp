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
use tn_html_crawl::{DatasetArgs, DivisionArgs, InterieurMcpServer, SearchArgs};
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

    assert_eq!(data.delegations_listed_total, 264);
    assert_eq!(data.delegations_counted_total, 274);
    assert_eq!(data.imadas_total, 2084);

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
