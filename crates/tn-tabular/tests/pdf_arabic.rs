//! Arabic on a PDF page, in the order it is read (#570).
//!
//! The producers of the ministries' reports draw a line of Arabic in runs. The letters of a run go
//! from its left edge to its right one, so the last letter comes first in the file. The runs go
//! from the right of the line to its left, so they already follow each other as they are read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, LAM_ALEF, place};
use lopdf::dictionary;
use tn_tabular::{IngestLimits, PdfError, PdfText, extract_pdf_text, extract_placed_text};

/// Enough words for the page to read as text, on a line of their own.
const TITLE: &str = "Bulletin de la situation pluviométrique";

/// One page with these runs, each at its left edge, in the order they are drawn. A letter is five
/// points wide and the type ten points high.
fn document(runs: &[(i64, i64, &str)]) -> Vec<u8> {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    let all: String = runs.iter().map(|(_, _, text)| *text).collect();
    let codes = pdf.composite_font("F2", &all, dictionary! { "DW" => 500 });
    let code = |c: char| {
        let at = all.chars().position(|x| x == c).unwrap() * 2;
        codes[at..at + 2].to_vec()
    };
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    let encoded: Vec<_> = runs
        .iter()
        .map(|(x, y, text)| (*x, *y, text.chars().flat_map(code).collect()))
        .collect();
    operations.extend(place("F2", 10, &encoded));
    pdf.page(operations);
    pdf.bytes()
}

fn read(runs: &[(i64, i64, &str)]) -> PdfText {
    extract_pdf_text(&document(runs), &IngestLimits::default()).expect("the page reads")
}

/// What the page says after its title.
fn page(runs: &[(i64, i64, &str)]) -> String {
    let text = read(runs);
    text.pages[0].trim_start_matches(TITLE).trim().to_owned()
}

/// `الإدارة العامة للموارد المائية`, as the rainfall report draws it.
#[test]
fn a_line_drawn_from_its_left_edge_is_read_from_its_right_one() {
    assert_eq!(
        page(&[(100, 700, "ةيئاملا دراوملل ةماعلا ةرادإلا")]),
        "الإدارة العامة للموارد المائية"
    );
}

/// The finance law of 2027: `لسنة`, then the year to its left, then `كما يلي`.
#[test]
fn runs_that_follow_each_other_leftward_keep_their_order() {
    assert_eq!(
        page(&[
            (400, 700, " ةنسل"),
            (380, 700, "2027"),
            (340, 700, "يلي امك ")
        ]),
        "لسنة 2027 كما يلي"
    );
}

/// The same law draws `الهبات` as its first letter and then the rest of the word.
#[test]
fn a_word_drawn_in_two_runs_stays_one_word() {
    assert_eq!(
        page(&[(400, 700, "ا"), (370, 700, " تابهل"), (300, 700, "350.000")]),
        "الهبات 350.000"
    );
}

/// Letter by letter from the right, a word is already in order.
#[test]
fn a_word_drawn_letter_by_letter_from_the_right_is_left_as_it_is() {
    assert_eq!(
        page(&[(300, 700, "س"), (295, 700, "ن"), (290, 700, "ة")]),
        "سنة"
    );
}

/// The law draws a word with a vowel mark in three strings, and the mark reaches over the letter
/// after it. The strings still go from left to right.
#[test]
fn a_mark_that_overlaps_the_next_letter_does_not_end_the_run() {
    assert_eq!(
        page(&[(300, 700, "ف"), (305, 700, "\u{0651}"), (308, 700, "رصتلا")]),
        "التصر\u{0651}ف"
    );
    // The mark can also begin to the right of the letter it stands before.
    assert_eq!(
        page(&[(300, 700, "ة"), (304, 700, "\u{E825}"), (303, 700, "صتخملا")]),
        "المختصة"
    );
}

/// `الفصل (1) جديد`: a bracket is drawn as the mirror image of the one that is meant.
#[test]
fn a_bracket_drawn_on_its_own_is_turned_with_the_line() {
    assert_eq!(
        page(&[
            (400, 700, " لصفلا"),
            (395, 700, ")"),
            (390, 700, "1"),
            (385, 700, "("),
            (355, 700, "ديدج "),
        ]),
        "الفصل (1) جديد"
    );
}

/// `خلال`, whose middle is one sign for two letters. The character map gives them in the order
/// they are read, between letters that stand in the order they are drawn.
#[test]
fn a_sign_for_two_letters_keeps_them_in_order() {
    let word = format!("ةنس ل{LAM_ALEF}خ");
    assert_eq!(page(&[(300, 700, &word)]), "خلال سنة");
}

