//! Neighbouring numbers on a PDF page stay apart in its text (#615).
//!
//! Two causes glued them. pdf-extract 0.12.1 ignores glyph widths written as a range
//! (`first last width`), so every glyph of such a font counts as a full unit wide and the
//! gap before the next column disappears: the rainfall report of 2026-12-25 prints `20,8`
//! then `64%`, and the text read `20,864%`. And its text output puts a space only where the
//! next piece starts further right, while the budget bulletin of December 2025 draws its
//! columns from right to left: `14 390,0`, `16 030,8` and `19 358,0` read
//! `14 390,016 030,819 358,0`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, place, save};
use lopdf::content::Operation;
use lopdf::{Dictionary, Object, dictionary};
use tn_tabular::{IngestLimits, PdfError, extract_pdf_text};

/// Enough words for the page to read as text, on a line of their own.
const TITLE: &str = "Bulletin de la situation pluviométrique";

/// Read the one page of a document that draws `pieces` in a font of these `widths`.
fn page(alphabet: &str, widths: Dictionary, pieces: &[(i64, i64, &str)]) -> String {
    let bytes = document(alphabet, widths, pieces);
    let text = extract_pdf_text(&bytes, &IngestLimits::default()).expect("the page reads");
    text.pages[0].clone()
}

fn document(alphabet: &str, widths: Dictionary, pieces: &[(i64, i64, &str)]) -> Vec<u8> {
    let mut pdf = Builder::new();
    let all = format!("{TITLE}{alphabet}");
    let title = pdf.unicode_font("F1", TITLE);
    let codes = pdf.composite_font("F2", &all, widths);
    // Each character's two-byte code, looked up in the text the font was made from.
    let code = |c: char| {
        let at = all.chars().position(|x| x == c).unwrap() * 2;
        codes[at..at + 2].to_vec()
    };
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    let encoded: Vec<_> = pieces
        .iter()
        .map(|(x, y, text)| (*x, *y, text.chars().flat_map(code).collect()))
        .collect();
    operations.extend(place("F2", 10, &encoded));
    pdf.page(operations);
    pdf.bytes()
}

/// `/W [1 400 500]`: every glyph half a unit wide, written as one range.
fn one_range() -> Dictionary {
    dictionary! { "W" => vec![1.into(), 400.into(), 500.into()] }
}

/// The same widths, one by one: the form pdf-extract reads.
fn one_by_one() -> Dictionary {
    dictionary! { "W" => vec![1.into(), Object::Array(vec![500.into(); 400])] }
}

/// The two cells of the rainfall report: `20,8` is 20 points wide, and `64%` starts 5
/// points after it.
const RAINFALL: &[(i64, i64, &str)] = &[(100, 700, "20,8"), (125, 700, "64%")];

#[test]
fn a_width_range_leaves_the_gap_between_two_columns() {
    let text = page("20,864%", one_range(), RAINFALL);
    assert!(text.contains("20,8 64%"), "{text:?}");
}

#[test]
fn a_width_range_reads_like_the_same_widths_one_by_one() {
    assert_eq!(
        page("20,864%", one_range(), RAINFALL),
        page("20,864%", one_by_one(), RAINFALL)
    );
}

/// Producers keep the array in an object of its own, and mix the two forms in one array.
#[test]
fn a_width_array_kept_apart_or_mixed_is_read_too() {
    let mixed = dictionary! {
        "W" => vec![1.into(), Object::Array(vec![500.into()]), 2.into(), 400.into(), 500.into()]
    };
    let text = page("20,864%", mixed, RAINFALL);
    assert!(text.contains("20,8 64%"), "mixed: {text:?}");

    // The same document with every direct `/W` array moved to an object of its own.
    let bytes = document("20,864%", one_range(), RAINFALL);
    let mut doc = lopdf::Document::load_mem(&bytes).unwrap();
    let ids: Vec<_> = doc.objects.keys().copied().collect();
    let mut moved = 0;
    for id in ids {
        let Ok(dict) = doc.get_dictionary(id) else {
            continue;
        };
        let Ok(widths @ Object::Array(_)) = dict.get(b"W") else {
            continue;
        };
        let widths = widths.clone();
        let apart = doc.add_object(widths);
        doc.get_dictionary_mut(id).unwrap().set("W", apart);
        moved += 1;
    }
    assert_eq!(moved, 1);
    let text = extract_pdf_text(&save(doc), &IngestLimits::default()).unwrap();
    assert!(
        text.pages[0].contains("20,8 64%"),
        "apart: {:?}",
        text.pages[0]
    );
}

