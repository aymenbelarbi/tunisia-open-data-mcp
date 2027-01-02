//! A field named for Arabic never leaves a server without its script label (ADR-0003, #257).
//!
//! Portals fill `title_ar` and `notes_ar` with French on some records. Every output property
//! whose name ends in `_ar` must have a sibling `<name>_script` in the golden schemas, so a
//! new Arabic-named field cannot be added without the label that says what script it holds.
//!
//! The label answers a doubt about text read from a portal. A tool whose Arabic names all come
//! from a table inside the program has no such doubt: every name can be read here. Those tools
//! are in [`FROM_A_TABLE`], the fields of other tools are [`A_UNIT`], and a name in another script
//! fails the test that reads the table.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::Value;
use tn_geo::divisions::divisions;
use tn_mcp_common::script_label;

/// The tools whose `_ar` fields hold only names of `tn_geo::divisions`. A label would say
/// `arabic` on every one, up to three times a row in a list of 200 sectors.
const FROM_A_TABLE: [&str; 2] = ["find_administrative_areas", "find_containing_areas"];

/// The fields of other tools that hold a unit of that table: the governorate or delegation that a
/// question is about.
const A_UNIT: [(&str, &str); 3] = [
    ("find_geographic_features", "within"),
    ("find_geographic_sources", "unit"),
    ("get_geographic_evidence", "unit"),
];

fn walk(value: &Value, tool: &str, missing: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Object(properties)) = map.get("properties") {
                for name in properties.keys().filter(|n| n.ends_with("_ar")) {
                    if !properties.contains_key(&format!("{name}_script")) {
                        missing.push(format!("{tool}: `{name}` has no `{name}_script`"));
                    }
                }
            }
            for (_, child) in map
                .iter()
                .filter(|(name, _)| !A_UNIT.contains(&(tool, name.as_str())))
            {
                walk(child, tool, missing);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| walk(i, tool, missing)),
        _ => {}
    }
}

#[test]
fn every_arabic_named_output_field_has_a_script_label() {
    let mut missing = Vec::new();
    let mut seen = 0;
    for file in tn_conformance::recommended_schema_files() {
        let list: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        for tool in list.as_array().expect("a list of tools") {
            let name = tool["name"].as_str().unwrap();
            if !FROM_A_TABLE.contains(&name) {
                walk(&tool["outputSchema"], name, &mut missing);
            }
            seen += usize::from(tool["outputSchema"].to_string().contains("_ar\""));
        }
    }
    assert!(
        seen > 0,
        "no output schema names an `_ar` field: the walk is broken"
    );
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// What lets the tools of [`FROM_A_TABLE`] go without a label.
#[test]
fn every_arabic_name_of_the_table_of_units_is_in_arabic_script() {
    let mut read = 0;
    for unit in divisions() {
        for name in [Some(unit.arabic), unit.full_arabic].into_iter().flatten() {
            assert_eq!(script_label(name), "arabic", "{} {name}", unit.code);
            read += 1;
        }
    }
    assert!(read > 2_300, "only {read} names were read");
}
