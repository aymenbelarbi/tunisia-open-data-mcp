//! The reuse-conditions register covers every served source and every allowlisted host
//! (issue #168).
//!
//! `crates/tn-mcp-common/data/reuse-conditions.json` records what each publisher states
//! about reuse. These tests keep it complete: they fail when a served source or an
//! allowlisted host has no entry, when an entry has no status or date, when an entry names
//! a source nobody serves, and when an entry is marked cleared or blocked without a reviewer
//! role. They read the committed file and the host lists; no portal is contacted.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;

use tn_ckan_server::PortalId;
use tn_mcp_common::terms::{PUBLISHER_KINDS, ReviewStatus, TermsRegister, register};

/// Every source a server in this repository serves: the CKAN portals (ids from
/// `PortalId`), the sources that are not CKAN, and the geographic sources.
fn served_sources() -> BTreeSet<String> {
    let mut ids: BTreeSet<String> = PortalId::ALL
        .iter()
        .map(|p| p.as_str().to_owned())
        .collect();
    ids.extend(
        [
            "ins",
            "interieur",
            "environnement",
            "finances",
            "energiemines",
            "onagri",
            "bct",
            "marchespublics",
            "eurostat",
            "comtrade",
            "watchwater",
        ]
        .map(str::to_owned),
    );
    // The geographic ones are listed in one table, which names the entry of each.
    ids.extend(
        tn_geo::catalog::sources()
            .iter()
            .filter_map(|source| source.terms_ref.clone()),
    );
    ids
}

/// Every host a program may contact: API hosts, resource hosts, publishers of files and maps.
fn allowlisted_hosts() -> BTreeSet<String> {
    tn_http::api_hosts()
        .iter()
        .chain(tn_http::resource_hosts())
        .chain(tn_http::publisher_hosts())
        .chain(tn_http::geo_hosts())
        .map(|h| (*h).to_owned())
        .collect()
}

/// What is wrong with `register`, one sentence per problem. Empty when it is sound.
fn problems(register: &TermsRegister) -> Vec<String> {
    let mut out = Vec::new();
    let sources: BTreeSet<&str> = register
        .entries
        .iter()
        .filter(|e| e.kind == "source")
        .map(|e| e.id.as_str())
        .collect();
    for served in served_sources() {
        if !sources.contains(served.as_str()) {
            out.push(format!("served source `{served}` has no entry"));
        }
    }
    for id in &sources {
        if !served_sources().contains(*id) {
            out.push(format!("entry `{id}` names a source that is not served"));
        }
    }
    for host in allowlisted_hosts() {
        if register.entry_for_host(&host).is_none() {
            out.push(format!("allowlisted host `{host}` has no entry"));
        }
    }
    let mut ids = BTreeSet::new();
    for e in &register.entries {
        if !ids.insert(e.id.as_str()) {
            out.push(format!("entry id `{}` appears twice", e.id));
        }
        if !matches!(
            e.kind.as_str(),
            "source" | "resource_host" | "other_allowlisted_host"
        ) {
            out.push(format!("entry `{}` has unknown kind `{}`", e.id, e.kind));
        }
        let known = e
            .publisher_kind
            .as_deref()
            .is_some_and(|kind| PUBLISHER_KINDS.contains(&kind));
        if e.kind == "source" && !known {
            out.push(format!(
                "source `{}` has no known publisher_kind: {:?}",
                e.id, e.publisher_kind
            ));
        }
        if e.updated_on.len() != 10 || e.updated_on.matches('-').count() != 2 {
            out.push(format!("entry `{}` has no ISO date in updated_on", e.id));
        }
        if e.stated_terms.trim().is_empty() || e.observed_in.trim().is_empty() {
            out.push(format!(
                "entry `{}` has empty stated_terms or observed_in",
                e.id
            ));
        }
        if e.hosts.is_empty() {
            out.push(format!("entry `{}` covers no host", e.id));
        }
        if e.review_status != ReviewStatus::Unreviewed
            && (e.reviewer_role.is_none() || e.reviewed_on.is_none())
        {
            out.push(format!(
                "entry `{}` is {} without a reviewer role and a date",
                e.id,
                e.review_status.as_str()
            ));
        }
        if let Some(src) = e
            .source
            .as_ref()
            .filter(|s| !served_sources().contains(s.as_str()))
        {
            out.push(format!(
                "entry `{}` points at unserved source `{src}`",
                e.id
            ));
        }
    }
    out
}

