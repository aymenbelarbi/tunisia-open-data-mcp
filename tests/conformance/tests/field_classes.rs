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
        .chain(tn_ckan_server::row_field_inventory())
        .chain(tn_html_crawl::environnement_field_inventory())
        .chain(tn_html_crawl::interior_field_inventory())
        .chain(tn_publications::derived_field_inventory())
        .chain(tn_geo_server::derived_field_inventory())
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

/// The inventory lines of one tool, as `(path, class)`.
fn lines_of(tool: &str) -> Vec<(String, String)> {
    inventory()
        .into_iter()
        .filter_map(|line| {
            let mut parts = line.split(' ');
            if parts.next()? != tool {
                return None;
            }
            Some((parts.next()?.to_owned(), parts.next()?.to_owned()))
        })
        .collect()
}

fn declares(tool: &str, expected: &[(&str, &str)]) {
    let got = lines_of(tool);
    for (path, class) in expected {
        assert!(
            got.iter().any(|(p, c)| p == path && c == class),
            "{tool} does not declare {path} as {class}: {got:?}"
        );
    }
}

/// #184: a column's type is computed here from its cells, and ADR-0001 has no `inferred`
/// class, so the boundary rule's `calculated` is the declaration.
#[test]
fn read_tabular_resource_declares_the_inferred_column_type_and_the_value_state_counts() {
    declares(
        "read_tabular_resource",
        &[
            ("columns[].inferred_type", "calculated"),
            ("columns[].value_states", "calculated"),
        ],
    );
}

#[test]
fn query_tabular_dataset_declares_the_value_state_counts() {
    declares(
        "query_tabular_dataset",
        &[("columns[].value_states", "calculated")],
    );
    assert!(
        !lines_of("query_tabular_dataset")
            .iter()
            .any(|(p, _)| p.contains("datastore_type")),
        "datastore_type is the portal's own word for the type"
    );
}

#[test]
fn read_environment_inventory_declares_the_inferred_column_types() {
    declares(
        "read_environment_inventory",
        &[("column_types", "calculated")],
    );
}

#[test]
fn list_climate_stations_declares_the_station_join_and_its_grouped_vocabulary() {
    declares(
        "list_climate_stations",
        &[
            ("stations[]", "merged"),
            ("stations[].measurements[]", "calculated"),
        ],
    );
}

#[test]
fn get_climate_observations_declares_what_it_computes_from_the_rows_read() {
    declares(
        "get_climate_observations",
        &[
            ("measurements", "calculated"),
            ("oldest_observation_read", "calculated"),
            ("window_start_reached", "calculated"),
            ("value_states", "calculated"),
        ],
    );
}

#[test]
fn get_ins_observations_declares_its_grouped_and_stratified_series() {
    declares(
        "get_ins_observations",
        &[
            ("series[]", "calculated"),
            ("series[].attribution", "transformed"),
            ("stratified_by[]", "calculated"),
        ],
    );
}

#[test]
fn find_taxi_lines_declares_the_lines_it_puts_together() {
    declares(
        "find_taxi_lines",
        &[
            ("lines[]", "merged"),
            ("lines[].governorate", "calculated"),
            ("lines[].match_kind", "calculated"),
        ],
    );
}
