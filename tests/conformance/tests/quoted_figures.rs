//! Each figure quoted in text a model reads is bound to the constant or fixture it comes
//! from (#264).
//!
//! `dated_figures.rs` requires a date beside every figure and pins the list of figures.
//! That proves a figure is *dated*, not that it still *matches its measurement*: the CKAN
//! coverage sentence was guarded only by asserting the literal text `3.7%` (the share then), which freezes
//! the words. Here each quoted figure is recomputed from its source, so changing the source
//! without the text, or the text without the source, fails with the figure named.
//!
//! | Figure | Where it is quoted | Its source |
//! |---|---|---|
//! | 4.1% of the national catalog, ~62% of agridata | CKAN instructions (checked in `tn-ckan-server`'s `server_info_pins_the_protocol_and_explains_the_corpus`), `query_tabular_dataset`, and every living document that quotes the share (`the_living_documents_quote_the_datastore_share_the_constant_holds`) | `NATIONAL_DATASTORE_COVERAGE`, which `PortalProfile::datastore_coverage` reads |
//! | 1,452 rows | `find_cultural_sites` | the pinned `sites` resources of the openculture map |
//! | 10,902 stops | `find_transport_stops` | the transport map |
//! | 23 of 35 PDFs | `read_pdf_resource` | `PDF_TEXT_LAYER_SAMPLE` |
//! | 309 schemas across 360 resources | the agricultural caveat | `SCHEMA_SURVEY` (built from it) |
//! | 13 of 24 governorates, 16 datasets, 9 tables, 6 organisations | the cooperatives caveat | `COOPERATIVE_SURVEY` (checked in `agri.rs`) |
//! | 210 datasets, and the date it was counted | interior instructions, README | `EXPECTED_DATASETS` and `EXPECTED_DATASETS_COUNTED` |
//! | 1,251 taxi lines, 19 governorates with a file, 13 holding lines | the tool reference row of `find_taxi_lines` | the recorded survey `fixtures/ckan/transport_taxi_schemas.json` (`the_tool_reference_rows_quote_the_figures_their_sources_hold`; `taxi.rs` pins the total) |

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_ckan_server::{
    DatastoreCoverage, NATIONAL_DATASTORE_COVERAGE, PDF_TEXT_LAYER_SAMPLE, PortalId, PortalProfile,
    ResourceMap,
};
use tn_conformance::{collapse_whitespace, root, surfaces};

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
    assert_eq!(
        national, NATIONAL_DATASTORE_COVERAGE,
        "the national profile does not read the constant the texts are built from"
    );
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
    let counted = tn_html_crawl::EXPECTED_DATASETS_COUNTED;
    assert!(
        squeeze(&instructions).contains(&format!("{total} when counted on {counted}")),
        "the interior instructions do not quote {total} datasets counted on {counted}: {instructions}"
    );
    let readme = std::fs::read_to_string(root().join("README.md")).unwrap();
    assert!(
        readme.contains(&format!("| {total} datasets | {counted} |")),
        "the README interior row does not quote {total} datasets on {counted}"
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

// ------------------------------------------------ the share, in the living documents

/// Documents whose job is to record what a measurement said on its day. They keep the
/// figures they recorded, so the walk below does not read them: the reconnaissance, every
/// re-verification and every accepted decision record. `CLIENT-VERIFICATION.md` is of the
/// same kind: it holds the output of one recorded run of `list_portals`, made by the build
/// that preceded the figure, and rewriting it would record a run that did not happen.
fn is_dated_evidence(file_name: &str) -> bool {
    file_name.starts_with("RECON-")
        || file_name.starts_with("REVERIFY-")
        || file_name.starts_with("ADR-")
        || file_name == "CLIENT-VERIFICATION.md"
}

/// The living documents: `README.md`, `CONTRIBUTING.md`, `examples/` and `docs/`, less the
/// dated evidence. `CHANGELOG.md` is not among them: it is history, and the lead adds its
/// line when a figure moves.
fn living_documents() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }
    let root = root();
    let mut paths = vec![root.join("README.md"), root.join("CONTRIBUTING.md")];
    walk(&root.join("docs"), &mut paths);
    walk(&root.join("examples"), &mut paths);
    paths.sort();
    let documents: Vec<(String, String)> = paths
        .into_iter()
        .filter(|p| {
            !p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_dated_evidence)
        })
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let name = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
            Some((name, text))
        })
        .collect();
    assert!(
        documents.len() > 40,
        "found only {} living documents: the walk is broken, and a broken walk passes by \
         checking nothing",
        documents.len()
    );
    documents
}

/// The blocks of a document that one sentence can span: a table row alone, a list item with
/// its wrapped lines, a paragraph. A table is not one block, or a row quoting the share
/// would be judged with the rows around it.
fn blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut Vec<String>| {
        if !current.trim().is_empty() {
            out.push(std::mem::take(current));
        }
        current.clear();
    };
    for line in text.lines() {
        let trimmed = line.trim_start();
        let starts_item = trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed
                .split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if trimmed.is_empty() || trimmed.starts_with('|') || trimmed.starts_with('#') {
            flush(&mut current, &mut out);
            if trimmed.starts_with('|') || trimmed.starts_with('#') {
                out.push(line.to_owned());
            }
            continue;
        }
        if starts_item {
            flush(&mut current, &mut out);
        }
        current.push_str(line);
        current.push('\n');
    }
    flush(&mut current, &mut out);
    out
}

