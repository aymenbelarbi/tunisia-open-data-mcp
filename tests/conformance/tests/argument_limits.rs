//! Every free-text, list and map argument of every tool states a size (#213, ADR-0009).
//!
//! `tn_mcp_common::limits::check` refuses an argument over the size its schema declares;
//! this test makes sure every schema declares one, so a new tool cannot ship an argument
//! that is bounded only by the 4 MiB request body (remote mode) or by nothing (stdio).
//!
//! What is exempt, and why: a string with an `enum` (a closed set is its own bound), and
//! nothing else. A string with a `pattern` is not exempt — the pattern is checked by the
//! tool, the length by dispatch, and the length costs nothing.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;

mod common;

/// ADR-0009: the advertised length is never above this many characters.
const CEILING_CHARS: u64 = 1_000;
/// ... and a list or map never above this many entries.
const CEILING_ENTRIES: u64 = 64;

fn is(schema: &Value, kind: &str) -> bool {
    match schema.get("type") {
        Some(Value::String(t)) => t == kind,
        Some(Value::Array(ts)) => ts.iter().any(|t| t == kind),
        _ => false,
    }
}

fn bounded(schema: &Value, keyword: &str, ceiling: u64, at: &str, bad: &mut Vec<String>) {
    match schema.get(keyword).and_then(Value::as_u64) {
        None => bad.push(format!("{at}: no `{keyword}`")),
        Some(n) if n > ceiling => bad.push(format!("{at}: `{keyword}` {n} is above {ceiling}")),
        Some(_) => {}
    }
}

fn walk(schema: &Value, at: &str, bad: &mut Vec<String>) {
    if is(schema, "string") && schema.get("enum").is_none() {
        bounded(schema, "maxLength", CEILING_CHARS, at, bad);
    }
    if is(schema, "array") {
        bounded(schema, "maxItems", CEILING_ENTRIES, at, bad);
        if let Some(items) = schema.get("items") {
            walk(items, &format!("{at}[]"), bad);
        }
    }
    if is(schema, "object") {
        bounded(schema, "maxProperties", CEILING_ENTRIES, at, bad);
        if let Some(values) = schema.get("additionalProperties")
            && values.is_object()
        {
            walk(values, &format!("{at}{{}}"), bad);
        }
    }
}

#[tokio::test]
async fn every_string_list_and_map_argument_declares_a_size() {
    let mut bad = Vec::new();
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let schema = Value::Object(tool.input_schema.as_ref().clone());
            let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
                continue;
            };
            for (name, property) in properties {
                walk(
                    property,
                    &format!("{} / {} / {name}", surface.server, tool.name),
                    &mut bad,
                );
            }
        }
    }
    assert!(
        bad.is_empty(),
        "an argument has no size limit; declare one with \
         `#[schemars(transform = tn_mcp_common::limits::text)]` (or `limits::list`, \
         `filters::scalar_values`):\n{}",
        bad.join("\n")
    );
}
