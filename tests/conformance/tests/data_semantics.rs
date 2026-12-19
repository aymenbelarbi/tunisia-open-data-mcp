//! The data-semantics reference covers every tool and cites code that exists (#234).
//!
//! `docs/07-reference/value-conventions.md` says, per result family, how types, nulls,
//! numbers, precision, dates and units behave, and gives each statement a status, the code
//! that does it and the test that shows it. This checks the structure the page promises:
//! every tool in the golden surface has a family, every family named has a section, every
//! statement has a status and its code and test cells name symbols that are defined in the
//! file they cite (or say `untested` / `none`), and the page says plainly that per-client
//! quotas, tenants and billing are not supported. It cannot check that a statement is true;
//! the test it cites does that.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use serde_json::Value;
use tn_conformance::root;

const PAGE: &str = "docs/07-reference/value-conventions.md";
const FAMILIES: &str = "## Result family, per tool";
const STATUSES: [&str; 3] = ["implemented", "intended", "unknown"];

fn page() -> String {
    fs::read_to_string(root().join(PAGE)).expect("the page is readable")
}

/// `(server, tool)` for every tool in the golden surface.
fn golden() -> Vec<(String, String)> {
    let dir = root().join("tests/conformance/golden/tool-schemas");
    let mut tools = Vec::new();
    for entry in fs::read_dir(dir).expect("golden directory").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let server = path.file_stem().unwrap().to_string_lossy().into_owned();
        let list: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for tool in list.as_array().expect("a list of tools") {
            tools.push((server.clone(), tool["name"].as_str().unwrap().to_owned()));
        }
    }
    tools
}

fn label(server: &str, name: &str, all: &[(String, String)]) -> String {
    if all.iter().filter(|(_, n)| n == name).count() > 1 {
        format!("`{name}` on `{server}`")
    } else {
        format!("`{name}`")
    }
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_owned())
        .collect()
}

/// The text of the section that starts at `heading`, up to the next heading of the same or a
/// higher level.
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("the page has no `{heading}` heading"));
    let rest = &text[start + heading.len()..];
    let level = heading.bytes().take_while(|b| *b == b'#').count();
    let mut end = rest.len();
    for hashes in 1..=level {
        let marker = format!("\n{} ", "#".repeat(hashes));
        if let Some(at) = rest.find(&marker) {
            end = end.min(at);
        }
    }
    &rest[..end]
}

