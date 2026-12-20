//! Every structured result the harness can drive validates against its tool's output schema
//! (#457).
//!
//! The MCP specification says a server that declares an `outputSchema` must return
//! structured results that conform to it. The schema and the result come from one Rust type
//! here, but the schema is reshaped for clients on the way out (`tn_mcp_common::advertised`)
//! and the result is wrapped in the family envelope, so agreement by construction is a
//! belief, not a fact. Each tool the fixtures can drive is called once over the stdio
//! framing, and its `structuredContent` is checked against the `outputSchema` the same
//! connection lists.
//!
//! The workspace has no JSON Schema crate and this test does not add one: the validator
//! below covers the keywords the servers' schemas use (`type`, `properties`, `required`,
//! `additionalProperties`, `items`, `enum`, `const`, `anyOf`, `oneOf`, `allOf`, `$ref` to
//! `$defs` or `definitions`, `minimum`, `maximum`). A keyword it does not know is reported,
//! so a schema cannot pass by using one it skips.

use serde_json::Value;

use crate::cases::{self, Family, Step};
use crate::portal::Portal;
use crate::run::{self, Transport};

/// Keywords that describe a value without constraining it, or that the validator checks.
const KNOWN: &[&str] = &[
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "anyOf",
    "oneOf",
    "allOf",
    "$ref",
    "$defs",
    "definitions",
    "$schema",
    "title",
    "description",
    "default",
    "examples",
    "format",
    "minimum",
    "maximum",
    "nullable",
    "readOnly",
    "deprecated",
];

fn type_matches(name: &str, value: &Value) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        _ => false,
    }
}

/// The errors of `value` against `schema`, each with the JSON pointer it is at.
fn validate(schema: &Value, value: &Value, root: &Value, at: &str, errors: &mut Vec<String>) {
    let Some(schema) = schema.as_object() else {
        // `true` accepts everything; `false` nothing.
        if schema == &Value::Bool(false) {
            errors.push(format!("{at}: the schema is `false`"));
        }
        return;
    };
    for key in schema.keys() {
        if !KNOWN.contains(&key.as_str()) {
            errors.push(format!("{at}: the validator does not know `{key}`"));
        }
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix('#')
            .and_then(|pointer| root.pointer(pointer));
        match target {
            Some(target) => validate(target, value, root, at, errors),
            None => errors.push(format!("{at}: `$ref` {reference} does not resolve")),
        }
    }
    if let Some(kind) = schema.get("type") {
        let names: Vec<&str> = match kind {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let nullable = schema.get("nullable") == Some(&Value::Bool(true)) && value.is_null();
        if !nullable && !names.iter().any(|n| type_matches(n, value)) {
            errors.push(format!("{at}: {value} is not of type {kind}"));
            return;
        }
    }
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.contains(value)
    {
        errors.push(format!("{at}: {value} is not one of {options:?}"));
    }
    if let Some(constant) = schema.get("const")
        && constant != value
    {
        errors.push(format!("{at}: {value} is not {constant}"));
    }
    if let (Some(number), Some(min)) = (
        value.as_f64(),
        schema.get("minimum").and_then(Value::as_f64),
    ) && number < min
    {
        errors.push(format!("{at}: {number} is below the minimum {min}"));
    }
    if let (Some(number), Some(max)) = (
        value.as_f64(),
        schema.get("maximum").and_then(Value::as_f64),
    ) && number > max
    {
        errors.push(format!("{at}: {number} is above the maximum {max}"));
    }
    for (keyword, need) in [("anyOf", 1_usize), ("oneOf", 1)] {
        if let Some(options) = schema.get(keyword).and_then(Value::as_array) {
            let passing = options
                .iter()
                .filter(|option| {
                    let mut inner = Vec::new();
                    validate(option, value, root, at, &mut inner);
                    inner.is_empty()
                })
                .count();
            let ok = if keyword == "oneOf" {
                passing == need
            } else {
                passing >= need
            };
            if !ok {
                errors.push(format!(
                    "{at}: {passing} of the {} `{keyword}` branches accept {value}",
                    options.len()
                ));
            }
        }
    }
    if let Some(all) = schema.get("allOf").and_then(Value::as_array) {
        for part in all {
            validate(part, value, root, at, errors);
        }
    }
    if let Some(object) = value.as_object() {
        let properties = schema.get("properties").and_then(Value::as_object);
        for name in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !object.contains_key(name) {
                errors.push(format!("{at}: required `{name}` is missing"));
            }
        }
        for (name, member) in object {
            let path = format!("{at}/{name}");
            match properties.and_then(|p| p.get(name)) {
                Some(sub) => validate(sub, member, root, &path, errors),
                None => match schema.get("additionalProperties") {
                    Some(Value::Bool(false)) => {
                        errors.push(format!("{path}: not declared and none allowed"));
                    }
                    Some(extra @ Value::Object(_)) => validate(extra, member, root, &path, errors),
                    _ => {}
                },
            }
        }
    }
    if let (Some(items), Some(array)) = (schema.get("items"), value.as_array()) {
        for (i, item) in array.iter().enumerate() {
            validate(items, item, root, &format!("{at}/{i}"), errors);
        }
    }
}

