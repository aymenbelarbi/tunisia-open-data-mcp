//! The catalogue of geographic sources holds what the evidence admits, and nothing else (#769).
//!
//! `crates/tn-geo/data/sources.toml` has one entry for each source that an answer may name, and
//! `docs/07-reference/GEO-RECON-2027-01.md` has one row for each source that may be read. A
//! source that the evidence counts as restricted, as a lead or as silent has no row there, so it
//! can have no entry here. What a program may contact is held to the same document by
//! `terms_register.rs`, and the fields of an entry by the tests of `tn_geo::catalog`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use tn_geo::catalog::{Authority, sources};

const EVIDENCE: &str = "docs/07-reference/GEO-RECON-2027-01.md";
const TERMS: &str = "crates/tn-mcp-common/data/reuse-conditions.json";

fn read(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join(path)).expect(path)
}

/// What of an entry is held against the evidence.
#[derive(Debug, Clone)]
struct Entry {
    id: String,
    is_national: bool,
    address: String,
    covers: Vec<String>,
}

fn catalogue() -> Vec<Entry> {
    sources()
        .iter()
        .map(|source| Entry {
            id: source.id.clone(),
            is_national: source.authority == Authority::National,
            address: source.address.clone(),
            covers: source.recon.clone(),
        })
        .collect()
}

/// The sources that the evidence admits: the id of each, and whether it is a national one.
fn admitted(evidence: &str) -> BTreeMap<String, bool> {
    let between = |from: &str, to: &str| {
        let start = evidence.find(from).unwrap_or_else(|| panic!("no {from}"));
        let end = evidence.find(to).unwrap_or_else(|| panic!("no {to}"));
        evidence.get(start..end).expect("in that order")
    };
    let ids = |text: &str, is_national: bool| -> Vec<(String, bool)> {
        text.lines()
            .filter(|line| line.starts_with("| **"))
            .filter_map(|line| line.split('`').nth(1))
            .map(|id| (id.to_owned(), is_national))
            .collect()
    };
    let national = between("\n## 3. National sources", "\n## 4. International sources");
    let external = between("\n## 4. International sources", "\n## 5. Grids");
    ids(national, true)
        .into_iter()
        .chain(ids(external, false))
        .collect()
}

/// The number beside `label` in the table of results.
fn counted(evidence: &str, label: &str) -> usize {
    evidence
        .lines()
        .find(|line| line.starts_with(&format!("| {label}")))
        .and_then(|line| line.trim_end_matches([' ', '|']).rsplit('|').next())
        .and_then(|number| number.trim().parse().ok())
        .unwrap_or_else(|| panic!("no count of {label}"))
}

/// What is wrong between the entries and the evidence, one sentence each.
fn problems(entries: &[Entry], evidence: &str, terms: &str) -> Vec<String> {
    let admitted = admitted(evidence);
    let mut wrong = Vec::new();
    // One row of the evidence can stand for several files, each with an entry of its own.
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    for entry in entries {
        for id in &entry.covers {
            match admitted.get(id) {
                None => wrong.push(format!("{}: the evidence does not admit `{id}`", entry.id)),
                Some(is_national) if *is_national != entry.is_national => wrong.push(format!(
                    "{}: `{id}` is in the other half of the evidence",
                    entry.id
                )),
                Some(_) => {}
            }
            covered.insert(id);
        }
        // The page an answer points to was read too, with the source or with its terms.
        let host = url::Url::parse(&entry.address)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        match host {
            Some(host) if evidence.contains(&host) || terms.contains(&host) => {}
            Some(host) => wrong.push(format!("{}: nobody examined {host}", entry.id)),
            None => wrong.push(format!("{}: no address", entry.id)),
        }
    }
    for id in admitted.keys().filter(|id| !covered.contains(id.as_str())) {
        wrong.push(format!("no entry covers `{id}`, which the evidence admits"));
    }
    wrong
}

#[test]
fn every_admitted_source_has_an_entry_and_no_other_source_has_one() {
    let evidence = read(EVIDENCE);
    assert_eq!(
        problems(&catalogue(), &evidence, &read(TERMS)),
        Vec::<String>::new()
    );
    let admitted = admitted(&evidence);
    let national = admitted.values().filter(|national| **national).count();
    assert_eq!(
        national,
        counted(
            &evidence,
            "May be read, national (a Tunisian body answers for the content)"
        )
    );
    assert_eq!(
        admitted.len() - national,
        counted(&evidence, "May be read, international")
    );
}

/// The three ways an entry could go past the evidence are noticed.
#[test]
fn an_entry_that_the_evidence_does_not_admit_is_refused() {
    let (evidence, terms) = (read(EVIDENCE), read(TERMS));
    let with = |change: fn(&mut Entry)| {
        let mut entries = catalogue();
        change(entries.first_mut().expect("an entry"));
        problems(&entries, &evidence, &terms)
    };

    let unknown = with(|entry| entry.covers.push("a-source-nobody-admitted".to_owned()));
    assert_eq!(
        unknown,
        ["ins: the evidence does not admit `a-source-nobody-admitted`"]
    );

    let unexamined = with(|entry| "https://maps.example.org/data".clone_into(&mut entry.address));
    assert_eq!(unexamined, ["ins: nobody examined maps.example.org"]);

    let dropped = with(|entry| entry.covers.clear());
    assert_eq!(
        dropped,
        ["no entry covers `ins-census2024-code-list`, which the evidence admits"]
    );

    let wrong_half = with(|entry| entry.is_national = false);
    assert_eq!(
        wrong_half,
        ["ins: `ins-census2024-code-list` is in the other half of the evidence"]
    );
}

/// The normaliser, the comparator and the confidence rules never blend, smooth or fit: ADR-0036
/// lets an answer convert a value, subtract two, and count. This reads the code of the three for
/// the names that such a computation would need.
#[test]
fn no_rule_of_the_evidence_engine_blends_or_estimates() {
    for module in ["normalise", "compare", "confidence"] {
        let path = format!("crates/tn-geo/src/{module}.rs");
        let code = without_comments_and_tests(&read(&path));
        assert!(code.contains("pub fn "), "{path} was not read");
        assert_eq!(blends(&code), Vec::<&str>::new(), "{path}");
    }
    // The search finds what it is for.
    assert_eq!(blends("values.iter().sum::<f64>() / n"), [".sum"]);
    assert_eq!(blends("let weighted_mean = 0.5;"), ["mean", "weight"]);
}

/// The names in `code` that belong to a mean, a weighted value, a fitted line or a filled gap.
fn blends(code: &str) -> Vec<&'static str> {
    const NAMES: [&str; 12] = [
        ".sum",
        ".product",
        ".fold",
        "mean",
        "average",
        "median",
        "weight",
        "slope",
        "regress",
        "interpolate",
        "smooth",
        "mul_add",
    ];
    NAMES
        .into_iter()
        .filter(|name| code.contains(name))
        .collect()
}

/// The code of a module, without its comments, its texts and its tests.
fn without_comments_and_tests(source: &str) -> String {
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    code.lines()
        .map(|line| line.split("//").next().unwrap_or(line))
        .map(|line| {
            let outside: Vec<&str> = line.split('"').step_by(2).collect();
            format!("{}\n", outside.join("\"\""))
        })
        .collect()
}
