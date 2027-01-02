//! Live CKAN tests.
//!
//! Feature-gated and out of required CI: three portals in this family are measurably
//! flaky and would produce false failures. Run deliberately:
//!
//! ```sh
//! cargo test -p tn-ckan-client --features live-tests
//! ```
//!
//! These double as drift detection. Every assertion below encodes a fact measured during
//! reconnaissance, so a failure means either the portal changed or the recon document is
//! stale — both worth knowing. See `docs/07-reference/RECON-2026-08.md`.

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_ckan_client::{CkanClient, CkanClientConfig, CkanError, SearchQuery};

// When a test skips and when it fails; held to real error values by `no_answer_rule.rs`.
#[path = "support/no_answer.rs"]
mod no_answer;

/// The agriculture catalogue, or `None` after printing why it did not answer.
async fn agridata() -> Option<CkanClient> {
    let client = CkanClient::connect(CkanClientConfig::agridata().unwrap()).await;
    no_answer::answered_or_skip("agridata", "connect", client)
}

/// The national catalogue, in the same way. A missing intermediate certificate is no outage,
/// and fails the test that asked.
async fn data_gov_tn() -> Option<CkanClient> {
    let client = CkanClient::connect(CkanClientConfig::data_gov_tn().unwrap()).await;
    no_answer::answered_or_skip("data.gov.tn", "connect", client)
}

#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn data_gov_tn_capabilities_match_reconnaissance() {
    let Some(client) = data_gov_tn().await else {
        return;
    };

    let caps = client.capabilities();
    assert_eq!(caps.ckan_version.as_deref(), Some("2.9.7"));
    assert!(caps.datastore, "datastore extension expected");
    assert!(caps.dcat_bulk, "dcat_json_interface expected");
    assert!(caps.scheming, "scheming_datasets expected");
    assert!(caps.harvest, "this portal harvests its siblings");
}

/// The two portals that report no version must still be fully usable.
///
/// This is the case that makes version-based branching untenable.
///
/// Ignored from the day it was written until 2026-08-15, on a diagnosis that
/// turned out to be wrong twice over: first "the portal does not answer", then
/// "an intercepting proxy is answering for it". Neither. This client refused
/// agridata's own certificate over a `directoryName` name constraint
/// rustls-webpki does not implement, and `TlsProfile::TunTrust` now supplies an
/// anchor carrying the constraints it *can* evaluate. It runs.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn agridata_works_without_reporting_a_version() {
    let Some(client) = agridata().await else {
        return;
    };

    assert_eq!(
        client.capabilities().ckan_version,
        None,
        "agridata omits ckan_version; behaviour must not depend on it"
    );
    assert!(client.capabilities().supports_row_queries());

    let page = client
        .package_search(&SearchQuery::default().rows(0))
        .await
        .expect("package_search should succeed");
    assert!(
        page.count > 1000,
        "agridata dataset count collapsed to {}",
        page.count
    );
}

/// The DCAT interface must be *gated*, not assumed — transport lacks the extension.
///
/// Runs since 2026-08-15, for the same reason as the agridata test above:
/// transport chains through the same CA and the same anchor reaches it.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn bulk_export_is_gated_on_the_detected_capability() {
    let Some(transport) = no_answer::answered_or_skip(
        "transport",
        "should connect",
        CkanClient::connect(CkanClientConfig::transport().unwrap()).await,
    ) else {
        return;
    };

    assert!(
        !transport.capabilities().supports_bulk_export(),
        "transport has no dcat_json_interface; if this changed, update the recon doc"
    );

    match transport.dcat_page(1).await {
        Err(CkanError::Unsupported { capability, .. }) => {
            assert_eq!(capability, "dcat json interface");
        }
        Err(other) => panic!("expected Unsupported, got {other}"),
        Ok(_) => panic!("transport unexpectedly served a bulk export"),
    }
}

