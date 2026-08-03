//! Mapping `GetData`, using the portal's own documented request schema.
//!
//! # Where the schema came from
//!
//! Not from guessing. Eight rounds of that produced nothing, because the server
//! answers `Success` with an empty `<Series/>` for *any* `QueryMessage` — it
//! ignores unrecognised children rather than rejecting them, so a wrong schema
//! and an empty result are indistinguishable.
//!
//! The portal documents the API itself, at `http://dataportal.ins.tn/en/Api`,
//! and the 79-page user guide points at that page. Its `Samples` block carries a
//! worked request for each of the four operations. Issue #29 said to read the
//! guide *before* reverse-engineering; that was the right instruction, and doing
//! it turned an open-ended hunt into a transcription.
//!
//! # Why `GetDataBorders` runs first
//!
//! It reports the period a selection actually has data for. Asking `GetData`
//! for a window chosen by guesswork would produce an empty `Series` that looks
//! exactly like a wrong schema — reintroducing the ambiguity that made the
//! first eight rounds useless.
//!
//! # Politeness
//!
//! Every request goes through [`InsClient`], so it is rate limited and backed
//! off. Roughly fifteen unthrottled `curl` probes during reconnaissance took
//! this portal from one-second responses to timing out on every operation. See
//! `RECON-2026-08.md` §5.6.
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
const DIM_INDICATORS: &str = "RDS_DICT_INDICATORS_NSO";
const DIM_REGIONS: &str = "RDS_DICT_REGIONS_NSO";

/// Where recorded responses go, for turning into fixtures.
fn scratch() -> std::path::PathBuf {
    let directory = std::env::temp_dir().join("ins-getdata");
    std::fs::create_dir_all(&directory).expect("scratch directory");
    directory
}

fn record(name: &str, body: &str) {
    let path = scratch().join(name);
    std::fs::write(&path, body).expect("write");
    println!("    recorded {} ({} bytes)", path.display(), body.len());
}

