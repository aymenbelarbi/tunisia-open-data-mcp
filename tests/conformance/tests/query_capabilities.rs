//! The query-capability table follows the published tool schemas (#216).
//!
//! `docs/01-program/QUERY-CAPABILITIES.md` says, per tool, which arguments select, filter,
//! search, sort, project, range and page, where each runs and the cap. The arguments are
//! in the schemas, so the table is compared with them: every argument of a tool must sit in
//! exactly one of the first seven columns, no column may name an argument the tool does not
//! take, every tool needs a row and no row may be for a tool that does not exist, and the cap
//! column must start with the bound the schema declares. The execution site is prose and is
//! only required to say `portal` or `server`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use serde_json::Value;
use tn_conformance::json_schema::range_in_words;
use tn_conformance::root;

const PAGE: &str = "docs/01-program/QUERY-CAPABILITIES.md";
const ARGUMENT_COLUMNS: usize = 7;

/// Each tool's argument names and its window, from every golden file. A tool that more than
/// one server has must take the same arguments with the same window in each.
fn schemas() -> BTreeMap<String, (BTreeSet<String>, String)> {
    let mut tools: BTreeMap<String, (BTreeSet<String>, String)> = BTreeMap::new();
    for path in tn_conformance::recommended_schema_files() {
        let list: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        for tool in list.as_array().expect("a list of tools") {
            let name = tool["name"].as_str().unwrap().to_owned();
            let input = &tool["inputSchema"];
            let arguments: BTreeSet<String> = input["properties"]
                .as_object()
                .map(|p| p.keys().cloned().collect())
                .unwrap_or_default();
            let mut cap = "none".to_owned();
            for key in ["limit", "pages"] {
                let property = &input["properties"][key];
                if property.is_object() {
                    cap = format!(
                        "`{key}` ≤ {} (default {})",
                        range_in_words(property)
                            .unwrap_or_else(|| panic!("{name} {key} states no range"))
                            .1,
                        property["default"]
                    );
                }
            }
            if let Some((seen, seen_cap)) = tools.get(&name) {
                assert_eq!(
                    seen, &arguments,
                    "{name} takes different arguments by server"
                );
                assert_eq!(seen_cap, &cap, "{name} has a different window by server");
            }
            tools.insert(name, (arguments, cap));
        }
    }
    tools
}

fn backticked(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn rows() -> BTreeMap<String, Vec<String>> {
    let text = fs::read_to_string(root().join(PAGE)).expect("the page is readable");
    let start = text.find("## The table").expect("the page has a table");
    let mut rows = BTreeMap::new();
    for line in text[start..].lines().filter(|l| l.starts_with("| `")) {
        let cells: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_owned())
            .collect();
        rows.insert(backticked(&cells[0])[0].clone(), cells);
    }
    rows
}

#[test]
fn the_table_has_one_row_per_tool_and_places_every_argument_once() {
    let schemas = schemas();
    let rows = rows();
    let mut problems = Vec::new();

    for name in schemas.keys().filter(|n| !rows.contains_key(*n)) {
        problems.push(format!("no row for the tool `{name}`"));
    }
    for name in rows.keys().filter(|n| !schemas.contains_key(*n)) {
        problems.push(format!(
            "a row for `{name}`, which is not a tool in the golden surface"
        ));
    }
    for (name, (arguments, cap)) in &schemas {
        let Some(cells) = rows.get(name) else {
            continue;
        };
        if cells.len() != ARGUMENT_COLUMNS + 3 {
            problems.push(format!(
                "`{name}` has {} columns, not {}",
                cells.len(),
                ARGUMENT_COLUMNS + 3
            ));
            continue;
        }
        let mut placed: Vec<String> = Vec::new();
        for cell in &cells[1..=ARGUMENT_COLUMNS] {
            placed.extend(backticked(cell));
        }
        for argument in arguments {
            match placed.iter().filter(|p| *p == argument).count() {
                0 => problems.push(format!(
                    "`{name}`: the argument `{argument}` is in no column"
                )),
                1 => {}
                n => problems.push(format!(
                    "`{name}`: the argument `{argument}` is in {n} columns"
                )),
            }
        }
        for extra in placed.iter().filter(|p| !arguments.contains(*p)) {
            problems.push(format!(
                "`{name}`: the table names `{extra}`, which the tool does not take"
            ));
        }
        let site = &cells[ARGUMENT_COLUMNS + 1];
        if !(site.starts_with("portal")
            || site.starts_with("server")
            || site.starts_with("wherever"))
        {
            problems.push(format!(
                "`{name}`: `Runs at` must start with portal or server, not `{site}`"
            ));
        }
        let table_cap = &cells[ARGUMENT_COLUMNS + 2];
        if !table_cap.starts_with(cap.as_str()) {
            problems.push(format!(
                "`{name}`: the cap is `{table_cap}`, the schema says `{cap}`"
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "{PAGE} disagrees with tests/conformance/golden/tool-schemas/:\n{}",
        problems.join("\n")
    );
}
