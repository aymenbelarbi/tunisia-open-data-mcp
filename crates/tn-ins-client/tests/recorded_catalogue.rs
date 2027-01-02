//! ADR-0017: when the portal will not serve its catalogue, the one recorded on a day it
//! answered is used, and every answer built on it says so.
//!
//! The portal here is a local socket. It answers as `dataportal.ins.tn` has answered since
//! 2026-12-11: HTTP 200 and `IncorrectRequest`, whatever was asked.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use rmcp::handler::server::wrapper::Parameters;
use std::time::{Duration, Instant};

use tn_cache::{Cache, policy::presets};
use tn_ins_client::{InsClient, InsMcpServer, recorded};
use tn_mcp_common::{Caveat, ToolErrorKind};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The catalogue as the portal sent it on 2026-08-02.
const STRUCTURE: &str = include_str!("../../../fixtures/ins/get_structure.xml");

/// The answers the portal gave to every request on 2026-12-21, by operation.
fn refusal(operation: &str) -> &'static str {
    match operation {
        "GetData" => {
            r#"<?xml version="1.0"  encoding="utf-8"?><Series State="IncorrectRequest" />"#
        }
        "GetDataBorders" => {
            r#"<?xml version="1.0"  encoding="utf-8"?><Borders xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" Status="IncorrectRequest"><Start>0</Start><Finish>0</Finish></Borders>"#
        }
        "GetDimensionElements" => {
            r#"<?xml version="1.0"  encoding="utf-8"?><Dimension xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" Status="IncorrectRequest" Key="0" LastUpdated="0001-01-01T00:00:00" />"#
        }
        _ => {
            r#"<?xml version="1.0"  encoding="utf-8"?><Structure xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" Status="IncorrectRequest" />"#
        }
    }
}

