//! The composing tools of the CKAN family against a counting loopback portal (#362).
//!
//! Each tool that reads several upstream documents to answer one call is driven through its
//! worst case: a portal that always has one more page, one more station, one more resource.
//! The number of requests the portal saw must equal the ceiling in
//! `tests/conformance/golden/request-ceilings.txt`, and a failed item must be named in the
//! answer while the others still come back. The tools that take one identifier are counted
//! by the unit tests of `src/request_ceilings.rs`.
//!
//! Offline: the portal is a local socket, nothing here reaches a real host.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_ckan_client::{Capabilities, CkanClient, CkanClientConfig};
use tn_ckan_server::{
    DataArgs, FindArgs, ObservationArgs, PortalId, ResourceMap, StationArgs, TaxiArgs,
    climate_observations, fan_out_cache, find_agricultural_tables, find_places, find_taxi_lines,
    list_climate_stations, listing_cache,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// The ceiling the golden table records for `tool` of `tn-opendata-mcp`.
fn ceiling(tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    let text = std::fs::read_to_string(&path).expect("the golden table");
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some("tn-opendata-mcp") && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for {tool}"))
}

/// What the portal saw: `(action, request target)` in arrival order.
#[derive(Default)]
struct Seen(Mutex<Vec<(String, String)>>);

impl Seen {
    fn total(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn of(&self, action: &str) -> usize {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(a, _)| a == action)
            .count()
    }
}

/// The value of a query parameter of a request target.
fn param<'a>(target: &'a str, name: &str) -> Option<&'a str> {
    target
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix(&format!("{name}=")))
}

/// A portal that answers every CKAN action with `answer(action, target) -> (status, body)`
/// and counts what it was asked.
async fn portal(
    answer: impl Fn(&str, &str) -> (u16, String) + Send + Sync + 'static,
) -> (Arc<CkanClient>, Arc<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let seen = Arc::new(Seen::default());
    let shared = Arc::clone(&seen);
    let answer = Arc::new(answer);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&shared);
            let answer = Arc::clone(&answer);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    if request.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&request).into_owned();
                let target = text
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned();
                let action = target
                    .split('?')
                    .next()
                    .and_then(|p| p.rsplit('/').next())
                    .unwrap_or_default()
                    .to_owned();
                seen.0
                    .lock()
                    .unwrap()
                    .push((action.clone(), target.clone()));
                let (status, body) = answer(&action, &target);
                let reason = if status == 200 { "OK" } else { "Error" };
                let head = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    let mut config = CkanClientConfig::new(&base).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        config.allowlist.clone(),
        tn_http::PortalClientConfig {
            request_timeout: Duration::from_secs(20),
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            // Not the rate limiter under test: the ceiling is.
            requests_per_second: 1_000,
            burst: 1_000,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client");
    (
        Arc::new(CkanClient::over(
            http,
            config,
            Capabilities {
                datastore: true,
                ..Capabilities::default()
            },
        )),
        seen,
    )
}

