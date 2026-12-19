//! Drift check of the governorate gazetteer against the datasets it is meant to agree with
//! (issue #224).
//!
//! Compares `crates/tn-mcp-common/data/gazetteer-governorates.tsv` with two recorded sources:
//! the institute's region dimension (`fixtures/ins/dimension_regions.xml`, edition
//! 2024-02-26) and the four interior-ministry division pages recorded on 2026-08-17. It builds
//! a report of every difference, dated by the recorded file it came from, prints it (run with
//! `--nocapture` to read it) and fails when there is any. It reads files in the repository
//! only; comparing against the live portals is a separate, opt-in act.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use tn_html_crawl::{
    CAPITALS, DELEGATIONS_COUNTED, DELEGATIONS_LISTED, IMADAS_COUNTED, InterieurClient, Sources,
    assemble, parse_detail,
};
use tn_mcp_common::{governorate, governorates};

/// The governorate a region element's name, `Gouvernorat de Sfax`, says.
fn named_by(element_name: &str) -> Option<&'static tn_mcp_common::Governorate> {
    let rest = element_name.strip_prefix("Gouvernorat ")?;
    ["de l'", "de la ", "du ", "de ", "d'"]
        .iter()
        .find_map(|p| rest.strip_prefix(p))
        .and_then(governorate)
}

/// Differences between the gazetteer and the institute's recorded region dimension.
fn against_ins(xml: &str) -> Vec<String> {
    let regions = tn_ins_client::parse_dimension_elements(xml).expect("it parses");
    let mut seen = BTreeSet::new();
    let mut differences = Vec::new();
    for element in regions.roots.iter().flat_map(tn_ins_client::Element::nodes) {
        let Some(iso) = element.iso.as_deref().filter(|i| !i.is_empty()) else {
            continue;
        };
        seen.insert(element.key.clone());
        match tn_mcp_common::governorate_by_ins_code(&element.key) {
            None => differences.push(format!(
                "INS region {} `{}` ({iso}) has no gazetteer row",
                element.key, element.name
            )),
            Some(g) => {
                if g.iso_code != iso {
                    differences.push(format!(
                        "INS region {} states {iso}, the gazetteer {}",
                        element.key, g.iso_code
                    ));
                }
                if named_by(&element.name) != Some(g) {
                    differences.push(format!(
                        "INS region {} is named `{}`, which the gazetteer does not read as {}",
                        element.key, element.name, g.french
                    ));
                }
            }
        }
    }
    for g in governorates() {
        if !seen.contains(g.ins_code) {
            differences.push(format!(
                "gazetteer {} ({}) is absent from the INS region dimension",
                g.ins_code, g.french
            ));
        }
    }
    differences
}

/// Differences between the gazetteer and the interior ministry's four recorded pages.
fn against_interior() -> Vec<String> {
    let dir = tn_conformance::root().join("crates/tn-html-crawl/fixtures");
    let base = InterieurClient::base().expect("base");
    let page = |file: &str, slug: &'static str| {
        let html = std::fs::read_to_string(dir.join(file)).expect("the recorded page");
        parse_detail(&html, slug, &base).expect("it parses")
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
    .expect("the four recorded pages assemble");

    let mut differences = Vec::new();
    let mut seen = BTreeSet::new();
    for row in &divisions.governorates {
        for spelling in std::iter::once(&row.name).chain(row.also_spelled.iter()) {
            match governorate(spelling) {
                None => differences.push(format!(
                    "interior spelling `{spelling}` of `{}` is in no gazetteer row",
                    row.name
                )),
                Some(g) if Some(g) != governorate(&row.name) => differences.push(format!(
                    "interior spelling `{spelling}` reads as {}, but `{}` as another governorate",
                    g.french, row.name
                )),
                Some(_) => {}
            }
        }
        if let Some(g) = governorate(&row.name) {
            seen.insert(g.ins_code);
        }
    }
    for g in governorates() {
        if !seen.contains(g.ins_code) {
            differences.push(format!(
                "gazetteer {} ({}) is absent from the interior hierarchy",
                g.ins_code, g.french
            ));
        }
    }
    differences
}

#[test]
fn the_gazetteer_agrees_with_the_recorded_ins_and_interior_datasets() {
    let report: Vec<String> = against_ins(&recorded_dimension())
        .into_iter()
        .map(|d| format!("[INS region dimension, edition 2024-02-26] {d}"))
        .chain(
            against_interior()
                .into_iter()
                .map(|d| format!("[interior pages recorded 2026-08-17] {d}")),
        )
        .collect();
    if report.is_empty() {
        println!("gazetteer drift: none against the recorded INS dimension and interior pages");
    } else {
        println!("gazetteer drift:\n{}", report.join("\n"));
    }
    assert!(report.is_empty(), "gazetteer drift:\n{}", report.join("\n"));
}

/// A check that cannot fail checks nothing: a changed ISO code and a dropped governorate in the
/// institute's dimension are both reported.
#[test]
fn a_changed_code_and_a_missing_governorate_are_reported() {
    let changed = recorded_dimension().replace("ISO=\"TN-61\"", "ISO=\"TN-99\"");
    let report = against_ins(&changed);
    assert!(
        report
            .iter()
            .any(|d| d.contains("states TN-99, the gazetteer TN-61")),
        "{report:?}"
    );
    let dropped = recorded_dimension().replace(
        "KEY=\"34\" NAME=\"Gouvernorat de Sfax\" ISO=\"TN-61\"",
        "KEY=\"34\" NAME=\"Gouvernorat de Sfax\" ISO=\"\"",
    );
    let report = against_ins(&dropped);
    assert!(
        report
            .iter()
            .any(|d| d.contains("gazetteer 34 (Sfax) is absent")),
        "{report:?}"
    );
}

fn recorded_dimension() -> String {
    std::fs::read_to_string(tn_conformance::root().join("fixtures/ins/dimension_regions.xml"))
        .expect("the recorded dimension")
}
