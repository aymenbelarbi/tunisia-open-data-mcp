//! Revalidate the committed resource map against the live portal.
//!
//! Step 7 of `docs/06-runbooks/resource-map.md`: *"Revalidate when upstream schemas
//! drift."* The offline half runs in CI — `resource_map::tests` checks the map
//! against the recorded survey — but a recording cannot notice that the portal
//! changed after it was made. Only this can.
//!
//! Run it before a release, and whenever a culture tool starts returning
//! nothing:
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test resource_map_live -- --ignored --nocapture
//! ```
//!
//! Every failure names the file to edit and, when the resolver can tell, what
//! the column became.

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::CkanClient;
use tn_ckan_server::{PortalId, PortalProfile, ResourceMap, validate};

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn the_committed_map_still_matches_the_portal() {
    revalidate(
        ResourceMap::openculture().expect("the committed map parses"),
        PortalId::Openculture,
    )
    .await;
}

#[tokio::test]
#[ignore = "hits the live transport portal"]
async fn the_transport_map_still_matches_the_portal() {
    revalidate(
        ResourceMap::transport().expect("the committed map parses"),
        PortalId::Transport,
    )
    .await;
}

async fn revalidate(map: ResourceMap, portal: PortalId) {
    let profile = PortalProfile::of(portal);
    let client = match CkanClient::connect(profile.client_config().expect("config")).await {
        Ok(client) => client,
        Err(e) => {
            // Not a failure of the map. This portal returned 503 for several
            // minutes during the original survey and recovered on its own, so
            // treating unreachability as drift would cry wolf.
            println!("{portal} is not answering ({e}); cannot revalidate");
            return;
        }
    };

    let mut broken = Vec::new();

    for resource in &map.resources {
        // `datastore_search` with one row is the cheapest way to see a
        // resource's field list. Asking for zero rows returns no fields on
        // this CKAN version, which would look exactly like a vanished
        // resource.
        let live = match client.datastore_search(&resource.resource_id, 1, 0).await {
            Ok(page) => Some(
                page.fields
                    .iter()
                    .map(|f| f.id.clone())
                    .collect::<Vec<String>>(),
            ),
            Err(e) => {
                println!("  {} : fetch failed ({e})", resource.dataset);
                None
            }
        };

        let verdict = validate(resource, live.as_deref());
        let mark = if verdict.health.is_usable() {
            "ok  "
        } else {
            "DRIFT"
        };
        println!("{mark} {}", verdict.describe());

        if !verdict.health.is_usable() {
            broken.push(verdict);
        }
    }

    println!(
        "\n{} of {} intact",
        map.resources.len() - broken.len(),
        map.resources.len()
    );

    assert!(
        broken.is_empty(),
        "the resource map no longer matches the portal:\n{}",
        broken
            .iter()
            .map(|v| format!("  - {}", v.describe()))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn the_pinned_resources_still_hold_roughly_what_they_did() {
    // Row counts drift legitimately, so this reports rather than asserts —
    // except for the one case that is never legitimate: a resource that still
    // exists but has been emptied. That returns rows for nobody and would make
    // a tool answer "there are no monuments in Tunisia".
    let map = ResourceMap::openculture().expect("map");
    let profile = PortalProfile::of(PortalId::Openculture);
    let Ok(client) = CkanClient::connect(profile.client_config().expect("config")).await else {
        println!("openculture is not answering; cannot check row counts");
        return;
    };

    let mut emptied = Vec::new();
    for resource in &map.resources {
        // The open pages of this portal give no total, so the rows are read and counted. The
        // longest of these tables had 929 rows in January 2027.
        match client
            .datastore_search(&resource.resource_id, 1_000, 0)
            .await
        {
            Ok(page) => {
                let now = page.total.unwrap_or(page.records.len() as u64);
                let was = resource.rows_when_surveyed;
                let change = if was == 0 {
                    0.0
                } else {
                    (now as f64 - was as f64) / was as f64 * 100.0
                };
                println!(
                    "{:>6} -> {:>6} ({change:+.0}%)  {}",
                    was, now, resource.dataset
                );
                if now == 0 {
                    emptied.push(resource.dataset.clone());
                }
            }
            Err(e) => println!("     ?           {} ({e})", resource.dataset),
        }
    }

    assert!(
        emptied.is_empty(),
        "these resources still exist but hold no rows, which no tool can report honestly: {emptied:?}"
    );
}
