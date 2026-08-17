//! The environment tools, end to end against the ministry's live page.
//!
//! # Why this exists
//!
//! `tn-environnement-mcp` was the least covered server in the family: two tools
//! and **no test that called either of them**. `harvest.rs` proves link
//! extraction against recorded HTML and `reachability.rs` proves the host
//! answers — neither proves that asking for ANGED's inventory returns ANGED's
//! rows.
//!
//! That gap is not hypothetical. The climate tools had a survey recording the
//! right schema for weeks while the tool built on it refused fifteen real
//! measurements, because the defect was in the values rather than the shape.
//! A recording is not an exercise.
//!
//! # What it checks that the unit tests cannot
//!
//! - The ministry's page still lists the workbooks the crate expects, under
//!   names the agency lookup still matches.
//! - Each workbook still downloads and still parses as a spreadsheet.
//! - Header detection produces column names rather than a first data row.
//!
//! Reports rather than gates: this hits a live government host that has been
//! measurably flaky, so a failure here must not turn required CI red. The
//! assertions that do fire are the ones where a wrong answer is worse than no
//! answer.
//!
//! ```sh
//! cargo test -p tn-html-crawl --features live-tests --test environnement_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{EXPECTED_WORKBOOKS, EnvironnementMcpServer};

/// The seven agencies the crate expects the ministry to publish.
const AGENCIES: [&str; 7] = ["ANGED", "ANPE", "APAL", "BNG", "CITET", "ME", "ONAS"];