/// A row of a table with its label in French on the left and in Arabic on the right. The columns
/// stay in the order they are drawn, also when they stand close to the Arabic label.
#[test]
fn the_columns_of_a_row_keep_their_order() {
    let row = |label: i64| {
        page(&[
            (72, 700, "Droits"),
            (200, 700, "14 390,0"),
            (248, 700, "16 030,8"),
            (label, 700, "ةينطولا ميلاعملا"),
        ])
    };
    assert_eq!(row(340), "Droits 14 390,0 16 030,8 المعاليم الوطنية");
    assert_eq!(row(296), "Droits المعاليم الوطنية 14 390,0 16 030,8");
}

/// Lines in French come out as before, brackets and signs included.
#[test]
fn a_line_without_arabic_is_not_touched() {
    assert_eq!(
        page(&[
            (300, 700, "(1)"),
            (200, 700, "-12,5 %"),
            (100, 700, "Total <")
        ]),
        "(1) -12,5 % Total <"
    );
}

/// The labels of a chart, drawn over each other: the second starts to the left of the first and
/// the third where the second ends. Without Arabic every piece is measured on its own.
#[test]
fn labels_that_overlap_are_told_apart_as_before() {
    assert_eq!(
        page(&[(110, 700, "76"), (98, 700, "7"), (103, 700, "5")]),
        "76 75"
    );
}

/// A reader that needs the places gets the letters as they stand, the sign for two letters
/// included, so that one rule turns the whole.
#[test]
fn a_placed_piece_holds_its_letters_from_left_to_right() {
    let word = format!("ل{LAM_ALEF}خ");
    let bytes = document(&[(300, 700, &word)]);
    let placed = extract_placed_text(&bytes, &IngestLimits::default(), &[1]).expect("read");
    let piece = placed.pages[0].pieces.last().expect("the word");
    assert_eq!(piece.text, "لالخ");
    assert_eq!(tn_mcp_common::reading_order(&piece.text), "خلال");
}

/// One sign can stand for eighteen letters, so turning a page can make it longer. It still ends at
/// the limit of a page.
#[test]
fn a_page_that_grows_when_it_is_turned_stops_at_its_limit() {
    let limits = IngestLimits {
        max_cell_bytes: 4_096,
        ..IngestLimits::default()
    };
    let long = "\u{FDFA}".repeat(1_300);
    let text = extract_pdf_text(&document(&[(10, 700, &long)]), &limits).expect("read");
    let page = &text.pages[0];
    assert!(page.ends_with("[… page truncated]"), "{}", page.len());
    assert!(page.len() < 4_096 + 64, "{}", page.len());
}

/// The finance law heads two columns `(قديم)` and `(جديد)`, and draws the right-hand bracket of each
/// before the word. Which way it faces shows once the line is complete.
#[test]
fn a_bracket_drawn_before_its_word_is_settled_at_the_end_of_the_line() {
    assert_eq!(
        page(&[
            (230, 700, ")"),
            (205, 700, "(ميدق"),
            (230, 680, ")"),
            (205, 680, "(ديدج"),
        ]),
        "(قديم)\n(جديد)"
    );
}

/// The caller has to be able to say that the order is not the file's.
#[test]
fn a_page_whose_arabic_was_turned_is_named() {
    let turned = |runs: &[(i64, i64, &str)]| read(runs).turned_pages;
    assert_eq!(turned(&[(100, 700, "ةنس")]), [1]);
    assert!(turned(&[(100, 700, "Total 14 390,0")]).is_empty());
    // Drawn letter by letter from the right, the text is in the file's own order.
    assert!(turned(&[(300, 700, "س"), (295, 700, "ن"), (290, 700, "ة")]).is_empty());
}

/// The rainfall list of 6 November 2026. The names of its towns are in a font with a wrong map.
const TOWNS: [(i64, i64, &str); 6] = [
    (300, 700, "‡]ˆÇÖ]<Ý^·"),
    (260, 700, "31"),
    (200, 700, "íéfé×Î"),
    (160, 700, "28"),
    (100, 700, "íè…]ç]"),
    (60, 700, "1"),
];

#[test]
fn a_name_no_one_can_read_is_marked_and_counted() {
    let text = read(&TOWNS);
    let page = text.pages[0].trim_start_matches(TITLE).trim();
    assert_eq!(page, "[unreadable] 31 [unreadable] 28 [unreadable] 1");
    assert_eq!(text.unreadable_words, [(1, 3)]);
    assert!(read(&TOWNS[1..2]).unreadable_words.is_empty());
}