/// Whether `block` states the national catalogue's DataStore share: it names the national
/// catalogue, speaks of DataStore or queryable resources, and carries a percentage or an
/// `N of M` count over a thousand or more.
fn quotes_the_national_share(block: &str) -> bool {
    let flat = collapse_whitespace(block)
        .replace("national-catalog", "national catalog")
        .replace("catalogue", "catalog");
    let names_it = flat.contains("national catalog") || flat.contains("data.gov.tn");
    let about_datastore = flat.contains("datastore") || flat.contains("queryable");
    if !(names_it && about_datastore) {
        return false;
    }
    let tokens: Vec<&str> = flat
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| "()[],.;:\"'`".contains(c)))
        .collect();
    let number = |t: &str| t.replace(',', "").parse::<u64>().ok();
    let has_percent = tokens.iter().any(|t| {
        t.strip_suffix('%')
            .is_some_and(|n| n.parse::<f64>().is_ok())
    });
    let has_ratio = tokens
        .windows(3)
        .any(|w| w[1] == "of" && number(w[0]).is_some() && number(w[2]).is_some_and(|m| m >= 1000));
    has_percent || has_ratio
}

/// Every living document that quotes the national catalogue's DataStore share quotes the one
/// `NATIONAL_DATASTORE_COVERAGE` holds, with the date it was counted (#486).
///
/// The share was typed in the instructions, the tool description, the README and twenty-odd
/// other places, each with `2026-08-17` beside it. The live suite counted it again on
/// 2026-12-21 and nothing moved, because no sentence was bound to the figure it quoted. The
/// server texts are now built from the constant. This holds the documents to it: a block
/// that speaks of the national catalogue's DataStore coverage carries the constant's share
/// or its count, and its date.
///
/// Dated evidence is not read: `RECON-*`, `REVERIFY-*`, `ADR-*` and the recorded run in
/// `CLIENT-VERIFICATION.md` say what a measurement or a build said on its day. The
/// `SUPERSEDED_NUMBERS` check in `documented_counts.rs` refuses the old denominator in
/// every other document and source file.
#[test]
fn the_living_documents_quote_the_datastore_share_the_constant_holds() {
    let coverage = NATIONAL_DATASTORE_COVERAGE;
    let DatastoreCoverage::Measured { measured, .. } = coverage else {
        panic!("the national catalog has no measurement");
    };
    let share = coverage.share_label().expect("measured");
    let ratio = coverage.ratio_label().expect("measured");

    let documents = living_documents();
    let mut quoting = Vec::new();
    let mut failures = Vec::new();
    for (name, text) in &documents {
        for block in blocks(text) {
            if !quotes_the_national_share(&block) {
                continue;
            }
            quoting.push(name.clone());
            let flat = collapse_whitespace(&block);
            let has_figure = flat.contains(&share) || flat.contains(&ratio);
            // A table row carries its date in the same row; prose carries it in the sentence.
            if !has_figure || !flat.contains(measured) {
                failures.push(format!(
                    "{name}: `{}`",
                    block.split_whitespace().collect::<Vec<_>>().join(" ")
                ));
            }
        }
    }

    // The walk must reach the places this figure is known to live; an empty result would
    // pass as a guard that read nothing.
    for expected in [
        "README.md",
        "docs/04-ops-reference/KNOWN-LIMITATIONS.md",
        "docs/04-ops-reference/USER-GUIDE.md",
        "docs/01-program/COMPATIBILITY.md",
        "docs/06-runbooks/troubleshooting.md",
        "examples/prompts/flagship-path.md",
    ] {
        assert!(
            quoting.iter().any(|n| n == expected),
            "{expected} no longer quotes the national catalog's DataStore share, or the sweep \
             no longer recognises its wording; found in: {quoting:?}"
        );
    }
    assert!(
        failures.is_empty(),
        "these blocks speak of the national catalog's DataStore coverage without `{share}` \
         or `{ratio}` and `{measured}`, the figure and date `NATIONAL_DATASTORE_COVERAGE` \
         holds:\n{}",
        failures.join("\n")
    );

    // The places that carry the share without a sentence the sweep recognises: a table row
    // under a heading that names the portal, and prose that says "the portal".
    for (file, needle) in [
        (
            "docs/02-server-specs/MCP-01-data-gov-tn.md",
            format!("| DataStore coverage | {ratio} resources are `datastore_active`, {share}."),
        ),
        (
            "docs/02-server-specs/MCP-01-data-gov-tn.md",
            format!("{ratio} resources ({share}) are `datastore_active`."),
        ),
        (
            "docs/04-ops-reference/PORTAL-MATRIX.md",
            format!("| {share} ({measured}) |"),
        ),
        (
            "docs/04-ops-reference/DATA-MODEL-REFERENCE.md",
            format!("Only {share} of the national catalogue's resources could be queried"),
        ),
        (
            "docs/05-architecture/crate-boundaries.md",
            format!("Only {share} of the national catalog was"),
        ),
    ] {
        let text = std::fs::read_to_string(root().join(file)).unwrap();
        assert!(
            text.contains(&needle),
            "{file} does not contain `{needle}`, built from NATIONAL_DATASTORE_COVERAGE"
        );
    }
}