/// Where the capability is present, DCAT works — and is paginated.
///
/// This test exists because an earlier draft asserted `/dcat.json` returned the whole
/// catalog in one request. It does not: it pages at 100, so the claim was wrong and the
/// docs now say so.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn dcat_is_paginated_at_one_hundred_not_a_bulk_dump() {
    let Some(client) = data_gov_tn().await else {
        return;
    };

    let first = client.dcat_page(1).await.expect("page 1 should succeed");
    assert_eq!(
        first.len(),
        CkanClient::DCAT_PAGE_SIZE,
        "dcat.json page size changed"
    );

    let second = client.dcat_page(2).await.expect("page 2 should succeed");
    assert_eq!(second.len(), CkanClient::DCAT_PAGE_SIZE);
    assert_ne!(
        first.first().map(ToString::to_string),
        second.first().map(ToString::to_string),
        "pages 1 and 2 returned the same first dataset — pagination is not working"
    );

    // Well past the end of a ~2,897 dataset catalog.
    let past_end = client
        .dcat_page(500)
        .await
        .expect("page 500 should succeed");
    assert!(past_end.is_empty(), "expected an empty page past the end");
}

/// The measured DataStore ratio is the fact that justifies the whole tabular crate.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn most_national_catalog_resources_are_files_not_tables() {
    let Some(client) = data_gov_tn().await else {
        return;
    };

    let page = client
        .package_search(&SearchQuery::default().rows(100))
        .await
        .expect("package_search should succeed");

    let (active, total) = page
        .results
        .iter()
        .flat_map(|p| p.resources.iter())
        .fold((0_usize, 0_usize), |(a, t), r| {
            (a + usize::from(r.datastore_active), t.saturating_add(1))
        });

    assert!(total > 0, "expected resources in the sample");
    let ratio = (active as f64) / (total as f64);
    // A full enumeration on 2026-12-21 measured 215 of 5,241 — 4.10%. Assert the
    // shape of the claim, not the exact figure: this is one page, not the catalogue.
    assert!(
        ratio < 0.5,
        "DataStore coverage was {active}/{total} ({:.1}%) — a full enumeration on 2026-12-21 \
         measured 4.10%; if this \
         has genuinely risen, the tabular fallback is less critical than documented",
        ratio * 100.0
    );
}

/// An empty result set is a normal answer, not an error.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn no_matches_is_not_an_error() {
    let Some(client) = data_gov_tn().await else {
        return;
    };

    let page = client
        // Quoted and underscore-joined: CKAN tokenises on hyphens, so an unquoted
        // "zzzzz-no-such-dataset-zzzzz" actually matches 1,449 datasets.
        .package_search(&SearchQuery::text("\"qqzzxx_nonexistent_token_9182\""))
        .await
        .expect("an empty search must succeed rather than error");
    assert_eq!(page.count, 0);
    assert!(page.results.is_empty());
}

/// Groups are the usable theme axis; `national_theme` is polluted with UUIDs and test data.
#[tokio::test]
#[ignore = "reaches catalog.data.gov.tn and catalog.agridata.tn; run deliberately"]
async fn group_list_returns_clean_slugs() {
    let Some(client) = data_gov_tn().await else {
        return;
    };

    let groups = client
        .group_list()
        .await
        .expect("group_list should succeed");
    assert!(groups.len() > 5, "expected several themes, got {groups:?}");
    assert!(
        groups.iter().any(|g| g.contains("agriculture")),
        "expected an agriculture theme among {groups:?}"
    );
    // Slugs, not UUIDs — the distinction that makes this usable and national_theme not.
    assert!(
        groups
            .iter()
            .all(|g| !g.chars().all(|c| c.is_ascii_hexdigit() || c == '-')),
        "group_list should return readable slugs, not UUIDs"
    );
}