/// `<Series State="…">` — the status the portal reports.
fn state_of(response: &str) -> &str {
    response
        .split("State=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap_or("?")
}

/// The documented `DataWhere` block for one selection.
fn data_where() -> String {
    format!(
        "<DataWhere>\
           <Dimension Id='{DIM_INDICATORS}'><Element>{INDICATOR}</Element></Dimension>\
           <Dimension Id='{DIM_REGIONS}'><Element>{REGION}</Element></Dimension>\
         </DataWhere>"
    )
}

#[tokio::test]
#[ignore = "probes the live INS portal; slow and rate limited by design"]
async fn map_getdata_from_the_documented_schema() {
    let client = InsClient::new().expect("client");

    // Sanity first: if GetStructure is not answering, nothing below means
    // anything, and hammering a struggling portal is what caused the last
    // outage.
    match client.structure().await {
        Ok(catalogue) => println!("portal is up: {} cubes\n", catalogue.cubes.len()),
        Err(e) => {
            println!("portal not answering ({e}); aborting rather than hammering it");
            return;
        }
    }

    // ---- 1. GetDataBorders, to learn the real period ----------------------
    //
    // Documented shape: SourceId as an attribute, DataWhere with one Dimension
    // per axis. No Period — that is what this operation reports.
    let borders_request = format!(
        "<QueryMessage SourceId='{CUBE}'>{}</QueryMessage>",
        data_where()
    );
    println!("GetDataBorders");
    let borders = match client
        .call(Operation::GetDataBorders, &borders_request)
        .await
    {
        Ok(response) => {
            println!("    state={} {} bytes", state_of(&response), response.len());
            println!("    {}", response.chars().take(900).collect::<String>());
            record("getdataborders.xml", &response);
            response
        }
        Err(e) => {
            println!("    ERROR {e}");
            String::new()
        }
    };

    // ---- 2. GetData, over a period the borders justify --------------------
    //
    // If borders reported nothing usable, fall back to a wide annual window —
    // still better than a narrow guess, and the result is labelled as such.
    let (from, to, frequency) = period_from(&borders).unwrap_or_else(|| {
        println!("\n(no period parsed from borders; using a wide annual window)");
        ("2000".to_owned(), "2024".to_owned(), "Y".to_owned())
    });

    let requests = vec![
        (
            "documented: Period + DataWhere",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='{from}' To='{to}' Frequency='{frequency}'></Period>\
                   {}\
                 </QueryMessage>",
                data_where()
            ),
        ),
        // The documented sample writes `Frequency='Y|M'` — a mask, not one
        // value. Worth trying, because a cube whose data is monthly would
        // return nothing for `Y` alone and look like a schema failure again.
        (
            "documented: Frequency mask Y|M",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='{from}' To='{to}' Frequency='Y|M'></Period>\
                   {}\
                 </QueryMessage>",
                data_where()
            ),
        ),
        // Indicator only. If the region element is wrong, constraining on it
        // yields an empty result that would be misread as a broken schema.
        (
            "documented: indicator only",
            format!(
                "<QueryMessage SourceId='{CUBE}'>\
                   <Period From='{from}' To='{to}' Frequency='Y|M'></Period>\
                   <DataWhere>\
                     <Dimension Id='{DIM_INDICATORS}'><Element>{INDICATOR}</Element></Dimension>\
                   </DataWhere>\
                 </QueryMessage>"
            ),
        ),
        // No Period at all. The documented sample always has one, but the
        // element is a filter and its absence may mean "everything".
        (
            "documented: no Period",
            format!(
                "<QueryMessage SourceId='{CUBE}'>{}</QueryMessage>",
                data_where()
            ),
        ),
    ];

    let mut found = Vec::new();
    for (label, body) in requests {
        println!("\n{label}");
        match client.call(Operation::GetData, &body).await {
            Ok(response) => {
                // Empty means a bare `<Series State="Success"/>`. The length
                // test is crude but the portal gives no better signal — and it
                // is the same test that reported nothing for eight rounds, so
                // a change here is real.
                let empty = response.len() < 100;
                println!(
                    "    state={} {} bytes {}",
                    state_of(&response),
                    response.len(),
                    if empty { "(empty)" } else { "<<< NON-EMPTY" }
                );
                if !empty {
                    println!("    {}", response.chars().take(1200).collect::<String>());
                    record(
                        &format!("getdata-{}.xml", label.replace([' ', ':', '|'], "-")),
                        &response,
                    );
                    found.push(label);
                }
            }
            Err(e) => println!("    ERROR {e}"),
        }
    }

    println!("\n{}", "-".repeat(60));
    if found.is_empty() {
        println!(
            "No candidate produced data, even from the documented schema. \
             Record it in RECON §5.5 rather than leaving the next reader to repeat it."
        );
    } else {
        println!("Schemas that returned data: {found:?}");
        println!("Recorded responses are under {}", scratch().display());
    }
}

/// Pull a usable `(from, to, frequency)` out of a `GetDataBorders` response.
///
/// Best effort and deliberately forgiving: the point is to avoid asking for an
/// empty window, not to parse the borders format correctly before it has been
/// seen. Whatever it returns is printed, so a wrong guess here is visible
/// rather than silent.
fn period_from(borders: &str) -> Option<(String, String, String)> {
    let attribute = |name: &str| {
        borders
            .split(&format!("{name}=\""))
            .nth(1)
            .and_then(|s| s.split('"').next())
            .map(str::to_owned)
            .filter(|v| !v.is_empty())
    };

    let from = attribute("From").or_else(|| attribute("StartDate"))?;
    let to = attribute("To").or_else(|| attribute("EndDate"))?;
    let frequency = attribute("Frequency").unwrap_or_else(|| "Y|M".to_owned());
    println!("\n    parsed period from borders: {from} .. {to} ({frequency})");
    Some((from, to, frequency))
}
