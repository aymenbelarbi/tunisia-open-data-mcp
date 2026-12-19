//! Are the national catalog's PDFs worth building a reader for?
//!
//! `KNOWN-LIMITATIONS.md` records "419 PDF resources are not readable in v1" as
//! the family's largest coverage gap. That is a true statement and a useless
//! one: it does not say whether those PDFs *could* be read.
//!
//! A PDF with a text layer can be extracted mechanically. A PDF that is a
//! scanned image cannot — a tool over those returns nothing, or worse, the
//! handful of stray characters that survive, which reads as data. So the
//! question is a proportion, and this measures it rather than assuming either
//! answer.
//!
//! The classification is deliberately crude — does the file declare fonts or
//! contain text-showing operators — because the decision it feeds is coarse.
//! Precision here would be false comfort; the number only has to be right
//! enough to choose between "build it" and "quantify the gap and stop".
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests --test pdf_survey -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use tn_ckan_client::{CkanClient, SearchQuery};
use tn_ckan_server::{PortalId, PortalProfile};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

/// How many to sample. Enough to tell 10% from 90%, which is the only
/// distinction the decision needs.
const SAMPLE: usize = 30;

/// A PDF smaller than this is a stub or an error page, not a document.
const MIN_PLAUSIBLE_BYTES: usize = 2_000;

#[tokio::test]
#[ignore = "downloads up to 30 PDFs from the national catalog"]
async fn how_many_national_catalog_pdfs_have_a_text_layer() {
    let profile = PortalProfile::of(PortalId::DataGovTn);
    let Ok(client) = CkanClient::connect(profile.client_config().expect("config")).await else {
        println!("data.gov.tn is not answering; cannot sample its PDFs");
        return;
    };

    let found = client
        .package_search(&SearchQuery {
            filters: vec![tn_ckan_client::FilterClause::new("res_format:PDF").expect("balanced")],
            rows: 60,
            ..SearchQuery::default()
        })
        .await
        .expect("search");

    println!("{} datasets carry a PDF resource", found.count);

    let candidates: Vec<(String, String)> = found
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
                .map(move |r| (p.name.clone(), r.url.clone()))
        })
        .take(SAMPLE)
        .collect();

    println!("sampling {}\n", candidates.len());

    let (mut text_layer, mut scanned, mut failed) = (0_usize, 0_usize, 0_usize);
    let mut verdicts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();

    for (dataset, url) in &candidates {
        let Ok(parsed) = Url::parse(url) else {
            failed += 1;
            continue;
        };
        let Some(host) = parsed.host_str() else {
            failed += 1;
            continue;
        };
        // Through the allowlist, like every other download in this crate: a
        // resource URL comes from portal metadata and is not trusted because a
        // survey is what is asking for it.
        let Ok(fetcher) = PortalClient::for_host(
            host,
            HostAllowlist::portal_family(),
            PortalClientConfig::default(),
        ) else {
            println!("  host-refused  {}", &dataset[..dataset.len().min(46)]);
            failed += 1;
            continue;
        };

        let bytes = match fetcher.get_bytes(&parsed).await {
            Ok(bytes) => bytes,
            Err(e) => {
                println!(
                    "  fetch-failed  {:<46} {e}",
                    &dataset[..dataset.len().min(46)]
                );
                failed += 1;
                continue;
            }
        };

        if bytes.len() < MIN_PLAUSIBLE_BYTES || !bytes.starts_with(b"%PDF") {
            println!(
                "  not-a-pdf     {:<46} {} bytes",
                &dataset[..dataset.len().min(46)],
                bytes.len()
            );
            failed += 1;
            continue;
        }

        // `/Type /Font` and the `BT` text-begin operator. A scanned page
        // declares neither: it is one image XObject and nothing else.
        let fonts = bytes
            .windows(10)
            .filter(|w| w.starts_with(b"/Font"))
            .count();
        let has_text = fonts > 0;
        if has_text {
            text_layer += 1;
        } else {
            scanned += 1;
        }
        // What the reader itself makes of the file, since 2026-12-07 when it began
        // refusing some before parsing them: the count KNOWN-LIMITATIONS.md asks for.
        let verdict =
            match tn_tabular::extract_pdf_text(&bytes, &tn_tabular::IngestLimits::default()) {
                Ok(_) => "reads",
                Err(tn_tabular::PdfError::NoTextLayer { .. }) => "no-text-layer",
                Err(tn_tabular::PdfError::DecompressionBomb { .. }) => "REFUSED-budget",
                Err(tn_tabular::PdfError::EncryptedObjectStreams) => "REFUSED-encrypted",
                Err(_) => "unreadable",
            };
        *verdicts.entry(verdict).or_insert(0_usize) += 1;
        println!(
            "  {:<13} {:<46} {:>5} KB  /Font x{fonts}  reader: {verdict}",
            if has_text { "TEXT-LAYER" } else { "scanned" },
            &dataset[..dataset.len().min(46)],
            bytes.len() / 1024
        );
    }
    println!("\n=== reader verdicts: {verdicts:?}");

    let classified = text_layer + scanned;
    println!("\n=== {classified} classified, {failed} unreachable or not a PDF");
    if classified > 0 {
        let pct = text_layer * 100 / classified;
        println!("=== {text_layer} with a text layer, {scanned} scanned — {pct}% extractable");
        println!(
            "\nVERDICT: {}",
            if pct >= 60 {
                "worth building a PDF reader; most of these have extractable text"
            } else if pct >= 25 {
                "mixed. A reader would work for some and must refuse the rest explicitly"
            } else {
                "not worth a text extractor; these are images and need OCR, which is a \
                 different decision with a different dependency"
            }
        );
    }

    // The sample must be a sample. Zero classified means the measurement did
    // not happen, and reporting a verdict from it would be worse than silence.
    assert!(
        classified >= 5,
        "only {classified} of {} PDFs could be classified; the verdict above is not \
         supported by enough evidence to act on",
        candidates.len()
    );
}