/// Two filters must reach Solr as one `fq`, and the portal must answer.
///
/// The unit tests in `client.rs` prove the *string*; only a portal proves the string is
/// one CKAN can use. Until 2026-08-20 the filters went out as repeated `fq` parameters,
/// CKAN interpolated them into Solr as a list literal, Solr read `[…]` as a range query,
/// and the portal answered `409 Search Error`. So every `search_datasets` call with two
/// or more filters failed — `catalog.rs::build_filters` can emit six — and nothing in the
/// tree noticed, because no test had ever sent more than one.
///
/// Asserted as a *relationship between counts* rather than against a recorded number:
/// the portal's contents change, but "narrowing by a second filter cannot widen the
/// result" is true whatever it holds. The `format` half of the pair is chosen so the
/// intersection is genuinely empty — a resource is not two formats at once — which is
/// what distinguishes AND from a silent OR.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn; run deliberately"]
async fn two_filters_narrow_the_search_instead_of_failing_it() {
    let Some(client) = agridata().await else {
        return;
    };

    let count = async |query: SearchQuery| -> u64 {
        client
            .package_search(&query.rows(0))
            .await
            .expect("a multi-filter search must not be refused")
            .count
    };

    let xlsx = count(SearchQuery::default().filter("res_format:\"XLSX\"")).await;
    let pdf = count(SearchQuery::default().filter("res_format:\"PDF\"")).await;
    assert!(
        xlsx > 0 && pdf > 0,
        "neither format is present: {xlsx}/{pdf}"
    );

    // The pair that used to return `409`.
    let both = count(
        SearchQuery::default()
            .filter("res_format:\"XLSX\"")
            .filter("res_format:\"PDF\""),
    )
    .await;

    assert!(
        both <= xlsx && both <= pdf,
        "two filters widened the result ({both} vs {xlsx}/{pdf}) — the join became an OR, \
         which is what parenthesising each clause and using an explicit AND exists to \
         prevent"
    );
}

/// A column whose name contains a comma must still be projectable.
///
/// CKAN's `fields` is a comma-delimited string with no escape, so it re-splits whatever it
/// is handed. Measured 2026-08-20 on openculture resource
/// `815055b3-d334-467e-b51d-c08f0d4a905c`, whose columns really are
/// `["_id", "gov_name_f", "gov_id", "musees,sites et monuments", "Visites"]`:
///
/// ```text
/// fields=gov_name_f,musees,sites et monuments
///   -> HTTP 409  {"fields": ["invalid value \"sites et monuments\""]}
/// ```
///
/// The whole query failed and the model was told a column it never named was invalid.
/// Three of the 6,529 column ids recorded under `fixtures/ckan/` contain a comma, on two
/// portals.
///
/// The resource id is pinned because the defect is a property of *that* column name.
/// `resource_map_live` is what notices a pinned resource disappearing; if this one goes,
/// the assertion below says so rather than passing quietly.
#[tokio::test]
#[ignore = "reaches www.openculture.gov.tn over plaintext; run deliberately"]
async fn a_column_name_containing_a_comma_is_still_projectable() {
    const RESOURCE: &str = "815055b3-d334-467e-b51d-c08f0d4a905c";
    const AWKWARD: &str = "musees,sites et monuments";

    let client = CkanClient::connect(CkanClientConfig::openculture().unwrap())
        .await
        .expect("openculture should connect");

    let schema = client
        .datastore_search(RESOURCE, 1, 0)
        .await
        .expect("the pinned resource answers");
    let held: Vec<&str> = schema.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(
        held.contains(&AWKWARD),
        "the pinned resource no longer has the comma column, so this test proves \
         nothing: {held:?}"
    );

    let page = client
        .datastore_query(
            RESOURCE,
            &tn_ckan_client::DatastoreQuery::new(5)
                .fields(["gov_name_f".to_owned(), AWKWARD.to_owned()]),
        )
        .await
        .expect("a projection naming the comma column must not be refused");

    let projected: Vec<&str> = page.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        projected,
        ["gov_name_f", AWKWARD],
        "the projection did not return exactly the columns asked for"
    );
    assert!(!page.records.is_empty(), "no rows came back");
    for record in &page.records {
        let keys: Vec<&str> = record.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            ["gov_name_f", AWKWARD],
            "a row carried columns the caller did not ask for"
        );
    }

    // And a column the resource does not have is still refused, with the same shape CKAN
    // itself would use — the local path must not be a way to get a different answer.
    let refused = client
        .datastore_query(
            RESOURCE,
            &tn_ckan_client::DatastoreQuery::new(5)
                .fields(["no_such_column".to_owned(), AWKWARD.to_owned()]),
        )
        .await
        .expect_err("a column that does not exist must still be refused");
    assert!(
        matches!(refused, CkanError::Api { .. }),
        "a locally-projected refusal must look like a portal-side one: {refused:?}"
    );
}

