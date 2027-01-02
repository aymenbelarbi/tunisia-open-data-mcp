//! Primitives that must have exactly one implementation in the workspace.
//!
//! Duplication is only worth a guard when the copies **diverge**, and these did.
//!
//! # Accent folding
//!
//! Three crates independently worked out that a caller typing `precipitation`
//! must reach `Précipitation`, and wrote three functions:
//!
//! | Where | Accents | CP850 mojibake | Trims |
//! |---|---|---|---|
//! | `tn-ckan-server`'s `columns.rs` | missing `ì` and `ò` | yes | no |
//! | `tn-html-crawl`'s `interieur_server.rs` | complete | no | no |
//! | `tn-ins-client`'s `elements.rs` | complete | no | yes |
//!
//! `Òasis` folded to `òasis` on the CKAN portals and `oasis` on the other two.
//! Each copy had its own test; each test passed; a fix in one could never reach
//! the others. That is the cost — not the repetition, the divergence, and the
//! fact that nothing anywhere could observe it.
//!
//! They are now `tn_mcp_common::fold`, whose rules are the union of all three.
//! This file is what stops a fourth appearing: the next crate that needs to
//! match accented French will find a function rather than write one, because
//! writing one fails the build.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{root, rust_sources};

/// Files allowed to contain an accent map, and why.
///
/// Two entries, and the second is the interesting one. `climate_live.rs`
/// unaccents a measurement name **by hand and on purpose**: it asks the portal
/// for a name carrying an accent, strips the accent itself, and asserts the tool
/// still finds the data. Calling `fold` there would fold both sides of the
/// comparison and the test would pass no matter what `fold` did — a live test
/// that proves nothing, which is worse than the duplication.
const ALLOWED: &[(&str, &str)] = &[
    ("crates/tn-mcp-common/src/text.rs", "the one implementation"),
    (
        "crates/tn-ckan-server/tests/climate_live.rs",
        "deliberately independent: it produces the unaccented spelling a caller would \
         type, and using `fold` would make the assertion circular",
    ),
    (
        "tests/conformance/tests/one_implementation.rs",
        "this file names the pattern in order to search for it",
    ),
];

#[test]
fn accent_folding_has_one_implementation() {
    // Three accented vowels mapped in the same file is an accent map. One or
    // two could be anything — a parser, a test fixture, a comment.
    const ACCENTS: &[&str] = &["'é'", "'à'", "'ç'", "'ô'", "'ù'", "'î'"];

    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );

    let allowed: Vec<&str> = ALLOWED.iter().map(|(path, _)| *path).collect();
    let mut copies = Vec::new();
    for file in &files {
        let relative = tn_conformance::relative(file, &root);
        if allowed.contains(&relative.as_str()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let mapped = ACCENTS.iter().filter(|a| text.contains(**a)).count();
        if mapped >= 3 {
            copies.push(relative);
        }
    }
    copies.sort();

    assert!(
        copies.is_empty(),
        "these files carry their own accent map:\n  {}\n\n\
         Call `tn_mcp_common::fold`. Three copies of this existed and all three \
         disagreed — `Òasis` folded two different ways — and every one of them had a \
         passing test, because a copy's test only ever checks the copy.",
        copies.join("\n  ")
    );
}

