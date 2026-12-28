//! Pieces of text with their place on the page: what a table is rebuilt from (#568).
//!
//! `docs/07-reference/RECON-2026-12-27.md` § 6 lists what gave a wrong or a missing figure
//! until a reader took account of it. Each of those has a test here on a page made for it,
//! and the recorded pages of the three publishers are read as well.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, place, win_ansi};
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Object, dictionary};
use tn_tabular::{IngestLimits, MAX_PAGES, PdfError, PlacedPage, extract_placed_text};

/// The pieces of the document's first page.
fn first_page(bytes: &[u8]) -> PlacedPage {
    let read = extract_placed_text(bytes, &IngestLimits::default(), &[1]).expect("the page reads");
    assert_eq!(read.failed_pages, Vec::<u32>::new());
    assert_eq!(read.skipped_pages, Vec::<u32>::new());
    read.pages.into_iter().next().expect("page 1 is there")
}

/// Each piece as `text @ left, up`, rounded to the point.
fn places(page: &PlacedPage) -> Vec<String> {
    page.pieces
        .iter()
        .map(|p| format!("{} @ {:.0}, {:.0}", p.text, p.left, p.up))
        .collect()
}

fn matrix(values: [i64; 6]) -> Vec<Object> {
    values.into_iter().map(Object::from).collect()
}

fn draw(name: &str, at: [i64; 6]) -> Vec<Operation> {
    vec![
        Operation::new("q", vec![]),
        Operation::new("cm", matrix(at)),
        Operation::new("Do", vec![name.into()]),
        Operation::new("Q", vec![]),
    ]
}

/// A form that draws `operations`, with an origin of its own, as `name` of the page.
fn block(pdf: &mut Builder, name: &str, operations: Vec<Operation>, own: Option<[i64; 6]>) {
    let fonts = pdf.fonts.clone();
    block_with(pdf, name, operations, own, fonts);
}

fn block_with(
    pdf: &mut Builder,
    name: &str,
    operations: Vec<Operation>,
    own: Option<[i64; 6]>,
    fonts: Dictionary,
) {
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => dictionary! { "Font" => fonts, "XObject" => pdf.xobjects.clone() },
    };
    if let Some(own) = own {
        dict.set("Matrix", matrix(own));
    }
    let id = pdf.stream(dict, Content { operations }.encode().unwrap());
    pdf.xobjects.set(name, id);
}

#[test]
fn a_piece_carries_its_text_and_its_place() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    pdf.page(place(
        "F1",
        10,
        &[
            (300, 700, win_ansi("1 191,5")),
            (72, 700, win_ansi("Impôts")),
            (72, 680, win_ansi("4,3%")),
        ],
    ));
    let page = first_page(&pdf.bytes());
    assert_eq!(page.number, 1);
    assert_eq!(
        places(&page),
        ["1 191,5 @ 300, 700", "Impôts @ 72, 700", "4,3% @ 72, 680"]
    );
    // In 10-point Helvetica a figure is 5.56 points wide, a blank and a comma 2.78.
    let first = &page.pieces[0];
    let width = 5.0 * 5.56 + 2.0 * 2.78;
    assert!(
        (first.right - 300.0 - width).abs() < 0.01,
        "{}",
        first.right
    );
}

/// The energy report draws its tables inside blocks that have an origin of their own.
#[test]
fn a_block_is_read_where_the_page_draws_it() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    block(
        &mut pdf,
        "T1",
        place("F1", 10, &[(10, 20, win_ansi("684"))]),
        Some([1, 0, 0, 1, 5, 7]),
    );
    let mut page = place("F1", 10, &[(72, 700, win_ansi("Titre"))]);
    page.extend(draw("T1", [1, 0, 0, 1, 100, 400]));
    page.extend(draw("T1", [2, 0, 0, 2, 0, 0]));
    pdf.page(page);
    assert_eq!(
        places(&first_page(&pdf.bytes())),
        ["Titre @ 72, 700", "684 @ 115, 427", "684 @ 30, 54"]
    );
}

#[test]
fn a_block_inside_a_block_is_placed_by_both() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    block(
        &mut pdf,
        "In",
        place("F1", 10, &[(1, 2, win_ansi("7"))]),
        None,
    );
    block(&mut pdf, "Out", draw("In", [1, 0, 0, 1, 10, 20]), None);
    pdf.page(draw("Out", [1, 0, 0, 1, 100, 200]));
    assert_eq!(places(&first_page(&pdf.bytes())), ["7 @ 111, 222"]);
}

