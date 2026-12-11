//! What every MCP client — not just the one this was developed against — has to
//! be able to read.
//!
//! # Why this suite exists
//!
//! The family was built and tested against one client, and "works with any MCP
//! client" was a hope with nothing checking it. Measured across
//! `tn-opendata-mcp`'s seventeen tools before `tn_mcp_common::portable`
//! existed: **8 `$defs`, 8 `$ref`, 8 `anyOf`, 8 `oneOf` and 32 `const`**, every
//! one of them the same optional `PortalId` argument.
//!
//! That argument means "one of four strings, or absent". A client has to
//! implement three JSON Schema features to find that out, and clients that
//! translate an MCP schema into their own function-calling format commonly do
//! not resolve `$ref` and often reject `oneOf` — so on those clients the
//! argument was dropped, or the tool was.
//!
//! # Where the line is drawn, and why it is not the same in both directions
//!
//! **`inputSchema` is a contract a client must understand to call the tool at
//! all.** It gets the strict rule: no reference, no definition block, no union
//! of any kind.
//!
//! **`outputSchema` is advisory** — a hint about what comes back, which a client
//! may ignore entirely, and the answer arrives as text either way. It gets the
//! weaker rule: no `$ref` or `$defs`, because a pointer nothing can resolve is
//! useless wherever it appears, but a self-contained `oneOf` is allowed.
//!
//! That exception is not a loophole, it is the one construct that cannot be
//! removed without lying. `Caveat` is a tagged union whose variants carry
//! different fields — `Stale` has an age, `Truncated` has two counts — and
//! flattening it would either drop those fields or claim every variant has all
//! of them. Every `oneOf` left in the output schemas is a union of that kind: `Caveat`
//! in every envelope, and `DatastoreCoverage`, `QueryOutcome` and the statistics
//! server's `Outcome` and `Frequency` once each. `every_output_union_is_one_we_chose`
//! lists them, so a new one is a decision rather than a side effect.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Map, Value};
use tn_conformance::surfaces;

/// JSON Schema keywords a caller must not need to understand to call a tool.
///
/// Each entry names the class of client it is here for, because a guard whose
/// reason is not written down is one somebody deletes the first time it is
/// inconvenient.
const REFUSED_IN_INPUT: &[(&str, &str)] = &[
    (
        "$ref",
        "a pointer a client has to resolve before it knows what the argument is; \
         several do not resolve them and drop the argument instead",
    ),
    (
        "$defs",
        "a definition block that only exists to be pointed at",
    ),
    (
        "oneOf",
        "exclusive union; rejected outright by some function-calling schema validators",
    ),
    (
        "anyOf",
        "inclusive union; `tn_mcp_common::portable` collapses the nullable case, so one \
         surviving here is a shape nobody has looked at",
    ),
    ("allOf", "intersection; widely unsupported"),
    ("not", "negation; almost universally unsupported"),
];

/// The same, for the advisory output schema. See the module note.
const REFUSED_IN_OUTPUT: &[(&str, &str)] = &[
    ("$ref", "unresolvable in any position"),
    (
        "$defs",
        "a definition block with nothing left pointing at it",
    ),
];

fn occurrences(value: &Value, keyword: &str, path: String, out: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                if key == keyword {
                    out.push(path.clone());
                }
                occurrences(inner, keyword, format!("{path}.{key}"), out);
            }
        }
        Value::Array(items) => {
            for (i, inner) in items.iter().enumerate() {
                occurrences(inner, keyword, format!("{path}[{i}]"), out);
            }
        }
        _ => {}
    }
}

fn schema_value(schema: &Map<String, Value>) -> Value {
    Value::Object(schema.clone())
}

