//! The MCP Registry `server.json` the release route writes (#189).
//!
//! `scripts/make-server-json.py` builds one `server.json` per bundled program from the bundle
//! manifest in `scripts/mcpb/` and the bundle checksums, and validates it against the
//! registry's schema, which the repository keeps (`scripts/registry/server.schema.json`, with its
//! URL and the day it was fetched in `server.schema.SOURCE.txt`). Nothing here needs a network.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::process::Command;

use serde_json::Value;
use tn_conformance::root;

const PROGRAMS: [&str; 6] = [
    "tn-opendata-mcp",
    "tn-ins-mcp",
    "tn-environnement-mcp",
    "tn-interieur-mcp",
    "tn-publications-mcp",
    "tn-geo-mcp",
];

fn script(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new("python3")
        .arg("-I")
        .arg(root().join("scripts/make-server-json.py"))
        .args(args)
        .output()
        .expect("python3 runs")
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("server-json-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A folder holding a fake bundle of `program` and the checksum file beside it.
fn bundles_for(program: &str, version: &str, dir: &std::path::Path) -> String {
    let name = format!("{program}-{version}-linux-x86_64.mcpb");
    std::fs::write(dir.join(&name), b"not a real bundle").expect("bundle");
    let digest = "a".repeat(64);
    std::fs::write(
        dir.join(format!("{name}.sha256")),
        format!("{digest}  {name}\n"),
    )
    .expect("sum");
    digest
}

#[test]
fn every_program_gets_a_valid_server_json_naming_its_bundle_and_checksum() {
    for program in PROGRAMS {
        let dir = scratch(program);
        let digest = bundles_for(program, "1.0.0", &dir);
        let out_file = dir.join("out").join("server.json");
        let result = script(&[
            program.as_ref(),
            "1.0.0".as_ref(),
            dir.as_os_str(),
            out_file.as_os_str(),
        ]);
        assert!(
            result.status.success(),
            "{program}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let document: Value =
            serde_json::from_str(&std::fs::read_to_string(&out_file).expect("written"))
                .expect("JSON");
        assert_eq!(
            document["name"],
            format!("io.github.aymenbelarbi/{program}")
        );
        assert_eq!(document["version"], "1.0.0");
        let package = &document["packages"][0];
        assert_eq!(package["registryType"], "mcpb");
        assert_eq!(package["fileSha256"], digest);
        assert_eq!(package["transport"]["type"], "stdio");
        let url = package["identifier"].as_str().expect("identifier");
        assert!(
            url.starts_with(
                "https://github.com/aymenbelarbi/tunisia-open-data-mcp/releases/download/v1.0.0/"
            ) && url.ends_with(&format!("{program}-1.0.0-linux-x86_64.mcpb")),
            "{url}"
        );
        // The text is the bundle manifest's, not a second copy.
        let manifest: Value = serde_json::from_str(
            &std::fs::read_to_string(root().join(format!("scripts/mcpb/{program}.json")))
                .expect("manifest"),
        )
        .expect("JSON");
        assert_eq!(document["description"], manifest["description"]);
        assert_eq!(document["title"], manifest["display_name"]);
        let said = String::from_utf8_lossy(&result.stdout);
        assert!(said.contains("validated by"), "{said}");
    }
}

#[test]
fn a_server_json_missing_a_required_field_is_refused() {
    let dir = scratch("refuse");
    bundles_for("tn-ins-mcp", "1.0.0", &dir);
    let out_file = dir.join("server.json");
    assert!(
        script(&[
            "tn-ins-mcp".as_ref(),
            "1.0.0".as_ref(),
            dir.as_os_str(),
            out_file.as_os_str()
        ])
        .status
        .success()
    );
    let good: Value = serde_json::from_str(&std::fs::read_to_string(&out_file).unwrap()).unwrap();
    let accepted = script(&["--check".as_ref(), out_file.as_os_str()]);
    assert!(accepted.status.success());

    for field in ["name", "description", "version"] {
        let mut broken = good.clone();
        broken.as_object_mut().unwrap().remove(field);
        let path = dir.join(format!("without-{field}.json"));
        std::fs::write(&path, broken.to_string()).unwrap();
        let refused = script(&["--check".as_ref(), path.as_os_str()]);
        assert!(
            !refused.status.success(),
            "a server.json without `{field}` was accepted"
        );
        assert!(String::from_utf8_lossy(&refused.stderr).contains(field));
    }
    let mut no_hash = good.clone();
    no_hash["packages"][0]
        .as_object_mut()
        .unwrap()
        .insert("fileSha256".into(), Value::String("xyz".into()));
    let path = dir.join("bad-hash.json");
    std::fs::write(&path, no_hash.to_string()).unwrap();
    assert!(
        !script(&["--check".as_ref(), path.as_os_str()])
            .status
            .success()
    );
}

#[test]
fn the_vendored_schema_records_its_url_date_and_hash() {
    let source = std::fs::read_to_string(root().join("scripts/registry/server.schema.SOURCE.txt"))
        .expect("SOURCE file");
    let schema_text = std::fs::read_to_string(root().join("scripts/registry/server.schema.json"))
        .expect("schema");
    let schema: Value = serde_json::from_str(&schema_text).expect("JSON");
    let id = schema["$id"].as_str().expect("$id");
    assert!(
        source.contains(&format!("url:      {id}")),
        "the SOURCE file names another URL than $id"
    );
    assert!(source.contains("fetched:  2026-12-20"));
    // From standard input: before the digest of a file whose name holds a `\`, `sha256sum`
    // prints a `\`, and every path on Windows does.
    let file = std::fs::File::open(root().join("scripts/registry/server.schema.json"))
        .expect("the schema");
    let sums = Command::new("sha256sum")
        .stdin(file)
        .output()
        .expect("sha256sum");
    let digest = String::from_utf8_lossy(&sums.stdout);
    let digest = digest.split_whitespace().next().expect("digest");
    assert!(
        source.contains(digest),
        "the SOURCE file's sha256 is not the file's"
    );
}

#[test]
fn the_release_route_writes_server_json_and_never_submits_it() {
    let route = std::fs::read_to_string(root().join("scripts/release-local.sh")).expect("route");
    assert!(route.contains("make-server-json.py"));
    for forbidden in ["mcp-publisher", "registry.modelcontextprotocol.io"] {
        let code: String = route
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains(forbidden),
            "the route must not contact the registry: {forbidden}"
        );
    }
    let docs = std::fs::read_to_string(root().join("docs/04-ops-reference/RELEASE.md"))
        .expect("RELEASE.md");
    assert!(docs.contains("MCP Registry") && docs.contains("owner"));
}
