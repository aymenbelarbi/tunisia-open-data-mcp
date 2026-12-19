//! The INS client's call paths, over a portal served from a local socket (#276).
//!
//! Every test used to be live-only, so the paths that decide what a model is told about a
//! statistical series (annual and monthly periods, an open dimension, an empty window
//! against a selection with no data, calculated and Arabic-named elements) ran only when
//! someone reached the portal. Here `InsClient::over` posts to a local socket that answers
//! `/WebApi/{operation}` from the committed fixtures; `fixtures/ins/README.md` says which
//! are recorded and which are hand-built. No portal is contacted.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::{Arc, Mutex};

use tn_ins_client::{Frequency, InsClient, InsError, Operation, Outcome, Selection};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

const SERIES: &str = include_str!("../../../fixtures/ins/getdata_series.xml");
const SERIES_REQUEST: &str = include_str!("../../../fixtures/ins/getdata_series.request.xml");
const EMPTY: &str = include_str!("../../../fixtures/ins/getdata_empty.xml");
const BORDERS: &str = include_str!("../../../fixtures/ins/getdataborders_range.xml");
const BORDERS_NONE: &str = include_str!("../../../fixtures/ins/getdataborders_none.xml");
const INCORRECT: &str = include_str!("../../../fixtures/ins/getdata_incorrect_request.xml");
const MONTHLY: &str = include_str!("../../../fixtures/ins/getdata_monthly_handbuilt.xml");
const MONTHLY_BORDERS: &str =
    include_str!("../../../fixtures/ins/getdataborders_monthly_handbuilt.xml");
const STRATIFIED: &str = include_str!("../../../fixtures/ins/getdata_stratified_handbuilt.xml");
const REGIONS: &str = include_str!("../../../fixtures/ins/dimension_regions.xml");
const ARABIC: &str = include_str!("../../../fixtures/ins/dimension_regions_arabic_handbuilt.xml");
const STRUCTURE: &str = include_str!("../../../fixtures/ins/get_structure.xml");

/// What one request carried: the path it went to and the body it posted.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    body: String,
}

/// A portal on a local socket, answering each operation with the body `answer` gives for
/// the operation's name.
struct Fake {
    client: InsClient,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Fake {
    async fn serving(answer: impl Fn(&str) -> (&'static str, String) + Send + 'static) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let host = listener.local_addr().expect("address").to_string();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                // The whole request: headers, then as many body bytes as Content-Length says.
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
                let path = head
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or_default()
                    .to_owned();
                let operation = path.rsplit('/').next().unwrap_or_default().to_owned();
                kept.lock().unwrap().push(Seen { path, body });
                let (status, payload) = answer(&operation);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/xml; charset=utf-8\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.write_all(payload.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });

        let allowlist = tn_http::HostAllowlist::from_hosts([host.as_str()]);
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist,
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
        Self {
            client: InsClient::over(http, base),
            seen,
        }
    }

