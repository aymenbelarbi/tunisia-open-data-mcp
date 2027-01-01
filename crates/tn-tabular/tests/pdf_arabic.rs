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

/// Three lists of the last 24 hours, typed from the images of their pages. The fonts of their stations
/// or of their governorates are of the family Sultan, whose maps name Latin signs (#657).
#[test]
fn the_names_drawn_in_the_sultan_fonts_are_read() {
    let june = recorded("pluies-24h-2026-06-25.pdf");
    assert_eq!(
        lines(&june.pages[0])[2..9],
        [
            "الولاية المحطات كميات الأمطار (مم) القصرين",
            "ماجل بلعباس 28 فريانة 3 سبيبة 1 قفصة",
            "أم العرائس 14 قفصة 9,5 الرديف 3 بنزرت",
            "ماطر 9 باجة",
            "تبرسق 3 بــاجة الشمالية 0,8 قبلي",
            "السقي أم علي 2 توزر",
            "الشبيكة 1,5",
        ]
    );
    let october = recorded("pluies-24h-2026-10-23.pdf");
    assert_eq!(
        lines(&october.pages[0])[2..9],
        [
            "الولاية المحطات كميات الأمطار (مم) مدنين",
            "صدغيان 50 جربة حومة السوق 43 جربة ميدون 10 جربة أجيم 2 جندوبة",
            "طبرقة 7,3 عين دراهم 2 بوسالم 0,7 باجة",
            "نفزة 3 عمدون 2 بــاجة الشمالية 1,8 مجاز الباب 1 أريانة",
            "المنيهلة 1 شرفش 1 سيدي ثابت 1 تونس",
            "بوشوشة 1 تونس المنوبية 1 منوبة",
            "منوبة المدينة 0,5",
        ]
    );
    let november = recorded("pluies-24h-2026-11-06.pdf");
    let page = lines(&november.pages[0]).join(" ");
    for of_one_governorate in [
        "نابل حمام الغزاز 31 قليبية 28 الهوارية 1 باجة",
        "باجة سد كساب 9 بــاجة الشمالية 4 عمدون 3 تيبار 1 نفزة 1 تبرسق 1 مجاز الباب 1 بنزرت",
        "بنزرت سجنان 4,1 سيدي أحمد 1,6 ماطر 0,4 تينجة 0,3 جندوبة",
        "جندوبة جندوبة 3,2 فرنانة 1,5 بلطة بوعوان 1 بوسالم 1 القيروان",
        "القيروان حفوز 3 العلا 1 منوبة طـبربة 2 الجديدة 2 زغوان بئر مشارقة 1 الكاف قلعة سنان 1",
    ] {
        assert!(
            page.contains(of_one_governorate),
            "{of_one_governorate} is not in {page}"
        );
    }
    // The commas of this list are signs of the same font, each drawn after its two digits.
    let decimals = recorded("pluies-24h-2026-11-27.pdf");
    let page = lines(&decimals.pages[0]).join(" ");
    for of_one_governorate in [
        "زغوان الجبيبنة 3 النظور 20 الجوف 8 صواف 8 الزريبة 7,5 الفحص 7 سد بئر مشارقة 5 سيدي بوبكر 5 زغوان 3,5",
        "القيروان عين جلولة 18 السبيخة 16 القيروان 14,4 حفوز 14 العلم 13 العلا 11 سد نبهانة 10",
        "سد سيدي سعد 7,1 حاجب العيون 6 سد الهوارب 5,8 نصر الله 1 نابل قربة 16,5 الحمامات 16",
    ] {
        assert!(
            page.contains(of_one_governorate),
            "{of_one_governorate} is not in {page}"
        );
    }
    for report in [june, october, november] {
        assert!(report.unreadable_words.is_empty());
        assert!(report.words_with_gaps.is_empty());
        assert_eq!(report.turned_pages, [1]);
    }
}

