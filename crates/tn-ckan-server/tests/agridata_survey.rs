//! What is actually in the agriculture portal's DataStore, and what shape is it?
//!
//! Issue #28 asks for `getclimateobservations`, `getcropproduction` and
//! `getwaterresources`, and is explicit about how not to build them: *"Never
//! guess field names in production code — validate the mapping against a live
//! schema fetch before trusting it."*
//!
//! So this runs first, and it exists to settle one design question that decides
//! everything downstream:
//!
//! > **Do the climate resources share one schema, or many?**
//!
//! `RECON-2026-08.md` § MCP-02 saw three resources with an identical long-format
//! schema — `_id, Date, nom_ar, nom_fr, unite, valeur`, every value typed
//! `text`. If that holds across the portal, a climate tool needs no pinned
//! resource map: it can resolve a station at call time. If it does not, this is
//! openculture again — 87 resources, 87 schemas — and needs a committed
//! `agridata.toml`.
//!
//! Three resources is not a sample. This is.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test agridata_survey -- --ignored --nocapture
//! ```
//!
//! Writes `fixtures/ckan/agridata_datastore_schemas.json`, which is the record
//! the design is written from.

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use std::collections::{BTreeMap, BTreeSet};

use tn_ckan_client::{CkanClient, SearchQuery};
use tn_ckan_server::{PortalId, PortalProfile};

/// The terms reconnaissance confirmed return results, with the counts it saw.
/// A term that now returns far fewer is itself a finding, so the expectation is
/// printed next to the reality rather than asserted away.
const TERMS: &[(&str, usize)] = &[
    ("climat", 17),
    ("pluviometrie", 92),
    ("barrage", 77),
    ("eau", 104),
];

/// Where the fixture lands, relative to the workspace root.
const FIXTURE: &str = "../../fixtures/ckan/agridata_datastore_schemas.json";

async fn client() -> Option<CkanClient> {
    let profile = PortalProfile::of(PortalId::Agridata);
    let config = profile.client_config().expect("config");
    match CkanClient::connect(config).await {
        Ok(client) => Some(client),
        Err(e) => {
            println!("agridata is not answering ({e}); nothing below can run");
            None
        }
    }
}

/// One surveyed resource, as recorded in the fixture.
#[derive(serde::Serialize)]
struct Surveyed {
    dataset: String,
    dataset_title: String,
    organization: Option<String>,
    resource_id: String,
    resource_name: Option<String>,
    rows: Option<u64>,
    /// `field:type` pairs, verbatim and in the order the portal returns them.
    fields: Vec<String>,
    /// A single row, so the *values* are on record and not just the column names.
    sample: Option<serde_json::Map<String, serde_json::Value>>,
}

