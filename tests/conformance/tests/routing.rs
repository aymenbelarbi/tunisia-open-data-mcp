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
//! The per-resource access hints are runtime output rather than surface. They are checked
//! here too, by `every_resource_hint_names_a_tool_that_accepts_the_resource`, which reads
//! both hints through `tn_ckan_server::resource_routing_hints`; the catalog's own unit test
//! `access_hints_route_to_the_tool_that_reads_them` pins each format's sentence.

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
    assert!(!reads_as_a_tool("datastore_search", &family));
}

/// #255: the per-resource hints a model reads at run time name a tool that is served and
/// accepts that resource: `read_tabular_resource` only spreadsheets and delimited text,
/// `read_pdf_resource` only PDFs, `query_tabular_dataset` only DataStore resources, and
/// none for a file on a dead host. Both hints are checked, the catalog's `access` and the
/// `next_step` of `query_tabular_dataset`'s refusal, for every format and both DataStore
/// states. This sat in `tn-ckan-server`'s unit tests, where the surface test could not see
/// it; a bad hint fails here, with the tool, the format and the hint named.
#[test]
fn every_resource_hint_names_a_tool_that_accepts_the_resource() {
    use tn_ckan_server::{CkanMcpServer, PortalId, resource_routing_hints};

    let served: Vec<String> = CkanMcpServer::advertised_for(&[PortalId::DataGovTn])
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    let accepts = |tool: &str, format: &str, active: bool, dead: bool| match tool {
        _ if dead => false,
        "read_tabular_resource" => !active && matches!(format, "CSV" | "TSV" | "XLSX" | "XLS"),
        "read_pdf_resource" => !active && format == "PDF",
        "query_tabular_dataset" => active,
        // Naming a tool this table does not know is a hint nobody checked.
        _ => false,
    };
    let live = "https://catalog.data.gov.tn/dataset/x/resource/y/download/f.csv";
    for url in [live, "https://openbaladiati.tn/f.csv"] {
        let dead = tn_ckan_server::ORPHANED_HOSTS
            .iter()
            .any(|(host, _)| url.contains(host));
        for format in ["CSV", "TSV", "XLSX", "XLS", "PDF", "GEOJSON", "ZIP"] {
            for active in [false, true] {
                for hint in resource_routing_hints(PortalId::DataGovTn, Some(format), active, url) {
                    for name in hint.split('`').skip(1).step_by(2) {
                        if !name.contains('_')
                            || name.contains(' ')
                            || name.starts_with("resource_id")
                        {
                            continue;
                        }
                        assert!(
                            served.iter().any(|t| t == name),
                            "{name} is not served: {hint}"
                        );
                        assert!(
                            accepts(name, format, active, dead && !active),
                            "`{name}` does not accept a {format} resource (datastore {active}, \
                             dead host {}): {hint}",
                            dead && !active
                        );
                    }
                }
            }
        }
    }
}
