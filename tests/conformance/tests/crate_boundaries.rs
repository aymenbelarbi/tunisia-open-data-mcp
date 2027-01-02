//! The SDK boundary: the domain modules never name `rmcp` (CODE-24, #451).
//!
//! `docs/05-architecture/dependency-matrix.md`, rule 1: `tn-mcp-common` owns and
//! re-exports `rmcp`; the crates that define tools or host the transport also name it,
//! because the `#[tool]` macros expand against it; "the clients, `tn-http`, `tn-cache` and
//! the parsers do not". Without a test that sentence is a wish: a `use rmcp::...` in a
//! parser would make the SDK harder to replace and nothing would say so.
//!
//! The domain modules are everything below the server layer:
//!
//! - the whole of `tn-http`, `tn-cache`, `tn-tabular`, `tn-mcp-security` and
//!   `tn-ckan-client` (its `mcp.rs` is a feature-gated mapping that goes through
//!   `tn-mcp-common`, and is held to the same rule);
//! - `tn-ins-client` and `tn-publications` except `server.rs`, which holds the tool router;
//! - `tn-html-crawl` except `environnement_server.rs` and `interieur_server.rs`, which
//!   hold the tool routers.
//!
//! A child module of a server-layer file belongs to that layer: `src/server/…` beside
//! `src/server.rs` is not a domain module.
//!
//! `tn-ckan-server`, `tn-mcp-common`, `tn-mcp-remote` and `tn-observability` are the server
//! layer and its plumbing, and are not scanned. Comments are not code, and a file's own
//! `#[cfg(test)]` tail is not scanned either: a test may build a protocol value to look at
//! what a mapping produced.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The code of a source file that is not a comment, up to its test module.
///
/// The cut is made at a `#[cfg(test)]` line that is followed by `mod`, not at every such
/// line: a `#[cfg(test)]` on a helper or an import in the middle of a file must not hide
/// the rest of it from the scan.
fn code_before_tests(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let cut = lines
        .iter()
        .enumerate()
        .find(|(at, line)| {
            line.trim() == "#[cfg(test)]"
                && lines
                    .iter()
                    .skip(at + 1)
                    .map(|next| next.trim())
                    .find(|next| !next.is_empty() && !next.starts_with("#["))
                    .is_some_and(|next| next.starts_with("mod ") || next.starts_with("pub mod "))
        })
        .map_or(lines.len(), |(at, _)| at);
    lines
        .iter()
        .take(cut)
        .filter(|line| !line.trim_start().starts_with("//"))
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `code` names the crate: `rmcp` as a path root, a `use`, or an attribute
/// argument, not a longer identifier that contains it.
fn names_rmcp(code: &str) -> bool {
    code.match_indices("rmcp").any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + 4..].chars().next();
        let part_of_a_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        // `tn_mcp_common::rmcp` re-exports it; naming it through the re-export is naming it
        // all the same.
        !part_of_a_word(before) && !part_of_a_word(after)
    })
}

/// The source files of the domain modules.
fn domain_modules() -> Vec<PathBuf> {
    let root = root();
    let mut files = Vec::new();
    for whole in [
        "tn-http",
        "tn-cache",
        "tn-tabular",
        "tn-mcp-security",
        "tn-ckan-client",
        "tn-geo",
    ] {
        rust_files(&root.join("crates").join(whole).join("src"), &mut files);
    }
    for (partly, server_layer) in [
        ("tn-ins-client", &["server.rs"][..]),
        (
            "tn-html-crawl",
            &["environnement_server.rs", "interieur_server.rs"][..],
        ),
        ("tn-publications", &["server.rs"][..]),
        ("tn-geo-server", &["server.rs"][..]),
    ] {
        let src = root.join("crates").join(partly).join("src");
        let mut all = Vec::new();
        rust_files(&src, &mut all);
        files.extend(all.into_iter().filter(|path| {
            let layer_file = path
                .file_name()
                .is_some_and(|n| server_layer.iter().any(|s| n == *s));
            let child_of_layer_file = server_layer
                .iter()
                .any(|s| path.starts_with(src.join(s.trim_end_matches(".rs"))));
            !layer_file && !child_of_layer_file
        }));
    }
    files
}

