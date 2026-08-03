//! Telling "no data for this selection" from "this selection is nonsense".
//!
//! Issue #29 makes this a deliverable, and the spec makes it a requirement: an
//! observation tool must be able to say *which* of the two happened. A caller
//! who asked for the wrong years should be told to widen the window; a caller
//! who asked for an indicator that does not exist should be told that instead.
//! Returning "no data" for both is a wrong answer half the time.
//!
//! The portal makes this harder than it sounds — it answers `Success` for
//! requests it does not understand — so the question has to be settled by
//! probing rather than assumed.
//!
//! ```sh
//! cargo test -p tn-ins-client --features live-tests --test getdata_semantics -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ins_client::{InsClient, Operation};

const CUBE: &str = "C_NSO";
const INDICATOR: &str = "27523489"; // Superficie agricole utilisée totale (SAU)
const REGION: &str = "0"; // Tunisie
const DIM_INDICATORS: &str = "RDS_DICT_INDICATORS_NSO";
const DIM_REGIONS: &str = "RDS_DICT_REGIONS_NSO";

/// Data exists for 2000–2014, per `GetDataBorders`.
const IN_RANGE: (&str, &str) = ("2000", "2014");
const OUT_OF_RANGE: (&str, &str) = ("2020", "2024");

fn query(cube: &str, indicator: &str, period: Option<(&str, &str)>) -> String {
    let period = period.map_or_else(String::new, |(from, to)| {
        format!("<Period From='{from}' To='{to}' Frequency='Y|M'></Period>")
    });
    format!(
        "<QueryMessage SourceId='{cube}'>{period}<DataWhere>\
           <Dimension Id='{DIM_INDICATORS}'><Element>{indicator}</Element></Dimension>\
           <Dimension Id='{DIM_REGIONS}'><Element>{REGION}</Element></Dimension>\
         </DataWhere></QueryMessage>"
    )
}

fn summarise(response: &str) -> String {
    let state = response
        .split("State=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .or_else(|| {
            response
                .split("Status=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
        })
        .unwrap_or("(none)");
    let sets = response.matches("<Set ").count();
    format!("state={state:14} sets={sets:<4} {} bytes", response.len())
}

#[tokio::test]
#[ignore = "probes the live INS portal"]
async fn how_the_portal_says_no() {
    let client = InsClient::new().expect("client");
    if client.structure().await.is_err() {
        println!("portal not answering; aborting rather than hammering it");
        return;
    }

    let cases: Vec<(&str, String)> = vec![
        (
            "control: real everything, in range",
            query(CUBE, INDICATOR, Some(IN_RANGE)),
        ),
        (
            "period outside the data range",
            query(CUBE, INDICATOR, Some(OUT_OF_RANGE)),
        ),
        (
            "element id that does not exist",
            query(CUBE, "99999999", Some(IN_RANGE)),
        ),
        (
            "element id that is a grouping node, not a leaf",
            // Grouping nodes carry no observations of their own.
            query(CUBE, "1", Some(IN_RANGE)),
        ),
        (
            "cube id that does not exist",
            query("C_DOES_NOT_EXIST", INDICATOR, Some(IN_RANGE)),
        ),
        (
            "dimension id that does not exist",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='2000' To='2014' Frequency='Y|M'></Period>\
                   <DataWhere><Dimension Id='RDS_DICT_NOPE'><Element>{INDICATOR}</Element></Dimension>\
                   </DataWhere></QueryMessage>"
            ),
        ),
        (
            "no DataWhere at all",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='2000' To='2014' Frequency='Y|M'></Period></QueryMessage>"
            ),
        ),
    ];

    println!("--- GetData ---");
    for (label, body) in &cases {
        match client.call(Operation::GetData, body).await {
            Ok(response) => {
                println!("{label:46} {}", summarise(&response));
                if response.len() < 400 && response.len() > 120 {
                    println!("    {}", response.trim());
                }
            }
            Err(e) => println!("{label:46} ERROR {e}"),
        }
    }

    // Borders is the operation that can actually answer "does this selection
    // have any data at all", so its behaviour on the same cases decides whether
    // a tool can distinguish them without a second guess.
    println!("\n--- GetDataBorders on the same selections ---");
    for (label, _) in &cases {
        let body = match *label {
            "element id that does not exist" => query(CUBE, "99999999", None),
            "element id that is a grouping node, not a leaf" => query(CUBE, "1", None),
            "cube id that does not exist" => query("C_DOES_NOT_EXIST", INDICATOR, None),
            _ => query(CUBE, INDICATOR, None),
        };
        match client.call(Operation::GetDataBorders, &body).await {
            Ok(response) => {
                let start = response
                    .split("<Start>")
                    .nth(1)
                    .and_then(|s| s.split('<').next())
                    .unwrap_or("-");
                let finish = response
                    .split("<Finish>")
                    .nth(1)
                    .and_then(|s| s.split('<').next())
                    .unwrap_or("-");
                println!(
                    "{label:46} {} range={start}..{finish}",
                    summarise(&response)
                );
            }
            Err(e) => println!("{label:46} ERROR {e}"),
        }
    }

    // The spec makes attribution a hard invariant on every data-bearing
    // response, so whether GetData carries any is load-bearing rather than
    // curiosity: if it does not, attribution has to come from the dimension
    // metadata fetched beforehand.
    println!("\n--- Does GetData carry attribution? ---");
    if let Ok(response) = client
        .call(Operation::GetData, &query(CUBE, INDICATOR, Some(IN_RANGE)))
        .await
    {
        for marker in ["SOURCES", "METHODOLOGY", "UNIT", "TIMESTAMP", "COMMENT"] {
            println!("  {marker:14} {}", response.contains(marker));
        }
    }
}