/// The budget bulletin: three amounts of one line, drawn from the right-hand column to the
/// left-hand one.
#[test]
fn columns_drawn_from_right_to_left_stay_apart() {
    let text = page(
        "14 390,016 030,819 358,0",
        one_by_one(),
        &[
            (300, 700, "14 390,0"),
            (240, 700, "16 030,8"),
            (180, 700, "19 358,0"),
        ],
    );
    assert!(text.contains("14 390,0 16 030,8 19 358,0"), "{text:?}");
}

/// An Arabic word drawn letter by letter from right to left moves left at every letter and
/// is still one word: only a gap separates.
#[test]
fn an_arabic_word_drawn_letter_by_letter_stays_one_word() {
    let text = page(
        "وزارة الفلاحة",
        one_by_one(),
        &[
            (300, 700, "و"),
            (295, 700, "ز"),
            (290, 700, "ا"),
            (285, 700, "ر"),
            (280, 700, "ة"),
            // The next word, after a gap of 4 points.
            (271, 700, "ا"),
            (266, 700, "ل"),
        ],
    );
    assert!(text.contains("وزارة ال"), "{text:?}");
}

/// Bold type imitated by drawing the text twice, half a point apart, is no new column.
#[test]
fn text_drawn_twice_in_place_gets_no_space() {
    let text = page(
        "20,8",
        one_by_one(),
        &[(100, 700, "20,8"), (100, 700, "20,8")],
    );
    assert!(text.contains("20,820,8"), "{text:?}");
}

/// Two numbers of one row, drawn with `matrix` as the text matrix apart from its place.
fn row_under(matrix: [i64; 4], before: Vec<Operation>, places: [(i64, i64); 2]) -> String {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    let codes = pdf.composite_font("F2", "20,864%", one_by_one());
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    operations.push(Operation::new("BT", vec![]));
    operations.push(Operation::new("Tf", vec!["F2".into(), 10.into()]));
    operations.extend(before);
    for ((x, y), piece) in places.into_iter().zip([0..8, 8..14]) {
        let mut operands: Vec<Object> = matrix.iter().map(|&n| n.into()).collect();
        operands.extend([x.into(), y.into()]);
        operations.push(Operation::new("Tm", operands));
        operations.push(Operation::new(
            "Tj",
            vec![Object::String(
                codes[piece].to_vec(),
                lopdf::StringFormat::Hexadecimal,
            )],
        ));
    }
    operations.push(Operation::new("ET", vec![]));
    pdf.page(operations);
    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).unwrap();
    text.pages[0].clone()
}

/// A wide table is often turned on its side: its rows run up the page.
#[test]
fn a_row_turned_on_its_side_keeps_its_gaps() {
    let text = row_under([0, 1, -1, 0], vec![], [(100, 200), (100, 225)]);
    assert!(text.contains("20,8 64%"), "{text:?}");
}

/// Condensed type: at half its width, `20,8` ends after 10 points, and `64%` starts 1 later.
#[test]
fn condensed_type_is_measured_as_it_is_drawn() {
    let half = vec![Operation::new("Tz", vec![50.into()])];
    let text = row_under([1, 0, 0, 1], half, [(100, 700), (111, 700)]);
    assert!(text.contains("20,8 64%"), "{text:?}");
}

