//! The PDF reader on documents it should read, and on the two it should refuse as scans.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, show, win_ansi};
use lopdf::content::Operation;
use tn_tabular::{IngestLimits, PdfError, extract_pdf_text};

const FRENCH: &str = "Ministère de l'Agriculture — rapport annuel sur les ressources hydrauliques";
const ARABIC: &str = "وزارة الفلاحة والموارد المائية والصيد البحري";

#[test]
fn a_text_pdf_reads_page_by_page_in_french_and_arabic() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    // A producer draws the letters of a line from its left edge.
    let drawn: String = ARABIC.chars().rev().collect();
    let arabic = pdf.unicode_font("F2", &drawn);
    pdf.page(show("F1", win_ansi(FRENCH), false));
    pdf.page(show("F2", arabic, true));
    let bytes = pdf.bytes();

    let text = extract_pdf_text(&bytes, &IngestLimits::default()).expect("a text PDF reads");
    assert_eq!(text.total_pages, 2);
    assert_eq!(text.pages.len(), 2);
    assert!(!text.truncated);
    assert!(
        text.pages[0].contains("Ministère de l'Agriculture"),
        "page 1: {:?}",
        text.pages[0]
    );
    let arabic_letters: String = text.pages[1]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let expected: String = ARABIC.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(arabic_letters, expected, "page 2: {:?}", text.pages[1]);
}

#[test]
fn a_scanned_page_is_refused_as_a_scan() {
    let mut pdf = Builder::new();
    pdf.image("Im1");
    pdf.page(vec![
        Operation::new("q", vec![]),
        Operation::new(
            "cm",
            vec![
                595.into(),
                0.into(),
                0.into(),
                842.into(),
                0.into(),
                0.into(),
            ],
        ),
        Operation::new("Do", vec!["Im1".into()]),
        Operation::new("Q", vec![]),
    ]);
    let bytes = pdf.bytes();

    match extract_pdf_text(&bytes, &IngestLimits::default()) {
        Err(PdfError::NoTextLayer { pages }) => assert_eq!(pages, 1),
        other => panic!("expected NoTextLayer, got {other:?}"),
    }
}

#[test]
fn a_page_number_stamped_on_a_scan_is_not_a_text_layer() {
    // A scan often carries a real text object: a page number, a header. Two characters
    // is not a document.
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    pdf.image("Im1");
    let mut operations = vec![Operation::new("Do", vec!["Im1".into()])];
    operations.extend(show("F1", b"12".to_vec(), false));
    pdf.page(operations);
    let bytes = pdf.bytes();

    match extract_pdf_text(&bytes, &IngestLimits::default()) {
        Err(PdfError::NoTextLayer { pages }) => assert_eq!(pages, 1),
        other => panic!("expected NoTextLayer, got {other:?}"),
    }
}

#[test]
fn the_page_cap_truncates_and_says_so() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    for _ in 0..3 {
        pdf.page(show("F1", win_ansi(FRENCH), false));
    }
    let bytes = pdf.bytes();

    let text = extract_pdf_text(&bytes, &IngestLimits::default().with_max_rows(2)).unwrap();
    assert_eq!(text.total_pages, 3);
    assert_eq!(text.pages.len(), 2);
    assert!(text.truncated);
}

/// A long report is read past its first pages (TOOL-20): pages 51 to 60 of a 60-page
/// document, each the page it says it is.
#[test]
fn a_window_can_start_past_the_first_pages() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    for number in 1..=60 {
        let text = format!("Rapport annuel, page {number} sur soixante pages.");
        pdf.page(show("F1", win_ansi(&text), false));
    }
    let bytes = pdf.bytes();

    let limits = IngestLimits::default().with_max_rows(10);
    let text = tn_tabular::extract_pdf_pages(&bytes, &limits, 51).unwrap();
    assert_eq!(text.total_pages, 60);
    assert_eq!(text.first_page, 51);
    assert_eq!(text.pages.len(), 10);
    assert!(!text.truncated, "page 60 is the last, so nothing remains");
    for (page, number) in text.pages.iter().zip(51..) {
        assert!(
            page.contains(&format!("page {number} sur")),
            "page {number} read as {page:?}"
        );
    }

    // From the start, the first ten, with the rest still to read.
    let first = tn_tabular::extract_pdf_pages(&bytes, &limits, 1).unwrap();
    assert!(first.truncated);
    assert!(first.pages[0].contains("page 1 sur"));

    // Past the end: no pages, and the count says why.
    let past = tn_tabular::extract_pdf_pages(&bytes, &limits, 61).unwrap();
    assert!(past.pages.is_empty());
    assert_eq!(past.total_pages, 60);
}
