//! Digits that a font names wrongly, and numbers drawn in pieces (#578).
//!
//! Word 2013 wrote the ministry's half-yearly budget reports of 2017 to 2020. On their pages the
//! figures are right, and in their fonts `2` is named `7` or `9`: the program took the letters of a
//! year from its text in reverse. No reader of the text can see that anything is wrong.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, place};
use lopdf::dictionary;
use tn_tabular::{IngestLimits, extract_pdf_text, extract_placed_text};

/// A map with these entries, some of them as a range with a list, as Word writes them.
fn map(entries: &[(u16, &str)], range: Option<(u16, &[&str])>) -> String {
    let hex = |text: &str| -> String { text.encode_utf16().map(|u| format!("{u:04X}")).collect() };
    let mut cmap =
        String::from("begincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    cmap.push_str(&format!("{} beginbfchar\n", entries.len()));
    for (code, text) in entries {
        cmap.push_str(&format!("<{code:04X}> <{}>\n", hex(text)));
    }
    cmap.push_str("endbfchar\n");
    if let Some((first, texts)) = range {
        let last = first + u16::try_from(texts.len()).unwrap() - 1;
        let list: Vec<String> = texts
            .iter()
            .map(|text| format!("<{}>", hex(text)))
            .collect();
        let list = list.join(" ");
        cmap.push_str(&format!(
            "1 beginbfrange\n<{first:04X}> <{last:04X}> [{list}]\nendbfrange\n"
        ));
    }
    cmap.push_str("endcmap\nend\nend\n");
    cmap
}

/// What a page says that draws these runs of codes, each at its left edge, ten points high.
fn page(cmap: &str, runs: &[(i64, &[u16])]) -> String {
    let mut pdf = Builder::new();
    pdf.composite_with_map("F1", cmap.to_owned(), dictionary! { "DW" => 500 });
    let title = pdf.unicode_font("F2", TITLE);
    let runs: Vec<_> = runs
        .iter()
        .map(|(x, codes)| {
            (
                *x,
                700,
                codes.iter().flat_map(|c| c.to_be_bytes()).collect(),
            )
        })
        .collect();
    let mut operations = place("F2", 10, &[(72, 760, title)]);
    operations.extend(place("F1", 10, &runs));
    pdf.page(operations);
    let bytes = pdf.bytes();
    let text = extract_pdf_text(&bytes, &IngestLimits::default()).expect("the page reads");
    // The tables are read from the same letters.
    let placed =
        extract_placed_text(&bytes, &IngestLimits::default(), &[1]).expect("the page reads");
    let pieces: String = placed.pages[0]
        .pieces
        .iter()
        .map(|p| p.text.as_str())
        .collect();
    let digits = |text: &str| {
        let mut digits: Vec<char> = text.chars().filter(char::is_ascii_digit).collect();
        digits.sort_unstable();
        digits
    };
    let read = text.pages[0].trim_start_matches(TITLE).trim().to_owned();
    assert_eq!(digits(&pieces), digits(&read), "{pieces}");
    read
}

const TITLE: &str = "Rapport semestriel sur l'exécution du budget";

/// The bold Times New Roman of the report of June 2017, and the footer that every page repeats.
#[test]
fn a_year_that_the_font_names_backwards_is_read_as_it_is_drawn() {
    let june_2017 = map(
        &[(0x03, " "), (0x10, "-"), (0x1A, "2")],
        Some((0x13, &["1", "0", "7"])),
    );
    assert_eq!(
        page(&june_2017, &[(300, &[0x15, 0x13, 0x14, 0x1A])]),
        "2017"
    );
    // The Arial of the report of June 2020 gives five digits to ten codes.
    let june_2020 = map(
        &[(0x03, " "), (0x0F, ",")],
        Some((0x13, &["0", "1", "2", "1", "2", "8", "2", "7", "5", "9"])),
    );
    assert_eq!(
        page(&june_2020, &[(300, &[0x16, 0x17, 0x18, 0x19, 0x0F, 0x1B])]),
        "3456,8"
    );
    // The digits of Calibri stand elsewhere.
    let calibri = map(&[(0x03, " "), (0x3EC, "2"), (0x3EE, "0")], None);
    assert_eq!(
        page(&calibri, &[(300, &[0x3EE, 0x3EC, 0x3EE, 0x3EC])]),
        "2020"
    );
}

/// The signs beside the digits are named from the same reversed text.
#[test]
fn a_comma_that_such_a_font_calls_a_digit_is_a_comma() {
    let cmap = map(
        &[
            (0x03, " "),
            (0x0F, "4"),
            (0x13, "1"),
            (0x14, "0"),
            (0x15, "9"),
        ],
        None,
    );
    assert_eq!(page(&cmap, &[(300, &[0x15, 0x0F, 0x14])]), "2,1");
}

/// The report of the national centre for cultural communication for 2023, in the font AlBattar:
/// its space has the code 5, so its digits begin at 21.
#[test]
fn the_digits_stand_where_the_space_tells() {
    let cmap = map(&[(0x05, " "), (0x15, "2"), (0x17, "0"), (0x18, "2")], None);
    assert_eq!(page(&cmap, &[(300, &[0x17, 0x15, 0x17, 0x18])]), "2023");
    // Without a space to tell, digits on both sides of the usual ten codes stay as they are.
    let cmap = map(&[(0x15, "2"), (0x17, "0"), (0x18, "9"), (0x1E, "3")], None);
    assert_eq!(page(&cmap, &[(300, &[0x17, 0x15])]), "02");
}

/// The Arial of the report of June 2017 calls its `9` a point. The brackets and signs around the
/// digits are in their places, and so tell what the digits are.
#[test]
fn the_signs_around_the_digits_tell_their_order() {
    let cmap = map(
        &[
            (0x03, " "),
            (0x0B, "("),
            (0x0C, ")"),
            (0x10, "-"),
            (0x11, "."),
        ],
        Some((0x13, &["0", "1", "2", "1", "2", "1", "2", "2", "2", "."])),
    );
    assert_eq!(
        page(&cmap, &[(300, &[0x15, 0x13, 0x14, 0x1C, 0x11, 0x18])]),
        "2019.5"
    );
}

/// Where the codes are not known to be those of the fonts above, the map is all there is.
#[test]
fn a_font_with_codes_of_its_own_keeps_its_map() {
    // A letter among the ten codes: the font counts its signs in another order.
    let own = map(&[(0x13, "1"), (0x14, "0"), (0x15, "A"), (0x16, "7")], None);
    assert_eq!(page(&own, &[(300, &[0x13, 0x14, 0x16])]), "107");
    // The space has another code than such a font gives it.
    let own = map(&[(0x20, " "), (0x03, "B"), (0x13, "1"), (0x14, "0")], None);
    assert_eq!(page(&own, &[(300, &[0x13, 0x14])]), "10");
    // Other codes altogether, in the order the digits were first used.
    let own = map(&[(0x51, "2"), (0x52, "0"), (0x53, "1")], None);
    assert_eq!(page(&own, &[(300, &[0x51, 0x52, 0x53])]), "201");
    // One digit alone tells nothing about the others.
    let own = map(&[(0x15, "7")], None);
    assert_eq!(page(&own, &[(300, &[0x15])]), "7");
}

/// The report of June 2017 draws `2017` as `7` and then, to its left, `201`.
#[test]
fn a_number_drawn_from_its_end_is_put_together() {
    let right: Vec<(u16, String)> = (0..10).map(|n| (0x13 + n, n.to_string())).collect();
    let mut entries: Vec<(u16, &str)> = right.iter().map(|(c, t)| (*c, t.as_str())).collect();
    entries.extend([
        (0x03, " "),
        (0x0F, ","),
        (0x100, "ة"),
        (0x101, "ن"),
        (0x102, "س"),
    ]);
    let cmap = map(&entries, None);
    let year: &[(i64, &[u16])] = &[
        (300, &[0x100, 0x101, 0x102]),
        (285, &[0x03]),
        (280, &[0x1A]),
        (265, &[0x15, 0x13, 0x14]),
    ];
    assert_eq!(page(&cmap, year), "سنة 2017");
    // The same with the comma of a decimal number on either side of the cut.
    assert_eq!(
        page(&cmap, &[(280, &[0x0F, 0x18]), (270, &[0x14, 0x15])]),
        "12,5"
    );
    assert_eq!(
        page(&cmap, &[(280, &[0x18]), (265, &[0x14, 0x15, 0x0F])]),
        "12,5"
    );
    // Three pieces.
    assert_eq!(
        page(
            &cmap,
            &[(280, &[0x1A]), (275, &[0x14]), (265, &[0x15, 0x13])]
        ),
        "2017"
    );
    // The page itself has the decimals on the wrong side: the order of the file is the better one.
    assert_eq!(
        page(&cmap, &[(280, &[0x14, 0x18, 0x0F]), (275, &[0x19])]),
        "15,6"
    );
    // Two numbers with a gap between them are two numbers.
    assert_eq!(
        page(&cmap, &[(280, &[0x1A]), (255, &[0x15, 0x13, 0x14])]),
        "7 201"
    );
}
