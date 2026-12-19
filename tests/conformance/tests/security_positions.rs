//! The accepted positions of ADR-0009 stay written where deployers read them (#372).
//!
//! Integrity, cache, detection, review and argument-channel positions are limits, and a limit
//! that is not written down reads as a control. This test fails when the security model,
//! `SECURITY.md` or `CODEOWNERS` stops saying one.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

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

#[test]
fn the_security_model_states_each_accepted_position() {
    let model = read("docs/01-program/SECURITY-MODEL.md");
    let body = section(&model, "## Accepted positions (ADR-0009)");
    for needle in [
        "ADR-0009-handling-untrusted-portal-content.md",
        "Content integrity",
        "well-formed false data cannot be detected",
        "no hash is stored",
        "Detection: out of scope",
        "no malware scan",
        "accepted residual risk",
        "CODEOWNERS",
        "maxLength",
        "#213",
        "TN_REFUSE_PLAINTEXT=0",
        "does not stop a short secret",
    ] {
        assert!(
            body.contains(needle),
            "the accepted-positions section lost `{needle}`"
        );
    }
}

#[test]
fn the_tool_poisoning_row_states_its_accepted_residual() {
    let model = read("docs/01-program/SECURITY-MODEL.md");
    let row = model
        .lines()
        .find(|l| l.starts_with("| **Tool poisoning**"))
        .expect("a tool-poisoning row");
    assert!(row.contains("A malicious *commit*"), "residual missing");
    assert!(
        row.contains("#accepted-positions-adr-0009"),
        "the row must point at the accepted position"
    );
}

#[test]
fn security_md_repeats_the_positions_and_links_the_model() {
    let text = read("SECURITY.md");
    let body = section(&text, "## Accepted positions");
    for needle in [
        "Content integrity",
        "Disk cache",
        "No malware scan",
        "One maintainer",
        "TN_REFUSE_PLAINTEXT=0",
        "SECURITY-MODEL.md#accepted-positions-adr-0009",
    ] {
        assert!(body.contains(needle), "SECURITY.md lost `{needle}`");
    }
}

#[test]
fn codeowners_lists_the_sensitive_paths_and_each_exists() {
    let text = read("CODEOWNERS");
    let paths: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    for required in [
        "/tests/conformance/golden/",
        "/.github/workflows/",
        "/crates/tn-http/src/allowlist.rs",
        "/crates/tn-http/assets/",
        "/crates/tn-mcp-security/src/",
    ] {
        assert!(paths.contains(&required), "CODEOWNERS lost `{required}`");
    }
    for p in paths {
        assert!(
            root().join(p.trim_start_matches('/')).exists(),
            "CODEOWNERS names `{p}`, which does not exist"
        );
    }
}
