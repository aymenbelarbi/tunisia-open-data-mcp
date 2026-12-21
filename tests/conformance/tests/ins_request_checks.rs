//! What INS returns is checked against what was asked (#261), and the monthly path is
//! exercised end to end on hand-built fixtures (#263).
//!
//! The Prognoz portal drops a constraint it does not understand, so the answer to a
//! request can hold coordinates or periods nobody asked for. These tests serve this
//! repository's recorded INS fixtures from a loopback upstream and change one thing at a
//! time: the region asked for, the window asked for, the dimension named, or what the
//! portal says about a dimension. Nothing here reaches a live portal.
//!
//! The method and conclusions are in `docs/05-architecture/ins-request-checks.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use serde_json::json;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

const INDICATOR: &str = "27523489";
const REGIONS: &str = "RDS_DICT_REGIONS_NSO";
const XML: &str = "text/xml; charset=utf-8";

struct Asked {
    method: String,
    path: String,
    body: String,
}

type Answer = (&'static str, &'static str, Vec<u8>);

async fn upstream(
    answer: impl Fn(&Asked) -> Answer + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    let answer = Arc::new(answer);
    let recorded_as = base.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let recorded_as = recorded_as.clone();
            let log = Arc::clone(&log);
            let answer = Arc::clone(&answer);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                let (head, body) = loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break (text[..end].to_owned(), text[end + 4..].to_owned());
                        }
                    }
                };
                let mut words = head.split_whitespace();
                let asked = Asked {
                    method: words.next().unwrap_or_default().to_owned(),
                    path: words.next().unwrap_or_default().to_owned(),
                    body,
                };
                log.lock()
                    .unwrap()
                    .push((asked.path.clone(), asked.body.clone()));
                tn_conformance::requests::record(&recorded_as, &asked.method, &asked.path);
                let (status, content_type, body) = answer(&asked);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (base, asked)
}

fn loopback_http(base: &str) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(20),
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

fn fixture(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join(path)).expect("fixture")
}

fn recorded(asked: &Asked) -> Answer {
    let operation = asked.path.rsplit('/').next().unwrap_or_default();
    let body = match operation {
        "GetStructure" => fixture("fixtures/ins/get_structure.xml"),
        "GetDimensionElements" => fixture(if asked.body.contains(REGIONS) {
            "fixtures/ins/dimension_regions.xml"
        } else if asked.body.contains(">UNITS<") {
            "fixtures/ins/dimension_units.xml"
        } else {
            "fixtures/ins/dimension_indicators_sample.xml"
        }),
        "GetData" => fixture("fixtures/ins/getdata_series.xml"),
        "GetDataBorders" => fixture("fixtures/ins/getdataborders_range.xml"),
        _ => return ("404 Not Found", XML, Vec::new()),
    };
    ("200 OK", XML, body.into_bytes())
}

async fn server_over(base: &str) -> tn_ins_client::InsMcpServer {
    let client =
        tn_ins_client::InsClient::over(loopback_http(base), url::Url::parse(base).expect("base"));
    tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    )
}

async fn observations(
    server: &tn_ins_client::InsMcpServer,
    arguments: serde_json::Value,
) -> tn_mcp_common::ResultEnvelope<tn_ins_client::ObservationResult> {
    server
        .get_ins_observations(Parameters(serde_json::from_value(arguments).expect("args")))
        .await
        .expect("the observations answer")
        .0
}

fn request_check_caveats(
    envelope: &tn_mcp_common::ResultEnvelope<tn_ins_client::ObservationResult>,
) -> Vec<String> {
    envelope
        .caveats
        .iter()
        .filter_map(|c| match c {
            tn_mcp_common::Caveat::PartialCoverage { detail }
                if detail.contains("outside what was asked") =>
            {
                Some(detail.clone())
            }
            _ => None,
        })
        .collect()
}

fn dimension_requests(asked: &Arc<Mutex<Vec<(String, String)>>>) -> usize {
    asked
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, _)| path.ends_with("GetDimensionElements"))
        .count()
}

