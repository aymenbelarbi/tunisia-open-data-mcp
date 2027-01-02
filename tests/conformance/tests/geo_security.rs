//! What a caller can and cannot make the geography program do (#766).
//!
//! The threat model says that no caller chooses an address, that none gives a shape or a query,
//! and that the words of a question stay in the program. The form of each argument is checked in
//! the schema a client reads, and the behaviour with the words an attacker would try.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;
#[path = "../../../crates/tn-geo-server/tests/map_services/mod.rs"]
mod map_services;

use std::collections::BTreeSet;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use serde_json::{Map, Value};

use map_services::MapServices;
use tn_geo_server::GeoMcpServer;
use tn_geo_server::features::offline;

/// The arguments that are free text: words that are looked up in tables, a day or a month, and
/// the id of a unit. Everything else is a number or a word of a list. A new one is added here
/// after it was asked what a caller could make of it.
const FREE_TEXT: [&str; 8] = [
    "from",
    "from_date",
    "id",
    "query",
    "to",
    "to_date",
    "within",
    "within_governorate",
];

/// Names that say an argument takes an address, a file, a query language or a shape.
const REFUSED: [&str; 22] = [
    "address", "area", "bbox", "box", "endpoint", "feature", "file", "filter", "folder", "geojson",
    "geometry", "host", "href", "path", "polygon", "proxy", "ring", "sql", "uri", "url", "where",
    "wkt",
];

fn kinds(property: &Value) -> BTreeSet<&str> {
    match &property["type"] {
        Value::String(kind) => BTreeSet::from([kind.as_str()]),
        Value::Array(kinds) => kinds
            .iter()
            .filter_map(Value::as_str)
            .filter(|kind| *kind != "null")
            .collect(),
        _ => BTreeSet::new(),
    }
}

/// What is wrong with an argument, or nothing.
fn wrong(name: &str, property: &Value) -> Option<String> {
    if name.split('_').any(|word| REFUSED.contains(&word)) {
        return Some(format!("`{name}` names an address, a query or a shape"));
    }
    let kinds = kinds(property);
    let number = kinds.iter().all(|k| ["integer", "number"].contains(k)) && !kinds.is_empty();
    let listed = property["enum"].is_array();
    let text = kinds == BTreeSet::from(["string"]) && FREE_TEXT.contains(&name);
    (!number && !listed && !text).then(|| {
        format!("`{name}` is neither a number nor a word of a list, and no text that is known")
    })
}

#[tokio::test]
async fn no_geography_tool_takes_an_address_a_query_or_a_shape() {
    let client = common::connect(GeoMcpServer::new(), ProtocolVersion::V_2025_06_18).await;
    let tools = client.list_all_tools().await.expect("the tools");
    assert_eq!(tools.len(), 9);
    for tool in tools {
        let properties = tool.input_schema["properties"]
            .as_object()
            .expect("properties");
        for (name, property) in properties {
            assert_eq!(wrong(name, property), None, "{}", tool.name);
        }
    }
    // And the check is one that fails.
    for (name, property) in [
        ("source_url", serde_json::json!({ "type": "string" })),
        ("polygon", serde_json::json!({ "type": "array" })),
        ("note", serde_json::json!({ "type": "string" })),
        ("options", serde_json::json!({ "type": "object" })),
        ("anything", serde_json::json!({})),
    ] {
        assert!(wrong(name, &property).is_some(), "{name}");
    }
}

/// An address, a file or a piece of a query where a name is expected is a name nobody has. What
/// the program asks for stays what its table says, and the words are in none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_address_given_as_a_name_is_asked_of_nobody() {
    let services = MapServices::start();
    let client = common::connect(services.server().0, ProtocolVersion::V_2025_06_18).await;
    let known: BTreeSet<String> = offline::requests()
        .iter()
        .map(|(layer, part, _)| map_services::request(layer, *part))
        .collect();
    let mut calls = 0;
    for tool in client.list_all_tools().await.expect("the tools") {
        let properties = tool.input_schema["properties"]
            .as_object()
            .expect("properties")
            .clone();
        let texts: Vec<&String> = properties
            .keys()
            .filter(|name| FREE_TEXT.contains(&name.as_str()))
            .collect();
        for words in [
            "http://169.254.169.254/latest/meta-data",
            "file:///etc/passwd",
            "../../../../etc/passwd",
            "x' OR 1=1 --",
            "&outFields=*&where=1=1",
            "POLYGON((9 33, 10 33, 10 34, 9 33))",
        ] {
            for name in &texts {
                let mut arguments = Map::new();
                arguments.insert((*name).clone(), words.into());
                for (required, value) in [
                    ("category", "library"),
                    ("indicator", "library"),
                    ("layer", "elevation"),
                ] {
                    if properties.contains_key(required) {
                        arguments.insert(required.to_owned(), value.into());
                    }
                }
                if ["from", "to", "from_date", "to_date"].contains(&name.as_str()) {
                    for (place, value) in [("latitude", 36.8), ("longitude", 10.17)] {
                        if properties.contains_key(place) {
                            arguments.insert(place.to_owned(), value.into());
                        }
                    }
                }
                let request =
                    CallToolRequestParams::new(tool.name.clone()).with_arguments(arguments);
                // Refused, or answered with nothing found: both are right.
                let _ = client.call_tool(request).await;
                calls += 1;
            }
        }
    }
    assert!(calls >= 6 * 10, "only {calls} calls");
    for asked in services.asked() {
        assert!(known.contains(&asked), "nobody listed this: {asked}");
    }
}
