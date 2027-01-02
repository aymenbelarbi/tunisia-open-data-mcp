//! Can every answer name where it came from?
//!
//! # The defect this exists to prevent
//!
//! `ResultEnvelope` has carried a `source` since the first week, and every tool
//! fills it in — with a portal id. The **URL** is a builder step,
//! `Provenance::from_url`, and builder steps are optional, and optional steps
//! get skipped.
//!
//! Measured on 2026-08-04: **eight of twenty-three tools** returned `source`
//! with no `url` at all. `get_dataset_metadata`, `get_resource_schema`,
//! `list_themes`, `list_organizations` and all three row-reading tools named
//! the portal and not the document. A figure whose source cannot be named
//! cannot be checked, which is most of what provenance is for.
//!
//! Underneath it were **five** separate `fn envelope<T>` helpers, one per
//! server module, each re-deriving the same three lines. Three remembered the
//! URL and two did not. Nothing compared them, because each crate's tests only
//! ever looked at its own.
//!
//! # The fix, and why this file is the half that lasts
//!
//! `ResultEnvelope::for_portal(data, portal, url, at)` takes the URL as a
//! positional argument, so it cannot be left out — the same move as
//! `rows::finish` taking the fetched URL rather than reading it off the portal
//! profile. The five helpers now call it.
//!
//! A constructor only helps while it is the one being used. This checks that:
//! no crate outside `tn-mcp-common` builds a `Provenance` or reaches for
//! `ResultEnvelope::new` directly, so `for_portal` stays the door rather than
//! becoming a suggestion.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

/// Every module that builds a result, and its source at compile time.
struct Module {
    path: &'static str,
    source: &'static str,
}

