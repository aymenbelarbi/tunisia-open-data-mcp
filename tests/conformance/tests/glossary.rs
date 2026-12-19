//! Every word an output schema enumerates is in the glossary, and the crosswalk is well formed
//! (#359, ADR-0002 items 5 and 6).
//!
//! The output vocabulary is every string `enum` or `const` in the `outputSchema` of every tool in
//! `golden/tool-schemas/`: the caveat tags, the field classes, the outcomes, the reachability and
//! source statuses, the frequencies, the coverage kinds and the value states. Portal identifiers
//! (the `portal` field, and the `id` of a portal in a list) are named in the portal matrix, not
//! here. Each (field, term) pair needs a row in the glossary's interface table for that field, or
//! a row for the term in its source-only table. The crosswalk's entries must use one of the five
//! relations and one of the two statuses, point at evidence that exists, and name terms the
//! glossary lists as source-only.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::fs;

use serde_json::Value;
use tn_conformance::root;

const GLOSSARY: &str = "docs/07-reference/glossary.md";
const CROSSWALK: &str = "docs/07-reference/crosswalk.md";
const RELATIONS: [&str; 5] = ["exact", "broader", "narrower", "related", "not-equivalent"];
const STATUSES: [&str; 2] = ["reviewed", "unresolved"];
/// Identifiers of portals, not vocabulary: see `docs/04-ops-reference/PORTAL-MATRIX.md`.
const IDENTIFIER_FIELDS: [&str; 2] = ["portal", "id"];

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().trim_matches('`').to_owned())
        .collect()
}

/// The body rows of the first table after `heading` in `text`.
fn table(text: &str, heading: &str) -> Vec<Vec<String>> {
    let after = text
        .split(heading)
        .nth(1)
        .unwrap_or_else(|| panic!("no `{heading}` section"));
    let lines: Vec<&str> = after
        .lines()
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .collect();
    lines.iter().skip(2).map(|l| cells(l)).collect()
}

fn enumerated(value: &Value, field: &str, out: &mut BTreeSet<(String, String)>) {
    match value {
        Value::Object(map) => {
            for key in ["enum", "const"] {
                let found: Vec<&Value> = match map.get(key) {
                    Some(Value::Array(items)) => items.iter().collect(),
                    Some(one) => vec![one],
                    None => vec![],
                };
                for item in found {
                    if let Some(term) = item.as_str() {
                        out.insert((field.to_owned(), term.to_owned()));
                    }
                }
            }
            for (key, child) in map {
                if key == "properties" {
                    for (name, schema) in child.as_object().expect("properties are an object") {
                        enumerated(schema, name, out);
                    }
                } else {
                    enumerated(child, field, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|i| enumerated(i, field, out)),
        _ => {}
    }
}

fn vocabulary() -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for path in tn_conformance::recommended_schema_files() {
        let list: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for tool in list.as_array().expect("a list of tools") {
            if let Some(schema) = tool.get("outputSchema") {
                enumerated(schema, "", &mut out);
            }
        }
    }
    out.retain(|(field, _)| !IDENTIFIER_FIELDS.contains(&field.as_str()));
    out
}

fn glossary() -> (BTreeSet<(String, String)>, BTreeSet<String>) {
    let text = fs::read_to_string(root().join(GLOSSARY)).expect("the glossary exists");
    let interface = table(&text, "## Interface terms");
    let source_only = table(&text, "## Source-only terms");
    for row in &interface {
        assert_eq!(row.len(), 6, "an interface row has six cells: {row:?}");
        assert_eq!(row[4], "this project", "{row:?}");
        assert!(is_date(&row[5]), "retrieval date of {row:?}");
        assert!(
            root().join(&row[3]).is_file(),
            "{}: `{}` is not a file",
            row[0],
            row[3]
        );
    }
    for row in &source_only {
        assert_eq!(row.len(), 5, "a source-only row has five cells: {row:?}");
        assert!(is_date(&row[4]), "retrieval date of {row:?}");
    }
    (
        interface
            .iter()
            .map(|r| (r[1].clone(), r[0].clone()))
            .collect(),
        source_only.iter().map(|r| r[0].clone()).collect(),
    )
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

#[test]
fn every_enumerated_output_term_has_a_glossary_entry_or_is_marked_source_only() {
    let vocabulary = vocabulary();
    assert!(
        vocabulary.len() >= 30,
        "the scan finds the schemas' vocabulary: {}",
        vocabulary.len()
    );
    let (interface, source_only) = glossary();
    let missing: Vec<String> = vocabulary
        .iter()
        .filter(|(field, term)| {
            !interface.contains(&(field.clone(), term.clone())) && !source_only.contains(term)
        })
        .map(|(field, term)| format!("`{term}` (field `{field}`)"))
        .collect();
    assert!(
        missing.is_empty(),
        "{GLOSSARY} has no entry for: {}",
        missing.join(", ")
    );
    let known: BTreeSet<&(String, String)> = vocabulary.iter().collect();
    let stale: Vec<String> = interface
        .iter()
        .filter(|pair| !known.contains(pair))
        .map(|(field, term)| format!("`{term}` (field `{field}`)"))
        .collect();
    assert!(
        stale.is_empty(),
        "{GLOSSARY} lists terms no output schema enumerates: {}",
        stale.join(", ")
    );
}

#[test]
fn the_crosswalk_uses_the_five_relations_and_names_its_evidence() {
    let text = fs::read_to_string(root().join(CROSSWALK)).expect("the crosswalk exists");
    let entries = table(&text, "tests/conformance/tests/glossary.rs");
    assert!(entries.len() >= 2, "the first two entries exist");
    let (_, source_only) = glossary();
    for row in &entries {
        assert_eq!(row.len(), 8, "{row:?}");
        assert!(RELATIONS.contains(&row[4].as_str()), "relation of {row:?}");
        assert!(STATUSES.contains(&row[7].as_str()), "status of {row:?}");
        assert!(!row[6].is_empty(), "a reviewer is named: {row:?}");
        for term in [&row[0], &row[2]] {
            let bare = term
                .split(" (")
                .next()
                .unwrap()
                .trim_matches('`')
                .to_owned();
            assert!(
                source_only.contains(&bare),
                "`{bare}` is a source-only glossary term"
            );
        }
        let mut paths = 0;
        for word in row[5]
            .split([' ', ','])
            .map(|w| w.trim_matches(['`', '(', ')']))
        {
            if word.starts_with("crates/") {
                assert!(root().join(word).is_file(), "evidence `{word}` exists");
                paths += 1;
            }
        }
        assert!(paths >= 1, "evidence names a file: {row:?}");
    }
    let by_term = |a: &str| {
        entries
            .iter()
            .find(|r| r[0].starts_with(a))
            .expect(a)
            .clone()
    };
    let climate = by_term("Température");
    assert_eq!(
        (climate[2].as_str(), climate[4].as_str()),
        ("HC Air temperature", "related")
    );
    let delegations = by_term("délégation");
    assert_eq!(
        (delegations[4].as_str(), delegations[7].as_str()),
        ("related", "unresolved")
    );
    assert!(
        text.contains("264") && text.contains("274"),
        "both counts are stated"
    );
}
