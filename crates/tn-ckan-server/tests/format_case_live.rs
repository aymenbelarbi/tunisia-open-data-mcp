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

/// A subject larger than one page must be read whole, not reported whole.
///
/// `find_agricultural_tables` pulled 200 datasets in one request and reported
/// `datasets_matched` from Solr's true count — **403** for crop production. So the answer
/// stated 403 and the tool had looked at 200, and the caveat offered *"narrow with `query`
/// to reach them"* as the remedy. `query` is applied by `matches()` to the titles already
/// in hand and never reaches Solr, so the datasets past row 200 could not be reached by any
/// argument the tool accepts, while the result named their existence.
///
/// Asserted as a relationship rather than against 403: the portal's contents change, but
/// "a subject is read to its stated count, or the shortfall is named" holds whatever it
/// holds.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn; run deliberately"]
async fn a_subject_larger_than_one_page_is_read_past_the_first_page() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };

    let envelope = tn_ckan_server::find_agricultural_tables(
        &client,
        &tn_ckan_server::fan_out_cache(),
        tn_ckan_server::CROP_PRODUCTION,
        &tn_ckan_server::DataArgs::default(),
    )
    .await
    .expect("the crop-production subject answers");

    let matched = envelope.data.datasets_matched;
    println!(
        "{matched} datasets matched; {} resources inspected",
        envelope.data.inspected
    );
    assert!(
        matched > 200,
        "this subject no longer exceeds one page ({matched}), so the test cannot show the \
         defect it exists for"
    );

    // The answer must say how many of those it actually retrieved. That is the number the
    // old result did not carry: `datasets_matched` came from Solr and one page of 200 was
    // read, and no field distinguished them.
    let considered = envelope.data.datasets_considered as u64;
    println!("{considered} of {matched} datasets were retrieved");
    assert!(
        considered >= matched,
        "{considered} of {matched} datasets were read, and the shortfall is what `query` \
         cannot reach — it filters what was pulled. Caveats: {:?}",
        envelope.caveats
    );

    // And the remedy offered must not be the one that cannot work. `query` filters what
    // was pulled; it is only ever the remedy for resources inside that.
    for caveat in &envelope.caveats {
        if let tn_mcp_common::Caveat::PartialCoverage { detail } = caveat
            && detail.contains("never retrieved")
        {
            assert!(
                !detail.contains("narrow with `query`"),
                "the ceiling caveat offered `query`, which filters the datasets already \
                 read and cannot reach one the search never returned: {detail}"
            );
        }
    }
}

/// TOOL-04: a publisher filter returns that publisher's datasets, fewer than the whole
/// portal, and a tag filter narrows further.
///
/// `list_organizations` offered its slugs "for use as an `organization:` filter" for
/// months, and the filter did not exist: the whole portal came back as if filtered.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn; run deliberately"]
async fn a_publisher_filter_returns_that_publisher_only() {
    let Some(client) = common::client(PortalId::Agridata).await else {
        return;
    };
    let profile = tn_ckan_server::PortalProfile::of(PortalId::Agridata);
    let search = |args: SearchArgs| {
        let client = &client;
        let profile = &profile;
        async move {
            tn_ckan_server::search_datasets(client, profile, &args)
                .await
                .expect("the search answers")
                .data
        }
    };
    let all = search(SearchArgs::default()).await.total_matched;
    let organizations = client
        .organization_list()
        .await
        .expect("the portal lists its publishers");
    let organization = organizations
        .first()
        .expect("at least one publisher")
        .clone();
    let published = search(SearchArgs {
        organization: Some(organization.clone()),
        limit: Some(50),
        ..SearchArgs::default()
    })
    .await;
    println!(
        "{organization}: {} of {all} datasets",
        published.total_matched
    );
    assert!(
        published.total_matched < all,
        "`organization: {organization}` matched {} of {all}: the filter did nothing",
        published.total_matched
    );
    assert!(
        published
            .datasets
            .iter()
            .all(|d| d.organization.as_deref() == Some(organization.as_str())),
        "a dataset from another publisher came back under `organization: {organization}`"
    );
}

