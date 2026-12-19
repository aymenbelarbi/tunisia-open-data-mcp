//! Each figure quoted in text a model reads is bound to the constant or fixture it comes
//! from (#264).
//!
//! `dated_figures.rs` requires a date beside every figure and pins the list of figures.
//! That proves a figure is *dated*, not that it still *matches its measurement*: the CKAN
//! coverage sentence was guarded only by asserting the literal text `3.7%`, which freezes
//! the words. Here each quoted figure is recomputed from its source, so changing the source
//! without the text, or the text without the source, fails with the figure named.
//!
//! | Figure | Where it is quoted | Its source |
//! |---|---|---|
//! | 3.7% of the national catalog, ~62% of agridata | CKAN instructions (checked in `tn-ckan-server`'s `server_info_pins_the_protocol_and_explains_the_corpus`) and `query_tabular_dataset` | `PortalProfile::datastore_coverage` |
//! | 1,452 rows | `find_cultural_sites` | the pinned `sites` resources of the openculture map |
//! | 10,902 stops | `find_transport_stops` | the transport map |
//! | 23 of 35 PDFs | `read_pdf_resource` | `PDF_TEXT_LAYER_SAMPLE` |
//! | 309 schemas across 360 resources | the agricultural caveat | `SCHEMA_SURVEY` (built from it) |
//! | 13 of 24 governorates, 16 datasets, 9 tables, 6 organisations | the cooperatives caveat | `COOPERATIVE_SURVEY` (checked in `agri.rs`) |
//! | 210 datasets | interior instructions, README | `EXPECTED_DATASETS` |
//! | 1,251 taxi lines, 19 governorates with a file, 13 holding lines | the tool reference row of `find_taxi_lines` | the recorded survey `fixtures/ckan/transport_taxi_schemas.json` (`the_tool_reference_rows_quote_the_figures_their_sources_hold`; `taxi.rs` pins the total) |

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_ckan_server::{
    DatastoreCoverage, PDF_TEXT_LAYER_SAMPLE, PortalId, PortalProfile, ResourceMap,
};
use tn_conformance::{root, surfaces};

/// `1452` as `1,452`.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

