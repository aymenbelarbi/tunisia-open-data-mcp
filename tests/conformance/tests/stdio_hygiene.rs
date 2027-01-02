//! Nothing but the protocol is written to standard output (#457).
//!
//! Over stdio, standard output carries the JSON-RPC stream: one stray line there and a
//! client reads a message that is not one. Logs go to standard error (`tn-observability`).
//! This scan holds the rule in the source: no code that ships writes to standard output,
//! except the parse worker, a separate process whose standard output is a pipe to the server
//! that started it, never the client's (`crates/tn-tabular/src/isolation.rs`), and the answer
//! to `--version` or `--help`, after which the program exits without serving
//! (`crates/tn-mcp-remote/src/cli.rs`, and `crates/tn-relay/src/main.rs`, which speaks no MCP).
//! Two more files name the handle and write nothing.
//! `crates/tn-mcp-remote/src/stdio.rs` duplicates the descriptor for the transport, and
//! `crates/tn-mcp-remote/src/owed.rs` duplicates it to learn that its reader has gone (#520).
//! The release programs are also checked running: `release_programs_stay_within_their_budgets` in
//! `tests/conformance/tests/release_programs.rs` requires exactly one line on standard output
//! per request.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;

/// Files allowed to name standard output, and why.
const ALLOWED: &[(&str, &str)] = &[
    (
        "crates/tn-tabular/src/isolation.rs",
        "the parse worker answers its parent over its own standard output",
    ),
    (
        "crates/tn-mcp-remote/src/cli.rs",
        "`--version` and `--help` are answered on standard output, and the program then exits \
         without serving",
    ),
    (
        "crates/tn-relay/src/main.rs",
        "`--version` and `--help` of the relay, which serves over HTTP and has no protocol on \
         standard output",
    ),
    (
        "crates/tn-mcp-remote/src/stdio.rs",
        "names the handle to duplicate its descriptor for the transport when the stream is a \
         socket; nothing is written through it",
    ),
    (
        "crates/tn-mcp-remote/src/owed.rs",
        "names the handle to duplicate its descriptor and watch for the reader closing its \
         end, after the input has ended; nothing is written through it",
    ),
];

/// What writes to standard output in Rust.
const WRITERS: [&str; 4] = ["println!", "print!(", "std::io::stdout", "io::stdout()"];

/// The source of `text` outside `#[cfg(test)]` modules and comments, line by line.
fn shipped_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            // Test modules sit at the end of a file in this workspace.
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        out.push((number + 1, line));
    }
    out
}

#[test]
fn nothing_but_the_protocol_writes_to_standard_output() {
    let root = tn_conformance::root();
    let mut files = Vec::new();
    for dir in ["crates", "servers"] {
        let base = root.join(dir);
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let src = entry.path().join("src");
            if src.is_dir() {
                tn_conformance::rust_sources(&src, &mut files);
            }
        }
    }
    assert!(files.len() > 50, "only {} source files found", files.len());

    let mut found = Vec::new();
    for file in &files {
        let relative = file.strip_prefix(&root).unwrap_or(file);
        let name = relative.to_string_lossy().replace('\\', "/");
        if ALLOWED
            .iter()
            .any(|(allowed, _)| Path::new(allowed) == Path::new(&name))
        {
            continue;
        }
        let text = std::fs::read_to_string(file).expect("source");
        for (number, line) in shipped_lines(&text) {
            if WRITERS.iter().any(|w| line.contains(w)) && !line.contains("eprint") {
                found.push(format!("{name}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "shipped code writes to standard output, which carries the protocol over stdio:\n  {}",
        found.join("\n  ")
    );
}

#[test]
fn every_allowed_writer_exists_and_still_writes() {
    let root = tn_conformance::root();
    for (file, why) in ALLOWED {
        let text = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} ({why}): {e}"));
        assert!(
            WRITERS.iter().any(|w| text.contains(w)),
            "{file} no longer writes to standard output; remove it from ALLOWED"
        );
    }
}
