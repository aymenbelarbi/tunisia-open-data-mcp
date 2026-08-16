//! A live test must be gated twice, and one gate was missing in three files.
//!
//! Every test that opens a socket to a Tunisian government portal is behind
//! `#[cfg(feature = "live-tests")]` **and** `#[ignore]`. Nineteen files had
//! both. Three had only the feature:
//!
//! - `crates/tn-ckan-client/tests/live_ckan.rs` — 7 tests
//! - `crates/tn-html-crawl/tests/interieur_live.rs` — 4 tests
//! - `crates/tn-http/tests/live_tls.rs` — 5 tests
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

        let gated = gated_lines(&text);
        let lines: Vec<&str> = text.lines().collect();
        for (number, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if trimmed != "#[test]" && trimmed != "#[tokio::test]" {
                continue;
            }
            if !gated.get(number).copied().unwrap_or(false) {
                continue;
            }
            // `#[ignore]` sits between the test attribute and the `fn`.
            let ignored = lines
                .get(number + 1..)
                .unwrap_or_default()
                .iter()
                .take_while(|l| l.trim_start().starts_with('#'))
                .any(|l| l.trim_start().starts_with("#[ignore"));
            if !ignored {
                open.push(format!(
                    "{}:{}",
                    target.strip_prefix(&root).unwrap_or(target).display(),
                    number + 1
                ));
            }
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
