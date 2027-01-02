//! Do cache keys name data, and only data? (ADR-0008 decision 5, #368)
//!
//! A cache key names the data a value holds (a resource id, a portal, a cube and a
//! dimension), never the caller who asked for it. That is right because everything cached
//! is public portal data and the server serves one operator: a key with a caller in it
//! would split one value into one copy per caller, and a future caller-specific value would
//! need its own decision and a cross-caller test before it was cached.
//!
//! This is the same shape as `cache_freshness.rs`: **a ledger of every place a key is
//! built**, a scan that fails when the tree has a key the ledger does not, and a rule about
//! what a key may be made of. The review of each call site is the ledger's `names` column
//! and the table in `docs/05-architecture/state-and-cache-policy.md`, section "Cache keys
//! name data".
//!
//! The rule is a word list, which is a guard and not a proof: it catches a key built from a
//! field named for a token, a session, a user or a client address, which is the way a
//! caller would get in. A caller value passed under a neutral name would pass it, and
//! review is what catches that; the ledger makes that review happen, because a new key
//! cannot be added without a row saying what it names.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;

/// One way a key is built.
struct KeySite {
    /// The file that builds it.
    file: &'static str,
    /// A fragment of the source that is unique to this key.
    source: &'static str,
    /// The key as the document writes it.
    doc: &'static str,
    /// What it names. Never a caller.
    names: &'static str,
}

const KEY_SITES: &[KeySite] = &[
    KeySite {
        file: "crates/tn-geo-server/src/features/store.rs",
        source: "\"geo-{}\"",
        doc: "geo-{layer}",
        names: "one layer of places, whole: never the point or the words asked about",
    },
    KeySite {
        file: "crates/tn-geo-server/src/grids/store.rs",
        source: "\"geo-grid-{}-{folder}-{file}-{}\"",
        doc: "geo-grid-{layer}-{folder}-{file}-{first byte}",
        names: "some bytes of a grid file: the tile and the block of cells, and never the point",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/interieur_server.rs",
        source: "\"interieur-index\"",
        doc: "interieur-index",
        names: "the Interior ministry's French dataset index",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/interieur_server.rs",
        source: "\"interieur-index-ar\"",
        doc: "interieur-index-ar",
        names: "the same index in Arabic",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/interieur_server.rs",
        source: "\"interieur-{}-{slug}\"",
        doc: "interieur-{locale}-{slug}",
        names: "one dataset page: locale and the portal's own slug",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/environnement_server.rs",
        source: "\"env-{}\"",
        doc: "env-{agency}",
        names: "one agency's workbook, first sheet",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/environnement_server.rs",
        source: "\"env-{}-sheet-{}\"",
        doc: "env-{agency}-sheet-{sheet}",
        names: "one sheet of an agency's workbook",
    },
    KeySite {
        file: "crates/tn-html-crawl/src/environnement_server.rs",
        source: "\"env-workbooks\"",
        doc: "env-workbooks",
        names: "the list of published workbooks",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-file-{name}\"",
        doc: "publication-file-{publication}",
        names: "where one publication's file is",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-list-{list}-{number}{edition}\"",
        doc: "publication-list-{list}-{number}-{edition}",
        names: "one page of a publisher's list of documents: a hash of the list's address, its \
                number, and after the first page a hash of the files the first page held",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-page-{}\"",
        doc: "publication-page-{address}",
        names: "the address of the file that the page of an older month links: a hash of the \
                page's address",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-text-{}-{}\"",
        doc: "publication-text-{publication}-{address}",
        names: "the text of one document: the publication, and a hash of the file's address",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-bank-{name}-{from}-{to}\"",
        doc: "publication-bank-{table}-{from}-{to}",
        names: "one table of the central bank for a period: the publication and two days",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-notices-{}-{}\"",
        doc: "publication-notices-{publication}-{question}",
        names: "one window of a list of notices: the publication, and a hash of the words, days and window",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-award-{id}\"",
        doc: "publication-award-{award}",
        names: "the page of one award",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-trade-names\"",
        doc: "publication-trade-names",
        names: "the institute's names of products and countries",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-trade-{asked}\"",
        doc: "publication-trade-{year}",
        names: "one year of the institute's trade file",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-partner-trade-{}-{}\"",
        doc: "publication-partner-trade-{publication}-{question}",
        names: "one answer of Eurostat or UN Comtrade: the publication, and a hash of the address asked",
    },
    KeySite {
        file: "crates/tn-publications/src/server.rs",
        source: "\"publication-{name}-{}\"",
        doc: "publication-{publication}-{address}",
        names: "one parsed file: the publication, and a hash of the file's address",
    },
    KeySite {
        file: "crates/tn-ins-client/src/server.rs",
        source: "\"ins-catalogue\"",
        doc: "ins-catalogue",
        names: "the INS catalogue",
    },
    KeySite {
        file: "crates/tn-ins-client/src/server.rs",
        source: "\"ins-dim-{cube_id}-{dimension_id}\"",
        doc: "ins-dim-{cube}-{dimension}",
        names: "one dimension of one cube",
    },
    KeySite {
        file: "crates/tn-ckan-server/src/rows.rs",
        source: "\"tabular-{}-{resource_id}\"",
        doc: "tabular-{portal}-{resource}",
        names: "one parsed file of one portal",
    },
    KeySite {
        file: "crates/tn-ckan-server/src/rows.rs",
        source: "\"tabular-{}-{resource_id}-sheet-{}\"",
        doc: "tabular-{portal}-{resource}-sheet-{sheet}",
        names: "one sheet of one parsed file",
    },
    KeySite {
        file: "crates/tn-ckan-server/src/rows.rs",
        source: "\"pdf-{}-{resource_id}\"",
        doc: "pdf-{portal}-{resource}",
        names: "one downloaded PDF of one portal",
    },
    KeySite {
        file: "crates/tn-ckan-server/src/places.rs",
        source: "\"places-{}-{collection}\"",
        doc: "places-{portal}-{collection}",
        names: "one place collection of one portal",
    },
    KeySite {
        file: "crates/tn-ckan-server/src/fanout.rs",
        source: "\"fanout-{}-{}-{id}\"",
        doc: "fanout-{portal}-{kind}-{resource}",
        names: "one per-resource read of one portal",
    },
];

