//! Record the `GetData` / `GetDataBorders` responses as fixtures.
//!
//! Issue #29 asks for request/response pairs in `fixtures/ins/`. Recording them
//! from the live portal, rather than writing them by hand, is the whole point:
//! a hand-written fixture encodes what someone believed the portal returns, and
//! every parser then agrees with the belief instead of the portal.
//!
//! ```sh
//! # Writes to a scratch directory (printed at the end) and leaves `fixtures/ins` alone:
//! cargo test -p tn-ins-client --features live-tests --test record_fixtures -- --ignored --nocapture
//! # Replaces the committed fixtures, which tests assert on, and only when asked to:
//! TN_RECORD_OVERWRITE_FIXTURES=1 cargo test -p tn-ins-client --features live-tests \
//!     --test record_fixtures -- --ignored --nocapture
//! ```
//!
//! These runs contact `dataportal.ins.tn`, through the same rate-limited client the server
//! uses; nothing else in the test suite does unless it is run with the feature on.

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ins_client::{InsClient, Operation};

#[path = "support/recorder_destination.rs"]
mod recorder_destination;

const CUBE: &str = "C_NSO";
const INDICATOR: &str = "27523489";
const REGION: &str = "0";
const DIM_INDICATORS: &str = "RDS_DICT_INDICATORS_NSO";
const DIM_REGIONS: &str = "RDS_DICT_REGIONS_NSO";

fn selection(cube: &str, indicator: &str) -> String {
    format!(
        "<DataWhere>\
           <Dimension Id='{DIM_INDICATORS}'><Element>{indicator}</Element></Dimension>\
           <Dimension Id='{DIM_REGIONS}'><Element>{REGION}</Element></Dimension>\
         </DataWhere>"
    )
    .replace("{cube}", cube)
}

/// The directory this run writes to: scratch, unless `TN_RECORD_OVERWRITE_FIXTURES=1`.
fn fixtures() -> std::path::PathBuf {
    let overwrite = std::env::var(recorder_destination::OVERWRITE_VARIABLE).ok();
    let directory = recorder_destination::destination(overwrite.as_deref());
    directory.canonicalize().unwrap_or(directory)
}

#[tokio::test]
#[ignore = "records fixtures from the live INS portal"]
async fn record() {
    let client = InsClient::new().expect("client");
    if client.structure().await.is_err() {
        println!("portal not answering; writing nothing");
        return;
    }

    let directory = fixtures();
    std::fs::create_dir_all(&directory).expect("fixtures directory");

    let cases: Vec<(&str, Operation, String)> = vec![
        (
            "getdata_series.xml",
            Operation::GetData,
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='2000' To='2014' Frequency='Y|M'></Period>{}\
                 </QueryMessage>",
                selection(CUBE, INDICATOR)
            ),
        ),
        (
            // A window with no data. Indistinguishable, on its own, from a
            // selection that does not exist — which is why GetDataBorders is
            // part of the contract.
            "getdata_empty.xml",
            Operation::GetData,
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='2020' To='2024' Frequency='Y|M'></Period>{}\
                 </QueryMessage>",
                selection(CUBE, INDICATOR)
            ),
        ),
        (
            "getdata_incorrect_request.xml",
            Operation::GetData,
            format!("<QueryMessage SourceId='{CUBE}'></QueryMessage>"),
        ),
        (
            "getdataborders_range.xml",
            Operation::GetDataBorders,
            format!(
                "<QueryMessage SourceId='{CUBE}'>{}</QueryMessage>",
                selection(CUBE, INDICATOR)
            ),
        ),
        (
            // The signal for "this selection has no data at all".
            "getdataborders_none.xml",
            Operation::GetDataBorders,
            format!(
                "<QueryMessage SourceId='{CUBE}'>{}</QueryMessage>",
                selection(CUBE, "99999999")
            ),
        ),
    ];

    for (name, operation, body) in cases {
        match client.call(operation, &body).await {
            Ok(response) => {
                let path = directory.join(name);
                std::fs::write(&path, &response).expect("write fixture");
                println!("{name:34} {} bytes", response.len());
                // The request is as much a fixture as the response: a parser
                // test that cannot see what was asked is testing half a
                // contract.
                let request_path = directory.join(name.replace(".xml", ".request.xml"));
                std::fs::write(&request_path, &body).expect("write request");
            }
            Err(e) => println!("{name:34} ERROR {e} (fixture left unchanged)"),
        }
    }

    println!("\nFixtures under {}", directory.display());
    if directory
        != recorder_destination::committed()
            .canonicalize()
            .unwrap_or_default()
    {
        println!(
            "The committed fixtures were not touched. Compare, then copy what should replace \
             them, or rerun with {}=1.",
            recorder_destination::OVERWRITE_VARIABLE
        );
    }
}
