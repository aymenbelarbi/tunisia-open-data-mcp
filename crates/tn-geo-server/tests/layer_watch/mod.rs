//! The weekly look at every layer and every grid, and what it can find (#761).
//!
//! `geo_live.rs` takes the look at the publishers, every Monday and by hand. `layer_checks.rs`
//! takes the same look at a local stand-in and shows each finding once.
//! `docs/06-runbooks/smoke-tests.md` says what to do about each.

#![allow(dead_code, unreachable_pub)]

use rmcp::handler::server::wrapper::Parameters;
use serde_json::json;
use tn_geo_server::GeoMcpServer;
use tn_geo_server::features::offline::{MOST_CHANGE_PERCENT, OLDEST_COPY_DAYS};
use tn_geo_server::features::watch::{Watched, count, watched};
use tn_mcp_common::{ToolErrorKind, ToolFailure};

use crate::grid_publishers::recording::{Compared, compared};

/// What came of the look at one layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// It is as it was when it was examined.
    Same(String),
    /// Its publisher did not answer, which says nothing about the layer.
    NoAnswer(String),
    /// Somebody has to look at it.
    Changed(String),
}

/// The look at one layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub layer: String,
    pub finding: Finding,
}

/// What a failure to read says about the layer. Nothing, when the site is out of service: it did
/// not answer, or its certificate has run out (`tn_http::HttpError::is_outage`).
pub fn failed(failure: &ToolFailure) -> Finding {
    let said = failure.message().to_owned();
    match failure.kind() {
        ToolErrorKind::PortalUnavailable => Finding::NoAnswer(said),
        _ if said.contains(" has run out: ") => Finding::NoAnswer(said),
        _ => Finding::Changed(said),
    }
}

/// Whether `found` records are about as many as there were. A list of events grows, so more of
/// them is no finding.
fn judged(expected: &Watched, found: usize) -> Finding {
    let was = expected.records;
    let moved = found.abs_diff(was) * 100 > was * MOST_CHANGE_PERCENT;
    if moved && !(expected.grows && found > was) {
        Finding::Changed(format!("{found} records, and it had {was}"))
    } else {
        Finding::Same(format!("{found} records, and it had {was}"))
    }
}

/// Each layer of places and zones, asked of its publisher.
pub async fn places(server: &GeoMcpServer) -> Vec<Look> {
    let mut looks = Vec::new();
    for expected in watched() {
        let finding = match count(server, expected.layer).await {
            Ok(found) => judged(&expected, found),
            Err(failure) => failed(&failure),
        };
        looks.push(Look {
            layer: expected.layer.to_owned(),
            finding,
        });
    }
    looks
}

/// The place at which every grid has a value: the study of an aquifer covers no other.
pub const PLACE: (&str, f64, f64) = ("Ras Jebel", 37.215, 10.12);

/// Each grid at one place, for the month or the year that was compared with another reader: the
/// number has to be the one of that day.
pub async fn grids(server: &GeoMcpServer) -> Vec<Look> {
    let compared = compared();
    let mut looks = Vec::new();
    for layer in tn_geo_server::grids::grid_ids() {
        let expected: Vec<&Compared> = compared
            .iter()
            .filter(|row| row.layer == layer && row.place == PLACE.0)
            .collect();
        looks.push(Look {
            layer: layer.to_owned(),
            finding: grid(server, layer, &expected).await,
        });
    }
    looks
}

async fn grid(server: &GeoMcpServer, layer: &str, expected: &[&Compared]) -> Finding {
    let Some(first) = expected.first() else {
        return Finding::Changed("it was never compared with another reader".to_owned());
    };
    let mut arguments = json!({ "layer": layer, "latitude": PLACE.1, "longitude": PLACE.2 });
    if !first.period.is_empty() {
        arguments["from"] = json!(first.period);
        arguments["to"] = json!(first.period);
    }
    let args = serde_json::from_value(arguments).expect("arguments");
    let answer = match server.read_grid_values(Parameters(args)).await {
        Ok(answer) => serde_json::to_value(answer.0).expect("json"),
        Err(failure) => return failed(&failure),
    };
    let values = answer["data"]["values"].as_array().expect("values");
    for row in expected {
        let value = values
            .iter()
            .find(|value| value["measure"] == row.measure.as_str());
        let Some(value) = value else {
            return Finding::Changed(format!("no {} any more", row.measure));
        };
        if value["absent"] == "not_read" {
            return Finding::NoAnswer(format!("{} was not read", row.measure));
        }
        if !row.is(value) {
            return Finding::Changed(format!(
                "{} is {}, and it was {}",
                row.measure,
                value.get("value").unwrap_or(&value["absent"]),
                row.theirs
            ));
        }
    }
    Finding::Same(format!("{} numbers, each as it was", expected.len()))
}

/// The dated copies that are older than a year at `now`, in seconds since 1970.
pub fn old_copies(now: u64) -> Vec<Look> {
    watched()
        .into_iter()
        .filter_map(|layer| {
            let days = now.saturating_sub(layer.copied_at?) / 86_400;
            (days > OLDEST_COPY_DAYS).then(|| Look {
                layer: layer.layer.to_owned(),
                finding: Finding::Changed(format!("its dated copy is {days} days old")),
            })
        })
        .collect()
}

/// The layers that the program says it reads from a publisher, as its list names them.
pub async fn listed(server: &GeoMcpServer) -> Vec<String> {
    let list = server
        .list_geographic_layers(Parameters(Default::default()))
        .await
        .expect("a list");
    let list = serde_json::to_value(list.0).expect("json");
    list["data"]["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .filter(|layer| layer["checked_on"].is_string())
        .map(|layer| layer["layer"].as_str().expect("an id").to_owned())
        .collect()
}