/// Field and variable names a caller would arrive under. A key expression containing one
/// is a caller in the key.
const CALLER_WORDS: &[&str] = &[
    "token",
    "bearer",
    "session",
    "principal",
    "caller",
    "tenant",
    "user",
    "auth",
    "header",
    "peer",
    "remote",
    "cookie",
    "credential",
    "api_key",
    "client_ip",
    "ip_addr",
];

/// The crates that define or wrap `cache_key`; the rule is about the callers.
const DEFINERS: &[&str] = &[
    "crates/tn-cache/",
    "crates/tn-mcp-common/",
    "crates/tn-mcp-security/",
];

/// Every statement that builds a key in production code: from `cache_key(` to the `;`.
/// Test modules are cut off at the first `#[cfg(test)]`, and comment lines are dropped, so
/// a sentence about a key is not read as one.
fn key_statements() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    let mut stack = vec![root.join("crates")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == "target") {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let relative = tn_conformance::relative(&path, &root);
            if !relative.contains("/src/") || DEFINERS.iter().any(|d| relative.starts_with(d)) {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            let production: String = source
                .lines()
                .take_while(|l| l.trim() != "#[cfg(test)]")
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            let mut rest = production.as_str();
            while let Some(at) = rest.find("cache_key(") {
                let from = &rest[at..];
                let end = from.find(';').unwrap_or(from.len());
                out.push((relative.clone(), from[..end].to_owned()));
                rest = &from[end..];
            }
        }
    }
    out
}

/// The ledger cannot fall behind the tree, nor the tree behind the ledger.
#[test]
fn every_cache_key_in_the_tree_is_in_the_ledger() {
    let statements = key_statements();
    assert!(
        statements.len() >= 8,
        "only {} key statements found; the scan is broken, not the tree",
        statements.len()
    );

    for (file, statement) in &statements {
        assert!(
            KEY_SITES
                .iter()
                .any(|site| site.file == file && statement.contains(site.source)),
            "{file} builds a cache key that KEY_SITES does not list:\n    {statement}\n\
             Add a row saying what the key names (data identity, never a caller), and the \
             same key to the table in state-and-cache-policy.md, section \"Cache keys name \
             data\"."
        );
    }
    for site in KEY_SITES {
        assert!(
            statements
                .iter()
                .any(|(file, statement)| file == site.file && statement.contains(site.source)),
            "KEY_SITES lists {} in {}, which no longer builds it",
            site.source,
            site.file
        );
    }
}

/// No key is made from a field a caller arrives under.
#[test]
fn no_cache_key_is_built_from_the_caller() {
    for (file, statement) in key_statements() {
        let lowered = statement.to_ascii_lowercase();
        for word in CALLER_WORDS {
            assert!(
                !lowered.contains(word),
                "{file} builds a cache key from something named `{word}`:\n    {statement}\n\
                 Cache keys name data, never a caller (ADR-0008 decision 5). A value that \
                 depends on the caller needs its own decision and a cross-caller test before \
                 it is cached."
            );
        }
    }
    // The ledger's own words are held to the same rule, so a row cannot describe a caller.
    for site in KEY_SITES {
        for word in CALLER_WORDS {
            assert!(
                !site.source.contains(word) && !site.doc.contains(word),
                "{} names a caller word `{word}`",
                site.source
            );
        }
        assert!(!site.names.is_empty(), "{} has no description", site.source);
    }
}

/// The review is written down where an operator reads it.
#[test]
fn the_policy_document_lists_every_key() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("docs/05-architecture/state-and-cache-policy.md"))
        .expect("the cache policy document");
    assert!(
        text.contains("Cache keys name data"),
        "state-and-cache-policy.md has no \"Cache keys name data\" section"
    );
    let missing: BTreeSet<&str> = KEY_SITES
        .iter()
        .filter(|site| !text.contains(&format!("`{}`", site.doc)))
        .map(|site| site.doc)
        .collect();
    assert!(
        missing.is_empty(),
        "state-and-cache-policy.md does not list these keys in code font: {missing:?}"
    );
}
