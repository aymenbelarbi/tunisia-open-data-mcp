//! A field named for Arabic never leaves a server without its script label (ADR-0003, #257).
//!
//! Portals fill `title_ar` and `notes_ar` with French on some records. Every output property
//! whose name ends in `_ar` must have a sibling `<name>_script` in the golden schemas, so a
//! new Arabic-named field cannot be added without the label that says what script it holds.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::Value;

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
            for child in map.values() {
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
            walk(&tool["outputSchema"], name, &mut missing);
            seen += usize::from(tool["outputSchema"].to_string().contains("_ar\""));
        }
    }
    assert!(
        seen > 0,
        "no output schema names an `_ar` field: the walk is broken"
    );
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