fn client_for(host: &str) -> InsClient {
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([host]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(10),
            retry: tn_http::RetryPolicy::none(),
            requests_per_second: 1_000,
            burst: 1_000,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    InsClient::over(
        http,
        url::Url::parse(&format!("http://{host}")).expect("base"),
    )
}

/// How the local portal answers one request.
#[derive(Clone, Copy)]
enum Answer {
    /// HTTP 200 with this body.
    Body(&'static str),
    /// This HTTP status and an empty body.
    Status(u16),
    /// The connection is accepted and nothing is ever sent back.
    Silence,
}

/// A portal on a local socket, and the server that reads it.
struct Portal {
    server: InsMcpServer,
    asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Portal {
    /// How many requests went to `operation`.
    fn asked(&self, operation: &str) -> usize {
        self.asked
            .lock()
            .expect("the list of requests")
            .iter()
            .filter(|asked| asked.as_str() == operation)
            .count()
    }
}

/// A portal that answers each request with `answer(operation, body)`.
async fn portal(answer: fn(&str, &str) -> Answer) -> Portal {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let host = listener.local_addr().expect("address").to_string();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&asked);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let kept = std::sync::Arc::clone(&kept);
            // One task per connection, so a connection held open does not stop the next.
            tokio::spawn(async move {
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
                    .and_then(|path| path.rsplit('/').next())
                    .unwrap_or_default()
                    .to_owned();
                kept.lock()
                    .expect("the list of requests")
                    .push(operation.clone());
                let (status, payload) = match answer(&operation, &body) {
                    Answer::Body(payload) => ("200 OK".to_owned(), payload),
                    Answer::Status(status) => (format!("{status} Refused"), ""),
                    Answer::Silence => {
                        // Longer than any wait a test gives the portal.
                        tokio::time::sleep(std::time::Duration::from_secs(120)).await;
                        return;
                    }
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/xml; charset=utf-8\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    Portal {
        server: InsMcpServer::over(
            client_for(&host),
            Cache::in_memory(presets::ins_catalogue()),
        ),
        asked,
    }
}

/// A server over a portal that refuses every request, as INS did on 2026-12-21.
async fn refusing() -> Portal {
    portal(|operation, _| Answer::Body(refusal(operation))).await
}

/// A server over a port nothing listens on.
async fn server_over_silence() -> InsMcpServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let host = listener.local_addr().expect("address").to_string();
    drop(listener);
    InsMcpServer::over(
        client_for(&host),
        Cache::in_memory(presets::ins_catalogue()),
    )
}

fn recorded_caveat(caveats: &[Caveat]) -> Option<&str> {
    caveats.iter().find_map(|caveat| match caveat {
        Caveat::PartialCoverage { detail } if detail.contains("recorded from the portal") => {
            Some(detail.as_str())
        }
        _ => None,
    })
}

fn stale_seconds(caveats: &[Caveat]) -> Option<u64> {
    caveats.iter().find_map(|caveat| match caveat {
        Caveat::Stale { age_seconds } => Some(*age_seconds),
        _ => None,
    })
}

fn args<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Parameters<T> {
    Parameters(serde_json::from_value(value).expect("arguments"))
}

#[test]
fn the_shipped_catalogue_is_the_recorded_fixture_byte_for_byte() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let shipped = std::fs::read(root.join("recorded/get_structure.xml")).expect("shipped copy");
    let fixture =
        std::fs::read(root.join("../../fixtures/ins/get_structure.xml")).expect("fixture");
    assert!(
        shipped == fixture,
        "crates/tn-ins-client/recorded/get_structure.xml differs from \
         fixtures/ins/get_structure.xml. After a fresh recording, copy the fixture over the \
         shipped file and set RECORDED_ON and RECORDED_AT_UNIX in src/recorded.rs."
    );
}

#[tokio::test]
async fn a_refusing_portal_still_lists_the_cubes_and_says_where_they_came_from() {
    let server = refusing().await.server;

    let (listed, trip) = tn_observability::route::collect(server.list_ins_cubes()).await;
    let listed = listed.expect("the cubes").0;

    // The dispatcher writes this into the answer as `source.route` (ADR-0039).
    assert_eq!(trip.route, Some(tn_observability::Route::Copy));
    assert_eq!(listed.data.count, 78);
    let detail = recorded_caveat(&listed.caveats).expect("the answer names the recording");
    assert!(detail.contains("INS refused the request for its catalogue"));
    assert!(detail.contains(recorded::RECORDED_ON));
    // Dated when the portal sent it, and marked as past its window.
    assert_eq!(listed.source.retrieved_at, "2026-08-02T12:50:11Z");
    assert!(stale_seconds(&listed.caveats).is_some_and(|age| age > 86_400));
}

#[tokio::test]
async fn a_refusing_portal_still_describes_a_cube_and_says_it_cannot_be_read() {
    let server = refusing().await.server;

    let described = server
        .describe_ins_cube(args(serde_json::json!({ "cube": "C_NSO" })))
        .await
        .expect("the cube")
        .0;

    assert_eq!(described.data.id, "C_NSO");
    assert!(
        described
            .data
            .dimensions
            .iter()
            .any(|dimension| dimension.id == "RDS_DICT_INDICATORS_NSO")
    );
    assert!(
        described
            .data
            .availability
            .starts_with("Not readable right now")
    );
    assert!(recorded_caveat(&described.caveats).is_some());
}

#[tokio::test]
async fn a_silent_portal_gets_the_same_catalogue_with_its_own_words() {
    let server = server_over_silence().await;

    let listed = server.list_ins_cubes().await.expect("the cubes").0;

    assert_eq!(listed.data.count, 78);
    let detail = recorded_caveat(&listed.caveats).expect("the answer names the recording");
    assert!(detail.contains("INS did not answer the request for its catalogue"));
}

#[tokio::test]
async fn the_search_tool_finds_cubes_in_the_recorded_catalogue() {
    let server = refusing().await.server;

    let hits = server
        .search(args(serde_json::json!({ "query": "C_NSO" })))
        .await
        .expect("hits")
        .0;

    assert!(hits.results.iter().any(|hit| hit.id == "ins:cube:C_NSO"));
    // Each hit is dated by the recording, and the answer says in words which catalogue it used.
    assert!(
        hits.results
            .iter()
            .all(|hit| hit.retrieved_at == "2026-08-02T12:50:11Z")
    );
    assert_eq!(hits.source_status.len(), 1);
    assert_eq!(
        hits.source_status[0].status,
        tn_mcp_common::SourceState::Refused
    );
    assert!(
        hits.caveats
            .iter()
            .any(|caveat| caveat.tag == "partial_coverage"
                && caveat.detail.contains(recorded::RECORDED_ON))
    );
}

#[tokio::test]
async fn what_needs_the_portal_still_fails_and_says_the_portal_is_the_cause() {
    let server = refusing().await.server;

    let Err(search) = server
        .search_ins_indicators(args(serde_json::json!({ "query": "population" })))
        .await
    else {
        panic!("indicator lists are not shipped, so this cannot answer");
    };
    assert_eq!(search.kind(), ToolErrorKind::UpstreamRejected);
    assert!(search.message().contains("GetDimensionElements"));
    assert_eq!(search.suggestion(), Some(recorded::PORTAL_STATE));

    let Err(observations) = server
        .get_ins_observations(args(serde_json::json!({ "indicators": ["27523489"] })))
        .await
    else {
        panic!("observations are never shipped, so this cannot answer");
    };
    assert_eq!(observations.kind(), ToolErrorKind::UpstreamRejected);
    assert_eq!(observations.suggestion(), Some(recorded::PORTAL_STATE));
}

#[tokio::test]
async fn a_portal_that_answers_is_used_and_nothing_mentions_a_recording() {
    let server = portal(|operation, _| match operation {
        "GetStructure" => Answer::Body(STRUCTURE),
        other => Answer::Body(refusal(other)),
    })
    .await
    .server;

    let listed = server.list_ins_cubes().await.expect("the cubes").0;

    assert_eq!(listed.data.count, 78);
    assert!(recorded_caveat(&listed.caveats).is_none());
    assert!(stale_seconds(&listed.caveats).is_none());
    assert!(listed.source.retrieved_at.as_str() > "2026-12-21");

    // The catalogue came from the portal, so a refusal further on is not explained away as
    // the portal's state: it may well be the arguments.
    let Err(search) = server
        .search_ins_indicators(args(serde_json::json!({ "query": "population" })))
        .await
    else {
        panic!("the element list was refused");
    };
    assert_ne!(search.suggestion(), Some(recorded::PORTAL_STATE));
}

/// The indicator `27523489` of `C_NSO`, as the portal served it when the fixtures were recorded.
fn serving_figures_only(operation: &str, body: &str) -> Answer {
    match operation {
        "GetDimensionElements" if body.contains("RDS_DICT_INDICATORS_NSO") => Answer::Body(
            include_str!("../../../fixtures/ins/dimension_indicators_sample.xml"),
        ),
        "GetDimensionElements" if body.contains("RDS_DICT_REGIONS_NSO") => {
            Answer::Body(include_str!("../../../fixtures/ins/dimension_regions.xml"))
        }
        "GetDimensionElements" if body.contains("UNITS") => {
            Answer::Body(include_str!("../../../fixtures/ins/dimension_units.xml"))
        }
        "GetData" => Answer::Body(include_str!("../../../fixtures/ins/getdata_series.xml")),
        "GetDataBorders" => Answer::Body(include_str!(
            "../../../fixtures/ins/getdataborders_range.xml"
        )),
        other => Answer::Body(refusal(other)),
    }
}

#[tokio::test]
async fn figures_come_from_the_portal_even_when_it_refuses_its_catalogue() {
    let portal = portal(serving_figures_only).await;

    let observations = portal
        .server
        .get_ins_observations(args(serde_json::json!({
            "indicators": ["27523489"],
            "from_year": "2000",
            "to_year": "2014"
        })))
        .await
        .expect("the figures")
        .0;

    assert!(!observations.data.series.is_empty());
    // The cube and its dimensions were looked up in the recording, and the answer says so.
    assert!(recorded_caveat(&observations.caveats).is_some());
    // The figures were read in this call: dated now, and not marked as old.
    assert!(observations.source.retrieved_at.as_str() > "2026-12-21");
    assert!(stale_seconds(&observations.caveats).is_none());
    assert_eq!(portal.asked("GetData"), 1);
}

#[tokio::test]
async fn a_refusal_decided_from_the_recording_says_what_it_was_checked_against() {
    let server = refusing().await.server;

    let Err(unknown) = server
        .describe_ins_cube(args(serde_json::json!({ "cube": "C_ADDED_LAST_WEEK" })))
        .await
    else {
        panic!("the recording has no such cube");
    };
    assert_eq!(unknown.kind(), ToolErrorKind::NotFound);
    assert!(
        unknown
            .suggestion()
            .is_some_and(|suggestion| suggestion.contains(recorded::CHECKED_AGAINST_RECORDING)),
        "{:?}",
        unknown.suggestion()
    );

    let Err(fetched) = server
        .fetch(args(
            serde_json::json!({ "id": "ins:cube:C_ADDED_LAST_WEEK" }),
        ))
        .await
    else {
        panic!("the recording has no such cube");
    };
    assert!(
        fetched
            .suggestion()
            .is_some_and(|suggestion| suggestion.contains(recorded::CHECKED_AGAINST_RECORDING))
    );

    let Err(dimension) = server
        .search_ins_indicators(args(serde_json::json!({
            "query": "population",
            "dimension": "NOT_A_DIMENSION"
        })))
        .await
    else {
        panic!("the recording lists no such dimension");
    };
    assert_eq!(dimension.kind(), ToolErrorKind::InvalidArguments);
    assert!(
        dimension
            .suggestion()
            .is_some_and(|suggestion| suggestion.contains(recorded::CHECKED_AGAINST_RECORDING))
    );

    // Checked against the portal's own catalogue, the same refusal is about the argument.
    let live = portal(|operation, _| match operation {
        "GetStructure" => Answer::Body(STRUCTURE),
        other => Answer::Body(refusal(other)),
    })
    .await
    .server;
    let Err(unknown) = live
        .describe_ins_cube(args(serde_json::json!({ "cube": "C_ADDED_LAST_WEEK" })))
        .await
    else {
        panic!("the catalogue has no such cube");
    };
    assert!(
        !unknown
            .suggestion()
            .is_some_and(|suggestion| suggestion.contains("recorded"))
    );
}

#[tokio::test]
async fn the_recording_does_not_turn_away_years_it_does_not_declare() {
    let declared = tn_ins_client::parse_structure(STRUCTURE)
        .expect("the fixture parses")
        .cubes
        .into_iter()
        .find(|cube| cube.id == "C_NSO")
        .and_then(|cube| cube.declared_period)
        .expect("C_NSO declares a period");
    let after = (declared.finish_year + 50).to_string();
    let window = serde_json::json!({
        "indicators": ["27523489"],
        "from_year": after,
        "to_year": after
    });

    // The portal's own catalogue is a current claim: years it cannot overlap are refused.
    let live = portal(|operation, _| match operation {
        "GetStructure" => Answer::Body(STRUCTURE),
        other => Answer::Body(refusal(other)),
    })
    .await;
    let Err(refused) = live.server.get_ins_observations(args(window.clone())).await else {
        panic!("the window is outside the declared period");
    };
    assert_eq!(refused.kind(), ToolErrorKind::NotFound);
    assert!(refused.message().contains("declares coverage"));
    assert_eq!(live.asked("GetData"), 0);

    // The recording is months old: the portal is asked, and its answer is the one returned.
    let recorded = refusing().await;
    let Err(asked) = recorded.server.get_ins_observations(args(window)).await else {
        panic!("the portal refuses everything");
    };
    assert_eq!(asked.kind(), ToolErrorKind::UpstreamRejected);
    assert!(!asked.message().contains("declares coverage"));
    assert_eq!(asked.suggestion(), Some(recorded::PORTAL_STATE));
    assert_eq!(recorded.asked("GetData"), 1);
}

#[tokio::test]
async fn a_portal_that_answers_404_gets_the_recorded_catalogue_too() {
    let portal = portal(|_, _| Answer::Status(404)).await;

    let listed = portal.server.list_ins_cubes().await.expect("the cubes").0;

    assert_eq!(listed.data.count, 78);
    let detail = recorded_caveat(&listed.caveats).expect("the answer names the recording");
    assert!(detail.contains("INS refused the request for its catalogue"));

    // A 404 on an operation is the portal's state, never "what you asked for does not exist".
    let Err(observations) = portal
        .server
        .get_ins_observations(args(serde_json::json!({ "indicators": ["27523489"] })))
        .await
    else {
        panic!("the portal answers 404 to everything");
    };
    assert_eq!(observations.kind(), ToolErrorKind::UpstreamRejected);
    assert_eq!(observations.suggestion(), Some(recorded::PORTAL_STATE));
}

#[tokio::test]
async fn a_refusal_this_family_made_itself_does_not_use_the_recording() {
    // The portal's host is not on the allowlist, so no request leaves the program.
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts(["elsewhere.invalid"]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let server = InsMcpServer::over(
        InsClient::over(http, url::Url::parse("http://127.0.0.1:9").expect("base")),
        Cache::in_memory(presets::ins_catalogue()),
    );

    let Err(failure) = server.list_ins_cubes().await else {
        panic!("a refusal of this family's own is not the portal's state");
    };
    assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
}

#[tokio::test]
async fn the_fetch_tool_reads_a_cube_from_the_recorded_catalogue() {
    let server = refusing().await.server;

    let document = server
        .fetch(args(serde_json::json!({ "id": "ins:cube:C_NSO" })))
        .await
        .expect("the document")
        .0;

    assert_eq!(document.id, "ins:cube:C_NSO");
    assert!(
        document
            .text
            .contains("Availability: Not readable right now")
    );
    let metadata = document.metadata.expect("metadata");
    assert_eq!(metadata.retrieved_at, "2026-08-02T12:50:11Z");
    assert!(
        metadata
            .caveats
            .iter()
            .any(|caveat| caveat.contains(recorded::RECORDED_ON))
    );
}

#[tokio::test]
async fn a_failed_catalogue_request_is_remembered_for_the_calls_that_follow() {
    let portal = refusing().await;

    for _ in 0..3 {
        let listed = portal.server.list_ins_cubes().await.expect("the cubes").0;
        assert!(recorded_caveat(&listed.caveats).is_some());
    }
    portal
        .server
        .describe_ins_cube(args(serde_json::json!({ "cube": "C_NSO" })))
        .await
        .expect("the cube");

    // Four answers, one request: the portal is not asked again inside the window.
    assert_eq!(portal.asked("GetStructure"), 1);
}

#[tokio::test]
async fn a_portal_that_accepts_and_never_replies_costs_the_wait_and_no_more() {
    let portal = portal(|_, _| Answer::Silence).await;
    let server = portal
        .server
        .clone()
        .with_catalogue_patience(Duration::from_millis(300));

    let started = Instant::now();
    let listed = server.list_ins_cubes().await.expect("the cubes").0;
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the catalogue took {:?}",
        started.elapsed()
    );
    assert_eq!(listed.data.count, 78);
    let detail = recorded_caveat(&listed.caveats).expect("the answer names the recording");
    assert!(detail.contains("INS did not answer the request for its catalogue"));

    // What needs the portal fails after the same wait, and says the portal is the cause.
    let started = Instant::now();
    let Err(observations) = server
        .get_ins_observations(args(serde_json::json!({ "indicators": ["27523489"] })))
        .await
    else {
        panic!("the portal never replies");
    };
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the figures took {:?}",
        started.elapsed()
    );
    assert_eq!(observations.kind(), ToolErrorKind::PortalUnavailable);
    assert_eq!(observations.suggestion(), Some(recorded::PORTAL_STATE));
    // The second call did not ask for the catalogue again.
    assert_eq!(portal.asked("GetStructure"), 1);
}