async fn check(family: Family, step: &Step) -> Vec<String> {
    let portal = Portal::start(cases::handler(family));
    let address = portal.address.clone();
    run::with_server!(family, address, make => {
        let connection = run::connect(make, Transport::Stdio, Transport::Stdio.revision()).await;
        let tools = connection.client.list_all_tools().await.expect("tools/list");
        let cost = run::call(&connection.client, &portal, step).await;
        connection.close().await;
        let tool = tools
            .iter()
            .find(|t| t.name == step.tool)
            .unwrap_or_else(|| panic!("{} is not listed", step.tool));
        let schema = serde_json::to_value(tool.output_schema.as_ref().expect("an output schema"))
            .expect("serialises");
        let mut errors = Vec::new();
        match cost.result.get("structuredContent") {
            Some(structured) if !cost.is_error => {
                validate(&schema, structured, &schema, "", &mut errors);
            }
            _ => errors.push(format!("answered without structured content: {}", cost.result)),
        }
        errors
            .into_iter()
            .map(|e| format!("{}: {e}", step.tool))
            .collect::<Vec<_>>()
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_structured_result_validates_against_its_output_schema() {
    let mut errors = Vec::new();
    let mut checked = 0;
    for (family, step) in cases::tool_cases() {
        errors.extend(check(family, &step).await);
        checked += 1;
    }
    assert!(checked >= 15, "only {checked} tools driven");
    assert!(
        errors.is_empty(),
        "structured results that do not match their output schema:\n  {}",
        errors.join("\n  ")
    );
}

/// The validator rejects what it should, so a pass above means something.
#[test]
fn the_validator_rejects_a_wrong_type_a_missing_field_and_an_unknown_keyword() {
    let schema = serde_json::json!({
        "type": "object",
        "required": ["a"],
        "properties": {"a": {"type": "integer"}, "b": {"$ref": "#/$defs/B"}},
        "additionalProperties": false,
        "$defs": {"B": {"type": "string", "enum": ["x"]}}
    });
    let mut errors = Vec::new();
    validate(
        &schema,
        &serde_json::json!({"a": 1, "b": "x"}),
        &schema,
        "",
        &mut errors,
    );
    assert!(errors.is_empty(), "{errors:?}");
    for wrong in [
        serde_json::json!({"a": "1"}),
        serde_json::json!({"b": "x"}),
        serde_json::json!({"a": 1, "b": "y"}),
        serde_json::json!({"a": 1, "c": 2}),
    ] {
        let mut errors = Vec::new();
        validate(&schema, &wrong, &schema, "", &mut errors);
        assert!(!errors.is_empty(), "{wrong} passed");
    }
    let unknown = serde_json::json!({"type": "string", "pattern": "^x$"});
    let mut errors = Vec::new();
    validate(&unknown, &serde_json::json!("x"), &unknown, "", &mut errors);
    assert!(!errors.is_empty(), "an unknown keyword passed unnoticed");
}
