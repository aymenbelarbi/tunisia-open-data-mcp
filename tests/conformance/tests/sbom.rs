//! The bill of materials describes what is in the archive.
//!
//! # The defect this suite was written for
//!
//! Every release archive holds **all eight** server binaries. `cargo cyclonedx`
//! emits one document per workspace member — twenty of them — and `release.yml`
//! attested exactly one of those twenty against every archive:
//!
//! ```yaml
//! sbom-path: sbom/tn-opendata-mcp.cdx.json
//! ```
//!
//! Measured on 2026-08-16 at v0.4.0's dependency set: that document lists **258**
//! components, the union across the eight shipped binaries is **289**, and the
//! **31** in between are the HTML-scraping stack — `scraper`, `html5ever`,
//! `cssparser`, `ego-tree` and their dependencies — that `tn-environnement-mcp`
//! and `tn-interieur-mcp` bring with them.
//!
//! So a scanner reading this project's own attested SBOM would have reported the
//! archive clean of a CVE in `cssparser` whose affected code was inside it. A
//! *quietly partial* bill of materials is worse than none, for the reason
//! `config.rs` gives about weak tokens: it looks solved, so nobody audits it.
//!
//! # Why the merge is tested rather than trusted
//!
//! The fix is `scripts/merge-sbom.sh`, and its one job is a set union — which is
//! exactly the kind of code that looks obviously right and silently drops
//! things. A merge keyed only on `purl` would collapse two components whose
//! documents happen not to carry one; a merge keyed only on `name` would
//! collapse two versions of the same crate, which is the case a vulnerability
//! scanner most needs kept apart.
//!
//! These tests run the real script against synthetic documents, so the union is
//! measured rather than assumed. The script runs in CI only inside a release, and no
//! release has run yet, so `cargo test --workspace` is the only place any of this executes.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    // Indexing a `serde_json::Value` by key is how these read; a missing key
    // panicking is the assertion.
    clippy::indexing_slicing
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use tn_conformance::{bash, posix_path, root};

fn script() -> PathBuf {
    root().join("scripts/merge-sbom.sh")
}

