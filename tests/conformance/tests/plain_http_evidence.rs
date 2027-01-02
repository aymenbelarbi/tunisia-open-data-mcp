//! A site that is read over plain HTTP was measured to have no HTTPS (#691).
//!
//! ADR-0037 lets a program read a site in the clear on conditions. Three of them are in the code of
//! `crates/tn-http/src/plain_http.rs` and tested there. The fourth is evidence: a dated page in
//! `docs/07-reference/` has a line with the host's name that says it serves plain HTTP only. Without this
//! test a name could be added to the list because HTTPS failed once.

#![allow(clippy::expect_used, clippy::panic)]

use std::fs;
use tn_conformance::root;
use tn_http::plain_http::PLAIN_HTTP_HOSTS;

/// A dated page: its name ends in a year and a month, with or without a day.
fn is_dated(name: &str) -> bool {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let digits: String = stem
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .filter(char::is_ascii_digit)
        .collect();
    matches!(digits.len(), 6 | 8)
}

/// Whether a line of a page says that `host` serves plain HTTP only.
fn says_plain_http_only(page: &str, host: &str) -> bool {
    page.lines().any(|line| {
        let names_it = line
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
            .any(|word| word == host);
        names_it && line.to_ascii_lowercase().contains("plain http")
    })
}

fn dated_pages() -> Vec<(String, String)> {
    let folder = root().join("docs/07-reference");
    fs::read_dir(folder)
        .expect("the reference folder exists")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_dated(name))
        .map(|name| {
            let text = fs::read_to_string(root().join("docs/07-reference").join(&name))
                .expect("a dated page is readable");
            (name, text)
        })
        .collect()
}

#[test]
fn every_site_read_in_the_clear_has_a_dated_measurement() {
    let pages = dated_pages();
    let unproven: Vec<&&str> = PLAIN_HTTP_HOSTS
        .iter()
        .filter(|host| {
            !pages
                .iter()
                .any(|(_, text)| says_plain_http_only(text, host))
        })
        .collect();
    assert!(
        unproven.is_empty(),
        "these hosts are on PLAIN_HTTP_HOSTS, and no dated page in docs/07-reference/ has a line that names \
         one and says \"plain HTTP\": {unproven:?}"
    );
}

#[test]
fn the_check_finds_a_measurement_and_misses_none() {
    let pages = dated_pages();
    assert!(
        pages.iter().any(|(name, _)| name == "GEO-RECON-2027-01.md"),
        "the dated pages were not found: {:?}",
        pages.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    // The statistics portal is measured as plain HTTP, so the check has to see it.
    assert!(
        pages
            .iter()
            .any(|(_, text)| says_plain_http_only(text, "dataportal.ins.tn"))
    );
    assert!(!says_plain_http_only(
        "| `www.example.tn` | answers over HTTPS |",
        "www.example.tn"
    ));
    assert!(!says_plain_http_only(
        "| `www.example.tn` | plain HTTP only |",
        "example.tn"
    ));
}
