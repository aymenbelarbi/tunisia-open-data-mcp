//! What the geography program answers about places whose delegation is known, through a real
//! client over both transports (#746, #747).
//!
//! The unit tests of `tn-geo` check the outlines and those of `tn-geo-server` the wording. This
//! checks what reaches a client: the same answer over a pipe and over HTTP, the relation of each
//! unit to the point, and the refusals a model reads.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use serde_json::{Value, json};
use tn_geo_server::GeoMcpServer;

/// A point, what it is, and the units the answer must give: code and relation, in order.
struct Case {
    place: &'static str,
    latitude: f64,
    longitude: f64,
    near_border: bool,
    governorates: &'static [(&'static str, &'static str)],
    delegations: &'static [(&'static str, &'static str)],
}

/// Read on a map, one at a time.
const CASES: &[Case] = &[
    Case {
        place: "the Roman theatre of El Jem",
        latitude: 35.2964,
        longitude: 10.7068,
        near_border: false,
        governorates: &[("33", "inside")],
        delegations: &[("3357", "inside")],
    },
    Case {
        place: "Houmt Souk, on the island of Djerba",
        latitude: 33.8750,
        longitude: 10.8570,
        near_border: false,
        governorates: &[("52", "inside")],
        delegations: &[("5256", "inside")],
    },
    Case {
        place: "the clock tower of Tunis, 1 km from several borders",
        latitude: 36.8008,
        longitude: 10.1865,
        near_border: true,
        governorates: &[("11", "inside")],
        delegations: &[("1153", "inside")],
    },
    Case {
        place: "the sea, some 50 km east of Hammam Ghezaz",
        latitude: 36.9,
        longitude: 11.7,
        near_border: false,
        governorates: &[("15", "nearest")],
        delegations: &[("1558", "nearest")],
    },
];

async fn ask(
    client: &common::Client,
    tool: &'static str,
    arguments: Value,
) -> (bool, Value, String) {
    let Value::Object(arguments) = arguments else {
        panic!("arguments are an object")
    };
    let result = client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
        .await
        .expect("the call is answered");
    let mut answer = result.structured_content.clone().unwrap_or(Value::Null);
    if let Some(at) = answer.pointer_mut("/source/retrieved_at") {
        *at = json!("NOW");
    }
    (
        result.is_error == Some(true),
        answer,
        common::text_of(&result),
    )
}

