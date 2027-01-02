//! Every publisher of files has a page that the weekly check of certificates asks for.

#[path = "support/publisher_pages.rs"]
mod publisher_pages;

#[test]
fn every_publisher_has_a_page_to_try() {
    let hosts: Vec<&str> = publisher_pages::PAGES
        .iter()
        .map(|(host, path, words)| {
            assert!(path.starts_with('/') && !words.is_empty(), "{host}");
            *host
        })
        .collect();
    assert_eq!(
        hosts,
        tn_http::publisher_hosts(),
        "the allowlist and the pages to try differ: give the publisher a page in \
         tests/support/publisher_pages.rs"
    );
}
