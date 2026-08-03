//! Hunting the `GetData` request schema, politely.
//!
//! The response root is `<Series State="…"/>`. A body that is not a
//! `QueryMessage` returns `IncorrectRequest`; any `QueryMessage` returns
//! `Success` — with an empty `Series` — regardless of what the selection
//! contains. So the server ignores unrecognised children rather than rejecting
//! them, and a wrong schema is indistinguishable from no data. The only signal
//! is a **non-empty** response.
//!
//! Every request goes through [`InsClient`], so it is rate limited and backed
//! off. That is not politeness for its own sake: roughly fifteen unthrottled
//! `curl` probes during reconnaissance took this portal from one-second
//! responses to timing out on every operation, and it needed minutes to
//! recover. See `RECON-2026-08.md` §5.6.
//!
//! ```sh
//! cargo test -p tn-ins-client --features live-tests --test getdata_schema -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ins_client::{InsClient, Operation};

/// A real leaf indicator and a real region, from the recorded dimensions.
const INDICATOR: &str = "27523489"; // Superficie agricole utilisée totale (SAU)
const REGION: &str = "0"; // Tunisie
const CUBE: &str = "C_NSO";

/// Candidate request bodies, newest idea first.
fn candidates() -> Vec<(&'static str, String)> {
    vec![
        // The shape the original spec proposed, and the one shape the earlier
        // curl round never tried.
        (
            "spec: Period + DataWhere",
            format!(
                "<QueryMessage><SourceId>{CUBE}</SourceId>\
                 <Period From='2015' To='2020' Frequency='Y'></Period>\
                 <DataWhere>\
                 <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element>{INDICATOR}</Element></Dimension>\
                 <Dimension Id='RDS_DICT_REGIONS_NSO'><Element>{REGION}</Element></Dimension>\
                 </DataWhere></QueryMessage>"
            ),
        ),
        // Same, with the ids as attributes on QueryMessage as the spec wrote it.
        (
            "spec: attribute SourceId",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                 <Period From='2015' To='2020' Frequency='Y'></Period>\
                 <DataWhere>\
                 <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element>{INDICATOR}</Element></Dimension>\
                 </DataWhere></QueryMessage>"
            ),
        ),
        // DataWhere without a period, in case the period is the part that fails.
        (
            "DataWhere only",
            format!(
                "<QueryMessage><SourceId>{CUBE}</SourceId><DataWhere>\
                 <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element>{INDICATOR}</Element></Dimension>\
                 </DataWhere></QueryMessage>"
            ),
        ),
        // Element as an attribute rather than text.
        (
            "DataWhere, Element@Key",
            format!(
                "<QueryMessage><SourceId>{CUBE}</SourceId><DataWhere>\
                 <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element Key='{INDICATOR}'/></Dimension>\
                 </DataWhere></QueryMessage>"
            ),
        ),
    ]
}

#[tokio::test]
#[ignore = "probes the live INS portal; slow and rate limited by design"]
async fn hunt_for_a_non_empty_series() {
    let client = InsClient::new().expect("client");

    // Sanity first: if GetStructure is not answering, nothing below means
    // anything, and hammering a struggling portal is what caused the last
    // outage.
    match client.structure().await {
        Ok(cat) => println!("portal is up: {} cubes\n", cat.cubes.len()),
        Err(e) => {
            println!("portal not answering ({e}); aborting rather than hammering it");
            return;
        }
    }

    let mut found = Vec::new();
    for (label, body) in candidates() {
        match client.call(Operation::GetData, &body).await {
            Ok(response) => {
                let empty = response.contains("<Series") && response.len() < 100;
                let state = response
                    .split("State=\"")
                    .nth(1)
                    .and_then(|s| s.split('"').next())
                    .unwrap_or("?");
                println!(
                    "{label:28} state={state:16} {} bytes {}",
                    response.len(),
                    if empty { "(empty)" } else { "<<< NON-EMPTY" }
                );
                if !empty {
                    println!("   {}", response.chars().take(600).collect::<String>());
                    found.push(label);
                }
            }
            Err(e) => println!("{label:28} ERROR {e}"),
        }
    }

    if found.is_empty() {
        println!(
            "\nNo candidate produced data. Record the attempt in RECON §5.5 rather than \
             leaving the next reader to repeat it."
        );
    } else {
        println!("\nSchemas that returned data: {found:?}");
    }
}
