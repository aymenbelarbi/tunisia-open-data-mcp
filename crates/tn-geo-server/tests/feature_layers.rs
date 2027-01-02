//! `find_geographic_features` over the recorded answers of the publishers (#749).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod map_services;

use std::collections::BTreeSet;
use std::sync::Arc;

use map_services::{Hands, MapServices, NOON, request};
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tn_geo_server::GeoMcpServer;
use tn_geo_server::features::FindFeaturesArgs;
use tn_http::{Relay, RelaySettings};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tn_observability::{Route, route};

async fn ask(server: &GeoMcpServer, arguments: Value) -> Result<Value, ToolFailure> {
    let args: FindFeaturesArgs = serde_json::from_value(arguments).expect("arguments");
    server
        .find_geographic_features(Parameters(args))
        .await
        .map(|answer| serde_json::to_value(answer.0).expect("an answer"))
}

async fn answer(server: &GeoMcpServer, arguments: Value) -> Value {
    ask(server, arguments.clone())
        .await
        .unwrap_or_else(|failure| panic!("{arguments}: {}", failure.message()))
}

fn texts<'a>(answer: &'a Value, list: &str, field: &str) -> Vec<&'a str> {
    answer["data"][list]
        .as_array()
        .map(|all| all.iter().filter_map(|one| one[field].as_str()).collect())
        .unwrap_or_default()
}

/// Every word the schema offers as a category.
fn categories() -> Vec<String> {
    let schema = serde_json::to_value(schemars::schema_for!(tn_geo_server::features::Category))
        .expect("a schema");
    schema["oneOf"]
        .as_array()
        .expect("the words")
        .iter()
        .map(|word| word["const"].as_str().expect("a word").to_owned())
        .collect()
}

/// Each category answers, and every record names a layer and a source that the answer describes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_category_answers_and_no_record_is_without_its_source() {
    let services = MapServices::start();
    let (server, _) = services.server();
    for category in categories() {
        let found = answer(&server, json!({ "category": category })).await;
        let data = &found["data"];
        assert!(data["matched"].as_u64() > Some(0), "{category}");
        let sources: BTreeSet<&str> = texts(&found, "sources", "id").into_iter().collect();
        let layers: BTreeSet<&str> = texts(&found, "layers", "layer").into_iter().collect();
        for feature in data["features"].as_array().expect("features") {
            assert!(
                sources.contains(feature["source_id"].as_str().expect("a source")),
                "{category}: {feature}"
            );
            assert!(
                layers.contains(feature["layer"].as_str().expect("a layer")),
                "{category}: {feature}"
            );
            assert!(feature["latitude"].is_f64() && feature["longitude"].is_f64());
        }
        for source in data["sources"].as_array().expect("sources") {
            for field in ["publisher", "terms", "attribution", "retrieved_at"] {
                assert!(
                    source[field].as_str().is_some_and(|text| !text.is_empty()),
                    "{category}: {source}"
                );
            }
        }
        // The register's entry of each source, in the envelope.
        let refs = found["source"]["terms"]["terms_refs"]
            .as_array()
            .expect("the entries of the register");
        assert_eq!(refs.len(), sources.len(), "{category}: {refs:?}");
    }
}