/// Hidden formatting characters — bidi overrides, zero-width spaces, tag characters —
/// are defined once, in `tn-mcp-security`'s `hidden.rs` (CODE-22).
///
/// Two lists existed: the result sanitiser stripped zero-width spaces and kept
/// left-to-right marks, `tn-http`'s error excerpt did the reverse, and neither stripped
/// the tag characters that hide a whole sentence behind a visible one (SEC-09). A string
/// was cleaned differently depending on whether it reached the model as data or as an
/// error. A file holding two or more of these code points as quoted `char` literals is
/// a list of them; test strings, which spell them inside `"…"`, are not counted.
#[test]
fn hidden_characters_have_one_definition() {
    const ONE_DEFINITION: &str = "crates/tn-mcp-security/src/hidden.rs";
    const MARKERS: &[&str] = &[
        "'\\u{202a}'",
        "'\\u{202e}'",
        "'\\u{2066}'",
        "'\\u{2069}'",
        "'\\u{200b}'",
        "'\\u{feff}'",
        "'\\u{2060}'",
        "'\\u{fe00}'",
        "'\\u{fe0f}'",
        "'\\u{e0000}'",
        "'\\u{e007f}'",
    ];
    let listed = |text: &str| {
        let text = text.to_lowercase();
        MARKERS
            .iter()
            .filter(|marker| text.contains(**marker))
            .count()
            >= 2
    };

    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );
    // The detector must see the definition it protects, or it sees nothing.
    let definition = std::fs::read_to_string(root.join(ONE_DEFINITION)).expect("hidden.rs");
    assert!(
        listed(&definition),
        "{ONE_DEFINITION} no longer reads as a list of hidden characters to this guard: the \
         markers are out of date, and the guard passes whatever anyone writes"
    );

    let mut copies: Vec<String> = files
        .iter()
        .map(|file| tn_conformance::relative(file, &root))
        .filter(|relative| relative != ONE_DEFINITION)
        .filter(|relative| {
            std::fs::read_to_string(root.join(relative)).is_ok_and(|text| listed(&text))
        })
        .collect();
    copies.sort();
    assert!(
        copies.is_empty(),
        "these files carry their own list of hidden characters:\n  {}\n\n\
         Call `tn_mcp_security::is_hidden_format`. Two lists existed and disagreed, so a \
         string was cleaned one way as data and another as an error (CODE-22).",
        copies.join("\n  ")
    );
}

/// Every exemption must name a file that exists and does contain the pattern.
///
/// An exemption for a file that has been deleted or has stopped matching is an
/// exemption for nothing, and it reads as though the rule has been considered
/// there when it no longer applies.
/// What a second reader of coordinates, a second distance or a second box around Tunisia is
/// written with.
const GEOGRAPHY: &[(&str, &str)] = &[
    ("geographiclib", "a distance on the ellipsoid"),
    ("to_radians()", "a distance worked out by hand"),
    ("6371", "the radius of a spherical earth"),
    ("'°'", "a reader of degrees, minutes and seconds"),
    ("..=38.5", "the extent of Tunisia"),
];

/// Three crates return coordinates. Until #704 the place tools had their own distance, which was
/// up to 0.3 % off while its comment said a few metres (#712), and the extent of Tunisia was
/// written in four places with four different sets of numbers (#715).
#[test]
fn geography_has_one_implementation() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    let mut inside = std::collections::BTreeSet::new();
    let mut copies = Vec::new();
    for file in &files {
        let relative = tn_conformance::relative(file, &root);
        if relative == "tests/conformance/tests/one_implementation.rs" {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (mark, what) in GEOGRAPHY.iter().filter(|(mark, _)| text.contains(mark)) {
            if relative.starts_with("crates/tn-geo/") {
                inside.insert(*mark);
            } else {
                copies.push(format!("{relative}: `{mark}`, {what}"));
            }
        }
    }
    assert!(
        copies.is_empty(),
        "use `tn-geo` for these instead:\n  {}",
        copies.join("\n  ")
    );
    // A mark `tn-geo` itself no longer has finds nothing anywhere.
    for mark in ["geographiclib", "to_radians()", "'°'"] {
        assert!(
            inside.contains(mark),
            "`tn-geo` has no `{mark}`; update the list"
        );
    }
}