    /// One fixed body per operation.
    async fn with(bodies: Vec<(&'static str, &'static str)>) -> Self {
        Self::serving(move |operation| {
            let body = bodies
                .iter()
                .find(|(name, _)| *name == operation)
                .map_or_else(String::new, |(_, body)| (*body).to_owned());
            ("200 OK", body)
        })
        .await
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

fn indicator_in_tunisia() -> Selection {
    Selection::new("C_NSO")
        .with("RDS_DICT_INDICATORS_NSO", "27523489")
        .with("RDS_DICT_REGIONS_NSO", "0")
}

#[tokio::test]
async fn an_annual_series_is_posted_as_recorded_and_read_back_in_full() {
    let portal = Fake::with(vec![("GetData", SERIES)]).await;
    let series = portal
        .client
        .data(&indicator_in_tunisia(), Some(("2000", "2014")))
        .await
        .expect("the series");

    assert_eq!(series.len(), 15);
    let first = &series.observations[0];
    assert_eq!(first.period.frequency, Frequency::Annual);
    assert_eq!(first.period.label, "2000");
    assert_eq!(first.raw_value, "9031580.0000000000");
    assert_eq!(first.value, Some(9_031_580.0));
    assert_eq!(
        first
            .coordinates
            .get("RDS_DICT_REGIONS_NSO")
            .map(String::as_str),
        Some("0")
    );
    assert!(
        series
            .compare_with_request(&indicator_in_tunisia(), Some((2000, 2014)))
            .is_empty()
    );

    let seen = portal.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/WebApi/GetData");
    assert_eq!(
        seen[0].body, SERIES_REQUEST,
        "the request posted is the one recorded beside the response"
    );
}

#[tokio::test]
async fn an_empty_window_is_told_from_a_selection_with_no_data_by_the_borders() {
    // The same empty `<Series/>` for both; only `GetDataBorders` says which.
    let in_range = Fake::with(vec![("GetData", EMPTY), ("GetDataBorders", BORDERS)]).await;
    let selection = indicator_in_tunisia();
    let series = in_range
        .client
        .data(&selection, Some(("2020", "2024")))
        .await
        .expect("empty");
    assert!(series.is_empty());
    let borders = in_range
        .client
        .data_borders(&selection)
        .await
        .expect("borders");
    assert_eq!(
        series.interpret(&borders),
        Outcome::OutsideRange {
            available_from: 2000,
            available_to: 2014
        }
    );

    let nothing = Fake::with(vec![("GetData", EMPTY), ("GetDataBorders", BORDERS_NONE)]).await;
    let series = nothing.client.data(&selection, None).await.expect("empty");
    let borders = nothing
        .client
        .data_borders(&selection)
        .await
        .expect("borders");
    assert!(borders.is_empty());
    assert_eq!(series.interpret(&borders), Outcome::NoSuchSelection);
}

#[tokio::test]
async fn a_monthly_series_keeps_its_months_and_its_borders_their_written_form() {
    let portal = Fake::with(vec![
        ("GetData", MONTHLY),
        ("GetDataBorders", MONTHLY_BORDERS),
    ])
    .await;
    let selection = indicator_in_tunisia();
    let series = portal
        .client
        .data(&selection, Some(("2.2019", "2.2020")))
        .await
        .expect("monthly");
    assert_eq!(series.len(), 6);
    assert!(
        series
            .observations
            .iter()
            .all(|o| o.period.frequency == Frequency::Monthly),
        "{:?}",
        series.observations
    );
    let labels: Vec<&str> = series
        .observations
        .iter()
        .map(|o| o.period.label.as_str())
        .collect();
    assert!(
        labels.contains(&"12.2019") && labels.contains(&"2.2020"),
        "{labels:?}"
    );
    assert_eq!(series.observations[0].raw_value, "101.2000000000");

    let borders = portal
        .client
        .data_borders(&selection)
        .await
        .expect("borders");
    assert!(borders.start_raw.contains('.'), "{borders:?}");
    assert_eq!(borders.start, i64::from(2019));
    let sent = portal.seen();
    assert!(
        sent[0].body.contains("2.2019") && sent[0].body.contains("2.2020"),
        "{}",
        sent[0].body
    );
}

#[tokio::test]
async fn a_cube_stratified_by_a_dimension_the_request_left_open_answers_one_series_per_element() {
    let portal = Fake::with(vec![("GetData", STRATIFIED)]).await;
    let selection = indicator_in_tunisia();
    let series = portal
        .client
        .data(&selection, Some(("2019", "2020")))
        .await
        .expect("stratified");

    assert_eq!(series.len(), 4);
    assert!(
        series.dimensions().contains(&"RDS_DICT_SEX_NSO"),
        "{:?}",
        series.dimensions()
    );
    let mut cells: Vec<(String, String, f64)> = series
        .observations
        .iter()
        .map(|o| {
            (
                o.period.label.clone(),
                o.coordinates["RDS_DICT_SEX_NSO"].clone(),
                o.value.expect("a number"),
            )
        })
        .collect();
    cells.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    assert_eq!(cells[0], ("2019".into(), "1".into(), 5_101_200.0));
    assert_eq!(cells[3], ("2020".into(), "2".into(), 5_203_100.0));
    // The dimension the request did not constrain is not a mismatch: it is the stratum.
    assert!(
        series
            .compare_with_request(&selection, Some((2019, 2020)))
            .is_empty(),
        "an open dimension is not a response outside the request"
    );
    // A request that did constrain it, and got the other element back, is one.
    let only_women = selection.clone().with("RDS_DICT_SEX_NSO", "2");
    let mismatch = series.compare_with_request(&only_women, Some((2019, 2020)));
    assert_eq!(mismatch.observations, 2);
    assert!(mismatch.unexpected["RDS_DICT_SEX_NSO"].contains("1"));
}

#[tokio::test]
async fn a_calculated_node_is_a_heading_that_can_still_be_found_by_name_and_key() {
    let portal = Fake::with(vec![("GetDimensionElements", REGIONS)]).await;
    let regions = portal
        .client
        .dimension_elements("C_NSO", "RDS_DICT_REGIONS_NSO")
        .await
        .expect("the region tree");

    // The root, "Tunisie", and the macro-regions carry an `ISCALCULATED` formula: their
    // numbers are computed from the governorates beneath them, and they have children.
    let root = regions.by_key("0").expect("the root, by key");
    assert_eq!(root.name, "Tunisie");
    assert!(!root.children.is_empty());
    assert!(!root.is_measurable(), "a node with children is a heading");
    let nord_est = regions
        .resolve("Nord Est", "region")
        .expect("a calculated macro-region");
    assert_eq!(nord_est.key, "1");
    assert!(!nord_est.measurable);
    // And an ordinary leaf below it is still selectable.
    let leaf = regions
        .resolve("La Medina", "region")
        .expect("a delegation");
    assert!(leaf.path.contains("Gouvernorat de Tunis"), "{}", leaf.path);

    let seen = portal.seen();
    assert_eq!(seen[0].path, "/WebApi/GetDimensionElements");
    assert!(
        seen[0].body.contains("<SourceId>C_NSO</SourceId>")
            && seen[0]
                .body
                .contains("<DimensionId>RDS_DICT_REGIONS_NSO</DimensionId>"),
        "{}",
        seen[0].body
    );
}

#[tokio::test]
async fn arabic_names_apostrophes_and_accents_survive_byte_for_byte() {
    let portal = Fake::with(vec![("GetDimensionElements", ARABIC)]).await;
    let regions = portal
        .client
        .dimension_elements("C_NSO", "RDS_DICT_REGIONS_NSO")
        .await
        .expect("the tree");

    assert_eq!(regions.by_key("0").expect("root").name, "تونس (الجمهورية)");
    assert_eq!(
        regions.by_key("34").expect("a governorate").name,
        "ولاية سيدي بوزيد"
    );
    assert_eq!(
        regions.by_key("99").expect("accented").name,
        "Région d'Étude"
    );
    let hits = regions.search("سيدي بوزيد", 5);
    assert_eq!(hits.matches.len(), 1, "{hits:?}");
    assert_eq!(hits.matches[0].key, "34");
    assert!(
        hits.matches[0].path.starts_with("تونس"),
        "{}",
        hits.matches[0].path
    );
    // The accent folds for matching, the stored name does not change.
    assert_eq!(
        regions.search("region d'etude", 5).matches[0].name,
        "Région d'Étude"
    );
}

#[tokio::test]
async fn the_catalogue_is_posted_an_empty_query_and_parsed_into_cubes() {
    let portal = Fake::with(vec![("GetStructure", STRUCTURE)]).await;
    let catalogue = portal.client.structure().await.expect("catalogue");
    assert!(!catalogue.cubes.is_empty());
    let seen = portal.seen();
    assert_eq!(seen[0].path, "/WebApi/GetStructure");
    assert_eq!(seen[0].body, "<QueryMessage></QueryMessage>");

    // `checked_data` refuses a dimension the cube lacks before it asks for data: the portal
    // would drop the constraint and send the whole cube.
    let cube = catalogue.cubes.first().expect("a cube").id.clone();
    let wrong = Selection::new(cube).with("NOT_A_DIMENSION", "1");
    let refusal = portal
        .client
        .checked_data(&catalogue, &wrong, None)
        .await
        .expect_err("a dimension the cube does not have");
    assert!(
        matches!(
            refusal,
            InsError::NotFound { .. } | InsError::Malformed { .. }
        ),
        "{refusal:?}"
    );
    assert_eq!(portal.seen().len(), 1, "no data was asked for");
}

#[tokio::test]
async fn an_incorrect_request_answer_is_an_error_and_a_server_error_is_a_transport_error() {
    let refused = Fake::with(vec![("GetData", INCORRECT)]).await;
    let error = refused
        .client
        .data(&indicator_in_tunisia(), None)
        .await
        .expect_err("State=IncorrectRequest is not an empty series");
    assert!(
        matches!(
            error,
            InsError::NotParsed(_) | InsError::PortalStatus { .. } | InsError::Malformed { .. }
        ),
        "{error:?}"
    );

    let broken = Fake::serving(|_| ("500 Internal Server Error", "boom".to_owned())).await;
    let error = broken
        .client
        .call(Operation::GetData, "<QueryMessage/>")
        .await
        .expect_err("a server error");
    assert!(matches!(error, InsError::Http(_)), "{error:?}");
}
