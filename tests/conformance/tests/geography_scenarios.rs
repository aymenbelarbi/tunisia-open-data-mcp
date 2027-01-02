//! The twelve questions that the brief for geographic data asks the programs to answer or to
//! refuse, each from start to end: a real client, over a pipe and over HTTP, and what the
//! publishers sent, recorded in `fixtures/` (#760).
//!
//! | Scenario of the brief | Test |
//! |---|---|
//! | places within a small radius of a known point | `places_within_a_small_radius` |
//! | the administrative area that holds a known point | `the_area_that_holds_a_point` |
//! | a locality found by its name | `a_locality_found_by_its_name` |
//! | cultural sites around a point | `cultural_sites_around_a_point` |
//! | transport stops around a point | `transport_stops_around_a_point` |
//! | a result from more than one source | `one_school_from_two_sources_stays_two_records` |
//! | an empty result | `nothing_found_is_said_of_the_layer_and_not_of_the_place` |
//! | a dataset that is old or out of reach | `a_silent_publisher_is_replaced_by_a_dated_copy` |
//! | a duplicate or a contradiction that is not resolved silently | `a_place_that_contradicts_its_own_record_is_marked` |
//! | an impossible point | `an_impossible_point_is_refused` |
//! | a payload of outlines over the limits | `outlines_over_the_limits_are_refused` |
//! | incomplete coverage or a cut answer | `a_cut_answer_says_where_it_goes_on`, `a_source_that_is_missing_is_named` |
//!
//! **What a name finds.** The census lists 2,082 sectors, the smallest units that have a name, and
//! the third scenario finds one. A quarter, a beach or a farm that is no unit is not found: no
//! gazetteer was built, because open data has none for Tunisia that says where its names come from
//! (`docs/05-architecture/decisions/ADR-0030-geographic-questions.md`). That an address is not
//! found either is in `docs/04-ops-reference/KNOWN-LIMITATIONS.md`.
//!
//! **Outlines from a caller.** No tool takes a shape, so the limits are those of the reader of the
//! recorded outlines.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;
#[path = "../../../crates/tn-geo-server/tests/map_services/mod.rs"]
mod map_services;

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use serde_json::{Value, json};

use common::{fixture, loopback_http, serve_routes};
use map_services::MapServices;
use tn_ckan_client::{Capabilities, CkanClient, CkanClientConfig};
use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};
use tn_geo::area::{self, AreaError};
use tn_geo::pack::{self, MAX_AREAS, MAX_CORNERS, PackError};
use tn_geo_server::GeoMcpServer;

/// A point of `fixtures/geo/scenarios.json`: latitude, longitude.
fn point(name: &str) -> (f64, f64) {
    let all: Value = serde_json::from_str(&fixture("geo/scenarios.json")).expect("the points");
    let point = &all["points"][name];
    (
        point["latitude"].as_f64().expect("a latitude"),
        point["longitude"].as_f64().expect("a longitude"),
    )
}

/// Every point was copied from a recorded file, which has a date and whose terms are registered.
#[test]
fn every_sample_point_is_in_the_file_it_names() {
    let all: Value = serde_json::from_str(&fixture("geo/scenarios.json")).expect("the points");
    let points = all["points"].as_object().expect("points");
    assert!(points.len() >= 6);
    for (name, point) in points {
        let text = |field: &str| point[field].as_str().unwrap_or_default();
        let file = std::fs::read_to_string(tn_conformance::root().join(text("recorded_in")))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for coordinate in ["latitude", "longitude"] {
            let written = point[coordinate].to_string();
            assert!(file.contains(&written), "{name}: {written}");
        }
        for stated in ["place", "publisher", "terms"] {
            assert!(!text(stated).is_empty(), "{name}: {stated}");
        }
        assert_eq!(text("recorded_on").len(), "2026-12-25".len(), "{name}");
        assert!(
            tn_mcp_common::terms::register()
                .entry(text("terms_id"))
                .is_some(),
            "{name}"
        );
    }
}

/// One call over a pipe and one over HTTP, each with a server of its own. Both must give the same
/// answer, which is returned with the text a model reads when the call is refused.
async fn ask<S>(server: impl Fn() -> S, tool: &'static str, arguments: Value) -> (Value, String)
where
    S: ServerHandler + Clone + Send + Sync + 'static,
{
    let Value::Object(arguments) = arguments else {
        panic!("arguments are an object")
    };
    let pipe = common::connect(server(), ProtocolVersion::V_2025_06_18).await;
    let (http, edge) = common::connect_over_http(server(), ProtocolVersion::V_2026_07_28).await;
    let mut answers = Vec::new();
    for client in [&pipe, &http] {
        let result = client
            .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments.clone()))
            .await
            .expect("the call is answered");
        let mut answer = result.structured_content.clone().unwrap_or(Value::Null);
        // The catalogue programs have the clock of the machine.
        if let Some(at) = answer.pointer_mut("/source/retrieved_at")
            && tool.starts_with("find_cultural") | tool.starts_with("find_transport")
        {
            *at = json!("NOW");
        }
        let text = if result.is_error == Some(true) {
            common::text_of(&result)
        } else {
            String::new()
        };
        answers.push((answer, text));
    }
    edge.abort();
    let over_http = answers.pop().expect("two answers");
    let over_pipe = answers.pop().expect("two answers");
    assert_eq!(over_pipe, over_http, "{tool}");
    over_pipe
}

