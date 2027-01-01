//! The yearly energy balances, from recorded pages (#583).
//!
//! `second-reader-balances.tsv` holds the figures as Poppler finds them, line by line. It is
//! written without this project's code (`fixtures/publications/README.md`).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod publisher_sites;

use std::collections::BTreeMap;

use publisher_sites::{Site, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::ToolErrorKind;
use tn_publications::{
    BALANCE_PAGES, Month, PublicationFetchArgs, PublicationSearchArgs, ReadTableArgs, Refused,
    Series, SeriesRow, Why, read_energy_balance,
};
use tn_tabular::{IngestLimits, PlacedPages, PlacedText};

const BALANCE: &str = "energiemines/annual-balance";

fn placed(year: u16) -> PlacedPages {
    let pages: Vec<u32> = BALANCE_PAGES.collect();
    let bytes = recorded_of("energiemines", &format!("bilan-{year}.pdf"));
    let mut placed = tn_tabular::extract_placed_text(&bytes, &IngestLimits::default(), &pages)
        .expect("the recorded balance is read");
    // The recording holds blank pages in place of those that were cut.
    placed.pages.retain(|page| !page.pieces.is_empty());
    placed
}

fn of(placed: &PlacedPages, year: u16) -> Result<Series, Refused> {
    let mut tables = read_energy_balance(placed, Month { year, month: 12 });
    tables.remove("balance").expect("the one table")
}

fn read(year: u16) -> Series {
    of(&placed(year), year).unwrap_or_else(|refused| panic!("{year}: {refused:?}"))
}

/// The balance of 2025 with every text passed through `change`.
fn changed(change: impl Fn(&mut PlacedText)) -> Result<Series, Refused> {
    let mut placed = placed(2025);
    placed
        .pages
        .iter_mut()
        .flat_map(|p| &mut p.pieces)
        .for_each(change);
    of(&placed, 2025)
}

fn replace(from: &str, to: &str) -> Result<Series, Refused> {
    let found = std::cell::Cell::new(0);
    let read = changed(|piece| {
        if piece.text.trim() == from {
            piece.text = to.to_owned();
            found.set(found.get() + 1);
        }
    });
    assert!(found.get() > 0, "`{from}` is not on the page");
    read
}

fn row<'a>(series: &'a Series, label: &str) -> &'a SeriesRow {
    let english = |row: &SeriesRow| {
        row.label
            .split(" / ")
            .nth(1)
            .expect("two languages")
            .to_owned()
    };
    let found = series.rows.iter().find(|row| english(row) == label);
    found.unwrap_or_else(|| panic!("no row `{label}`"))
}

/// The figures of a row by the name of their column, without the empty cells.
fn cells(series: &Series, label: &str) -> BTreeMap<String, f64> {
    let names = series
        .columns
        .iter()
        .map(tn_publications::SeriesColumn::key);
    names
        .zip(&row(series, label).values)
        .filter_map(|(name, value)| Some((name, (*value)?)))
        .collect()
}

fn typed(cells: &[(&str, f64)]) -> BTreeMap<String, f64> {
    cells
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect()
}

