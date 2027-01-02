//! The cache policy lists only refresh triggers the code has, and states the
//! single-flight rule (issue #187).
//!
//! Section 9 and the runbook once listed an operator command and drift-triggered refresh.
//! `Cache::invalidate` has no caller outside `tn-cache`, so neither existed. This keeps the
//! documents honest in both directions: the code still has no such caller, the documents
//! say the triggers are absent and drift is report-only, and the single-flight section and
//! the tests it cites stay in place.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use tn_conformance::{root, rust_sources};

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).expect(rel)
}

#[test]
fn no_server_calls_invalidate_so_no_operator_or_drift_trigger_exists() {
    let root = root();
    let mut files = Vec::new();
    for dir in ["crates", "servers"] {
        rust_sources(&root.join(dir), &mut files);
    }
    let mut callers = Vec::new();
    for file in files {
        let rel = file.strip_prefix(&root).unwrap_or(&file);
        if rel.starts_with(Path::new("crates/tn-cache")) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        // Neither is an operator or a drift path: one drops an incomplete listing of places, the
        // other the parts of a grid file that its publisher replaced while it was being read.
        let drops_its_own = [
            "tn-ckan-server/src/places.rs",
            "tn-geo-server/src/grids/store.rs",
        ];
        if text.contains(".invalidate(") && !drops_its_own.iter().any(|known| rel.ends_with(known))
        {
            callers.push(rel.display().to_string());
        }
    }
    assert!(
        callers.is_empty(),
        "{callers:?} call `invalidate`: a refresh trigger now exists, so state-and-cache-policy.md \
         section 9 and docs/06-runbooks/cache-refresh.md must list it (and a test must prove it)"
    );
}

#[test]
fn the_policy_and_runbook_state_the_triggers_that_exist() {
    let policy = read("docs/05-architecture/state-and-cache-policy.md");
    let a = policy.find("## 9. Refresh triggers").expect("section 9");
    let b = policy[a..].find("\n## 10.").expect("section 10") + a;
    let section = &policy[a..b];
    for phrase in [
        "no operator refresh command",
        "no drift-triggered invalidation",
        "report\nonly",
    ] {
        assert!(section.contains(phrase), "section 9 lacks `{phrase}`");
    }
    let runbook = read("docs/06-runbooks/cache-refresh.md");
    let a = runbook
        .find("## Refresh triggers")
        .expect("runbook triggers");
    let b = runbook[a..]
        .find("\n## After a refresh")
        .expect("next heading")
        + a;
    let triggers = &runbook[a..b];
    assert!(
        triggers.contains("report only"),
        "the runbook must say drift is report only"
    );
    assert!(
        triggers.contains("no refresh command"),
        "the runbook must say there is no refresh command"
    );
}

#[test]
fn the_single_flight_rule_is_stated_and_cites_tests_that_exist() {
    let policy = read("docs/05-architecture/state-and-cache-policy.md");
    let a = policy
        .find("## 12. Single-flight: one refresh per key")
        .expect("the single-flight section");
    let section = &policy[a..];
    assert!(section.contains("Rule:") && section.contains("fan-out"));
    let tests = read("crates/tn-cache/tests/cache.rs");
    for name in [
        "concurrent_misses_collapse_into_one_upstream_refresh",
        "concurrent_failures_collapse_into_one_upstream_attempt",
    ] {
        assert!(section.contains(name), "the section does not cite `{name}`");
        assert!(
            tests.contains(&format!("async fn {name}")),
            "test `{name}` is gone"
        );
    }
}
