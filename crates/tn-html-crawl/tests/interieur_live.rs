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
use tn_html_crawl::{DatasetArgs, InterieurMcpServer, SearchArgs};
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