#[tokio::test]
#[ignore = "hits the live agriculture portal"]
async fn survey_every_queryable_resource_and_record_it() {
    let Some(client) = client().await else { return };

    let mut surveyed: Vec<Surveyed> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();

    for (term, expected) in TERMS {
        let found = match client
            .package_search(&SearchQuery {
                q: Some((*term).to_owned()),
                rows: 50,
                ..SearchQuery::default()
            })
            .await
        {
            Ok(found) => found,
            Err(e) => {
                println!("\n=== q={term}  FAILED {e}");
                continue;
            }
        };

        println!(
            "\n=== q={term}  {} results (recon saw {expected}) ===",
            found.count
        );

        for package in &found.results {
            for resource in &package.resources {
                if !resource.datastore_active || !seen_ids.insert(resource.id.clone()) {
                    continue;
                }

                // One row: the cheapest way to get both the field list and real
                // values. Zero rows returns no fields on this CKAN version.
                let (rows, fields, sample) = match client.datastore_search(&resource.id, 1, 0).await
                {
                    Ok(page) => {
                        let fields = page
                            .fields
                            .iter()
                            .map(|f| format!("{}:{}", f.id, f.field_type))
                            .collect::<Vec<_>>();
                        let sample = page.records.first().cloned();
                        (page.total, fields, sample)
                    }
                    Err(e) => {
                        println!("  {} : schema fetch FAILED ({e})", resource.id);
                        (None, Vec::new(), None)
                    }
                };

                println!(
                    "  {:<44} {:>7} rows  {}",
                    package.name.chars().take(44).collect::<String>(),
                    rows.map_or_else(|| "?".to_owned(), |t| t.to_string()),
                    fields.join(", ")
                );

                surveyed.push(Surveyed {
                    dataset: package.name.clone(),
                    dataset_title: package.title.clone(),
                    organization: package.organization.as_ref().map(|o| o.name.clone()),
                    resource_id: resource.id.clone(),
                    resource_name: resource.name.clone(),
                    rows,
                    fields,
                    sample,
                });
            }
        }
    }

    // ---------------------------------------------------------------- verdict

    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &surveyed {
        if entry.fields.is_empty() {
            continue;
        }
        // Compare field *names* only. The portal types everything `text`, so
        // the types carry no information and would only add noise.
        let names: Vec<&str> = entry
            .fields
            .iter()
            .filter_map(|f| f.split(':').next())
            .filter(|n| *n != "_id")
            .collect();
        *shapes.entry(names.join(",")).or_default() += 1;
    }

    println!("\n================ {} queryable resources", surveyed.len());
    println!("{} distinct schemas:\n", shapes.len());
    for (shape, count) in shapes.iter().rev().take(15) {
        println!("  {count:>4} x  {shape}");
    }

    println!(
        "\nVERDICT: {}",
        if shapes.len() == 1 {
            "one schema — a climate tool can resolve resources at call time, no pinned map"
        } else if shapes.len() <= 5 {
            "a handful of schemas — a small pinned map, or a resolver over the variants"
        } else {
            "many schemas — this is openculture again; a committed agridata.toml is required"
        }
    );

    // ------------------------------------------------- measurement vocabulary

    let mut measurements: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in &surveyed {
        let Some(sample) = &entry.sample else {
            continue;
        };
        let name = sample.get("nom_fr").and_then(|v| v.as_str());
        let unit = sample.get("unite").and_then(|v| v.as_str());
        if let (Some(name), Some(unit)) = (name, unit) {
            measurements
                .entry(name.to_owned())
                .or_default()
                .insert(unit.to_owned());
        }
    }
    if !measurements.is_empty() {
        println!(
            "\n{} distinct `nom_fr` values in the samples:",
            measurements.len()
        );
        for (name, units) in &measurements {
            println!("  {name:<28} {:?}", units);
        }
        let inconsistent: Vec<&String> = measurements
            .iter()
            .filter(|(_, units)| units.len() > 1)
            .map(|(name, _)| name)
            .collect();
        if !inconsistent.is_empty() {
            println!("  ^ these carry more than one unit spelling: {inconsistent:?}");
        }
    }

    // ---------------------------------------------------- date format + range

    let dates: Vec<&str> = surveyed
        .iter()
        .filter_map(|e| e.sample.as_ref())
        .filter_map(|s| s.get("Date").and_then(|v| v.as_str()))
        .collect();
    if !dates.is_empty() {
        println!("\n{} samples carry a `Date`; first five:", dates.len());
        for date in dates.iter().take(5) {
            println!("  {date}");
        }
    }

    // ------------------------------------------------------ where the station is

    println!("\nDoes anything name the station? The long format has no station");
    println!("column, so it has to come from the dataset or resource name:");
    for entry in surveyed.iter().take(8) {
        println!(
            "  dataset={:<40} resource={}",
            entry.dataset.chars().take(40).collect::<String>(),
            entry.resource_name.as_deref().unwrap_or("(unnamed)")
        );
    }

    // ------------------------------------------------------------- the record

    let json = serde_json::to_string_pretty(&surveyed).expect("serialize");
    std::fs::write(FIXTURE, json).expect("write the fixture");
    println!("\nwrote {} entries to {FIXTURE}", surveyed.len());

    assert!(
        !surveyed.is_empty(),
        "no queryable resources found at all — either the portal changed or the \
         search terms did; RECON recorded 284 of 455 sampled as DataStore-active"
    );
}
