//! What the weekly look at the publishers finds, shown on a local stand-in (#761).
//!
//! `geo_live.rs` takes the same look at the publishers themselves.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod grid_publishers;
mod layer_watch;
mod map_services;

use std::collections::BTreeSet;

use grid_publishers::GridPublishers;
use layer_watch::{Finding, Look, failed, grids, listed, old_copies, places};
use map_services::{MapServices, NOON, recorded, request};
use tn_geo_server::features::watch::watched;
use tn_http::HttpError;
use tn_mcp_common::ToolFailure;

/// The most requests a look sends when every publisher answers at once: for the places, and for
/// the grids. `docs/06-runbooks/smoke-tests.md` states both.
const MOST_REQUESTS: (usize, usize) = (27, 71);

/// The path and the length of the file of the coast, as the table of layers has them.
const COAST: (&str, u64) = (
    "/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg",
    2_263_437_312,
);
const GEOPACKAGE: &[u8] = b"SQLite format 3\0";

fn of<'a>(looks: &'a [Look], layer: &str) -> &'a Finding {
    let look = looks.iter().find(|look| look.layer == layer);
    &look
        .unwrap_or_else(|| panic!("{layer} was not looked at"))
        .finding
}

/// Every layer and grid that the program reads from a publisher is looked at, and nothing else
/// is. An entry that is added to a table without a check fails here.
#[tokio::test]
async fn every_layer_that_is_read_from_a_publisher_is_looked_at() {
    let (server, _) = MapServices::start().server();
    let looked_at: BTreeSet<String> = watched()
        .iter()
        .map(|layer| layer.layer.to_owned())
        .chain(tn_geo_server::grids::grid_ids().map(str::to_owned))
        .collect();
    let listed: BTreeSet<String> = listed(&server).await.into_iter().collect();
    assert_eq!(looked_at, listed);
}

/// The recorded bytes of each grid give the number that another reader has, so the look at the
/// publishers compares like with like. A grid that was never compared is a finding.
#[tokio::test]
async fn a_grid_is_compared_with_the_number_of_another_reader() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    for look in grids(&server).await {
        assert!(matches!(look.finding, Finding::Same(_)), "{look:?}");
    }
    assert!(publishers.asked().len() <= MOST_REQUESTS.1);

    // One publisher is silent. The others are as they were.
    let publishers = GridPublishers::start();
    publishers.silence("chirps_global_month_data");
    let (server, _) = publishers.server();
    let looks = grids(&server).await;
    assert!(matches!(of(&looks, "rainfall"), Finding::NoAnswer(_)));
    assert!(matches!(of(&looks, "elevation"), Finding::Same(_)));
}

/// A layer that lost records, one whose columns changed, one that is silent and one whose large
/// file was replaced: four different findings. A dated copy covers none of them up.
#[tokio::test]
async fn each_finding_about_a_layer_is_told_apart() {
    let services = MapServices::start();
    let (server, _) = services.server();
    services.put_head(COAST.0, GEOPACKAGE, COAST.1);
    services.silence("hill-lakes", 1);
    services.silence("libraries", 1);
    let quarters = recorded("sousse-quarters-1.json").expect("a recording");
    let renamed = String::from_utf8(quarters)
        .unwrap()
        .replace("Quartier_F", "Quartier_X");
    services.put(&request("sousse-quarters", 1), renamed.as_bytes());

    let looks = places(&server).await;
    assert!(services.asked().len() <= MOST_REQUESTS.0);
    assert!(
        matches!(of(&looks, "rainfall-stations"), Finding::Same(_)),
        "{looks:?}"
    );
    assert!(
        matches!(of(&looks, "shoreline-change"), Finding::Same(_)),
        "{looks:?}"
    );
    // The recording of the streets is a part of them.
    let Finding::Changed(said) = of(&looks, "sousse-streets") else {
        panic!("{looks:?}")
    };
    assert!(said.contains("records, and it had 3490"), "{said}");
    let Finding::Changed(said) = of(&looks, "sousse-quarters") else {
        panic!("{looks:?}")
    };
    assert!(said.contains("Quartier_F"), "{said}");
    // Both have a dated copy, which answers a caller and does not answer this look.
    for silent in ["hill-lakes", "libraries"] {
        assert!(
            matches!(of(&looks, silent), Finding::NoAnswer(_)),
            "{looks:?}"
        );
    }

    services.put_head(COAST.0, GEOPACKAGE, COAST.1 + 1);
    let Finding::Changed(said) = of(&places(&server).await, "shoreline-change").clone() else {
        panic!("another file was not noticed")
    };
    assert!(said.contains("2263437313 bytes"), "{said}");
}

/// A site whose certificate has run out is out of service, like one that is silent. A certificate
/// that is refused for another reason is for somebody to look at.
#[test]
fn a_certificate_that_ran_out_says_nothing_about_the_layer() {
    let host = "catalog.agridata.tn".to_owned();
    let ran_out = ToolFailure::from(HttpError::CertificateExpired {
        host: host.clone(),
        detail: "invalid peer certificate: certificate expired".to_owned(),
    });
    assert!(matches!(failed(&ran_out), Finding::NoAnswer(_)));
    let refused = ToolFailure::from(HttpError::CertificateRejected {
        host,
        detail: "invalid peer certificate: UnknownIssuer".to_owned(),
    });
    assert!(matches!(failed(&refused), Finding::Changed(_)));
}

/// The runbook tells whoever runs the look what it costs the publishers.
#[test]
fn the_runbook_states_the_requests_of_each_look() {
    let runbook = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/06-runbooks/smoke-tests.md"),
    )
    .expect("the runbook");
    let (places, grids) = MOST_REQUESTS;
    for stated in [
        format!("at most {places} requests"),
        format!("at most {grids} requests"),
    ] {
        assert!(runbook.contains(&stated), "{stated}");
    }
}

/// A dated copy is reported from the day after it is a year old, and not before.
#[test]
fn a_copy_that_is_a_year_old_is_reported() {
    assert_eq!(old_copies(NOON), []);
    let in_two_years = old_copies(NOON + 2 * 366 * 86_400);
    let copied = watched()
        .iter()
        .filter(|layer| layer.copied_at.is_some())
        .count();
    assert!(copied >= 6);
    assert_eq!(in_two_years.len(), copied);
}
