//! Every client the project names as a target has a ready configuration, and every
//! configuration file shipped under `examples/` parses and starts a program that exists.
//!
//! Nothing parsed the two configuration files before, so a trailing comma or a renamed
//! binary would have shipped in the release archive. And the client table named clients with
//! no folder to go with them. The checkers run on text that breaks the rule as well as on the
//! tree, so a guard that stopped looking fails here.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::Path;
use tn_conformance::root;

/// Variables a client entry may set. Remote mode is never started by a client over stdio.
const ENV_ALLOWED_PREFIXES: &[&str] = &["TN_", "RUST_LOG"];

fn shipped_programs() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join("servers"))
        .expect("servers/")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// What is wrong with one client configuration, given the programs that ship.
fn config_problems(text: &str, programs: &[String]) -> Vec<String> {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return vec![format!("not valid JSON: {e}")],
    };
    let mut found = Vec::new();
    let Some(servers) = value.get("mcpServers").and_then(|s| s.as_object()) else {
        return vec!["no `mcpServers` object".into()];
    };
    if servers.is_empty() {
        found.push("`mcpServers` is empty".into());
    }
    for (name, entry) in servers {
        let Some(command) = entry.get("command").and_then(|c| c.as_str()) else {
            found.push(format!("`{name}` has no `command`"));
            continue;
        };
        let file = command.rsplit(['/', '\\']).next().unwrap_or(command);
        let program = file.strip_suffix(".exe").unwrap_or(file);
        if !programs.iter().any(|p| p == program) {
            found.push(format!(
                "`{name}` runs `{program}`, which is not a shipped program"
            ));
        }
        let args_ok = entry.get("args").is_none_or(|a| {
            a.as_array()
                .is_some_and(|a| a.iter().all(serde_json::Value::is_string))
        });
        if !args_ok {
            found.push(format!(
                "`{name}` has `args` that are not a list of strings"
            ));
        }
        if let Some(env) = entry.get("env").and_then(|e| e.as_object()) {
            for (key, val) in env {
                if !ENV_ALLOWED_PREFIXES.iter().any(|p| key.starts_with(p)) {
                    found.push(format!("`{name}` sets `{key}`, which no server reads"));
                }
                if key == "TN_MCP_TRANSPORT" && val.as_str() != Some("stdio") {
                    found.push(format!(
                        "`{name}` sets remote mode for a client that starts it over stdio"
                    ));
                }
            }
        }
    }
    found
}

fn json_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir)
        .expect("examples dir")
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

#[test]
fn every_configuration_file_under_examples_parses_and_names_a_shipped_program() {
    let programs = shipped_programs();
    assert!(
        programs.iter().any(|p| p == "tn-opendata-mcp"),
        "{programs:?}"
    );
    let mut files = Vec::new();
    json_files(&root().join("examples"), &mut files);
    assert!(
        files.len() >= 3,
        "expected claude-desktop, cursor and generic-stdio: {files:?}"
    );
    for file in files {
        let text = std::fs::read_to_string(&file).expect("read");
        let found = config_problems(&text, &programs);
        assert!(found.is_empty(), "{}: {found:?}", file.display());
    }
}

#[test]
fn the_checker_rejects_broken_configurations() {
    let programs = vec!["tn-opendata-mcp".to_string()];
    let good = r#"{"mcpServers":{"a":{"command":"/usr/local/bin/tn-opendata-mcp"}}}"#;
    assert!(config_problems(good, &programs).is_empty());
    assert!(
        config_problems(r#"{"mcpServers":{"a":{"command":"x"},}}"#, &programs)[0]
            .contains("not valid JSON")
    );
    assert!(
        config_problems(
            &good.replace("tn-opendata-mcp", "tn-nothing-mcp"),
            &programs
        )[0]
        .contains("not a shipped program")
    );
    let remote =
        r#"{"mcpServers":{"a":{"command":"tn-opendata-mcp","env":{"TN_MCP_TRANSPORT":"http"}}}}"#;
    assert!(!config_problems(remote, &programs).is_empty());
    let windows = r#"{"mcpServers":{"a":{"command":"C:\\x\\tn-opendata-mcp.exe"}}}"#;
    assert!(config_problems(windows, &programs).is_empty());
}

/// The rows of the client table in COMPATIBILITY.md: (client, status cell).
fn client_rows(matrix: &str) -> Vec<(String, String)> {
    matrix
        .lines()
        .skip_while(|l| !l.starts_with("| Client family"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            (cells[0].to_string(), cells[cells.len() - 1].to_string())
        })
        .collect()
}

/// The `examples/<name>/` folders a status cell links to.
fn example_folders(status: &str) -> Vec<String> {
    status
        .split("examples/")
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect()
        })
        .collect()
}

/// What is wrong with a client table, given the log text and a test for an existing folder.
fn table_problems(matrix: &str, log: &str, folder_ok: &dyn Fn(&str) -> bool) -> Vec<String> {
    let rows = client_rows(matrix);
    let mut found = Vec::new();
    if rows.is_empty() {
        found.push("no client table".to_string());
    }
    for (client, status) in rows {
        let lower = status.to_lowercase();
        if lower.contains("not targeted") || lower.contains("cannot connect") {
            continue;
        }
        let folders = example_folders(&status);
        if folders.is_empty() {
            found.push(format!(
                "`{client}` is a target and links no examples folder"
            ));
        }
        for folder in folders {
            if !folder_ok(&folder) {
                found.push(format!("`{client}`: examples/{folder}/ has no README"));
            }
            if !log.lines().any(|l| l.trim_end() == format!("### {folder}")) {
                found.push(format!("`{client}`: the log has no section `{folder}`"));
            }
        }
    }
    found
}

#[test]
fn every_targeted_client_has_an_examples_folder_and_a_log_section() {
    let matrix =
        std::fs::read_to_string(root().join("docs/01-program/COMPATIBILITY.md")).expect("matrix");
    let log = std::fs::read_to_string(root().join("docs/07-reference/CLIENT-VERIFICATION.md"))
        .expect("log");
    let ok = |f: &str| root().join("examples").join(f).join("README.md").is_file();
    let found = table_problems(&matrix, &log, &ok);
    assert!(found.is_empty(), "{found:#?}");
    for named in ["claude-desktop", "cursor", "generic-stdio", "hosted"] {
        assert!(ok(named), "examples/{named}/README.md is missing");
    }
}

#[test]
fn the_table_checker_rejects_a_target_without_a_folder_or_log_section() {
    let head = "| Client family | Transport | Auth | Status |\n|---|---|---|---|\n";
    let log = "### cursor\n";
    let yes = |_: &str| true;
    let no_folder = format!("{head}| Zed | stdio | none | **Expected to work.** |\n");
    assert_eq!(table_problems(&no_folder, log, &yes).len(), 1);
    let no_section =
        format!("{head}| Zed | stdio | none | **Expected to work.** [x](../../examples/zed/) |\n");
    assert_eq!(table_problems(&no_section, log, &yes).len(), 1);
    let fine = format!(
        "{head}| Cursor | stdio | none | **Expected to work.** [x](../../examples/cursor/) |\n"
    );
    assert!(table_problems(&fine, log, &yes).is_empty());
    let skipped = format!("{head}| OAuth | http | oauth | **Not supported, not targeted.** |\n");
    assert!(table_problems(&skipped, log, &yes).is_empty());
}
