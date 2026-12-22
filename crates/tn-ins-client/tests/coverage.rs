//! The optional arguments and fields added by #504, driven through the tools over a portal
//! served from a local socket. No portal is contacted. Which fixtures are recorded and which
//! are hand-built is in `fixtures/ins/README.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tn_cache::{Cache, policy::presets};
use tn_ins_client::{InsClient, InsMcpServer};
use tn_mcp_common::ToolErrorKind;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

const STRUCTURE: &str = include_str!("../../../fixtures/ins/get_structure.xml");
const INDICATORS: &str = include_str!("../../../fixtures/ins/dimension_indicators_sample.xml");
const REGIONS: &str = include_str!("../../../fixtures/ins/dimension_regions.xml");
const UNITS: &str = include_str!("../../../fixtures/ins/dimension_units.xml");
const ANNUAL: &str = include_str!("../../../fixtures/ins/getdata_series.xml");
const QUARTERLY: &str = include_str!("../../../fixtures/ins/getdata_quarterly_handbuilt.xml");
const EMPTY: &str = include_str!("../../../fixtures/ins/getdata_empty.xml");
const BORDERS: &str = include_str!("../../../fixtures/ins/getdataborders_range.xml");

/// The one indicator of the recorded series.
const SAU: &str = "27523489";

/// A server over a local portal, and every request it received as `(operation, body)`.
struct Portal {
    server: InsMcpServer,
    seen: Arc<Mutex<Vec<(String, String)>>>,
}

impl Portal {
    fn bodies(&self, operation: &str) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|(asked, _)| asked == operation)
            .map(|(_, body)| body.clone())
            .collect()
    }

    fn operations(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(asked, _)| asked.clone())
            .collect()
    }
}

/// The recorded catalogue and dictionaries, with these answers to the two data operations.
async fn portal(data: impl Into<String>, borders: impl Into<String>) -> Portal {
    let (data, borders) = (data.into(), borders.into());
    serving(move |operation, body| match operation {
        "GetStructure" => STRUCTURE.to_owned(),
        "GetData" => data.clone(),
        "GetDataBorders" => borders.clone(),
        _ if body.contains(">UNITS<") => UNITS.to_owned(),
        _ if body.contains("RDS_DICT_REGIONS_NSO") => REGIONS.to_owned(),
        _ => INDICATORS.to_owned(),
    })
    .await
}

async fn serving(answer: impl Fn(&str, &str) -> String + Send + 'static) -> Portal {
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
            kept.lock().unwrap().push((operation.clone(), body.clone()));
            let payload = answer(&operation, &body);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                payload.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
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
    Portal {
        server: InsMcpServer::over(
            InsClient::over(http, base),
            Cache::in_memory(presets::ins_catalogue()),
        ),
        seen,
    }
}

fn args<T: serde::de::DeserializeOwned>(value: Value) -> Parameters<T> {
    Parameters(serde_json::from_value(value).expect("arguments"))
}

/// A `GetData` answer holding one value for each period.
fn series(periods: &[&str]) -> String {
    let sets: String = periods
        .iter()
        .map(|period| {
            format!(
                "<Set Period=\"{period}\" UNITS=\"1\" RDS_DICT_INDICATORS_NSO=\"{SAU}\" \
                 RDS_DICT_REGIONS_NSO=\"0\">1.0</Set>"
            )
        })
        .collect();
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><Series State=\"Success\">{sets}</Series>")
}

/// The whole answer of one `get_ins_observations` call, as a client reads it.
async fn observations(portal: &Portal, arguments: Value) -> Value {
    let answer = portal
        .server
        .get_ins_observations(args(arguments))
        .await
        .expect("an answer")
        .0;
    serde_json::to_value(answer).expect("serialises")
}

fn periods(answer: &Value) -> Vec<String> {
    answer["data"]["series"]
        .as_array()
        .expect("series")
        .iter()
        .flat_map(|line| line["points"].as_array().expect("points"))
        .map(|point| point["period"].as_str().expect("period").to_owned())
        .collect()
}