/// A missing dataset comes back as a 4xx, not as `success: false` with HTTP 200.
///
/// # The claim this replaces
///
/// `mcp.rs` justified `NOT_FOUND_TYPES` with *"CKAN reports a missing dataset as
/// `success: false` with HTTP 200, so the status code cannot be used to tell absence from
/// rejection."* That is the documented CKAN Action API convention, and it is false for
/// every portal in this family that can be measured. Fourteen probes on 2026-08-21 —
/// seven actions each against agridata and transport — returned a 4xx every time.
///
/// The consequence is that `CkanError::Api` is never constructed on those portals:
/// `get_json` fails on the status before the envelope is deserialised, so what classifies a
/// missing dataset is `tn_http::mcp`'s `404 => NotFound`. The branch stays, because five of
/// seven portals cannot be measured from here and the convention is what CKAN documents —
/// but the claim about *these* portals is now a test rather than a sentence.
///
/// If this starts failing, the branch has come alive and `NOT_FOUND_TYPES` is doing work
/// again. That is a fact worth learning either way.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn and catalogue-data.transport.tn; run deliberately"]
async fn a_missing_dataset_is_a_4xx_not_a_two_hundred() {
    for (portal, config) in [
        ("agridata", CkanClientConfig::agridata()),
        ("transport", CkanClientConfig::transport()),
    ] {
        let Some(client) = no_answer::answered_or_skip(
            portal,
            "should connect",
            CkanClient::connect(config.unwrap()).await,
        ) else {
            continue;
        };

        let error = client
            .package_show("qqzzxx-nonexistent-dataset-9182")
            .await
            .expect_err("a dataset that does not exist must not resolve");

        // A portal that stops answering between the two calls is a skip. Any other
        // error is the answer this test judges below.
        if let Some(line) = no_answer::skip_line(portal, &error) {
            println!("{line}");
            continue;
        }

        match error {
            CkanError::Http(http) => {
                let rendered = http.to_string();
                assert!(
                    rendered.contains("404"),
                    "{portal} refused a missing dataset with something other than 404: \
                     {rendered}"
                );
            }
            CkanError::Api { error_type, .. } => panic!(
                "{portal} answered HTTP 200 with success:false ({error_type:?}). That is what \
                 mcp.rs used to claim and this test recorded as false -- the claim is true \
                 again, so NOT_FOUND_TYPES is live for this portal and the comment on it \
                 needs updating with the date and the portal."
            ),
            other => panic!("{portal} failed in an unexpected way: {other}"),
        }
    }
}

/// #235: whether a portal's DataStore fields carry `info` (a label, notes). No recorded
/// response shows it, so this prints what each portal answers for one resource whose id
/// is recorded in the survey fixtures: capture the output as a fixture, then pin a
/// test on it. The national catalogue has no recorded DataStore resource and is not
/// covered here. Read-only; asserts only that the call answers.
#[tokio::test]
#[ignore = "reaches catalog.agridata.tn, openculture.gov.tn and the transport portal; run deliberately"]
async fn datastore_fields_report_whether_the_portal_supplies_info() {
    let cases = [
        (
            "agridata",
            CkanClientConfig::agridata().unwrap(),
            "aad3a977-bc2f-461f-a3fd-a5260cc588fd",
        ),
        (
            "openculture",
            CkanClientConfig::openculture().unwrap(),
            "3c819ce4-c3f7-4f1b-8e54-1573ea43ee05",
        ),
        (
            "transport",
            CkanClientConfig::transport().unwrap(),
            "c7b11fad-3da8-4f67-a8da-c7ef33cd1233",
        ),
    ];
    for (portal, config, resource) in cases {
        let Some(client) = no_answer::answered_or_skip(
            portal,
            "portal connects",
            CkanClient::connect(config).await,
        ) else {
            continue;
        };
        let Some(page) = no_answer::answered_or_skip(
            portal,
            "the recorded resource answers",
            client.datastore_search(resource, 1, 0).await,
        ) else {
            continue;
        };
        for field in &page.fields {
            eprintln!(
                "{resource} {:?}: type={:?} label={:?} notes={:?} info={:?}",
                field.id,
                field.field_type,
                field.label(),
                field.notes(),
                field.info
            );
        }
    }
}