/// A dimension id the cube does not declare is refused from the catalogue, before the
/// portal is asked for a dimension that, by its own account, does not exist.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unknown_dimension_id_is_refused_before_any_portal_request_for_it() {
    let (base, asked) = upstream(recorded).await;
    let server = server_over(&base).await;
    let failure = server
        .search_ins_indicators(Parameters(
            serde_json::from_value(json!({
                "cube": "C_NSO", "query": "population", "dimension": "NOT_A_DIMENSION"
            }))
            .expect("args"),
        ))
        .await
        .err()
        .expect("an invented dimension id is refused");
    assert!(
        failure.to_string().contains("NOT_A_DIMENSION"),
        "the refusal does not name the id: {failure}"
    );
    assert_eq!(
        dimension_requests(&asked),
        0,
        "the portal was asked for a dimension the cube does not declare"
    );
}

/// The portal answers an unknown dimension with an empty dimension and a success status.
/// That answer is not kept: when the dimension later has elements, the next call sees them
/// rather than the remembered emptiness.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_empty_dimension_answer_is_not_cached() {
    let empty = Arc::new(Mutex::new(true));
    let switch = Arc::clone(&empty);
    let (base, asked) = upstream(move |request| {
        let operation = request.path.rsplit('/').next().unwrap_or_default();
        if operation == "GetDimensionElements" && *switch.lock().unwrap() {
            let body = format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?><Dimension Status=\"Success\" \
                 Id=\"{REGIONS}\" Key=\"1\" Name=\"Régions\"><Attributes/><Elements/></Dimension>"
            );
            return ("200 OK", XML, body.into_bytes());
        }
        recorded(request)
    })
    .await;
    let server = server_over(&base).await;
    let args = || {
        Parameters(
            serde_json::from_value(json!({
                "cube": "C_NSO", "query": "Tunisie", "dimension": REGIONS
            }))
            .expect("args"),
        )
    };
    server
        .search_ins_indicators(args())
        .await
        .err()
        .expect("an empty dimension is reported");
    assert_eq!(dimension_requests(&asked), 1);

    *empty.lock().unwrap() = false;
    let answer = server
        .search_ins_indicators(args())
        .await
        .expect("the dimension now has elements and the empty answer was not kept");
    assert!(answer.0.data.dimension_size > 0);
    assert_eq!(dimension_requests(&asked), 2, "the second call did not ask");
}

/// The portal returns region 0 whatever was asked; the answer says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_region_that_was_not_asked_for_is_reported() {
    let (base, _) = upstream(recorded).await;
    let server = server_over(&base).await;
    let answer = observations(
        &server,
        json!({"cube": "C_NSO", "indicators": [INDICATOR], "region": "1"}),
    )
    .await;
    let caveats = request_check_caveats(&answer);
    assert_eq!(caveats.len(), 1, "{:?}", answer.caveats);
    assert!(
        caveats[0].contains(REGIONS) && caveats[0].contains("`0`"),
        "{}",
        caveats[0]
    );
}

/// Periods outside the requested window are reported, not passed as the requested series.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn periods_outside_the_requested_window_are_reported() {
    let (base, _) = upstream(recorded).await;
    let server = server_over(&base).await;
    let answer = observations(
        &server,
        json!({"cube": "C_NSO", "indicators": [INDICATOR], "region": "0",
               "from_year": "2005", "to_year": "2006"}),
    )
    .await;
    let caveats = request_check_caveats(&answer);
    assert_eq!(caveats.len(), 1, "{:?}", answer.caveats);
    assert!(caveats[0].contains("2000") && caveats[0].contains("period"));
}

/// An answer that matches the request carries no such caveat.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_that_matches_the_request_carries_no_request_caveat() {
    let (base, _) = upstream(recorded).await;
    let server = server_over(&base).await;
    let answer = observations(
        &server,
        json!({"cube": "C_NSO", "indicators": [INDICATOR], "region": "0",
               "from_year": "2000", "to_year": "2014"}),
    )
    .await;
    assert!(
        request_check_caveats(&answer).is_empty(),
        "{:?}",
        answer.caveats
    );
}