fn ok(result: &str) -> (u16, String) {
    (200, format!(r#"{{"success":true,"result":{result}}}"#))
}

fn failed() -> (u16, String) {
    (500, r#"{"success":false}"#.to_owned())
}

fn resource(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","url":"https://x.example/{id}.csv","format":"CSV","datastore_active":true,"name":"Ligne Sfax {id}"}}"#
    )
}

// ------------------------------------------------------------------ the place tools

/// A page of 1,000 rows whose columns are the ones the map expects.
fn full_page(map: &ResourceMap, resource_id: &str) -> (u16, String) {
    let resource = map
        .resources
        .iter()
        .find(|r| r.resource_id == resource_id)
        .expect("a pinned resource");
    let fields: Vec<String> = resource
        .columns
        .values()
        .map(|c| format!(r#"{{"id":"{c}","type":"text"}}"#))
        .collect();
    let records = vec!["{}"; 1_000].join(",");
    ok(&format!(
        r#"{{"fields":[{}],"records":[{records}]}}"#,
        fields.join(",")
    ))
}

async fn count_places(
    map: &ResourceMap,
    portal_id: PortalId,
    collection: &str,
    fail_first: bool,
) -> (usize, tn_mcp_common::ResultEnvelope<tn_ckan_server::Places>) {
    let pinned = map.collection(collection);
    let first = pinned[0].resource_id.clone();
    let map_for_portal = map.clone();
    let (client, seen) = portal(move |action, target| match action {
        "datastore_search" => {
            let id = param(target, "resource_id").unwrap_or_default();
            if fail_first && id == first {
                failed()
            } else {
                full_page(&map_for_portal, id)
            }
        }
        _ => failed(),
    })
    .await;
    let answer = find_places(
        &client,
        map,
        portal_id,
        collection,
        &FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(1),
            offset: None,
        },
        &listing_cache(),
    )
    .await
    .expect("places");
    (seen.total(), answer)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_place_tools_read_at_most_twenty_pages_of_each_pinned_resource() {
    let culture = ResourceMap::openculture().expect("map");
    let transport = ResourceMap::transport().expect("map");
    for (tool, map, portal_id, collection) in [
        (
            "find_cultural_sites",
            &culture,
            PortalId::Openculture,
            "sites",
        ),
        (
            "find_cultural_events",
            &culture,
            PortalId::Openculture,
            "events",
        ),
        (
            "find_transport_stops",
            &transport,
            PortalId::Transport,
            "stops",
        ),
    ] {
        let (requests, answer) = count_places(map, portal_id, collection, false).await;
        assert_eq!(
            requests,
            ceiling(tool),
            "{tool}: {} pinned resources of 20 pages each",
            map.collection(collection).len()
        );
        assert_eq!(requests, map.collection(collection).len() * 20);
        // Every resource hit the row ceiling, and the answer says so for each.
        assert_eq!(
            answer
                .warnings
                .iter()
                .filter(|w| w.contains("-row ceiling"))
                .count(),
            map.collection(collection).len(),
            "{:?}",
            answer.warnings
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pinned_resource_that_does_not_answer_is_named_and_the_others_still_read() {
    let culture = ResourceMap::openculture().expect("map");
    let (requests, answer) = count_places(&culture, PortalId::Openculture, "sites", true).await;
    let pinned = culture.collection("sites").len();
    // The failed resource costs its one request and the check that tells a removed
    // resource from a deactivated one is asked only when the portal answered with an error
    // document, which this refusal is not.
    assert!(
        requests <= (pinned - 1) * 20 + 2,
        "{requests} requests for {pinned} resources"
    );
    assert!(requests > (pinned - 1) * 20, "{requests}");
    assert_eq!(answer.data.resources_unavailable.len(), 1);
    // Two of the resources are of one dataset, and a dataset is named once.
    let datasets: std::collections::BTreeSet<_> = answer.data.resources_read.iter().collect();
    assert_eq!(datasets.len(), answer.data.resources_read.len());
    assert_eq!(answer.data.resources_read.len(), pinned - 2);
}

// ------------------------------------------------------------- the climate tools

fn station_catalogue(shown: usize, reported: usize) -> String {
    let results: Vec<String> = (0..shown)
        .map(|i| {
            format!(
                r#"{{"id":"p{i}","name":"station-climatique-{i:03}","title":"Station {i}","resources":[{}]}}"#,
                resource(&format!("res-{i:03}"))
            )
        })
        .collect();
    ok(&format!(
        r#"{{"count":{reported},"results":[{}]}}"#,
        results.join(",")
    ))
    .1
}

const VOCABULARY: &str = r#"{"fields":[{"id":"nom_fr","type":"text"},{"id":"unite","type":"text"}],"records":[{"nom_fr":"Temperature","unite":"C"}],"total":1}"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_station_listing_reads_one_vocabulary_per_station_of_the_hundred_the_search_returns() {
    // The portal holds 150 station datasets and the search returns the first 100; station
    // 007 does not answer its vocabulary read.
    let catalogue = station_catalogue(100, 150);
    let (client, seen) = portal(move |action, target| match action {
        "package_search" => (200, catalogue.clone()),
        "datastore_search" if param(target, "resource_id") == Some("res-007") => failed(),
        _ => ok(VOCABULARY),
    })
    .await;
    let listing = list_climate_stations(&client, &fan_out_cache(), &StationArgs { query: None })
        .await
        .expect("a listing");
    assert_eq!(seen.total(), ceiling("list_climate_stations"));
    assert_eq!(seen.of("package_search"), 1);
    assert_eq!(seen.of("datastore_search"), 100);
    assert_eq!(
        listing.data.stations.len(),
        100,
        "the failed station is listed"
    );
    let warnings = listing.warnings.join("\n");
    assert!(
        warnings.contains("1 of 100 stations did not answer a vocabulary query")
            && warnings.contains("station-climatique-007"),
        "{warnings}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_observation_window_reads_the_index_one_vocabulary_and_five_pages() {
    // Every page is full, so the read pages back to the page ceiling; the window starts in
    // 1900, which no page reaches.
    let catalogue = station_catalogue(1, 1);
    let rows: Vec<String> = (0..2_000)
        .map(|i| format!(r#"{{"_id":{i},"Date":"2026-01-01 00:00:00","nom_fr":"Temperature","unite":"C","valeur":"1"}}"#))
        .collect();
    let page = format!(
        r#"{{"fields":[{{"id":"Date","type":"text"}},{{"id":"nom_fr","type":"text"}},{{"id":"unite","type":"text"}},{{"id":"valeur","type":"text"}}],"records":[{}],"total":99999}}"#,
        rows.join(",")
    );
    let (client, seen) = portal(move |action, target| match action {
        "package_search" => (200, catalogue.clone()),
        "datastore_search" if target.contains("distinct") => ok(VOCABULARY),
        _ => ok(&page),
    })
    .await;
    let answer = climate_observations(
        &client,
        &ObservationArgs {
            station: "station-climatique-000".to_owned(),
            measurement: Some("Temperature".to_owned()),
            from: Some("1900".to_owned()),
            to: None,
            limit: Some(1),
            offset: None,
        },
    )
    .await
    .expect("observations");
    assert_eq!(seen.of("package_search"), 1);
    assert_eq!(seen.of("datastore_search"), 1 + 5);
    assert_eq!(seen.total(), ceiling("get_climate_observations"));
    assert_eq!(answer.data.window_start_reached, Some(false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_older_page_that_does_not_answer_keeps_the_rows_read_and_names_the_failure() {
    let catalogue = station_catalogue(1, 1);
    let rows: Vec<String> = (0..2_000)
        .map(|i| format!(r#"{{"_id":{i},"Date":"2026-01-01 00:00:00","nom_fr":"Temperature","unite":"C","valeur":"1"}}"#))
        .collect();
    let page = format!(
        r#"{{"fields":[{{"id":"Date","type":"text"}},{{"id":"nom_fr","type":"text"}},{{"id":"unite","type":"text"}},{{"id":"valeur","type":"text"}}],"records":[{}],"total":99999}}"#,
        rows.join(",")
    );
    let (client, seen) = portal(move |action, target| match action {
        "package_search" => (200, catalogue.clone()),
        "datastore_search" if param(target, "offset").is_some_and(|o| o != "0") => failed(),
        _ => ok(&page),
    })
    .await;
    let answer = climate_observations(
        &client,
        &ObservationArgs {
            station: "station-climatique-000".to_owned(),
            measurement: None,
            from: Some("1900".to_owned()),
            to: None,
            limit: Some(1),
            offset: None,
        },
    )
    .await
    .expect("the first page is kept");
    assert_eq!(
        seen.of("datastore_search"),
        2,
        "the failed page ends the paging"
    );
    assert!(
        answer.warnings.join("\n").contains("upstream"),
        "{:?}",
        answer.warnings
    );
}

// ----------------------------------------------------------------- the agriculture tools

/// One page of the subject search: datasets `start..start + 200` of `reported`, each with
/// one table.
fn agri_page(target: &str, reported: usize) -> (u16, String) {
    let start: usize = param(target, "start")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let shown = 200.min(reported.saturating_sub(start));
    let results: Vec<String> = (start..start + shown)
        .map(|i| {
            format!(
                r#"{{"id":"d{i}","name":"dataset-{i:04}","title":"Production {i}","resources":[{}]}}"#,
                resource(&format!("tab-{i:04}"))
            )
        })
        .collect();
    ok(&format!(
        r#"{{"count":{reported},"results":[{}]}}"#,
        results.join(",")
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_subject_tools_read_five_catalogue_pages_and_twenty_five_schemas_at_most() {
    // 5,000 datasets are reported; the schema of every table lacks a period and an area, so
    // none is a table the tool offers and every candidate of the window is read.
    let (client, seen) = portal(|action, target| match action {
        "package_search" => agri_page(target, 5_000),
        _ => ok(
            r#"{"fields":[{"id":"_id","type":"int"},{"id":"X","type":"text"}],"records":[],"total":1}"#,
        ),
    })
    .await;
    for (tool, subject) in [
        ("find_crop_production_data", tn_ckan_server::CROP_PRODUCTION),
        ("find_water_resource_data", tn_ckan_server::WATER_RESOURCES),
        (
            "find_agricultural_cooperatives",
            tn_ckan_server::COOPERATIVES,
        ),
    ] {
        let before = seen.total();
        let found = find_agricultural_tables(
            &client,
            &fan_out_cache(),
            subject,
            &DataArgs {
                query: None,
                limit: Some(25),
                offset: None,
            },
        )
        .await
        .expect("tables");
        assert_eq!(seen.total() - before, ceiling(tool), "{tool}");
        assert_eq!(found.data.returned, 0);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_table_whose_schema_did_not_answer_is_counted_with_the_kind_of_failure() {
    let (client, _) = portal(|action, target| match action {
        "package_search" => agri_page(target, 5),
        _ if param(target, "resource_id") == Some("tab-0002") => failed(),
        _ => ok(
            r#"{"fields":[{"id":"_id","type":"int"},{"id":"Annee","type":"text"},{"id":"Gouvernorat","type":"text"},{"id":"Production","type":"numeric"}],"records":[],"total":9}"#,
        ),
    })
    .await;
    let found = find_agricultural_tables(
        &client,
        &fan_out_cache(),
        tn_ckan_server::CROP_PRODUCTION,
        &DataArgs {
            query: None,
            limit: Some(10),
            offset: None,
        },
    )
    .await
    .expect("tables");
    assert_eq!(found.data.returned, 4);
    assert!(
        found
            .warnings
            .join("\n")
            .contains("1 of the 5 resources did not answer a schema query"),
        "{:?}",
        found.warnings
    );
}

// ----------------------------------------------------------------------- the taxi lines

fn taxi_dataset(resources: usize) -> String {
    let all: Vec<String> = (0..resources)
        .map(|i| resource(&format!("line-{i:03}")))
        .collect();
    ok(&format!(
        r#"{{"id":"p","name":"taxis-collectifs","title":"Taxis","resources":[{}]}}"#,
        all.join(",")
    ))
    .1
}

fn taxi_args() -> TaxiArgs {
    TaxiArgs {
        query: None,
        governorate: None,
        limit: None,
        offset: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_taxi_search_reads_the_dataset_and_forty_line_files_at_most_and_names_the_rest() {
    // A dataset that grew to 90 files: 40 are read, 50 are named as not read.
    let dataset = taxi_dataset(90);
    let (client, seen) = portal(move |action, _| match action {
        "package_show" => (200, dataset.clone()),
        _ => ok(
            r#"{"fields":[{"id":"_id","type":"int"},{"id":"Sfax Tunis","type":"text"}],"records":[{"_id":1,"Sfax Tunis":"Sfax - Tunis"}],"total":1}"#,
        ),
    })
    .await;
    let lines = find_taxi_lines(&client, &fan_out_cache(), &taxi_args())
        .await
        .expect("lines");
    assert_eq!(seen.of("package_show"), 1);
    assert_eq!(seen.of("datastore_search"), 40);
    assert_eq!(seen.total(), ceiling("find_taxi_lines"));
    let warnings = lines.warnings.join("\n");
    assert!(
        warnings.contains("50 of the 90 line files were not read"),
        "{warnings}"
    );
    assert_eq!(lines.data.resources_read, 40);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_dataset_within_the_cap_is_read_whole_and_says_nothing_about_the_cap() {
    let dataset = taxi_dataset(9);
    let (client, seen) = portal(move |action, _| match action {
        "package_show" => (200, dataset.clone()),
        _ => ok(
            r#"{"fields":[{"id":"_id","type":"int"},{"id":"Sfax Tunis","type":"text"}],"records":[],"total":0}"#,
        ),
    })
    .await;
    let lines = find_taxi_lines(&client, &fan_out_cache(), &taxi_args())
        .await
        .expect("lines");
    assert_eq!(seen.total(), 1 + 9);
    assert!(
        !lines.warnings.join("\n").contains("were not read"),
        "{:?}",
        lines.warnings
    );
}
