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
