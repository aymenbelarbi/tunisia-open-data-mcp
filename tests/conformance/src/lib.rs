//! Shared ground for the conformance suites.
//!
//! Each file under `tests/` is its own binary, so anything they all need was
//! written in each of them. `root()` had **three shapes across six files**, plus
//! three more copies inlined in `protocol.rs`:
//!
//! ```text
//! PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect(…)
//! PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
//! Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
//! ```
//!
//! The `canonicalize()` is not decoration. Without it the path is
//! `…/tests/conformance/../..`, which opens and reads fine — so the difference
//! is invisible until something calls `strip_prefix` against it to print a
//! relative path, at which point the strip silently fails and the failure
//! message names an absolute path with `../..` in the middle. Half the files
//! here do exactly that. Two shapes, one of them subtly wrong for the use it was
//! put to, is the kind of duplication that produces a confusing message on the
//! day something else is already broken.
//!
//! # And now the six servers' surfaces
//!
//! Splitting `protocol.rs` — 994 lines, with a seam its own banner had already
//! marked — left `surfaces()` needed on both sides of the cut. It builds all
//! six servers in-process with nothing to connect to, which is a supported
//! state rather than a compromise: `PortalRegistry::connect(&[])` must serve
//! when every portal is down, so the tool surface, schemas and identity are all
//! reachable without a single request. A conformance suite that needed live
//! portals would be a suite that stops running the day a portal does.
//!
//! This crate is `publish = false` and every dependency it has is here for that
//! function.

// The suites that call this all carry the same allow, and it did not follow the
// code when it moved: this is a library only in the Cargo sense — every caller
// is a test, and a test that cannot locate the workspace root has nothing left
// to check. Panicking is the correct outcome and `Result` would be threaded
// through six files to be unwrapped at each one.
#![allow(clippy::expect_used)]

pub mod contract;
pub mod drift;
pub mod json_schema;
pub mod requests;

use std::path::{Path, PathBuf};

/// The workspace root, canonicalised.
///
/// Canonicalised so that `strip_prefix` against it works — see the module note.
///
/// # Panics
///
/// If the workspace root cannot be resolved, which would mean the test binary
/// is running from somewhere the suite cannot reason about.
#[must_use]
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root resolves")
}

/// A count as the documents write it: `10,902`.
#[must_use]
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Every `.rs` file in the tree, excluding build output and VCS internals.
pub fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    walk(dir, out, "rs");
}

/// Every `.md` file under a directory.
pub fn markdown_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    walk(dir, out, "md");
}

/// Every Markdown document a reader is sent to: the three trees and the top-level files.
///
/// The documentation guards (the diagrams, the README's map, the index) read the same set.
#[must_use]
pub fn reader_documents() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in ["docs", "examples", "fuzz"] {
        markdown_sources(&root().join(dir), &mut out);
    }
    for file in [
        "README.md",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "CHANGELOG.md",
        "CODE_OF_CONDUCT.md",
        "CLAUDE.md",
    ] {
        out.push(root().join(file));
    }
    out.sort();
    out
}

/// The shared walk. Skips `target/` and anything beginning with a dot, which
/// covers `.git` without naming it.
fn walk(dir: &Path, out: &mut Vec<PathBuf>, extension: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "target" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            walk(&path, out, extension);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{markdown_sources, root, rust_sources};

    #[test]
    fn the_root_is_canonical_so_strip_prefix_works() {
        // The property the three shapes disagreed about, and the only reason
        // this helper is shared rather than copied a seventh time.
        let root = root();
        assert!(
            !root.to_string_lossy().contains(".."),
            "the root still contains `..`, so strip_prefix against it will not strip: {}",
            root.display()
        );

        let manifest = root.join("Cargo.toml");
        assert!(manifest.is_file(), "the workspace manifest is not there");
        assert_eq!(
            manifest.strip_prefix(&root).map(std::path::Path::to_str),
            Ok(Some("Cargo.toml")),
            "stripping the root off a path under it must leave a relative path"
        );
    }

    #[test]
    fn the_walks_find_what_the_suites_scan() {
        // A walker that silently returns nothing makes every guard built on it
        // pass. Both walks are sanity-checked at their call sites too; this is
        // the check on the shared implementation.
        let root = root();

        let mut rust = Vec::new();
        rust_sources(&root, &mut rust);
        assert!(rust.len() > 50, "only {} Rust files found", rust.len());
        assert!(
            rust.iter().all(|p| !p.starts_with(root.join("target"))),
            "the walk descended into target/"
        );

        let mut docs = Vec::new();
        markdown_sources(&root.join("docs"), &mut docs);
        assert!(docs.len() > 20, "only {} documents found", docs.len());
    }
}

