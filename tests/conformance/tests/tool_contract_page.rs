//! The tool-contract tables in the tool reference follow the golden schemas (#215).
//!
//! `docs/04-ops-reference/TOOL-REFERENCE.md` carries two tables per tool: what it takes and
//! what its `data` holds. The argument names, the window (`limit` or `pages`) and the
//! split of output fields into always present, `null` when absent and omitted when absent
//! are read from `golden/tool-schemas/`, so they are recomputed here and compared with the
//! page. A tool added to the golden surface without a row, a row for a tool that is gone,
//! an argument added or removed, a changed bound or a field that moves between those three
//! groups, each fails this test until the page is updated. The columns that say what
//! `limit` counts, the order and the continuation are prose and cannot be derived; they
//! are only required to be present.
//!
//! The per-server tables further down (`## `tn-opendata-mcp`` onward) name each tool's arguments,
//! which are required and the bounds in brackets; `the_per_server_argument_columns_follow_the_golden_schemas`
//! compares them (#239). The README holds no argument table.
//!
//! To regenerate the derived columns, run this test with `TN_WRITE_TOOL_TABLES=<file>`:
//! it writes both tables there.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use serde_json::Value;
use tn_conformance::json_schema::range_in_words;
use tn_conformance::root;

const PAGE: &str = "docs/04-ops-reference/TOOL-REFERENCE.md";
const INPUTS: &str = "### Inputs, window, order and continuation, per tool";
const OUTPUTS: &str = "### Output fields, per tool";
const STEPS: &str = "## What each tool does to the data";
const OWNERS: &str = "### Which fields the interface owns";

struct Tool {
    server: String,
    name: String,
    input: Value,
    output: Value,
}

fn golden() -> Vec<Tool> {
    let files = tn_conformance::recommended_schema_files();
    let mut tools = Vec::new();
    for file in files {
        let server = file.file_stem().unwrap().to_string_lossy().into_owned();
        let list: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for tool in list.as_array().expect("a list of tools") {
            tools.push(Tool {
                server: server.clone(),
                name: tool["name"].as_str().unwrap().to_owned(),
                input: tool["inputSchema"].clone(),
                output: tool["outputSchema"].clone(),
            });
        }
    }
    tools
}

/// The label of a row: the tool name, with its server when more than one server has it.
fn label(tool: &Tool, all: &[Tool]) -> String {
    if all.iter().filter(|t| t.name == tool.name).count() > 1 {
        format!("`{}` on `{}`", tool.name, tool.server)
    } else {
        format!("`{}`", tool.name)
    }
}

fn nullable(property: &Value) -> bool {
    let typed = match &property["type"] {
        Value::String(t) => t == "null",
        Value::Array(types) => types.iter().any(|t| t == "null"),
        _ => false,
    };
    typed
        || ["oneOf", "anyOf"].iter().any(|key| {
            property[key]
                .as_array()
                .is_some_and(|branches| branches.iter().any(nullable))
        })
}

