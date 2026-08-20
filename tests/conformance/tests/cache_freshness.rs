//! Does every cached answer say when it was actually fetched?
//!
//! # The defect this exists to prevent, in its own words
//!
//! `tn_cache::Cache::get_or_refresh` serves the last complete value when a refresh fails.
//! That is deliberate and right — a ministry website being briefly down should not turn a
//! working answer into an error — and it logs a warning saying so.
//!
//! What it returns is `Cached<T>`: a value **and** its freshness. On 2026-08-20, of the
//! seven call sites in this workspace, **five took `.value` and dropped `.freshness` on the
//! floor.** Two consequences follow from one discarded field:
//!
//! - no `Caveat::Stale`, so the model is not told the portal did not answer;
//! - `retrieved_at` stamped with *now*, because that is what the surrounding code had to
//!   hand — so the answer states a fetch time at which nothing was fetched.
//!
//! The second is the worse one. A missing caveat is an omission. A timestamp naming a
//! moment when nothing happened is an assertion, and `retrieved_at` documents itself as
//! *"When it was fetched"* — a caller checking freshness the way the field invites is told
//! the data is current.
//!
//! **The reasoning was already written down, at one of the two sites that got it right.**
//! `rows.rs` carries a paragraph explaining that serving a cached value while claiming the
//! portal was asked *"said something untrue to the model"*. It is correct and thorough, and
//! it is in the file that did not need it.
//!
//! # Why a ledger rather than a lint
//!
//! Discarding a struct field is not a mistake a compiler can see: `cached.value` is a
//! perfectly ordinary field access. What makes it wrong is a fact about the surrounding
//! answer, which is exactly the kind of thing an explicit list can hold and a type cannot.
//!
//! So this is the shape that has worked several times in this repository — the tool-count
//! guard, the prescribed-name ledger, `ASSEMBLERS` and `ERROR_PATHS` in `sanitisation.rs`:
//! **an explicit list, a rule about it that fails by naming what broke, and a scan that
//! fails when the tree grows an entry the list does not have.** The third part is the one
//! that matters, because absent from the list is precisely what all five defects looked
//! like.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

/// One `get_or_refresh` call site.
struct CacheSite {
    /// The file holding the call.
    file: &'static str,
    /// What is cached there.
    caches: &'static str,
    /// The needle proving this file **reads** the freshness off the `Cached`.
    ///
    /// `freshness.stale_age()` at every site. There were two forms while `rows.rs` still
    /// matched on `Freshness::Stale` directly — which was the shape that attached the
    /// caveat and left `retrieved_at` alone, so once that was fixed the second form had
    /// no remaining use. One needle, because there is now one way to do it.
    ///
    /// The receiver is part of the needle on purpose. The first version of this looked
    /// for `stale_age` alone — which also matches the *parameter* of every
    /// `from_cache` call and the local variable holding the result, so deleting the read
    /// and passing `None` left the guard green. It was found by breaking the thing it
    /// forbids and watching it pass, which is the only reason to do that.
    surfaces: &'static str,
    /// Where the caller can read the result, or why it cannot.
    reaches_the_caller: &'static str,
}

const CACHE_SITES: &[CacheSite] = &[
    CacheSite {
        file: "crates/tn-ckan-server/src/rows.rs",
        caches: "parsed tabular files",
        surfaces: "freshness.stale_age()",
        reaches_the_caller: "ResultEnvelope::from_cache via rows::finish. This site \
                             attached Caveat::Stale from the day it was written and still \
                             dated the answer `now`, so the caveat and the timestamp \
                             contradicted each other two fields apart",
    },
    CacheSite {
        file: "crates/tn-html-crawl/src/environnement_server.rs",
        caches: "the workbook discovery, and each parsed inventory table",
        surfaces: "freshness.stale_age()",
        reaches_the_caller: "ResultEnvelope::from_cache on both tools; the two ages are \
                             combined with max(), because an answer is only as fresh as \
                             its oldest part",
    },
    CacheSite {
        file: "crates/tn-html-crawl/src/interieur_server.rs",
        caches: "the 21-page catalogue crawl, and each dataset detail page",
        surfaces: "freshness.stale_age()",
        reaches_the_caller: "ResultEnvelope::from_cache on three tools, and \
                             DocumentMetadata on fetch. `search` cannot: SearchHits is \
                             `{ results }` by contract",
    },
    CacheSite {
        file: "crates/tn-ins-client/src/server.rs",
        caches: "the cube catalogue, and each dimension's elements",
        surfaces: "freshness.stale_age()",
        reaches_the_caller: "ResultEnvelope::from_cache via InsMcpServer::envelope; the \
                             catalogue and dimension ages are combined with max()",
    },
];

/// Every site that caches an answer must say when it was fetched.
#[test]
fn every_cache_site_surfaces_staleness() {
    for site in CACHE_SITES {
        let source = std::fs::read_to_string(repo_path(site.file))
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", site.file));
        assert!(
            source.contains(site.surfaces),
            "{} caches {} and no longer contains `{}`, so a value served after a failed \
             refresh reaches the caller dated `now` with no Caveat::Stale. It should \
             reach it as: {}",
            site.file,
            site.caches,
            site.surfaces,
            site.reaches_the_caller
        );
    }
}

/// The ledger cannot fall behind the tree.
///
/// Without this, an eighth call site added tomorrow is simply absent — and absent is what
/// all five defects looked like.
#[test]
fn every_get_or_refresh_is_in_the_ledger() {
    let mut found: BTreeSet<String> = BTreeSet::new();
    for entry in walk(&repo_path("crates")) {
        let relative = entry
            .strip_prefix(repo_path(""))
            .unwrap_or(&entry)
            .to_string_lossy()
            .into_owned();
        // `tn-cache` defines it; the rule is about the callers.
        if relative.starts_with("crates/tn-cache/") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&entry) else {
            continue;
        };
        // The call, not a doc comment discussing one — `rows.rs` explains at length why
        // it uses `get_or_refresh` rather than a hand-rolled miss, and counting that
        // sentence is the mistake the live-suite scheduling guard made twice.
        if source
            .lines()
            .any(|l| !l.trim_start().starts_with("//") && l.contains(".get_or_refresh("))
        {
            found.insert(relative);
        }
    }

    assert!(
        found.len() >= 4,
        "only {} caching files found; the scan is broken, not the tree: {found:?}",
        found.len()
    );

    let listed: BTreeSet<&str> = CACHE_SITES.iter().map(|s| s.file).collect();
    for file in &found {
        assert!(
            listed.contains(file.as_str()),
            "{file} calls `get_or_refresh` and is not in CACHE_SITES. Add it, and say what \
             it does with the freshness — a value served after a failed refresh must not \
             reach the caller stamped with the time the answer was assembled."
        );
    }
    for site in CACHE_SITES {
        assert!(
            found.contains(site.file),
            "CACHE_SITES names {}, which no longer calls `get_or_refresh`",
            site.file
        );
    }
}

/// Repo-relative path.
fn repo_path(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Every `.rs` file under a directory.
fn walk(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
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
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out
}