fn said(answer: &Value, words: &str) -> bool {
    answer["caveats"]
        .as_array()
        .expect("caveats")
        .iter()
        .any(|caveat| {
            caveat["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains(words))
        })
}

fn declares_period_as_transformed(answer: &Value) -> bool {
    answer["field_classes"].as_array().is_some_and(|classes| {
        classes
            .iter()
            .any(|class| class["path"] == "series[].points[].period")
    })
}

// ------------------------------------------------------------------ frequency (A, B)

#[tokio::test]
async fn a_quarterly_window_sends_no_period_and_applies_the_years_here() {
    let portal = portal(QUARTERLY, BORDERS).await;

    let answer = observations(
        &portal,
        json!({
            "indicators": [SAU],
            "frequency": "quarterly",
            "from_year": "2016",
            "to_year": "2016"
        }),
    )
    .await;

    let sent = portal.bodies("GetData");
    assert_eq!(sent.len(), 1);
    assert!(!sent[0].contains("<Period"), "{}", sent[0]);
    assert_eq!(periods(&answer), ["2016-Q1", "2016-Q2"]);
    assert_eq!(answer["data"]["count"], 2);
    assert_eq!(answer["data"]["frequencies"], json!(["quarterly"]));
    assert_eq!(answer["data"]["series"][0]["frequency"], "quarterly");
    assert!(said(&answer, "applied by this server, not by INS"));
    assert!(!said(&answer, "outside what was asked"));
    assert!(declares_period_as_transformed(&answer));
}

#[tokio::test]
async fn annual_and_monthly_send_the_request_they_sent_before() {
    for frequency in ["annual", "monthly"] {
        let portal = portal(ANNUAL, BORDERS).await;
        observations(
            &portal,
            json!({
                "indicators": [SAU],
                "region": "0",
                "frequency": frequency,
                "from_year": "2000",
                "to_year": "2014"
            }),
        )
        .await;
        assert_eq!(
            portal.bodies("GetData"),
            [include_str!("../../../fixtures/ins/getdata_series.request.xml").trim()],
            "{frequency}"
        );
    }
}

#[tokio::test]
async fn a_mixed_answer_names_its_grains_and_a_frequency_keeps_one() {
    let mixed = series(&["YEARS:2015", "MONTHS:2.2015", "QUARTERS:1.2015"]);
    let portal = portal(mixed, BORDERS).await;

    let all = observations(&portal, json!({ "indicators": [SAU] })).await;
    assert_eq!(
        all["data"]["frequencies"],
        json!(["annual", "quarterly", "monthly"])
    );
    assert!(said(
        &all,
        "more than one grain: annual, quarterly, monthly"
    ));
    assert!(said(&all, "`frequency`"));

    let annual = observations(
        &portal,
        json!({ "indicators": [SAU], "frequency": "annual" }),
    )
    .await;
    assert_eq!(periods(&annual), ["2015"]);
    assert_eq!(annual["data"]["count"], 1);
    assert_eq!(annual["data"]["frequencies"], json!(["annual"]));
    assert!(!said(&annual, "more than one grain"));
    assert!(!declares_period_as_transformed(&annual));
}

#[tokio::test]
async fn a_grain_no_value_has_is_said_with_the_grains_there_are() {
    let portal = portal(ANNUAL, BORDERS).await;

    let answer = observations(
        &portal,
        json!({ "indicators": [SAU], "frequency": "monthly" }),
    )
    .await;

    assert_eq!(answer["data"]["count"], 0);
    assert_eq!(answer["data"]["series"], json!([]));
    assert_eq!(answer["data"]["outcome"]["outcome"], "data");
    assert!(said(&answer, "none is monthly; their grains: annual"));
    assert!(portal.bodies("GetDataBorders").is_empty());
}

#[tokio::test]
async fn quarters_outside_the_years_are_reported_as_outside_the_range() {
    let portal = portal(QUARTERLY, BORDERS).await;

    let answer = observations(
        &portal,
        json!({
            "indicators": [SAU],
            "frequency": "quarterly",
            "from_year": "2001",
            "to_year": "2002"
        }),
    )
    .await;

    assert_eq!(
        answer["data"]["outcome"],
        json!({ "outcome": "outside_range", "available_from": 2015, "available_to": 2016 })
    );
    assert!(said(&answer, "quarterly values from 2015 to 2016"));
}

#[tokio::test]
async fn an_empty_answer_to_a_quarterly_request_is_not_called_outside_years_it_overlaps() {
    let portal = portal(EMPTY, BORDERS).await;

    let answer = observations(
        &portal,
        json!({
            "indicators": [SAU],
            "frequency": "quarterly",
            "from_year": "2010",
            "to_year": "2012"
        }),
    )
    .await;

    // The recorded borders run 2000 to 2014, which covers the years asked for.
    assert_eq!(answer["data"]["outcome"]["outcome"], "data");
    assert_eq!(answer["data"]["count"], 0);
    assert!(!said(&answer, "does not overlap"));
    assert!(said(&answer, "from 2000 to 2014"));
    assert!(said(&answer, "does not show whether quarters exist"));
}

#[tokio::test]
async fn an_empty_answer_to_a_quarterly_request_without_years_is_explained() {
    let portal = portal(EMPTY, BORDERS).await;

    let answer = observations(
        &portal,
        json!({ "indicators": [SAU], "frequency": "quarterly" }),
    )
    .await;

    // No years were asked for, so nothing can be outside them.
    assert_eq!(answer["data"]["outcome"]["outcome"], "data");
    assert!(!said(&answer, "does not overlap"));
    assert!(said(&answer, "does not show whether quarters exist"));
}

#[tokio::test]
async fn an_empty_answer_to_a_request_without_years_does_not_speak_of_years_requested() {
    let portal = portal(EMPTY, BORDERS).await;

    let answer = observations(&portal, json!({ "indicators": [SAU] })).await;

    // The outcome keeps the range INS reports. The sentence must not say the range
    // misses years nobody asked for.
    assert_eq!(answer["data"]["outcome"]["outcome"], "outside_range");
    assert!(!said(&answer, "the years requested"));
    assert!(said(&answer, "INS returned no value for this request"));
    assert!(said(&answer, "from 2000 to 2014"));
}

#[tokio::test]
async fn years_in_a_gap_between_quarters_get_the_range_around_the_gap() {
    let portal = portal(series(&["QUARTERS:1.2010", "QUARTERS:1.2020"]), BORDERS).await;

    let answer = observations(
        &portal,
        json!({
            "indicators": [SAU],
            "frequency": "quarterly",
            "from_year": "2015",
            "to_year": "2015"
        }),
    )
    .await;

    assert_eq!(
        answer["data"]["outcome"],
        json!({ "outcome": "outside_range", "available_from": 2010, "available_to": 2020 })
    );
    assert!(said(&answer, "none in the years requested"));
}

#[tokio::test]
async fn a_quarter_with_no_year_is_left_out_of_a_window_and_counted() {
    let portal = portal(series(&["QUARTERS:soon", "QUARTERS:2.2016"]), BORDERS).await;

    let answer = observations(
        &portal,
        json!({
            "indicators": [SAU],
            "frequency": "quarterly",
            "from_year": "2016",
            "to_year": "2016"
        }),
    )
    .await;

    assert_eq!(periods(&answer), ["2016-Q2"]);
    assert!(said(
        &answer,
        "1 quarterly values carried a period that gives no year"
    ));
}

#[tokio::test]
async fn an_unknown_frequency_is_refused_with_the_three_values_and_nothing_is_sent() {
    let portal = portal(ANNUAL, BORDERS).await;

    let Err(refused) = portal
        .server
        .get_ins_observations(args(json!({ "indicators": [SAU], "frequency": "weekly" })))
        .await
    else {
        panic!("`weekly` is not a grain");
    };

    assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments);
    for value in ["annual", "quarterly", "monthly", "weekly"] {
        assert!(refused.message().contains(value), "{}", refused.message());
    }
    assert!(portal.operations().is_empty());
}