/// A page whose words are in one font with this name and these codes, each with the sign its map
/// gives it. The second word stands alone, so that it is a word of its own.
fn drawn_in(font: &str, words: [&[(u16, &str)]; 2]) -> PdfText {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    pdf.named_font("F2", font, &words.concat());
    let codes = |word: &[(u16, &str)]| {
        word.iter()
            .flat_map(|(code, _)| code.to_be_bytes())
            .collect()
    };
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    operations.extend(place(
        "F2",
        10,
        &[(300, 700, codes(words[0])), (100, 700, codes(words[1]))],
    ));
    pdf.page(operations);
    extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("the page reads")
}

/// `باجة` and `المطر`, from their left edges, as the rainfall lists map them. The second has one glyph for
/// `لم`.
const BEJA: [(u16, &str); 4] = [(206, "í"), (83, "q"), (64, "^"), (71, "e")];
const RAIN: [(u16, &str); 4] = [(103, "†"), (237, "Ş"), (154, "¹"), (63, "]")];

fn after_title(text: &PdfText) -> &str {
    text.pages[0].trim_start_matches(TITLE).trim()
}

/// The maps differ from file to file, and the glyphs do not: the letters come from the codes.
#[test]
fn every_name_of_the_sultan_fonts_is_known_with_and_without_its_tag() {
    for font in [
        "NLAKPC+Sultannormal",
        "DMCMML+Sultanbold",
        "ABCDEF+Sultan-normal",
        "Sultan-bold",
    ] {
        let text = drawn_in(font, [&BEJA, &RAIN]);
        assert_eq!(after_title(&text), "باجة المطر", "{font}");
        assert!(text.unreadable_words.is_empty(), "{font}");
    }
}

/// The same codes in a font of another name are glyphs of that font.
#[test]
fn a_font_of_another_name_is_left_as_it_is() {
    for font in ["ABCDEF+Sultana", "ABCDEF+Arial", "Sultannormal+Arial"] {
        let text = drawn_in(font, [&BEJA, &RAIN]);
        assert_eq!(after_title(&text), "íq^e †Ş¹]", "{font}");
    }
}

/// A map that names Arabic letters was written by a program that knew them.
#[test]
fn a_sultan_font_that_names_its_letters_is_left_as_it_is() {
    let named = [(206, "ة"), (83, "ن"), (64, "س"), (71, "ل")];
    let text = drawn_in("ABCDEF+Sultannormal", [&named, &RAIN]);
    assert!(
        after_title(&text).starts_with("لسنة"),
        "{}",
        after_title(&text)
    );
}

/// Two fonts can share one map, and only one of them be of this family.
#[test]
fn a_map_shared_with_a_font_of_another_name_is_left_as_it_is() {
    let mut pdf = Builder::new();
    let title = pdf.unicode_font("F1", TITLE);
    pdf.named_font("F2", "ABCDEF+Sultannormal", &[BEJA, RAIN].concat());
    pdf.same_map_as("F3", "F2", "ABCDEF+Arial");
    let codes = |word: [(u16, &str); 4]| {
        word.iter()
            .flat_map(|(code, _)| code.to_be_bytes())
            .collect()
    };
    let mut operations = place("F1", 10, &[(72, 760, title)]);
    operations.extend(place(
        "F3",
        10,
        &[(300, 700, codes(BEJA)), (100, 700, codes(RAIN))],
    ));
    pdf.page(operations);
    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("the page reads");
    assert_eq!(after_title(&text), "íq^e †Ş¹]");
}

/// The family has more glyphs than these files show. One without a letter in the table leaves a gap.
#[test]
fn a_glyph_that_the_table_lacks_leaves_a_gap() {
    let with_a_gap = [(206, "í"), (240, "q"), (64, "^"), (71, "e")];
    let text = drawn_in("ABCDEF+Sultannormal", [&with_a_gap, &RAIN]);
    assert_eq!(after_title(&text), "با\u{FFFD}ة المطر");
    assert_eq!(text.words_with_gaps, [(1, 1)]);
}
