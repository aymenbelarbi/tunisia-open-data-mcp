//! The files under `examples/deploy/` and the guides that use them.
//!
//! A reader copies these files as they are, so a mistake in one is a mistake in somebody's
//! server: a token that everyone can read in the repository, a container that runs as root, a
//! setting the program does not know and therefore ignores. Nothing here starts a container.
//! `scripts/test-image.py` does that.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tn_conformance::root;

const FILES: &str = "examples/deploy";
const GUIDES: &str = "docs/04-ops-reference/hosting";

/// The pages of the folder that are not a guide to one place, and so have their own headings.
const OTHER_PAGES: &[&str] = &[
    "README.md",
    "CONTAINER-IMAGE.md",
    "SELF-HOSTING.md",
    "CLOUDFLARE-TUNNEL.md",
];

/// The sections of a guide, in their order. A reader who has followed one guide knows where
/// everything is in the next one.
const SECTIONS: &[&str] = &[
    "What this is",
    "Who it is for",
    "How it fits together",
    "What is free and what is not",
    "Before you start",
    "Create the account",
    "Choose a region",
    "Install the tools",
    "Get the image",
    "Write the configuration",
    "Make the tokens",
    "Deploy",
    "HTTPS and the public name",
    "Check the deployment",
    "Ask a real question",
    "Read the logs",
    "When something goes wrong",
    "Update",
    "Roll back",
    "Data and backups",
    "Security",
    "Size",
    "Scaling",
    "Control the cost",
    "Remove everything",
    "Sources and review date",
];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Every file of a folder that Git would keep, as its path from the root and its text.
///
/// A maintainer who tried a deployment has tokens beside these files. Git ignores them, and so
/// does this test: it reads what a clone of the repository holds.
fn kept(folder: &str) -> Vec<(String, String)> {
    let root = root();
    let mut paths = Vec::new();
    walk(&root.join(folder), &mut paths);
    let ignored = [
        "/secrets/",
        "/.env",
        "/token",
        "/mcp_tokens",
        "/token.env",
        "/package/",
    ];
    paths
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (name, path)
        })
        .filter(|(name, _)| {
            !name.contains("__pycache__")
                && !ignored
                    .iter()
                    .any(|i| name.ends_with(i) || (i.ends_with('/') && name.contains(i)))
        })
        .map(|(name, path)| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{name} is not text: {e}"));
            (name, text)
        })
        .collect()
}

/// The lines that do something: no comment of a YAML, shell, TOML, nginx or Caddy file.
fn working_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Every `TN_…` name of a text.
fn settings(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .filter(|word| word.starts_with("TN_") && word.len() > 3 && !word.ends_with('_'))
        .map(str::to_owned)
        .collect()
}