fn list(names: &[String], bold: &[String]) -> String {
    if names.is_empty() {
        return "none".to_owned();
    }
    names
        .iter()
        .map(|n| {
            if bold.contains(n) {
                format!("**`{n}`**")
            } else {
                format!("`{n}`")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn arguments(tool: &Tool) -> String {
    let names: Vec<String> = tool.input["properties"]
        .as_object()
        .map(|p| p.keys().cloned().collect())
        .unwrap_or_default();
    let required: Vec<String> = tool.input["required"]
        .as_array()
        .map(|r| r.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default();
    list(&names, &required)
}

fn window(tool: &Tool) -> String {
    let mut parts = Vec::new();
    for name in ["limit", "pages"] {
        let p = &tool.input["properties"][name];
        if p.is_object() {
            let (lowest, highest) =
                range_in_words(p).unwrap_or_else(|| panic!("`{name}` states no range: {p}"));
            parts.push(format!(
                "`{name}` {lowest}–{highest}, default {}",
                p["default"]
            ));
        }
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("; ")
    }
}

/// The schemas of the objects `data` can be: one, or each branch of a `oneOf`, and the
/// items of a list.
fn variants(output: &Value) -> Vec<Value> {
    let data = output["properties"]
        .get("data")
        .cloned()
        .unwrap_or_else(|| output.clone());
    let data = if data["type"] == "array" {
        data["items"].clone()
    } else {
        data
    };
    match data["oneOf"].as_array() {
        Some(branches) => branches.clone(),
        None => vec![data],
    }
}

/// `(always present, present and `null` when empty, may be omitted)`.
///
/// Read from the schema: a field is `required` when the server always writes it, which for
/// an `Option` without `skip_serializing_if` means writing `null`; a field that is not
/// required is left out when it has no value.
fn fields(tool: &Tool) -> (String, String, String) {
    let branches = variants(&tool.output);
    // For each field: required in every branch, nullable in any, and in how many branches.
    let mut names: BTreeMap<String, (bool, bool, usize)> = BTreeMap::new();
    for branch in &branches {
        let required: Vec<&str> = branch["required"]
            .as_array()
            .map(|r| r.iter().map(|v| v.as_str().unwrap()).collect())
            .unwrap_or_default();
        for (name, property) in branch["properties"].as_object().into_iter().flatten() {
            let entry = names.entry(name.clone()).or_insert((true, false, 0));
            entry.0 &= required.contains(&name.as_str());
            entry.1 |= nullable(property);
            entry.2 += 1;
        }
    }
    let (mut present, mut null, mut omitted) = (Vec::new(), Vec::new(), Vec::new());
    for (name, (required_everywhere, is_null, seen)) in names {
        if !(required_everywhere && seen == branches.len()) {
            omitted.push(name);
        } else if is_null {
            null.push(name);
        } else {
            present.push(name);
        }
    }
    (list(&present, &[]), list(&null, &[]), list(&omitted, &[]))
}

fn expected_inputs(all: &[Tool]) -> BTreeMap<String, (String, String)> {
    all.iter()
        .map(|t| (label(t, all), (arguments(t), window(t))))
        .collect()
}

fn expected_outputs(all: &[Tool]) -> BTreeMap<String, (String, String, String)> {
    all.iter()
        .map(|t| {
            let (a, b, c) = fields(t);
            (label(t, all), (a, b, c))
        })
        .collect()
}

/// The data rows of the table that follows `heading`, each split into trimmed cells.
fn table(text: &str, heading: &str) -> BTreeMap<String, Vec<String>> {
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("the page has no `{heading}` heading"));
    let rest = &text[start + heading.len()..];
    let end = rest.find("\n#").unwrap_or(rest.len());
    let mut rows = BTreeMap::new();
    for line in rest[..end].lines().filter(|l| l.starts_with('|')) {
        let cells: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_owned())
            .collect();
        if cells[0].starts_with('`') {
            rows.insert(cells[0].clone(), cells);
        }
    }
    rows
}

fn page() -> String {
    fs::read_to_string(root().join(PAGE)).expect("the tool reference is readable")
}

#[test]
fn every_golden_tool_has_a_row_and_its_derived_columns_are_current() {
    let all = golden();
    let text = page();

    if let Ok(path) = std::env::var("TN_WRITE_TOOL_TABLES") {
        let mut out = String::new();
        for (name, (args, win)) in expected_inputs(&all) {
            writeln!(out, "| {name} | {args} | {win} | TODO | TODO | TODO |").unwrap();
        }
        out.push('\n');
        for (name, (a, b, c)) in expected_outputs(&all) {
            writeln!(out, "| {name} | {a} | {b} | {c} |").unwrap();
        }
        fs::write(path, out).unwrap();
    }

    let inputs = table(&text, INPUTS);
    let expected = expected_inputs(&all);
    let mut problems = Vec::new();
    for (name, (args, win)) in &expected {
        match inputs.get(name) {
            None => problems.push(format!("inputs: no row for {name}")),
            Some(cells) => {
                if cells.len() != 6 {
                    problems.push(format!("inputs: {name} has {} columns, not 6", cells.len()));
                    continue;
                }
                if &cells[1] != args {
                    problems.push(format!(
                        "inputs: {name} arguments are `{}`, expected `{args}`",
                        cells[1]
                    ));
                }
                if &cells[2] != win {
                    problems.push(format!(
                        "inputs: {name} window is `{}`, expected `{win}`",
                        cells[2]
                    ));
                }
                for (i, what) in [
                    (3, "what `limit` counts"),
                    (4, "order"),
                    (5, "continuation"),
                ] {
                    if cells[i].is_empty() || cells[i] == "TODO" {
                        problems.push(format!("inputs: {name} has no {what}"));
                    }
                }
            }
        }
    }
    for name in inputs.keys().filter(|n| !expected.contains_key(*n)) {
        problems.push(format!(
            "inputs: row {name} is not a tool in the golden surface"
        ));
    }

    let outputs = table(&text, OUTPUTS);
    let expected = expected_outputs(&all);
    for (name, (a, b, c)) in &expected {
        match outputs.get(name) {
            None => problems.push(format!("outputs: no row for {name}")),
            Some(cells) => {
                let want = [a, b, c];
                for (i, want) in want.iter().enumerate() {
                    if cells.get(i + 1) != Some(*want) {
                        problems.push(format!(
                            "outputs: {name} column {} is `{}`, expected `{want}`",
                            i + 2,
                            cells.get(i + 1).map_or("", String::as_str)
                        ));
                    }
                }
            }
        }
    }
    for name in outputs.keys().filter(|n| !expected.contains_key(*n)) {
        problems.push(format!(
            "outputs: row {name} is not a tool in the golden surface"
        ));
    }

    assert!(
        problems.is_empty(),
        "{PAGE} disagrees with tests/conformance/golden/tool-schemas/ (regenerate the derived \
         columns with TN_WRITE_TOOL_TABLES=<file>):\n{}",
        problems.join("\n")
    );
}

/// The names in a cell of backticked fields: `a`, `b`; or `none`.
fn names(cell: &str) -> Vec<String> {
    cell.split(',')
        .map(|n| n.trim().trim_matches('`').to_owned())
        .filter(|n| !n.is_empty() && n != "none")
        .collect()
}

/// #203: every field of every tool's `data` is classed as interface-owned or source-owned,
/// in exactly one of the two columns, and the page names no field the schema does not have.
#[test]
fn every_output_field_is_classified_as_interface_or_source_owned() {
    let all = golden();
    let owners = table(&page(), OWNERS);
    let mut problems = Vec::new();
    let mut labels = Vec::new();
    for tool in &all {
        let name = label(tool, &all);
        labels.push(name.clone());
        let Some(cells) = owners.get(&name) else {
            problems.push(format!("no ownership row for {name}"));
            continue;
        };
        if cells.len() != 4 {
            problems.push(format!("{name} has {} columns, not 4", cells.len()));
            continue;
        }
        if cells[3].is_empty() || cells[3] == "TODO" {
            problems.push(format!(
                "{name} does not say which nested fields are the other kind"
            ));
        }
        let mut schema: Vec<String> = variants(&tool.output)
            .iter()
            .flat_map(|b| {
                b["properties"]
                    .as_object()
                    .map(|p| p.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default()
            })
            .collect();
        schema.sort();
        schema.dedup();
        let (interface, source) = (names(&cells[1]), names(&cells[2]));
        for field in interface.iter().filter(|f| source.contains(f)) {
            problems.push(format!("{name}: `{field}` is in both columns"));
        }
        let mut classed: Vec<String> = interface.into_iter().chain(source).collect();
        classed.sort();
        classed.dedup();
        if classed != schema {
            problems.push(format!(
                "{name}: classed fields {classed:?} are not the schema's fields {schema:?}"
            ));
        }
    }
    for row in owners.keys().filter(|r| !labels.contains(r)) {
        problems.push(format!("row {row} is not a tool in the golden surface"));
    }
    assert!(
        problems.is_empty(),
        "{PAGE}, \"Which fields the interface owns\", disagrees with the golden schemas:\n{}",
        problems.join("\n")
    );
}

/// #185: every tool has a row naming what it does to the data, and every `file#symbol` the row
/// cites is a function, type or constant defined in that file.
#[test]
fn every_tool_has_a_transformations_row_with_symbols_that_exist() {
    let all = golden();
    let text = page();
    let rows = table(&text, STEPS);
    let mut problems = Vec::new();
    let mut labels = Vec::new();
    for tool in &all {
        let name = label(tool, &all);
        labels.push(name.clone());
        let Some(cells) = rows.get(&name) else {
            problems.push(format!("no transformations row for {name}"));
            continue;
        };
        if cells.len() != 4 || cells[1..3].iter().any(String::is_empty) {
            problems.push(format!("{name}: the row needs four filled columns"));
            continue;
        }
        let cited: Vec<&str> = cells[3]
            .split(',')
            .map(|c| c.trim().trim_matches('`'))
            .collect();
        if cited.iter().all(|c| c.is_empty()) {
            problems.push(format!("{name} cites no code"));
        }
        for entry in cited.into_iter().filter(|c| !c.is_empty()) {
            let Some((file, symbol)) = entry.split_once('#') else {
                problems.push(format!("{name}: `{entry}` is not `file#symbol`"));
                continue;
            };
            let Ok(source) = fs::read_to_string(root().join(file)) else {
                problems.push(format!("{name}: `{file}` does not exist"));
                continue;
            };
            let defined = ["fn", "struct", "enum", "const", "type", "trait"]
                .iter()
                .any(|kw| {
                    let needle = format!("{kw} {symbol}");
                    source.match_indices(&needle).any(|(at, _)| {
                        !source[at + needle.len()..]
                            .starts_with(|c: char| c.is_alphanumeric() || c == '_')
                    })
                });
            if !defined {
                problems.push(format!("{name}: `{symbol}` is not defined in `{file}`"));
            }
        }
    }
    for row in rows.keys().filter(|r| !labels.contains(r)) {
        problems.push(format!("row {row} is not a tool in the golden surface"));
    }
    assert!(
        problems.is_empty(),
        "{PAGE}, \"What each tool does to the data\", disagrees with the tools or the code:\n{}",
        problems.join("\n")
    );
}

/// The digits that end `before` or start `after`, as a number.
fn digits_before(before: &str) -> Option<f64> {
    let tail: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    tail.parse().ok()
}

fn digits_after(after: &str) -> Option<f64> {
    let head: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    head.parse().ok()
}

/// Splits a cell at the commas that are not inside parentheses.
fn top_level_items(cell: &str) -> Vec<String> {
    let (mut items, mut depth, mut current) = (Vec::new(), 0_i32, String::new());
    for c in cell.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                items.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    items.push(current);
    items.into_iter().map(|i| i.trim().to_owned()).collect()
}

/// #239: the per-server tables of the page name each tool's arguments, which are required,
/// and the bounds and defaults the prose states in brackets; each is compared with the
/// input schema. A bound is compared only where the schema states it; a prose default the
/// schema does not carry (`within_km`, `from_page`) is left to the reader.
#[test]
fn the_per_server_argument_columns_follow_the_golden_schemas() {
    let all = golden();
    let text = page();
    let from = text
        .find("## `tn-opendata-mcp`")
        .expect("the per-server sections");
    let mut rows = BTreeMap::new();
    for line in text[from..].lines().filter(|l| l.starts_with("| `")) {
        let cells: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_owned())
            .collect();
        rows.insert(cells[0].clone(), cells);
    }
    let mut problems = Vec::new();
    let mut checked = 0;
    for (label, cells) in &rows {
        let name = label.trim_matches('`');
        let Some(tool) = all.iter().find(|t| t.name == name) else {
            continue;
        };
        let Some(raw) = cells.iter().rev().find(|c| !c.is_empty()) else {
            continue;
        };
        let mut cell = raw.clone();
        if let Some(other) = cell.strip_prefix("same as ") {
            cell = rows
                .get(other.trim())
                .and_then(|c| c.last().cloned())
                .unwrap_or_default();
        }
        checked += 1;
        let schema_names: Vec<String> = tool.input["properties"]
            .as_object()
            .map(|p| p.keys().cloned().collect())
            .unwrap_or_default();
        let required: Vec<String> = tool.input["required"]
            .as_array()
            .map(|r| r.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
            .unwrap_or_default();
        let mut named = Vec::new();
        for item in top_level_items(&cell) {
            if item == "none" {
                continue;
            }
            let Some(open) = item.find('`') else {
                problems.push(format!("{name}: `{item}` names no argument"));
                continue;
            };
            let arg = item[open + 1..]
                .split('`')
                .next()
                .unwrap_or_default()
                .to_owned();
            let bold = item.starts_with("**");
            if bold != required.contains(&arg) {
                problems.push(format!(
                    "{name}: `{arg}` is {} on the page but {} in the schema",
                    if bold { "required" } else { "optional" },
                    if required.contains(&arg) {
                        "required"
                    } else {
                        "optional"
                    }
                ));
            }
            let property = &tool.input["properties"][&arg];
            let prose = item.split_once('(').map_or("", |(_, rest)| rest);
            // A count's bounds are in its description, every other argument's are keywords.
            let range = range_in_words(property);
            let stated = |key: &str| match (key, range) {
                ("minimum", Some((lowest, _))) => Some(lowest as f64),
                ("maximum", Some((_, highest))) => Some(highest as f64),
                _ => property[key].as_f64(),
            };
            if let Some(dash) = prose.find('–') {
                let (lo, hi) = (
                    digits_before(&prose[..dash]),
                    digits_after(&prose[dash + '–'.len_utf8()..]),
                );
                for (key, got) in [("minimum", lo), ("maximum", hi)] {
                    if let (Some(want), Some(got)) = (stated(key), got)
                        && (want - got).abs() > f64::EPSILON
                    {
                        problems.push(format!(
                            "{name}: `{arg}` {key} is {got} on the page, {want} in the schema"
                        ));
                    }
                }
            }
            if let Some(at) = prose.find("default ") {
                let rest = &prose[at + "default ".len()..];
                if let (Some(want), Some(got)) = (stated("default"), digits_after(rest))
                    && (want - got).abs() > f64::EPSILON
                {
                    problems.push(format!(
                        "{name}: `{arg}` default is {got} on the page, {want} in the schema"
                    ));
                }
                if let (Some(want), Some(got)) = (
                    property["default"].as_str(),
                    rest.strip_prefix('`').and_then(|r| r.split('`').next()),
                ) && want != got
                {
                    problems.push(format!(
                        "{name}: `{arg}` default is `{got}` on the page, `{want}` in the schema"
                    ));
                }
            }
            if let Some(at) = prose.find("at most ")
                && let (Some(want), Some(got)) = (
                    property["maxItems"].as_f64(),
                    digits_after(&prose[at + "at most ".len()..]),
                )
                && (want - got).abs() > f64::EPSILON
            {
                problems.push(format!(
                    "{name}: `{arg}` allows {got} items on the page, {want} in the schema"
                ));
            }
            named.push(arg);
        }
        let mut named_sorted = named.clone();
        named_sorted.sort();
        let mut expected = schema_names;
        expected.sort();
        if named_sorted != expected {
            problems.push(format!(
                "{name}: the page names arguments {named_sorted:?}, the schema has {expected:?}"
            ));
        }
    }
    // A tool whose per-server row was deleted would otherwise go unchecked (#239). `search`
    // and `fetch` are described once, for all four servers, and their argument cells are
    // derived from the schemas in the first table.
    for tool in &all {
        if tool.name != "search"
            && tool.name != "fetch"
            && !rows.contains_key(&format!("`{}`", tool.name))
        {
            problems.push(format!(
                "{}: no row in the per-server tables, so its arguments are not checked",
                tool.name
            ));
        }
    }
    assert!(
        checked >= 25,
        "only {checked} per-server rows were found; the table layout changed"
    );
    assert!(
        problems.is_empty(),
        "{PAGE}, the per-server tables, disagree with the golden schemas:\n{}",
        problems.join("\n")
    );
}

/// #239: the README holds no argument tables; the page above is the reference. A table with
/// an arguments column in the README would be unchecked, so it is refused here.
#[test]
fn the_readme_holds_no_unchecked_argument_table() {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let offenders: Vec<&str> = readme
        .lines()
        .filter(|l| l.starts_with('|') && l.to_lowercase().contains("arguments"))
        .collect();
    assert!(
        offenders.is_empty(),
        "README.md has an argument table the guards do not read; put it in {PAGE}: {offenders:?}"
    );
}

// ---- Quality signals and the not-measured list (#361, ADR-0004) -----------------------------

/// The snake_case tags of `Caveat` in the Rust source, in declaration order.
fn envelope_caveat_tags() -> Vec<String> {
    let source = fs::read_to_string(root().join("crates/tn-mcp-common/src/envelope.rs")).unwrap();
    let body = source
        .split("pub enum Caveat {")
        .nth(1)
        .expect("the Caveat enum")
        .split("\n}\n")
        .next()
        .unwrap();
    body.lines()
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .filter_map(|l| {
            let name: String = l
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            name.chars().next().filter(char::is_ascii_uppercase)?;
            let mut tag = String::new();
            for (i, c) in name.chars().enumerate() {
                if c.is_ascii_uppercase() && i > 0 {
                    tag.push('_');
                }
                tag.push(c.to_ascii_lowercase());
            }
            Some(tag)
        })
        .collect()
}

/// The tags named in the first column of the README's caveat table.
fn readme_caveat_tags() -> Vec<String> {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    readme
        .lines()
        .skip_while(|l| !l.starts_with("| Caveat |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .filter_map(|l| l.split('|').nth(1))
        .map(|c| c.trim().trim_matches('`').to_owned())
        .collect()
}

/// Every tool family that returns the envelope advertises the committed signals: the
/// `source` block with `retrieved_at` (timeliness), `caveats` whose tags are exactly the
/// envelope's (completeness, parse validity), and `warnings`. `search` and `fetch` have
/// their own shapes and are exempt, as the README says.
#[test]
fn every_enveloped_tool_advertises_the_committed_quality_signals() {
    let tags = envelope_caveat_tags();
    assert!(tags.len() >= 6, "found {tags:?} in envelope.rs");
    let mut checked = 0;
    let mut problems = Vec::new();
    for tool in golden() {
        let props = &tool.output["properties"];
        if props.get("data").is_none() {
            continue;
        }
        checked += 1;
        let who = format!("{} on {}", tool.name, tool.server);
        if props["source"]["properties"].get("retrieved_at").is_none() {
            problems.push(format!("{who}: no source.retrieved_at"));
        }
        if props.get("warnings").is_none() {
            problems.push(format!("{who}: no warnings"));
        }
        let advertised: Vec<String> = props["caveats"]["items"]["properties"]["caveat"]["enum"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        if advertised != tags {
            problems.push(format!(
                "{who}: caveat tags {advertised:?}, envelope has {tags:?}"
            ));
        }
    }
    assert!(checked >= 25, "only {checked} enveloped tools were found");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The README's caveat table names the envelope's tags and no others.
#[test]
fn the_readme_caveat_table_matches_the_envelope() {
    assert_eq!(readme_caveat_tags(), envelope_caveat_tags());
}

/// ADR-0004 decision 3 lists what is not measured. The README and the compatibility policy
/// must state each item, so the list cannot drift from the record.
#[test]
fn the_not_measured_list_is_stated_wherever_the_decision_says() {
    let items = [
        "accuracy",
        "referential integrity",
        "uniqueness",
        "validity of single records",
        "any confidence figure",
        "completeness of a whole dataset",
        "whether models act on caveats",
    ];
    for path in [
        "docs/05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md",
        "README.md",
        "docs/01-program/COMPATIBILITY.md",
    ] {
        let text =
            tn_conformance::collapse_whitespace(&fs::read_to_string(root().join(path)).unwrap())
                .to_lowercase();
        for item in items {
            assert!(
                text.contains(item),
                "{path} does not state that {item} is not measured"
            );
        }
    }
}

// ---- The current-view-only limit is stated (#373, ADR-0010 option H1) -----------------------

/// The limit is stated in every binary's golden instructions (the tool text a client is
/// sent), in the README, in the tool reference and in the known limitations. Removing the
/// statement from any of them fails here.
#[test]
fn the_current_view_only_limit_is_stated_to_users_and_clients() {
    let dir = root().join("tests/conformance/golden/instructions");
    let mut seen = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = tn_conformance::collapse_whitespace(&fs::read_to_string(&path).unwrap());
        assert!(
            text.contains("current view only") && text.contains("as-known-at"),
            "{} no longer states the current-view-only limit",
            path.display()
        );
        seen += 1;
    }
    assert_eq!(seen, 8, "one instructions golden per binary");
    for (path, needle) in [
        ("README.md", "as-known-at"),
        (PAGE, "They keep no history"),
        (
            "docs/04-ops-reference/KNOWN-LIMITATIONS.md",
            "### The servers show the current view only",
        ),
    ] {
        let text = fs::read_to_string(root().join(path)).unwrap();
        assert!(text.contains(needle), "{path} lost `{needle}`");
    }
}