#[test]
fn the_register_covers_every_served_source_and_allowlisted_host() {
    let found = problems(register());
    assert!(
        found.is_empty(),
        "the reuse-conditions register is incomplete:\n{}",
        found.join("\n")
    );
}

#[test]
fn removing_an_entry_fails_the_check() {
    let mut r = register().clone();
    r.entries.retain(|e| e.id != "environnement");
    let found = problems(&r);
    assert!(
        found
            .iter()
            .any(|p| p.contains("`environnement` has no entry")),
        "{found:?}"
    );

    let mut r = register().clone();
    r.entries.retain(|e| e.id != "marchespublics");
    let found = problems(&r);
    assert!(
        found
            .iter()
            .any(|p| p.contains("`www.marchespublics.gov.tn` has no entry")),
        "{found:?}"
    );
}

#[test]
fn a_host_added_to_an_allowlist_without_an_entry_fails_the_check() {
    // The check reads the live lists, so adding a host there is what makes it fail. Here the
    // register loses the host instead, which is the same difference seen from the other side.
    let mut r = register().clone();
    for e in &mut r.entries {
        e.hosts.retain(|h| h != "dataportal.ins.tn");
    }
    assert!(
        problems(&r)
            .iter()
            .any(|p| p.contains("`dataportal.ins.tn` has no entry"))
    );
}

#[test]
fn an_entry_for_a_source_nobody_serves_fails_the_check() {
    let mut r = register().clone();
    let mut extra = r.entry("interieur").expect("entry").clone();
    extra.id = "industrie".to_owned();
    r.entries.push(extra);
    assert!(
        problems(&r)
            .iter()
            .any(|p| p.contains("`industrie` names a source that is not served"))
    );
}

#[test]
fn cleared_and_blocked_need_a_reviewer_role_and_a_date() {
    let mut r = register().clone();
    r.entries[0].review_status = ReviewStatus::Cleared;
    assert!(
        problems(&r)
            .iter()
            .any(|p| p.contains("without a reviewer role"))
    );
    r.entries[0].reviewer_role = Some("Legal Counsel".to_owned());
    r.entries[0].reviewed_on = Some("2027-01-01".to_owned());
    assert!(problems(&r).is_empty());
}

#[test]
fn a_source_without_a_known_kind_of_publisher_fails_the_check() {
    for kind in [None, Some("university".to_owned())] {
        let mut register = register().clone();
        let entry = register
            .entries
            .iter_mut()
            .find(|e| e.id == "isdasoil")
            .expect("the entry");
        entry.publisher_kind = kind;
        assert!(
            problems(&register)
                .iter()
                .any(|p| p.contains("`isdasoil` has no known publisher_kind")),
        );
    }
}

#[test]
fn an_entry_without_a_date_fails_the_check() {
    let mut r = register().clone();
    r.entries[0].updated_on = String::new();
    assert!(problems(&r).iter().any(|p| p.contains("updated_on")));
}

#[test]
fn no_entry_is_reviewed_yet() {
    // ADR-0004: only `unreviewed` is used until a qualified review concludes. When one does,
    // this test is the place that changes, together with the register.
    assert!(
        register()
            .entries
            .iter()
            .all(|e| e.review_status == ReviewStatus::Unreviewed)
    );
}

/// A program may ask a map service or a store only after somebody read its robots file, and only
/// when that file leaves it open (ADR-0037). The reconnaissance has one row for each host.
#[test]
fn every_geographic_host_was_examined_before_a_program_may_ask_it() {
    let path = tn_conformance::root().join("docs/07-reference/GEO-RECON-2027-01.md");
    let evidence = std::fs::read_to_string(path).expect("the reconnaissance");
    for host in tn_http::geo_hosts() {
        let row = evidence
            .lines()
            .find(|line| line.starts_with(&format!("| `{host}` |")))
            .unwrap_or_else(|| panic!("no row on the robots file of {host}"));
        let verdict = row.trim_end_matches(" |").rsplit("| ").next();
        assert!(
            verdict.is_some_and(|verdict| {
                ["No robots file", "Leaves the paths", "Open"]
                    .iter()
                    .any(|open| verdict.starts_with(open))
            }),
            "{host}: {row}"
        );
    }
}
