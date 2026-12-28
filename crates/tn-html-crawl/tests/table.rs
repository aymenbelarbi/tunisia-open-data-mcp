//! An HTML table as rows whose cells know their column (#569).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use tn_html_crawl::{Cell, CrawlError, read_tables};

/// Each cell as `column+span:text`.
fn rows(html: &str) -> Vec<Vec<String>> {
    let tables = read_tables(html, "table", "a test's table").expect("tables");
    assert_eq!(tables.len(), 1, "{tables:?}");
    let shown = |cell: &Cell| format!("{}+{}:{}", cell.column, cell.span, cell.text);
    tables[0]
        .iter()
        .map(|row| row.iter().map(shown).collect())
        .collect()
}

#[test]
fn a_cell_that_reaches_down_pushes_the_next_rows_cells_to_the_right() {
    let html = "<table>
        <tr><th rowspan=3>Year</th><th colspan=2>Price</th><th>Product</th></tr>
        <tr><td>2025</td><td rowspan='2'>2026</td><td>name</td></tr>
        <tr><td>1</td><td>peach</td></tr>
        <tr><td>a</td><td>b</td><td>c</td><td>d</td></tr></table>";
    assert_eq!(
        rows(html),
        [
            vec!["0+1:Year", "1+2:Price", "3+1:Product"],
            vec!["1+1:2025", "2+1:2026", "3+1:name"],
            vec!["1+1:1", "3+1:peach"],
            vec!["0+1:a", "1+1:b", "2+1:c", "3+1:d"],
        ]
    );
}

#[test]
fn an_empty_cell_takes_its_place_and_is_not_given() {
    let html = "<table><tr><td>1</td><td> &nbsp; </td><td colspan=2></td><td>5</td></tr>
        <tr><td></td></tr></table>";
    assert_eq!(rows(html), [vec!["0+1:1", "4+1:5"], vec![]]);
}

#[test]
fn a_table_inside_a_cell_is_the_text_of_that_cell() {
    let html = "<table><tr><td><table><tr><td>fr</td></tr><tr><td>uit</td></tr></table></td>
        <td>x</td></tr></table>";
    assert_eq!(rows(html), [vec!["0+1:fr uit", "1+1:x"]]);
}

#[test]
fn only_what_a_reader_sees_is_text() {
    let html = "<table><tr><td>4&nbsp;600<br>millimes<script>var a = 1;</script>
        <style>td { color: red }</style><!-- no --></td></tr></table>";
    assert_eq!(rows(html), [vec!["0+1:4 600 millimes"]]);
}

#[test]
fn a_span_of_nought_or_nonsense_is_read_as_a_browser_reads_it() {
    let html = "<table><tr><td rowspan=0>down to the end</td><td colspan=0>one</td></tr>
        <tr><td colspan=many>two</td></tr><tr><td rowspan=-3>three</td></tr></table>";
    assert_eq!(
        rows(html),
        [
            vec!["0+1:down to the end", "1+1:one"],
            vec!["1+1:two"],
            vec!["1+1:three"],
        ]
    );
}

#[test]
fn the_selector_chooses_the_tables() {
    let html = "<table><tr><td>layout
        <table class='p'><tr><td>one</td></tr></table><table class='p q'><tr><td>two</td></tr>
        </table></td></tr></table>";
    let tables = read_tables(html, "table.p", "a test's table").expect("tables");
    let words: Vec<&str> = tables.iter().map(|t| t[0][0].text.as_str()).collect();
    assert_eq!(words, ["one", "two"]);
}

#[test]
fn a_table_wider_than_any_real_one_is_refused() {
    for html in [
        "<table><tr><td colspan=1000>x</td></tr></table>".to_owned(),
        format!("<table><tr>{}</tr></table>", "<td>x".repeat(600)),
    ] {
        let refused = read_tables(&html, "table", "a test's table").expect_err("too wide");
        assert!(
            matches!(refused, CrawlError::ShapeChanged { .. }),
            "{refused}"
        );
        assert!(refused.to_string().contains("a test's table"), "{refused}");
    }
}

/// Tables in tables cost one walk, not one for each depth.
#[test]
fn tables_nested_in_one_another_are_read_once() {
    let deep = format!("<table><tr><td>{}", "a<table><tr><td>".repeat(20_000));
    let start = std::time::Instant::now();
    let tables = read_tables(&deep, "table", "a test's table").expect("tables");
    assert_eq!(tables.len(), 1);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// Each number of the file of July 2026 stands under its heading.
#[test]
fn the_wholesale_prices_of_july_2026_stand_under_their_headings() {
    let html = include_str!("../../../fixtures/publications/onagri/bir-el-kassaa-2026-07.html");
    let tables = read_tables(html, "table.jrPage", "the price file").expect("tables");
    assert_eq!(tables.len(), 3);
    let row = |table: usize, product: &str| -> Vec<(usize, usize, String)> {
        tables[table]
            .iter()
            .find(|row| row.last().is_some_and(|cell| cell.text == product))
            .unwrap_or_else(|| panic!("no {product}"))
            .iter()
            .map(|cell| (cell.column, cell.span, cell.text.clone()))
            .collect()
    };
    let cells = |cells: &[(usize, usize, &str)]| -> Vec<(usize, usize, String)> {
        cells
            .iter()
            .map(|(c, s, t)| (*c, *s, (*t).to_owned()))
            .collect()
    };
    assert_eq!(
        row(0, "خوخ"),
        cells(&[
            (3, 2, "27"),
            (5, 2, "43 %"),
            (7, 3, "2 967"),
            (10, 3, "4 235"),
            (14, 2, "-44 %"),
            (16, 1, "845"),
            (17, 2, "469"),
            (19, 1, "خوخ"),
        ])
    );
    // No price for all the others together.
    assert_eq!(
        row(1, "خضر أخرى"),
        cells(&[
            (3, 2, "27"),
            (14, 2, "6 %"),
            (16, 1, "4455"),
            (17, 2, "4706"),
            (19, 1, "خضر أخرى"),
        ])
    );
    let head: Vec<_> = tables[2]
        .iter()
        .filter(|row| row.iter().any(|cell| cell.text == "2025"))
        .flatten()
        .map(|cell| (cell.column, cell.text.as_str()))
        .collect();
    assert_eq!(
        head,
        [(8, "2025"), (10, "2026"), (16, "2025"), (17, "2026")]
    );
}
