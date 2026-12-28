//! Lines, columns and checks: how pieces of text become a table, or a refusal (#568).
//!
//! The recorded pages are compared with what Poppler reads at the same places, in
//! `the_recorded_pages_read_as_a_second_reader_reads_them`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use tn_tabular::pdf_table::{
    Columns, PageLine, PrintedNumber, RowFault, adds_up, is_difference, is_growth, is_share, lines,
};
use tn_tabular::{IngestLimits, PlacedPage, PlacedText, extract_placed_text};

fn at(left: f64, right: f64, up: f64, text: &str) -> PlacedText {
    PlacedText {
        text: text.to_owned(),
        left,
        right,
        up,
    }
}

fn page(pieces: Vec<PlacedText>) -> PlacedPage {
    PlacedPage { number: 1, pieces }
}

fn number(text: &str) -> PrintedNumber {
    PrintedNumber::read(&at(0.0, 10.0, 0.0, text)).unwrap_or_else(|| panic!("{text} is a number"))
}

fn texts(line: &PageLine) -> Vec<&str> {
    line.words.iter().map(|word| word.text.as_str()).collect()
}

fn cells(columns: &Columns, line: &PageLine) -> Vec<Option<String>> {
    columns
        .cells(line)
        .expect("the row reads")
        .into_iter()
        .map(|cell| cell.map(|n| n.text))
        .collect()
}

// ---------------------------------------------------------------- numbers

#[test]
fn a_number_is_read_as_french_reports_print_it() {
    for (text, value) in [
        ("21 819,3", 21_819.3),
        ("21\u{a0}819,3", 21_819.3),
        ("21\u{202f}819,3", 21_819.3),
        ("35 951.0", 35_951.0),
        ("23281,1", 23_281.1),
        ("-4 483,5", -4_483.5),
        ("- 491,6", -491.6),
        ("\u{2212}0,3", -0.3),
        ("7", 7.0),
        ("1 191 004", 1_191_004.0),
    ] {
        let read = number(text);
        assert_eq!(read.value, Some(value), "{text}");
        assert!(!read.percent && !read.in_parentheses, "{text}");
        assert_eq!(read.text, text, "the text stays as printed");
    }
    assert!(number("-0,3%").percent);
    assert_eq!(number("-0,3%").value, Some(-0.3));
    assert_eq!(number("82,1 %").value, Some(82.1));
}

#[test]
fn parentheses_are_told_and_not_taken_for_a_minus() {
    let read = number("(7 112,0)");
    assert_eq!(read.value, Some(7_112.0));
    assert!(read.in_parentheses);
}

#[test]
fn a_dash_and_an_error_fill_a_cell_and_give_no_value() {
    // The Arabic letter-stretching sign, four times, stands for a dash in a bulletin of 2018.
    let stretched = "\u{640}".repeat(4);
    for text in [
        "-", "--", "\u{2013}", "_", &stretched, "#DIV/0!", "#REF!", "#VALEUR!",
    ] {
        assert_eq!(number(text).value, None, "{text}");
    }
}

/// `9639 7525` is two numbers that lost the space between their columns. Read as one it would
/// be 96 million.
#[test]
fn digits_that_are_not_one_number_are_not_read_as_one() {
    for text in [
        "9639 7525",
        "14 390,016 030,8",
        "1 19",
        "12 34 567",
        "2.1.1",
        "1,2,3",
        "Taxe 12",
        "12 avril",
        "",
        "%",
        "(12",
        "1e9",
    ] {
        assert!(
            PrintedNumber::read(&at(0.0, 1.0, 0.0, text)).is_none(),
            "{text}"
        );
    }
}

// ---------------------------------------------------------------- lines

#[test]
fn pieces_of_one_line_are_joined_where_one_number_was_drawn_in_parts() {
    let read = lines(
        &page(vec![
            // Drawn from right to left, as an Arabic page is.
            at(300.0, 340.0, 500.2, "Total"),
            at(120.0, 126.0, 500.0, "%"),
            at(100.0, 118.0, 500.0, "5923"),
            at(60.0, 80.0, 500.0, "191,5"),
            at(52.0, 57.0, 500.0, "1"),
            at(20.0, 40.0, 500.0, "79,6"),
            at(16.0, 19.0, 500.0, "-"),
            at(16.0, 40.0, 480.0, "below"),
        ]),
        2.6,
    );
    assert_eq!(read.len(), 2);
    assert_eq!(texts(&read[0]), ["-79,6", "1 191,5", "5923%", "Total"]);
    assert_eq!(texts(&read[1]), ["below"]);
    let joined = &read[0].words[1];
    assert_eq!((joined.left, joined.right), (52.0, 80.0));
}

