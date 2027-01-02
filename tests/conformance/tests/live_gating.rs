//! A live test must be gated twice, and one gate was missing in three files.
//!
//! Every test that opens a socket to a Tunisian government portal is behind
//! `#[cfg(feature = "live-tests")]` **and** `#[ignore]`. Nineteen files had
//! both. Three had only the feature:
//!
//! - `crates/tn-ckan-client/tests/live_ckan.rs` — 7 tests
//! - `crates/tn-html-crawl/tests/interieur_live.rs` — 4 tests
//! - `crates/tn-http/tests/live_tls.rs` — 5 tests then
//!
//! So `cargo test --features live-tests`, or the far more likely
//! `cargo test --all-features`, fired sixteen tests at `catalog.data.gov.tn`,
//! `catalog.agridata.tn`, `opendata.interieur.gov.tn` and three more — without
//! `--ignored`, without intent, and without the person running it knowing they
//! had just put load on a government portal from whatever network they were on.
//!
//! `--all-features` is a reflex. It is in half the Rust troubleshooting advice
//! on the internet and in this repository's own clippy invocation. The feature
//! flag alone was never a gate against it.
//!
//! # Why the two gates are not redundant
//!
//! The feature says *this test can compile and reach the network*. `#[ignore]`
//! says *do not run it unless you meant to*. Only the second survives someone
//! turning every feature on, which is the case that actually happens.
//!
//! # What this checks
//!
//! Not "is this test live" — nothing in the source says that. It checks the
//! structural rule the repository already follows: inside a `live-tests` gate,
//! every `#[test]` and `#[tokio::test]` carries `#[ignore]`. A test that is
//! feature-gated but harmless is rare enough that paying one `#[ignore]` for it
//! is cheaper than a rule with exceptions.
//!
//! # What this cannot catch, stated because it has already happened once
//!
//! **A test with no gate at all is outside this guard's reach.** It reasons
//! about what is inside a `live-tests` block; a test that reaches a portal
//! without ever claiming to be live is invisible to it.
//!
//! That is not hypothetical. The first version of
//! `client_simulation.rs`'s `search` assertion drove all four servers, and three
//! of them have no offline state — `InsMcpServer`, `EnvironnementMcpServer` and
//! `InterieurMcpServer` each consult their catalogue before answering anything.
//! It passed, and it fired nine real requests at three ministry websites on
//! every `cargo test --workspace`, taking **44 seconds** to do it. Nothing here
//! objected, because there was no gate to check.
//!
//! Closing it by name-matching was considered and rejected: the same three
//! server types are constructed by tests that are entirely offline — the
//! handshake, the surface comparison, `fetch`'s refusal of a foreign id, which
//! is decided before any lookup — so a rule keyed on the constructor would fire
//! on correct code, and a guard that cries wolf is one somebody silences.
//!
//! The rule that does hold is a question, and it belongs where a test author is
//! already reading: **can this answer with the network unplugged?** CKAN can,
//! via `PortalRegistry::connect(&[])`. The other three cannot, ever. That is
//! written at the top of `client_simulation.rs`, next to the assertions it
//! governs.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use tn_conformance::root;

/// Every `tests/*.rs` integration target in the workspace.
fn integration_targets(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "target" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            integration_targets(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.parent().is_some_and(|p| p.ends_with("tests"))
        {
            out.push(path);
        }
    }
}

const GATE: &str = r#"feature = "live-tests""#;