fn units(answer: &Value, level: &str) -> Vec<(String, String)> {
    answer["data"][level]
        .as_array()
        .unwrap_or_else(|| panic!("no {level} in {answer}"))
        .iter()
        .map(|unit| {
            (
                unit["code"].as_str().expect("a code").to_owned(),
                unit["relation"].as_str().expect("a relation").to_owned(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn known_places_get_the_same_answer_over_both_transports() {
    let pipe = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let (http, edge) =
        common::connect_over_http(GeoMcpServer::new(), ProtocolVersion::V_2026_07_28).await;
    for case in CASES {
        let point = json!({ "latitude": case.latitude, "longitude": case.longitude });
        let (failed, answer, text) = ask(&pipe, "find_containing_areas", point.clone()).await;
        assert!(!failed, "{}: {text}", case.place);
        let (_, over_http, _) = ask(&http, "find_containing_areas", point).await;
        assert_eq!(answer, over_http, "{}", case.place);

        let place = case.place;
        assert_eq!(answer["data"]["near_border"], case.near_border, "{place}");
        for (level, expected) in [
            ("governorates", case.governorates),
            ("delegations", case.delegations),
        ] {
            let found = units(&answer, level);
            let first: Vec<(&str, &str)> = found
                .iter()
                .take(expected.len())
                .map(|(code, relation)| (code.as_str(), relation.as_str()))
                .collect();
            assert_eq!(first, expected, "{place}: {found:?}");
            // Anything after the units named here is on the other side of a near border.
            assert!(
                found
                    .iter()
                    .skip(expected.len())
                    .all(|(_, relation)| case.near_border && relation == "beside"),
                "{place}: {found:?}"
            );
        }
    }
    edge.abort();
}

/// A corner that the outlines of two delegations share is on the border of both.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_point_on_a_shared_border_lists_both_sides() {
    let outlines = tn_geo::containing::areas().expect("the outlines");
    let all: Vec<_> = outlines.units().collect();
    let (latitude, longitude, one, other) = all
        .iter()
        .find_map(|(unit, area)| {
            area.rings()[0].iter().find_map(|corner| {
                let (latitude, longitude) = (
                    f64::from(corner.latitude) / 1e6,
                    f64::from(corner.longitude) / 1e6,
                );
                let point = tn_geo::Coordinate::new(tn_geo::Degrees {
                    latitude,
                    longitude,
                })
                .ok()?;
                let (other, _) = all.iter().find(|(d, a)| {
                    d.code != unit.code && a.position_of(point) == tn_geo::Position::Border
                })?;
                Some((latitude, longitude, unit.code, other.code))
            })
        })
        .expect("two delegations share a corner");
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let (_, answer, _) = ask(
        &client,
        "find_containing_areas",
        json!({ "latitude": latitude, "longitude": longitude }),
    )
    .await;
    assert_eq!(answer["data"]["near_border"], true);
    let found = units(&answer, "delegations");
    for code in [one, other] {
        assert!(
            found.contains(&(code.to_owned(), "on_border".to_owned())),
            "{code}: {found:?}"
        );
    }
    assert!(found.iter().all(|(_, relation)| relation != "inside"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_point_elsewhere_is_refused_with_a_way_forward() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    for (place, latitude, longitude, says) in [
        (
            "Sousse, the two numbers exchanged",
            10.6084,
            35.8256,
            "exchanged",
        ),
        ("Algiers", 36.7538, 3.0588, "Tunisia"),
    ] {
        let (failed, _, text) = ask(
            &client,
            "find_containing_areas",
            json!({ "latitude": latitude, "longitude": longitude }),
        )
        .await;
        assert!(failed, "{place} was answered: {text}");
        assert!(text.contains(says), "{place}: {text}");
        // The refusal is logged and shown: it does not repeat where the caller is.
        assert!(!text.contains(&latitude.to_string()), "{place}: {text}");
    }
}

/// The categories in the tool reference are those the program lists, with the same counts,
/// publishers and coverage. When this fails it prints the table as it should be.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tool_reference_lists_every_category_as_the_program_does() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let (_, answer, _) = ask(&client, "list_geographic_layers", json!({})).await;
    let list = |name: &str| answer["data"][name].as_array().expect("a list").clone();
    let text = |of: &Value, field: &str| of[field].as_str().expect("a text").to_owned();
    let publishers: std::collections::HashMap<String, String> = list("sources")
        .iter()
        .map(|source| (text(source, "id"), text(source, "publisher")))
        .collect();
    let mut rows: Vec<(String, [Vec<String>; 3])> = Vec::new();
    for layer in list("layers") {
        let Some(category) = layer["category"].as_str() else {
            continue;
        };
        let cells = [
            tn_conformance::grouped(layer["records"].as_u64().expect("a count")),
            publishers[&text(&layer, "source_id")].clone(),
            text(&layer, "coverage"),
        ];
        let at = rows
            .iter()
            .position(|(known, _)| known == category)
            .unwrap_or_else(|| {
                rows.push((category.to_owned(), Default::default()));
                rows.len() - 1
            });
        for (column, cell) in rows[at].1.iter_mut().zip(cells) {
            column.push(cell);
        }
    }
    let table: String = rows
        .iter()
        .map(|(category, [records, whose, place])| {
            format!(
                "| `{category}` | {} | {} | {} |\n",
                records.join("; "),
                whose.join("; "),
                place.join("; ")
            )
        })
        .collect();
    let page = std::fs::read_to_string(
        tn_conformance::root().join("docs/04-ops-reference/TOOL-REFERENCE.md"),
    )
    .expect("the tool reference");
    assert!(
        page.contains(&format!(
            "| Category | Records | Whose | Where |\n|---|---|---|---|\n{table}\n"
        )),
        "the table under \"Places and zones\" should be:\n{table}"
    );
}

/// The grids in the tool reference are those the program lists, with the same numbers, units, size
/// of cell and publisher. When this fails it prints the table as it should be.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tool_reference_lists_every_grid_as_the_program_does() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let arguments = json!({ "kind": "grids" });
    let (_, answer, _) = ask(&client, "list_geographic_layers", arguments).await;
    let data = &answer["data"];
    let publisher = |id: &Value| {
        data["sources"]
            .as_array()
            .expect("sources")
            .iter()
            .find(|source| &source["id"] == id)
            .and_then(|source| source["publisher"].as_str())
            .expect("a publisher")
    };
    let table: String = data["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|layer| {
            let grid = &layer["grid"];
            let measures: Vec<&str> = grid["measures"]
                .as_array()
                .expect("measures")
                .iter()
                .map(|measure| measure.as_str().expect("a text"))
                .collect();
            format!(
                "| `{}` | {} | {} | {} | {} |\n",
                layer["layer"].as_str().expect("an id"),
                measures.join(", "),
                grid["cell_metres"],
                grid["data"].as_str().expect("a text"),
                publisher(&layer["source_id"])
            )
        })
        .collect();
    let page = std::fs::read_to_string(
        tn_conformance::root().join("docs/04-ops-reference/TOOL-REFERENCE.md"),
    )
    .expect("the tool reference");
    assert!(
        page.contains(&format!("|---|---|---:|---|---|\n{table}\n")),
        "the table under \"The grids\" should be:\n{table}"
    );
}

/// The subjects and indicators in the tool reference are those the program knows, each with its
/// unit, and those that no source answers are told apart. When this fails it prints the table.
///
/// They are asked about the whole country, and about a place in the Gulf of Tunis, because the
/// depth of the sea has no source for a country.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tool_reference_lists_every_indicator_as_the_program_does() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let mut table = String::new();
    for theme in tn_geo::indicator::Theme::ALL {
        let mut plans = Vec::new();
        for place in [
            json!({ "theme": theme.word() }),
            json!({ "theme": theme.word(), "latitude": 36.95, "longitude": 10.5 }),
        ] {
            let (_, answer, _) = ask(&client, "find_geographic_sources", place).await;
            plans.push(answer["data"]["plans"].as_array().expect("plans").clone());
        }
        let (mut answered, mut linked) = (Vec::new(), Vec::new());
        for (plan, at_sea) in plans[0].iter().zip(&plans[1]) {
            let indicator = plan["indicator"].as_str().expect("an indicator");
            assert_eq!(at_sea["indicator"], plan["indicator"]);
            let has_steps = |plan: &Value| !plan["steps"].as_array().expect("steps").is_empty();
            if !has_steps(plan) && !has_steps(at_sea) {
                linked.push(format!("`{indicator}`"));
            } else if let Some(unit) = plan["unit"].as_str() {
                answered.push(format!("`{indicator}` ({unit})"));
            } else {
                answered.push(format!("`{indicator}`"));
            }
        }
        let cell = |ids: Vec<String>| {
            if ids.is_empty() {
                "none".to_owned()
            } else {
                ids.join(", ")
            }
        };
        table.push_str(&format!(
            "| `{}` | {} | {} |\n",
            theme.word(),
            cell(answered),
            cell(linked)
        ));
    }
    let page = std::fs::read_to_string(
        tn_conformance::root().join("docs/04-ops-reference/TOOL-REFERENCE.md"),
    )
    .expect("the tool reference");
    assert!(
        page.contains(&format!(
            "| `theme` | `indicator` that a source answers | `indicator` with links only |\n\
             |---|---|---|\n{table}\n"
        )),
        "the table under \"What can be asked\" should be:\n{table}"
    );
}

/// What a code, a name in each language and a shared name return.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_code_and_a_name_find_their_unit_and_a_shared_name_finds_all() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let codes = |answer: &Value| -> Vec<String> {
        answer["data"]["areas"]
            .as_array()
            .expect("areas")
            .iter()
            .map(|a| a["code"].as_str().expect("a code").to_owned())
            .collect()
    };
    for query in ["4162", "Ain Jeloula", "عين جلولة"] {
        let (_, answer, _) = ask(
            &client,
            "find_administrative_areas",
            json!({ "query": query, "level": "delegation" }),
        )
        .await;
        assert_eq!(codes(&answer), ["4162"], "{query}");
        let area = &answer["data"]["areas"][0];
        assert_eq!(area["created"]["decree"], "2016-487", "{area}");
    }
    let (_, answer, _) = ask(
        &client,
        "find_administrative_areas",
        json!({ "query": "El Medina", "level": "sector", "limit": 200 }),
    )
    .await;
    let found = codes(&answer);
    assert!(found.len() > 1, "{found:?}");
    let mut sorted = found.clone();
    sorted.sort();
    assert_eq!(found, sorted);
}
