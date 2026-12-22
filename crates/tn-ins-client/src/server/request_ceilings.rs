//! The tools of the INS program, counted: how many upstream requests one call makes (#362).
//!
//! Each tool is called once on a cold cache against a local socket that answers
//! `/WebApi/{operation}` and counts what it was asked. The count must equal the line in
//! `tests/conformance/golden/request-ceilings.txt`. `get_ins_observations` is driven to its
//! worst case: the largest cube of the recorded catalogue, every one of its dimensions in
//! the answer, a window with one bound.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use super::*;

const STRUCTURE: &str = include_str!("../../../../fixtures/ins/get_structure.xml");
const INDICATORS: &str = include_str!("../../../../fixtures/ins/dimension_indicators_sample.xml");
const BORDERS: &str = include_str!("../../../../fixtures/ins/getdataborders_range.xml");
const EMPTY: &str = include_str!("../../../../fixtures/ins/getdata_empty.xml");
const INDICATOR: &str = "27523489";

fn ceiling(tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some("tn-ins-mcp") && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for {tool}"))
}

/// A portal that answers each operation with `answer(operation, request body)` and counts
/// the operations it was asked, by name.
async fn serving(
    answer: impl Fn(&str, &str) -> String + Send + 'static,
) -> (InsMcpServer, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let host = listener.local_addr().expect("address").to_string();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut raw = Vec::new();
            let mut chunk = vec![0_u8; 16 * 1024];
            let (head, body) = loop {
                let read = socket.read(&mut chunk).await.unwrap_or(0);
                if read == 0 {
                    break (String::new(), String::new());
                }
                raw.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&raw).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let wanted = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= wanted {
                        break (head.to_owned(), body.to_owned());
                    }
                }
            };
            let operation = head
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|p| p.rsplit('/').next())
                .unwrap_or_default()
                .to_owned();
            kept.lock().unwrap().push(operation.clone());
            let payload = answer(&operation, &body);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.write_all(payload.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([host.as_str()]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(10),
            retry: tn_http::RetryPolicy::none(),
            requests_per_second: 1_000,
            burst: 1_000,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let base = url::Url::parse(&format!("http://{host}")).expect("base");
    let server = InsMcpServer::over(
        InsClient::over(http, base),
        Cache::in_memory(presets::ins_catalogue()),
    );
    (server, seen)
}

fn count(seen: &Arc<Mutex<Vec<String>>>) -> usize {
    seen.lock().unwrap().len()
}

fn reset(seen: &Arc<Mutex<Vec<String>>>) {
    seen.lock().unwrap().clear();
}

fn plain(operation: &str, _: &str) -> String {
    match operation {
        "GetStructure" => STRUCTURE.to_owned(),
        _ => INDICATORS.to_owned(),
    }
}

#[tokio::test]
async fn the_catalogue_tools_make_the_requests_the_table_states() {
    let (server, seen) = serving(plain).await;

    server.list_ins_cubes().await.expect("cubes");
    assert_eq!(count(&seen), ceiling("list_ins_cubes"));
    reset(&seen);

    // A second call is served from the held catalogue: no request.
    server.list_ins_cubes().await.expect("cubes again");
    assert_eq!(count(&seen), 0);

    let (server, seen) = serving(plain).await;
    server
        .describe_ins_cube(Parameters(CubeArgs {
            cube: "C_NSO".to_owned(),
        }))
        .await
        .expect("cube");
    assert_eq!(count(&seen), ceiling("describe_ins_cube"));

    let (server, seen) = serving(plain).await;
    server
        .search_ins_indicators(Parameters(SearchArgs {
            cube: None,
            dimension: None,
            query: Some("population".to_owned()),
            parent: None,
            limit: None,
        }))
        .await
        .expect("indicators");
    assert_eq!(count(&seen), ceiling("search_ins_indicators"));

    let (server, seen) = serving(plain).await;
    server
        .search(Parameters(DeepSearchArgs {
            query: "population".to_owned(),
        }))
        .await
        .expect("hits");
    assert_eq!(count(&seen), ceiling("search"));

    let (server, seen) = serving(plain).await;
    server
        .fetch(Parameters(DeepFetchArgs {
            id: "ins:cube:C_NSO".to_owned(),
        }))
        .await
        .expect("document");
    assert_eq!(count(&seen), ceiling("fetch"));
}

/// The recorded catalogue, parsed off the workers like every parse of portal bytes.
async fn recorded_catalogue() -> crate::catalogue::Catalogue {
    tn_mcp_common::off_the_workers_keeping("parsing the recorded catalogue", || {
        crate::catalogue::parse_structure(STRUCTURE)
    })
    .await
    .expect("a slot")
    .expect("structure")
}

/// The most dimensions any cube of the recorded catalogue declares, and that cube.
async fn widest_cube() -> (String, Vec<String>) {
    let catalogue = recorded_catalogue().await;
    let cube = catalogue
        .cubes
        .iter()
        .max_by_key(|c| c.dimensions.len())
        .expect("a cube");
    (
        cube.id.clone(),
        cube.dimensions.iter().map(|d| d.id.clone()).collect(),
    )
}

#[tokio::test]
async fn an_observation_call_reads_each_dimension_of_the_widest_cube_once() {
    let (cube, dimensions) = widest_cube().await;
    assert_eq!(dimensions.len(), 9, "the widest recorded cube");
    let indicator_dimension = {
        let catalogue = recorded_catalogue().await;
        catalogue
            .cubes
            .iter()
            .find(|c| c.id == cube)
            .and_then(|c| c.indicator_dimension())
            .map(|d| d.id.clone())
            .expect("an indicator dimension")
    };
    // One observation whose coordinates name every dimension of the cube.
    let coordinates: String = dimensions
        .iter()
        .map(|d| {
            let key = if *d == indicator_dimension {
                INDICATOR
            } else {
                "1"
            };
            format!(r#" {d}="{key}""#)
        })
        .collect();
    let series = format!(
        r#"<Series State="Success"><Set Period="YEARS:2014"{coordinates}>1.0</Set></Series>"#
    );
    let (server, seen) = serving(move |operation, _| match operation {
        "GetStructure" => STRUCTURE.to_owned(),
        "GetData" => series.clone(),
        "GetDataBorders" => BORDERS.to_owned(),
        _ => INDICATORS.to_owned(),
    })
    .await;
    let _ = server
        .get_ins_observations(Parameters(ObservationArgs {
            cube: Some(cube),
            indicators: vec![INDICATOR.to_owned()],
            region: None,
            filters: None,
            from_year: Some("2014".to_owned()),
            to_year: None,
            limit: None,
            offset: None,
            frequency: None,
            availability_only: None,
        }))
        .await;
    let asked = seen.lock().unwrap().clone();
    assert_eq!(
        asked.iter().filter(|o| *o == "GetStructure").count(),
        1,
        "{asked:?}"
    );
    assert_eq!(asked.iter().filter(|o| *o == "GetDataBorders").count(), 1);
    assert_eq!(asked.iter().filter(|o| *o == "GetData").count(), 1);
    assert_eq!(
        asked
            .iter()
            .filter(|o| *o == "GetDimensionElements")
            .count(),
        dimensions.len(),
        "one read per dimension, each once: {asked:?}"
    );
    assert_eq!(asked.len(), ceiling("get_ins_observations"), "{asked:?}");
}

#[tokio::test]
async fn twenty_indicators_are_one_data_request_and_a_twenty_first_is_refused_before_any() {
    let (server, seen) = serving(|operation, _| match operation {
        "GetStructure" => STRUCTURE.to_owned(),
        "GetData" => EMPTY.to_owned(),
        "GetDataBorders" => BORDERS.to_owned(),
        _ => INDICATORS.to_owned(),
    })
    .await;
    let many = |n: usize| ObservationArgs {
        cube: None,
        indicators: (0..n).map(|i| format!("{}", 27_523_489 + i)).collect(),
        region: None,
        filters: None,
        from_year: Some("2014".to_owned()),
        to_year: Some("2014".to_owned()),
        limit: None,
        offset: None,
        frequency: None,
        availability_only: None,
    };
    let refused = server
        .get_ins_observations(Parameters(many(MAX_INDICATORS + 1)))
        .await
        .err()
        .expect("21 indicators are refused");
    assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments);
    assert!(
        seen.lock().unwrap().iter().all(|o| o == "GetStructure"),
        "only the catalogue was read: {:?}",
        seen.lock().unwrap()
    );
    reset(&seen);

    let _ = server
        .get_ins_observations(Parameters(many(MAX_INDICATORS)))
        .await;
    let asked = seen.lock().unwrap().clone();
    assert_eq!(
        asked.iter().filter(|o| *o == "GetData").count(),
        1,
        "twenty keys, one request: {asked:?}"
    );
}