/// Is this line inside a region the `live-tests` feature guards?
///
/// Two shapes are used in this repository: a file-level `#![cfg(…)]` at the
/// top, and a `#[cfg(…)] mod live { … }` around part of a file —
/// `portal_characterisation.rs` uses the second so its 25 offline arithmetic
/// tests keep running while its one live measurement does not.
///
/// The module case is tracked by brace depth rather than by finding the closing
/// brace, because the alternative is parsing Rust.
fn gated_lines(text: &str) -> Vec<bool> {
    let mut gated = Vec::with_capacity(text.lines().count());
    let file_level = text
        .lines()
        .any(|l| l.trim_start().starts_with("#![cfg(") && l.contains(GATE));

    let mut depth = 0i32;
    let mut gate_depth: Option<i32> = None;
    let mut arm = false;

    for line in text.lines() {
        let trimmed = line.trim_start();
        // A `#[cfg(feature = "live-tests")]` attribute arms the next item.
        if trimmed.starts_with("#[cfg(") && line.contains(GATE) {
            arm = true;
        }

        gated.push(file_level || gate_depth.is_some());

        let opens = line.matches('{').count() as i32;
        let closes = line.matches('}').count() as i32;
        if arm && opens > 0 {
            gate_depth = Some(depth);
            arm = false;
        }
        depth += opens - closes;
        if let Some(at) = gate_depth
            && depth <= at
        {
            gate_depth = None;
        }
    }
    gated
}

/// Whether a line opens a test attribute, with or without arguments.
///
/// `#[test]` and `#[tokio::test]` are the two in use. The check once compared
/// the whole line with those two strings, so
/// `#[tokio::test(flavor = "multi_thread")]` was not a test to it, and a live
/// test written that way would have run without `#[ignore]` and without a
/// word from this guard.
fn is_test_attribute(trimmed: &str) -> bool {
    ["#[test", "#[tokio::test"].iter().any(|head| {
        trimmed
            .strip_prefix(head)
            .is_some_and(|rest| rest.starts_with(']') || rest.starts_with('('))
    })
}

/// The 1-based lines of the live-gated tests in `text` that carry no `#[ignore]`.
///
/// `#[ignore]` counts on the test attribute's own line and on any attribute
/// line directly above or below it, which are the places Rust accepts it.
fn unignored_live_tests(text: &str) -> Vec<usize> {
    let gated = gated_lines(text);
    let lines: Vec<&str> = text.lines().collect();
    let is_attribute = |line: &str| line.trim_start().starts_with('#');
    let ignores = |line: &str| line.contains("#[ignore");

    let mut open = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        if !is_test_attribute(line.trim_start()) {
            continue;
        }
        if !gated.get(number).copied().unwrap_or(false) {
            continue;
        }
        let below = lines
            .get(number + 1..)
            .unwrap_or_default()
            .iter()
            .take_while(|l| is_attribute(l))
            .any(|l| ignores(l));
        let above = lines
            .get(..number)
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|l| is_attribute(l))
            .any(|l| ignores(l));
        if !(ignores(line) || below || above) {
            open.push(number + 1);
        }
    }
    open
}

#[test]
fn every_live_test_is_ignored_as_well_as_feature_gated() {
    let root = root();
    let mut targets = Vec::new();
    integration_targets(&root, &mut targets);
    targets.sort();
    assert!(
        targets.len() > 20,
        "found {} integration targets — the walk is broken, and a guard that scans \
         nothing passes silently",
        targets.len()
    );

    let mut gated_files = 0usize;
    let mut open = Vec::new();
    for target in &targets {
        let Ok(text) = std::fs::read_to_string(target) else {
            continue;
        };
        if !text.contains(GATE) {
            continue;
        }
        gated_files += 1;

        for number in unignored_live_tests(&text) {
            open.push(format!(
                "{}:{number}",
                target.strip_prefix(&root).unwrap_or(target).display()
            ));
        }
    }

    assert!(
        gated_files > 10,
        "only {gated_files} files use the live-tests gate — the detection is broken"
    );
    assert!(
        open.is_empty(),
        "these live tests run under a bare `cargo test --all-features`, with no \
         `--ignored` and no intent:\n  {}\n\n\
         Every one of them opens a socket to a Tunisian government portal. The feature \
         flag is not a gate against `--all-features`, which is a reflex; `#[ignore]` is. \
         Add `#[ignore = \"<what it contacts>\"]` under the test attribute.",
        open.join("\n  ")
    );
}