/// The modules that assemble tool results, across every server.
///
/// Kept in step with the sanitisation ledger by
/// [`the_two_ledgers_cover_the_same_modules`], so a module added to one and
/// forgotten in the other shows up rather than silently escaping a check.
const MODULES: &[Module] = &[
    Module {
        path: "crates/tn-ckan-server/src/catalog.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/catalog.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/server.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/server.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/rows.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/rows.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/places.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/places.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/climate.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/climate.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/agri.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/agri.rs"),
    },
    Module {
        path: "crates/tn-ckan-server/src/taxi.rs",
        source: include_str!("../../../crates/tn-ckan-server/src/taxi.rs"),
    },
    Module {
        path: "crates/tn-html-crawl/src/environnement_server.rs",
        source: include_str!("../../../crates/tn-html-crawl/src/environnement_server.rs"),
    },
    // Absent until 2026-08-16, so the interior server's provenance went
    // unchecked from the day it shipped — while calling `for_portal` twice.
    // `sanitisation.rs` had it; the cross-check below only ran one way, so the
    // guard against the two ledgers drifting could not see the drift.
    Module {
        path: "crates/tn-html-crawl/src/interieur_server.rs",
        source: include_str!("../../../crates/tn-html-crawl/src/interieur_server.rs"),
    },
    Module {
        path: "crates/tn-publications/src/server.rs",
        source: include_str!("../../../crates/tn-publications/src/server.rs"),
    },
    Module {
        path: "crates/tn-ins-client/src/server.rs",
        source: include_str!("../../../crates/tn-ins-client/src/server.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/areas.rs",
        source: include_str!("../../../crates/tn-geo-server/src/areas.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/containing.rs",
        source: include_str!("../../../crates/tn-geo-server/src/containing.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/layers.rs",
        source: include_str!("../../../crates/tn-geo-server/src/layers.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/grids/mod.rs",
        source: include_str!("../../../crates/tn-geo-server/src/grids/mod.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/features/mod.rs",
        source: include_str!("../../../crates/tn-geo-server/src/features/mod.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/evidence/plan.rs",
        source: include_str!("../../../crates/tn-geo-server/src/evidence/plan.rs"),
    },
    Module {
        path: "crates/tn-geo-server/src/evidence/answer.rs",
        source: include_str!("../../../crates/tn-geo-server/src/evidence/answer.rs"),
    },
    Module {
        path: "crates/tn-ins-client/src/observations.rs",
        source: include_str!("../../../crates/tn-ins-client/src/observations.rs"),
    },
];

/// The sanitisation ledger, so the two lists can be compared.
const SANITISATION_SUITE: &str = include_str!("sanitisation.rs");

// The three rules the tests below enforce, as functions rather than closures
// over `MODULES`.
//
// `the_guard_would_notice_a_module_that_built_provenance_by_hand` used to
// declare two string literals and `.contains` them directly — a negative
// control that re-implemented the rules instead of driving them, and therefore
// one that could not notice a rule being deleted. It drives these now.

/// Builds a `Provenance` itself, so the URL can be forgotten.
fn builds_provenance_by_hand(source: &str) -> bool {
    source.contains("Provenance::new")
}

/// Reaches past the named constructors to the one that takes a ready-made
/// `Provenance`.
fn bypasses_the_named_constructors(source: &str) -> bool {
    source.contains("ResultEnvelope::new")
}

/// Builds envelopes through one of the four named constructors.
///
/// The positive half: without it, a module that stopped returning results at
/// all would satisfy both rules above by doing nothing.
fn uses_a_named_constructor(source: &str) -> bool {
    source.contains("ResultEnvelope::for_portal")
        || source.contains("ResultEnvelope::for_server")
        // `from_cache` is the fourth, added 2026-08-20 for values served out of a cache
        // whose refresh failed. It delegates to `for_portal` and cannot omit the URL —
        // what it adds is subtracting the cached value's age from `retrieved_at` and
        // attaching `Caveat::Stale`, so an answer cannot claim a fetch that did not
        // happen.
        //
        // This test is what noticed it, by failing the moment `interieur_server.rs`
        // switched: the rule is a closed list of constructors, not a pattern, so a
        // *fifth* way still fails here. Which is the behaviour that was wanted.
        || source.contains("ResultEnvelope::from_cache")
        // `PortalId::envelope` is the third named constructor and the only one
        // that may be reached from a server. It delegates to `for_portal` and
        // cannot omit the URL, which is what these tests defend. Named here
        // rather than widening the rule: an envelope built some *fourth* way
        // must still fail, and these tests are the only thing that would
        // notice.
        || source.contains(".envelope(")
        // `PortalId::envelope_aged` is the same constructor for an answer made of cached
        // reads (#160): `envelope` calls it with age zero, and it delegates to
        // `from_cache`, so it cannot omit the URL either.
        || source.contains(".envelope_aged(")
}

#[test]
fn no_server_builds_its_own_provenance() {
    // `Provenance::new` leaves `url` as `None` and `from_url` is the optional
    // step that fills it. Every call site outside `tn-mcp-common` is therefore
    // a place the URL can be forgotten, and eight of them had forgotten it.
    let offenders: Vec<&str> = MODULES
        .iter()
        .filter(|m| builds_provenance_by_hand(m.source))
        .map(|m| m.path)
        .collect();

    assert!(
        offenders.is_empty(),
        "these modules build a `Provenance` by hand, so their tool results can \
         ship without a source URL:\n  {}\n\
         Use `ResultEnvelope::for_portal`, which takes the URL as an argument, \
         or `for_server` for a result with no upstream document.",
        offenders.join("\n  ")
    );
}

#[test]
fn no_server_bypasses_the_two_named_constructors() {
    // `ResultEnvelope::new` takes an already-built `Provenance`, so it is the
    // other way round the requirement. It stays public for `tn-mcp-common`'s
    // own tests; nothing in a server should reach for it.
    let offenders: Vec<&str> = MODULES
        .iter()
        .filter(|m| bypasses_the_named_constructors(m.source))
        .map(|m| m.path)
        .collect();

    assert!(
        offenders.is_empty(),
        "these modules call `ResultEnvelope::new` directly, which accepts a \
         `Provenance` that may carry no URL:\n  {}\n\
         Use `for_portal` or `for_server`.",
        offenders.join("\n  ")
    );
}

#[test]
fn every_module_that_builds_a_result_uses_a_named_constructor() {
    // The positive half. Without it, a module that stopped returning results
    // altogether would pass the two checks above by doing nothing — and so
    // would a module that found a third way to build an envelope.
    let silent: Vec<&str> = MODULES
        .iter()
        .filter(|m| !uses_a_named_constructor(m.source))
        .map(|m| m.path)
        .collect();

    assert_eq!(
        silent,
        // `observations.rs` attributes values; the envelope around them is
        // built by `server.rs`, which is listed separately.
        ["crates/tn-ins-client/src/observations.rs"],
        "the set of result-building modules that use neither named constructor \
         has changed. A module that builds envelopes some third way is a module \
         nothing checks."
    );
}

#[test]
fn for_server_is_used_by_five_tools() {
    // The exemption, pinned. `list_portals` reports which portals answered,
    // from measurements this process took — there is no upstream document to
    // cite. `list_publications` returns the list that program holds in its own
    // code, and asks the ministry nothing (#571). `list_geographic_layers` lists
    // what its own program holds; each layer in it names its publisher (#748).
    // `find_geographic_sources` says what it would read and has read nothing (#773), and
    // `get_geographic_evidence` uses it only when no source answered, so there is none to
    // cite (#774). A sixth use of `for_server` means another tool has decided its answer has
    // no source, which is worth a reviewer looking at.
    let users: Vec<&str> = MODULES
        .iter()
        .filter(|m| m.source.contains("ResultEnvelope::for_server"))
        .map(|m| m.path)
        .collect();

    assert_eq!(
        users,
        [
            "crates/tn-ckan-server/src/server.rs",
            "crates/tn-publications/src/server.rs",
            "crates/tn-geo-server/src/layers.rs",
            "crates/tn-geo-server/src/evidence/plan.rs",
            "crates/tn-geo-server/src/evidence/answer.rs"
        ],
        "`for_server` means \"this answer has no upstream document\". Adding a \
         use of it is a claim about a tool, not a convenience."
    );
}

#[test]
fn the_two_ledgers_cover_the_same_modules() {
    // Two source-level suites now name the modules that build tool results.
    // If they drift apart, one of them is checking a smaller tree than it
    // appears to — which is exactly how the original defect survived: each
    // crate's tests only ever looked at that crate.
    let missing: Vec<&str> = MODULES
        .iter()
        .filter(|m| !SANITISATION_SUITE.contains(m.path))
        .map(|m| m.path)
        .collect();

    assert!(
        missing.is_empty(),
        "these modules are checked for provenance but not for sanitisation: {missing:?}\n\
         Add them to ASSEMBLERS in sanitisation.rs, or say why they are exempt."
    );

    // And the other way, which is the direction that actually failed.
    //
    // Checking only `MODULES ⊆ sanitisation` means a module can be added to
    // `sanitisation.rs` and never reach this file, and nothing notices — the
    // subset relation still holds. That is precisely what happened to
    // `interieur_server.rs`: listed there, absent here, so its results were
    // audited for sanitisation and never for provenance, from the day it
    // shipped. A one-way check between two ledgers is half a check, and the
    // missing half is always the one that catches the new thing.
    // Deduplicated: `ASSEMBLERS` is keyed by tool, so a module serving two
    // tools is named twice and would otherwise be reported twice.
    let unaudited: std::collections::BTreeSet<String> = SANITISATION_SUITE
        .match_indices("path: \"crates/")
        .filter_map(|(at, _)| {
            let rest = SANITISATION_SUITE.get(at + "path: \"".len()..)?;
            let path = rest.split('"').next()?;
            (!MODULES.iter().any(|m| m.path == path)).then(|| path.to_owned())
        })
        .collect();

    assert!(
        unaudited.is_empty(),
        "these modules are checked for sanitisation but not for provenance: {unaudited:?}\n\
         Add them to MODULES here, or say why their results carry no provenance."
    );
}

#[test]
fn the_guard_would_notice_a_module_that_built_provenance_by_hand() {
    // The checks above pass when nothing is wrong, which is also what checks
    // that have stopped working look like. Drive the same three rules — the
    // functions those tests call, not copies of them — over module-shaped
    // sources whose verdict is known.
    let by_hand = r#"ResultEnvelope::new(data, Provenance::new("agridata", now))"#;
    assert!(
        builds_provenance_by_hand(by_hand),
        "a module building its own `Provenance` is the case rule one exists for, and it \
         is not recognised. Every result could ship without a source URL and nothing \
         would say so."
    );
    assert!(
        bypasses_the_named_constructors(by_hand),
        "and rule two must catch the same line by the constructor it reaches for"
    );
    assert!(
        !uses_a_named_constructor(by_hand),
        "the positive rule must not count a hand-built envelope as a named constructor"
    );

    // Each named constructor, and the delegating third one.
    for correct in [
        r#"ResultEnvelope::for_portal(data, "agridata", url, now)"#,
        r#"ResultEnvelope::for_server(data, now)"#,
        r#"portal.envelope(data, url, now)"#,
    ] {
        assert!(
            !builds_provenance_by_hand(correct),
            "`{correct}` is the prescribed form and rule one rejects it — the rule has been \
             widened into something that fails correct code, which is how a guard gets \
             deleted rather than fixed"
        );
        assert!(
            !bypasses_the_named_constructors(correct),
            "`{correct}` is the prescribed form and rule two rejects it"
        );
        assert!(
            uses_a_named_constructor(correct),
            "`{correct}` is a named constructor and the positive rule does not recognise \
             it, so a module using it would be reported as building envelopes some third way"
        );
    }
}