/// An upstream that answers `GetData` with the hand-built monthly fixture.
async fn monthly_upstream() -> String {
    let (base, _) = upstream(|asked: &Asked| {
        let operation = asked.path.rsplit('/').next().unwrap_or_default();
        if operation == "GetData" {
            return (
                "200 OK",
                XML,
                fixture("fixtures/ins/getdata_monthly_handbuilt.xml").into_bytes(),
            );
        }
        recorded(asked)
    })
    .await;
    base
}

/// A yearly window over a monthly cube returns every month of those years, and the answer
/// says so: the tool takes no month bounds. The points come back oldest first by year and
/// month.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_yearly_window_that_returned_monthly_points_says_so() {
    let base = monthly_upstream().await;
    let server = server_over(&base).await;
    let answer = observations(
        &server,
        json!({"cube": "C_NSO", "indicators": [INDICATOR], "region": "0",
               "from_year": "2019", "to_year": "2020"}),
    )
    .await;
    let periods: Vec<&str> = answer.data.series.series()[0]
        .points()
        .iter()
        .map(|p| p.period.as_str())
        .collect();
    assert_eq!(
        periods,
        ["2.2019", "3.2019", "10.2019", "12.2019", "1.2020", "2.2020"]
    );
    assert!(
        answer.caveats.iter().any(|c| matches!(
            c,
            tn_mcp_common::Caveat::PartialCoverage { detail }
                if detail.contains("monthly") && detail.contains("whole years")
        )),
        "{:?}",
        answer.caveats
    );
    assert!(
        request_check_caveats(&answer).is_empty(),
        "the months are inside the years asked for: {:?}",
        answer.caveats
    );
}

/// A month-form bound is refused with the supported form named, before any portal request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_month_bound_is_refused_naming_the_supported_form() {
    let (base, asked) = upstream(recorded).await;
    let server = server_over(&base).await;
    let failure = server
        .get_ins_observations(Parameters(
            serde_json::from_value(json!({
                "cube": "C_NSO", "indicators": [INDICATOR], "from_year": "3.2019"
            }))
            .expect("args"),
        ))
        .await
        .err()
        .expect("a month bound is refused");
    let message = failure.to_string();
    assert!(
        message.contains("3.2019") && message.contains("whole years") && message.contains("yyyy"),
        "{message}"
    );
    assert!(
        asked
            .lock()
            .unwrap()
            .iter()
            .all(|(path, _)| path.ends_with("GetStructure")),
        "the portal was asked for more than the catalogue"
    );
}

/// #363: the indicator list is capped, the cap is in the schema, and a list over it is
/// refused before the portal is asked for anything but the catalogue.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn more_indicator_keys_than_the_cap_are_refused_and_the_cap_is_in_the_schema() {
    let schema = serde_json::to_value(schemars::schema_for!(tn_ins_client::ObservationArgs))
        .expect("schema");
    let cap = schema["properties"]["indicators"]["maxItems"]
        .as_u64()
        .expect("the schema states a maxItems for `indicators`");
    assert_eq!(cap, 20);

    let (base, asked) = upstream(recorded).await;
    let server = server_over(&base).await;
    let keys: Vec<String> = (1..=cap + 1).map(|n| n.to_string()).collect();
    let failure = server
        .get_ins_observations(Parameters(
            serde_json::from_value(json!({"cube": "C_NSO", "indicators": keys})).expect("args"),
        ))
        .await
        .err()
        .expect("too many keys are refused");
    let message = failure.to_string();
    assert!(
        message.contains("21") && message.contains("20"),
        "the refusal names the count and the cap: {message}"
    );
    assert!(
        asked
            .lock()
            .unwrap()
            .iter()
            .all(|(path, _)| path.ends_with("GetStructure")),
        "the portal was asked for more than the catalogue"
    );
}

