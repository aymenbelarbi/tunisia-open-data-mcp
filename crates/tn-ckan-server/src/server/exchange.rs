//! The Humanitarian Data Exchange through the catalogue tools (#611), over its answers of
//! 2027-01-01 recorded in `fixtures/ckan/hdx/`.
//!
//! What sets it apart from the ministries' catalogues: one country's part of it is read, its
//! texts are English, its table queries need an account, and its subjects are topics rather
//! than groups.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};

use tn_mcp_common::ToolErrorKind;

use super::*;
use crate::server::tests::answering_portal;

const DATASET: &str = "22fa4ead-3d49-44db-84de-b109ac517aa0";
const FILE: &str = "82736db7-f59d-4b93-b1c3-22991f3109a0";
const FILE_URL: &str = "https://data.humdata.org/dataset/22fa4ead-3d49-44db-84de-b109ac517aa0/resource/82736db7-f59d-4b93-b1c3-22991f3109a0/download/end_year_population_totals_residing_tun.csv";

const PACKAGE_SHOW: &str =
    include_str!("../../../../fixtures/ckan/hdx/package_show_2027-01-01.json");
const PACKAGE_SEARCH: &str =
    include_str!("../../../../fixtures/ckan/hdx/package_search_2027-01-01.json");
const RESOURCE_SHOW: &str =
    include_str!("../../../../fixtures/ckan/hdx/resource_show_2027-01-01.json");
const TOPICS: &str = include_str!("../../../../fixtures/ckan/hdx/topics_2027-01-01.json");
const TABLE: &[u8] =
    include_bytes!("../../../../fixtures/ckan/hdx/end_year_population_totals_2027-01-01.csv");

/// A server over the exchange alone, configured as the product configures it, and the request
/// lines it sent.
async fn exchange(
    edit: impl Fn(serde_json::Value) -> serde_json::Value + Send + 'static,
) -> (CkanMcpServer, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let base = answering_portal(move |line| {
        log.lock().unwrap().push(line.to_owned());
        let body = if line.contains("facet.field") && line.contains("vocab_Topics") {
            TOPICS
        } else if line.contains("package_search") && line.contains("aucunresultat") {
            r#"{"success": true, "result": {"count": 0, "results": []}}"#
        } else if line.contains("package_search") {
            PACKAGE_SEARCH
        } else if line.contains("package_show") {
            PACKAGE_SHOW
        } else {
            RESOURCE_SHOW
        };
        edit(serde_json::from_str(body).unwrap()).to_string()
    })
    .await;
    let mut config = PortalProfile::of(PortalId::Hdx).client_config().unwrap();
    config.base_url = url::Url::parse(&base).unwrap();
    config.allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        config.allowlist.clone(),
        tn_http::PortalClientConfig {
            requests_per_second: 1_000,
            burst: 1_000,
            retry: tn_http::RetryPolicy::none(),
            ..tn_http::PortalClientConfig::default()
        },
    )
    .unwrap();
    // The extensions the exchange reports, its table store among them.
    let reported: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/ckan/hdx/status_show.json"
    ))
    .unwrap();
    let status: tn_ckan_client::StatusShow =
        serde_json::from_value(reported.get("result").unwrap().clone()).unwrap();
    let client = tn_ckan_client::CkanClient::over(
        http,
        config,
        tn_ckan_client::Capabilities::from_status(&status),
    );
    let registry = PortalRegistry::from_clients([(PortalId::Hdx, client)].into_iter().collect());
    crate::registry::tests::settle(&registry).await;
    (CkanMcpServer::new("test", Arc::new(registry)), seen)
}

fn args<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Parameters<T> {
    Parameters(serde_json::from_value(value).unwrap())
}

/// The `fq` of the last request.
fn last_fq(seen: &Mutex<Vec<String>>) -> String {
    let lines = seen.lock().unwrap();
    let line = lines.last().unwrap();
    url::Url::parse(&format!("http://x{}", line.split(' ').nth(1).unwrap()))
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "fq")
        .map(|(_, v)| v.into_owned())
        .unwrap()
}