/// Two blocks name different fonts `F1`. The library keeps the first it meets under a name
/// for the whole page, and the second block's text came out in the letters of the first.
#[test]
fn two_blocks_may_name_different_fonts_alike() {
    let mut pdf = Builder::new();
    let digits = pdf.unicode_font("F1", "0123");
    let digits_font = pdf.fonts.clone();
    let letters = pdf.unicode_font("F1", "abcd");
    let letters_font = pdf.fonts.clone();
    let hex = |codes: Vec<u8>| place("F1", 10, &[(10, 10, codes)]);
    block_with(&mut pdf, "A", hex(digits), None, digits_font);
    block_with(&mut pdf, "B", hex(letters), None, letters_font);
    let mut page = draw("A", [1, 0, 0, 1, 0, 500]);
    page.extend(draw("B", [1, 0, 0, 1, 0, 400]));
    pdf.page(page);
    assert_eq!(
        places(&first_page(&pdf.bytes())),
        ["0123 @ 10, 510", "abcd @ 10, 410"]
    );
}

/// Bold print made by drawing the text twice, a hair apart.
#[test]
fn a_character_drawn_twice_is_read_once() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let mut page = vec![];
    for shift in ["72", "72.3"] {
        page.extend([
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 10.into()]),
            Operation::new("Td", vec![Object::Real(shift.parse().unwrap()), 700.into()]),
            Operation::new("Tj", vec![Object::string_literal("1122,1 il")]),
            Operation::new("ET", vec![]),
        ]);
    }
    pdf.page(page);
    assert_eq!(places(&first_page(&pdf.bytes())), ["1122,1 il @ 72, 700"]);
}

/// The report of 25 December 2026: `20,8` and `64%` stand in two columns, in a font whose
/// widths are given as one range (#615).
#[test]
fn widths_given_as_a_range_are_used() {
    let mut pdf = Builder::new();
    let widths = dictionary! { "W" => vec![1.into(), 400.into(), 500.into()] };
    let codes = pdf.composite_font("F1", "20,864%", widths);
    pdf.page(place(
        "F1",
        10,
        &[
            (100, 700, codes[..8].to_vec()),
            (125, 700, codes[8..].to_vec()),
        ],
    ));
    assert_eq!(
        places(&first_page(&pdf.bytes())),
        ["20,8 @ 100, 700", "64% @ 125, 700"]
    );
}

#[test]
fn only_the_pages_asked_for_are_read_and_a_failing_one_is_named() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    pdf.bogus_encoding_font("F9");
    let line = |font: &str, text: &str| place(font, 10, &[(72, 700, win_ansi(text))]);
    pdf.page(line("F1", "un"));
    pdf.page(line("F9", "deux"));
    pdf.page(line("F1", "trois"));
    let bytes = pdf.bytes();
    let read =
        extract_placed_text(&bytes, &IngestLimits::default(), &[3, 2, 3, 9]).expect("it reads");
    assert_eq!(read.total_pages, 3);
    assert_eq!(read.failed_pages, [2]);
    let numbers: Vec<_> = read.pages.iter().map(|p| p.number).collect();
    assert_eq!(
        numbers,
        [3],
        "each page once, in order, and none past the end"
    );
    assert_eq!(places(&read.pages[0]), ["trois @ 72, 700"]);
}

/// The energy balance of 2021 is drawn sideways: each line runs up the page, or down it, and the
/// reader turns the sheet. A row is then a row, and a column stands under its heading.
#[test]
fn a_page_drawn_sideways_is_turned() {
    let sideways = |at: [i64; 6], text: &str| {
        vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 10.into()]),
            Operation::new("Tm", matrix(at)),
            Operation::new("Tj", vec![Object::string_literal(win_ansi(text))]),
            Operation::new("ET", vec![]),
        ]
    };
    // The page is 595 points wide and 842 high.
    let up = [
        sideways([0, 1, -1, 0, 100, 50], "Importation"),
        sideways([0, 1, -1, 0, 100, 300], "9 355"),
        sideways([0, 1, -1, 0, 120, 50], "Exportations"),
    ];
    let down = [
        sideways([0, -1, 1, 0, 495, 792], "Importation"),
        sideways([0, -1, 1, 0, 495, 542], "9 355"),
        sideways([0, -1, 1, 0, 475, 792], "Exportations"),
    ];
    for drawn in [up, down] {
        let mut pdf = Builder::new();
        pdf.helvetica("F1");
        pdf.page(drawn.concat());
        let page = first_page(&pdf.bytes());
        assert_eq!(
            places(&page),
            [
                "Importation @ 50, 495",
                "9 355 @ 300, 495",
                "Exportations @ 50, 475"
            ]
        );
        let figure = &page.pieces[1];
        let width = 4.0 * 5.56 + 2.78;
        assert!(
            (figure.right - figure.left - width).abs() < 0.02,
            "{figure:?}"
        );
    }
}