// ------------------------------------------------------------------ declared years (C)

#[tokio::test]
async fn the_cubes_carry_the_years_they_declare_and_only_when_both_are_there() {
    let structure = "<?xml version=\"1.0\" encoding=\"utf-8\"?><Structure Status=\"Success\">\
        <Sources><Source Id=\"C_A\" Key=\"1\" Name=\"A\"><Period><StartYear>1990</StartYear>\
        <FinishYear>2050</FinishYear></Period></Source><Source Id=\"C_B\" Key=\"2\" Name=\"B\">\
        <Period><StartYear>2001</StartYear></Period></Source><Source Id=\"C_C\" Key=\"3\" \
        Name=\"C\"><Period><StartYear>0</StartYear><FinishYear>0</FinishYear></Period></Source>\
        </Sources></Structure>";
    let portal = serving(move |_, _| structure.to_owned()).await;

    let listed = portal.server.list_ins_cubes().await.expect("cubes").0;
    let listed = serde_json::to_value(listed).expect("serialises");
    let cubes = listed["data"]["cubes"].as_array().expect("cubes");
    assert_eq!(
        cubes[0]["declared_period"],
        json!({ "start_year": 1990, "finish_year": 2050 })
    );
    assert!(cubes[1].get("declared_period").is_none());
    assert!(cubes[2].get("declared_period").is_none());

    let described = portal
        .server
        .describe_ins_cube(args(json!({ "cube": "C_A" })))
        .await
        .expect("the cube")
        .0;
    assert_eq!(
        described.data.declared_period.map(|p| p.finish_year),
        Some(2050)
    );
}

