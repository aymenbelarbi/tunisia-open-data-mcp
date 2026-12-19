//! The incident runbook covers the security cases and says who decides the legal question (#227).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

fn runbook() -> String {
    std::fs::read_to_string(root().join("docs/06-runbooks/incident-response.md"))
        .expect("the incident runbook")
}

#[test]
fn the_security_sections_exist() {
    let text = runbook();
    for heading in [
        "## Security incidents",
        "### Token compromise",
        "### A vulnerable dependency or release",
        "### Advisory publication",
        "### Who is told what, and when",
        "## Tabletop record",
    ] {
        assert!(text.contains(heading), "the runbook lost `{heading}`");
    }
    assert!(
        text.contains("| **SEC** |"),
        "the severity table has no security class"
    );
}

#[test]
fn containment_names_the_mechanism_the_code_has() {
    let text = runbook();
    for needle in [
        "TN_MCP_TOKEN_FILE",
        "token file reloaded",
        "a_token_removed_from_the_file_is_refused_without_a_restart",
        "TN_MCP_TOKEN",
    ] {
        assert!(text.contains(needle), "token containment lost `{needle}`");
    }
}

#[test]
fn a_notification_duty_is_left_to_a_legal_review() {
    let text = runbook();
    assert!(text.contains("**Duty to notify.**"));
    assert!(text.contains("qualified legal review"));
    assert!(
        !text.to_lowercase().contains("no notification is required"),
        "the runbook must not state a legal conclusion"
    );
}

#[test]
fn the_removed_public_mode_is_not_given_a_procedure() {
    let text = runbook();
    assert!(text.contains("no public mode to close"));
}
