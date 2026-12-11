//! Every hand-run protocol example teaches a handshake that exists (DOC-22).
//!
//! `2026-07-28` removed `initialize`: a client of it puts the revision and its
//! capabilities in each request's `_meta`, and probes with `server/discover`. Until M11
//! every example in this repository sent `initialize` naming `2026-07-28` — a pairing
//! the revision it names does not have, which the server quietly answers at
//! `2025-11-25`. A reader comparing those examples with the specification, or with
//! `COMPATIBILITY.md`, found the repository contradicting itself.
//!
//! So: no document pairs `initialize` with `2026-07-28`, and each document a reader
//! copies requests from shows the stateless form. `first_response.rs` and
//! `remote_lifecycle.rs` run those forms against a real server, over stdio and HTTP.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{markdown_sources, relative, root};

/// Where a reader copies a request from, and so where the stateless form must be.
const SNIPPET_FILES: &[&str] = &[
    "README.md",
    "examples/cli/README.md",
    "examples/hosted/README.md",
    "docs/06-runbooks/troubleshooting.md",
];

/// One JSON-RPC request per line, as the examples write them.
fn requests(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.contains("\"jsonrpc\""))
        .map(|(at, line)| (at + 1, line))
}

#[test]
fn no_example_sends_initialize_naming_the_revision_that_removed_it() {
    let root = root();
    let mut documents = Vec::new();
    markdown_sources(&root, &mut documents);
    let mut offending = Vec::new();
    for path in &documents {
        let shown = relative(path, &root);
        // The audit quotes the defect it found, and the archive is history.
        if shown.contains("09-archive") || shown.contains("AUDIT-") || shown == "CHANGELOG.md" {
            continue;
        }
        let text = std::fs::read_to_string(path).expect("readable");
        // A request may be wrapped over lines, so the window is the request's own
        // line and the two after it.
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if !line.contains("\"method\":\"initialize\"") {
                continue;
            }
            let window = lines
                .get(at..lines.len().min(at + 3))
                .unwrap_or_default()
                .join(" ");
            if window.contains("\"protocolVersion\":\"2026-07-28\"")
                || window.contains("\"protocolVersion\": \"2026-07-28\"")
            {
                offending.push(format!("{shown}:{}", at + 1));
            }
        }
    }
    assert!(
        offending.is_empty(),
        "`initialize` naming 2026-07-28, a revision with no `initialize` — use the \
         stateless form, or name 2025-11-25 for the handshake:\n{}",
        offending.join("\n")
    );
}

#[test]
fn every_snippet_file_shows_the_stateless_form() {
    let root = root();
    for file in SNIPPET_FILES {
        let text =
            std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let stateless: Vec<usize> = requests(&text)
            .filter(|(_, line)| {
                line.contains("io.modelcontextprotocol/protocolVersion")
                    || line.contains("\"method\":\"server/discover\"")
            })
            .map(|(at, _)| at)
            .collect();
        assert!(
            !stateless.is_empty(),
            "{file} shows no 2026-07-28 request: a reader copying from it learns only \
             the handshake that revision removed"
        );
        // A stateless request carries both keys the revision requires, or the server
        // refuses it with -32602 before it reaches a tool.
        for (at, line) in requests(&text) {
            let names_revision = line.contains("io.modelcontextprotocol/protocolVersion");
            if names_revision {
                assert!(
                    line.contains("io.modelcontextprotocol/clientCapabilities"),
                    "{file}:{at}: a 2026-07-28 request without clientCapabilities is \
                     refused: {line}"
                );
            }
        }
    }
}
