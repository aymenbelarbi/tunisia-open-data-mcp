//! Every drift signal the project documents has a code path that emits it (#205).
//!
//! `docs/04-ops-reference/OBSERVABILITY.md` tells an operator which `drift_kind` values to
//! alert on. Three of the six it once listed were defined in `drift.rs` and constructed
//! only in tests, so an operator reading a quiet health report could take a withdrawn
//! resource for a healthy one. This guard counts, for each variant of `DriftSignal`, the
//! construction sites outside test code, and fails if any variant has none. It passes either
//! way a variant is fixed: wire an emitter, or delete the variant.
//!
//! It also checks the documentation lists exactly the kinds that are emitted.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{root, rust_sources};

/// The variant names of `DriftSignal`, read from its definition.
fn variants(drift_rs: &str) -> Vec<String> {
    let body = drift_rs
        .split("pub enum DriftSignal {")
        .nth(1)
        .expect("the enum is in drift.rs")
        .split("\n}\n")
        .next()
        .expect("the enum ends");
    body.lines()
        .filter(|line| line.starts_with("    ") && !line.starts_with("     "))
        .filter_map(|line| {
            let name = line.trim().trim_end_matches('{').trim();
            (name.chars().next().is_some_and(char::is_uppercase)
                && name.chars().all(char::is_alphanumeric))
            .then(|| name.to_owned())
        })
        .collect()
}

/// `CamelCase` to the `snake_case` the signal's `kind()` serialises as.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The part of a source file that is not test code: everything before its first
/// `#[cfg(test)]`, which in this workspace is always a trailing module.
fn production(source: &str) -> &str {
    source.split("#[cfg(test)]").next().unwrap_or(source)
}

#[test]
fn every_drift_signal_has_a_construction_site_outside_test_code() {
    let root = root();
    let drift = std::fs::read_to_string(root.join("crates/tn-observability/src/drift.rs"))
        .expect("drift.rs");
    let variants = variants(&drift);
    assert!(
        variants.len() >= 4,
        "the variant list was not read: {variants:?}"
    );

    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    let sources: Vec<(String, String)> = files
        .iter()
        .filter(|f| {
            let path = f.to_string_lossy().replace('\\', "/");
            !path.contains("/tests/") && !path.contains("/target/")
        })
        .filter_map(|f| {
            Some((
                f.to_string_lossy().into_owned(),
                std::fs::read_to_string(f).ok()?,
            ))
        })
        .collect();

    let mut unemitted = Vec::new();
    for variant in &variants {
        let needle = format!("DriftSignal::{variant}");
        let built = sources.iter().any(|(_, text)| {
            production(text)
                .lines()
                .map(str::trim_start)
                .filter(|line| !line.starts_with("//"))
                .any(|line| line.contains(&needle))
        });
        if !built {
            unemitted.push(variant.clone());
        }
    }
    assert!(
        unemitted.is_empty(),
        "drift signals that nothing outside tests emits: {unemitted:?}. Wire an emitter, or \
         remove the variant and its row in docs/04-ops-reference/OBSERVABILITY.md"
    );
}

#[test]
fn the_observability_reference_lists_exactly_the_drift_kinds_that_exist() {
    let root = root();
    let drift = std::fs::read_to_string(root.join("crates/tn-observability/src/drift.rs"))
        .expect("drift.rs");
    let doc = std::fs::read_to_string(root.join("docs/04-ops-reference/OBSERVABILITY.md"))
        .expect("OBSERVABILITY.md");
    let table = doc
        .split("| `drift_kind` |")
        .nth(1)
        .expect("the drift table")
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .filter_map(|line| line.split('`').nth(1).map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>();
    let defined: std::collections::BTreeSet<String> =
        variants(&drift).iter().map(|v| snake(v)).collect();
    assert_eq!(
        table, defined,
        "the table and the enum list different kinds"
    );
}
