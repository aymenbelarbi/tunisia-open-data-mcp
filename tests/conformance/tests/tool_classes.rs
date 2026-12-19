//! Every tool is classed as `platform` or `domain`, and the class matches the tool (#356).
//!
//! Decision 4 of ADR-0001 asks for the table and for this guard. A `platform` tool takes a
//! `portal` argument and works on any portal of its kind, or is the shared `search` and
//! `fetch` pair; a `domain` tool is bound to one source. The table is
//! `golden/tool-classes.txt`; the tools are those of `golden/tool-surface.txt`; the
//! arguments are read from the recorded schemas in `golden/tool-schemas/`.
//!
//! Without the guard a tool added to the surface would have no class, and the boundary
//! the decision draws (a domain capability is supported only where it appears in the
//! table) would be a sentence nobody checks.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use tn_conformance::root;

/// The platform tools that take no `portal` argument, and why each is still platform.
const PLATFORM_WITHOUT_PORTAL: &[(&str, &str)] = &[
    ("fetch", "half of the shared search and fetch pair"),
    ("search", "half of the shared search and fetch pair"),
    (
        "list_portals",
        "it lists the values the portal argument takes",
    ),
];

fn lines(file: &str) -> Vec<String> {
    std::fs::read_to_string(root().join("tests/conformance/golden").join(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"))
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// `tool -> class`, as the table has it.
fn classes() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in lines("tool-classes.txt") {
        let mut parts = line.split_whitespace();
        let (Some(tool), Some(class), None) = (parts.next(), parts.next(), parts.next()) else {
            panic!("tool-classes.txt: `{line}` is not `<tool> <class>`");
        };
        assert!(
            matches!(class, "platform" | "domain"),
            "tool-classes.txt: `{tool}` has the class `{class}`; it is `platform` or `domain`"
        );
        assert!(
            out.insert(tool.to_owned(), class.to_owned()).is_none(),
            "tool-classes.txt: `{tool}` is listed twice"
        );
    }
    out
}

/// The tools of the published surface, each once.
fn surface() -> BTreeSet<String> {
    lines("tool-surface.txt")
        .iter()
        .filter_map(|line| line.split_whitespace().nth(1).map(str::to_owned))
        .collect()
}

/// `tool -> whether any recorded schema of it has a `portal` argument`.
fn takes_portal() -> BTreeMap<String, bool> {
    let dir = root().join("tests/conformance/golden/tool-schemas");
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(&dir)
        .expect("golden/tool-schemas")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a schema file");
        let tools: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        for tool in tools.as_array().expect("a list of tools") {
            let name = tool
                .get("name")
                .and_then(serde_json::Value::as_str)
                .expect("a tool name")
                .to_owned();
            let portal = tool.pointer("/inputSchema/properties/portal").is_some();
            *out.entry(name).or_insert(false) |= portal;
        }
    }
    out
}

#[test]
fn every_tool_has_one_class_and_no_class_names_a_tool_that_is_gone() {
    let classes = classes();
    let surface = surface();
    assert!(
        surface.len() > 20,
        "tool-surface.txt was not read: {surface:?}"
    );

    let unclassed: Vec<_> = surface
        .iter()
        .filter(|t| !classes.contains_key(*t))
        .collect();
    assert!(
        unclassed.is_empty(),
        "these tools are in golden/tool-surface.txt and have no line in golden/tool-classes.txt: \
         {unclassed:?}\n\nAdd `<tool> platform` or `<tool> domain`; the rule is at the top of \
         the file."
    );
    let gone: Vec<_> = classes.keys().filter(|t| !surface.contains(*t)).collect();
    assert!(
        gone.is_empty(),
        "golden/tool-classes.txt names tools that are no longer in golden/tool-surface.txt: {gone:?}"
    );
}

#[test]
fn the_table_is_sorted() {
    let listed: Vec<String> = lines("tool-classes.txt");
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(listed, sorted, "golden/tool-classes.txt is not sorted");
}

/// The class is not free text: it follows from the tool's arguments.
#[test]
fn a_class_agrees_with_the_recorded_schema() {
    let takes_portal = takes_portal();
    for (tool, class) in classes() {
        let portal = *takes_portal
            .get(&tool)
            .unwrap_or_else(|| panic!("`{tool}` has no recorded schema in golden/tool-schemas"));
        let excepted = PLATFORM_WITHOUT_PORTAL
            .iter()
            .any(|(name, _)| *name == tool);
        match class.as_str() {
            "platform" => assert!(
                portal || excepted,
                "`{tool}` is classed platform, takes no `portal` argument and is not one of the \
                 stated exceptions {PLATFORM_WITHOUT_PORTAL:?}"
            ),
            _ => assert!(
                !portal && !excepted,
                "`{tool}` is classed domain, but it takes a `portal` argument or is a stated \
                 platform exception: a tool that works on any portal is a platform tool"
            ),
        }
    }
}