#[test]
fn numbers_of_neighbouring_columns_are_not_joined() {
    let read = lines(
        &page(vec![
            at(10.0, 20.0, 500.0, "191"),
            at(26.0, 36.0, 500.0, "191"),
            at(37.0, 47.0, 500.0, "19"),
        ]),
        2.6,
    );
    assert_eq!(texts(&read[0]), ["191", "191", "19"]);
}

/// A label and the first number of its row are sometimes one run with a wide gap in it.
#[test]
fn a_wide_gap_inside_a_piece_separates_what_stands_on_its_sides() {
    let read = lines(&page(vec![at(0.0, 100.0, 500.0, "DEMANDE     9639")]), 2.6);
    assert_eq!(texts(&read[0]), ["DEMANDE", "9639"]);
    let value = &read[0].words[1];
    assert!(value.left > 70.0 && value.right == 100.0, "{value:?}");
}

// ---------------------------------------------------------------- columns

/// Three columns of right-aligned numbers and a label on the right.
fn table(rows: &[[Option<&str>; 3]]) -> Vec<PageLine> {
    let mut pieces = Vec::new();
    for (row, values) in rows.iter().enumerate() {
        let up = 700.0 - 10.0 * f64::from(u32::try_from(row).unwrap());
        for (column, value) in values.iter().enumerate() {
            if let Some(value) = value {
                let right = 60.0 + 40.0 * f64::from(u32::try_from(column).unwrap());
                let width = 4.0 * f64::from(u32::try_from(value.len()).unwrap());
                pieces.push(at(right - width, right, up, value));
            }
        }
        pieces.push(at(200.0, 260.0, up, "Impôts"));
        pieces.push(at(270.0, 280.0, up, "1.1"));
    }
    lines(&page(pieces), 2.6)
}

#[test]
fn an_empty_cell_stays_empty_and_its_neighbours_do_not_move() {
    let read = table(&[
        [Some("100,0"), Some("90,0"), Some("80,0")],
        [Some("10,0"), Some("9,0"), Some("8,0")],
        [Some("1 000,0"), Some("900,0"), Some("800,0")],
        [Some("5,0"), None, Some("4,0")],
        [None, None, Some("3,0")],
    ]);
    let columns = Columns::of_complete_rows(&read, (0.0, 160.0), 3, 3).expect("three rows");
    assert_eq!(columns.count(), 3);
    let some = |text: &str| Some(text.to_owned());
    assert_eq!(
        cells(&columns, &read[2]),
        [some("1 000,0"), some("900,0"), some("800,0")]
    );
    assert_eq!(cells(&columns, &read[3]), [some("5,0"), None, some("4,0")]);
    assert_eq!(cells(&columns, &read[4]), [None, None, some("3,0")]);
}

/// The border between two columns lies halfway, so a short number that stands a little off its
/// column still belongs to it. A row with a number too many teaches nothing.
#[test]
fn a_border_lies_halfway_between_two_columns() {
    let row = |up: f64| {
        vec![
            at(10.0, 30.0, up, "100,0"),
            at(50.0, 70.0, up, "90,0"),
            at(90.0, 110.0, up, "80,0"),
        ]
    };
    let mut pieces = row(700.0);
    pieces.extend(row(690.0));
    // Four numbers: a figure of a chart beside the table.
    for left in [0.0, 12.0, 24.0, 36.0] {
        pieces.push(at(left, left + 5.0, 680.0, "7"));
    }
    let read = lines(&page(pieces), 2.6);
    let columns = Columns::of_complete_rows(&read, (0.0, 160.0), 3, 2).expect("two rows");
    assert!(
        Columns::of_complete_rows(&read, (0.0, 160.0), 3, 3).is_none(),
        "the row of four does not count"
    );
    for (middle, column) in [
        (0.5, Some(0)),
        (39.0, Some(0)),
        (41.0, Some(1)),
        (79.0, Some(1)),
        (81.0, Some(2)),
        (119.0, Some(2)),
        (121.0, None),
        (-1.0, None),
    ] {
        let piece = at(middle - 1.0, middle + 1.0, 500.0, "5");
        assert_eq!(columns.column_of(&piece), column, "at {middle}");
    }
}