#[tokio::test]
async fn a_dataset_names_who_contributed_it_who_collected_it_and_its_period() {
    let (server, _) = exchange(|v| v).await;
    let Json(answer) = server
        .get_dataset_metadata(args(serde_json::json!({
            "portal": "hdx", "dataset": "unhcr-population-data-for-tun"
        })))
        .await
        .unwrap();
    let data = &answer.data;
    assert_eq!(
        data.page_url,
        "https://data.humdata.org/dataset/unhcr-population-data-for-tun"
    );
    assert_eq!(data.stated_source.as_deref(), Some("UNHCR"));
    assert_eq!(
        data.temporal_start_date.as_deref(),
        Some("1951-01-01T00:00:00")
    );
    assert_eq!(
        data.temporal_end_date.as_deref(),
        Some("2026-06-30T23:59:59")
    );
    assert_eq!(data.temporal_frequency.as_deref(), Some("every 365 days"));
    assert_eq!(data.queryable_resource_count, 0);
    let first = data.resources.first().unwrap();
    assert!(
        first.access.contains("read_tabular_resource"),
        "{}",
        first.access
    );

    let terms = &answer.source.terms;
    assert_eq!(
        terms.producer.as_deref(),
        Some("UNHCR - The UN Refugee Agency")
    );
    assert_eq!(terms.publisher_kind.as_deref(), Some("international_body"));
    assert_eq!(
        terms.licence.as_ref().unwrap().id.as_deref(),
        Some("cc-by-igo")
    );
    assert_eq!(terms.period_start.as_deref(), Some("1951-01-01T00:00:00"));
    assert_eq!(terms.update_frequency.as_deref(), Some("every 365 days"));
}

/// What a contributor says is wrong with the data travels with the dataset.
#[tokio::test]
async fn the_contributors_own_caveats_are_shown() {
    let (server, _) = exchange(|mut v| {
        v["result"]["caveats"] = "Sub-national figures are estimates.".into();
        v
    })
    .await;
    let Json(answer) = server
        .get_dataset_metadata(args(
            serde_json::json!({"portal": "hdx", "dataset": DATASET}),
        ))
        .await
        .unwrap();
    assert_eq!(
        answer.data.stated_caveats.as_deref(),
        Some("Sub-national figures are estimates.")
    );
}

#[tokio::test]
async fn a_theme_and_a_tag_are_both_its_topics() {
    let (server, seen) = exchange(|v| v).await;
    let Json(themes) = server
        .list_themes(args(serde_json::json!({"portal": "hdx"})))
        .await
        .unwrap();
    assert!(
        themes.data.themes.contains(&"women".to_owned()),
        "{themes:?}"
    );
    assert!(!themes.data.themes.contains(&"tun".to_owned()));

    server
        .search_tunisian_open_data(args(serde_json::json!({
            "portal": "hdx", "query": "rainfall",
            "theme": "baseline population", "tags": ["health"]
        })))
        .await
        .unwrap();
    assert_eq!(
        last_fq(&seen),
        r#"(groups:"tun") AND (vocab_Topics:"baseline population") AND (vocab_Topics:"health")"#
    );
}

/// A theme on the exchange is free text; a theme that closes the quotation mark is not one.
#[tokio::test]
async fn a_theme_cannot_widen_the_search_beyond_the_country() {
    let (server, seen) = exchange(|v| v).await;
    let _ = server
        .search_tunisian_open_data(args(serde_json::json!({
            "portal": "hdx", "theme": "x\") OR (groups:\"mar"
        })))
        .await;
    for line in seen.lock().unwrap().iter() {
        assert!(line.contains("groups%3A%22tun%22"), "{line}");
    }
    assert_eq!(
        last_fq(&seen),
        r#"(groups:"tun") AND (vocab_Topics:"x) OR (groups:mar")"#
    );
}

#[tokio::test]
async fn a_filter_its_records_do_not_have_is_refused_before_a_request() {
    let (server, seen) = exchange(|v| v).await;
    for field in ["spatial_name", "spatial_level", "temporal_frequency"] {
        let failure = server
            .search_tunisian_open_data(args(serde_json::json!({"portal": "hdx", field: "Sfax"})))
            .await
            .err()
            .unwrap_or_else(|| panic!("{field} was accepted"));
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "{field}");
        assert!(failure.message().contains(field), "{}", failure.message());
    }
    assert!(seen.lock().unwrap().is_empty());
}