/// A composite font has at most 65,536 character codes, so a wider range describes none.
#[test]
fn a_width_range_past_any_real_font_is_refused() {
    let wide = dictionary! { "W" => vec![1.into(), 70_000.into(), 500.into()] };
    let bytes = document("20,864%", wide, RAINFALL);
    match extract_pdf_text(&bytes, &IngestLimits::default()) {
        Err(PdfError::DecompressionBomb { reason }) => {
            assert!(reason.contains("width"), "{reason}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Writing ranges out glyph by glyph turns a few bytes into megabytes, so it is charged to
/// the budget the rest of the file is read under. A thousand fonts of 60,000 codes each
/// would hold several gigabytes.
#[test]
fn many_fonts_of_wide_ranges_are_refused_under_the_budget() {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    for number in 0..1_000 {
        let widths = dictionary! { "W" => vec![1.into(), 60_000.into(), 500.into()] };
        pdf.composite_font(&format!("G{number}"), "a", widths);
    }
    pdf.page(place("F1", 10, &[(72, 760, title)]));
    let bytes = pdf.bytes();
    assert!(matches!(
        extract_pdf_text(&bytes, &IngestLimits::default()),
        Err(PdfError::DecompressionBomb { .. })
    ));
}

/// The reason `pdf_widths` exists. When this fails, pdf-extract reads ranges itself and the
/// module can go.
#[test]
fn pdf_extract_still_ignores_width_ranges() {
    let bytes = document("20,864%", one_range(), RAINFALL);
    let text = pdf_extract::extract_text_from_mem(&bytes).unwrap();
    assert!(
        text.contains("20,864%"),
        "pdf-extract now reads width ranges ({text:?}): remove crates/tn-tabular/src/pdf_widths.rs"
    );
}

/// Draw two digits or more with a gap between the last two, and then `sign` at `at`. A letter is five
/// points wide.
fn number_with_a_gap(digits: &[&str], sign: &str, at: (i64, i64)) -> String {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    let all = "0123456789,.%";
    let codes = pdf.composite_font("F2", all, dictionary! { "DW" => 500 });
    let hex = |text: &str| {
        let codes = text.chars().flat_map(|c| {
            let from = all.chars().position(|x| x == c).unwrap() * 2;
            codes[from..from + 2].to_vec()
        });
        Object::String(codes.collect(), lopdf::StringFormat::Hexadecimal)
    };
    let at_place = |(x, y): (i64, i64)| {
        let place = [1, 0, 0, 1, x, y].map(Object::from);
        Operation::new("Tm", place.to_vec())
    };
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    operations.extend([
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F2".into(), 10.into()]),
        at_place((100, 700)),
    ]);
    match digits {
        // One string, with room after each digit.
        [one] => operations.extend([
            Operation::new("Tc", vec![5.into()]),
            Operation::new("Tj", vec![hex(one)]),
            Operation::new("Tc", vec![0.into()]),
        ]),
        // One command with a string for each part, and five points between two of them.
        parts => {
            let mut array = Vec::new();
            for part in parts {
                array.push(hex(part));
                array.push((-500).into());
            }
            operations.push(Operation::new("TJ", vec![Object::Array(array)]));
        }
    }
    operations.extend([
        at_place(at),
        Operation::new("Tj", vec![hex(sign)]),
        Operation::new("ET", vec![]),
    ]);
    pdf.page(operations);
    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("the page reads");
    text.pages[0].trim_start_matches(TITLE).trim().to_owned()
}

/// The rainfall list of 27 November 2026 draws `7,5` as `75` with room between the digits, and then the
/// comma into that room, in another font. Read in the order they are drawn, 7.5 mm became 75.
#[test]
fn a_decimal_sign_drawn_into_the_gap_of_its_number_is_read_there() {
    assert_eq!(number_with_a_gap(&["75"], ",", (105, 700)), "7,5");
    assert_eq!(number_with_a_gap(&["16", "5"], ",", (110, 700)), "16,5");
    assert_eq!(number_with_a_gap(&["16", "5"], ".", (110, 700)), "16.5");
}

/// A comma elsewhere belongs to no gap, another sign is no decimal sign, and a gap beside another sign than a
/// digit is no number's.
#[test]
fn a_sign_beside_a_number_stays_beside_it() {
    let parts = ["16", "5"];
    assert_eq!(number_with_a_gap(&parts, ",", (120, 700)), "16 5,");
    assert_eq!(number_with_a_gap(&parts, ",", (60, 700)), "16 5 ,");
    assert_eq!(number_with_a_gap(&parts, "%", (110, 700)), "16 5%");
    assert_eq!(number_with_a_gap(&parts, ",", (110, 660)), "16 5\n\n,");
    assert_eq!(number_with_a_gap(&["1%", "5"], ",", (110, 700)), "1% 5,");
}
