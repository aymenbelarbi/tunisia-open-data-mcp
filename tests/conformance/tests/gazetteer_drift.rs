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

use std::collections::{BTreeMap, BTreeSet};

use tn_geo::divisions::{self, Level};
use tn_html_crawl::{
    CAPITALS, DELEGATIONS_COUNTED, DELEGATIONS_LISTED, IMADAS_COUNTED, InterieurClient, Locale,
    Sources, assemble, parse_detail, parse_detail_in,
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

/// The sectors the Interior ministry names on its Arabic page: governorate code, delegation, name.
fn sectors_of_the_ministry() -> Vec<(&'static str, String, String)> {
    let html = std::fs::read_to_string(
        tn_conformance::root()
            .join("crates/tn-html-crawl/fixtures/interieur-arabic-imadas-2026-08-17.html"),
    )
    .expect("the recorded page");
    let base = InterieurClient::base().expect("base");
    let slug = "secteurs-territoriaux-par-gouvernorat-et-delegation";
    let detail = parse_detail_in(&html, slug, &base, Locale::Arabic).expect("it parses");
    let table = detail.tables.first().expect("one table");
    table
        .rows
        .iter()
        .flat_map(|row| {
            let [governorate_name, delegation, _, names] = row.as_slice() else {
                panic!("four columns: {row:?}");
            };
            let code = governorate(governorate_name)
                .unwrap_or_else(|| panic!("`{governorate_name}` is a governorate"))
                .ins_code;
            names
                .split('،')
                .map(|name| name.trim_matches([' ', '.', '\u{a0}']))
                .filter(|name| !name.is_empty())
                .map(move |name| (code, delegation.clone(), name.to_owned()))
        })
        .collect()
}

/// Why two official counts of sectors differ (issue #729): the ministry names three that the
/// census table has not, one in each of three governorates, and the other 21 have equal counts.
/// Spellings differ elsewhere, so the names are compared only where the counts do.
#[test]
fn the_ministry_lists_three_sectors_that_the_census_has_not() {
    let ministry = sectors_of_the_ministry();
    let census: Vec<_> = divisions::inside(None, Level::Sector).collect();
    assert_eq!((ministry.len(), census.len()), (2_085, 2_082));

    let mut more: BTreeMap<&str, i64> = BTreeMap::new();
    for (code, _, _) in &ministry {
        *more.entry(code).or_default() += 1;
    }
    for sector in &census {
        *more.entry(&sector.code[..2]).or_default() -= 1;
    }
    more.retain(|_, difference| *difference != 0);
    assert_eq!(more, BTreeMap::from([("17", 1), ("53", 1), ("62", 1)]));

    for (code, delegation, name) in [
        ("17", "بنزرت الشمالية", "جزيرة جالطة"),
        ("53", "رمادة", "برج الخضراء"),
        ("62", "حزوة", "عين أولاد الغريسي"),
    ] {
        assert!(
            ministry
                .iter()
                .any(|(c, d, n)| *c == code && d == delegation && n == name),
            "the ministry lists {name} in {delegation}"
        );
        let asked = tn_mcp_common::fold(name);
        assert!(
            divisions::inside(Some(code), Level::Sector)
                .all(|s| tn_mcp_common::fold(s.arabic) != asked),
            "the census has no {name}"
        );
        // The rest of the delegation is the same in both, so nothing was renamed in its place.
        let named = ministry
            .iter()
            .filter(|(c, d, _)| *c == code && d == delegation);
        let parent = divisions::inside(Some(code), Level::Delegation)
            .find(|d| tn_mcp_common::fold(d.arabic) == tn_mcp_common::fold(delegation))
            .unwrap_or_else(|| panic!("the census has {delegation}"));
        assert_eq!(
            named.count(),
            divisions::inside(Some(parent.code), Level::Sector).count() + 1,
            "{delegation}"
        );
    }
}

/// The gazetteer page and the evidence document list the decrees of the recorded table, with the
/// delegations of each and the count after it.
#[test]
fn the_pages_list_the_decrees_of_the_table() {
    let mut decrees: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for unit in divisions::inside(None, Level::Delegation) {
        if let Some(created) = &unit.created {
            decrees
                .entry((created.date, created.decree))
                .or_default()
                .push(format!("({})", unit.code));
        }
    }
    assert_eq!(decrees.len(), 7);
    let page = |file: &str| {
        std::fs::read_to_string(tn_conformance::root().join("docs/07-reference").join(file))
            .expect("the page")
    };
    let (gazetteer, evidence) = (page("gazetteer.md"), page("GEO-RECON-2027-01.md"));
    let mut count = 264;
    for ((date, decree), codes) in decrees {
        count += codes.len();
        for (name, text) in [("gazetteer", &gazetteer), ("evidence", &evidence)] {
            let row = text
                .lines()
                .find(|line| line.starts_with(&format!("| {decree} | {date} |")))
                .unwrap_or_else(|| panic!("the {name} has no row for {decree} of {date}"));
            assert!(codes.iter().all(|code| row.contains(code)), "{name}: {row}");
            assert_eq!(row.matches('(').count(), codes.len(), "{name}: {row}");
            if name == "gazetteer" {
                assert!(row.ends_with(&format!("| {count} |")), "{count}: {row}");
            }
        }
    }
    assert_eq!(count, divisions::inside(None, Level::Delegation).count());
}