/// A call that is answered.
async fn answered<S>(server: impl Fn() -> S, tool: &'static str, arguments: Value) -> Value
where
    S: ServerHandler + Clone + Send + Sync + 'static,
{
    let (answer, refusal) = ask(server, tool, arguments).await;
    assert_eq!(refusal, "", "{tool}");
    answer
}

/// One text field of every record of a list.
fn texts<'a>(answer: &'a Value, list: &str, field: &str) -> Vec<&'a str> {
    answer["data"][list]
        .as_array()
        .unwrap_or_else(|| panic!("no {list} in {answer}"))
        .iter()
        .map(|record| record[field].as_str().unwrap_or_default())
        .collect()
}

/// How far each record of a list is, as the answer gives it.
fn distances(answer: &Value, list: &str) -> Vec<f64> {
    answer["data"][list]
        .as_array()
        .expect("a list")
        .iter()
        .map(|record| record["distance_km"].as_f64().expect("a distance"))
        .collect()
}

/// A catalogue program with a stand-in for its portal that holds these tables, one recorded row in
/// each.
fn catalogue(
    name: &'static str,
    portal: PortalId,
    tables: impl Iterator<Item = (String, Value)>,
) -> impl Fn() -> CkanMcpServer {
    let routes = tables
        .map(|(id, row)| {
            let fields: Vec<Value> = row
                .as_object()
                .expect("a row")
                .keys()
                .map(|column| json!({ "id": column, "type": "text" }))
                .collect();
            let page = json!({
                "success": true,
                "result": { "fields": fields, "records": [row], "total": 1 },
            });
            let id: &'static str = Box::leak(id.into_boxed_str());
            (id, page.to_string(), "application/json")
        })
        .collect();
    let address = serve_routes(routes);
    let mut config = CkanClientConfig::new(&format!("http://{address}")).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([address.as_str()]);
    let client = CkanClient::over(
        loopback_http(&address),
        config,
        Capabilities {
            datastore: true,
            ..Capabilities::default()
        },
    );
    let registry = Arc::new(PortalRegistry::from_clients(
        [(portal, client)].into_iter().collect(),
    ));
    move || CkanMcpServer::new(name, Arc::clone(&registry))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn places_within_a_small_radius() {
    let services = MapServices::start();
    let (latitude, longitude) = point("library");
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "library", "near_latitude": latitude, "near_longitude": longitude,
                "within_km": 1 }),
    )
    .await;
    assert_eq!(
        texts(&found, "features", "name_ar"),
        [
            "المكتبة العمومية باب السويقة",
            "المكتبة العمومية الثعالبي",
            "المكتبة العمومية بالديوان",
        ]
    );
    // Measured by hand on the ellipsoid: 0 m, 480 m and 559 m.
    assert_eq!(distances(&found, "features"), [0.0, 0.48, 0.56]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_area_that_holds_a_point() {
    let (latitude, longitude) = point("bus_station");
    let found = answered(
        GeoMcpServer::new,
        "find_containing_areas",
        json!({ "latitude": latitude, "longitude": longitude }),
    )
    .await;
    // The ministry's own row puts the station in Faouar of Kébili, and its number begins with 6356.
    assert_eq!(texts(&found, "delegations", "name_fr"), ["El faouar"]);
    assert_eq!(texts(&found, "delegations", "code"), ["6356"]);
    assert_eq!(texts(&found, "governorates", "name_fr"), ["Kebili"]);
    assert_eq!(texts(&found, "delegations", "relation"), ["inside"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locality_found_by_its_name() {
    let found = answered(
        GeoMcpServer::new,
        "find_administrative_areas",
        json!({ "query": "Sidi Bou Said", "level": "sector" }),
    )
    .await;
    assert_eq!(texts(&found, "areas", "code"), ["115151"]);
    assert_eq!(
        found["data"]["areas"][0]["delegation"]["name_fr"],
        "Carthage"
    );

    // A beach is no unit of the census, and nothing is offered in its place.
    let none = answered(
        GeoMcpServer::new,
        "find_administrative_areas",
        json!({ "query": "Plage de Coco Beach" }),
    )
    .await;
    assert!(texts(&none, "areas", "code").is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cultural_sites_around_a_point() {
    let recorded: Value =
        serde_json::from_str(&fixture("ckan/openculture/first_rows_2026-12-25.json"))
            .expect("the recorded rows");
    let tables = recorded["tables"].as_object().expect("tables");
    let server = catalogue(
        "tn-openculture-mcp",
        PortalId::Openculture,
        tables
            .iter()
            .map(|(id, table)| (id.clone(), table["row"].clone())),
    );
    let (latitude, longitude) = point("museum");
    let found = answered(
        server,
        "find_cultural_sites",
        json!({ "near_latitude": latitude, "near_longitude": longitude, "within_km": 5 }),
    )
    .await;
    assert_eq!(
        texts(&found, "places", "name"),
        ["Musée archéologique de Sousse"]
    );
    assert_eq!(distances(&found, "places"), [0.0]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn transport_stops_around_a_point() {
    let recorded: Value =
        serde_json::from_str(&fixture("ckan/transport_datastore_schemas.json")).expect("the rows");
    let rows = recorded["resources"].as_array().expect("resources");
    let server = catalogue(
        "tn-transport-mcp",
        PortalId::Transport,
        rows.iter()
            .filter(|table| table["sample"].is_object())
            .map(|table| {
                let id = table["resource_id"].as_str().expect("an id").to_owned();
                (id, table["sample"].clone())
            }),
    );
    let (latitude, longitude) = point("metro");
    let found = answered(
        server,
        "find_transport_stops",
        json!({ "near_latitude": latitude, "near_longitude": longitude, "within_km": 25 }),
    )
    .await;
    // A metro stop, a bus stop and a railway station, each from a file of its own. Those of Sousse
    // and of El Faouar are farther.
    assert_eq!(
        texts(&found, "places", "name"),
        ["PLACE BARCELONE SUD", "Essabela (L 44B)  a-", "Bir El Bey"]
    );
    let sources = texts(&found, "places", "source_dataset");
    assert_eq!(
        sources
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3,
        "{sources:?}"
    );
}

/// The ministry's list and the city's own map both have this school, under the number 842412.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_school_from_two_sources_stays_two_records() {
    let services = MapServices::start();
    let (latitude, longitude) = point("school");
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "school", "near_latitude": latitude, "near_longitude": longitude,
                "within_km": 0.05 }),
    )
    .await;
    let mut records: Vec<(&str, &str, &str)> = found["data"]["features"]
        .as_array()
        .expect("features")
        .iter()
        .map(|school| {
            (
                school["source_id"].as_str().expect("a source"),
                school["name"].as_str().expect("a name"),
                school["details"]["code"].as_str().expect("a number"),
            )
        })
        .collect();
    records.sort_unstable();
    assert_eq!(
        records,
        [
            ("tn-schools", "E.P.SOUSSE TRIKYA", "10842412"),
            ("tn-sousse", "TRIKIA", "842412"),
        ]
    );
    let described = texts(&found, "sources", "id");
    assert_eq!(described, ["tn-schools", "tn-sousse"]);
    assert!(
        found["data"]["notes"]
            .to_string()
            .contains("nothing was merged"),
        "{}",
        found["data"]["notes"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_found_is_said_of_the_layer_and_not_of_the_place() {
    let services = MapServices::start();
    let (latitude, longitude) = point("bus_station");
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "library", "near_latitude": latitude, "near_longitude": longitude,
                "within_km": 5 }),
    )
    .await;
    assert!(texts(&found, "features", "layer").is_empty());
    assert_eq!(found["data"]["matched"], 0);
    // The layer was read, and the answer describes it.
    assert_eq!(texts(&found, "layers", "layer"), ["libraries"]);
    assert!(
        found["data"]["notes"]
            .to_string()
            .contains("a fact about the layers and not about the place"),
        "{}",
        found["data"]["notes"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_silent_publisher_is_replaced_by_a_dated_copy() {
    let services = MapServices::start();
    services.silence("earthquakes", 1);
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "hill_lake", "limit": 1 }),
    )
    .await;
    assert_eq!(found["source"]["route"], "copy");
    assert_eq!(found["source"]["retrieved_at"], "2026-12-25T00:00:00Z");
    assert_eq!(found["data"]["layers"][0]["read_from"], "copy");
    let caveat = found["caveats"][0]["detail"].as_str().expect("a caveat");
    assert!(
        caveat.contains("a copy of 2026-12-25") && caveat.contains("not from the publisher today"),
        "{caveat}"
    );

    // A layer without a copy is a failure that can be tried again, and no empty list.
    let (answer, refusal) = ask(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "earthquake" }),
    )
    .await;
    assert_eq!(answer, Value::Null);
    assert!(
        refusal.contains("portal_unavailable") && refusal.contains(r#""retryable":true"#),
        "{refusal}"
    );
}

/// The ministry's list gives a school of Nadhour, in Zaghouan, a position in the middle of Sousse.
/// The answer keeps the position and the name as they were published, and says that they disagree.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_that_contradicts_its_own_record_is_marked() {
    let services = MapServices::start();
    let (latitude, longitude) = point("misplaced_school");
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "school", "near_latitude": latitude, "near_longitude": longitude,
                "within_km": 1, "limit": 1 }),
    )
    .await;
    let school = &found["data"]["features"][0];
    assert_eq!(school["name"], "L.IBN CHARAF NADHOUR");
    assert_eq!(school["latitude"], latitude);
    assert_eq!(school["longitude"], longitude);
    assert!(
        school["off_governorate_km"].as_f64() > Some(40.0),
        "{school}"
    );
    assert!(
        found["data"]["notes"]
            .to_string()
            .contains("do not give it as the nearest without saying so"),
        "{}",
        found["data"]["notes"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_impossible_point_is_refused() {
    let services = MapServices::start();
    for (latitude, longitude, reason) in [
        (95.0, 10.0, "between -90 and 90"),
        (10.18, 36.8, "look exchanged"),
        (48.85, 2.35, "outside Tunisia"),
    ] {
        for (tool, arguments) in [
            (
                "find_containing_areas",
                json!({ "latitude": latitude, "longitude": longitude }),
            ),
            (
                "find_geographic_features",
                json!({ "category": "library", "near_latitude": latitude,
                        "near_longitude": longitude }),
            ),
            (
                "read_grid_values",
                json!({ "layer": "elevation", "latitude": latitude, "longitude": longitude }),
            ),
            (
                "get_geographic_evidence",
                json!({ "indicator": "elevation", "latitude": latitude, "longitude": longitude }),
            ),
            (
                "find_geographic_sources",
                json!({ "indicator": "elevation", "latitude": latitude, "longitude": longitude }),
            ),
        ] {
            let (answer, refusal) = ask(|| services.server().0, tool, arguments).await;
            assert_eq!(answer, Value::Null, "{tool}");
            assert!(
                refusal.contains("invalid_arguments") && refusal.contains(reason),
                "{tool}: {refusal}"
            );
        }
    }
    assert!(services.asked().is_empty(), "{:?}", services.asked());
}

#[test]
fn outlines_over_the_limits_are_refused() {
    let areas: String = (0..=MAX_AREAS)
        .map(|n| format!("{n:06}\t0 0 0 9 9 0\n"))
        .collect();
    assert_eq!(
        pack::read(&areas),
        Err(PackError::TooLarge {
            line: MAX_AREAS + 1
        })
    );
    // One outline with too many corners, and outlines that have too many together.
    let outline = |corners: usize| format!("0 0{} 1 0", " 0 1".repeat(corners - 2));
    let one = format!("1151\t{}", outline(area::MAX_CORNERS + 1));
    assert_eq!(
        pack::read(&one),
        Err(PackError::NotAnArea {
            line: 1,
            cause: AreaError::TooManyCorners
        })
    );
    let enough = MAX_CORNERS / area::MAX_CORNERS;
    let together: String = (0..=enough)
        .map(|n| format!("{n:06}\t{}\n", outline(area::MAX_CORNERS - 1)))
        .collect();
    assert_eq!(
        pack::read(&together),
        Err(PackError::TooLarge { line: enough + 1 })
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cut_answer_says_where_it_goes_on() {
    let services = MapServices::start();
    let first = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "library", "limit": 4 }),
    )
    .await;
    assert_eq!(texts(&first, "features", "layer").len(), 4);
    assert_eq!(first["data"]["matched"], 6);
    assert_eq!(first["data"]["next_offset"], 4);
    assert_eq!(first["data"]["next_call"]["arguments"]["offset"], 4);
    let rest = answered(
        || services.server().0,
        "find_geographic_features",
        first["data"]["next_call"]["arguments"].clone(),
    )
    .await;
    assert_eq!(texts(&rest, "features", "layer").len(), 2);
    assert_eq!(rest["data"]["next_offset"], Value::Null);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_source_that_is_missing_is_named() {
    let services = MapServices::start();
    services.silence("sousse-schools", 1);
    let found = answered(
        || services.server().0,
        "find_geographic_features",
        json!({ "category": "school", "query": "sousse", "limit": 1 }),
    )
    .await;
    assert_eq!(
        texts(&found, "layers_unavailable", "layer"),
        ["sousse-schools"]
    );
    assert!(
        found["caveats"].as_array().is_some_and(|caveats| caveats
            .iter()
            .any(|caveat| caveat["caveat"] == "partial_coverage"
                && caveat["detail"].to_string().contains("`sousse-schools`"))),
        "{}",
        found["caveats"]
    );
}
