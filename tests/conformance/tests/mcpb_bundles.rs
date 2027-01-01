//! The MCP Bundle manifests stay true to the programs they pack (#439).
//!
//! A bundle (`.mcpb`) is one file an assistant installs: the program and a manifest that
//! says how to start it. `scripts/package-mcpb.sh` fills the version, the platform and the
//! tool list from the program itself and starts the program again from the unpacked bundle,
//! so those cannot drift. What a script run does not see is checked here: that each manifest
//! names a server that exists, starts the file the script puts in the bundle, carries no
//! setting at all (so none can carry a secret), and that the packaging tool is pinned.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use serde_json::Value;
use tn_conformance::root;

/// The manifests, by the program each is named after.
fn manifests() -> Vec<(String, Value)> {
    let dir = root().join("scripts/mcpb");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("scripts/mcpb is readable") {
        let path = entry.expect("a directory entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let program = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("a file name")
            .to_owned();
        let text = std::fs::read_to_string(&path).expect("the manifest reads");
        let manifest = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("scripts/mcpb/{program}.json is not JSON: {e}"));
        found.push((program, manifest));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn text<'a>(manifest: &'a Value, pointer: &str) -> &'a str {
    manifest
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("the manifest has no text at {pointer}"))
}

#[test]
fn each_manifest_starts_a_server_that_exists() {
    let manifests = manifests();
    assert!(!manifests.is_empty(), "scripts/mcpb holds no manifest");
    for (program, manifest) in &manifests {
        assert!(
            root()
                .join("servers")
                .join(program)
                .join("Cargo.toml")
                .is_file(),
            "scripts/mcpb/{program}.json names no server under servers/"
        );
        assert_eq!(text(manifest, "/name"), program, "{program}: name");
        assert_eq!(text(manifest, "/server/type"), "binary", "{program}: type");
        assert_eq!(
            text(manifest, "/server/entry_point"),
            format!("server/{program}"),
            "{program}: the script puts the program at server/<name>"
        );
        assert_eq!(
            text(manifest, "/server/mcp_config/command"),
            format!("${{__dirname}}/server/{program}"),
            "{program}: the command must start the file in the bundle"
        );
        assert_eq!(
            text(
                manifest,
                "/server/mcp_config/platform_overrides/win32/command"
            ),
            format!("${{__dirname}}/server/{program}.exe"),
            "{program}: the Windows command"
        );
    }
}

/// The script fills these from the program. A value typed here would be a second copy.
#[test]
fn the_version_the_tools_and_the_platform_are_left_to_the_script() {
    for (program, manifest) in manifests() {
        assert_eq!(
            text(&manifest, "/version"),
            "0.0.0",
            "{program}: the version is filled when the bundle is packed"
        );
        assert_eq!(
            manifest.pointer("/tools"),
            Some(&Value::Array(Vec::new())),
            "{program}: the tool list is read from the program when the bundle is packed"
        );
        assert_eq!(
            manifest.pointer("/compatibility/platforms"),
            Some(&Value::Array(Vec::new())),
            "{program}: the platform is that of the program packed"
        );
    }
}

/// A server needs no account or key, so a bundle asks the user for nothing.
#[test]
fn no_manifest_asks_for_a_setting_or_passes_an_environment() {
    for (program, manifest) in manifests() {
        assert!(
            manifest.get("user_config").is_none(),
            "{program}: a bundle setting was added. The servers need no account or key; a \
             setting that carries a secret must be marked `sensitive` and documented in \
             SECURITY.md before this test is changed"
        );
        assert!(
            manifest.pointer("/server/mcp_config/env").is_none(),
            "{program}: the manifest passes environment variables to the program"
        );
    }
}

/// A bundle says that it contacts only the sites it reads, so it names each of them.
#[test]
fn a_bundle_names_every_site_its_program_reads() {
    let portals: Vec<&str> = tn_ckan_server::PortalId::ALL
        .into_iter()
        .map(|id| tn_ckan_server::PortalProfile::of(id).host())
        .collect();
    let publishers: Vec<&str> = tn_publications::Publisher::ALL
        .into_iter()
        .map(tn_publications::Publisher::host)
        .collect();
    let bundles = manifests();
    for (program, hosts) in [
        ("tn-opendata-mcp", portals),
        ("tn-publications-mcp", publishers),
    ] {
        let (_, manifest) = bundles
            .iter()
            .find(|(name, _)| name == program)
            .expect("a bundle for each of the two programs");
        let long = text(manifest, "/long_description");
        let missing: Vec<&str> = hosts
            .into_iter()
            .map(|h| h.strip_prefix("www.").unwrap_or(h))
            .filter(|h| !long.contains(h))
            .collect();
        assert!(
            missing.is_empty(),
            "{program}: the long description does not name {missing:?}"
        );
    }
}

/// What the bundle tells a user about the project must stay said.
#[test]
fn each_manifest_states_the_licence_and_that_the_project_is_independent() {
    let workspace = std::fs::read_to_string(root().join("Cargo.toml")).expect("Cargo.toml");
    let licence = workspace
        .lines()
        .find_map(|l| l.strip_prefix("license = "))
        .expect("the workspace licence")
        .trim_matches('"');
    for (program, manifest) in manifests() {
        assert_eq!(text(&manifest, "/license"), licence, "{program}: licence");
        let long = text(&manifest, "/long_description");
        for needle in [
            "only reads",
            "needs no account or key",
            "not run or endorsed by the Tunisian government",
        ] {
            assert!(
                long.contains(needle),
                "{program}: the long description no longer says `{needle}`"
            );
        }
    }
}

#[test]
fn the_packaging_tool_is_pinned_and_the_release_packs_every_manifest() {
    let script =
        std::fs::read_to_string(root().join("scripts/package-mcpb.sh")).expect("package-mcpb.sh");
    let pinned = script
        .lines()
        .find_map(|l| l.strip_prefix("MCPB_CLI_VERSION="))
        .expect("package-mcpb.sh pins no version of the packaging tool")
        .trim_matches('"');
    assert!(
        pinned.split('.').count() == 3 && pinned.split('.').all(|n| n.parse::<u32>().is_ok()),
        "the packaging tool must be pinned to an exact version, not `{pinned}`"
    );
    assert!(
        script.contains("\"@anthropic-ai/mcpb@$MCPB_CLI_VERSION\""),
        "package-mcpb.sh does not run the packaging tool at the pinned version"
    );

    let release =
        std::fs::read_to_string(root().join("scripts/release-local.sh")).expect("release-local");
    let packed: BTreeSet<String> = release
        .lines()
        .find_map(|l| l.strip_prefix("BUNDLE_PROGRAMS=("))
        .expect("release-local.sh lists no bundle programs")
        .trim_end_matches(')')
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let described: BTreeSet<String> = manifests().into_iter().map(|(p, _)| p).collect();
    assert_eq!(
        packed, described,
        "release-local.sh packs {packed:?}, and scripts/mcpb holds manifests for {described:?}"
    );
}