/// No tool asks a client to understand a reference or a union to call it.
#[tokio::test]
async fn every_input_schema_is_in_the_subset_every_client_reads() {
    let mut offenders = Vec::new();

    for surface in surfaces().await {
        for tool in &surface.tools {
            let schema = schema_value(&tool.input_schema);
            for (keyword, why) in REFUSED_IN_INPUT {
                let mut found = Vec::new();
                occurrences(&schema, keyword, String::new(), &mut found);
                for at in found {
                    offenders.push(format!(
                        "{} / {} : `{keyword}` at `{}` — {why}",
                        surface.server,
                        tool.name,
                        if at.is_empty() { "<root>" } else { &at }
                    ));
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "these tools advertise arguments a client may not be able to read.\n\
         `tn_mcp_common::portable` flattens the shapes `schemars` produces; a survivor is \
         either a new shape or a `list_tools` that stopped calling it:\n  {}",
        offenders.join("\n  ")
    );
}

/// And nothing anywhere points at a definition that is no longer there.
#[tokio::test]
async fn no_schema_in_either_direction_carries_an_unresolvable_pointer() {
    let mut offenders = Vec::new();

    for surface in surfaces().await {
        for tool in &surface.tools {
            let Some(schema) = tool.output_schema.as_ref() else {
                continue;
            };
            let schema = schema_value(schema);
            for (keyword, why) in REFUSED_IN_OUTPUT {
                let mut found = Vec::new();
                occurrences(&schema, keyword, String::new(), &mut found);
                for at in found {
                    offenders.push(format!(
                        "{} / {} : outputSchema has `{keyword}` at `{}` — {why}",
                        surface.server,
                        tool.name,
                        if at.is_empty() { "<root>" } else { &at }
                    ));
                }
            }
        }
    }

    assert!(offenders.is_empty(), "{}", offenders.join("\n  "));
}

/// Tool names a client can put in a function-calling schema unchanged.
///
/// The MCP specification allows `[A-Za-z0-9_.-]`. This family is narrower on
/// purpose — `^[a-z][a-z0-9_]{0,63}$` — because a client that maps tool names
/// onto its own identifier rules has to rewrite anything else, and a rewritten
/// name is one the model is told about but cannot call.
#[tokio::test]
async fn every_tool_name_is_a_plain_identifier_within_sixty_four_characters() {
    for surface in surfaces().await {
        for tool in &surface.tools {
            let name = tool.name.as_ref();
            assert!(
                !name.is_empty() && name.len() <= 64,
                "{} / `{name}` is {} characters",
                surface.server,
                name.len()
            );
            let mut chars = name.chars();
            assert!(
                chars.next().is_some_and(|c| c.is_ascii_lowercase()),
                "{} / `{name}` does not start with a lowercase letter",
                surface.server
            );
            assert!(
                chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{} / `{name}` is not lowercase snake_case",
                surface.server
            );
        }
    }
}

/// Every tool says what it does, and takes an object.
///
/// A missing description is a tool the model has to guess at, and every client
/// shows the description rather than the schema. A non-object root is what
/// several clients refuse outright, since arguments arrive as a JSON object.
#[tokio::test]
async fn every_tool_describes_itself_and_takes_an_object() {
    for surface in surfaces().await {
        for tool in &surface.tools {
            let described = tool
                .description
                .as_ref()
                .is_some_and(|d| !d.trim().is_empty());
            assert!(
                described,
                "{} / `{}` has no description",
                surface.server, tool.name
            );
            assert_eq!(
                tool.input_schema.get("type").and_then(Value::as_str),
                Some("object"),
                "{} / `{}`'s inputSchema root is not an object",
                surface.server,
                tool.name
            );
        }
    }
}

// ------------------------------------------------ the deep-research two-tool door

/// The two-tool interface, on every server, in the shape its contract fixes.
///
/// Deep-research clients do not call an arbitrary tool surface: they call
/// `search` for a list of documents and `fetch` to read one, and a server
/// without that pair is unreachable from that path entirely. So this is not a
/// style rule — a server that lost either name would still pass every other
/// check in this suite and simply stop being usable from one client family.
///
/// The single-string argument is the part most likely to erode. It is tempting
/// to add a `limit`, or a `portal`, or a filter, because every named tool here
/// has them; a client on this path can send none of them.
#[tokio::test]
async fn every_server_offers_search_and_fetch_with_one_string_argument() {
    let mut servers = 0;

    for surface in surfaces().await {
        servers += 1;
        for (name, argument) in [("search", "query"), ("fetch", "id")] {
            let tool = surface
                .tools
                .iter()
                .find(|t| t.name.as_ref() == name)
                .unwrap_or_else(|| {
                    panic!(
                        "{} does not offer `{name}`, so a deep-research client cannot \
                         reach it at all",
                        surface.server
                    )
                });

            let schema = schema_value(&tool.input_schema);
            let properties = schema
                .get("properties")
                .and_then(Value::as_object)
                .unwrap_or_else(|| panic!("{} / `{name}` takes no arguments", surface.server));

            let names: Vec<&String> = properties.keys().collect();
            assert_eq!(
                names,
                vec![&argument.to_owned()],
                "{} / `{name}` must take exactly one argument, `{argument}` — a client on \
                 this path can send nothing else",
                surface.server
            );
            assert_eq!(
                properties
                    .get(argument)
                    .and_then(|p| p.get("type"))
                    .and_then(Value::as_str),
                Some("string"),
                "{} / `{name}`'s `{argument}` must be a plain string",
                surface.server
            );

            let required = schema.get("required").and_then(Value::as_array);
            assert_eq!(
                required.map(|r| r.len()),
                Some(1),
                "{} / `{name}`'s only argument must be required; an optional one lets a \
                 client call it with nothing and get an answer it did not ask for",
                surface.server
            );
        }
    }

    assert_eq!(
        servers, 4,
        "expected all four server types to be checked, saw {servers}"
    );
}

/// The unions left in output schemas, beyond the caveat union every envelope carries.
///
/// `(tool, path)`, the path in `occurrences`' dotted form.
const CHOSEN_UNIONS: &[(&str, &str)] = &[
    // `DatastoreCoverage`: measured, or not measurable, with different fields.
    (
        "list_portals",
        "$.properties.data.items.properties.datastore_coverage",
    ),
    // `QueryOutcome`: rows, or "not in the DataStore" with a download URL.
    ("query_tabular_dataset", "$.properties.data"),
    // The statistics server's `Outcome` and `Frequency`.
    (
        "get_ins_observations",
        "$.properties.data.properties.outcome",
    ),
    (
        "get_ins_observations",
        "$.properties.data.properties.observations.properties.observations.items.properties.period.properties.frequency",
    ),
];

/// Where every envelope's caveat union sits.
const CAVEAT_UNION: &str = "$.properties.caveats.items";

/// Every `oneOf` in an output schema is one this file names (MCP-21).
///
/// This module's note used to say "nineteen", and there were thirty-one: the number
/// was written once and never checked. Now the list is the check, and a union added by
/// a new output type fails here until it is named — or flattened, which for a union
/// whose variants carry different fields would be a lie.
#[tokio::test]
async fn every_output_union_is_one_we_chose() {
    let mut found = Vec::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
            let Some(schema) = tool.output_schema.as_ref() else {
                continue;
            };
            let mut paths = Vec::new();
            occurrences(&schema_value(schema), "oneOf", "$".to_owned(), &mut paths);
            for path in paths {
                found.push((surface.server, tool.name.to_string(), path));
            }
        }
    }

    let unexpected: Vec<String> = found
        .iter()
        .filter(|(_, tool, path)| {
            path != CAVEAT_UNION && !CHOSEN_UNIONS.iter().any(|(t, p)| t == tool && p == path)
        })
        .map(|(server, tool, path)| format!("{server} / {tool}: {path}"))
        .collect();
    assert!(
        unexpected.is_empty(),
        "an output schema has a union nobody chose:\n{}",
        unexpected.join("\n")
    );

    for (tool, path) in CHOSEN_UNIONS {
        assert!(
            found.iter().any(|(_, t, p)| t == tool && p == path),
            "{tool}: {path} is listed here and no longer exists; remove it"
        );
    }
    let caveats = found.iter().filter(|(_, _, p)| p == CAVEAT_UNION).count();
    eprintln!(
        "{} output unions: {caveats} caveat unions, {} others",
        found.len(),
        found.len() - caveats
    );
}

/// Every input schema is closed, and says nothing a client cannot read (TOOL-08, MCP-23).
///
/// `additionalProperties: false` at the root, because dispatch refuses an argument the
/// tool does not declare; no `format` JSON Schema does not define (`schemars` wrote
/// Rust's `uint32` and `double` on twenty-nine arguments); and no `"default": null`,
/// which said nothing and cost seventy-one keys.
#[tokio::test]
async fn every_input_schema_is_closed_and_uses_only_standard_keywords() {
    const STANDARD_FORMATS: &[&str] = &["date", "date-time", "uri", "email"];
    let mut offenders = Vec::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
            let at = format!("{} / {}", surface.server, tool.name);
            let schema = schema_value(&tool.input_schema);
            if schema.get("additionalProperties") != Some(&Value::Bool(false)) {
                offenders.push(format!("{at}: root is not `additionalProperties: false`"));
            }
            let mut formats = Vec::new();
            occurrences(&schema, "format", "$".to_owned(), &mut formats);
            let mut defaults = Vec::new();
            occurrences(&schema, "default", "$".to_owned(), &mut defaults);
            let pointer = |path: &str| -> String {
                path.trim_start_matches('$')
                    .split('.')
                    .filter(|s| !s.is_empty())
                    .fold(String::new(), |acc, key| format!("{acc}/{key}"))
            };
            // `search_tunisian_open_data` has an argument *named* `format`: a key
            // under `properties` is a name, not the keyword.
            let keyword = |path: &String| !path.ends_with(".properties");
            for path in formats.iter().filter(|p| keyword(p)) {
                let value = schema
                    .pointer(&format!("{}/format", pointer(path)))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !STANDARD_FORMATS.contains(&value) {
                    offenders.push(format!("{at}: `format: {value}` at {path}"));
                }
            }
            for path in defaults.iter().filter(|p| keyword(p)) {
                if schema
                    .pointer(&format!("{}/default", pointer(path)))
                    .is_some_and(Value::is_null)
                {
                    offenders.push(format!("{at}: `default: null` at {path}"));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}
