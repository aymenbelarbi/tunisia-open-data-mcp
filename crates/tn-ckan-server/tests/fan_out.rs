//! The climate, agridata and taxi fan-outs against a counting loopback portal (#160).
//!
//! Offline: the portal is a local socket, nothing here reaches a real host.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_ckan_client::{Capabilities, CkanClient, CkanClientConfig};
use tn_ckan_server::{
    DataArgs, StationArgs, TaxiArgs, fan_out_cache, find_agricultural_tables, find_taxi_lines,
    list_climate_stations,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// What the loopback portal saw.
#[derive(Default)]
struct Seen {
    /// `datastore_search` requests, by resource id.
    reads: std::sync::Mutex<Vec<String>>,
    in_flight: AtomicUsize,
    peak: AtomicUsize,
}

impl Seen {
    fn reads(&self) -> usize {
        self.reads.lock().unwrap().len()
    }
}

/// A portal: `catalogue` answers `package_search` and `package_show`; `rows` answers a
/// `datastore_search` for one resource id with `(status, result)`.
async fn portal(
    catalogue: String,
    rows: impl Fn(&str) -> (u16, String) + Send + Sync + 'static,
    delay: Duration,
) -> (CkanClient, Arc<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let seen = Arc::new(Seen::default());
    let shared = Arc::clone(&seen);
    let rows = Arc::new(rows);
    let catalogue = Arc::new(catalogue);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&shared);
            let rows = Arc::clone(&rows);
            let catalogue = Arc::clone(&catalogue);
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
                let (status, body) = if target.contains("datastore_search") {
                    let id = target
                        .split(['?', '&'])
                        .find_map(|p| p.strip_prefix("resource_id="))
                        .unwrap_or_default()
                        .to_owned();
                    let now = seen.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                    seen.peak.fetch_max(now, Ordering::SeqCst);
                    seen.reads.lock().unwrap().push(id.clone());
                    tokio::time::sleep(delay).await;
                    seen.in_flight.fetch_sub(1, Ordering::SeqCst);
                    rows(&id)
                } else {
                    (200, (*catalogue).clone())
                };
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
            // Not the rate limiter under test: the cap is.
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client");
    (
        CkanClient::over(
            http,
            config,
            Capabilities {
                datastore: true,
                ..Capabilities::default()
            },
        ),
        seen,
    )
}

fn ok(result: &str) -> (u16, String) {
    (200, format!(r#"{{"success":true,"result":{result}}}"#))
}

fn resource(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","url":"https://x.example/{id}.csv","format":"CSV","datastore_active":true,"name":"Ligne Sfax {id}"}}"#
    )
}

fn stations(n: usize) -> (String, Vec<String>) {
    let ids: Vec<String> = (0..n).map(|i| format!("res-{i:02}")).collect();
    let results: Vec<String> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                r#"{{"id":"p{i}","name":"station-climatique-{i:02}","title":"Station {i}","resources":[{}]}}"#,
                resource(id)
            )
        })
        .collect();
    (
        ok(&format!(
            r#"{{"count":{n},"results":[{}]}}"#,
            results.join(",")
        ))
        .1,
        ids,
    )
}