/// A directory of CycloneDX documents, thrown away afterwards.
///
/// Hand-rolled rather than pulling in `tempfile`, following `release_tag.rs` and
/// `crates/tn-cache/tests/cache.rs`, which made the same call for the same
/// reason.
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tn-sbom-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in")).expect("create the fixture directory");
        Self { dir }
    }

    /// Write one document naming `components`, as `(name, version, purl)`.
    fn document(&self, file: &str, components: &[(&str, &str, Option<&str>)]) {
        let listed: Vec<serde_json::Value> = components
            .iter()
            .map(|(name, version, purl)| {
                let mut component = serde_json::json!({
                    "type": "library",
                    "name": name,
                    "version": version,
                });
                if let Some(purl) = purl {
                    component["purl"] = serde_json::Value::String((*purl).to_owned());
                }
                component
            })
            .collect();

        let bom = serde_json::json!({
            "bomFormat": "CycloneDX",
            "specVersion": "1.3",
            "version": 1,
            "components": listed,
        });
        std::fs::write(
            self.dir.join("in").join(file),
            serde_json::to_string_pretty(&bom).expect("serialises"),
        )
        .expect("write the document");
    }

    /// Write a document that is not valid input at all.
    fn raw(&self, file: &str, body: &str) {
        std::fs::write(self.dir.join("in").join(file), body).expect("write");
    }

    /// Run the script. Returns (success, stdout, stderr).
    fn merge(&self) -> (bool, String, String) {
        let out = bash()
            .arg(posix_path(&script()))
            .arg(posix_path(&self.dir.join("in")))
            .arg(posix_path(&self.out()))
            .output()
            .expect("the script runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        )
    }

    fn out(&self) -> PathBuf {
        self.dir.join("workspace.cdx.json")
    }

    /// The merged components, as `name@version`.
    fn merged(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.out()).expect("the merged document exists");
        let bom: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        bom["components"]
            .as_array()
            .expect("components is an array")
            .iter()
            .map(|c| {
                format!(
                    "{}@{}",
                    c["name"].as_str().unwrap_or("?"),
                    c["version"].as_str().unwrap_or("?")
                )
            })
            .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A component in any input is a component in the output.
///
/// The whole point. `tn-environnement-mcp` shipping `scraper` while the attested
/// document listed only `tn-opendata-mcp`'s dependencies is this test's subject,
/// scaled down to two crates.
#[test]
fn nothing_that_ships_is_left_out_of_the_merged_document() {
    let fixture = Fixture::new();
    fixture.document(
        "tn-opendata-mcp.cdx.json",
        &[("serde", "1.0.0", None), ("rmcp", "3.1.0", None)],
    );
    fixture.document(
        "tn-environnement-mcp.cdx.json",
        &[("serde", "1.0.0", None), ("scraper", "0.20.0", None)],
    );

    let (ok, stdout, stderr) = fixture.merge();
    assert!(ok, "the merge failed: {stderr}");

    let merged = fixture.merged();
    for shipped in ["serde@1.0.0", "rmcp@3.1.0", "scraper@0.20.0"] {
        assert!(
            merged.contains(&shipped.to_owned()),
            "`{shipped}` is in an input and not in the merged document, which is the \
             defect this file exists for: {merged:?}"
        );
    }
    assert!(stdout.contains('3'), "the count is reported: {stdout}");
}

/// The same crate in two documents is one component, not two.
#[test]
fn a_dependency_shared_by_two_binaries_is_listed_once() {
    let fixture = Fixture::new();
    for file in ["a.cdx.json", "b.cdx.json", "c.cdx.json"] {
        fixture.document(file, &[("serde", "1.0.0", Some("pkg:cargo/serde@1.0.0"))]);
    }

    let (ok, _, stderr) = fixture.merge();
    assert!(ok, "{stderr}");
    assert_eq!(
        fixture.merged(),
        vec!["serde@1.0.0"],
        "three documents naming one crate produced more than one component"
    );
}

/// Two versions of one crate stay two components.
///
/// The case that matters most and the one a name-keyed merge gets wrong: a
/// vulnerability is announced against a version, so collapsing `0.8.0` into
/// `0.9.0` is how an affected copy disappears from the report while still
/// sitting in the archive.
#[test]
fn two_versions_of_one_crate_are_not_collapsed_into_one() {
    let fixture = Fixture::new();
    fixture.document("a.cdx.json", &[("time", "0.3.0", None)]);
    fixture.document("b.cdx.json", &[("time", "0.1.45", None)]);

    let (ok, _, stderr) = fixture.merge();
    assert!(ok, "{stderr}");

    let mut merged = fixture.merged();
    merged.sort();
    assert_eq!(
        merged,
        vec!["time@0.1.45", "time@0.3.0"],
        "the two versions were merged into one, so a CVE against the older one would \
         not show against this archive"
    );
}

/// A component with no `purl` is still carried.
///
/// A merge keyed on `purl` alone silently drops these. CycloneDX does not
/// require the field, and dropping a component because its document was terse is
/// the same failure as never listing it.
#[test]
fn a_component_without_a_package_url_is_not_dropped() {
    let fixture = Fixture::new();
    fixture.document(
        "a.cdx.json",
        &[
            ("with-purl", "1.0.0", Some("pkg:cargo/with-purl@1.0.0")),
            ("without-purl", "2.0.0", None),
        ],
    );

    let (ok, _, stderr) = fixture.merge();
    assert!(ok, "{stderr}");
    assert!(
        fixture.merged().contains(&"without-purl@2.0.0".to_owned()),
        "a component with no `purl` was dropped: {:?}",
        fixture.merged()
    );
}

/// No inputs is a failure, not an empty document.
///
/// An SBOM with zero components, attested against a real archive, is the most
/// confident possible lie — and it is what a silent `cargo cyclonedx` failure
/// would otherwise produce.
#[test]
fn an_empty_input_directory_fails_rather_than_writing_an_empty_bill() {
    let fixture = Fixture::new();
    let (ok, _, stderr) = fixture.merge();
    assert!(!ok, "an empty directory produced a document");
    assert!(stderr.contains("cargo cyclonedx"), "{stderr}");
    assert!(
        !fixture.out().exists(),
        "an empty bill of materials was written anyway"
    );
}

/// Inputs from different CycloneDX versions are refused.
#[test]
fn documents_from_two_spec_versions_are_refused_rather_than_mixed() {
    let fixture = Fixture::new();
    fixture.document("a.cdx.json", &[("serde", "1.0.0", None)]);
    fixture.raw(
        "b.cdx.json",
        r#"{"bomFormat":"CycloneDX","specVersion":"1.5","version":1,"components":[]}"#,
    );

    let (ok, _, stderr) = fixture.merge();
    assert!(!ok, "two spec versions were merged into one document");
    assert!(stderr.contains("generated together"), "{stderr}");
}

/// The merged document says it describes the workspace, not one crate.
#[test]
fn the_merged_document_names_the_workspace_rather_than_a_member() {
    let fixture = Fixture::new();
    fixture.document("tn-opendata-mcp.cdx.json", &[("serde", "1.0.0", None)]);
    let (ok, _, stderr) = fixture.merge();
    assert!(ok, "{stderr}");

    let bom: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.out()).expect("read"))
            .expect("valid JSON");
    assert_eq!(
        bom.pointer("/metadata/component/name")
            .and_then(|v| v.as_str()),
        Some("tunisia-open-data-mcp"),
        "naming a member here reintroduces the confusion one level down: a reader who \
         trusts this field would again believe the archive holds one program"
    );
    assert_eq!(
        bom.get("bomFormat").and_then(|v| v.as_str()),
        Some("CycloneDX")
    );
}

/// And `release.yml` attests the merged document, never a member's.
///
/// The grep that keeps the fix in place. Modelled on
/// `release_tag.rs`'s `the_workflow_calls_the_script_rather_than_repeating_it`:
/// the tests above prove the script is right, and this proves the workflow uses
/// it.
#[test]
fn the_release_workflow_attests_the_merged_bill_of_materials() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/release.yml"))
        .expect("release.yml exists");

    assert!(
        workflow.contains("merge-sbom.sh"),
        "release.yml no longer merges the per-member documents, so whatever it attests \
         covers one crate and the archives hold eight binaries"
    );
    assert!(
        workflow.contains("sbom-path: sbom/workspace.cdx.json"),
        "the attested SBOM is not the merged one"
    );

    // The specific regression, by name. `tn-opendata-mcp.cdx.json` is a real
    // file the merge step still produces, so nothing stops someone pointing at
    // it again.
    for member in ["sbom/tn-opendata-mcp.cdx.json", "sbom/tn-ins-mcp.cdx.json"] {
        assert!(
            !workflow.contains(member),
            "release.yml attests `{member}`, one member's dependency graph, against \
             archives that contain all eight binaries"
        );
    }
}

/// The script is executable, or the workflow's `./scripts/…` call fails.
#[test]
fn the_merge_script_is_executable() {
    let path = script();
    assert!(path.exists(), "{} is missing", path.display());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&path).expect("stat").permissions().mode();
        assert!(
            mode & 0o111 != 0,
            "{} is not executable, so `./scripts/merge-sbom.sh` fails in the workflow",
            path.display()
        );
    }
}