/// The gate detection must actually detect something, in both shapes.
///
/// A walker that silently matched nothing would make the test above pass over
/// an empty set — the failure mode every guard in this repository is written
/// against. This exercises `gated_lines` on both forms directly.
#[test]
fn the_gate_detection_recognises_both_shapes_used_here() {
    let file_level = "#![cfg(feature = \"live-tests\")]\n\n#[tokio::test]\nasync fn a() {}\n";
    assert!(
        gated_lines(file_level).iter().all(|g| *g),
        "a file-level gate must cover the whole file"
    );

    let module = "#[test]\nfn offline() {}\n\n#[cfg(feature = \"live-tests\")]\nmod live {\n    #[test]\n    fn wired() {}\n}\n\n#[test]\nfn after() {}\n";
    let gated = gated_lines(module);
    let at = |line: usize| gated.get(line).copied().expect("the line exists");
    assert!(!at(0), "a test before the gated module is not gated");
    assert!(at(5), "a test inside the gated module is gated");
    assert!(!at(9), "a test after the gated module is not gated again");
}

/// An attribute with arguments is a test too, and `#[ignore]` counts wherever
/// Rust accepts it.
///
/// The first case is the one the guard used to miss. The others hold the guard
/// to the three places an `#[ignore]` can sit, so widening what counts as a
/// test did not turn correctly ignored tests into false alarms.
#[test]
fn an_unignored_attribute_with_arguments_is_reported() {
    let gate = "#![cfg(feature = \"live-tests\")]\n\n";

    let open = format!(
        "{gate}#[tokio::test(flavor = \"multi_thread\")]\nasync fn reaches_a_portal() {{}}\n"
    );
    assert_eq!(
        unignored_live_tests(&open),
        vec![3],
        "a live test whose attribute has arguments and no #[ignore] must be reported"
    );

    let below = format!(
        "{gate}#[tokio::test(flavor = \"multi_thread\")]\n#[ignore = \"contacts a portal\"]\nasync fn a() {{}}\n"
    );
    let same_line = format!(
        "{gate}#[tokio::test(flavor = \"multi_thread\")] #[ignore = \"contacts a portal\"]\nasync fn a() {{}}\n"
    );
    let above = format!("{gate}#[ignore = \"contacts a portal\"]\n#[test]\nfn a() {{}}\n");
    for (place, text) in [
        ("below", below),
        ("on the same line", same_line),
        ("above", above),
    ] {
        assert!(
            unignored_live_tests(&text).is_empty(),
            "#[ignore] {place} the test attribute must count"
        );
    }

    let bare = format!("{gate}#[test]\nfn a() {{}}\n\n#[tokio::test]\nasync fn b() {{}}\n");
    assert_eq!(
        unignored_live_tests(&bare),
        vec![3, 6],
        "the two bare forms are still reported"
    );

    let helper = format!("{gate}#[tested]\nfn not_a_test() {{}}\n");
    assert!(
        unignored_live_tests(&helper).is_empty(),
        "an attribute that only starts with the same letters is not a test"
    );
}

// ---------------------------------------------------------------------------------------------
// Every live-gated file is scheduled or deliberately not (ISS-15).
// ---------------------------------------------------------------------------------------------

/// Live-gated test files that `portal-drift.yml` does not run, each with the reason.
///
/// `documented_counts.rs` holds the `*_live.rs` names to the workflow. A live-gated file
/// with any other name used to be in no list at all. The rule here is by content: a file
/// that carries the `live-tests` gate is named in the drift workflow or in this table.
const DELIBERATELY_NOT_SCHEDULED: &[(&str, &str)] = &[
    (
        "portal_characterisation",
        "runs on its own schedule in portal-characterisation.yml and writes a measurement, not a verdict",
    ),
    (
        "reachability",
        "prints what the two crawl-only portals answered and asserts nothing about reachability",
    ),
    (
        "user_guide",
        "a one-off fetch of the INS user guide that fed a design decision; nothing asserts on it",
    ),
    (
        "api_pages",
        "a one-off fetch of the INS API description pages; nothing asserts on it",
    ),
    (
        "getdata_semantics",
        "a one-off probe of how the INS portal answers a nonsense selection; the answers are in the INS spec",
    ),
    (
        "getdata_schema",
        "a one-off mapping of the INS GetData request schema; the committed fixtures and parser tests hold the result",
    ),
    (
        "record_fixtures",
        "records the INS fixtures on demand (TN_RECORD_OVERWRITE_FIXTURES); running it on a schedule would rewrite evidence",
    ),
    (
        "pdf_survey",
        "a one-off survey of the national catalog's PDFs that fed a decision; it measures and does not assert",
    ),
    (
        "agridata_survey",
        "a one-off survey of the agriculture portal's DataStore that fed the field mapping; resource_liveness_live is the scheduled check",
    ),
    (
        "openculture_survey",
        "a one-off survey of the culture portal's columns that fed the field mapping; culture_live is the scheduled check",
    ),
    (
        "solr_fields",
        "a one-off measurement of which Solr fields work as filters; it prints coverage and asserts nothing",
    ),
];

