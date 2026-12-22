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
            "scripts/write-release-notes.sh\" \"$VERSION\"",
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

/// A static program with no network once made every call wait ten seconds, and nothing in
/// the gate can show it: the gate builds against glibc, which does not wait (#518). The
/// release script builds the static programs, so it is the one place that can.
#[test]
fn the_smoke_test_times_a_call_made_with_no_network() {
    let code = code(&script());
    for (needle, why) in [
        (
            "\"method\":\"tools/call\"",
            "it must make a call, not only list the tools",
        ),
        (
            "[ \"$took\" -le \"$OFFLINE_CALL_SECONDS\" ]",
            "the time the call took must be held to the limit",
        ),
        (
            "offline_call \"$bin\"",
            "the check must run on a built program",
        ),
        (
            "a call made with no network got no answer",
            "a program that drops the call when its input ends must fail the run (#520)",
        ),
        (
            "unshare -rn env -u HTTP_PROXY -u HTTPS_PROXY -u ALL_PROXY",
            "behind a proxy a program looks no name up, so the call would show nothing",
        ),
        (
            "not made, no network namespace here",
            "a machine that cannot make the check must say so in the manifest",
        ),
    ] {
        assert!(
            code.contains(needle),
            "the smoke test lacks `{needle}`: {why}"
        );
    }
    assert!(
        code.lines()
            .any(|line| line.trim() == "OFFLINE_CALL_SECONDS=8"),
        "the limit must stay under the ten seconds a call once waited"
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
                .any(|line| line.contains("tunisia-open-data-mcp-") && line.contains(triple)),
            "the README names a pre-built {triple} archive that the local route does not build"
        );
    }
}

/// The most characters a GitHub release page takes (#394).
const PAGE_LIMIT: usize = 125_000;

fn workspace_version() -> String {
    let cargo = std::fs::read_to_string(root().join("Cargo.toml")).expect("Cargo.toml");
    let line = cargo
        .lines()
        .find(|l| l.starts_with("version = "))
        .expect("workspace version");
    line.split('"').nth(1).expect("quoted version").to_string()
}

fn write_notes(root_dir: Option<&std::path::Path>, version: &str, out: &std::path::Path) {
    let mut cmd = bash();
    cmd.arg(posix_path(&root().join("scripts/write-release-notes.sh")))
        .arg(version)
        .arg(posix_path(out));
    if let Some(dir) = root_dir {
        cmd.env("TN_RELEASE_ROOT", posix_path(dir));
    }
    let run = cmd.output().expect("write-release-notes.sh runs");
    assert!(
        run.status.success(),
        "write-release-notes.sh failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tn-release-notes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn the_notes_for_the_release_page_fit_a_release_page() {
    // The real changelog and the real version: one section alone was over 200,000 bytes when
    // this test was written (the version now numbered 0.7.0).
    let out = scratch("real");
    write_notes(None, &workspace_version(), &out);
    let page = std::fs::read_to_string(out.join("release-notes.md")).expect("release-notes.md");
    assert!(
        page.chars().count() <= PAGE_LIMIT,
        "release-notes.md has {} characters; a release page takes {PAGE_LIMIT}",
        page.chars().count()
    );
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn an_oversized_section_gets_a_short_page_file_and_a_full_second_file() {
    let fixture = scratch("fixture-root");
    std::fs::create_dir_all(fixture.join(".github")).expect("dir");
    std::fs::write(
        fixture.join(".github/release-notes-preamble-local.md"),
        "## Verifying\n",
    )
    .expect("preamble");
    let entry = "### A change\n\nSome words about it, ünïcode included.\n\n";
    let changelog = format!(
        "# Changelog\n\n## v9.9.9 - 2030-01-01\n\n{}",
        entry.repeat(4000)
    );
    std::fs::write(fixture.join("CHANGELOG.md"), &changelog).expect("changelog");
    let out = scratch("fixture-out");
    write_notes(Some(&fixture), "9.9.9", &out);
    let page = std::fs::read_to_string(out.join("release-notes.md")).expect("page file");
    let full = std::fs::read_to_string(out.join("release-notes-full.md")).expect("full file");
    assert!(page.chars().count() <= PAGE_LIMIT);
    assert!(
        page.contains("release-notes-full.md"),
        "the page file must say where the rest is"
    );
    assert!(
        full.chars().count() > PAGE_LIMIT,
        "the full file keeps the whole section"
    );
    assert!(full.contains("A change"));
    // A small section is passed through whole, with no second file.
    let small = scratch("small-out");
    std::fs::write(
        fixture.join("CHANGELOG.md"),
        "## v9.9.9\n\n### One\n\ntext\n",
    )
    .expect("cl");
    write_notes(Some(&fixture), "9.9.9", &small);
    assert!(!small.join("release-notes-full.md").exists());
    // A rerun into a folder that holds a full file from an earlier, larger run drops it.
    std::fs::write(fixture.join("CHANGELOG.md"), &changelog).expect("changelog");
    write_notes(Some(&fixture), "9.9.9", &out);
    assert!(out.join("release-notes-full.md").exists());
    std::fs::write(
        fixture.join("CHANGELOG.md"),
        "## v9.9.9\n\n### One\n\ntext\n",
    )
    .expect("cl");
    write_notes(Some(&fixture), "9.9.9", &out);
    assert!(
        !out.join("release-notes-full.md").exists(),
        "a stale full file would make the manifest claim a short page file"
    );
    assert!(
        std::fs::read_to_string(small.join("release-notes.md"))
            .expect("p")
            .contains("### One")
    );
    for d in [fixture, out, small] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn the_manifest_names_the_file_for_the_release_page_and_the_runbook_passes_it() {
    let code = code(&script());
    assert!(
        code.contains("echo \"release page notes: $NOTES_LINE\""),
        "the manifest must say which file is for the release page"
    );
    let runbook =
        std::fs::read_to_string(root().join("docs/06-runbooks/release-local.md")).expect("runbook");
    assert!(
        runbook.contains("--notes-file dist/release-1.0.0/release-notes.md")
            && runbook.contains("release-notes-full.md"),
        "the runbook must name the file to pass to `gh release create` and the full file"
    );
}
