//! The Linux ARM branch of the local release route (#395).
//!
//! The route builds the `aarch64-unknown-linux-musl` archive with `cargo-zigbuild` and a zig
//! when both are found, and says in plain words that no ARM archive was built when they are
//! not. These tests run the detection with no zig on the machine and read the scripts for the
//! rest; none needs zig, qemu or an ARM toolchain.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, posix_path, root};

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).expect(path)
}

/// Run a snippet that sources `zig-tools.sh` in a shell whose PATH holds no zig tool.
fn run_snippet(snippet: &str, zig_path_var: Option<&str>) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("zig-tools-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    // The PATH is emptied inside the shell, after it started: builtins are all that is needed.
    let script = format!(
        ". {}\nPATH={}\n{snippet}",
        posix_path(&root().join("scripts/zig-tools.sh")),
        posix_path(&dir)
    );
    let mut cmd = bash();
    cmd.env_remove("CARGO_ZIGBUILD_ZIG_PATH");
    if let Some(value) = zig_path_var {
        cmd.env("CARGO_ZIGBUILD_ZIG_PATH", value);
    }
    let out = cmd.arg("-c").arg(script).output().expect("bash runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn without_the_tools_the_check_fails_and_names_both() {
    let (ok, out) = run_snippet(
        "zig_tools_check && echo found || echo \"missing: $ZIG_TOOLS_MISSING\"",
        None,
    );
    assert!(ok);
    assert_eq!(out.trim(), "missing: cargo-zigbuild and zig", "{out}");
}

#[test]
fn a_zig_path_that_is_not_a_file_is_reported_with_the_path() {
    let (_, out) = run_snippet(
        "zig_tools_check; echo \"$ZIG_TOOLS_MISSING\"",
        Some("/nonexistent/zig"),
    );
    assert!(
        out.contains("CARGO_ZIGBUILD_ZIG_PATH=/nonexistent/zig"),
        "{out}"
    );
}

#[test]
fn only_the_arm_target_asks_for_zig_and_only_off_an_arm_machine() {
    let (_, out) = run_snippet(
        "needs_zig_build x86_64-unknown-linux-musl && echo x86 || echo no-x86; \
         uname() { echo x86_64; }; \
         needs_zig_build aarch64-unknown-linux-musl && echo arm-on-x86 || echo no-arm-on-x86; \
         uname() { echo aarch64; }; \
         needs_zig_build aarch64-unknown-linux-musl && echo arm-on-arm || echo no-arm-on-arm",
        None,
    );
    assert_eq!(
        out.split_whitespace().collect::<Vec<_>>(),
        ["no-x86", "arm-on-x86", "no-arm-on-arm"],
        "{out}"
    );
}

#[test]
fn the_release_route_never_skips_arm_silently_and_never_fails_for_it() {
    let route = read("scripts/release-local.sh");
    assert!(
        route.contains("zig-tools.sh"),
        "release-local.sh must use zig-tools.sh"
    );
    assert!(
        route.contains("no ARM archive was built"),
        "release-local.sh must say plainly that no ARM archive was built"
    );
    assert!(
        route.contains("OPTIONAL_TARGETS=(aarch64-unknown-linux-musl)"),
        "the ARM target must stay optional, so absent tools never fail a release"
    );
    assert!(
        route.contains("qemu-aarch64"),
        "the ARM programs must be smoke-tested under qemu where it exists"
    );
    assert!(
        route.contains("NOT RUN"),
        "built-and-not-run must be recorded in words"
    );
}

#[test]
fn packaging_builds_with_zigbuild_and_ships_the_diagrams_the_readme_embeds() {
    let pack = read("scripts/package-release.sh");
    assert!(
        pack.contains("cargo zigbuild"),
        "package-release.sh must build ARM with zigbuild"
    );
    assert!(
        pack.contains("docs/assets/diagrams/*.svg"),
        "the archive README embeds the diagrams, so the archive must carry them"
    );
    // Every image the archive README embeds is a file the archive will carry.
    let readme = read("README.md");
    let diagrams = root().join("docs/assets/diagrams");
    for line in readme.lines() {
        if let Some(start) = line.find("](docs/assets/diagrams/") {
            let rest = &line[start + 2..];
            let path = &rest[..rest.find(')').expect("closing parenthesis")];
            assert!(
                root().join(path).starts_with(&diagrams) && root().join(path).is_file(),
                "{path} is embedded by the README but is not a file"
            );
        }
    }
}

#[test]
fn the_runbook_says_how_to_get_the_tools_and_what_happens_without_them() {
    let runbook = read("docs/06-runbooks/release-local.md");
    for needle in [
        "cargo install cargo-zigbuild",
        "CARGO_ZIGBUILD_ZIG_PATH",
        "qemu-user-static",
        "no ARM archive was built",
    ] {
        assert!(runbook.contains(needle), "the runbook lacks `{needle}`");
    }
    let release = read("docs/04-ops-reference/RELEASE.md");
    assert!(
        release.contains("cargo-zigbuild"),
        "RELEASE.md must name the tools"
    );
}