#[test]
fn the_domain_modules_never_name_rmcp() {
    let files = domain_modules();
    assert!(
        files.len() > 40,
        "only {} domain modules found: the walk is broken and this guard checks nothing",
        files.len()
    );
    let offenders: Vec<String> = files
        .iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).expect("a readable source file");
            names_rmcp(&code_before_tests(&text))
        })
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "these domain modules name rmcp; the SDK boundary is tn-mcp-common \
         (docs/05-architecture/dependency-matrix.md, rule 1):\n{}",
        offenders.join("\n")
    );
}

/// The manifests agree with the sources: a domain crate that does not name `rmcp` in code
/// must not depend on it either.
#[test]
fn the_domain_crates_do_not_depend_on_rmcp() {
    for name in [
        "tn-http",
        "tn-cache",
        "tn-tabular",
        "tn-mcp-security",
        "tn-ckan-client",
    ] {
        let manifest = root().join("crates").join(name).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).expect("a manifest");
        let depends = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| line.trim_start().starts_with("rmcp"));
        assert!(!depends, "{name} depends on rmcp: {}", manifest.display());
    }
}

/// The geographic tables are written by programs under `crates/tn-geo/examples/` (ADR-0032).
/// The parsers those need stay out of `tn-geo`. `tn-geo-server` reads publishers' answers
/// (ADR-0033), through the family's one table parser and as GeoJSON, which is JSON: it brings no
/// parser of its own, and no parser of a map format is in the workspace at all.
#[test]
fn the_geographic_crates_bring_no_parser_of_their_own() {
    for (name, allowed) in [
        ("tn-geo", &[][..]),
        ("tn-geo-server", &["serde_json", "tn-tabular"][..]),
    ] {
        let manifest = root().join("crates").join(name).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).expect("a manifest");
        let shipped: Vec<&str> = text
            .lines()
            .skip_while(|line| *line != "[dependencies]")
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split(['.', ' ', '=']).next())
            .collect();
        assert!(shipped.contains(&"serde"), "{name}: the walk is broken");
        for parser in [
            "calamine",
            "csv",
            "quick-xml",
            "serde_json",
            "tn-tabular",
            "zip",
        ] {
            assert_eq!(
                shipped.contains(&parser),
                allowed.contains(&parser),
                "{name} and {parser}"
            );
        }
    }
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).expect("a lock file");
    for parser in [
        "geojson",
        "gdal",
        "osmpbf",
        "osmpbfreader",
        "shapefile",
        "topojson",
    ] {
        assert!(
            !lock.contains(&format!("name = \"{parser}\"")),
            "{parser} is in Cargo.lock"
        );
    }
}

#[test]
fn the_scan_sees_a_use_and_a_path_and_ignores_a_word_that_contains_the_name() {
    assert!(names_rmcp("use rmcp::model::Tool;"));
    assert!(names_rmcp("let x: tn_mcp_common::rmcp::model::Tool;"));
    assert!(names_rmcp("#[tool_router(router = r, crate = \"rmcp\")]"));
    assert!(!names_rmcp("let rmcp_version = 1;"));
    assert!(!names_rmcp("let not_rmcp = 1;"));
    // A comment line is dropped before the scan, and the test tail is not read.
    let code =
        code_before_tests("// use rmcp::x;\nfn a() {}\n#[cfg(test)]\nmod t { use rmcp::y; }");
    assert!(!names_rmcp(&code));
    // A `#[cfg(test)]` on a helper is not the test module: what follows it is still scanned.
    let code = code_before_tests(
        "#[cfg(test)]\nfn helper() {}\nuse rmcp::z;\n#[cfg(test)]\nmod t { use rmcp::y; }",
    );
    assert!(names_rmcp(&code));
}