/// A chart has the name of its axis along its side. The page does not turn for it.
#[test]
fn a_word_along_the_side_does_not_turn_the_page() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let mut drawn = place(
        "F1",
        10,
        &[
            (72, 700, win_ansi("Production primaire")),
            (300, 700, win_ansi("3 484")),
        ],
    );
    drawn.extend([
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F1".into(), 10.into()]),
        Operation::new("Tm", matrix([0, 1, -1, 0, 40, 400])),
        Operation::new("Tj", vec![Object::string_literal(win_ansi("ktep"))]),
        Operation::new("ET", vec![]),
    ]);
    pdf.page(drawn);
    let page = first_page(&pdf.bytes());
    assert_eq!(
        places(&page)[..2],
        ["Production primaire @ 72, 700", "3 484 @ 300, 700"]
    );
}

#[test]
fn a_page_that_is_a_picture_has_no_pieces() {
    let mut pdf = Builder::new();
    pdf.image("Im1");
    pdf.page(draw("Im1", [595, 0, 0, 842, 0, 0]));
    assert!(first_page(&pdf.bytes()).pieces.is_empty());
}

/// A block of 64 KB drawn 200 times would be written out as 13 MB of placed copies.
#[test]
fn copies_of_a_block_are_paid_for_before_they_are_made() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let mut long = place("F1", 10, &[(10, 10, win_ansi("1"))]);
    // An operator no reader knows, with a long string to carry.
    let ballast = Object::string_literal(vec![b'x'; 64 << 10]);
    long.push(Operation::new("Zz", vec![ballast]));
    block(&mut pdf, "T1", long, None);
    let page = (0..200).flat_map(|_| draw("T1", [1, 0, 0, 1, 1, 1]));
    pdf.page(page.collect());
    let bytes = pdf.bytes();
    let with = |max_uncompressed_bytes| {
        let limits = IngestLimits {
            max_uncompressed_bytes,
            ..IngestLimits::default()
        };
        extract_placed_text(&bytes, &limits, &[1])
    };
    let refused = with(8 << 20);
    assert!(
        matches!(&refused, Err(PdfError::DecompressionBomb { .. })),
        "{refused:?}"
    );
    let read = with(64 << 20).expect("within the budget it is read");
    assert_eq!(
        read.pages[0].pieces.len(),
        1,
        "drawn in one place, read once"
    );
}

/// One call is bounded in pages, and says which it did not read.
#[test]
fn pages_past_the_most_of_one_call_are_named() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    for _ in 0..MAX_PAGES + 2 {
        pdf.page(place("F1", 10, &[(10, 10, win_ansi("7"))]));
    }
    let all: Vec<u32> = (1..=100).collect();
    let read = extract_placed_text(&pdf.bytes(), &IngestLimits::default(), &all).unwrap();
    assert_eq!(read.pages.len(), MAX_PAGES);
    assert_eq!(read.skipped_pages, [41, 42]);
    assert_eq!(read.total_pages, 42);
}

#[test]
fn what_is_not_a_pdf_is_refused_as_in_the_text_reader() {
    let refused = extract_placed_text(b"<html>", &IngestLimits::default(), &[1]);
    assert!(
        matches!(refused, Err(PdfError::Malformed { .. })),
        "{refused:?}"
    );
}

fn recorded(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../fixtures/publications/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).expect("the fixture is there")
}

/// `14 390,0`, `16 030,8` and `19 358,0` are three pieces of the bulletin of December 2025.
#[test]
fn the_recorded_bulletin_gives_each_amount_apart() {
    let page = first_page(&recorded("finances/bulletin-2025-12-page-6.pdf"));
    let texts: Vec<_> = page.pieces.iter().map(|p| p.text.trim()).collect();
    for amount in ["14 390,0", "16 030,8", "19 358,0", "19 424,3"] {
        assert!(
            texts.contains(&amount),
            "{amount} is not a piece: {texts:?}"
        );
    }
}

/// The table of the energy report's page 5 stands inside a block of its own.
#[test]
fn the_recorded_energy_page_keeps_a_row_on_one_line() {
    let page = first_page(&recorded("energiemines/conjoncture-2026-10-page-5.pdf"));
    let demand = page
        .pieces
        .iter()
        .find(|p| p.text.trim() == "DEMANDE")
        .expect("the row's label");
    let beside: Vec<_> = page
        .pieces
        .iter()
        .filter(|p| (p.up - demand.up).abs() < 2.6 && p.left > demand.right)
        .map(|p| p.text.trim())
        .collect();
    assert_eq!(beside, ["9639", "7525", "8134", "8697", "7%", "1%"]);
}