/// The premise of a refusal: the portal publishes no per-file revision date.
///
/// `COMPATIBILITY.md` refuses MCP-07's `getfilemetadata`. The reason it gave —
/// *"the file list already carries the metadata"* — was a claim about the
/// portal with nothing behind it, and it is not quite true: the HTTP responses
/// carry a `Content-Length` and a `Last-Modified` that the list drops.
///
/// **Measured 2026-08-17: all seven workbooks report the same
/// `Last-Modified`** — one timestamp, to the second, across files of 17 to 38
/// KB. That is a deploy stamp, not a revision date. A `getfilemetadata`
/// returning it would hand a model a date it would read as *when this
/// inventory was last updated*, which the portal does not know.
///
/// So the refusal stands on a stated and checkable premise instead of an
/// assertion, and **this test is its re-check trigger**: if the seven ever
/// differ, the ministry has begun tracking per-file revisions and the tool is
/// worth reconsidering. Size is the other thing the list drops, and it is real
/// per-file — but `read_environment_inventory` already returns the row count,
/// which is the figure a caller would act on.
///
/// Issue #62 items 1 and 3: write the query down, and give a closed decision a
/// trigger.
#[tokio::test]
#[ignore = "requests seven workbooks from the live environment ministry site"]
async fn the_ministry_publishes_no_per_file_revision_date() {
    let server = EnvironnementMcpServer::new().expect("server");
    let listed = match server.list_environment_inventories().await {
        Ok(json) => json.0,
        Err(e) => {
            println!("the ministry page is not answering ({e}); skipping rather than failing");
            return;
        }
    };

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
    {
        Ok(client) => client,
        Err(e) => panic!("a client should build: {e}"),
    };

    let mut stamps: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for workbook in &listed.data.workbooks {
        let Ok(response) = client.get(&workbook.url).send().await else {
            println!("  {} did not answer; skipping it", workbook.agency);
            continue;
        };
        let modified = response
            .headers()
            .get(reqwest::header::LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("(none)")
            .to_owned();
        let length = response.content_length().unwrap_or_default();
        println!("  {:<6} {length:>6} bytes   {modified}", workbook.agency);
        stamps
            .entry(modified)
            .or_default()
            .push(workbook.agency.clone());
    }

    if stamps.is_empty() {
        println!("no workbook answered; skipping rather than concluding");
        return;
    }
    assert_eq!(
        stamps.len(),
        1,
        "the workbooks now carry more than one `Last-Modified`, so the ministry has begun \
         publishing per-file revision dates. That is the premise `COMPATIBILITY.md`'s \
         refusal of `getfilemetadata` rests on — reconsider the tool rather than relaxing \
         this: {stamps:?}"
    );
}

#[tokio::test]
#[ignore = "hits the live environment ministry page"]
async fn the_ministry_still_publishes_the_inventories_this_crate_expects() {
    let server = EnvironnementMcpServer::new().expect("server");
    let listed = match server.list_environment_inventories().await {
        Ok(json) => json.0,
        Err(e) => {
            println!("the ministry page is not answering ({e}); skipping rather than failing");
            return;
        }
    };

    println!(
        "{} workbooks listed from {}",
        listed.data.count, listed.data.source_page
    );
    for workbook in &listed.data.workbooks {
        println!(
            "  {:<8} {:<44} {}",
            workbook.agency,
            workbook.file_name.chars().take(44).collect::<String>(),
            workbook.url
        );
    }
    if !listed.caveats.is_empty() {
        println!("caveats: {:?}", listed.caveats);
    }

    // The tool's contract is that a changed page is an error rather than an
    // empty list, so an empty result here would already have been a failure.
    assert!(
        listed.data.count > 0,
        "the ministry page listed no workbooks at all"
    );

    // Fewer than expected means an agency stopped publishing — worth failing
    // on, because the tool would otherwise quietly answer for six of seven.
    // More is good news and is only a caveat.
    assert!(
        listed.data.count >= EXPECTED_WORKBOOKS,
        "expected at least {EXPECTED_WORKBOOKS} workbooks, the page now lists {}",
        listed.data.count
    );

    let found: Vec<&str> = listed
        .data
        .workbooks
        .iter()
        .map(|w| w.agency.as_str())
        .collect();
    for agency in AGENCIES {
        assert!(
            found.iter().any(|a| a.eq_ignore_ascii_case(agency)),
            "`{agency}` is no longer in the listing; `read_environment_inventory` would \
             refuse it. Found: {found:?}"
        );
    }
}

#[tokio::test]
#[ignore = "downloads and parses every agency's workbook"]
async fn every_listed_inventory_parses_into_named_columns() {
    let server = EnvironnementMcpServer::new().expect("server");
    let Ok(listed) = server.list_environment_inventories().await else {
        println!("the ministry page is not answering; skipping");
        return;
    };

    let mut read = 0_usize;
    let mut failed = Vec::new();

    for workbook in &listed.0.data.workbooks {
        let args = tn_html_crawl::ReadArgs {
            agency: workbook.agency.clone(),
            limit: Some(5),
            offset: None,
        };
        match server.read_environment_inventory(Parameters(args)).await {
            Ok(json) => {
                let table = &json.0.data;
                println!(
                    "  {:<8} {:>5} rows, {} columns  {:?}",
                    table.agency,
                    table.total_rows,
                    table.columns.len(),
                    table
                        .columns
                        .iter()
                        .take(3)
                        .map(|c| c.chars().take(22).collect::<String>())
                        .collect::<Vec<_>>()
                );

                assert!(
                    !table.columns.is_empty(),
                    "`{}` parsed with no columns at all",
                    table.agency
                );
                assert_eq!(
                    table.columns.len(),
                    table.column_types.len(),
                    "`{}` has {} columns and {} inferred types",
                    table.agency,
                    table.columns.len(),
                    table.column_types.len()
                );
                // A header row read as data shows up as columns that are all
                // blank or all numeric. Either means the caller is being handed
                // a row and told it is a schema.
                assert!(
                    table.columns.iter().any(|c| !c.trim().is_empty()),
                    "`{}` produced only blank column names — the header was not found",
                    table.agency
                );
                for row in &table.rows {
                    assert_eq!(
                        row.len(),
                        table.columns.len(),
                        "`{}` returned a row of {} cells for {} columns",
                        table.agency,
                        row.len(),
                        table.columns.len()
                    );
                }
                read += 1;
            }
            Err(e) => {
                println!("  {:<8} FAILED: {e}", workbook.agency);
                failed.push(workbook.agency.clone());
            }
        }
    }

    println!("\n=== {read} inventories read, {} failed", failed.len());
    // Reporting, not gating: one ministry file being temporarily unreachable is
    // this portal's normal behaviour. All of them failing is not.
    assert!(
        read > 0,
        "not one of the {} listed inventories could be read: {failed:?}",
        listed.0.data.count
    );
}

#[tokio::test]
#[ignore = "hits the live environment ministry page"]
async fn an_unknown_agency_is_refused_by_name_rather_than_returning_someone_elses_rows() {
    let server = EnvironnementMcpServer::new().expect("server");
    if server.list_environment_inventories().await.is_err() {
        println!("the ministry page is not answering; skipping");
        return;
    }

    let args = tn_html_crawl::ReadArgs {
        agency: "NOT-AN-AGENCY".to_owned(),
        limit: Some(1),
        offset: None,
    };
    let Err(error) = server.read_environment_inventory(Parameters(args)).await else {
        panic!("an unknown agency must not return another agency's inventory");
    };

    let message = error.to_string();
    println!("refused as: {message}");
    assert!(
        message.contains("NOT-AN-AGENCY"),
        "the refusal should name what was asked for, got: {message}"
    );
}

#[tokio::test]
#[ignore = "hits the live environment ministry page"]
async fn paging_moves_the_window_instead_of_repeating_it() {
    let server = EnvironnementMcpServer::new().expect("server");
    let Ok(listed) = server.list_environment_inventories().await else {
        println!("the ministry page is not answering; skipping");
        return;
    };
    let Some(workbook) = listed.0.data.workbooks.first() else {
        println!("nothing listed; skipping");
        return;
    };

    async fn page(
        server: &EnvironnementMcpServer,
        agency: &str,
        offset: u32,
    ) -> Option<Vec<Vec<serde_json::Value>>> {
        server
            .read_environment_inventory(Parameters(tn_html_crawl::ReadArgs {
                agency: agency.to_owned(),
                limit: Some(3),
                offset: Some(offset),
            }))
            .await
            .ok()
            .map(|json| json.0.data.rows)
    }

    let agency = workbook.agency.clone();
    let (Some(first), Some(second)) = (
        page(&server, &agency, 0).await,
        page(&server, &agency, 3).await,
    ) else {
        println!("could not read two windows; skipping");
        return;
    };
    if first.is_empty() || second.is_empty() {
        println!(
            "`{}` has fewer than 4 rows; nothing to page",
            workbook.agency
        );
        return;
    }
    assert_ne!(
        first, second,
        "offset 0 and offset 3 returned the same rows — paging is not moving"
    );
}