async fn description(server: &str, tool: &str) -> String {
    surfaces()
        .await
        .into_iter()
        .filter(|s| s.info.server_info.name == server)
        .flat_map(|s| s.tools)
        .find(|t| t.name == tool)
        .unwrap_or_else(|| panic!("{server} has no tool {tool}"))
        .description
        .expect("a description")
        .to_string()
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[tokio::test]
async fn the_datastore_coverage_the_query_tool_quotes_is_the_profiles_measurement() {
    let national = PortalProfile::of(PortalId::DataGovTn).datastore_coverage;
    let DatastoreCoverage::Measured { measured, .. } = national else {
        panic!("the national catalog has no measurement");
    };
    let share = national.share_percent().expect("measured");
    let text = squeeze(&description("tn-opendata-mcp", "query_tabular_dataset").await);
    let expected = format!("{share:.1}% of the national catalog did on {measured}");
    assert!(text.contains(&expected), "`{expected}` is not in: {text}");
}

#[tokio::test]
async fn the_culture_row_count_is_the_sum_of_the_pinned_site_resources() {
    let map = ResourceMap::openculture().expect("the culture map");
    let sites: Vec<_> = map
        .resources
        .iter()
        .filter(|r| r.collection == "sites")
        .collect();
    let rows: u64 = sites.iter().map(|r| r.rows_when_surveyed).sum();
    let text = squeeze(&description("tn-opendata-mcp", "find_cultural_sites").await);
    assert!(
        sites.len() == 5 && text.contains("five pinned resources"),
        "the description names a different number of pinned resources than the map has ({}): {text}",
        sites.len()
    );
    assert!(
        text.contains(&format!("{} rows surveyed on", grouped(rows))),
        "the description does not quote {} rows surveyed: {text}",
        grouped(rows)
    );
    // The figure counts rows read, not places returned (CR:U03-F14).
    assert!(
        text.contains("rows surveyed, not rows mapped"),
        "the description does not separate rows surveyed from rows mapped: {text}"
    );
}

#[tokio::test]
async fn the_stop_count_is_the_sum_of_the_pinned_transport_resources() {
    let map = ResourceMap::transport().expect("the transport map");
    let rows: u64 = map.resources.iter().map(|r| r.rows_when_surveyed).sum();
    let text = squeeze(&description("tn-opendata-mcp", "find_transport_stops").await);
    assert!(
        text.contains(&format!("{} stops on", grouped(rows))),
        "the description does not quote {} stops: {text}",
        grouped(rows)
    );
}

#[tokio::test]
async fn the_pdf_sample_is_the_one_held_in_the_profile() {
    let s = PDF_TEXT_LAYER_SAMPLE;
    let text = squeeze(&description("tn-opendata-mcp", "read_pdf_resource").await);
    let expected = format!("{} of {} sampled on {}", s.with_text, s.sampled, s.measured);
    assert!(text.contains(&expected), "`{expected}` is not in: {text}");
}

#[tokio::test]
async fn the_interior_dataset_count_is_the_expected_total_and_the_readme_agrees() {
    let surface = surfaces()
        .await
        .into_iter()
        .find(|s| s.info.server_info.name == "tn-interieur-mcp")
        .expect("the interior server");
    let instructions = surface.info.instructions.expect("instructions");
    let total = tn_html_crawl::EXPECTED_DATASETS;
    assert!(
        squeeze(&instructions).contains(&format!("{total} when counted on 2026-08-17")),
        "the interior instructions do not quote {total} datasets: {instructions}"
    );
    let readme = std::fs::read_to_string(root().join("README.md")).unwrap();
    assert!(
        readme.contains(&format!("| {total} datasets | 2026-08-17 |")),
        "the README interior row does not quote {total} datasets on 2026-08-17"
    );
}

/// #264: the figures the tool reference repeats in its per-server rows are the ones the
/// sources give. The culture and transport counts are the sums of the pinned resources; the
/// taxi figures come from the recorded survey: its total, the governorates that have a file
/// and the ones whose file holds lines (a governorate with an empty file is not covered).
#[test]
fn the_tool_reference_rows_quote_the_figures_their_sources_hold() {
    let page =
        std::fs::read_to_string(root().join("docs/04-ops-reference/TOOL-REFERENCE.md")).unwrap();
    // Each tool has a row in the derived tables and one in its server's section; the
    // figures are in the last.
    let row = |tool: &str| {
        page.lines()
            .rfind(|l| l.starts_with(&format!("| `{tool}` | ")))
            .unwrap_or_else(|| panic!("no row for {tool}"))
            .to_owned()
    };
    let sites: u64 = ResourceMap::openculture()
        .expect("the culture map")
        .resources
        .iter()
        .filter(|r| r.collection == "sites")
        .map(|r| r.rows_when_surveyed)
        .sum();
    let stops: u64 = ResourceMap::transport()
        .expect("the transport map")
        .resources
        .iter()
        .map(|r| r.rows_when_surveyed)
        .sum();
    let survey: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("fixtures/ckan/transport_taxi_schemas.json")).unwrap(),
    )
    .unwrap();
    let resources = survey["resources"].as_array().expect("resources");
    let with_file = resources
        .iter()
        .filter(|r| r["governorate"].is_string())
        .count();
    let with_lines = resources
        .iter()
        .filter(|r| r["governorate"].is_string() && r["rows"].as_u64().unwrap_or(0) > 0)
        .count();
    let total = survey["total_rows"].as_u64().expect("total_rows");
    for (tool, needle) in [
        (
            "find_cultural_sites",
            format!("{} rows surveyed on", grouped(sites)),
        ),
        (
            "find_transport_stops",
            format!("{} stops on", grouped(stops)),
        ),
        (
            "find_taxi_lines",
            format!(
                "{} lines on {}: {with_file} governorates have a file and {with_lines} of those files hold lines",
                grouped(total),
                survey["surveyed"].as_str().expect("surveyed")
            ),
        ),
    ] {
        let text = row(tool);
        assert!(
            text.contains(&needle),
            "`{needle}` is not in the {tool} row: {text}"
        );
    }
}
