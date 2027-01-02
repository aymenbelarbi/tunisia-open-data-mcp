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
//! # These were reconnaissance scripts wearing `#[test]`
//!
//! Both functions printed everything and asserted nothing: every failure path
//! was a `println!`, so they passed whether the portal answered or not, and a
//! green tick certified that a program had run rather than that anything held.
//! `TERMS` even carried recorded counts under a comment saying *"a term that
//! now returns far fewer is itself a finding"* — and `expected` was only ever
//! interpolated into an output line.
//!
//! They still print, because reading the output is what they are for. They now
//! also assert the findings they name, and distinguish a portal that did not
//! answer (skip) from a portal that answered with less than it used to (fail).
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test openculture_survey -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::SearchQuery;
use tn_ckan_server::PortalId;

/// The terms reconnaissance confirmed return results, with the counts it saw.
/// A term that now returns far fewer is itself a finding — asserted below
/// rather than only printed.
const TERMS: &[(&str, usize)] = &[
    ("festival", 52),
    ("patrimoine", 45),
    ("bibliotheque", 30),
    ("musee", 18),
];

mod common;

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn survey_the_portal() {
    let Some(client) = common::connect(PortalId::Openculture).await else {
        return;
    };

    let mut answered: Vec<(&str, usize, u64)> = Vec::new();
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
                answered.push((term, *expected, found.count));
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

    // A portal that did not answer is not a portal that returned less. Only the
    // terms that came back are judged; if none did, there is nothing to judge.
    if answered.is_empty() {
        println!(
            "\nthe culture portal answered none of the {} terms; nothing checked",
            TERMS.len()
        );
        return;
    }

    // `FLOOR` rather than an exact match because a catalogue grows and shrinks
    // by a dataset or two without anything being wrong. Half is the point at
    // which "far fewer" stops being noise — the recon counts are 18 to 52, so
    // this fires on a drop of nine or more on the smallest term.
    const FLOOR: f64 = 0.5;
    let collapsed: Vec<String> = answered
        .iter()
        .filter(|(_, expected, found)| (*found as f64) < (*expected as f64) * FLOOR)
        .map(|(term, expected, found)| format!("  {term}: {found}, recon saw {expected}"))
        .collect();

    assert!(
        collapsed.is_empty(),
        "these terms return less than half what reconnaissance recorded:\n{}\n\n\
         `resources.toml` was written from these searches. A collapse here means the \
         mapping was derived from a catalogue that no longer exists, and the pinned \
         resources need revalidating before anything else is trusted.",
        collapsed.join("\n")
    );
}

#[tokio::test]
#[ignore = "hits the live culture portal"]
async fn print_real_column_names_of_every_queryable_resource() {
    // The part that matters. A `resources.toml` written from dataset titles
    // would compile and fail on first contact; only the DataStore's own field
    // list is evidence.
    let Some(client) = common::connect(PortalId::Openculture).await else {
        return;
    };

    let mut seen = 0_usize;
    let mut answered = false;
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
        answered = true;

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

    // Zero is not a failure of this portal — a catalogue of files rather than
    // tables is a design input, and this one has been both. It *is* a failure
    // of the eleven resource ids `openculture.toml` pins, every one of which is
    // a DataStore resource on this portal: if none is queryable any more, the
    // culture tools return nothing and `resource_map_live` is the next thing
    // to run.
    assert!(
        seen > 0 || !answered,
        "the portal answered and holds no queryable resource at all, while \
         `openculture.toml` pins eleven. Run `resource_map_live` — the map is the thing \
         that has drifted, and `find_cultural_sites` is returning less than it says."
    );
}
