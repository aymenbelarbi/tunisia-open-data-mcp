//! The threat model names every published capability and tool, and every test it cites exists (#225).
//!
//! The check covers rows, not prose: a tool removed from the document, a capability type
//! dropped, a cited test that was renamed, or a sign-off state that is neither "awaiting" nor a
//! recorded review all fail here. Review of the prose stays a person's job.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

const DOC: &str = "docs/01-program/THREAT-MODEL.md";

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("heading `{heading}` is missing"));
    let rest = &text[start + heading.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    &rest[..end]
}

fn pinned_tools() -> Vec<String> {
    read("tests/conformance/golden/tool-surface.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
        .collect()
}

#[test]
fn every_published_tool_has_a_row() {
    let doc = read(DOC);
    let abuse = section(&doc, "## Abuse cases by published capability");
    let tools = pinned_tools();
    assert!(!tools.is_empty(), "the pinned surface is empty");
    for tool in tools {
        assert!(
            abuse.contains(&format!("`{tool}`")),
            "the threat model has no abuse-case row naming the tool `{tool}`"
        );
    }
}

#[test]
fn every_capability_type_is_stated() {
    let doc = read(DOC);
    let abuse = section(&doc, "## Abuse cases by published capability");
    for capability in [
        "| Tools | Yes",
        "| Resources | One static page",
        "| Prompts | **Not offered**",
    ] {
        assert!(
            abuse.contains(capability),
            "the capability table lost `{capability}`"
        );
    }
}

#[test]
fn every_section_the_outcome_requires_exists() {
    let doc = read(DOC);
    for heading in [
        "## Assets",
        "## Threat actors",
        "## Trust boundaries",
        "## Abuse cases by published capability",
        "## Properties that hold whatever the client does",
        "## Sign-off",
    ] {
        assert!(doc.contains(heading), "the threat model lost `{heading}`");
    }
}

#[test]
fn every_test_the_document_cites_exists() {
    let doc = read(DOC);
    let mut cited = 0;
    for token in doc.split('`') {
        let Some((file, name)) = token.split_once("::") else {
            continue;
        };
        if !std::path::Path::new(file)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("rs"))
        {
            continue;
        }
        cited += 1;
        let path = root().join(file);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("the threat model cites `{token}`: {file}: {e}"));
        assert!(
            source.contains(&format!("fn {name}(")),
            "the threat model cites `{token}`, but `{file}` has no `fn {name}`"
        );
    }
    assert!(cited >= 10, "too few cited tests were found ({cited})");
}

#[test]
fn the_sign_off_is_awaited_or_recorded_never_implied() {
    let doc = read(DOC);
    let sign_off = section(&doc, "## Sign-off");
    let awaiting = sign_off.contains("Awaiting sign-off by the Security Owner");
    let recorded = sign_off.contains("Signed off by the Security Owner on 20");
    assert!(
        awaiting ^ recorded,
        "the sign-off section must say exactly one of: awaiting, or signed off with a date"
    );
}

#[test]
fn the_two_residual_risks_are_recorded_for_the_owner() {
    let doc = read(DOC);
    let actors = section(&doc, "## Threat actors");
    assert!(actors.contains("prompt injection"), "prompt injection row");
    assert!(
        actors.contains("malicious token holder"),
        "token holder row"
    );
    assert!(
        actors.matches("Security Owner to accept or reject").count() >= 2,
        "both residual risks must be marked for the Security Owner"
    );
}
