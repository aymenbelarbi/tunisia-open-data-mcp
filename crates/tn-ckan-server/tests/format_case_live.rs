//! `res_format` is case-sensitive, and the portal chooses the case.
//!
//! `search_tunisian_open_data(format: …)` used to uppercase whatever it was given, on the
//! reasonable-looking theory that formats are written in capitals. Solr's `res_format` is
//! a string field matched byte for byte, and its contents are whatever the person who
//! uploaded the resource typed.
//!
//! Measured on `catalog.agridata.tn`, 2026-08-20:
//!
//! | Query | Datasets |
//! |---|---|
//! | `res_format:"word"` — as the portal stores it | **7** |
//! | `res_format:"WORD"` — as the tool sent it | **0** |
//! | `res_format:"xlsx"` | **0** |
//! | `res_format:"XLSX"` | 776 |
//!
//! Four of the portal's six formats happened to be uppercase, so the defect looked like
//! working code and returned an empty result for the other two.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test format_case_live -- --ignored
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_ckan_server::{PortalId, SearchArgs};

mod common;

/// A lowercase format the portal really holds must not come back empty.
///
/// Asserted against the portal's own facet list rather than the literal `word`: what has
/// to hold is that **every** format the portal declares is findable through the tool
/// whatever case the caller writes it in. If agridata stops publishing Word documents,
/// this test moves on to whatever else is spelled in lower case, and only fails when the
/// portal genuinely holds nothing but uppercase — in which case it says so and skips
/// rather than passing vacuously.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn; run deliberately"]
async fn a_format_the_portal_spells_in_lower_case_is_still_found() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let probe = tn_ckan_client::SearchQuery::default()
        .rows(0)
        .faceting("res_format", 1_000);
    let facets = client
        .package_search(&probe)
        .await
        .expect("the portal reports its formats");
    let formats = facets.facet_values("res_format");
    assert!(!formats.is_empty(), "the portal reported no formats at all");
    println!("portal formats: {formats:?}");

    let Some(lower) = formats
        .iter()
        .find(|f| f.chars().any(char::is_lowercase) && f.chars().all(char::is_alphanumeric))
    else {
        panic!(
            "every format on this portal is upper case, so this test cannot show the \
             defect it exists for. Formats: {formats:?}"
        );
    };

    for spelling in [lower.to_ascii_lowercase(), lower.to_ascii_uppercase()] {
        let results = tn_ckan_server::search_datasets(
            &client,
            &tn_ckan_server::PortalProfile::of(PortalId::Agridata),
            &SearchArgs {
                format: Some(spelling.clone()),
                ..SearchArgs::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("`format: {spelling}` was refused: {e}"));

        assert!(
            results.data.total_matched > 0,
            "`format: {spelling}` matched nothing, but the portal declares `{lower}`. \
             `res_format` is matched exactly, so the tool must resolve the caller's \
             spelling against the portal's."
        );
    }
}

/// A format the portal does not hold must say what it does hold.
///
/// An empty result for a format the portal never uses is indistinguishable from an empty
/// result for one it uses and this call spelled wrongly. The caller cannot tell which
/// without the list, and the list is one request away.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn; run deliberately"]
async fn an_unheld_format_names_the_ones_the_portal_has() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let refused = tn_ckan_server::search_datasets(
        &client,
        &tn_ckan_server::PortalProfile::of(PortalId::Agridata),
        &SearchArgs {
            format: Some("parquet".to_owned()),
            ..SearchArgs::default()
        },
    )
    .await
    .expect_err("a format the portal does not hold must not be a silent empty result");

    // The advice, not the message: the message says what went wrong and the suggestion
    // says what to do instead, and only the second is worth a round trip to compute.
    let advice = refused
        .suggestion()
        .expect("a refusal that cost a facet request must spend it on advice");
    assert!(
        advice.contains("XLSX") && advice.contains("GeoJSON"),
        "the suggestion did not name the formats the portal has, spelled as it spells \
         them: {advice}"
    );
}