/// The half-yearly budget reports of 2022: their fonts draw `ي` and `ب` inside a word and give
/// them no letter. The font of a monthly bulletin does the same for the dots of a `ي`, which are
/// a sign of their own beside a letter that has its name.
#[test]
fn a_letter_that_the_font_does_not_name_leaves_a_gap_and_a_mark_none() {
    const LETTER: [u8; 2] = [0x0F, 0xFE];
    const DOTS: [u8; 2] = [0x0F, 0xFF];
    let word = "تاناالبين";
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    let widths = dictionary! {
        "DW" => 500,
        "W" => vec![0x0FFF.into(), lopdf::Object::Array(vec![125.into()])],
    };
    let codes = pdf.composite_font("F2", word, widths);
    let code = |c: char| {
        let at = word.chars().position(|x| x == c).unwrap() * 2;
        codes[at..at + 2].to_vec()
    };
    // `البيانات` from its left edge, without its `ي`, and `بين` with the dots drawn alone.
    let mut gap: Vec<u8> = "تانا".chars().flat_map(code).collect();
    gap.extend(LETTER);
    gap.extend("بلا".chars().flat_map(code));
    let mut dots: Vec<u8> = "ني".chars().flat_map(code).collect();
    dots.extend(DOTS);
    dots.extend(code('ب'));
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    operations.extend(place("F2", 10, &[(300, 700, gap), (200, 700, dots)]));
    pdf.page(operations);
    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("the page reads");
    assert_eq!(
        text.pages[0].trim_start_matches(TITLE).trim(),
        "الب\u{FFFD}انات بين"
    );
    assert_eq!(text.words_with_gaps, [(1, 1)]);
    assert!(text.unreadable_words.is_empty());
}

/// A document without a word that can be read is neither a text nor a scan.
#[test]
fn a_document_that_cannot_be_read_at_all_is_refused_for_what_it_is() {
    let mut pdf = Builder::new();
    let codes = pdf.unicode_font("F1", "íéfé×Î íè…]ç] áæ‚ÛÂ íéÖ^ÛÖ] h^fÖ]<‡^¥");
    pdf.page(place("F1", 10, &[(72, 700, codes)]));
    let refused = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).unwrap_err();
    assert!(
        matches!(refused, PdfError::UnreadableFonts { pages: 1 }),
        "{refused}"
    );
}

/// The finance law of 2019 as its file holds it. The font writes `ة` for `ا`, and its figures are
/// wrong too: `10 702 000 000` on the page comes as `111 111 219 01`.
const LAW_OF_2019: &str = "ةلمقابي ةلملية ما ةاءةتةو وةلم ما وةا اوةو وةلمـمةخنل ةلمصلئة \
    وةلقروض بما جمل ي ءينا موة ء ةلعنوة ةاول ءينا موة ء ةلعنوة ةلثا ي ءينا موة ء ةلحساباو \
    ةلصاصة ف ةلصيينة ءينا وزع هذه ةلممةخنل وفقا لجمول";

/// The first lines of the finance law of 2016, whose font writes `١` for `ي` and other letters for
/// most of the rest.
const LAW_OF_2016: &str = "ِششٚع لبْٔٛ اٌّب١ٌخ ٌغٕخ أزىبَ ا١ٌّضا١ٔخ اٌفظً الأٚي: ٣وفض \
    ثبَُ٘جخ ا٠ُ ٍ٘خ ٣ٝجو٠ ٓوفظب ك٢ إٔ ٣َزقِض ُلبئلح \
    ٤ٓيا٤ٗخ اُلُٝخ أُوبث٤غ أُزؤر٤خ ٖٓ الأكاءاد ٝاُؼوائت ٝأُؼب٤ُٔٞالأربٝاد ٝأُلاف٤َ \
    أُقزِلخ ٝاُووٝع ثٔب عِٔزـٚ ك٣٘به ٓجٞثـخ ًٔب ٢ِ٣: - \
    ٓٞاهك اُؼ٘ٞإ الأٍٝ";

/// `ة` and `ى` end a word. A document whose font puts them elsewhere cannot be read, however
/// much of it looks like Arabic, and the reader cannot tell its right figures from its wrong ones.
#[test]
fn a_document_whose_font_names_other_letters_is_refused() {
    let drawn = |text: &str| -> String { text.chars().rev().collect() };
    let document = |text: &str| document(&[(20, 700, &drawn(text))]);
    let read = |text: &str| extract_pdf_text(&document(text), &IngestLimits::default());
    let refused = read(LAW_OF_2019).unwrap_err();
    assert!(
        matches!(refused, PdfError::UnreadableFonts { pages: 1 }),
        "{refused}"
    );
    assert!(refused.to_string().contains("figures"), "{refused}");
    let refused = read(LAW_OF_2016).unwrap_err();
    assert!(
        matches!(refused, PdfError::UnreadableFonts { pages: 1 }),
        "{refused}"
    );

    // Two words that the producer ran together have such a letter inside, and are no fault of
    // the font: three in 36 on a page of the half-yearly report of December 2023.
    let mut right = "ميزانية الدولة لسنة كما يلي ".repeat(6);
    right.push_str("ميزانيةالدولة ميزانيةالدولة");
    assert!(read(&right).is_ok());
}

