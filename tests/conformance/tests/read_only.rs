//! The read-only promise, checked where it can actually run.
//!
//! # The claim being defended
//!
//! `README.md` § 1 tells a first-time reader, in a table, that this family
//! **cannot** change or delete government data: *"There are no write operations
//! anywhere in the code — not disabled by a setting, simply absent."* That is
//! the strongest promise this project makes to someone about to run it on a
//! work machine, and it is the one a reviewer would check first.
//!
//! # Why it moved out of the workflow
//!
//! It was enforced by two `grep` steps in `.github/workflows/ci.yml` and
//! nowhere else. `scripts/package-release.sh` states the rule that makes that a
//! problem — *logic that only ever executes inside a CI run is logic whose first
//! execution is also its first test* — and `scripts/check-release-tag.sh` was
//! extracted for exactly this reason when Actions stopped allocating runners.
//! A guard that cannot run is not a guard. This one now runs in
//! `cargo test --workspace`, on every machine, with no runner involved.
//!
//! The workflow keeps its steps; they are a second line, not the only one.
//!
//! # Why the CKAN list was not enough
//!
//! The workflow bans CKAN's own write actions — `package_create`,
//! `datastore_upsert` and friends. Every portal in this family used to be CKAN,
//! so that was the whole surface. It no longer is.
//!
//! Measured 2026-08-15 on `opendata.interieur.gov.tn`, a CakePHP site with no
//! API: **41 of the 101 recorded pages carry**
//!
//! ```text
//! $.get('https://opendata.interieur.gov.tn/fr/datas/ajax_rating', { id: 158, note: … })
//! ```
//!
//! A **GET** that records a rating against a dataset. It is a write, it is
//! reachable by a crawler that follows links, it is not a CKAN action, and the
//! CKAN-shaped ban would not have seen it. A crawler for that portal is exactly
//! the kind of code about to be written, which is when the guard needs widening
//! — not after.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

/// The workspace root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root resolves")
}

/// Every `.rs` file in the tree, excluding build output.
fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "target" || name == ".git" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A string that must not appear in code, and why.
struct Forbidden {
    needle: &'static str,
    reason: &'static str,
}

/// Everything that would make this family capable of changing upstream data.
///
/// Matched as literal strings including the quotes where the value is an API
/// action name, so prose in doc comments stays free to explain why each is
/// absent — several of them are discussed at length in `COMPATIBILITY.md` and in
/// the crate docs, and a guard that forbade *mentioning* them would forbid
/// documenting the decision.
const FORBIDDEN: &[Forbidden] = &[
    // CKAN's own write surface. Four portals in this family are CKAN.
    Forbidden {
        needle: "\"package_create\"",
        reason: "CKAN dataset creation",
    },
    Forbidden {
        needle: "\"package_update\"",
        reason: "CKAN dataset mutation",
    },
    Forbidden {
        needle: "\"package_delete\"",
        reason: "CKAN dataset deletion",
    },
    Forbidden {
        needle: "\"resource_create\"",
        reason: "CKAN resource creation",
    },
    Forbidden {
        needle: "\"resource_update\"",
        reason: "CKAN resource mutation",
    },
    Forbidden {
        needle: "\"resource_delete\"",
        reason: "CKAN resource deletion",
    },
    Forbidden {
        needle: "\"datastore_create\"",
        reason: "DataStore table creation",
    },
    Forbidden {
        needle: "\"datastore_upsert\"",
        reason: "DataStore row mutation",
    },
    Forbidden {
        needle: "\"datastore_delete\"",
        reason: "DataStore row deletion",
    },
    // Not CKAN, and the reason this list stopped being CKAN-shaped.
    Forbidden {
        needle: "ajax_rating",
        reason: "opendata.interieur.gov.tn records a dataset rating from a GET; \
                 a crawler that follows it writes to a government portal",
    },
];

#[test]
fn no_code_in_this_family_can_write_to_a_portal() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found under {} — the walk is broken, and a guard that \
         scans nothing passes silently",
        files.len(),
        root.display()
    );

    let mut violations = Vec::new();
    for file in &files {
        // This file names every forbidden string on purpose.
        if file.ends_with("read_only.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            for forbidden in FORBIDDEN {
                if line.contains(forbidden.needle) {
                    violations.push(format!(
                        "{}:{}: `{}` — {}",
                        file.strip_prefix(&root).unwrap_or(file).display(),
                        number + 1,
                        forbidden.needle,
                        forbidden.reason
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "this family is read-only, and the README promises it in those words. Found:\n{}",
        violations.join("\n")
    );
}

#[test]
fn the_workflow_still_carries_its_own_copy() {
    // Deliberately NOT extracted-and-deleted. The release-tag guards moved out
    // of YAML because they could not run at all; these can run in both places,
    // and a push that never reaches a developer's machine should still be
    // checked. What must not happen is the workflow being the *only* home
    // again, which is the state this file was written to end.
    let workflow =
        std::fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml exists");

    // The workflow greps with alternations rather than the literal action names,
    // which is why this asserts on the patterns and not on the strings — the
    // first draft looked for `package_create`, found the regex that matches it,
    // and failed.
    for pattern in [
        r#""(package|resource)_(create|update|delete)""#,
        r#""datastore_(create|upsert|delete)""#,
        "ajax_rating",
    ] {
        assert!(
            workflow.contains(pattern),
            "ci.yml no longer bans `{pattern}`; it is the second line of this guard, \
             not a redundant one"
        );
    }
}

#[test]
fn the_interior_ministrys_rating_endpoint_is_named_somewhere_a_reader_will_find_it() {
    // A ban with no explanation gets deleted by whoever trips over it. The
    // reason this one exists is a measurement, and the measurement has to be
    // findable from the ban.
    let here = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/read_only.rs"),
    )
    .expect("this file is readable");
    assert!(
        here.contains("41 of the 101 recorded pages"),
        "the module documentation must keep the count that justifies the ban"
    );
}