/// The other catalogues are French and Arabic. Told to translate into French, an assistant
/// would empty this one.
#[tokio::test]
async fn a_search_that_finds_nothing_advises_english() {
    let (server, _) = exchange(|v| v).await;
    let Json(answer) = server
        .search_tunisian_open_data(args(serde_json::json!({
            "portal": "hdx", "query": "aucunresultat"
        })))
        .await
        .unwrap();
    let advice: Vec<String> = answer.caveats.iter().map(Caveat::describe).collect();
    assert!(
        advice.iter().any(|a| a.contains("in English")),
        "{advice:?}"
    );
    assert!(
        !advice.iter().any(|a| a.contains("French wording")),
        "{advice:?}"
    );
}

#[tokio::test]
async fn a_file_is_read_and_cited_by_the_exchanges_own_address() {
    let (server, _) = exchange(|v| v).await;
    server.downloads.serve_canned(FILE_URL, TABLE.to_vec());
    let Json(answer) = server
        .read_tabular_resource(args(
            serde_json::json!({"portal": "hdx", "resource_id": FILE, "limit": 2}),
        ))
        .await
        .unwrap();
    assert_eq!(answer.source.url.as_deref(), Some(FILE_URL));
    assert_eq!(answer.data.columns.first().unwrap().name, "Year");
    assert_eq!(answer.data.rows.first().unwrap().first().unwrap(), "1951");
    assert_eq!(
        answer.source.terms.publisher_kind.as_deref(),
        Some("international_body")
    );
}

/// The exchange marks a file of records of persons `microdata`, and one it holds back for
/// review `in_quarantine`. Neither is opened.
#[tokio::test]
async fn a_file_marked_as_records_of_persons_or_held_back_is_not_opened() {
    for (mark, said) in [
        ("microdata", "records of persons"),
        ("in_quarantine", "holds this file back"),
    ] {
        let (server, _) = exchange(move |mut v| {
            if v["result"]["resources"].is_array() {
                v["result"]["resources"][0][mark] = true.into();
            } else {
                v["result"][mark] = true.into();
            }
            v
        })
        .await;
        server.downloads.serve_canned(FILE_URL, TABLE.to_vec());
        let failure = server
            .read_tabular_resource(args(
                serde_json::json!({"portal": "hdx", "resource_id": FILE}),
            ))
            .await
            .err()
            .unwrap_or_else(|| panic!("{mark} was opened"));
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource, "{mark}");
        assert!(failure.message().contains(said), "{}", failure.message());

        let Json(detail) = server
            .get_dataset_metadata(args(
                serde_json::json!({"portal": "hdx", "dataset": DATASET}),
            ))
            .await
            .unwrap();
        let access = &detail.data.resources.first().unwrap().access;
        assert!(access.contains(said), "{access}");
    }
}

/// `list_portals` says what the exchange is, and that no row query is possible there.
#[tokio::test]
async fn the_portal_list_tells_what_the_exchange_is() {
    let (server, _) = exchange(|v| v).await;
    let Json(answer) = server.list_portals().await.unwrap();
    let report = answer.data.first().unwrap();
    assert!(!report.datastore_installed);
    assert!(!report.bulk_export);
    assert!(
        report.datastore_coverage_note.contains("account"),
        "{}",
        report.datastore_coverage_note
    );
    assert!(report.notes.contains("English"), "{}", report.notes);
}

#[test]
fn the_profile_reads_tunisia_and_nothing_else_of_the_exchange() {
    let config = PortalProfile::of(PortalId::Hdx).client_config().unwrap();
    assert_eq!(config.scope.as_ref().map(|s| s.slug()), Some("tun"));
    assert!(config.rows_need_account);
    for other in PortalId::ALL.into_iter().filter(|p| *p != PortalId::Hdx) {
        let config = PortalProfile::of(other).client_config().unwrap();
        assert!(
            config.scope.is_none() && !config.rows_need_account,
            "{other}"
        );
    }
}

/// A government catalogue's answer says so too: the field is on every source (ADR-0024).
#[test]
fn every_source_states_the_kind_of_its_publisher() {
    for portal in PortalId::ALL {
        let kind = tn_mcp_common::terms::SourceTerms::for_portal(portal.as_str()).publisher_kind;
        let expected = if portal == PortalId::Hdx {
            "international_body"
        } else {
            "public_body"
        };
        assert_eq!(kind.as_deref(), Some(expected), "{portal}");
    }
}