fn defined(file: &str, symbol: &str) -> Result<(), String> {
    let source =
        fs::read_to_string(root().join(file)).map_err(|_| format!("`{file}` is not a file"))?;
    let found = ["fn", "struct", "enum", "const", "type", "trait"]
        .iter()
        .any(|kw| {
            let needle = format!("{kw} {symbol}");
            source.match_indices(&needle).any(|(at, _)| {
                !source[at + needle.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
            })
        });
    if found {
        Ok(())
    } else {
        Err(format!("`{symbol}` is not defined in `{file}`"))
    }
}

#[test]
fn every_tool_has_a_result_family_and_every_family_a_section() {
    let all = golden();
    let text = page();
    let mut rows: BTreeMap<String, String> = BTreeMap::new();
    for line in section(&text, FAMILIES)
        .lines()
        .filter(|l| l.starts_with('|'))
    {
        let c = cells(line);
        if c.len() == 2 && c[0].starts_with('`') {
            rows.insert(c[0].clone(), c[1].trim_matches('`').to_owned());
        }
    }
    let mut problems = Vec::new();
    let mut expected = BTreeSet::new();
    for (server, name) in &all {
        let l = label(server, name, &all);
        expected.insert(l.clone());
        match rows.get(&l) {
            None => problems.push(format!("no result family for {l}")),
            Some(family) => {
                if !text.contains(&format!("\n### `{family}`\n")) {
                    problems.push(format!("{l}: family `{family}` has no section"));
                }
            }
        }
    }
    for row in rows.keys().filter(|r| !expected.contains(*r)) {
        problems.push(format!("row {row} is not a tool in the golden surface"));
    }
    assert!(
        problems.is_empty(),
        "{PAGE}, \"Result family, per tool\", disagrees with the golden surface:\n{}",
        problems.join("\n")
    );
}

#[test]
fn every_statement_has_a_status_and_cites_code_and_tests_that_exist() {
    let text = page();
    let families = section(&text, "## The families");
    let mut problems = Vec::new();
    let mut statements = 0;
    for line in families.lines().filter(|l| l.starts_with('|')) {
        let c = cells(line);
        if c.len() != 5 || c[0] == "Topic" || c[0].starts_with("---") {
            continue;
        }
        statements += 1;
        let topic = &c[0];
        if !STATUSES.contains(&c[2].as_str()) {
            problems.push(format!(
                "{topic}: status `{}` is not one of {STATUSES:?}",
                c[2]
            ));
        }
        for (cell, none) in [(&c[3], "none"), (&c[4], "untested")] {
            if cell == none {
                continue;
            }
            for entry in cell.split(',').map(|e| e.trim().trim_matches('`')) {
                match entry.split_once('#') {
                    None => problems.push(format!("{topic}: `{entry}` is not `file#symbol`")),
                    Some((file, symbol)) => {
                        if let Err(e) = defined(file, symbol) {
                            problems.push(format!("{topic}: {e}"));
                        }
                    }
                }
            }
        }
    }
    assert!(statements >= 40, "only {statements} statements were found");
    assert!(
        problems.is_empty(),
        "{PAGE} has statements that do not hold together:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_page_says_quotas_tenants_and_billing_are_not_supported() {
    assert!(
        page().contains("Per-client quotas, tenants and billing are not supported."),
        "{PAGE} must state that per-client quotas, tenants and billing are not supported"
    );
}

fn schema(server: &str, tool: &str) -> Value {
    let list: Value = serde_json::from_str(
        &fs::read_to_string(root().join(format!(
            "tests/conformance/golden/tool-schemas/{server}.json"
        )))
        .unwrap(),
    )
    .unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == tool)
        .unwrap_or_else(|| panic!("no tool {tool}"))["outputSchema"]
        .clone()
}

/// The first property called `name` anywhere under `schema`, through branches and items.
fn find(schema: &Value, name: &str) -> Option<Value> {
    if let Some(found) = schema["properties"].get(name) {
        return Some(found.clone());
    }
    let mut next: Vec<&Value> = Vec::new();
    if let Some(props) = schema["properties"].as_object() {
        next.extend(props.values());
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(branches) = schema[key].as_array() {
            next.extend(branches);
        }
    }
    if schema["items"].is_object() {
        next.push(&schema["items"]);
    }
    next.into_iter().find_map(|child| find(child, name))
}

fn nullable(property: &Value) -> bool {
    match &property["type"] {
        Value::Array(types) => types.iter().any(|t| t == "null"),
        Value::String(t) => t == "null",
        _ => false,
    }
}

/// `field -> presence` as the dictionary words it, from an object schema.
fn presence(object: &Value) -> BTreeMap<String, String> {
    let required: Vec<&str> = object["required"]
        .as_array()
        .map(|r| r.iter().map(|v| v.as_str().unwrap()).collect())
        .unwrap_or_default();
    object["properties"]
        .as_object()
        .expect("an object schema")
        .iter()
        .map(|(name, property)| {
            let words = match (required.contains(&name.as_str()), nullable(property)) {
                (true, false) => "always",
                (true, true) => "always, `null` when empty",
                (false, _) => "omitted when empty",
            };
            (name.clone(), words.to_owned())
        })
        .collect()
}

#[test]
fn the_record_dictionaries_name_the_fields_and_presence_of_the_schemas() {
    let text = page();
    let dictionary = section(&text, "## Field dictionary");
    let cases = [
        (
            "### Climate reading: `get_climate_observations`, `data.observations[]`",
            find(
                &schema("tn-opendata-mcp", "get_climate_observations"),
                "observations",
            )
            .unwrap()["items"]
                .clone(),
        ),
        (
            "### Taxi line: `find_taxi_lines`, `data.lines[]`",
            find(&schema("tn-opendata-mcp", "find_taxi_lines"), "lines").unwrap()["items"].clone(),
        ),
        (
            "### INS series: `get_ins_observations`, `data.series[]`",
            find(&schema("tn-ins-mcp", "get_ins_observations"), "series").unwrap()["items"].clone(),
        ),
        (
            "### INS point: `get_ins_observations`, `data.series[].points[]`",
            find(&schema("tn-ins-mcp", "get_ins_observations"), "points").unwrap()["items"].clone(),
        ),
    ];
    let mut problems = Vec::new();
    for (heading, object) in cases {
        let mut documented = BTreeMap::new();
        for line in section(dictionary, heading)
            .lines()
            .filter(|l| l.starts_with('|'))
        {
            let c = cells(line);
            if c.len() == 4 && c[0].starts_with('`') {
                if c[3].is_empty() {
                    problems.push(format!("{heading}: {} has no meaning", c[0]));
                }
                documented.insert(c[0].trim_matches('`').to_owned(), c[2].clone());
            }
        }
        if documented != presence(&object) {
            problems.push(format!(
                "{heading}: the table says {documented:?}, the schema says {:?}",
                presence(&object)
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
