//! Which fields can actually be used as Solr filters, and how much of the
//! catalog carries them?
//!
//! `package_search` accepts any `fq` string, and a filter naming a field Solr
//! does not index returns **zero results rather than an error** — so a filter
//! built on an unindexed field looks exactly like "no such data". That failure
//! is silent, and would be blamed on the catalog rather than on us.
//!
//! Just as important is *coverage*: a field that only 5% of datasets carry is a
//! usable filter and a terrible default, because filtering on it silently
//! discards the other 95%.
//!
//! Values are read from a live dataset first, so a zero result means the field
//! is unusable rather than that the probe guessed the wrong value.
//!
//! ```sh
//! cargo test -p tn-ckan-client --features live-tests --test solr_fields -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::{CkanClient, CkanClientConfig, SearchQuery};

async fn count(client: &CkanClient, fq: &str) -> u64 {
    match client
        .package_search(&SearchQuery::default().rows(0).filter(fq))
        .await
    {
        Ok(r) => r.count,
        Err(e) => {
            println!("    query {fq} failed: {e}");
            0
        }
    }
}

#[tokio::test]
#[ignore = "hits the live national catalog"]
async fn report_filter_usability_and_coverage() {
    let client = CkanClient::connect(CkanClientConfig::data_gov_tn().unwrap())
        .await
        .expect("national catalog should answer");

    let baseline = count(&client, "*:*").await;
    println!("baseline: {baseline} datasets\n");

    // Take real values from a dataset that actually has the scheming fields,
    // so a zero below means the *field* is unusable, not the value.
    let sample = client
        .package_search(
            &SearchQuery::default()
                .rows(1)
                .filter("spatial_geoName:[* TO *]"),
        )
        .await
        .expect("sample search");
    let pkg = sample
        .results
        .first()
        .expect("at least one spatial dataset");
    println!("sample dataset: {}", pkg.name);
    println!(
        "  organization      = {:?}",
        pkg.organization.as_ref().map(|o| &o.name)
    );
    println!("  spatial_geoLevel  = {:?}", pkg.spatial_geo_level);
    println!("  spatial_geoName   = {:?}", pkg.spatial_geo_name);
    println!("  temporal_frequency= {:?}", pkg.temporal_frequency);
    println!();

    let org = pkg.organization.as_ref().map(|o| o.name.clone());
    let geo_level = pkg.spatial_geo_level.clone();
    let geo_name = pkg.spatial_geo_name.clone();

    let mut probes: Vec<(String, String)> = vec![
        (
            "presence: spatial_geoName".into(),
            "spatial_geoName:[* TO *]".into(),
        ),
        (
            "presence: spatial_geoLevel".into(),
            "spatial_geoLevel:[* TO *]".into(),
        ),
        (
            "presence: temporal_startDate".into(),
            "temporal_startDate:[* TO *]".into(),
        ),
        (
            "presence: temporal_frequency".into(),
            "temporal_frequency:[* TO *]".into(),
        ),
        (
            "value: groups".into(),
            "groups:\"agriculture-ressources-hydrauliques-et-peche-maritime\"".into(),
        ),
        ("value: res_format CSV".into(), "res_format:\"CSV\"".into()),
    ];
    if let Some(org) = org {
        probes.push((
            "value: organization (real)".into(),
            format!("organization:\"{org}\""),
        ));
    }
    if let Some(level) = geo_level {
        probes.push((
            "value: spatial_geoLevel (real)".into(),
            format!("spatial_geoLevel:\"{level}\""),
        ));
    }
    if let Some(name) = geo_name {
        probes.push((
            "value: spatial_geoName (real)".into(),
            format!("spatial_geoName:\"{name}\""),
        ));
    }

    for (label, fq) in probes {
        let n = count(&client, &fq).await;
        let share = if baseline > 0 {
            format!("{:.1}%", n as f64 * 100.0 / baseline as f64)
        } else {
            "-".to_owned()
        };
        let verdict = if n == 0 {
            "ZERO — unusable"
        } else if n == baseline {
            "ALL — filter ignored"
        } else {
            "usable"
        };
        println!("{label:32} {n:>6} {share:>7}  {verdict}");
    }
}
