//! The transport tools and the PDF reader, end to end against live portals.
//!
//! # Why these three together
//!
//! `find_transport_stops`, `find_taxi_lines` and `read_pdf_resource` all shipped
//! with a **survey** and no test that called the tool. A survey records what a
//! portal contains; it does not exercise argument handling, matching, caveats or
//! the envelope — which is exactly where the climate defect lived while its own
//! survey stayed correct for weeks.
//!
//! Each of the three has a specific way of being quietly wrong, and each gets an
//! assertion aimed at it:
//!
//! | Tool | The silent failure |
//! |---|---|
//! | `find_transport_stops` | rows that pass every structural check and have null coordinates, so they vanish at the bounds check and the total still looks plausible |
//! | `find_taxi_lines` | the consumed header row not being recovered, losing one real line per governorate |
//! | `read_pdf_resource` | a scanned PDF returning an empty success instead of a refusal |
//!
//! Reports rather than gates, like `culture_live.rs`: three portals in this
//! family are measurably flaky and a live failure must not turn required CI red.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test transport_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_ckan_client::SearchQuery;
use tn_ckan_server::{FindArgs, PdfArgs, PortalId, PortalProfile, ResourceMap, TaxiArgs};

mod common;

use common::{TUNIS, client};

// ------------------------------------------------------------------ stops

