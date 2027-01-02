//! Every tool states how many upstream requests one call makes, and the reference says the same (#362).
//!
//! The table is `golden/request-ceilings.txt`. The counts themselves are held by the crate
//! tests named `request_ceilings`, which call each tool against a counting local server and
//! compare the count with the line. This suite holds the rest: every tool of the surface has
//! a line, a tool that composes several reads or takes several identifiers reports failure
//! per item, and `docs/04-ops-reference/TOOL-REFERENCE.md` states each ceiling.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use tn_conformance::root;

struct Line {
    server: String,
    tool: String,
    shape: String,
    ceiling: u32,
    failure: String,
}

/// The composing tools that fail whole, and why. A listing read page after page builds one
/// index, and an index with a missing page would drop datasets without saying so: the crawl
/// refuses to keep it, serves the last complete one, and fails the call that needed it.
const COMPOSES_AND_FAILS_WHOLE: &[(&str, &str)] = &[
    ("tn-interieur-mcp", "search"),
    ("tn-interieur-mcp", "search_interior_datasets"),
];

fn lines(file: &str) -> Vec<String> {
    std::fs::read_to_string(root().join("tests/conformance/golden").join(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"))
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

fn table() -> Vec<Line> {
    lines("request-ceilings.txt")
        .iter()
        .map(|line| {
            let p: Vec<&str> = line.split_whitespace().collect();
            let [server, tool, shape, ceiling, failure] = p[..] else {
                panic!("request-ceilings.txt: `{line}` is not `<server> <tool> <shape> <ceiling> <failure>`");
            };
            Line {
                server: server.to_owned(),
                tool: tool.to_owned(),
                shape: shape.to_owned(),
                ceiling: ceiling.parse().unwrap_or_else(|_| panic!("`{line}`: ceiling")),
                failure: failure.to_owned(),
            }
        })
        .collect()
}

#[test]
fn every_tool_of_the_surface_has_exactly_one_line() {
    let surface: BTreeSet<String> = lines("tool-surface.txt").into_iter().collect();
    let mut recorded = BTreeSet::new();
    for l in table() {
        assert!(
            recorded.insert(format!("{} {}", l.server, l.tool)),
            "{} {} is listed twice",
            l.server,
            l.tool
        );
    }
    assert_eq!(
        surface, recorded,
        "request-ceilings.txt and tool-surface.txt must name the same tools"
    );
}

#[test]
fn the_vocabulary_is_closed_and_composing_tools_fail_per_item() {
    for l in table() {
        assert!(
            matches!(
                l.shape.as_str(),
                "single-entity" | "several-identifiers" | "composes"
            ),
            "{} {}: shape `{}`",
            l.server,
            l.tool,
            l.shape
        );
        assert!(
            matches!(l.failure.as_str(), "whole" | "per-item"),
            "{} {}: failure `{}`",
            l.server,
            l.tool,
            l.failure
        );
        if l.shape == "several-identifiers" {
            assert_eq!(
                l.failure, "per-item",
                "{} {} takes several identifiers, so it names a failed item",
                l.server, l.tool
            );
        }
        let allowed = COMPOSES_AND_FAILS_WHOLE.contains(&(l.server.as_str(), l.tool.as_str()));
        if allowed {
            assert_eq!(
                l.failure, "whole",
                "{} {} is on the list of whole failures",
                l.server, l.tool
            );
        }
        if l.shape == "composes" && l.ceiling > 1 && !allowed {
            assert_eq!(
                l.failure, "per-item",
                "{} {} composes {} reads, so it names a failed item and carries on",
                l.server, l.tool, l.ceiling
            );
        }
    }
}

#[test]
fn the_reference_states_every_ceiling() {
    let doc = std::fs::read_to_string(root().join("docs/04-ops-reference/TOOL-REFERENCE.md"))
        .expect("the tool reference");
    for l in table() {
        let row = format!(
            "| `{}` | `{}` | {} | {} | {} |",
            l.server, l.tool, l.shape, l.ceiling, l.failure
        );
        assert!(
            doc.contains(&row),
            "TOOL-REFERENCE.md must state the ceiling of {} {} as the row `{row}`",
            l.server,
            l.tool
        );
    }
}

/// The file of the crate that holds the counting-server test for a server's tools.
fn ceiling_test_file(server: &str) -> &'static str {
    match server {
        "tn-opendata-mcp" => "crates/tn-ckan-server/src/server/request_ceilings.rs",
        "tn-ins-mcp" => "crates/tn-ins-client/src/server/request_ceilings.rs",
        "tn-interieur-mcp" | "tn-environnement-mcp" => {
            "crates/tn-html-crawl/tests/request_ceilings.rs"
        }
        "tn-publications-mcp" => "crates/tn-publications/tests/publications_server.rs",
        "tn-geo-mcp" => "crates/tn-geo-server/tests/request_ceilings.rs",
        other => panic!("`{other}` has no ceiling test file; name it here"),
    }
}

/// Tools whose counting test sits in a second file of the same crate.
const ALSO_IN: &[(&str, &str)] = &[
    (
        "tn-opendata-mcp",
        "crates/tn-ckan-server/tests/request_ceilings.rs",
    ),
    (
        "tn-publications-mcp",
        "crates/tn-publications/tests/publications_monthly.rs",
    ),
    (
        "tn-publications-mcp",
        "crates/tn-publications/tests/publications_texts.rs",
    ),
];

/// Every tool of the surface is called by a test that runs a counting local server (CODE-11).
///
/// What this holds: the name of each line of `tool-surface.txt` appears, as a string, in the
/// `request_ceilings` test of the crate that serves it, so a tool added to the surface with no
/// offline call fails here. What it does not hold: that the call succeeds with a full answer
/// (the tests assert the request count, and several assert the result too), nor that every
/// caveat or failure path of the tool is exercised.
fn tools_without_a_counting_test(surface: &[String], read: &dyn Fn(&str) -> String) -> Vec<String> {
    surface
        .iter()
        .filter(|line| {
            let mut parts = line.split_whitespace();
            let (server, tool) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let mut files = vec![ceiling_test_file(server)];
            files.extend(
                ALSO_IN
                    .iter()
                    .filter(|(s, _)| *s == server)
                    .map(|(_, f)| *f),
            );
            !files
                .iter()
                .any(|f| read(f).contains(&format!("\"{tool}\"")))
        })
        .cloned()
        .collect()
}

#[test]
fn every_tool_of_the_surface_is_called_by_a_counting_server_test() {
    let surface = lines("tool-surface.txt");
    let read = |file: &str| {
        std::fs::read_to_string(root().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    };
    let missing = tools_without_a_counting_test(&surface, &read);
    assert!(
        missing.is_empty(),
        "these tools have no counting-server test in their crate's request_ceilings: {missing:?}"
    );
}

#[test]
fn a_tool_with_no_counting_test_is_reported() {
    let surface = vec![
        "tn-ins-mcp list_ins_cubes".to_owned(),
        "tn-ins-mcp brand_new".to_owned(),
    ];
    let read = |_: &str| "ceiling(\"list_ins_cubes\")".to_owned();
    assert_eq!(
        tools_without_a_counting_test(&surface, &read),
        vec!["tn-ins-mcp brand_new".to_owned()]
    );
}
