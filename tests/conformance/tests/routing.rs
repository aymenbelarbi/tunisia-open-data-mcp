//! Every tool a server's own text sends the model to is a tool that server has (TOOL-03).
//!
//! The text around the tools decides the model's next call: a description, an argument's
//! schema description, the server's instructions. For four months
//! `get_dataset_metadata` told the model, on every one of the national catalog's 419 PDFs,
//! that the server "does not parse" them — while `read_pdf_resource` shipped beside it —
//! and a unit test pinned the sentence. Text that routes is checked here like code that
//! routes:
//!
//! - every backticked name that reads as a tool — `list_…`, `get_…`, `search_…`,
//!   `find_…`, `read_…`, `query_…`, or any tool of the family — must be served by the
//!   server whose text names it;
//! - every tool that reads a resource is named somewhere in the server's text, so the
//!   model can be routed to it at all.
//!
//! The per-resource access hints are runtime output rather than surface, and are checked
//! by `access_hints_route_to_the_tool_that_reads_them` in `tn-ckan-server`'s `catalog.rs`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use serde_json::Value;
use tn_conformance::surfaces;

const VERBS: [&str; 6] = ["list_", "get_", "search_", "find_", "read_", "query_"];

/// Backticked spans in `text`.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

/// Every string under a `description` key, anywhere in a schema.
fn descriptions(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if key == "description"
                    && let Some(text) = inner.as_str()
                {
                    out.push(text.to_owned());
                }
                descriptions(inner, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| descriptions(item, out)),
        _ => {}
    }
}

/// Whether `name` reads as a tool name rather than an argument or a field.
fn reads_as_a_tool(name: &str, family: &BTreeSet<String>) -> bool {
    family.contains(name)
        || (VERBS.iter().any(|verb| name.starts_with(verb))
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
}

#[tokio::test]
async fn every_tool_a_server_names_is_one_it_serves() {
    let surfaces = surfaces().await;
    let family: BTreeSet<String> = surfaces
        .iter()
        .flat_map(|s| s.tools.iter().map(|t| t.name.to_string()))
        .collect();
    let mut wrong = Vec::new();
    for surface in &surfaces {
        let served: BTreeSet<String> = surface.tools.iter().map(|t| t.name.to_string()).collect();
        let mut texts: Vec<(String, String)> = Vec::new();
        if let Some(instructions) = surface.info.instructions.as_deref() {
            texts.push(("instructions".to_owned(), instructions.to_owned()));
        }
        for tool in &surface.tools {
            if let Some(description) = tool.description.as_deref() {
                texts.push((format!("{} description", tool.name), description.to_owned()));
            }
            let mut found = Vec::new();
            descriptions(&Value::Object((*tool.input_schema).clone()), &mut found);
            for text in found {
                texts.push((format!("{} input schema", tool.name), text));
            }
        }
        for (place, text) in &texts {
            for name in quoted(text) {
                let name = name.trim_end_matches("()");
                if reads_as_a_tool(name, &family) && !served.contains(name) {
                    wrong.push(format!("{}: {place} names `{name}`", surface.server));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "text that sends the model to a tool this server does not serve:\n{}",
        wrong.join("\n")
    );
}

#[tokio::test]
async fn every_reading_tool_is_named_by_its_servers_text() {
    for surface in surfaces().await {
        let mut text = surface.info.instructions.clone().unwrap_or_default();
        for tool in &surface.tools {
            text.push_str(tool.description.as_deref().unwrap_or_default());
            let mut found = Vec::new();
            descriptions(&Value::Object((*tool.input_schema).clone()), &mut found);
            text.push_str(&found.join(" "));
        }
        for tool in &surface.tools {
            let name = tool.name.as_ref();
            if !name.starts_with("read_") {
                continue;
            }
            let others = text.matches(&format!("`{name}`")).count();
            assert!(
                others > 0,
                "{}: nothing in the server's text names `{name}`, so no description routes \
                 the model to it",
                surface.server
            );
        }
    }
}

#[test]
fn the_name_test_tells_tools_from_fields() {
    let family: BTreeSet<String> = ["search".to_owned(), "fetch".to_owned()].into();
    assert!(reads_as_a_tool("read_pdf_resource", &family));
    assert!(reads_as_a_tool("search", &family));
    assert!(!reads_as_a_tool("resource_id", &family));
    assert!(!reads_as_a_tool("datastore_search_sql", &family));
}