fn live_gated_stems() -> Vec<String> {
    let root = root();
    let mut targets = Vec::new();
    integration_targets(&root, &mut targets);
    let mut stems: Vec<String> = targets
        .iter()
        .filter(|path| {
            // The guard itself names the gate in a constant, not as an attribute.
            !path.ends_with("tests/conformance/tests/live_gating.rs")
        })
        .filter(|path| {
            std::fs::read_to_string(path).is_ok_and(|text| {
                text.lines().any(|l| {
                    l.trim_start()
                        .starts_with("#![cfg(feature = \"live-tests\"")
                        || l.trim_start().starts_with("#[cfg(feature = \"live-tests\"")
                })
            })
        })
        .filter_map(|path| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();
    stems.sort();
    stems.dedup();
    stems
}

/// The suite names the drift workflow runs, read the way `documented_counts.rs` reads them:
/// comments stripped, and only commands that invoke a suite.
fn scheduled_in_drift_workflow() -> std::collections::BTreeSet<String> {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml exists");
    let joined = workflow
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\\\n", " ");
    joined
        .lines()
        .filter(|l| l.contains("--test ") || l.contains("for suite in") || l.contains("run_suite "))
        .flat_map(str::split_whitespace)
        .map(|t| t.trim_end_matches([';', '"']).to_owned())
        .collect()
}

/// Stems that are in neither the workflow nor the table.
fn unlisted(
    stems: &[String],
    scheduled: &std::collections::BTreeSet<String>,
    table: &[(&str, &str)],
) -> Vec<String> {
    stems
        .iter()
        .filter(|s| !scheduled.contains(s.as_str()) && !table.iter().any(|(n, _)| n == s))
        .cloned()
        .collect()
}

#[test]
fn every_live_gated_file_is_scheduled_or_deliberately_not() {
    let stems = live_gated_stems();
    assert!(
        stems.len() > 20,
        "found {} live-gated files; the detection is broken",
        stems.len()
    );
    let scheduled = scheduled_in_drift_workflow();
    let missing = unlisted(&stems, &scheduled, DELIBERATELY_NOT_SCHEDULED);
    assert!(
        missing.is_empty(),
        "these live-gated files are neither run by portal-drift.yml nor listed in \
         DELIBERATELY_NOT_SCHEDULED with a reason: {missing:?}"
    );
    // A table row for a file that is gone, or that the workflow now runs, is stale.
    for (name, reason) in DELIBERATELY_NOT_SCHEDULED {
        assert!(!reason.is_empty(), "{name} has no reason");
        assert!(
            stems.iter().any(|s| s == name),
            "{name} is in DELIBERATELY_NOT_SCHEDULED but is not a live-gated file"
        );
        assert!(
            !scheduled.contains(*name),
            "{name} is listed as not scheduled and the workflow runs it"
        );
    }
}

#[test]
fn a_live_gated_file_in_no_list_is_reported() {
    let stems = vec!["live_x".to_owned(), "known".to_owned(), "ran".to_owned()];
    let scheduled: std::collections::BTreeSet<String> = ["ran".to_owned()].into();
    let table = [("known", "a reason")];
    assert_eq!(
        unlisted(&stems, &scheduled, &table),
        vec!["live_x".to_owned()]
    );
}
