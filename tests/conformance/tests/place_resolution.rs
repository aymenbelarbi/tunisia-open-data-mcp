//! A place code selects the same governorate across source families (issue #228).
//!
//! The same code, `TN-61` or `34`, is applied to three families recorded in the repository:
//! the collective-taxi resource titles (the transport portal's CKAN), the interior
//! ministry's division pages (HTML) and the institute's region dimension (SDMX-like XML). In
//! each it must pick Sfax and nothing else. Fixtures only; no portal is contacted.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_html_crawl::{
    CAPITALS, DELEGATIONS_COUNTED, DELEGATIONS_LISTED, IMADAS_COUNTED, InterieurClient, Sources,
    assemble, names_governorate, parse_detail,
};
use tn_mcp_common::{MatchKind, PlaceMatch, match_place};

const TAXI_TITLES: [&str; 3] = ["Sfax", "Beja", "Ariana"];

#[test]
fn a_code_filter_returns_consistent_rows_across_three_source_families() {
    for code in ["34", "TN-61"] {
        // Family 1: the taxi resource titles.
        let taxi: Vec<_> = TAXI_TITLES
            .iter()
            .filter(|t| match_place(t, code) == PlaceMatch::Match(MatchKind::Code))
            .collect();
        assert_eq!(taxi, [&"Sfax"], "{code}");

        // Family 2: the interior ministry's four recorded pages.
        let dir = tn_conformance::root().join("crates/tn-html-crawl/fixtures");
        let base = InterieurClient::base().expect("base");
        let page = |file: &str, slug: &'static str| {
            let html = std::fs::read_to_string(dir.join(file)).expect("recorded page");
            parse_detail(&html, slug, &base).expect("parses")
        };
        let listed = page(
            "interieur-delegations-listed-2026-08-17.html",
            DELEGATIONS_LISTED,
        );
        let counted = page(
            "interieur-delegations-counted-2026-08-17.html",
            DELEGATIONS_COUNTED,
        );
        let imadas = page("interieur-imadas-counted-2026-08-17.html", IMADAS_COUNTED);
        let capitals = page("interieur-capitals-2026-08-17.html", CAPITALS);
        let divisions = assemble(Sources {
            listed: Some(&listed),
            counted: Some(&counted),
            imadas: Some(&imadas),
            capitals: Some(&capitals),
        })
        .expect("assembles");
        let interior: Vec<&str> = divisions
            .governorates
            .iter()
            .filter(|g| names_governorate(g, code))
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(interior, ["Sfax"], "{code}");

        // Family 3: the institute's region dimension.
        let xml = std::fs::read_to_string(
            tn_conformance::root().join("fixtures/ins/dimension_regions.xml"),
        )
        .expect("recorded dimension");
        let regions = tn_ins_client::parse_dimension_elements(&xml).expect("parses");
        let ins: Vec<&str> = regions
            .roots
            .iter()
            .flat_map(tn_ins_client::Element::nodes)
            .filter(|e| {
                e.iso.as_deref().is_some_and(|iso| !iso.is_empty())
                    && matches!(
                        tn_mcp_common::resolve_place(code),
                        tn_mcp_common::Resolution::Match { governorate, .. }
                            if governorate.ins_code == e.key
                    )
            })
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(ins, ["Gouvernorat de Sfax"], "{code}");
    }
}

#[test]
fn interior_names_never_merge_a_country_or_a_delegation_with_a_governorate() {
    let dir = tn_conformance::root().join("crates/tn-html-crawl/fixtures");
    let base = InterieurClient::base().expect("base");
    let html =
        std::fs::read_to_string(dir.join("interieur-delegations-counted-2026-08-17.html")).unwrap();
    let counted = parse_detail(&html, DELEGATIONS_COUNTED, &base).expect("parses");
    let divisions = assemble(Sources {
        listed: None,
        counted: Some(&counted),
        imadas: None,
        capitals: None,
    })
    .expect("assembles");
    for query in ["Tunisie", "Arous", "Sfax Sud", "Tuni"] {
        assert!(
            divisions
                .governorates
                .iter()
                .all(|g| !names_governorate(g, query)),
            "{query}"
        );
    }
}