/// Typed from the image of the page.
#[test]
fn the_balance_of_2025_is_read_under_its_headings() {
    let series = read(2025);
    assert_eq!(series.unit.as_deref(), Some("ktep"));
    assert_eq!(series.sheet, "page 2");
    assert_eq!(series.columns.len(), 23);
    assert_eq!(series.columns[1].label, "Pétrole brut");
    assert_eq!(series.columns[1].name.as_deref(), Some("crude oil"));
    assert_eq!(series.columns[1].year, 2025);
    assert_eq!(
        cells(&series, "Primary production"),
        typed(&[
            ("all energy", 3484.0),
            ("crude oil", 1236.0),
            ("natural gas liquids", 135.0),
            ("natural gas", 1445.0),
            ("renewables", 597.0),
            ("solar heat", 58.0),
            ("solar power", 60.0),
            ("biomass", 455.0),
            ("wind", 22.0),
            ("hydro", 1.0),
            ("heat", 70.0),
        ])
    );
    assert_eq!(
        cells(&series, "Imports"),
        typed(&[
            ("all energy", 9355.0),
            ("crude oil", 827.0),
            ("petroleum products", 4299.0),
            ("LPG", 625.0),
            ("petrol", 858.0),
            ("jet fuel", 300.0),
            ("diesel", 1781.0),
            ("fuel oil", 123.0),
            ("petroleum coke", 474.0),
            ("other petroleum products", 138.0),
            ("natural gas", 4014.0),
            ("electricity", 214.0),
        ])
    );
    assert_eq!(
        cells(&series, "Stock changes"),
        typed(&[
            ("all energy", -19.0),
            ("crude oil", 5.0),
            ("natural gas liquids", 0.0),
            ("petroleum products", -24.0),
            ("LPG", -1.0),
            ("petrol", 6.0),
            ("kerosene", -0.6),
            ("jet fuel", 4.0),
            ("naphtha", -1.1),
            ("diesel", -11.0),
            ("fuel oil", 7.0),
            ("petroleum coke", -31.0),
            ("other petroleum products", 4.0),
            ("renewables", 1.0),
            ("biomass", 1.0),
        ])
    );
    assert_eq!(
        cells(&series, "Final energy use"),
        typed(&[
            ("all energy", 7846.0),
            ("petroleum products", 4316.0),
            ("LPG", 748.0),
            ("petrol", 942.0),
            ("kerosene", 5.0),
            ("jet fuel", 4.0),
            ("diesel", 2036.0),
            ("fuel oil", 110.0),
            ("petroleum coke", 470.0),
            ("natural gas", 1498.0),
            ("renewables", 403.0),
            ("solar heat", 58.0),
            ("solar power", 0.57),
            ("biomass", 344.0),
            ("electricity", 1629.0),
        ])
    );
    let total = |label: &str| cells(&series, label)["all energy"];
    assert_eq!(
        [
            "Industry",
            "Transport",
            "Homes",
            "Commerce, public offices, hotels",
            "Farming and fishing"
        ]
        .map(total),
        [1877.0, 2806.0, 1826.0, 819.0, 518.0]
    );
    assert_eq!(cells(&series, "Chemicals")["natural gas"], 93.0);
    assert_eq!(
        cells(&series, "Statistical difference")["electricity"],
        39.0
    );
    assert!(series.left_out.rows.is_empty(), "{:?}", series.left_out);
    assert!(series.left_out.values.is_empty(), "{:?}", series.left_out);
}

/// Refineries and power stations stand twice, by what they take in and by what they give out.
#[test]
fn a_row_says_what_it_belongs_to() {
    let series = read(2025);
    let of = |label: &str| {
        let at = row(&series, label).of.expect("it is a part");
        series
            .rows
            .iter()
            .find(|row| row.at == at)
            .expect("a row")
            .label
            .clone()
    };
    assert!(of("Refineries, input").contains("Entrées en transformation"));
    assert!(of("Refineries, output").contains("Sortie de transformation"));
    assert_eq!(cells(&series, "Refineries, input")["crude oil"], 905.0);
    assert_eq!(cells(&series, "Refineries, output")["diesel"], 356.0);
    assert!(of("Road").contains("Transport"));
    assert!(of("Homes").contains("Foyers domestiques, commerce"));
}

/// The sheet of 2021 is drawn sideways.
#[test]
fn the_balance_of_2021_is_read_from_a_sheet_drawn_sideways() {
    let series = read(2021);
    assert_eq!(
        cells(&series, "Primary production"),
        typed(&[
            ("all energy", 5668.0),
            ("crude oil", 1973.0),
            ("natural gas liquids", 168.0),
            ("natural gas", 2222.0),
            ("renewables", 1228.0),
            ("solar heat", 66.0),
            ("solar power", 18.7),
            ("biomass", 1104.0),
            ("wind", 37.0),
            ("hydro", 2.0),
            ("heat", 78.0),
        ])
    );
    assert_eq!(
        cells(&series, "Final energy use"),
        typed(&[
            ("all energy", 8251.0),
            ("petroleum products", 4314.0),
            ("LPG", 680.0),
            ("petrol", 787.0),
            ("kerosene", 12.0),
            ("jet fuel", 2.0),
            ("diesel", 2092.0),
            ("fuel oil", 194.0),
            ("petroleum coke", 546.0),
            ("natural gas", 1511.0),
            ("renewables", 928.0),
            ("solar heat", 66.0),
            ("solar power", 0.17),
            ("biomass", 861.0),
            ("electricity", 1499.0),
        ])
    );
}

/// The first of them, on its only page, with two columns that later years do not have.
#[test]
fn the_balance_of_2010_is_read_too() {
    let series = read(2010);
    assert_eq!(series.sheet, "page 1");
    assert_eq!(
        cells(&series, "Gross inland consumption"),
        typed(&[
            ("all energy", 10306.0),
            ("crude oil", 277.0),
            ("primary LPG", 140.0),
            ("petroleum products", 3539.0),
            ("LPG", 384.0),
            ("petrol", 461.0),
            ("kerosene", 32.0),
            ("jet fuel", 21.0),
            ("naphtha", -38.0),
            ("diesel", 1780.0),
            ("fuel oil", 318.0),
            ("petroleum coke", 363.0),
            ("other petroleum products", 218.0),
            ("natural gas", 5083.0),
            ("renewables", 1101.0),
            ("solar heat", 27.0),
            ("solar power", 0.03),
            ("biomass", 1058.0),
            ("wind", 12.0),
            ("hydro", 4.0),
            ("heat", 163.0),
            ("electricity", 2.0),
        ])
    );
    assert_eq!(
        cells(&series, "Transformation input"),
        typed(&[
            ("all energy", 4118.0),
            ("crude oil", 265.0),
            ("petroleum products", 3.0),
            ("refinery gas", 1.0),
            ("diesel", 1.0),
            ("fuel oil", 0.5),
            ("natural gas", 3362.0),
            ("renewables", 325.0),
            ("biomass", 325.0),
            ("heat", 163.0),
        ])
    );
}