#[test]
fn too_few_complete_rows_give_no_columns() {
    let read = table(&[
        [Some("100,0"), Some("90,0"), Some("80,0")],
        [Some("5,0"), None, Some("4,0")],
        [Some("5,0"), Some("4,0"), None],
    ]);
    assert!(Columns::of_complete_rows(&read, (0.0, 160.0), 3, 2).is_none());
    assert!(Columns::of_complete_rows(&read, (0.0, 160.0), 3, 1).is_some());
    assert!(Columns::of_complete_rows(&read, (0.0, 160.0), 1, 1).is_none());
}

#[test]
fn two_numbers_in_one_column_are_a_fault_and_so_is_a_text() {
    let read = table(&[
        [Some("100,0"), Some("90,0"), Some("80,0")],
        [Some("10,0"), Some("9,0"), Some("8,0")],
    ]);
    let columns = Columns::of_complete_rows(&read, (0.0, 160.0), 3, 2).expect("two rows");
    let clash = &lines(
        &page(vec![
            at(40.0, 58.0, 500.0, "12,5"),
            at(44.0, 60.0, 500.5, "13,5"),
        ]),
        2.6,
    )[0];
    assert_eq!(
        columns.cells(clash),
        Err(RowFault::TwoInOneColumn {
            column: 0,
            first: "12,5".to_owned(),
            second: "13,5".to_owned(),
        })
    );
    let text = &lines(&page(vec![at(80.0, 100.0, 500.0, "9639 7525")]), 2.6)[0];
    assert_eq!(
        columns.cells(text),
        Err(RowFault::NotANumber {
            column: 1,
            text: "9639 7525".to_owned(),
        })
    );
    // What stands outside every column belongs to the label.
    assert_eq!(columns.column_of(&read[0].words[3]), None);
    assert_eq!(columns.column_of(&read[0].words[4]), None);
}

// ---------------------------------------------------------------- checks

#[test]
fn a_total_is_compared_within_the_rounding_of_what_is_printed() {
    let (direct, income, company) = (number("14 390,0"), number("10 075,3"), number("4 314,7"));
    assert_eq!(adds_up(&direct, &[&income, &company]), Some(true));
    // One tenth off can be rounding of three figures; two tenths cannot.
    assert_eq!(
        adds_up(&number("14 390,1"), &[&income, &company]),
        Some(true)
    );
    assert_eq!(
        adds_up(&number("14 390,2"), &[&income, &company]),
        Some(false)
    );
    assert_eq!(adds_up(&direct, &[&income, &number("-")]), None);
}

#[test]
fn a_share_and_a_difference_are_compared_the_same_way() {
    let (part, whole) = (number("86 178,0"), number("141 665,4"));
    assert_eq!(is_share(&part, &whole, &number("60,8%")), Some(true));
    assert_eq!(is_share(&part, &whole, &number("61,0%")), Some(false));
    // The two exchanged.
    assert_eq!(is_share(&whole, &part, &number("60,8%")), Some(false));
    assert_eq!(
        is_share(&part, &number("0"), &number("60,8%")),
        None,
        "nothing to divide by"
    );
    let (now, usual) = (number("120,4"), number("100,1"));
    assert_eq!(is_difference(&now, &usual, &number("20,3")), Some(true));
    assert_eq!(is_difference(&usual, &now, &number("20,3")), Some(false));
}

