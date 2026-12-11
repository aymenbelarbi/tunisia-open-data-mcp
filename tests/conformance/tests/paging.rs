//! A tool that caps its answer lets the caller read past the cap (TOOL-20).
//!
//! `read_pdf_resource` returned at most 50 pages and could not start anywhere but page 1,
//! so a national-catalogue report of 198 pages could not be read past page 50. The
//! `find_*` tools returned at most 200 rows with no offset, against 10,902 transport
//! stops. A cap with no way past it hides the rest of the answer from the model.
//!
//! So every tool that takes a `limit` also takes an `offset` and answers with
//! `next_offset`, and the PDF reader's `pages` has `from_page` and `next_page`. The one
//! exception is named below, with its reason.
//!
//! # What this checks, and what it cannot
//!
//! Only the **schemas**: a cap stated as a `limit` or `pages` argument has the arguments
//! and the output field that get past it. It cannot see a cap that is not an argument —
//! `get_ins_observations` capped at 1,000 values with no `limit` and passed this test until
//! TOOL-15 gave it one (review TEST-11) — nor whether `offset` actually reaches the data.
//! The second is tested per tool, against a loopback portal, beside the code:
//! `places::tests::a_long_listing_pages_through_without_overlap`,
//! `agri::tests::following_next_offset_reaches_every_resource`,
//! `taxi::tests::taxi_lines_page_in_a_fixed_order`,
//! `climate::tests::climate_observations_page_through_once_each`, and
//! `attribution_tests::paging_crosses_and_skips_whole_series` in `tn-ins-client`.
//!
//! Fixed read ceilings below the cap are stated in each tool's own caveats, not reached by
//! `offset`: a climate station's 2,000 newest readings and a taxi resource's 500 rows. A
//! new tool that pages must add a test of that kind; this one only proves it was offered.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;
use tn_conformance::surfaces;

/// Capped tools with no way past the cap, on purpose.
const NO_PAGING: &[(&str, &str)] = &[(
    "search_ins_indicators",
    "a search over a seven-level tree whose names repeat across branches: past ten hits \
     the answer is a narrower query, not a longer list (see `SEARCH_HITS`)",
)];

#[tokio::test]
async fn every_capped_tool_can_read_past_its_cap() {
    let mut capped = 0;
    let mut stuck = Vec::new();
    for surface in surfaces().await {
        let server = &surface.info.server_info.name;
        for tool in &surface.tools {
            let input = Value::Object((*tool.input_schema).clone());
            let has = |name: &str| input.pointer(&format!("/properties/{name}")).is_some();
            let output = tool
                .output_schema
                .as_ref()
                .map(|schema| Value::Object((**schema).clone()).to_string())
                .unwrap_or_default();
            let (cap, start, next) = if has("pages") {
                ("pages", "from_page", "next_page")
            } else if has("limit") {
                ("limit", "offset", "next_offset")
            } else {
                continue;
            };
            capped += 1;
            if NO_PAGING.iter().any(|(name, _)| tool.name == *name) {
                continue;
            }
            if !has(start) {
                stuck.push(format!("{server} {}: `{cap}` with no `{start}`", tool.name));
            }
            if !output.contains(&format!("\"{next}\"")) {
                stuck.push(format!(
                    "{server} {}: takes `{start}` but never says `{next}`",
                    tool.name
                ));
            }
        }
    }
    assert!(
        stuck.is_empty(),
        "a capped answer the model cannot read past:\n{}",
        stuck.join("\n")
    );
    // Sixteen on 2026-12-11 (fifteen before TOOL-15 gave get_ins_observations a `limit`).
    // Far fewer means the arguments were renamed and this stopped looking at them.
    assert!(capped >= 13, "only {capped} capped tools were found");
}

#[tokio::test]
async fn every_exception_is_a_tool_that_exists() {
    let names: Vec<String> = surfaces()
        .await
        .iter()
        .flat_map(|s| s.tools.iter().map(|t| t.name.to_string()))
        .collect();
    for (name, _) in NO_PAGING {
        assert!(
            names.iter().any(|n| n == name),
            "`{name}` is excused from paging but no server serves it"
        );
    }
}
