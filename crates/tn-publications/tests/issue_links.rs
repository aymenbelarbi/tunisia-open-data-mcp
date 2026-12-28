//! Links of a page with a `<base>` address, as the energy ministry's has (#565).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;

use tn_html_crawl::{Expectation, harvest_links};
use tn_publications::period_of;
use url::Url;

const PAGE: &str = "https://www.energiemines.gov.tn/fr/tc/publications/";

fn links(html: &str, at_least: usize) -> Vec<(String, String)> {
    harvest_links(
        html,
        &Url::parse(PAGE).unwrap(),
        "a[href]",
        &Expectation::at_least(at_least, "reports"),
    )
    .expect("harvested")
    .into_iter()
    .map(|link| (link.url.to_string(), link.text.unwrap_or_default()))
    .collect()
}

fn one(base: &str) -> String {
    let html =
        format!("<html><head>{base}</head><body><a href=\"files/a.pdf\">A</a></body></html>");
    links(&html, 1).remove(0).0
}

/// The 86 monthly reports of the page recorded on 2026-12-28. Resolved against the page's own
/// address, every one of them answered 404.
#[test]
fn every_report_of_the_energy_page_has_an_address_on_its_host() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/publications/energiemines/page-publications-2026-12-28.html");
    let documents = links(&std::fs::read_to_string(path).unwrap(), 127);
    let reports: Vec<(String, String)> = documents
        .into_iter()
        .filter(|(_, title)| title.starts_with("Conjoncture"))
        .collect();
    assert_eq!(reports.len(), 86);
    for (url, _) in &reports {
        assert!(
            url.starts_with("https://www.energiemines.gov.tn/fileadmin/"),
            "{url}"
        );
    }
    // A bare year does not say which months, and it is not guessed.
    let without: Vec<&str> = reports
        .iter()
        .map(|(_, title)| title.as_str())
        .filter(|title| period_of(title).is_none())
        .collect();
    assert_eq!(without, ["Conjoncture énergétique 2023"]);
    assert_eq!(
        reports[0].0,
        "https://www.energiemines.gov.tn/fileadmin/docs-u1/\
         Conjoncture_%C3%A9nerg%C3%A9tique__octobre_2026.pdf"
    );
    let period = period_of(&reports[0].1).unwrap();
    assert_eq!(
        (period.start().as_str(), period.end().as_str()),
        ("2026-01-01", "2026-10-31")
    );
}

#[test]
fn a_link_is_resolved_against_the_base_of_the_page_or_the_page_itself() {
    assert_eq!(one(""), format!("{PAGE}files/a.pdf"));
    for (base, resolved) in [
        ("/", "https://www.energiemines.gov.tn/files/a.pdf"),
        ("/docs/", "https://www.energiemines.gov.tn/docs/files/a.pdf"),
        // The client refuses this one: the host is not on its list.
        ("https://example.org/", "https://example.org/files/a.pdf"),
        // Not an address: the page's own is used.
        (
            "https://[",
            "https://www.energiemines.gov.tn/fr/tc/publications/files/a.pdf",
        ),
    ] {
        assert_eq!(one(&format!("<base href=\"{base}\">")), resolved, "{base}");
    }
    // A base without an address says nothing about links.
    assert_eq!(
        one("<base target=\"_blank\">"),
        format!("{PAGE}files/a.pdf")
    );
}