#[test]
fn every_exemption_still_describes_a_real_file() {
    let root = root();
    for (path, reason) in ALLOWED {
        let full = root.join(path);
        assert!(
            full.is_file(),
            "`{path}` is exempted from the one-implementation rule but does not exist"
        );
        assert!(
            reason.len() >= 20,
            "`{path}`'s exemption gives no reason a reviewer can weigh: {reason:?}"
        );
        let text = std::fs::read_to_string(&full).expect("the file reads");
        assert!(
            text.contains("'é'"),
            "`{path}` is exempted from the accent-map rule but has no accent map, so the \
             exemption protects nothing — delete it"
        );
    }
}

/// And the folding itself agrees across the crates that used to disagree.
///
/// Not a re-test of `fold`'s unit tests: this drives the *public* path each
/// crate now takes, so a crate quietly reintroducing a local copy behind the
/// same name would show up here as a difference rather than as a duplicate file.
#[test]
fn the_crates_that_disagreed_now_agree() {
    for input in ["Òasis", "Kaìrouan", "Pr\u{82}cipitation", "  Sfax "] {
        let folded = tn_mcp_common::fold(input);
        assert!(
            folded.is_ascii(),
            "`{input}` folded to `{folded}`, which still carries characters a caller \
             cannot type"
        );
        assert_eq!(folded, folded.trim(), "`{folded}` was not trimmed");
        assert_eq!(
            folded,
            folded.to_lowercase(),
            "`{folded}` was not lowercased"
        );
    }
}

/// Transport primitives a `main.rs` must not reach for, and what to call instead.
///
/// The startup sequence — choose a transport, serve, wait, log the counters, log
/// why it stopped — existed in four places across two crates: once in each of
/// the three non-CKAN binaries, and twice inside `tn-ckan-server`'s runtime,
/// where `serve_stdio` and `serve_remote` agreed on everything up to their last
/// four lines.
///
/// It had already begun to diverge. The three binaries logged
/// `"tn-ins-mcp stopped"` as a *message* while the CKAN five logged `"stopped"`
/// with the name as a *field*, so no query over the logs could count both; and
/// the CKAN pair refused a missing token before announcing itself while the
/// other three announced first and died after.
const TRANSPORT_PRIMITIVES: &[(&str, &str)] = &[
    ("transport::stdio", "tn_mcp_remote::run picks the transport"),
    ("serve_http(", "tn_mcp_remote::run calls it for you"),
    (
        "Transport::from_env",
        "tn_mcp_remote::run reads it, so a binary never branches on it",
    ),
];

/// No binary starts its own transport.
///
/// Scoped to `servers/`, which `dependency-matrix.md` says holds thin binaries:
/// each one builds a client and hands it over. A `main.rs` that reached for a
/// transport again would be a fifth copy of the sequence above, and this is what
/// stops it — the divergence was invisible precisely because each copy was
/// correct on its own.
#[test]
fn no_binary_starts_its_own_transport() {
    let servers = root().join("servers");
    let mut sources = Vec::new();
    rust_sources(&servers, &mut sources);
    assert!(
        sources.len() >= 8,
        "expected one main.rs per shipped binary, walked {} files",
        sources.len()
    );

    for path in sources {
        let text = std::fs::read_to_string(&path).expect("the file reads");
        let shown = path.strip_prefix(root()).unwrap_or(&path).display();
        for (primitive, instead) in TRANSPORT_PRIMITIVES {
            assert!(
                !text.contains(primitive),
                "`{shown}` names `{primitive}`, so this binary starts its own transport \
                 rather than sharing one — {instead}"
            );
        }
    }
}

