//! The culture tools, end to end against the live portal.
//!
//! The unit tests prove each piece: the distance formula, the row mapper, the
//! coordinate bounds. None of them proves the pinned column names are still
//! what the portal sends, or that a real row survives the whole path from
//! `datastore_search` to a placed point. Only this does.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test culture_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_server::{FindArgs, PortalId};

mod common;

use common::TUNIS;

fn args() -> FindArgs {
    FindArgs {
        offset: None,
        query: None,
        near_latitude: None,
        near_longitude: None,
        within_km: None,
        limit: Some(200),
    }
}

/// How many rows each pinned resource actually contributes.
///
/// Diagnostic, and it earns its place: an earlier version of this file counted
/// rows with its *own* copy of the mapping logic, so it agreed with itself and
/// told me nothing. It now goes through the real tool, which is the only thing
/// worth measuring.
#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn account_for_what_each_resource_contributes() {
    let Some(client) = common::client(PortalId::Openculture).await else {
        return;
    };
    let map = tn_ckan_server::ResourceMap::openculture().expect("map");

    for collection in ["sites", "events"] {
        let envelope = tn_ckan_server::find_cultural(
            &client,
            collection,
            &FindArgs {
                limit: Some(200),
                ..args()
            },
            &tn_ckan_server::listing_cache(),
        )
        .await
        .expect("find");

        println!("=== {collection}: {} rows mapped", envelope.data.matched);
        for resource in map.collection(collection) {
            let mapped = envelope
                .data
                .places
                .iter()
                .filter(|p| p.source_dataset == resource.dataset)
                .count();
            println!(
                "  {:<52} {:>4} of {:>4} surveyed",
                resource.dataset.chars().take(52).collect::<String>(),
                mapped,
                resource.rows_when_surveyed
            );
        }
    }
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn sites_come_back_named_and_placed() {
    let Some(client) = common::client(PortalId::Openculture).await else {
        return;
    };

    let envelope =
        tn_ckan_server::find_cultural(&client, "sites", &args(), &tn_ckan_server::listing_cache())
            .await
            .expect("sites");
    let found = &envelope.data;

    println!(
        "sites: {} matched from {:?}",
        found.matched, found.resources_read
    );
    for place in found.places.iter().take(5) {
        println!(
            "  {:<44} ({:.4}, {:.4})  {}",
            place.name.chars().take(44).collect::<String>(),
            place.latitude,
            place.longitude,
            place.source_dataset
        );
    }

    assert!(
        found.resources_unavailable.is_empty(),
        "a pinned resource failed: {:?}",
        found.resources_unavailable
    );
    assert_eq!(found.resources_read.len(), 5, "all five sites resources");
    // Measured: 1,210 of the 1,452 pinned rows map. The first version of this
    // assertion guessed 500 and passed at 281, because 929 monuments were being
    // dropped for storing their coordinates as degrees-minutes-seconds. The
    // number is now the one the portal actually yields, with a margin for
    // legitimate churn.
    assert!(
        found.matched > 1_100,
        "expected ~1,210 of the 1,452 pinned rows to map, got {}",
        found.matched
    );

    // Every row is inside Tunisia, because the mapper rejects anything else.
    for place in &found.places {
        let inside = tn_geo::Coordinate::new(tn_geo::Degrees {
            latitude: place.latitude,
            longitude: place.longitude,
        })
        .is_ok_and(|point| tn_geo::TUNISIA.contains(point));
        assert!(inside, "{} is outside Tunisia", place.name);
        assert!(!place.name.trim().is_empty());
        assert!(!place.source_dataset.is_empty(), "a row without its source");
    }
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn events_come_back_from_every_pinned_resource() {
    let Some(client) = common::client(PortalId::Openculture).await else {
        return;
    };

    let envelope =
        tn_ckan_server::find_cultural(&client, "events", &args(), &tn_ckan_server::listing_cache())
            .await
            .expect("events");
    let found = &envelope.data;

    println!("events: {} matched", found.matched);
    for place in found.places.iter().take(8) {
        println!(
            "  {:<40} {:<22} {}",
            place.name.chars().take(40).collect::<String>(),
            place
                .venue
                .as_deref()
                .unwrap_or("-")
                .chars()
                .take(22)
                .collect::<String>(),
            place.source_dataset
        );
    }

    assert!(
        found.resources_unavailable.is_empty(),
        "{:?}",
        found.resources_unavailable
    );
    assert_eq!(found.resources_read.len(), 4, "all four event resources");
    assert!(found.matched >= 50, "got {}", found.matched);

    // The Tozeur resource is keyed entirely in Arabic. If the map's `المهرجان`
    // stopped matching, its rows would vanish and the total would still look
    // plausible — so check that dataset specifically.
    assert!(
        found
            .places
            .iter()
            .any(|p| p.source_dataset.contains("tozeur")),
        "the Arabic-keyed Tozeur resource contributed nothing"
    );
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn a_radius_search_returns_only_what_is_inside_it() {
    let Some(client) = common::client(PortalId::Openculture).await else {
        return;
    };

    let near_tunis = FindArgs {
        near_latitude: Some(TUNIS.0),
        near_longitude: Some(TUNIS.1),
        within_km: Some(30.0),
        ..args()
    };

    let envelope = tn_ckan_server::find_cultural(
        &client,
        "sites",
        &near_tunis,
        &tn_ckan_server::listing_cache(),
    )
    .await
    .expect("radius search");
    let found = &envelope.data;

    println!("{} sites within 30 km of Tunis", found.matched);
    for place in found.places.iter().take(8) {
        println!(
            "  {:>6.1} km  {}",
            place.distance_km.unwrap_or(-1.0),
            place.name.chars().take(50).collect::<String>()
        );
    }

    assert!(
        found.matched > 0,
        "Tunis should have cultural sites near it"
    );
    for place in &found.places {
        let distance = place.distance_km.expect("a radius search reports distance");
        assert!(distance <= 30.0, "{} is {distance} km away", place.name);
    }

    // Nearest first, so a caller taking the head of the list gets the closest.
    let distances: Vec<f64> = found.places.iter().filter_map(|p| p.distance_km).collect();
    assert!(distances.is_sorted(), "results are not ordered by distance");

    // And a radius returns fewer than the whole country.
    let everywhere =
        tn_ckan_server::find_cultural(&client, "sites", &args(), &tn_ckan_server::listing_cache())
            .await
            .expect("unfiltered");
    assert!(
        found.matched < everywhere.data.matched,
        "a 30 km radius returned as much as the whole country"
    );
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn a_name_search_narrows_the_result() {
    let Some(client) = common::client(PortalId::Openculture).await else {
        return;
    };

    let bardo = FindArgs {
        query: Some("musee".to_owned()),
        ..args()
    };
    let envelope =
        tn_ckan_server::find_cultural(&client, "sites", &bardo, &tn_ckan_server::listing_cache())
            .await
            .expect("name search");

    println!("{} sites matching `musee`", envelope.data.matched);
    for place in envelope.data.places.iter().take(5) {
        println!("  {}", place.name);
    }

    // Accent-insensitive: the portal writes `Musée`, the caller typed `musee`.
    for place in &envelope.data.places {
        let folded: String = place
            .name
            .chars()
            .map(|c| match c {
                'é' | 'è' | 'ê' => 'e',
                c => c.to_ascii_lowercase(),
            })
            .collect();
        assert!(folded.contains("musee"), "{} does not match", place.name);
    }
}
