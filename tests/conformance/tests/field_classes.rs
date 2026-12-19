//! Every derived field a tool returns is declared in the result (issue #184).
//!
//! `golden/derived-fields.txt` is the reviewed inventory of fields that are transformed,
//! calculated or merged by this product (ADR-0001 boundary rule: four classes, no inferred
//! class). The producing crates export the declarations their tools put in `field_classes`;
//! this compares the two in both directions, so a field removed from a tool's declaration, or
//! a derived field added without an inventory line, fails here. It also checks every tool the
//! inventory names is a tool that exists.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;

use tn_mcp_common::FieldClass;

fn inventory() -> BTreeSet<String> {
    let text = std::fs::read_to_string(
        tn_conformance::root().join("tests/conformance/golden/derived-fields.txt"),
    )
    .expect("the inventory is committed");
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn declared() -> BTreeSet<String> {
    tn_ckan_server::place_field_inventory()
        .into_iter()
        .chain(tn_ckan_server::climate_field_inventory())
        .chain(tn_ckan_server::taxi_field_inventory())
        .chain(tn_html_crawl::interior_field_inventory())
        .chain(tn_ins_client::ins_field_inventory())
        .map(|(tool, path, class)| format!("{tool} {path} {}", class.as_str()))
        .collect()
}

#[test]
fn the_declared_derived_fields_are_the_committed_inventory() {
    let (inventory, declared) = (inventory(), declared());
    let missing: Vec<_> = inventory.difference(&declared).collect();
    let extra: Vec<_> = declared.difference(&inventory).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "in the inventory but not declared by a tool: {missing:?}\ndeclared but not in the inventory: {extra:?}"
    );
}

#[tokio::test]
async fn every_inventoried_tool_exists_and_no_field_is_called_source_or_inferred() {
    let tools: BTreeSet<String> = tn_conformance::surfaces()
        .await
        .into_iter()
        .flat_map(|s| s.tools.into_iter().map(|t| t.name.to_string()))
        .collect();
    for line in inventory() {
        let mut parts = line.split(' ');
        let tool = parts.next().expect("tool");
        let class = parts.nth(1).expect("class");
        assert!(tools.contains(tool), "`{tool}` is not a tool");
        assert!(
            matches!(class, "transformed" | "calculated" | "merged"),
            "`{line}`: the inventory lists derived fields only, and `inferred` is not a class"
        );
    }
    assert_eq!(FieldClass::Source.as_str(), "source");
}