/// A setting with a spelling mistake is ignored by the program, and the server then runs
/// without the protection the file promises.
#[test]
fn every_setting_in_the_files_and_the_guides_exists_in_the_code() {
    let root = root();
    let mut sources = Vec::new();
    for folder in ["crates", "servers"] {
        walk(&root.join(folder), &mut sources);
    }
    let mut known = BTreeSet::new();
    for path in sources {
        let inside_src = path.components().any(|c| c.as_os_str() == "src");
        if inside_src && path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for quoted in text.split('"').filter(|q| q.starts_with("TN_")) {
                known.extend(settings(quoted));
            }
        }
    }
    assert!(known.contains("TN_MCP_TRANSPORT"), "the code was not read");

    let mut unknown = Vec::new();
    for (name, text) in kept(FILES).into_iter().chain(kept(GUIDES)) {
        for setting in settings(&text) {
            if !known.contains(&setting) {
                unknown.push(format!("{name}: {setting}"));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "these settings are read by no program, so writing them does nothing:\n  {}",
        unknown.join("\n  ")
    );
}

/// No file holds a value the server would accept as a token.
///
/// A token has at least 32 characters and the guides make them with `openssl rand -hex 32`.
#[test]
fn no_deployment_file_holds_a_token() {
    let mut found = Vec::new();
    for (name, text) in kept(FILES) {
        for (number, line) in text.lines().enumerate() {
            let long_hex = line
                .split(|c: char| !c.is_ascii_hexdigit())
                .any(|run| run.len() >= 32);
            // The digest of an image is the one long hexadecimal number these files may carry.
            if long_hex && !line.contains("sha256:") {
                found.push(format!("{name}:{}: {line}", number + 1));
            }
            if let Some((_, value)) = line.split_once("TN_MCP_TOKEN=") {
                let value = value.trim_matches(['"', '\'', ' ']);
                let is_reference = value.starts_with('$') || value.starts_with('%');
                if !value.is_empty() && !is_reference {
                    found.push(format!("{name}:{}: {line}", number + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a token in the repository is a token everyone has:\n  {}",
        found.join("\n  ")
    );
}

/// What a container of these examples may never be given, and what the operator alone decides.
#[test]
fn no_deployment_file_weakens_the_server() {
    const NEVER: &[(&str, &str)] = &[
        ("privileged: true", "the container would own the machine"),
        (
            "hostNetwork: true",
            "the pod would share the machine's network",
        ),
        (
            "network_mode: host",
            "the container would share the machine's network",
        ),
        ("hostPID: true", "the pod would see the machine's processes"),
        (
            "allowPrivilegeEscalation: true",
            "a process could gain rights",
        ),
        ("runAsUser: 0", "the program would run as root"),
        ("user: root", "the program would run as root"),
        (
            "TN_MCP_AUTH",
            "the open mode was removed, and the server refuses to start",
        ),
        (
            "TN_MCP_PUBLIC_ACK",
            "the open mode was removed, and the server refuses to start",
        ),
        (
            "TN_LOG_UNTRUSTED",
            "text of a portal would enter the log as it is",
        ),
        (
            "TN_MCP_READYZ_DETAIL",
            "anyone could read the state of every portal",
        ),
        ("--allow-unauthenticated-mcp", "no such mode exists"),
        ("insecureSkipVerify", "a certificate would not be checked"),
        ("noTLSVerify: true", "a certificate would not be checked"),
    ];
    let mut found = Vec::new();
    for (name, text) in kept(FILES) {
        for line in working_lines(&text) {
            for (banned, why) in NEVER {
                if line.contains(banned) {
                    found.push(format!("{name}: `{line}`: {why}"));
                }
            }
            // Two portals serve no HTTPS. Reading them in plaintext is the operator's choice, so
            // the files show the line as a comment and never set it.
            let plain: String = line.chars().filter(|c| !" \"'".contains(*c)).collect();
            if plain.contains("TN_REFUSE_PLAINTEXT=0") || plain.contains("TN_REFUSE_PLAINTEXT:0") {
                found.push(format!(
                    "{name}: `{line}`: the operator decides about plaintext, in a line they uncomment"
                ));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Each container of the cluster files runs without root, without extra rights and without a
/// place to write, and is given time to finish its answers.
#[test]
fn the_cluster_files_confine_the_server() {
    for name in ["base/deployment.yaml", "ins/deployment.yaml"] {
        let path = format!("{FILES}/kubernetes/{name}");
        let text = std::fs::read_to_string(root().join(&path)).unwrap();
        for wanted in [
            "runAsNonRoot: true",
            "allowPrivilegeEscalation: false",
            "readOnlyRootFilesystem: true",
            "drop: [ALL]",
            "automountServiceAccountToken: false",
            "path: /healthz",
            "path: /readyz",
            "limits:",
            "replicas: 1",
        ] {
            assert!(
                working_lines(&text).any(|line| line.contains(wanted)),
                "{path} does not say `{wanted}`"
            );
        }
        let grace: u64 = working_lines(&text)
            .find_map(|line| line.strip_prefix("terminationGracePeriodSeconds: "))
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or_else(|| panic!("{path} gives the server no time to finish"));
        // The server takes up to `TN_MCP_DRAIN_SECONDS`, 20 by default, to finish its answers.
        assert!(grace >= 40, "{path}: {grace} seconds are too few");
    }
}

/// The ten guides have the same sections in the same order.
#[test]
fn every_guide_has_the_same_sections() {
    let mut guides = 0;
    for (name, text) in kept(GUIDES) {
        let page = name.rsplit('/').next().unwrap();
        if OTHER_PAGES.contains(&page) {
            continue;
        }
        guides += 1;
        let mut in_code = false;
        let headings: Vec<&str> = text
            .lines()
            .filter(|line| {
                if line.starts_with("```") {
                    in_code = !in_code;
                }
                !in_code
            })
            .filter_map(|line| line.strip_prefix("## "))
            .filter(|heading| *heading != "Contents")
            .collect();
        assert_eq!(headings, SECTIONS, "{name}");
    }
    assert_eq!(guides, 10, "the comparison page lists ten places");
}

/// A page that tells a reader to edit or run a file of this folder names one that exists, and
/// every file of the folder is named by a page.
#[test]
fn the_guides_and_the_files_know_each_other() {
    let pages: String = kept(GUIDES)
        .into_iter()
        .chain(
            kept(FILES)
                .into_iter()
                .filter(|(name, _)| name.ends_with(".md")),
        )
        .map(|(_, text)| text)
        .collect();
    for (name, _) in kept(FILES) {
        let folder = name
            .strip_prefix("examples/deploy/")
            .and_then(|rest| rest.split('/').next())
            .unwrap();
        assert!(
            pages.contains(&format!("examples/deploy/{folder}")) || folder.ends_with(".md"),
            "{name} is used by no guide"
        );
    }
    for word in pages.split(|c: char| c.is_whitespace() || "`()\"'<>,;|".contains(c)) {
        if let Some(start) = word.find("examples/deploy/") {
            let path = word[start..].trim_end_matches(['.', ':', '/']);
            let generated = [
                "secrets",
                ".env",
                "token",
                "mcp_tokens",
                "token.env",
                "package",
            ];
            let last = path.rsplit('/').next().unwrap();
            if generated.contains(&last) || path.contains("/secrets/") || path.contains('*') {
                continue;
            }
            assert!(
                root().join(path).exists(),
                "a guide names `{path}`, which does not exist"
            );
        }
    }
}
