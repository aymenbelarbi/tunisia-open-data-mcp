//! Serialised response size per tool and envelope part, on the recorded fixtures (#364).
//!
//! A result is `{"content": [text mirror], "structuredContent": {data, source, caveats,
//! warnings, ...}}`. The sizes below are bytes of the compact JSON of each part, after the
//! address and the clock are written as fixed-width text (`run::scrub`), so they are the
//! same on every run and every machine. A paged tool is measured at up to three window
//! sizes, the smallest, a middle one and the whole recorded answer.

use serde_json::{Value, json};

use crate::cases::{self, Family, Step};
use crate::portal::Portal;
use crate::run::{self, Transport};

/// A window: the argument that sets it and its values, smallest to largest.
struct Window {
    argument: &'static str,
    sizes: &'static [u64],
}

/// Tools whose recorded answer is long enough to be cut at more than one size.
fn windows(tool: &str) -> Option<Window> {
    match tool {
        "get_ins_observations" => Some(Window {
            argument: "limit",
            sizes: &[1, 5, 15],
        }),
        "search_interior_datasets" => Some(Window {
            argument: "limit",
            sizes: &[1, 5, 10],
        }),
        "read_environment_inventory" => Some(Window {
            argument: "limit",
            sizes: &[1, 10, 63],
        }),
        // The first year shown: every year, the last ten, the last one.
        "read_publication_table" => Some(Window {
            argument: "first_year",
            sizes: &[2026, 2016, 1986],
        }),
        _ => None,
    }
}

fn len(value: Option<&Value>) -> usize {
    value.map_or(0, |v| serde_json::to_vec(v).map_or(0, |b| b.len()))
}

/// The parts of one result.
fn parts(result: &Value) -> Value {
    let structured = result.get("structuredContent");
    let text: usize = result
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.get("text").and_then(Value::as_str))
        .map(str::len)
        .sum();
    let named = ["data", "source", "caveats", "warnings"];
    let other: usize = structured
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(k, _)| !named.contains(&k.as_str()))
        .map(|(_, v)| len(Some(v)))
        .sum();
    json!({
        "whole_result": len(Some(result)),
        "structured": len(structured),
        "text_mirror": text,
        "data": len(structured.and_then(|s| s.get("data"))),
        "source": len(structured.and_then(|s| s.get("source"))),
        "caveats": len(structured.and_then(|s| s.get("caveats"))),
        "warnings": len(structured.and_then(|s| s.get("warnings"))),
        "other": other,
    })
}

async fn measure(family: Family, step: &Step) -> Value {
    let portal = Portal::start(cases::handler(family));
    let address = portal.address.clone();
    run::with_server!(family, address, make => {
        let connection = run::connect(make, Transport::Stdio, Transport::Stdio.revision()).await;
        let cost = run::call(&connection.client, &portal, step).await;
        connection.close().await;
        assert!(!cost.is_error, "{} answered an error: {}", step.tool, cost.result);
        parts(&cost.result)
    })
}

/// Every measured tool, at its window sizes.
pub(crate) async fn table() -> Value {
    let mut rows = Vec::new();
    for (family, step) in cases::tool_cases() {
        let sizes = match windows(step.tool) {
            Some(window) => window
                .sizes
                .iter()
                .map(|n| (Some((window.argument, *n)), *n))
                .collect(),
            None => vec![(None, 0)],
        };
        for (window, _) in sizes {
            let mut step = step.clone();
            let label = window.map_or_else(
                || "recorded answer".to_owned(),
                |(argument, n)| format!("{argument} {n}"),
            );
            if let (Some((argument, n)), Some(map)) = (window, step.args.as_object_mut()) {
                map.insert(argument.to_owned(), json!(n));
            }
            rows.push(json!({
                "server_family": family.label(),
                "tool": step.tool,
                "window": label,
                "bytes": measure(family, &step).await,
            }));
        }
    }
    json!({ "unit": "bytes of compact JSON", "rows": rows })
}

/// The table as Markdown, for the document.
pub(crate) fn markdown(table: &Value) -> String {
    let mut out = String::from(
        "| family | tool | window | whole result | text mirror | structured | data | source | caveats | warnings | other |\n|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for row in table["rows"].as_array().into_iter().flatten() {
        let b = &row["bytes"];
        out.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row["server_family"].as_str().unwrap_or(""),
            row["tool"].as_str().unwrap_or(""),
            row["window"].as_str().unwrap_or(""),
            b["whole_result"],
            b["text_mirror"],
            b["structured"],
            b["data"],
            b["source"],
            b["caveats"],
            b["warnings"],
            b["other"],
        ));
    }
    out
}
