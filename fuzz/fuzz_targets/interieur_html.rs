//! The interior ministry's listing and dataset-page parsers on arbitrary text.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let html = String::from_utf8_lossy(data);
    tn_fuzz::contained(|| tn_html_crawl::parse_listing(&html));
    if let Ok(base) = url::Url::parse("https://opendata.interieur.gov.tn/fr/") {
        tn_fuzz::contained(|| tn_html_crawl::parse_detail(&html, "fuzz", &base));
    }
});