// ------------------------------------------------------------------ the generic search (D)

#[tokio::test]
async fn search_matches_a_description_after_every_name_and_id() {
    let structure = "<?xml version=\"1.0\" encoding=\"utf-8\"?><Structure Status=\"Success\">\
        <Sources><Source Id=\"C_A\" Key=\"1\" Name=\"Autre\"><Description>Les prix à la \
        consommation</Description></Source><Source Id=\"C_B\" Key=\"2\" Name=\"Consommation\">\
        </Source><Source Id=\"C_C\" Key=\"3\" Name=\"Emploi\"></Source></Sources></Structure>";
    let portal = serving(move |_, _| structure.to_owned()).await;
    let ids = |query: &str| {
        let query = query.to_owned();
        let server = &portal.server;
        async move {
            server
                .search(args(json!({ "query": query })))
                .await
                .expect("hits")
                .0
                .results
                .into_iter()
                .map(|hit| hit.id)
                .collect::<Vec<_>>()
        }
    };

    assert_eq!(ids("consommation").await, ["ins:cube:C_B", "ins:cube:C_A"]);
    // Accents are ignored in a description as in a name.
    assert_eq!(ids("prix a la").await, ["ins:cube:C_A"]);
    assert_eq!(ids("c_c").await, ["ins:cube:C_C"]);
    assert!(ids("agriculture").await.is_empty());
}

// ------------------------------------------------------------------ browsing (E)

async fn indicators(portal: &Portal, arguments: Value) -> Value {
    let answer = portal
        .server
        .search_ins_indicators(args(arguments))
        .await
        .expect("an answer")
        .0;
    serde_json::to_value(answer).expect("serialises")
}

fn matches(answer: &Value) -> &Vec<Value> {
    answer["data"]["matches"].as_array().expect("matches")
}

#[tokio::test]
async fn parent_root_lists_the_top_level_and_a_key_lists_its_children_in_order() {
    let portal = portal(EMPTY, BORDERS).await;
    let region = |parent: &str| json!({ "dimension": "RDS_DICT_REGIONS_NSO", "parent": parent });

    let top = indicators(&portal, region("root")).await;
    assert_eq!(matches(&top).len(), 1);
    assert_eq!(matches(&top)[0]["key"], "0");
    assert_eq!(matches(&top)[0]["name"], "Tunisie");
    // The recorded root carries a formula.
    assert_eq!(matches(&top)[0]["aggregate"], true);
    let children = matches(&top)[0]["children"].as_u64().expect("a count");
    assert!(children > 1);

    let below = indicators(&portal, region("0")).await;
    assert_eq!(below["data"]["total_matched"], children);
    assert_eq!(matches(&below)[0]["name"], "District de Tunis");
    assert!(
        matches(&below)[0]["path"]
            .as_str()
            .is_some_and(|path| path == "Tunisie > District de Tunis"),
        "{}",
        matches(&below)[0]["path"]
    );
}