/// Two bodies map the same school. Both records come back, each with its own source and terms.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_place_in_two_layers_comes_twice() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let found = answer(
        &server,
        json!({ "category": "school", "near_latitude": 35.8256, "near_longitude": 10.6370,
                "within_km": 30, "limit": 200 }),
    )
    .await;
    assert_eq!(
        texts(&found, "layers", "layer"),
        ["schools", "sousse-schools"]
    );
    let from: BTreeSet<&str> = texts(&found, "features", "layer").into_iter().collect();
    assert_eq!(from, BTreeSet::from(["schools", "sousse-schools"]));
    let ids = texts(&found, "sources", "id");
    assert_eq!(ids, ["tn-schools", "tn-sousse"]);
    let terms = texts(&found, "sources", "terms");
    assert_ne!(terms[0], terms[1]);
    assert!(
        texts(&found, "features", "layer").len() as u64 >= 4
            && found["data"]["notes"]
                .to_string()
                .contains("nothing was merged"),
        "{}",
        found["data"]["notes"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layer_that_cannot_be_read_is_named_and_the_others_answer() {
    let services = MapServices::start();
    services.silence("sousse-schools", 1);
    let (server, _) = services.server();
    let found = answer(
        &server,
        json!({ "category": "school", "query": "sousse", "limit": 1 }),
    )
    .await;
    assert_eq!(texts(&found, "layers", "layer"), ["schools"]);
    assert_eq!(
        texts(&found, "layers_unavailable", "layer"),
        ["sousse-schools"]
    );
    assert!(
        found["caveats"].to_string().contains("`sousse-schools`"),
        "{}",
        found["caveats"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_category_whose_only_layer_is_silent_is_a_failure_and_not_an_empty_answer() {
    let services = MapServices::start();
    services.silence("earthquakes", 1);
    let (server, _) = services.server();
    let failure = ask(&server, json!({ "category": "earthquake" }))
        .await
        .expect_err("nothing was read");
    assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
    // It is asked again the next time: the silence may be over.
    let before = services.asked().len();
    ask(&server, json!({ "category": "earthquake" }))
        .await
        .expect_err("still nothing");
    assert!(services.asked().len() > before);
}

/// A part of a layer is missing, so the layer is: a zone that is not there would read as open sea.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layer_with_a_part_missing_is_not_shown_as_whole() {
    let services = MapServices::start();
    services.silence("maritime-zones", 3);
    let (server, _) = services.server();
    ask(&server, json!({ "category": "maritime_zone" }))
        .await
        .expect_err("one of four parts is missing");
}

/// The schools' portal does not answer here, as it does not from abroad.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dated_copy_stands_in_for_a_silent_portal_and_says_so() {
    let services = MapServices::start();
    let (server, hands) = services.server();
    let (found, trip) = route::collect(answer(
        &server,
        json!({ "category": "hill_lake", "query": "elgrib" }),
    ))
    .await;
    assert_eq!(trip.route, Some(Route::Copy));
    let data = &found["data"];
    assert_eq!(data["layers"][0]["read_from"], "copy");
    assert_eq!(data["sources"][0]["retrieved_at"], "2026-12-25");
    assert!(data["notes"].to_string().contains("a copy of 2026-12-25"));
    assert!(found["caveats"].to_string().contains("2026-12-25"));
    assert!(
        found["source"]["retrieved_at"]
            .as_str()
            .is_some_and(|at| at.starts_with("2026-12-25")),
        "{}",
        found["source"]
    );
    // The silence is remembered for ten minutes, so the next question does not wait for it.
    let asked = services.asked().len();
    answer(&server, json!({ "category": "hill_lake" })).await;
    assert_eq!(services.asked().len(), asked);
    hands.forward(11 * 60);
    answer(&server, json!({ "category": "hill_lake" })).await;
    assert_eq!(services.asked().len(), asked + 1);
}

/// Neither the publisher nor the relay answers: what has a dated copy is answered from it, and
/// what has none fails with the reason (#701).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_both_ways_closed_only_a_layer_with_a_copy_answers() {
    // Two ports that nobody listens on.
    let closed = || {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        format!("http://{}/", listener.local_addr().expect("address"))
    };
    let settings =
        RelaySettings::new(&closed(), "0123456789abcdef0123456789abcdef").expect("settings");
    let relay = Relay::for_sites(&settings, ["127.0.0.1"]).expect("relay");
    let server = GeoMcpServer::over_with_relay(
        url::Url::parse(&closed()).expect("url"),
        Some(Arc::new(relay)),
        Arc::new(Hands::at(NOON)),
    );
    // First, because the relay is left alone for a minute once it has failed.
    let failure = ask(&server, json!({ "category": "earthquake" }))
        .await
        .expect_err("no copy of it is kept");
    assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
    assert!(failure.message().contains("relay"), "{}", failure.message());
    for category in ["hill_lake", "school", "library"] {
        let asked = answer(&server, json!({ "category": category }));
        let (found, trip) = route::collect(asked).await;
        assert_eq!(trip.route, Some(Route::Copy), "{category}");
        let dated = found["data"]["sources"][0]["retrieved_at"]
            .as_str()
            .expect("a day")
            .to_owned();
        assert!(
            found["data"]["notes"]
                .to_string()
                .contains(&format!("a copy of {dated}")),
            "{category}: {}",
            found["data"]["notes"]
        );
    }
}

/// The live file wins over the copy, and a workbook is read like any other file.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_portal_that_answers_is_read_and_not_its_copy() {
    let services = MapServices::start();
    let (server, _) = services.server();
    for category in ["rainfall_station", "library"] {
        let found = answer(&server, json!({ "category": category })).await;
        assert_eq!(
            found["data"]["layers"][0]["read_from"], "publisher",
            "{category}"
        );
        assert!(!found["caveats"].to_string().contains("copy"));
    }
    let stations = answer(&server, json!({ "category": "rainfall_station" })).await;
    assert_eq!(stations["data"]["layers"][0]["records"], 125);
    // The culture ministry's site has no encryption, and the answer says it.
    let libraries = answer(&server, json!({ "category": "library" })).await;
    assert!(
        libraries["caveats"]
            .to_string()
            .contains("www.openculture.gov.tn"),
        "{}",
        libraries["caveats"]
    );
    assert!(!stations["caveats"].to_string().contains("openculture"));
}

/// ADR-0030: a publisher learns which layer was read and nothing of the question.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_point_and_the_words_asked_about_never_reach_a_publisher() {
    let services = MapServices::start();
    let (server, _) = services.server();
    for category in categories() {
        answer(
            &server,
            json!({ "category": category, "near_latitude": 36.123_456, "near_longitude": 9.654_321,
                    "within_km": 777, "query": "zaghouan", "within": "Zaghouan" }),
        )
        .await;
    }
    for asked in services.asked() {
        for secret in ["36.1", "9.65", "777", "aghouan"] {
            assert!(!asked.contains(secret), "{asked}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layer_is_asked_for_once_a_day_and_events_once_an_hour() {
    let services = MapServices::start();
    let (server, hands) = services.server();
    for (category, hours) in [("quarter", 24), ("burnt_area", 1)] {
        let before = services.asked().len();
        for _ in 0..3 {
            answer(&server, json!({ "category": category })).await;
        }
        assert_eq!(services.asked().len(), before + 1, "{category}");
        hands.forward(hours * 3_600 + 1);
        let found = answer(&server, json!({ "category": category })).await;
        assert_eq!(services.asked().len(), before + 2, "{category}");
        assert!(!found["caveats"].to_string().contains("did not answer"));
    }
}

/// Kept for a while after its time, a layer is better than none, and the answer gives its age.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layer_past_its_time_is_shown_with_its_age_when_the_publisher_is_silent() {
    let services = MapServices::start();
    let (server, hands) = services.server();
    answer(&server, json!({ "category": "earthquake" })).await;
    services.silence("earthquakes", 1);
    hands.forward(2 * 3_600);
    let found = answer(&server, json!({ "category": "earthquake" })).await;
    assert!(
        found["caveats"].to_string().contains("7200"),
        "{}",
        found["caveats"]
    );
}

/// A service that cuts its answer is asked for the rest, and a street called only "street" is
/// left out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_pages_of_a_service_are_read_to_the_end() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let found = answer(&server, json!({ "category": "street" })).await;
    let layer = &found["data"]["layers"][0];
    let first = request("sousse-streets", 1);
    assert_eq!(
        services.asked(),
        [first.clone(), format!("{first}&resultOffset=4")]
    );
    assert_eq!(
        layer["records"].as_u64().unwrap() + layer["left_out"].as_u64().unwrap(),
        6
    );
    assert!(layer["left_out"].as_u64() > Some(0), "{layer}");
    assert!(!found["caveats"].to_string().contains("more records"));
}

/// The box of the question keeps the records, `holds_point` says which zones a point is in, and
/// the list is sorted by distance.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_point_at_sea_is_in_the_zones_that_hold_it_nearest_first() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let found = answer(
        &server,
        json!({ "category": "maritime_zone", "near_latitude": 36.0, "near_longitude": 11.9,
                "within_km": 1_000 }),
    )
    .await;
    let features = found["data"]["features"].as_array().expect("features");
    assert_eq!(features.len(), 4);
    let km: Vec<f64> = features
        .iter()
        .map(|f| f["distance_km"].as_f64().expect("a distance"))
        .collect();
    assert!(km.windows(2).all(|pair| pair[0] <= pair[1]), "{km:?}");
    for feature in features {
        assert_eq!(feature["drawn_as"], "area");
        assert_eq!(feature["point_kind"], "representative");
        assert_eq!(
            feature["holds_point"],
            feature["distance_km"] == json!(0.0),
            "{feature}"
        );
    }
    let holding: Vec<&str> = features
        .iter()
        .filter(|f| f["holds_point"] == true)
        .filter_map(|f| f["details"]["kind"].as_str())
        .collect();
    assert_eq!(holding, ["200NM"], "some 90 km east of Monastir");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn within_keeps_what_is_inside_the_unit() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let all = answer(&server, json!({ "category": "rainfall_station" })).await;
    let inside = answer(
        &server,
        json!({ "category": "rainfall_station", "within": "Jendouba", "limit": 200 }),
    )
    .await;
    let data = &inside["data"];
    assert_eq!(data["within"]["code"], "22");
    assert!(data["matched"].as_u64() < all["data"]["matched"].as_u64());
    let named: Vec<&str> = data["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["details"]["governorate"].as_str())
        .collect();
    let right = named.iter().filter(|name| **name == "Jendouba").count();
    assert!(right * 10 >= named.len() * 9, "{named:?}");
    assert_eq!(
        texts(&inside, "sources", "id"),
        ["tn-rainfall-stations", "worldbank-boundaries"]
    );
    assert!(data["notes"].to_string().contains("not the legal limits"));

    let sector = ask(
        &server,
        json!({ "category": "rainfall_station", "within": "112456789" }),
    )
    .await
    .expect_err("no such unit");
    assert_eq!(sector.kind(), tn_mcp_common::ToolErrorKind::NotFound);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_and_days_narrow_the_answer() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let all = answer(&server, json!({ "category": "earthquake" })).await;
    let days = texts(&all, "features", "date");
    assert!(days.windows(2).all(|pair| pair[0] >= pair[1]), "{days:?}");
    let recent = answer(
        &server,
        json!({ "category": "earthquake", "from_date": "2026-01-01" }),
    )
    .await;
    assert!(
        texts(&recent, "features", "date")
            .iter()
            .all(|day| *day >= "2026-01-01")
    );
    assert!(recent["data"]["matched"].as_u64() < all["data"]["matched"].as_u64());
    // Accents, capitals and Arabic forms do not matter, and details are searched too.
    for query in ["TABURSUQ", "tábursuq tunisia"] {
        let found = answer(&server, json!({ "category": "earthquake", "query": query })).await;
        assert_eq!(found["data"]["matched"], 1, "{query}");
    }
    let found = answer(
        &server,
        json!({ "category": "hydrocarbon_permit", "query": "perenco" }),
    )
    .await;
    assert_eq!(texts(&found, "features", "name"), ["JEBIL"]);
    let none = answer(
        &server,
        json!({ "category": "earthquake", "query": "Oslo" }),
    )
    .await;
    assert_eq!(none["data"]["matched"], 0);
    assert!(
        none["data"]["notes"]
            .to_string()
            .contains("not about the place")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_question_is_refused_before_anybody_is_asked() {
    let services = MapServices::start();
    let (server, _) = services.server();
    for (arguments, says) in [
        (
            json!({ "category": "school", "near_latitude": 36.8 }),
            "near_longitude",
        ),
        (json!({ "category": "school", "within_km": 5 }), "within_km"),
        (
            json!({ "category": "school", "near_latitude": 36.8, "near_longitude": 10.1,
                    "within_km": 0 }),
            "within_km",
        ),
        (
            json!({ "category": "school", "near_latitude": 48.8, "near_longitude": 2.3 }),
            "Tunisia",
        ),
        (
            json!({ "category": "school", "from_date": "2026-01-01" }),
            "from_date",
        ),
        (
            json!({ "category": "earthquake", "from_date": "last week" }),
            "YYYY-MM-DD",
        ),
    ] {
        let failure = ask(&server, arguments.clone())
            .await
            .expect_err("a refusal");
        assert_eq!(
            failure.kind(),
            tn_mcp_common::ToolErrorKind::InvalidArguments,
            "{arguments}"
        );
        assert!(failure.message().contains(says), "{}", failure.message());
    }
    let nowhere = ask(
        &server,
        json!({ "category": "school", "within": "Atlantis" }),
    )
    .await
    .expect_err("no such unit");
    assert_eq!(nowhere.kind(), tn_mcp_common::ToolErrorKind::NotFound);
    assert!(services.asked().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_list_comes_in_pages() {
    let services = MapServices::start();
    let (server, _) = services.server();
    let mut names = Vec::new();
    let mut offset = json!(0);
    while offset.is_u64() {
        let page = answer(
            &server,
            json!({ "category": "rainfall_station", "limit": 50, "offset": offset }),
        )
        .await;
        names.extend(
            page["data"]["features"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["latitude"].to_string() + &f["longitude"].to_string()),
        );
        offset = page["data"]["next_offset"].clone();
    }
    assert_eq!(names.len(), 125);
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), 125);
}