/// The draft of the finance law of 2017: most of its words have no letters, and the others are
/// pieces of words between signs. What is left of it is no text.
#[test]
fn a_document_with_most_of_its_words_missing_is_refused() {
    let mut lines: Vec<(i64, i64, &str)> = Vec::new();
    for y in 0..12 {
        lines.push((300, 700 - 20 * y, "\0\0ةن\0"));
        lines.push((200, 700 - 20 * y, "\0\0\0\0"));
        lines.push((100, 700 - 20 * y, "13700"));
    }
    let refused = extract_pdf_text(&document(&lines), &IngestLimits::default()).unwrap_err();
    assert!(
        matches!(refused, PdfError::UnreadableFonts { pages: 1 }),
        "{refused}"
    );
    // A list of places in such a font, with its figures and headings, is still worth reading.
    for (at, line) in lines.iter_mut().enumerate() {
        if at % 3 == 0 {
            line.2 = "ةنسل";
        }
    }
    let list = extract_pdf_text(&document(&lines), &IngestLimits::default()).expect("a list");
    assert_eq!(list.unreadable_words, [(1, 12)]);
}

/// A vowel mark with a code of its own that stands alone in an Arabic line is not a word.
#[test]
fn a_mark_drawn_on_its_own_leaves_no_trace() {
    assert_eq!(
        page(&[
            (200, 700, "ﻻأ "),
            (190, 700, "\u{E825}"),
            (150, 700, "متي ")
        ]),
        page(&[(200, 700, "ﻻأ "), (150, 700, "متي ")]),
    );
}

/// A file the agriculture observatory published, from `fixtures/publications/onagri`.
fn recorded(name: &str) -> PdfText {
    let path = format!("../../fixtures/publications/onagri/{name}");
    let bytes = std::fs::read(path).expect("the recording is there");
    extract_pdf_text(&bytes, &IngestLimits::default()).expect("the report has text")
}

/// The lines of a page that are not blank, each with single spaces.
fn lines(page: &str) -> Vec<String> {
    page.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

/// The headings of the full daily report, typed from the page.
#[test]
fn the_headings_of_the_recorded_rainfall_report_are_read() {
    let text = recorded("pluviometrie-2026-12-25.pdf");
    let page = text.pages.join("\n");
    for heading in [
        "وزارة الفلاحة و الموارد المائية و الصيد البحري",
        "الإدارة العامة للموارد المائية",
        "كميات الامطار ببعض المحطات الفرعية :",
    ] {
        assert!(page.contains(heading), "{heading} is not in {page}");
    }
    assert!(text.unreadable_words.is_empty());
}

/// Three lists of the last 24 hours. Their stations or their governorates are in a font that
/// names no letters, and the rest is typed from the page.
#[test]
fn the_unreadable_names_of_the_recorded_rainfall_lists_are_marked() {
    let june = recorded("pluies-24h-2026-06-25.pdf");
    assert_eq!(
        lines(&june.pages[0])[..9],
        [
            "كميات الأمطار المسجلة بحساب المليمتر",
            "خلال 24 ساعة الفارطة",
            "الولاية المحطات كميات الأمطار (مم) القصرين",
            "[unreadable] 28 [unreadable] 3 [unreadable] 1 قفصة",
            "[unreadable] 14 [unreadable] 9,5 [unreadable] 3 بنزرت",
            "[unreadable] 9 باجة",
            "[unreadable] 3 [unreadable] 0,8 قبلي",
            "[unreadable] 2 توزر",
            "[unreadable] 1,5",
        ]
    );
    let october = recorded("pluies-24h-2026-10-23.pdf");
    assert_eq!(
        lines(&october.pages[0])[3..6],
        [
            "صدغيان 50 جربة حومة السوق 43 جربة ميدون 10 جربة أجيم 2 [unreadable]",
            "طبرقة 7,3 عين دراهم 2 بوسالم 0,7 [unreadable]",
            "نفزة 3 عمدون 2 بــاجة الشمالية 1,8 مجاز الباب 1 [unreadable]",
        ]
    );
    let november = recorded("pluies-24h-2026-11-06.pdf");
    // One mark for each of the 24 stations of the list.
    assert_eq!(november.pages[0].matches("[unreadable]").count(), 24);
    for report in [june, october, november] {
        assert_eq!(report.unreadable_words.len(), 1);
        assert_eq!(report.turned_pages, [1]);
    }
}
