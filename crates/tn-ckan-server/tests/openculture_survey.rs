//! What is actually in the culture portal, and what are its columns really called?
//!
//! Issue #28 asks for `findculturalinstitutions` and `findculturalevents`, and
//! is explicit about how not to build them: *"Never guess field names in
//! production code — and given the family has already seen one table with a
//! malformed header, validate the mapping against a live schema fetch before
//! trusting it."*
//!
//! So this runs first. It surveys the portal, prints every candidate dataset
//! with its resources and their real DataStore field lists, and the mapping in
//! `resources.toml` is written from the output rather than from the spec's
//! expectations. Twice in this project a spec's field names turned out to be
//! wrong, and once a header row had been consumed into a column name.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test openculture_survey -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::{CkanClient, SearchQuery};
use tn_ckan_server::{PortalId, PortalProfile};

/// The terms reconnaissance confirmed return results, with the counts it saw.
/// A term that now returns far fewer is itself a finding.
const TERMS: &[(&str, usize)] = &[
    ("festival", 52),
    ("patrimoine", 45),
    ("bibliotheque", 30),
    ("musee", 18),
];

async fn client() -> Option<CkanClient> {
    let profile = PortalProfile::of(PortalId::Openculture);
    let config = profile.client_config().expect("config");
    match CkanClient::connect(config).await {
        Ok(client) => Some(client),
        Err(e) => {
            println!("openculture is not answering ({e}); nothing below can run");
            None
        }
    }
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn survey_the_portal() {
    let Some(client) = client().await else { return };

    for (term, expected) in TERMS {
        let result = client
            .package_search(&SearchQuery {
                q: Some((*term).to_owned()),
                rows: 5,
                ..SearchQuery::default()
            })
            .await;

        match result {
            Ok(found) => {
                println!(
                    "\n=== q={term}  {} results (recon saw {expected}) ===",
                    found.count
                );
                for package in found.results.iter().take(5) {
                    let queryable = package
                        .resources
                        .iter()
                        .filter(|r| r.datastore_active)
                        .count();
                    println!(
                        "  {:<52} {} resources, {queryable} queryable",
                        package.name,
                        package.resources.len()
                    );
                    for resource in &package.resources {
                        println!(
                            "      [{}] {} {}",
                            resource.format.as_deref().unwrap_or("?"),
                            if resource.datastore_active {
                                "DATASTORE"
                            } else {
                                "file     "
                            },
                            resource.name.as_deref().unwrap_or("(unnamed)")
                        );
                    }
                }
            }
            Err(e) => println!("\n=== q={term}  FAILED {e}"),
        }
    }
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn print_real_column_names_of_every_queryable_resource() {
    // The part that matters. A `resources.toml` written from dataset titles
    // would compile and fail on first contact; only the DataStore's own field
    // list is evidence.
    let Some(client) = client().await else { return };

    let mut seen = 0_usize;
    for (term, _) in TERMS {
        let Ok(found) = client
            .package_search(&SearchQuery {
                q: Some((*term).to_owned()),
                rows: 20,
                ..SearchQuery::default()
            })
            .await
        else {
            continue;
        };

        for package in &found.results {
            for resource in &package.resources {
                if !resource.datastore_active {
                    continue;
                }
                seen += 1;
                println!("\n--- {} / {}", package.name, resource.id);
                println!("    title: {}", package.title);
                println!("    resource: {}", resource.name.as_deref().unwrap_or("?"));

                match client.datastore_search(&resource.id, 1, 0).await {
                    Ok(page) => {
                        let fields: Vec<String> = page
                            .fields
                            .iter()
                            .map(|f| format!("{}:{}", f.id, f.field_type))
                            .collect();
                        println!("    rows: {:?}", page.total);
                        println!("    fields: {}", fields.join(", "));
                    }
                    Err(e) => println!("    schema fetch FAILED: {e}"),
                }
            }
        }
    }

    println!("\n{seen} queryable resources surveyed");
    if seen == 0 {
        println!(
            "None. A domain tool over this portal would have to read files rather than \
             query rows — which is a design input, not a failure."
        );
    }
}
