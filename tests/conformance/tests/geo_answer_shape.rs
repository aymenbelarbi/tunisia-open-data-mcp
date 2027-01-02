//! The answer of `get_geographic_evidence` keeps the fields that the owner of the project asked
//! for, each under the name they gave it (#772).
//!
//! The recorded schema is what a client is shown, so it is what this reads. Fields may be added.
//! One that goes missing or changes its name breaks whoever wrote a program against the request.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::Value;

/// A dot goes into an object, and `[]` into the items of a list.
const ASKED_FOR: [&str; 25] = [
    "query",
    "area_of_interest",
    "time_period",
    "summary",
    "findings[].indicator",
    "findings[].value",
    "findings[].unit",
    "findings[].geometry",
    "findings[].observation_date",
    "findings[].method",
    "findings[].confidence",
    "findings[].interpretation",
    "sources[].dataset_id",
    "sources[].publisher",
    "sources[].role",
    "sources[].access_method",
    "sources[].source_url",
    "sources[].resolution",
    "sources[].licence",
    "sources[].limitations[]",
    "validation.cross_source_agreement",
    "validation.discrepancies[]",
    "validation.methodology",
    "limitations[]",
    "overall_confidence",
];

/// The schema of the data of an answer.
fn recorded() -> Value {
    let path = tn_conformance::root()
        .join("tests/conformance/golden/tool-schemas")
        .join("tn-geo-mcp.json");
    let text = std::fs::read_to_string(path).expect("the recorded schemas");
    let tools: Vec<Value> = serde_json::from_str(&text).expect("json");
    tools
        .iter()
        .find(|tool| tool["name"] == "get_geographic_evidence")
        .and_then(|tool| tool.pointer("/outputSchema/properties/data"))
        .expect("the schema of an answer")
        .clone()
}

fn at<'a>(schema: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(schema, |schema, step| {
        let (name, is_list) = step
            .strip_suffix("[]")
            .map_or((step, false), |name| (name, true));
        let field = schema.get("properties")?.get(name)?;
        if is_list {
            field.get("items")
        } else {
            Some(field)
        }
    })
}

/// The words a field may hold.
fn words<'a>(schema: &'a Value, path: &str) -> Vec<&'a str> {
    at(schema, path)
        .and_then(|field| field.get("enum"))
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{path} is not a list of words"))
        .iter()
        .filter_map(Value::as_str)
        .collect()
}

#[test]
fn every_field_that_was_asked_for_is_in_the_recorded_schema() {
    let schema = recorded();
    let missing: Vec<&str> = ASKED_FOR
        .into_iter()
        .filter(|path| at(&schema, path).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert_eq!(at(&schema, "findings[].certainty"), None);

    for path in ["findings[].confidence", "overall_confidence"] {
        assert_eq!(words(&schema, path), ["high", "medium", "low"], "{path}");
    }
    assert_eq!(
        words(&schema, "sources[].role"),
        ["primary", "corroborating", "contextual"]
    );
}
