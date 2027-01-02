//! Read every grid of the table at the test points, or one at a given point, and print what
//! came back (#756, #757).
//!
//! ```sh
//! cargo run --release -p tn-geo-server --example grid_values                    # all of them
//! cargo run --release -p tn-geo-server --example grid_values -- rainfall 36.8 10.18 2025 2026
//! cargo run --release -p tn-geo-server --example grid_values -- cases fixtures/geo/use-cases.json
//! ```
//!
//! The last one reads every grid that the plans for the questions of that file name, which is how
//! the recordings of the five use cases are made.
//!
//! One line for each value, as JSON: the layer, the point, the measure, the month or year, the
//! value or why there is none, and the address it is from. `scripts/check-grids.py` reads the same
//! cells with another reader and compares. A line that begins with `#` gives the time that one
//! question took.
//!
//! `VIA=http://127.0.0.1:9000` sends every request there instead of to the publishers, which is
//! how the answers that the tests use are recorded: see `fixtures/geo/README.md`.

use std::time::Instant;

use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tn_geo_server::GeoMcpServer;
use tn_geo_server::grids::{ReadGridArgs, TEST_POINTS, grid_ids};

async fn ask(server: &GeoMcpServer, place: &str, arguments: Value) -> anyhow::Result<()> {
    let args: ReadGridArgs = serde_json::from_value(arguments.clone())?;
    let started = Instant::now();
    let answer = server.read_grid_values(Parameters(args)).await;
    let took = started.elapsed().as_millis();
    let layer = arguments.get("layer").cloned().unwrap_or_default();
    match answer {
        Err(failure) => println!("# {layer} at {place}: {} ({took} ms)", failure.message()),
        Ok(answer) => {
            let answer = serde_json::to_value(answer.0)?;
            let values = answer.pointer("/data/values").and_then(Value::as_array);
            for value in values.into_iter().flatten() {
                let mut line = json!({
                    "layer": layer,
                    "place": place,
                    "latitude": arguments.get("latitude"),
                    "longitude": arguments.get("longitude"),
                });
                if let (Some(line), Some(value)) = (line.as_object_mut(), value.as_object()) {
                    line.extend(value.clone());
                }
                println!("{line}");
            }
            println!("# {layer} at {place}: {took} ms");
        }
    }
    Ok(())
}

/// Read every grid that a plan for one of the questions in `file` names.
async fn use_cases(server: &GeoMcpServer, file: &str) -> anyhow::Result<()> {
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(file)?)?;
    for case in cases {
        let arguments = case.get("arguments").cloned().unwrap_or_default();
        let args = serde_json::from_value(arguments)?;
        let plan = server.find_geographic_sources(Parameters(args)).await;
        let plan = serde_json::to_value(plan.map_err(|failure| anyhow::anyhow!("{failure}"))?.0)?;
        let steps = plan
            .pointer("/data/plans/0/steps")
            .and_then(Value::as_array);
        for call in steps
            .into_iter()
            .flatten()
            .filter_map(|step| step.get("call"))
        {
            if call.get("tool").and_then(Value::as_str) == Some("read_grid_values") {
                let name = case.get("case").and_then(Value::as_str).unwrap_or("?");
                ask(
                    server,
                    name,
                    call.get("arguments").cloned().unwrap_or_default(),
                )
                .await?;
            }
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let server = match std::env::var("VIA") {
        Ok(address) => {
            GeoMcpServer::over(address.parse()?, std::sync::Arc::new(tn_cache::SystemClock))
        }
        Err(_) => GeoMcpServer::new(),
    };
    let asked: Vec<String> = std::env::args().skip(1).collect();
    if let [cases, file] = asked.as_slice()
        && cases == "cases"
    {
        return use_cases(&server, file).await;
    }
    if let [layer, latitude, longitude, times @ ..] = asked.as_slice() {
        let arguments = json!({
            "layer": layer,
            "latitude": latitude.parse::<f64>()?,
            "longitude": longitude.parse::<f64>()?,
            "from": times.first(),
            "to": times.get(1),
        });
        return ask(&server, "the point", arguments).await;
    }
    for layer in grid_ids() {
        if asked.first().is_some_and(|only| only != layer) {
            continue;
        }
        for (place, latitude, longitude) in TEST_POINTS {
            let arguments = json!({ "layer": layer, "latitude": latitude, "longitude": longitude });
            ask(&server, place, arguments).await?;
        }
    }
    Ok(())
}
