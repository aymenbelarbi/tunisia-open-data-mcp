//! The ladder that decides from where a site answers (#687).
//!
//! `scripts/probe-from-tunisia.py --ladder` asks public networks, so no run of it is part of the
//! suite. Its `--check` climbs the same steps on recorded answers and sends nothing: each outcome
//! of `docs/06-runbooks/reach-ladder.md`, and the stop at a robots file that closes a site.
#![allow(clippy::expect_used)]

use std::process::Command;

#[test]
fn the_ladder_reaches_every_outcome_and_stops_at_a_closed_site() {
    let run = Command::new("python3")
        .current_dir(tn_conformance::root())
        .args(["-I", "scripts/probe-from-tunisia.py", "--check"])
        .output()
        .expect("python3 runs");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// An outcome the script can print and the runbook does not explain leaves its reader alone.
#[test]
fn the_runbook_explains_every_outcome_the_script_prints() {
    let read = |path: &str| {
        std::fs::read_to_string(tn_conformance::root().join(path))
            .expect("a file of the repository")
    };
    let runbook = read("docs/06-runbooks/reach-ladder.md");
    let script = read("scripts/probe-from-tunisia.py");
    let outcomes = [
        "answers everywhere",
        "inside Tunisia only",
        "plain HTTP only",
        "abroad only",
        "nowhere today",
        "no such name",
        "closed by its robots file",
        "not asked",
    ];
    for outcome in outcomes {
        assert!(script.contains(&format!("\"{outcome}\"")), "{outcome}");
        assert!(runbook.contains(&format!("| `{outcome}` |")), "{outcome}");
    }
}

/// The weekly table is of no use for a site it leaves out.
#[test]
fn the_ladder_asks_every_tunisian_site_a_program_reads() {
    let script =
        std::fs::read_to_string(tn_conformance::root().join("scripts/probe-from-tunisia.py"))
            .expect("the script");
    let (_, rest) = script
        .split_once("READ_BY_THE_PROGRAMS = [")
        .expect("the script lists the sites");
    let (listed, _) = rest.split_once(']').expect("the list ends");
    let missing: Vec<&str> = tn_http::relay::relayed_hosts()
        .into_iter()
        .filter(|host| !listed.contains(&format!("\"{host}\"")))
        .collect();
    assert!(missing.is_empty(), "not asked each week: {missing:?}");
}