#[test]
fn a_growth_rate_is_compared_with_the_two_figures_it_joins() {
    let (now, before) = (number("19 424,3"), number("17 801,9"));
    assert_eq!(is_growth(&now, &before, 1, &number("9,1%")), Some(true));
    assert_eq!(is_growth(&before, &now, 1, &number("9,1%")), Some(false));
    // Cut instead of rounded: 12.97 printed as 12.
    let (now, before) = (number("8697"), number("7698"));
    assert_eq!(is_growth(&now, &before, 1, &number("12%")), Some(true));
    assert_eq!(is_growth(&now, &before, 1, &number("11%")), Some(false));
    // A yearly rate over sixteen years.
    let (now, before) = (number("8697"), number("7525"));
    assert_eq!(is_growth(&now, &before, 16, &number("1%")), Some(true));
    // A deficit that grows is a deficit further from zero.
    let (now, before) = (number("-3 000,0"), number("-2 000,0"));
    assert_eq!(is_growth(&now, &before, 1, &number("50,0%")), Some(true));
    assert_eq!(
        is_growth(&now, &number("0,0"), 1, &number("50,0%")),
        None,
        "nothing to compare with"
    );
}

// ---------------------------------------------------------------- the recorded pages

fn recorded(name: &str) -> PlacedPage {
    let path = format!(
        "{}/../../fixtures/publications/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let read = extract_placed_text(&bytes, &IngestLimits::default(), &[1]).expect("it reads");
    read.pages.into_iter().next().expect("one page")
}

#[test]
fn the_recorded_bulletin_has_seven_columns_and_its_figures_agree() {
    let read = lines(&recorded("finances/bulletin-2025-12-page-6.pdf"), 2.6);
    let columns = Columns::of_complete_rows(&read, (0.0, 310.0), 7, 10).expect("a table");
    let amounts: Vec<Vec<Option<PrintedNumber>>> = read
        .iter()
        .filter_map(|line| columns.cells(line).ok())
        .filter(|cells| cells.iter().flatten().filter(|n| !n.percent).count() == 7)
        .collect();
    let row = |first: &str| -> &Vec<Option<PrintedNumber>> {
        amounts
            .iter()
            .find(|cells| cells[0].as_ref().is_some_and(|n| n.text == first))
            .unwrap_or_else(|| panic!("no row begins with {first}"))
    };
    let (direct, income, company) = (row("19 424,3"), row("12 913,3"), row("6 511,0"));
    for column in 0..7 {
        let cell = |row: &Vec<Option<PrintedNumber>>| row[column].clone().expect("a full row");
        assert_eq!(
            adds_up(&cell(direct), &[&cell(income), &cell(company)]),
            Some(true),
            "column {column}"
        );
    }
    let printed: Vec<&str> = direct.iter().flatten().map(|n| n.text.as_str()).collect();
    assert_eq!(
        printed,
        [
            "19 424,3", "17 801,9", "17 089,8", "15 821,7", "19 358,0", "16 030,8", "14 390,0"
        ]
    );
}

/// `fixtures/publications/second-reader-places.tsv` holds the numbers Poppler finds on the
/// recorded pages, with the place of each. Every one of them has to stand here too.
#[test]
fn the_recorded_pages_read_as_a_second_reader_reads_them() {
    let path = format!(
        "{}/../../fixtures/publications/second-reader-places.tsv",
        env!("CARGO_MANIFEST_DIR")
    );
    let witness = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut pages: Vec<(String, Vec<PageLine>)> = Vec::new();
    let mut compared = 0;
    for record in witness.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = record.split('\t').collect();
        let [name, left, right, up, text] = fields[..] else {
            panic!("five fields: {record}");
        };
        if !pages.iter().any(|(known, _)| known == name) {
            pages.push((name.to_owned(), lines(&recorded(name), 1.0)));
        }
        let (_, read) = pages.iter().find(|(known, _)| known == name).unwrap();
        let (left, right, up): (f64, f64, f64) = (
            left.parse().unwrap(),
            right.parse().unwrap(),
            up.parse().unwrap(),
        );
        let here: Vec<&str> = read
            .iter()
            .filter(|line| (line.up - up).abs() < 4.0)
            .flat_map(|line| &line.words)
            .filter(|word| (word.left - left).abs() < 2.0 && (word.right - right).abs() < 2.0)
            .map(|word| word.text.as_str())
            .collect();
        assert!(
            here.contains(&text),
            "{name}: Poppler reads {text} at {left}, {up}; here stands {here:?}"
        );
        compared += 1;
    }
    assert!(compared > 900, "{compared} numbers compared");
}