/// The four single-portal binaries. They serve the bundle's tools through the bundle's router
/// with routes removed, so the documents that describe tools once per tool (the tool
/// reference, the query-capability table, the data-semantics page) describe them through
/// `tn-opendata-mcp` and the page "The single-portal programs".
pub const SINGLE_PORTAL_BINARIES: [&str; 4] = [
    "tn-agridata-mcp",
    "tn-datagovtn-mcp",
    "tn-transport-mcp",
    "tn-openculture-mcp",
];

/// The golden tool-schema files of the six recommended servers, which the documents describe
/// tool by tool. All ten binaries are pinned in `golden/tool-schemas/` (#201); the four
/// single-portal ones are compared by `the_tool_schemas_match_the_golden_record` and are left
/// out here, as they are from the tool counts.
///
/// # Panics
///
/// If the golden directory cannot be read.
#[must_use]
pub fn recommended_schema_files() -> Vec<PathBuf> {
    let dir = root().join("tests/conformance/golden/tool-schemas");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("golden directory")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter(|p| {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned());
            !stem.is_some_and(|s| SINGLE_PORTAL_BINARIES.contains(&s.as_str()))
        })
        .collect();
    files.sort();
    files
}

/// One server's advertised surface, captured without any network.
#[derive(Debug)]
pub struct Surface {
    /// The binary this surface belongs to.
    pub server: &'static str,
    /// Every tool it advertises, sorted by name.
    pub tools: Vec<rmcp::model::Tool>,
    /// What it says about itself at `initialize`.
    pub info: rmcp::model::ServerConfig,
}

/// Build all six servers in-process and read their surfaces.
///
/// # Panics
///
/// If a server cannot be built, which would mean the family cannot start at all
/// — nothing further in a conformance suite would be meaningful.
pub async fn surfaces() -> Vec<Surface> {
    use rmcp::ServerHandler as _;

    let ckan = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        std::sync::Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    let ins = tn_ins_client::InsMcpServer::new().expect("INS server");
    let env = tn_html_crawl::EnvironnementMcpServer::new().expect("environment server");
    let interieur = tn_html_crawl::InterieurMcpServer::new().expect("interior server");
    let publications = tn_publications::PublicationsMcpServer::new().expect("publications server");
    let geo = tn_geo_server::GeoMcpServer::new();

    vec![
        Surface {
            server: "tn-opendata-mcp",
            tools: ckan.tool_router_surface(),
            info: ckan.get_info(),
        },
        Surface {
            server: "tn-ins-mcp",
            tools: ins.tool_router_surface(),
            info: ins.get_info(),
        },
        Surface {
            server: "tn-environnement-mcp",
            tools: env.tool_router_surface(),
            info: env.get_info(),
        },
        Surface {
            server: "tn-interieur-mcp",
            tools: interieur.tool_router_surface(),
            info: interieur.get_info(),
        },
        Surface {
            server: "tn-publications-mcp",
            tools: publications.tool_router_surface(),
            info: publications.get_info(),
        },
        Surface {
            server: "tn-geo-mcp",
            tools: geo.tool_router_surface(),
            info: geo.get_info(),
        },
    ]
}

/// Lowercase, every run of whitespace becomes one space, and emphasis markers go.
///
/// # A line wrap hid a wrong count for as long as the guard existed
///
/// `documented_counts.rs` used to lowercase a document and search for a literal with exactly
/// one space in it. Markdown wraps prose: the README ended a line on a numeral and began the
/// next with the noun, the literal appeared nowhere, and the guard written specifically to
/// stop a wrong tool count in the README passed it every run. The number was wrong by eleven.
///
/// Emphasis markers go for the same reason. This README bolds numerals -- `**215 of 5,241**`
/// -- so a bolded numeral before the noun was the same defect one keystroke away, and the
/// first version of this function could not see it.
///
/// # Why it is here and not in the file that learned the lesson
///
/// Because a second guard in a second binary needed it a commit later, and the choice was one
/// implementation or two. This crate exists for that choice: see the module note on `root()`.
#[must_use]
pub fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            in_space = true;
            continue;
        }
        if c == '*' {
            continue;
        }
        if in_space && !out.is_empty() {
            out.push(' ');
        }
        in_space = false;
        out.extend(c.to_lowercase());
    }
    out
}

