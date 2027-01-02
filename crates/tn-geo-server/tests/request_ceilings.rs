//! Each tool of the geography program, called once, against its line in
//! `tests/conformance/golden/request-ceilings.txt` (#362, #744).
//!
//! All but two answer from tables in the program, so the ceiling of each is 0. What proves it is a
//! server whose publishers are a local address that counts: they leave it at nothing. The tool
//! that reads maps is asked for each category on an empty cache, and the one that reads grids for
//! each layer at each test point, with more months or years than one call reads. None may cost
//! more than the ceiling, and the costliest costs exactly that.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod grid_publishers;
mod map_services;

use rmcp::handler::server::wrapper::Parameters;
use tn_geo_server::areas::FindAreasArgs;
use tn_geo_server::containing::ContainingArgs;
use tn_geo_server::documents::{AreaFetchArgs, AreaSearchArgs};
use tn_geo_server::layers::ListLayersArgs;

fn ceiling(tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some("tn-geo-mcp") && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for tn-geo-mcp {tool}"))
}

#[tokio::test]
async fn the_tools_over_recorded_tables_ask_nobody() {
    let services = map_services::MapServices::start();
    let (server, _) = services.server();

    let found = server
        .find_administrative_areas(Parameters(FindAreasArgs {
            query: Some("Sousse".to_owned()),
            ..FindAreasArgs::default()
        }))
        .await
        .expect("an answer");
    assert!(found.0.data.matched > 0);
    assert_eq!(ceiling("find_administrative_areas"), 0);

    let holds = server
        .find_containing_areas(Parameters(ContainingArgs {
            latitude: 36.8008,
            longitude: 10.1800,
            level: None,
        }))
        .await
        .expect("an answer");
    assert_eq!(holds.0.data.governorates.map_or(0, |found| found.len()), 1);
    assert_eq!(ceiling("find_containing_areas"), 0);

    let layers = server
        .list_geographic_layers(Parameters(ListLayersArgs::default()))
        .await
        .expect("an answer");
    assert!(!layers.0.data.layers.is_empty());
    assert_eq!(ceiling("list_geographic_layers"), 0);

    let hits = server
        .search(Parameters(AreaSearchArgs {
            query: "Sousse".to_owned(),
        }))
        .await
        .expect("an answer");
    assert_eq!(ceiling("search"), 0);
    let id = hits.0.results.first().expect("a hit").id.clone();
    let document = server
        .fetch(Parameters(AreaFetchArgs { id }))
        .await
        .expect("a document");
    assert!(document.0.text.contains("Sousse"));
    assert_eq!(ceiling("fetch"), 0);
    assert!(services.asked().is_empty(), "{:?}", services.asked());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_category_costs_more_requests_than_the_ceiling() {
    let ceiling = ceiling("find_geographic_features");
    let schema =
        serde_json::to_value(schemars::schema_for!(tn_geo_server::features::Category)).unwrap();
    let words = schema["oneOf"].as_array().expect("the categories");
    let mut most = 0;
    for word in words {
        let services = map_services::MapServices::start();
        let (server, _) = services.server();
        let args = serde_json::json!({ "category": word["const"] });
        server
            .find_geographic_features(Parameters(serde_json::from_value(args).unwrap()))
            .await
            .expect("an answer");
        let asked = services.asked().len();
        assert!(asked <= ceiling, "{} asks {asked} times", word["const"]);
        most = most.max(asked);
    }
    assert_eq!(
        most, ceiling,
        "the ceiling is higher than any category needs"
    );
}

/// A cell takes up to six requests: the head of the file, the two lists of where its blocks are,
/// and the block. A new month is a new file, so a series costs that for each of its steps. The
/// clock stands ten years on, when the yearly layers have as many years as a call reads.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_grid_costs_more_requests_than_the_ceiling() {
    let ceiling = ceiling("read_grid_values");
    let mut most = (0, String::new());
    for layer in tn_geo_server::grids::grid_ids() {
        for (place, latitude, longitude) in tn_geo_server::grids::TEST_POINTS {
            let publishers = grid_publishers::GridPublishers::start();
            publishers.repeat_the_recorded_step();
            let point = serde_json::json!({
                "layer": layer, "latitude": latitude, "longitude": longitude,
            });
            let mut series = point.clone();
            series["from"] = "1981".into();
            series["to"] = "2036".into();
            for arguments in [point, series] {
                let (server, hands) = publishers.server();
                hands.forward(10 * 365 * 86_400);
                let args = serde_json::from_value(arguments).unwrap();
                // A layer that is one map refuses a series, and then nobody was asked.
                let _ = server.read_grid_values(Parameters(args)).await;
                let asked = publishers.asked().len();
                assert!(asked <= ceiling, "{layer} at {place} asks {asked} times");
                most = most.max((asked, format!("{layer} at {place}")));
            }
        }
    }
    assert_eq!(
        most.0, ceiling,
        "the costliest is {}, below the ceiling",
        most.1
    );
}