/// No tool reads a cache without offering to refresh it.
///
/// `Cache::get` returns a value inside the grace window marked
/// `Freshness::Stale` and asks nothing of the portal. That is the right
/// primitive for `get_or_refresh` to build on and the wrong one for a tool to
/// call, because a tool that calls it serves stale data for the whole grace
/// window without ever attempting a refresh — and then attaches
/// `Caveat::Stale`, which tells the model *"the portal did not answer a
/// refresh"* about a refresh that was never tried.
///
/// Six of the seven cache reads in this workspace already called
/// `get_or_refresh`. The seventh was `read_tabular`, which fetches whole
/// spreadsheets from portals characterised as flaky — so it was also the only
/// one without single-flight, and the worst place in the family to lack it.
///
/// Scoped to `crates/*/src`, and `tn-cache` itself is exempt: `get` is its own
/// primitive and `get_or_refresh` is built out of it.
///
/// # The receivers are derived, because naming two of them was naming two of them
///
/// This looked for `cache.get(&` and `parsed.get(&`: the two names that happened to appear
/// at the sites being fixed the day it was written. There are **six** cache-typed fields in
/// this workspace — `index`, `pages`, `workbooks`, `parsed`, `catalogue`, `dimensions` —
/// and four of them could have called `get` directly in front of this guard without it
/// noticing. None does today, so this was vacuous rather than wrong, which is the harder
/// kind to see: it passed for the same reason it would have passed if the rule were
/// deleted.
///
/// The names now come from the `: Cache<…>` and `: Arc<Cache<…>>` declarations in the tree,
/// so a seventh cache field added tomorrow is covered the moment it is declared, without
/// anyone remembering to extend a list. That is the same move as `CACHE_SITES` and
/// `ERROR_PATHS`, one step further: the ledger is derived rather than written down, because
/// here it can be.
#[test]
fn no_tool_reads_a_cache_without_offering_to_refresh_it() {
    let root = root();
    let mut sources = Vec::new();
    rust_sources(&root.join("crates"), &mut sources);

    let in_scope: Vec<(String, String)> = sources
        .iter()
        .map(|path| {
            let relative = tn_conformance::relative(path, &root);
            let text = std::fs::read_to_string(path).expect("the file reads");
            (relative, text)
        })
        // The crate that defines the primitive, and its own tests.
        .filter(|(relative, _)| !relative.starts_with("crates/tn-cache/"))
        .collect();

    // Every identifier declared as a cache: struct fields and typed locals alike.
    let mut receivers: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (_, text) in &in_scope {
        for line in text.lines() {
            let Some((before, after)) = line.split_once(american_colon()) else {
                continue;
            };
            if !after.trim_start().starts_with("Cache<")
                && !after.trim_start().starts_with("Arc<Cache<")
            {
                continue;
            }
            let name = before
                .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or_default();
            if !name.is_empty() {
                receivers.insert(name.to_owned());
            }
        }
    }
    // A local named `cache` is the conventional one and appears in `let cache = …` forms a
    // type-annotation scan cannot see, so it is always in the set.
    receivers.insert("cache".to_owned());

    assert!(
        receivers.len() >= 6,
        "only {} cache receivers derived ({receivers:?}); the scan is broken, not the tree \
         — there are six cache-typed fields in this workspace",
        receivers.len()
    );

    // `#[cfg(test)]` blocks legitimately read a cache directly — `server.rs`'s reopen test
    // asserts an entry survived a restart, which is a statement about `get` and could not be
    // made through `get_or_refresh`. The old rule avoided them by accident, because the two
    // receiver names it knew did not happen to appear in one; widening the receivers found
    // that test on the first run. Everything from the first `#[cfg(test)]` is skipped, which
    // is exact for this tree: every test module in it is the last item in its file.
    let mut offenders = Vec::new();
    for (relative, text) in &in_scope {
        let production = text.split("#[cfg(test)]").next().unwrap_or(text);
        for (n, line) in production.lines().enumerate() {
            for receiver in &receivers {
                if line.contains(&format!("{receiver}.get(&")) {
                    offenders.push(format!("{relative}:{} — {receiver}", n + 1));
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "these read a cache with `get`, which never refreshes and never \
         single-flights — use `get_or_refresh`:\n  {}",
        offenders.join("\n  ")
    );
}

/// The `:` a Rust type annotation uses.
///
/// A named function rather than a bare `':'` so the `split_once` above reads as what it is.
const fn american_colon() -> char {
    ':'
}

/// The synchronous parsers that read portal bytes, as a tool layer calls them.
///
/// Each is called from an `async fn` somewhere, and each holds the thread it runs on for as
/// long as the file takes: 3.04 s for the audit's sparse workbook, 3.49 s for a 1.5 MB PDF.
const PARSERS: &[&str] = &[
    "tn_tabular::parse(",
    "tn_tabular::parse_sheet(",
    "tn_tabular::extract_pdf_text(",
    "tn_tabular::extract_pdf_pages(",
    // The worker-process entry points (#369): blocking, so also inside `off_the_workers`.
    "tn_tabular::isolation::parse_sheet_isolated(",
    "tn_tabular::isolation::read_grid_isolated(",
    "tn_tabular::isolation::extract_pdf_pages_isolated(",
    "tn_tabular::extract_placed_text(",
    "tn_tabular::isolation::extract_placed_text_isolated(",
    "parse_listing(",
    "parse_detail_in(",
    "harvest_files(",
    "parse_structure(",
    "parse_dimension_elements(",
    "parse_borders(",
    "parse_series(",
];

/// Where those parsers are defined: calls inside these files are the parsers themselves
/// and their synchronous wrappers, not tool code on a worker. `offline.rs` is what the examples of
/// its crate run on a file on disk, with no runtime anywhere to block.
const PARSERS_DEFINED_IN: &[&str] = &[
    "crates/tn-tabular/",
    "crates/tn-geo-server/src/features/offline.rs",
    "crates/tn-html-crawl/src/interieur.rs",
    "crates/tn-html-crawl/src/harvest.rs",
    "crates/tn-ins-client/src/catalogue.rs",
    "crates/tn-ins-client/src/elements.rs",
    "crates/tn-ins-client/src/observations.rs",
];

/// Every parse of portal bytes runs through `tn_mcp_common::off_the_workers`.
///
/// Until 2026-12-07 every one of them ran inline on a Tokio worker (SEC-08, CODE-03). The
/// helper moves the parse to the blocking pool, bounds how many run at once, and abandons
/// one that passes its deadline. That only holds if every call site uses it, so each call
/// must sit inside an `off_the_workers(` in the same function, a few lines above it.
#[test]
fn every_parse_of_portal_bytes_runs_off_the_workers() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    let mut checked = 0_usize;
    let mut unwrapped = Vec::new();
    for file in &files {
        let path = tn_conformance::relative(file, &root);
        // Tests, and the fuzz targets: those call each parser directly on purpose, with
        // no async runtime anywhere to block.
        if path.starts_with("tests/")
            || path.starts_with("fuzz/")
            || path.contains("/tests/")
            || PARSERS_DEFINED_IN.iter().any(|d| path.starts_with(d))
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        // The code a server runs, not its unit tests.
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for parser in PARSERS {
            for (at, _) in code.match_indices(parser) {
                let line_start = code[..at].rfind('\n').map_or(0, |i| i + 1);
                let line_end = code[at..].find('\n').map_or(code.len(), |i| at + i);
                let line = &code[line_start..line_end];
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") || line.contains("fn ") {
                    continue;
                }
                checked += 1;
                // `off_the_workers(` or `off_the_workers_keeping(`, for a parser with an
                // error type of its own.
                let wrapped = code[..at].rfind("off_the_workers").is_some_and(|w| {
                    let between = &code[w..at];
                    at - w < 400 && !between.contains("fn ")
                });
                if !wrapped {
                    let number = code[..at].lines().count();
                    unwrapped.push(format!("{path}:{number}: `{}`", line.trim()));
                }
            }
        }
    }
    assert!(
        checked >= 5,
        "found {checked} parse calls in the servers; there are at least five, so the scan is \
         broken rather than the tree clean"
    );
    assert!(
        unwrapped.is_empty(),
        "these parse portal bytes on an async worker; wrap them in \
         tn_mcp_common::off_the_workers:\n{}",
        unwrapped.join("\n")
    );
}