fn vocabulary_rows(_: &str) -> (u16, String) {
    ok(
        r#"{"fields":[{"id":"nom_fr","type":"text"},{"id":"unite","type":"text"}],"records":[{"nom_fr":"Temperature","unite":"C"}],"total":1}"#,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_identical_station_listings_make_one_set_of_vocabulary_reads_within_the_cap() {
    let (catalogue, ids) = stations(12);
    let (client, seen) = portal(catalogue, vocabulary_rows, Duration::from_millis(60)).await;
    let client = Arc::new(client);
    let cache = Arc::new(fan_out_cache());
    let calls: Vec<_> = (0..10)
        .map(|_| {
            let client = Arc::clone(&client);
            let cache = Arc::clone(&cache);
            tokio::spawn(async move {
                list_climate_stations(&client, &cache, &StationArgs { query: None })
                    .await
                    .expect("a listing")
            })
        })
        .collect();
    for call in calls {
        let listing = call.await.expect("joined");
        assert_eq!(listing.data.stations.len(), 12);
        assert!(
            listing
                .data
                .stations
                .iter()
                .all(|s| s.measurements.len() == 1)
        );
    }
    assert_eq!(seen.reads(), ids.len(), "one read per station, not ten");
    assert!(
        seen.peak.load(Ordering::SeqCst) <= 4,
        "peak in flight was {}",
        seen.peak.load(Ordering::SeqCst)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_station_that_failed_is_named_with_the_kind_of_failure() {
    let (catalogue, _) = stations(3);
    let (client, _) = portal(
        catalogue,
        |id| {
            if id == "res-01" {
                (500, r#"{"success":false}"#.to_owned())
            } else {
                vocabulary_rows(id)
            }
        },
        Duration::ZERO,
    )
    .await;
    let listing = list_climate_stations(
        &Arc::new(client),
        &fan_out_cache(),
        &StationArgs { query: None },
    )
    .await
    .expect("a listing");
    let warnings = listing.warnings.join("\n");
    assert!(warnings.contains("station-climatique-01"), "{warnings}");
    assert!(warnings.contains("Failure kinds: 1 "), "{warnings}");
    assert!(
        warnings.contains("deadline"),
        "kinds are explained: {warnings}"
    );
}

fn agri_catalogue(n: usize) -> String {
    let results: Vec<String> = (0..n)
        .map(|i| {
            format!(
                r#"{{"id":"d{i}","name":"dataset-{i:02}","title":"Production {i}","resources":[{}]}}"#,
                resource(&format!("tab-{i:02}"))
            )
        })
        .collect();
    ok(&format!(
        r#"{{"count":{n},"results":[{}]}}"#,
        results.join(",")
    ))
    .1
}

fn table_rows(_: &str) -> (u16, String) {
    ok(
        r#"{"fields":[{"id":"_id","type":"int"},{"id":"Annee","type":"text"},{"id":"Gouvernorat","type":"text"},{"id":"Production","type":"numeric"}],"records":[],"total":40}"#,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_agridata_inspection_is_single_flighted_capped_and_stops_at_the_limit() {
    let (client, seen) = portal(agri_catalogue(20), table_rows, Duration::from_millis(60)).await;
    let client = Arc::new(client);
    let cache = Arc::new(fan_out_cache());
    // Ten identical concurrent calls asking for the whole window.
    let calls: Vec<_> = (0..10)
        .map(|_| {
            let (client, cache) = (Arc::clone(&client), Arc::clone(&cache));
            tokio::spawn(async move {
                find_agricultural_tables(
                    &client,
                    &cache,
                    tn_ckan_server::CROP_PRODUCTION,
                    &DataArgs {
                        query: None,
                        limit: Some(8),
                        offset: None,
                    },
                )
                .await
                .expect("tables")
            })
        })
        .collect();
    for call in calls {
        assert_eq!(call.await.expect("joined").data.returned, 8);
    }
    // Eight tables were wanted: the reads stop there, give or take the ones in flight.
    assert!(
        seen.reads() <= 8 + 4,
        "{} schema reads for eight tables",
        seen.reads()
    );
    assert!(seen.reads() >= 8);
    assert!(seen.peak.load(Ordering::SeqCst) <= 4);
}

fn taxi_catalogue(n: usize) -> String {
    let resources: Vec<String> = (0..n).map(|i| resource(&format!("line-{i:02}"))).collect();
    ok(&format!(
        r#"{{"id":"p","name":"taxis-collectifs","title":"Taxis","resources":[{}]}}"#,
        resources.join(",")
    ))
    .1
}

fn taxi_rows(_: &str) -> (u16, String) {
    ok(
        r#"{"fields":[{"id":"_id","type":"int"},{"id":"Sfax Tunis","type":"text"}],"records":[{"_id":1,"Sfax Tunis":"Sfax - Tunis"}],"total":1}"#,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_identical_taxi_searches_make_one_set_of_reads() {
    let (client, seen) = portal(taxi_catalogue(9), taxi_rows, Duration::from_millis(60)).await;
    let client = Arc::new(client);
    let cache = Arc::new(fan_out_cache());
    let calls: Vec<_> = (0..10)
        .map(|_| {
            let (client, cache) = (Arc::clone(&client), Arc::clone(&cache));
            tokio::spawn(async move { find_lines(&client, &cache).await })
        })
        .collect();
    for call in calls {
        assert!(call.await.expect("joined").data.matched > 0);
    }
    assert_eq!(seen.reads(), 9, "one read per line resource");
    assert!(seen.peak.load(Ordering::SeqCst) <= 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_taxi_line_that_failed_is_counted_with_the_kind_of_failure() {
    let (client, _) = portal(
        taxi_catalogue(9),
        |id| {
            if id == "line-03" {
                (500, r#"{"success":false}"#.to_owned())
            } else {
                taxi_rows(id)
            }
        },
        Duration::ZERO,
    )
    .await;
    let lines = find_lines(&Arc::new(client), &fan_out_cache()).await;
    let warnings = lines.warnings.join("\n");
    assert!(
        warnings.contains("1 of the 9 resources did not answer: 1 "),
        "{warnings}"
    );
}

async fn find_lines(
    client: &Arc<CkanClient>,
    cache: &tn_ckan_server::FanOutCache,
) -> tn_mcp_common::ResultEnvelope<tn_ckan_server::TaxiLines> {
    find_taxi_lines(
        client,
        cache,
        &TaxiArgs {
            query: None,
            governorate: None,
            limit: None,
            offset: None,
        },
    )
    .await
    .expect("lines")
}
