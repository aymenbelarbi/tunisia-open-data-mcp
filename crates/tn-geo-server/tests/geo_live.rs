//! Every layer and every grid of `tn-geo-mcp`, asked of its publisher (#761).
//!
//! The offline tests read recorded answers, so they cannot see that a publisher renamed a column,
//! moved a file or emptied a layer. This does, every Monday from
//! `.github/workflows/portal-drift.yml`, and by hand:
//!
//! ```sh
//! cargo test -p tn-geo-server --features live-tests --test geo_live -- --ignored --nocapture
//! ```
//!
//! A layer of places is read whole, as the tool reads it, and its records are counted. A grid is
//! asked for one cell, whose number has to be the one that another reader found. A publisher
//! that does not answer is a skip. Anything else that is not as it was fails the test, and
//! `docs/06-runbooks/smoke-tests.md` says what to do.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::indexing_slicing
)]

mod grid_publishers;
mod layer_watch;
mod map_services;

use layer_watch::{Finding, Look, grids, old_copies, places};
use tn_geo_server::GeoMcpServer;

/// Print each look, and fail when somebody has to act on one.
fn reported(looks: &[Look]) {
    let mut act = Vec::new();
    for Look { layer, finding } in looks {
        match finding {
            Finding::Same(said) => println!("same: {layer}: {said}"),
            Finding::NoAnswer(said) => println!("skip: {layer}: {said}"),
            Finding::Changed(said) => act.push(format!("{layer}: {said}")),
        }
    }
    assert!(
        act.is_empty(),
        "somebody has to look at:\n{}",
        act.join("\n")
    );
}

#[tokio::test]
#[ignore = "asks the publisher of each layer of places for the whole layer"]
async fn each_layer_of_places_still_has_its_records() {
    reported(&places(&GeoMcpServer::new()).await);
}

#[tokio::test]
#[ignore = "asks the publisher of each grid for one cell"]
async fn each_grid_still_has_the_number_it_had() {
    reported(&grids(&GeoMcpServer::new()).await);
}

/// Needs no network. It is here because its answer changes with the day.
#[test]
#[ignore = "depends on the day it is run"]
fn no_dated_copy_is_older_than_a_year() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock after 1970");
    reported(&old_copies(now.as_secs()));
}