/// A governorate is found under any of its names, though the place filter is matched
/// byte for byte and each publisher spells it their own way (TOOL-17).
///
/// On 2026-12-11 the national catalog's one Kébili dataset was filed as `Kbelli`, so
/// `spatial_name: "Kébili"` matched nothing, and `sfax` matched nothing while `Sfax`
/// matched one. Now a governorate asked by its Arabic name finds at least what each name
/// the catalogue files it under finds alone, sent as a raw filter that bypasses the
/// table. Asking by French or Arabic sends the same filter, which a unit test holds, so
/// comparing the two here would compare a request with itself (review TEST-02).
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn; run deliberately"]
async fn a_governorate_is_found_under_every_name_it_goes_by() {
    let Some(client) = common::client(PortalId::DataGovTn).await else {
        return;
    };
    let profile = tn_ckan_server::PortalProfile::of(PortalId::DataGovTn);
    let count = |place: &str| {
        let client = &client;
        let profile = &profile;
        let args = SearchArgs {
            spatial_name: Some(place.to_owned()),
            ..SearchArgs::default()
        };
        async move {
            tn_ckan_server::search_datasets(client, profile, &args)
                .await
                .expect("the search answers")
                .data
                .total_matched
        }
    };
    // One name alone, as the portal is asked without the table.
    let alone = |name: &'static str| {
        let client = &client;
        let query = tn_ckan_client::SearchQuery {
            filters: vec![
                tn_ckan_client::FilterClause::new(format!("spatial_geoName:\"{name}\""))
                    .expect("balanced"),
            ],
            rows: 0,
            ..tn_ckan_client::SearchQuery::default()
        };
        async move {
            client
                .package_search(&query)
                .await
                .expect("a single name answers")
                .count
        }
    };
    let mut found = 0;
    for governorate in tn_mcp_common::governorates() {
        // The whole group goes through the portal's web firewall, which blocked
        // `("Sfax" OR "Safaqis")` on 2026-12-11.
        let group = count(governorate.arabic).await;
        println!("{}: {group}", governorate.french);
        for name in governorate.filed_as() {
            let single = alone(name).await;
            assert!(
                group >= single,
                "{} found {group}, fewer than `{name}` alone ({single})",
                governorate.french
            );
        }
        if group > 0 {
            found += 1;
        }
    }
    // Kasserine had no dataset on 2026-12-11; every other governorate had one at least.
    assert!(
        found >= 23,
        "only {found} of 24 governorates found a dataset by their Arabic name"
    );
    // And the case that found nothing: Kébili's dataset, filed as `Kbelli`.
    for asked in ["Kébili", "kebili", "قبلي"] {
        assert!(
            count(asked).await >= 1,
            "`{asked}` does not find Kébili's dataset"
        );
    }
}

/// An unaccented word finds what the accented one finds, and no less than the accented
/// word alone found before (TOOL-16).
///
/// On 2026-12-11 the national catalogue found 8 datasets for `petrole` and 14 for
/// `pétrole`, and agridata 66 for `peche` and 78 for `pêche`. A model types without
/// accents.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn an_unaccented_word_finds_what_the_accented_one_finds() {
    for (portal, plain, accented) in [
        (PortalId::DataGovTn, "petrole", "pétrole"),
        (PortalId::Agridata, "peche", "pêche"),
    ] {
        let Some(client) = common::client(portal).await else {
            continue;
        };
        let profile = tn_ckan_server::PortalProfile::of(portal);
        let search = |query: &str| {
            let client = &client;
            let profile = &profile;
            let args = SearchArgs {
                query: Some(query.to_owned()),
                ..SearchArgs::default()
            };
            async move {
                tn_ckan_server::search_datasets(client, profile, &args)
                    .await
                    .expect("the search answers")
                    .data
            }
        };
        let without = search(plain).await;
        let with = search(accented).await;
        let alone = client
            .package_search(&tn_ckan_client::SearchQuery::text(accented).rows(0))
            .await
            .expect("the portal answers")
            .count;
        println!(
            "{portal}: {plain} {} / {accented} {} / {accented} alone {alone}",
            without.total_matched, with.total_matched
        );
        assert_eq!(
            without.spellings_searched,
            [format!("{plain} OR {accented}")]
        );
        assert_eq!(without.total_matched, with.total_matched);
        assert!(
            without.total_matched >= alone,
            "`{plain}` found {} where `{accented}` alone finds {alone}",
            without.total_matched
        );
    }
}
