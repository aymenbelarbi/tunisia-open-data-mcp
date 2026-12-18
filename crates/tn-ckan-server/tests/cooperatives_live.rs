//! `find_agricultural_cooperatives` against the live agriculture portal.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test cooperatives_live -- --ignored --nocapture
//! ```
//!
//! # The test that is the whole point of this tool
//!
//! [`the_obvious_query_still_finds_a_fraction_of_the_subject`]. The tool exists
//! because `q=cooperative` returns **one** dataset where the subject has
//! sixteen — they are titled *mutuelle* — and that one number, taken once and
//! never re-run, closed the same decision twice. If the portal ever re-titles
//! them, the tool is redundant and that test says so.
//!
//! Everything else here checks the ordinary properties: the tables come back
//! with their real columns, the coverage caveat is present, and the subject is
//! not silently empty.
//!
//! # If this skips, it is the network, not the portal
//!
//! Behind a TLS-intercepting proxy whose CA carries name constraints, rustls
//! refuses `catalog.agridata.tn` and every test here skips with a message. **A
//! skip is not evidence the tool works.**

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_ckan_client::SearchQuery;
use tn_ckan_server::{COOPERATIVES, DataArgs, PortalId, find_agricultural_tables};

mod common;

/// Datasets matching a raw query, or `None` if the portal did not answer.
async fn count(client: &tn_ckan_client::CkanClient, q: &str) -> Option<u64> {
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

/// The tool returns tables, with the columns the portal actually publishes.
#[tokio::test]
#[ignore = "reads the cooperative subject on catalog.agridata.tn"]
async fn the_cooperative_subject_comes_back_as_tables_with_their_real_columns() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };
    let envelope = find_agricultural_tables(
        &client,
        &tn_ckan_server::fan_out_cache(),
        COOPERATIVES,
        &DataArgs::default(),
    )
    .await
    .expect("the cooperative subject should read");
    let data = &envelope.data;

    println!(
        "  {} datasets matched, {} tables returned",
        data.datasets_matched, data.returned
    );
    for table in &data.tables {
        println!(
            "    {:>4} rows  {:<30} {:?}",
            table.rows,
            table.title.chars().take(30).collect::<String>(),
            table.measure_columns
        );
    }

    assert!(
        !data.tables.is_empty(),
        "the subject was measured at 16 datasets and 14 queryable resources on 2026-08-17. \
         An empty result is either a markup change at the portal or a query that stopped \
         meaning what it means — and this tool exists because that exact failure went \
         unnoticed once."
    );
    // No per-table `rows > 0` / `!measure_columns.is_empty()` assertions: both
    // restate `agri::is_queryable`, which already gates every push into
    // `tables`, so neither can fail. What is worth asserting is that the subject
    // reaches this tool at all — above — and that every table names the resource
    // a caller passes on to `query_tabular_dataset`.
    for table in &data.tables {
        assert!(
            !table.resource_id.is_empty(),
            "{}: a table with no resource_id cannot be read by the tool this one \
             hands off to",
            table.title
        );
    }
}

/// The reason this tool exists, re-measured.
///
/// `cooperative` is the word a caller types. `mutuelle` is the word the portal
/// uses. The gap between them is the whole justification, so it is asserted
/// rather than described — and asserted in the direction that matters: if the
/// obvious query ever became adequate, this tool would be redundant and someone
/// should be told, not left to keep maintaining it.
#[tokio::test]
#[ignore = "counts datasets on catalog.agridata.tn"]
async fn the_obvious_query_still_finds_a_fraction_of_the_subject() {
    let Some(client) = common::connect(PortalId::Agridata).await else {
        return;
    };

    let (Some(obvious), Some(actual)) = (
        count(&client, "cooperative").await,
        count(&client, COOPERATIVES.terms).await,
    ) else {
        return;
    };
    println!("  q=cooperative -> {obvious}    the tool's union -> {actual}");

    assert!(
        actual >= 10,
        "the cooperative subject is down to {actual} datasets, measured at 16 on 2026-08-17. \
         Below that, the coverage argument for a nationally-named tool needs re-making."
    );
    assert!(
        obvious * 3 < actual,
        "`q=cooperative` now returns {obvious} of the subject's {actual} datasets. It \
         returned 1 of 16 on 2026-08-17, and that gap is this tool's entire justification: \
         a caller typing the obvious word got a fourteenth of the data. If the portal has \
         re-titled these, `search_tunisian_open_data` covers the subject and \
         `find_agricultural_cooperatives` should be reconsidered rather than kept."
    );
}

/// Coverage is regional, and the result has to say so.
#[tokio::test]
#[ignore = "reads the cooperative subject on catalog.agridata.tn"]
async fn the_result_says_the_coverage_is_regional_rather_than_national() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };
    let envelope = find_agricultural_tables(
        &client,
        &tn_ckan_server::fan_out_cache(),
        COOPERATIVES,
        &DataArgs::default(),
    )
    .await
    .expect("the cooperative subject should read");

    // Each dataset is published by its own governorate's CRDA, so the producing
    // organisations name the coverage — of the tables that came back.
    let regions: std::collections::BTreeSet<&str> = envelope
        .data
        .tables
        .iter()
        .filter_map(|t| t.organization.as_deref())
        .collect();
    println!(
        "  {} datasets matched, {} tables returned, {} producing organisations: {regions:?}",
        envelope.data.datasets_matched,
        envelope.data.returned,
        regions.len()
    );

    // **The organisations in the result are fewer than the subject's coverage,
    // and that gap is why the caveat has to exist.** 13 governorates publish a
    // cooperative dataset; only those whose resource is keyed by a period and
    // an area survive `is_queryable`, which was 6 on 2026-08-17. A caller
    // counting organisations here and calling it national coverage would be
    // wrong twice over — hence a stated caveat rather than an inferred one.
    let coverage = envelope
        .caveats
        .iter()
        .map(tn_mcp_common::Caveat::describe)
        .find(|text| text.contains("13 of Tunisia's 24 governorates"));
    assert!(
        coverage.is_some(),
        "the coverage caveat is missing. The tool's description promises the result says \
         coverage is regional; without this caveat it does not, and the description is the \
         kind of claim nothing checks.\n  caveats present: {:?}",
        envelope
            .caveats
            .iter()
            .map(tn_mcp_common::Caveat::describe)
            .collect::<Vec<_>>()
    );
    // No assertion on `regions.len()` against 13. The window caps `tables` at
    // ten, so the set this is built from can never exceed ten and any `<= 13`
    // check would be unfailable — the shape of test that looks like a guard and
    // is not. What the count is *for* is the gap it shows: six organisations
    // behind ten tables, against a subject spanning thirteen governorates, which
    // is why the coverage statement has to be a stated caveat rather than
    // something a caller could infer from the payload.
}