/// The figures of each page as Poppler finds them, line by line.
fn second_reader() -> BTreeMap<(String, String), Vec<String>> {
    let known = String::from_utf8(recorded_of("", "second-reader-balances.tsv")).expect("utf-8");
    let mut lines: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for line in known.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        let page = (fields[0].to_owned(), fields[1].to_owned());
        lines.entry(page).or_default().push(fields[2].to_owned());
    }
    lines
}

/// The figures of a row as printed, without the empty cells.
fn printed(row: &SeriesRow) -> String {
    let printed = row.printed.as_deref().expect("a row keeps its print");
    let cells: Vec<&str> = printed
        .split(" | ")
        .filter(|cell| !cell.is_empty())
        .collect();
    cells.join("|")
}

/// Every figure of every row, against a program that shares no code with this one.
#[test]
fn every_row_is_a_line_the_second_reader_found() {
    let lines = second_reader();
    let mut figures = 0;
    for (year, page) in [(2025, "2"), (2021, "2"), (2010, "1")] {
        let known = &lines[&(format!("energiemines/bilan-{year}.pdf"), page.to_owned())];
        for row in &read(year).rows {
            let line = printed(row);
            assert!(known.contains(&line), "{year}: {} {line}", row.label);
            figures += line.split('|').count();
        }
    }
    assert!(figures >= 970, "{figures}");
}

/// The same balance follows in English, with the same figures; a few have a decimal more or less.
#[test]
fn the_english_page_has_the_same_figures() {
    let lines = second_reader();
    let english = &lines[&("energiemines/bilan-2025.pdf".to_owned(), "3".to_owned())];
    let values = |line: &str| -> Vec<f64> {
        let number = |text: &str| {
            text.replace(' ', "")
                .replace(',', ".")
                .parse()
                .expect("a number")
        };
        line.split('|').map(number).collect()
    };
    for row in &read(2025).rows {
        let ours = values(&printed(row));
        let same = |line: &&String| {
            let theirs = values(line);
            theirs.len() == ours.len()
                && theirs
                    .iter()
                    .zip(&ours)
                    .all(|(one, other)| (one - other).abs() <= 0.51)
        };
        assert!(
            english.iter().any(|line| same(&line)),
            "{}: {ours:?}",
            row.label
        );
    }
}

// ------------------------------------------------------------------ what is refused

/// Each figure stands in a sum across its row, so one that slips into another column, or is
/// misread, is noticed.
#[test]
fn a_row_that_does_not_add_up_is_left_out_and_named() {
    let series = replace("1 781", "1 871").expect("the other rows are read");
    assert!(!series.rows.iter().any(|row| row.label.contains("Imports")));
    let left = &series.left_out.rows;
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].label.contains("Importation"));
    assert!(left[0].why.contains("petroleum products"), "{left:?}");
}

#[test]
fn a_heading_that_is_not_known_is_refused() {
    let refused = replace("Naphtha", "Ethane").expect_err("not a known column");
    assert!(matches!(refused.why, Why::UnknownLayout(what) if what.contains("Ethane")));
    let refused = replace("Gaz Naturel", "").expect_err("a column is missing");
    assert!(matches!(refused.why, Why::UnknownLayout(what) if what.contains("Gaz naturel")));
    let refused = replace("ktep", "ktec").expect_err("another unit");
    assert!(matches!(refused.why, Why::UnknownLayout(what) if what.contains("unit")));
}

#[test]
fn the_balance_of_another_year_is_refused() {
    let refused = of(&placed(2025), 2024).expect_err("the page says 2025");
    assert!(matches!(refused.why, Why::UnknownLayout(what) if what.contains("2025")));
}

#[test]
fn a_page_without_one_of_the_main_rows_is_refused() {
    let refused = replace("Pertes", "Divers").map(|series| series.left_out.rows);
    let left = refused.expect("a small row can be unknown");
    assert!(left.iter().any(|row| row.label == "Divers"), "{left:?}");
    let refused = replace("Industrie", "Divers").expect_err("a main row is missing");
    assert!(matches!(refused.why, Why::UnknownLayout(what) if what.contains("Industrie")));
}