#[tokio::test]
async fn a_leaf_has_no_children_and_the_answer_says_so() {
    let portal = portal(EMPTY, BORDERS).await;

    let found = indicators(
        &portal,
        json!({ "query": "Superficie agricole utilisée totale" }),
    )
    .await;
    let leaf = matches(&found)
        .iter()
        .find(|hit| hit["key"] == SAU)
        .expect("the recorded indicator");
    assert_eq!(leaf["children"], 0);
    assert_eq!(leaf["aggregate"], false);

    let none = indicators(&portal, json!({ "parent": SAU })).await;
    assert!(matches(&none).is_empty());
    assert!(said(&none, "has no children"));
}

#[tokio::test]
async fn a_query_with_a_parent_searches_only_below_it() {
    let portal = portal(EMPTY, BORDERS).await;

    let everywhere = indicators(&portal, json!({ "query": "superficie", "limit": 50 })).await;
    let below = indicators(
        &portal,
        json!({ "query": "superficie", "parent": "27523439", "limit": 50 }),
    )
    .await;

    let total = |answer: &Value| answer["data"]["total_matched"].as_u64().expect("a count");
    assert!(total(&below) > 0 && total(&below) < total(&everywhere));
    assert!(matches(&below).iter().all(|hit| {
        hit["path"]
            .as_str()
            .is_some_and(|path| path.starts_with("Agriculture > Données structurelles > "))
    }));
}

#[tokio::test]
async fn a_long_list_of_children_is_cut_at_the_limit_and_says_so() {
    let portal = portal(EMPTY, BORDERS).await;

    let top = indicators(
        &portal,
        json!({ "dimension": "RDS_DICT_REGIONS_NSO", "parent": "0", "limit": 2 }),
    )
    .await;

    assert_eq!(matches(&top).len(), 2);
    assert_eq!(matches(&top)[0]["name"], "District de Tunis");
    assert!(top["data"]["total_matched"].as_u64().expect("a count") > 2);
    assert!(
        top["caveats"]
            .as_array()
            .expect("caveats")
            .iter()
            .any(|caveat| caveat["caveat"] == "truncated"),
        "{}",
        top["caveats"]
    );
}

#[tokio::test]
async fn neither_query_nor_parent_is_refused_and_so_is_an_unknown_parent() {
    let portal = portal(EMPTY, BORDERS).await;

    let Err(neither) = portal.server.search_ins_indicators(args(json!({}))).await else {
        panic!("nothing was asked for");
    };
    assert_eq!(neither.kind(), ToolErrorKind::InvalidArguments);
    assert!(neither.message().contains("`query`") && neither.message().contains("`parent`"));
    assert!(portal.operations().is_empty());

    let Err(unknown) = portal
        .server
        .search_ins_indicators(args(json!({ "parent": "1" })))
        .await
    else {
        panic!("no indicator has the key 1");
    };
    assert_eq!(unknown.kind(), ToolErrorKind::NotFound);
    assert!(unknown.message().contains("no element `1`"));
}

// ------------------------------------------------------------------ availability (F)

#[tokio::test]
async fn availability_only_asks_the_borders_and_nothing_else_after_the_catalogue() {
    let portal = portal(ANNUAL, BORDERS).await;

    let answer = observations(
        &portal,
        json!({ "indicators": [SAU], "region": "0", "availability_only": true }),
    )
    .await;

    assert_eq!(portal.operations(), ["GetStructure", "GetDataBorders"]);
    assert_eq!(
        portal.bodies("GetDataBorders"),
        [include_str!("../../../fixtures/ins/getdataborders_range.request.xml").trim()]
    );
    assert_eq!(answer["data"]["outcome"]["outcome"], "data");
    assert_eq!(
        answer["data"]["available_years"],
        json!({ "first_year": 2000, "last_year": 2014 })
    );
    assert_eq!(answer["data"]["series"], json!([]));
    assert_eq!(answer["data"]["count"], 0);
    assert!(said(&answer, "no values were read"));
    assert!(said(&answer, "for all the requested keys together"));
    assert!(said(&answer, "not checked against the dictionary"));
}

