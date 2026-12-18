//! The local release route does what the decision says, in the order it says (#378).
//!
//! `scripts/release-local.sh` is the route of record for a release because GitHub Actions is
//! not counted on (#345). It is read here, line-based like `workflow_hygiene.rs`, rather than
//! run: running it builds every target and the whole gate. What must not drift is the order
//! of its steps, the checks it reuses, and the fact that it publishes nothing.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

fn script() -> String {
    std::fs::read_to_string(root().join("scripts/release-local.sh")).expect("release-local.sh")
}

/// The code of the script: comments and blank lines removed.
fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where `needle` first appears in the code, panicking with the missing step's name.
fn at(code: &str, needle: &str, step: &str) -> usize {
    code.find(needle)
        .unwrap_or_else(|| panic!("release-local.sh has no {step} (`{needle}`)"))
}

#[test]
fn the_steps_run_in_the_order_the_decision_gives() {
    let script = script();
    let code = code(&script);
    let steps = [
        ("git status --porcelain", "the clean-tree check"),
        (
            "scripts/check-release-tag.sh\" \"$VERSION\"",
            "the version check",
        ),
        ("scripts/ci-local.sh\"", "the local gate"),
        ("scripts/package-release.sh\"", "the build for each target"),
        ("smoke_one \"$bin\"", "the smoke test of each binary"),
        ("cat ./*.sha256 > SHA256SUMS", "the SHA256SUMS file"),
        (
            "cargo cyclonedx --all --format json",
            "the bill of materials",
        ),
        (
            "check-release-tag.sh\" \"$VERSION\" --notes",
            "the release notes",
        ),
        ("release-manifest.txt", "the manifest"),
    ];
    let mut last = 0;
    for (needle, step) in steps {
        let found = at(&code, needle, step);
        assert!(
            found >= last,
            "release-local.sh runs {step} before a step that must precede it"
        );
        last = found;
    }
}

#[test]
fn the_smoke_test_speaks_mcp_and_keeps_off_the_network() {
    let code = code(&script());
    for (needle, why) in [
        ("\"method\":\"initialize\"", "it must ask for the handshake"),
        ("\"method\":\"tools/list\"", "it must list the tools"),
    ] {
        assert!(
            code.contains(needle),
            "the smoke test lacks `{needle}`: {why}"
        );
    }
    assert!(
        code.contains("unshare -rn"),
        "the smoke test starts servers whose startup checks their portals; it must run with no \
         network, or a release run contacts live portals"
    );
    assert!(
        code.contains("timeout 60"),
        "a server that does not exit when its input closes must fail the run, not hang it"
    );
}

#[test]
fn the_script_never_publishes() {
    let code = code(&script());
    for forbidden in [
        "git push",
        "git tag",
        "gh release",
        "gh api",
        "gh attestation",
        "curl ",
        "docker push",
        "cargo publish",
    ] {
        assert!(
            !code.contains(forbidden),
            "release-local.sh must publish nothing, and it contains `{forbidden}`; publishing \
             is the separate, explicit step in docs/06-runbooks/release-local.md"
        );
    }
}

#[test]
fn it_refuses_a_malformed_version_and_prints_its_help() {
    let root = root();
    // A version that cannot be a real one: the script stops before any build (on a dirty
    // tree at the first check, on a clean one at `check-release-tag.sh`), so this finishes
    // in milliseconds on any checkout.
    let out = bash()
        .arg(posix_path(&root.join("scripts/release-local.sh")))
        .arg("not-a-version")
        .output()
        .expect("release-local.sh runs");
    assert!(!out.status.success(), "a malformed version must be refused");
    let help = bash()
        .arg(posix_path(&root.join("scripts/release-local.sh")))
        .arg("--help")
        .output()
        .expect("release-local.sh runs");
    assert!(help.status.success(), "--help must work");
    assert!(
        String::from_utf8_lossy(&help.stdout).contains("Publishes nothing"),
        "--help must say the script publishes nothing"
    );
}

#[test]
fn the_runbook_exists_and_the_readme_does_not_promise_what_the_route_cannot_make() {
    let root = root();
    let runbook = std::fs::read_to_string(root.join("docs/06-runbooks/release-local.md"))
        .expect("the release runbook");
    for needle in [
        "scripts/release-local.sh",
        "Prerequisites",
        "Publishing",
        "Withdrawing a release",
        "release-manifest.txt",
    ] {
        assert!(runbook.contains(needle), "the runbook lacks `{needle}`");
    }
    let index = std::fs::read_to_string(root.join("docs/00-index/DOCS-INDEX.md")).expect("index");
    assert!(
        index.contains("06-runbooks/release-local.md"),
        "DOCS-INDEX.md must list the release runbook"
    );
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README");
    assert!(
        !readme.contains("SLSA build provenance"),
        "the README promises build provenance, which the local route cannot produce"
    );
    for triple in [
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "x86_64-pc-windows-msvc",
    ] {
        assert!(
            !readme
                .lines()
                .any(|line| line.contains("tn-gov-data-mcp-") && line.contains(triple)),
            "the README names a pre-built {triple} archive that the local route does not build"
        );
    }
}