/// A [`Command`](std::process::Command) that runs `bash`, found the same way on
/// every platform this suite runs on.
///
/// Five suites run a shell script — the archive README generator, the derived-doc
/// generator, the release-tag check and the SBOM merge — and each called
/// `Command::new` with the bare name. On Linux and macOS that is the bash on
/// `PATH`. On Windows it is not: `std::process::Command` searches the system
/// directory *before* `PATH`, so a bare `bash` can resolve to
/// `C:\Windows\System32\bash.exe`, the WSL launcher, rather than the Git Bash the
/// runner provides. On 2026-11-27 (CI run 46073930763, job 140757115846) every
/// `archive_readme` test that ran a script failed on Windows with an empty
/// stderr: the script never started.
///
/// Resolution order: `TN_BASH` if set (an explicit override for an unusual
/// machine); on Windows, Git for Windows' bash under `%ProgramFiles%`, then the
/// first `bash.exe` on `PATH` that is not in the system directory or the Store's
/// app-alias folder; otherwise `bash`.
///
/// Pass every path argument through [`posix_path`]: `root()` is canonicalised,
/// and on Windows that produces a `\\?\C:\…` path, which Git Bash cannot open.
#[must_use]
pub fn bash() -> std::process::Command {
    std::process::Command::new(bash_program())
}

fn bash_program() -> PathBuf {
    if let Some(explicit) = std::env::var_os("TN_BASH") {
        return PathBuf::from(explicit);
    }
    if cfg!(windows) {
        for base in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(dir) = std::env::var_os(base) {
                let candidate = PathBuf::from(dir).join("Git").join("bin").join("bash.exe");
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                let lowered = dir.to_string_lossy().to_lowercase();
                if lowered.contains("system32") || lowered.contains("windowsapps") {
                    continue;
                }
                let candidate = dir.join("bash.exe");
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }
    PathBuf::from("bash")
}

/// A path as a POSIX shell on this machine reads it.
///
/// Unchanged on Linux and macOS. On Windows the verbatim prefix `canonicalize`
/// adds (`\\?\C:\…`) is dropped and separators become `/`, which Git Bash accepts
/// as `C:/…`.
#[must_use]
pub fn posix_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

/// A `PATH` that puts the BSD userland macOS ships in front of this machine's: the BWK
/// "one true awk" (installed on Linux as `original-awk`, packaged by Debian and Ubuntu) and a
/// `wc` that pads its counts the way BSD `wc` does. `None` where BWK awk is not installed.
///
/// Both differences have failed this repository on macOS and nowhere else:
///
/// - BWK awk refuses a `-v` value containing a newline and strips the backslash from `\.`.
///   The first failed every macOS run of `derived_docs`; the second made
///   `check-release-tag.sh` read the dots in a version as wildcards (AUD-02).
/// - BSD `wc -l` prints `      20`, not `20`. A padded count split `name:count` into two
///   words in `regenerate-inventories.sh`, so one candidate read as two and the generator
///   refused to render (CI run 47817485695).
///
/// Running a script under this `PATH` on Linux catches both before a macOS runner does. On
/// macOS the ordinary run already uses the real tools.
#[must_use]
pub fn bsd_tools_path() -> Option<std::ffi::OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::var_os("PATH")?;
        let find = |name: &str| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(name))
                .find(|candidate| candidate.is_file())
        };
        let bwk = find("original-awk")?;
        let wc = find("wc")?;
        let dir = std::env::temp_dir().join(format!("tn-bsd-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        let awk = dir.join("awk");
        if !awk.exists() {
            // Several tests may race to create these; losing the race is fine.
            let _ = std::os::unix::fs::symlink(&bwk, &awk);
        }
        let shim = dir.join("wc");
        if !shim.exists() {
            let staged = dir.join(format!("wc.{:?}", std::thread::current().id()));
            let script = format!(
                "#!/bin/sh\n# Pads each count to eight columns, as BSD wc does.\n\
                 '{}' \"$@\" | awk '{{ printf \"%8s\", $1; for (i = 2; i <= NF; i++) \
                 printf \" %s\", $i; print \"\" }}'\n",
                wc.display()
            );
            std::fs::write(&staged, script).ok()?;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).ok()?;
            let _ = std::fs::rename(&staged, &shim);
        }
        (awk.exists() && shim.exists()).then_some(())?;
        std::env::join_paths(std::iter::once(dir).chain(std::env::split_paths(&path))).ok()
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// `path` relative to `root`, with `/` separators on every platform.
///
/// The ledgers in these suites name files the way the repository does, as
/// `crates/tn-cache/src/lib.rs`. `Path::display` and `to_string_lossy` use the
/// platform separator, so on Windows the same file came out as
/// `crates\tn-cache\src\lib.rs`, matched no ledger entry, and four ledger
/// checks failed there and nowhere else (CI run 47817485695). Compare through
/// this instead.
#[must_use]
pub fn relative(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