#[tokio::test]
async fn availability_only_tells_no_range_and_a_missed_window_apart() {
    let none = portal(
        ANNUAL,
        include_str!("../../../fixtures/ins/getdataborders_none.xml"),
    )
    .await;
    let answer = observations(
        &none,
        json!({ "indicators": [SAU], "availability_only": true }),
    )
    .await;
    assert_eq!(answer["data"]["outcome"]["outcome"], "no_such_selection");
    assert!(answer["data"].get("available_years").is_none());
    assert!(said(&answer, "no data at any period"));

    let ranged = portal(ANNUAL, BORDERS).await;
    let answer = observations(
        &ranged,
        json!({
            "indicators": [SAU],
            "availability_only": true,
            "from_year": "2020",
            "frequency": "quarterly"
        }),
    )
    .await;
    assert_eq!(answer["data"]["outcome"]["outcome"], "outside_range");
    assert_eq!(answer["data"]["available_years"]["last_year"], 2014);
    assert!(said(&answer, "`frequency` was not applied"));
}

#[tokio::test]
async fn availability_only_checks_the_dimensions_and_the_order_of_the_years() {
    let portal = portal(ANNUAL, BORDERS).await;

    for (arguments, kind) in [
        (
            json!({ "indicators": [SAU], "availability_only": true,
                    "filters": { "NOT_A_DIMENSION": "1" } }),
            ToolErrorKind::NotFound,
        ),
        (
            json!({ "indicators": [SAU], "availability_only": true,
                    "from_year": "2010", "to_year": "2001" }),
            ToolErrorKind::InvalidArguments,
        ),
    ] {
        let Err(refused) = portal
            .server
            .get_ins_observations(args(arguments.clone()))
            .await
        else {
            panic!("{arguments}");
        };
        assert_eq!(refused.kind(), kind, "{arguments}");
    }
    assert!(portal.bodies("GetDataBorders").is_empty());
    assert!(portal.bodies("GetData").is_empty());
}

// ------------------------------------------------------------------ scale (G)

/// The scale is the `UNITS` dimension, which a series already names beside its code.
#[tokio::test]
async fn a_series_names_its_scale_beside_the_code() {
    let portal = portal(ANNUAL, BORDERS).await;

    let answer = observations(&portal, json!({ "indicators": [SAU] })).await;

    let line = &answer["data"]["series"][0];
    assert_eq!(line["coordinates"]["UNITS"], "1");
    assert_eq!(line["coordinate_labels"]["UNITS"], "Unité");
}

// ------------------------------------------------------------------ refusals (H)

#[tokio::test]
async fn a_refused_data_request_says_what_to_check_and_claims_no_reason() {
    const REFUSED_SERIES: &str =
        include_str!("../../../fixtures/ins/getdata_incorrect_request.xml");
    const REFUSED_BORDERS: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
        <Borders Status=\"IncorrectRequest\"><Start>0</Start><Finish>0</Finish></Borders>";

    // The catalogue comes from the portal here, so the recorded one is not in use.
    let portal = portal(REFUSED_SERIES, REFUSED_BORDERS).await;
    for arguments in [
        json!({ "indicators": [SAU] }),
        json!({ "indicators": [SAU], "availability_only": true }),
        json!({ "indicators": [SAU], "from_year": "2001" }),
    ] {
        let Err(refused) = portal
            .server
            .get_ins_observations(args(arguments.clone()))
            .await
        else {
            panic!("the portal refuses this: {arguments}");
        };
        assert_eq!(
            refused.kind(),
            ToolErrorKind::UpstreamRejected,
            "{arguments}"
        );
        let suggestion = refused.suggestion().expect("a suggestion");
        for named in [
            "gives no reason",
            "search_ins_indicators",
            "region key",
            "list_ins_cubes",
        ] {
            assert!(suggestion.contains(named), "{arguments}: {suggestion}");
        }
        assert_ne!(suggestion, tn_ins_client::recorded::PORTAL_STATE);
    }
}