#[tokio::test]
#[ignore = "hits the live transport portal"]
async fn stops_come_back_placed_and_inside_tunisia() {
    let Some(client) = client(PortalId::Transport).await else {
        return;
    };

    let envelope = tn_ckan_server::find_transport_stops(
        &client,
        &FindArgs {
            offset: None,
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(200),
        },
        &tn_ckan_server::listing_cache(),
    )
    .await
    .expect("stops");
    let found = &envelope.data;

    println!(
        "{} stops mapped from {:?}",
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
    assert_eq!(found.resources_read.len(), 5, "all five pinned resources");

    // # `> 0` is what let this tool return a fifth of its data
    //
    // Until 2026-08-20 the read took one 1,000-row page per resource and stopped.
    // Two of the five hold more than that — 8,148 and 2,617 — so the tool read
    // **2,137** of the 10,902 stops its own description advertises, and every
    // assertion in this test passed on that. `matched > 0` cannot tell a complete
    // answer from a 19.6% one, and `matched` counts what arrived rather than what
    // exists, so nothing else could either.
    //
    // Anchored on the map's own declared totals rather than a literal, so editing
    // `transport.toml` moves the expectation with it instead of quietly
    // invalidating this line. `resource_map.rs` separately asserts that sum is
    // 10,902, which is what keeps the map itself honest.
    let declared: u64 = ResourceMap::transport()
        .expect("the transport map parses")
        .collection("stops")
        .into_iter()
        .map(|r| r.rows_when_surveyed)
        .sum();
    assert!(declared > 0, "the map declares no stop rows at all");
    println!(
        "{} of {declared} declared rows survived mapping",
        found.matched
    );

    // Measured 2026-08-20: 10,898 of 10,902. Four rows are dropped at the
    // coordinate and name checks, which is the point of those checks. 95% leaves
    // room for the portal to lose a handful more without a false failure, and is
    // still five times what the single-page read could reach.
    let matched = u64::try_from(found.matched).unwrap_or(u64::MAX);
    assert!(
        matched.saturating_mul(100) >= declared.saturating_mul(95),
        "only {matched} of {declared} declared rows came back. Either the read is \
         truncating again or the portal has shed rows; check the per-resource \
         PartialCoverage caveats, which name any resource that stopped short: {:?}",
        envelope.caveats
    );

    // The trap the transport survey caught: `cartographie-des-stations-sntri`
    // has textbook-correct `stop-lat`/`stop-lon` columns and every coordinate
    // null. It is excluded from the map deliberately, and nothing that reaches
    // a caller may sit outside Tunisia.
    for place in &found.places {
        assert!(
            (29.0..=38.5).contains(&place.latitude),
            "{} at latitude {}",
            place.name,
            place.latitude
        );
        assert!(
            (7.0..=12.5).contains(&place.longitude),
            "{} at longitude {}",
            place.name,
            place.longitude
        );
        assert!(!place.name.trim().is_empty(), "a stop with no name");
    }
}

#[tokio::test]
#[ignore = "hits the live transport portal"]
async fn a_radius_search_over_stops_is_ordered_and_bounded() {
    let Some(client) = client(PortalId::Transport).await else {
        return;
    };

    let envelope = tn_ckan_server::find_transport_stops(
        &client,
        &FindArgs {
            offset: None,
            query: None,
            near_latitude: Some(TUNIS.0),
            near_longitude: Some(TUNIS.1),
            within_km: Some(10.0),
            limit: Some(200),
        },
        &tn_ckan_server::listing_cache(),
    )
    .await
    .expect("radius search");

    println!("{} stops within 10 km of Tunis", envelope.data.matched);
    assert!(envelope.data.matched > 0, "Tunis should have stops near it");

    let distances: Vec<f64> = envelope
        .data
        .places
        .iter()
        .filter_map(|p| p.distance_km)
        .collect();
    assert_eq!(
        distances.len(),
        envelope.data.places.len(),
        "a radius search must report a distance for every result"
    );
    for d in &distances {
        assert!(
            *d <= 10.0,
            "a stop {d} km away came back from a 10 km radius"
        );
    }
    assert!(distances.is_sorted(), "results are not ordered by distance");
}

// ------------------------------------------------------------- taxi lines

#[tokio::test]
#[ignore = "hits the live transport portal"]
async fn taxi_lines_recover_the_line_that_became_a_column_name() {
    let Some(client) = client(PortalId::Transport).await else {
        return;
    };

    let envelope = tn_ckan_server::find_taxi_lines(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &TaxiArgs {
            limit: Some(200),
            ..TaxiArgs::default()
        },
    )
    .await
    .expect("taxi lines");
    let found = &envelope.data;

    println!(
        "{} lines matched across {} resources, {} governorates",
        found.matched,
        found.resources_read,
        found.governorates.len()
    );
    for line in found.lines.iter().take(4) {
        println!(
            "  [{}] {:<12} {}",
            if line.from_consumed_header {
                "hdr"
            } else {
                "row"
            },
            line.governorate.as_deref().unwrap_or("-"),
            line.description.chars().take(58).collect::<String>()
        );
    }
    println!("caveats: {:?}", envelope.caveats);

    assert!(found.matched > 0, "no taxi lines at all");
    assert!(
        found.resources_read >= 15,
        "expected ~20 resources, read {}",
        found.resources_read
    );

    // The finding this tool is built on: the header row was consumed into the
    // column name on every resource, so one real line per governorate exists
    // only there. If none come back flagged, the recovery has silently stopped
    // and the dataset is quietly a little smaller than it should be.
    let from_header = found
        .lines
        .iter()
        .filter(|l| l.from_consumed_header)
        .count();
    assert!(
        from_header > 0,
        "not one line was recovered from a consumed header; each resource should \
         contribute exactly one"
    );
    println!("{from_header} lines recovered from consumed headers");

    // Every result must carry the header warning, always.
    assert!(
        envelope
            .caveats
            .iter()
            .any(|c| matches!(c, tn_mcp_common::Caveat::UncertainHeader { .. })),
        "a result from a dataset with no real column names must say so"
    );

    for line in &found.lines {
        assert!(
            !line.description.trim().is_empty(),
            "an empty line description"
        );
    }
}

#[tokio::test]
#[ignore = "hits the live transport portal"]
async fn a_governorate_filter_reads_one_resource_not_twenty() {
    let Some(client) = client(PortalId::Transport).await else {
        return;
    };

    let envelope = tn_ckan_server::find_taxi_lines(
        &client,
        &tn_ckan_server::fan_out_cache(),
        &TaxiArgs {
            governorate: Some("Sfax".to_owned()),
            limit: Some(200),
            ..TaxiArgs::default()
        },
    )
    .await
    .expect("taxi lines for Sfax");

    println!(
        "Sfax: {} lines from {} resource(s)",
        envelope.data.matched, envelope.data.resources_read
    );
    assert_eq!(
        envelope.data.resources_read, 1,
        "filtering by governorate should read one file, not all twenty"
    );
    for line in &envelope.data.lines {
        assert_eq!(line.governorate.as_deref(), Some("Sfax"));
    }
}

// ---------------------------------------------------------------- the PDFs

#[tokio::test]
#[ignore = "downloads a PDF from the national catalog"]
async fn a_pdf_with_a_text_layer_reads_and_a_scan_is_refused_with_a_reason() {
    let Some(client) = client(PortalId::DataGovTn).await else {
        return;
    };
    let profile = PortalProfile::of(PortalId::DataGovTn);

    let found = client
        .package_search(&SearchQuery {
            filters: vec![tn_ckan_client::FilterClause::new("res_format:PDF").expect("balanced")],
            rows: 20,
            ..SearchQuery::default()
        })
        .await
        .expect("search");

    let candidates: Vec<String> = found
        .results
        .iter()
        .flat_map(|p| {
            p.resources
                .iter()
                .filter(|r| {
                    r.format
                        .as_deref()
                        .is_some_and(|f| f.eq_ignore_ascii_case("pdf"))
                })
                .map(|r| r.id.clone())
        })
        .take(6)
        .collect();

    // A network failure is not a verdict about a PDF. The first version of this
    // test counted both as "refused", so six unreachable downloads read as six
    // documents the reader had judged — the same conflation between "I could
    // not look" and "I looked and it is a scan" that `read_pdf_resource` itself
    // exists to prevent. Classified on the message because that is the only
    // signal `ToolFailure` carries across this boundary.
    let (mut read, mut refused, mut unreachable) = (0_usize, 0_usize, 0_usize);
    for resource_id in &candidates {
        let args = PdfArgs {
            from_page: None,
            portal: Some(PortalId::DataGovTn),
            resource_id: resource_id.clone(),
            pages: Some(2),
        };
        let pdfs = tn_ckan_server::pdf_file_cache();
        let downloads = std::sync::Arc::new(tn_ckan_server::Downloads::default());
        match tn_ckan_server::read_pdf(&client, &profile, &pdfs, &downloads, &args).await {
            Ok(envelope) => {
                let text = &envelope.data;
                let chars: usize = text.pages.iter().map(String::len).sum();
                println!("  READ        {} pages, {chars} chars", text.total_pages);
                // The whole point of the reader: an empty success is the one
                // answer it must never give. A scan is an error, not a blank.
                assert!(
                    chars > 0,
                    "a successful read returned no text at all — that is the empty \
                     success `read_pdf_resource` exists to prevent"
                );
                // A longer document says where to read on, and reading there starts at
                // that page (TOOL-20).
                if text.total_pages > 2 {
                    assert_eq!(
                        text.next_page,
                        Some(3),
                        "two pages read of {}",
                        text.total_pages
                    );
                    let on = PdfArgs {
                        from_page: text.next_page,
                        ..args
                    };
                    let next = tn_ckan_server::read_pdf(&client, &profile, &pdfs, &downloads, &on)
                        .await
                        .expect("the next pages of a document just read");
                    assert_eq!(next.data.from_page, 3);
                    assert!(next.data.returned >= 1);
                    println!("  READ ON     from page 3, {} pages", next.data.returned);
                } else {
                    assert_eq!(text.next_page, None, "nothing remains to read");
                }
                read += 1;
            }
            Err(e) => {
                let message = e.to_string();
                let short = message.chars().take(84).collect::<String>();
                if message.contains("transport failure") || message.contains("contacting") {
                    // The national catalog harvests the sector portals, so a
                    // PDF listed here often downloads from a host this network
                    // cannot reach. Nothing was learned about the document.
                    println!("  UNREACHABLE {short}");
                    unreachable += 1;
                } else {
                    println!("  REFUSED     {short}");
                    assert!(
                        message.len() > 20,
                        "a refusal with no explanation: {message}"
                    );
                    refused += 1;
                }
            }
        }
    }

    println!(
        "\n=== {read} read, {refused} refused, {unreachable} unreachable of {}",
        candidates.len()
    );
    if read + refused == 0 {
        println!(
            "every candidate was unreachable from this network; no measurement happened \
             and none is reported"
        );
        return;
    }
    // Measured 2026-08-03: 28 of 29 sampled PDFs carry a text layer. Judged
    // only over documents actually fetched — an unreachable host says nothing
    // about the corpus.
    assert!(
        read > 0,
        "{} PDFs were fetched and not one yielded text, against a measured 96% \
         text-layer rate",
        read + refused
    );
}