/// #262: `measurable` and the attribution line are indicator concepts. A region hit is
/// selectable although it has children, and the region dimension has no `SOURCES` to state,
/// so it says `measurable: true` and that an attribution does not apply. Both fields stay in
/// the answer: the output schema has required them since 0.7.0.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_region_hit_is_selectable_and_claims_no_missing_source() {
    let (base, _) = upstream(recorded).await;
    let server = server_over(&base).await;
    let answer = server
        .search_ins_indicators(Parameters(
            serde_json::from_value(json!({
                "cube": "C_NSO", "query": "Gouvernorat de Tunis", "dimension": REGIONS
            }))
            .expect("args"),
        ))
        .await
        .expect("a region search")
        .0;
    assert!(!answer.data.matches.is_empty());
    let text = serde_json::to_string(&answer.data).unwrap();
    assert!(!text.contains("not stated by the portal"), "{text}");
    assert!(!text.contains("\"unit\""), "{text}");
    for hit in &answer.data.matches {
        assert!(!hit.key.is_empty() && !hit.name.is_empty());
        assert!(hit.measurable, "a region key is a valid selection: {hit:?}");
        assert_eq!(
            hit.attribution,
            tn_ins_client::NO_ATTRIBUTION_OUTSIDE_INDICATORS,
            "{hit:?}"
        );
    }
}

/// The indicator dimension keeps its hit shape: `measurable` and the attribution line.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_indicator_hit_still_carries_measurable_and_its_attribution() {
    let (base, _) = upstream(recorded).await;
    let server = server_over(&base).await;
    let answer = server
        .search_ins_indicators(Parameters(
            serde_json::from_value(json!({"cube": "C_NSO", "query": "agricole"})).expect("args"),
        ))
        .await
        .expect("an indicator search")
        .0;
    assert!(!answer.data.matches.is_empty());
    // The search ranks measurable leaves first and the recorded dictionary holds headings
    // too, so both values of `measurable` are the portal's own here.
    for hit in &answer.data.matches {
        assert!(!hit.attribution.is_empty(), "{hit:?}");
        assert_ne!(
            hit.attribution,
            tn_ins_client::NO_ATTRIBUTION_OUTSIDE_INDICATORS,
            "an indicator hit carries the portal's attribution line: {hit:?}"
        );
    }
}

/// The dimensions that name an answer's coordinates are independent requests, so they are
/// made together rather than one after another (#457). Against the statistics portal, whose
/// attempts may take up to 180 seconds each, two label dimensions asked in turn cost two
/// round trips where one suffices; the per-host token bucket still spaces what is sent.
///
/// The portal here holds each label-dimension answer for 300 ms and records how many it
/// was holding at once; the indicator dimension, fetched before the data, is not counted.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_dimensions_that_name_coordinates_are_fetched_together() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let holding = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let (h, m) = (Arc::clone(&holding), Arc::clone(&most));
    let (base, asked) = upstream(move |request| {
        let operation = request.path.rsplit('/').next().unwrap_or_default();
        let labels = operation == "GetDimensionElements"
            && (request.body.contains(REGIONS) || request.body.contains(">UNITS<"));
        if labels {
            let now = h.fetch_add(1, Ordering::SeqCst) + 1;
            m.fetch_max(now, Ordering::SeqCst);
            // Blocking on purpose: the answer function is synchronous, and four workers
            // leave room for two held answers.
            std::thread::sleep(std::time::Duration::from_millis(300));
            h.fetch_sub(1, Ordering::SeqCst);
        }
        recorded(request)
    })
    .await;
    let server = server_over(&base).await;
    let started = std::time::Instant::now();
    let answer = observations(
        &server,
        json!({"cube": "C_NSO", "indicators": [INDICATOR], "region": "0"}),
    )
    .await;
    // The figure in PERFORMANCE.md: `--nocapture` prints it.
    println!("call with 300 ms label answers: {:?}", started.elapsed());
    assert!(
        answer.data.count > 0,
        "the recorded series has observations"
    );
    let label_requests = asked
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, body)| {
            path.ends_with("GetDimensionElements")
                && (body.contains(REGIONS) || body.contains(">UNITS<"))
        })
        .count();
    assert!(
        label_requests >= 2,
        "the recorded answer names {label_requests} label dimensions; the test needs two"
    );
    assert_eq!(
        most.load(Ordering::SeqCst),
        label_requests,
        "the label dimensions were asked one after another"
    );
}