// ------------------------------------------------------------------ the server

fn asked(issue: Option<&str>) -> Parameters<ReadTableArgs> {
    Parameters(ReadTableArgs {
        publication: BALANCE.to_owned(),
        issue: issue.map(str::to_owned),
        table: None,
        first_year: None,
        find: None,
        limit: None,
        offset: None,
    })
}

#[tokio::test]
async fn who_used_the_energy_is_one_call_away() {
    let site = Site::start();
    let server = site.server();
    let Json(answer) = server
        .read_publication_table(asked(None))
        .await
        .expect("read");
    let data = &answer.data;
    assert_eq!(data.issue.as_ref().expect("a year").issue, "2025");
    assert_eq!(data.table.as_deref(), Some("balance"));
    assert_eq!(data.unit.as_deref(), Some("ktep"));
    assert_eq!(answer.source.portal, "energiemines");
    let url = answer.source.url.as_deref().expect("an address");
    assert!(url.ends_with("Energie_2025.pdf#page=2"), "{url}");
    let transport = data
        .rows
        .iter()
        .find(|row| row.label == "Transport / Transport");
    let values = &transport.expect("a row").values;
    // The empty cells of a wide table are not listed.
    assert_eq!(
        values
            .iter()
            .map(|(name, value)| (name.as_str(), value.unwrap()))
            .collect::<Vec<_>>(),
        [
            ("LPG", 11.0),
            ("all energy", 2806.0),
            ("diesel", 1588.0),
            ("electricity", 7.0),
            ("jet fuel", 4.0),
            ("natural gas", 253.0),
            ("petrol", 942.0),
            ("petroleum products", 2546.0),
        ]
    );
    // What is not measured is said with the figures.
    let note = data.note.as_deref().expect("a note");
    for said in ["survey of 1997", "an estimate", "royalty"] {
        assert!(note.contains(said), "{note}");
    }
    // The whole table comes in one answer.
    assert_eq!((data.returned, data.next_offset), (data.total_rows, None));
    let size = serde_json::to_string(&answer).expect("json").len();
    assert!(size < 26_000, "{size}");
}

#[tokio::test]
async fn a_balance_is_named_by_its_year() {
    let site = Site::start();
    let server = site.server();
    for year in ["2021", "2010"] {
        let Json(answer) = server
            .read_publication_table(asked(Some(year)))
            .await
            .expect("read");
        assert_eq!(answer.data.issue.as_ref().expect("a year").issue, year);
        assert_eq!(answer.data.columns[0].year.to_string(), year);
    }
    // The ministry's report on it has many tables, and none is this one.
    let failure = server
        .read_publication_table(asked(Some("2025-report")))
        .await
        .map(|_| ())
        .expect_err("a report");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(
        said(&failure).contains("`read_publication_text`"),
        "{}",
        said(&failure)
    );
}

#[tokio::test]
async fn a_question_about_use_by_sector_finds_the_balance() {
    let server = Site::start().server();
    let table = "energiemines:sheet:annual-balance_balance";
    for query in [
        "energy used by industry and transport",
        "consommation finale d'énergie par secteur",
        "الاستهلاك النهائي للطاقة حسب القطاع",
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .expect("searched")
            .0
            .results;
        assert_eq!(hits[0].id, table, "{query}");
        assert!(!hits[0].title.contains("month"), "{}", hits[0].title);
    }
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: table.to_owned(),
        }))
        .await
        .expect("fetched")
        .0;
    assert!(document.text.contains("petrol: 942"), "{}", document.text);
    let caveats = document.metadata.expect("metadata").caveats;
    assert!(
        caveats.iter().any(|said| said.contains("survey of 1997")),
        "{caveats:?}"
    );
}

/// A row that is a part of another comes with it, or its name says too little.
#[tokio::test]
async fn a_row_is_picked_with_what_it_belongs_to() {
    let site = Site::start();
    let Parameters(args) = asked(Some("2025"));
    let args = ReadTableArgs {
        find: Some("road".to_owned()),
        ..args
    };
    let Json(answer) = site
        .server()
        .read_publication_table(Parameters(args))
        .await
        .expect("a row");
    let rows = &answer.data.rows;
    let road = rows
        .iter()
        .find(|row| row.label.contains("Road"))
        .expect("the row");
    let whole = rows
        .iter()
        .find(|row| Some(row.at) == road.of)
        .expect("what it is a part of");
    assert!(whole.label.contains("Transport"), "{whole:?}");
    // Transport is itself a part of the final use of energy.
    assert!(
        whole
            .of
            .is_some_and(|at| rows.iter().any(|row| row.at == at))
    );
    assert_eq!((answer.data.total_rows, rows.len()), (3, 3), "{rows:?}");
}
