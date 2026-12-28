//! The tables of the monthly energy report, from recorded pages (#582).
//!
//! `second-reader-energy.tsv` holds the figures as Poppler finds them, line by line. It is written
//! without this project's code (`fixtures/publications/README.md`).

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
    ENERGY_PAGES, Month, PublicationFetchArgs, PublicationSearchArgs, ReadTableArgs, ReadTextArgs,
    Refused, Series, SeriesRow, Why, read_energy_report,
};
use tn_tabular::{IngestLimits, PlacedPages, PlacedText};

type Tables = BTreeMap<&'static str, Result<Series, Refused>>;

const REPORT: &str = "energiemines/monthly-report";

const OCTOBER_2026: (&str, Month) = ("conjoncture-2026-10.pdf", month(2026, 10));
const MARCH_2024: (&str, Month) = ("conjoncture-2024-03.pdf", month(2024, 3));
const SEPTEMBER_2017: (&str, Month) = ("conjoncture-2017-09.pdf", month(2017, 9));

const fn month(year: u16, month: u8) -> Month {
    Month { year, month }
}

fn placed(name: &str) -> PlacedPages {
    let pages: Vec<u32> = ENERGY_PAGES.collect();
    let bytes = recorded_of("energiemines", name);
    tn_tabular::extract_placed_text(&bytes, &IngestLimits::default(), &pages)
        .expect("the recorded report is read")
}

fn read((name, month): (&str, Month)) -> Tables {
    read_energy_report(&placed(name), month)
}

fn table<'a>(tables: &'a Tables, id: &str) -> &'a Series {
    match &tables[id] {
        Ok(series) => series,
        Err(refused) => panic!("{id}: {refused:?}"),
    }
}

fn why<'a>(tables: &'a Tables, id: &str) -> &'a Why {
    match &tables[id] {
        Err(refused) => &refused.why,
        Ok(_) => panic!("{id} was read"),
    }
}

/// A row as a reader sees it: the row it belongs to, its label and its values.
type Shown<'a> = (Option<&'a str>, &'a str, Vec<Option<f64>>);

fn rows(series: &Series) -> Vec<Shown<'_>> {
    let french = |row: &'_ SeriesRow| -> usize { row.label.find(" / ").expect("two languages") };
    let label = |at: usize| {
        let row = series.rows.iter().find(|row| row.at == at).expect("a row");
        &row.label[..french(row)]
    };
    series
        .rows
        .iter()
        .map(|row| {
            (
                row.of.map(label),
                &row.label[..french(row)],
                row.values.clone(),
            )
        })
        .collect()
}

fn row<'a>(series: &'a Series, label: &str) -> &'a SeriesRow {
    let found = series.rows.iter().find(|row| row.label.contains(label));
    found.unwrap_or_else(|| panic!("no row `{label}`"))
}

/// The report of October 2026 with every text of one page passed through `change`.
fn changed(page: u32, change: impl Fn(&mut PlacedText)) -> Tables {
    let mut placed = placed(OCTOBER_2026.0);
    // The recording holds blank pages in place of those that were cut.
    placed.pages.retain(|page| !page.pieces.is_empty());
    for piece in placed
        .pages
        .iter_mut()
        .filter(|p| p.number == page)
        .flat_map(|p| &mut p.pieces)
    {
        change(piece);
    }
    read_energy_report(&placed, OCTOBER_2026.1)
}

fn replace(page: u32, from: &str, to: &str) -> Tables {
    let found = std::cell::Cell::new(0);
    let tables = changed(page, |piece| {
        if piece.text.trim() == from {
            piece.text = to.to_owned();
            found.set(found.get() + 1);
        }
    });
    assert!(found.get() > 0, "`{from}` is not on page {page}");
    tables
}

// ------------------------------------------------------------------ the primary energy balance

/// Every figure of page 5, typed from the image of the page, from its left to its right.
#[test]
fn the_balance_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let balance = table(&tables, "balance");
    let keys: Vec<String> = balance.columns.iter().map(|c| c.key()).collect();
    assert_eq!(
        keys,
        [
            "January-October 2015 result",
            "2025 result",
            "January-October 2025 result",
            "January-October 2026 provisional",
        ]
    );
    let places: Vec<&str> = balance.columns.iter().map(|c| c.at.as_str()).collect();
    assert_eq!(places, ["2", "1", "3", "4"]);
    let (resources, gas, demand) = (Some("Ressources"), Some("Gaz naturel"), Some("Demande"));
    let found = rows(balance);
    let typed: [(Option<&str>, &str, [i32; 4]); 13] = [
        (None, "Ressources", [3391, 4366, 2851, 2774]),
        (resources, "Pétrole", [1238, 2023, 1045, 1035]),
        (resources, "GPL primaire", [131, 196, 109, 97]),
        (resources, "Gaz naturel", [1926, 2109, 1615, 1505]),
        (gas, "Production de gaz", [1133, 1844, 948, 955]),
        (gas, "Redevance", [793, 265, 668, 551]),
        (resources, "Electricité primaire", [96, 39, 82, 137]),
        (None, "Demande", [9639, 7525, 8134, 8697]),
        (
            demand,
            "Demande de produits pétroliers",
            [4702, 3867, 3908, 4254],
        ),
        (demand, "Demande de gaz naturel", [4842, 3619, 4144, 4307]),
        (demand, "Demande d'électricité primaire", [96, 39, 82, 137]),
        (
            None,
            "Solde avec comptabilisation de la redevance",
            [-6248, -3158, -5283, -5923],
        ),
        (
            None,
            "Solde sans comptabilisation de la redevance",
            [-7041, -3423, -5950, -6474],
        ),
    ];
    assert_eq!(found.len(), typed.len());
    for ((of, label, values), (typed_of, typed_label, [year, long_ago, last, this])) in
        found.into_iter().zip(typed)
    {
        assert_eq!((of, label), (typed_of, typed_label));
        let typed = [long_ago, year, last, this].map(|value| Some(f64::from(value)));
        assert_eq!(values, typed, "{label}");
    }
    assert_eq!(balance.sheet, "page 5");
    assert_eq!(balance.unit.as_deref(), Some("ktep-pci"));
    assert!(balance.left_out.values.is_empty() && balance.left_out.rows.is_empty());
}

/// The growth rates are printed and named by no year, so they stay in the line as printed. That of
/// `GPL primaire` stands half a line higher than its figures.
#[test]
fn a_row_keeps_its_growth_rates_as_printed() {
    let tables = read(OCTOBER_2026);
    let balance = table(&tables, "balance");
    for (label, printed) in [
        ("Ressources", "3391 | 4366 | 2851 | 2774 | -3% | -4%"),
        ("GPL primaire", "131 | 196 | 109 | 97 | -11% | -6%"),
        ("Solde avec", "-6248 | -3158 | -5283 | -5923"),
    ] {
        assert_eq!(row(balance, label).printed.as_deref(), Some(printed));
    }
}

#[test]
fn the_notes_under_the_table_are_given() {
    let tables = read(OCTOBER_2026);
    let notes = &table(&tables, "balance").notes;
    let marks: Vec<&str> = notes.iter().map(|note| note.mark.as_str()).collect();
    assert_eq!(marks, ["(1)", "(2)", "(3)", "(4)", "(5)", "(*)"]);
    assert_eq!(
        notes[2].text,
        "DEFICIT en considerant la redevance comme étant une ressource nationale"
    );
    assert_eq!(
        notes[5].text,
        "Données provisoires pour le mois d'octobre 2026"
    );
}

/// In some reports the footnote marks of a row carry its figures; in those of 2017 the columns are
/// numbered and the digits grouped.
#[test]
fn the_older_forms_are_read_too() {
    for (report, columns, label, values) in [
        (
            MARCH_2024,
            [
                "January-March 2010 result",
                "2023 result",
                "January-March 2023 result",
                "January-March 2024 provisional",
            ],
            "Pétrole",
            [980.0, 1599.0, 397.0, 385.0],
        ),
        (
            SEPTEMBER_2017,
            [
                "January-September 2010 result",
                "2016 result",
                "January-September 2016 result",
                "January-September 2017 result",
            ],
            "Ressources",
            [6111.0, 5349.0, 3963.0, 3503.0],
        ),
    ] {
        let tables = read(report);
        let balance = table(&tables, "balance");
        let keys: Vec<String> = balance.columns.iter().map(|c| c.key()).collect();
        assert_eq!(keys, columns);
        assert_eq!(balance.rows.len(), 13, "{}", report.0);
        assert_eq!(row(balance, label).values, values.map(Some));
        assert!(
            balance.left_out.values.is_empty(),
            "{:?}",
            balance.left_out.values
        );
    }
}

// ------------------------------------------------------------------ against the second reader

#[test]
fn every_row_is_a_line_the_second_reader_found() {
    let known = String::from_utf8(recorded_of("", "second-reader-energy.tsv")).expect("utf-8");
    let mut lines: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for line in known.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        lines
            .entry((fields[0].to_owned(), format!("page {}", fields[1])))
            .or_default()
            .push(compact(fields[2]));
    }
    let mut figures = 0;
    for report in [OCTOBER_2026, MARCH_2024, SEPTEMBER_2017] {
        for (id, series) in read(report) {
            let series = series.unwrap_or_else(|refused| panic!("{id}: {refused:?}"));
            let known = &lines[&(format!("energiemines/{}", report.0), series.sheet.clone())];
            for row in &series.rows {
                // The growth rates may stand on another line than the figures.
                let count = series.columns.len();
                let printed = row.printed.as_deref().expect("a row keeps its print");
                let printed: Vec<&str> = printed.split(" | ").take(count).collect();
                let printed = compact(&printed.join("|"));
                assert!(
                    known.iter().any(|line| line.starts_with(&printed)),
                    "{}, {}: {} {printed}",
                    report.0,
                    series.sheet,
                    row.label
                );
                figures += count;
            }
        }
    }
    assert!(figures >= 156, "{figures}");
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

// ------------------------------------------------------------------ what is refused

/// Each change is one a next report could bring. None may give a figure under a wrong heading.
#[test]
fn a_head_that_is_not_the_pinned_one_is_refused() {
    for (from, to, says) in [
        ("2025", "2024", "the years"),
        ("2015", "2027", "the years"),
        ("A fin octobre", "A fin septembre", "run to September 2026"),
        ("A fin octobre", "Octobre", "the heading `Octobre`"),
        ("Var (%)", "Part (%)", "the heading `Part (%)`"),
        ("Unité: ktep-pci", "Unité: ktep-pcs", "the unit"),
        ("Unité: ktep-pci", " ", "the unit"),
        ("Réalisé en", "Prévu en", "the heading `Prévu en`"),
        ("BILAN D'ENERGIE PRIMAIRE", "BILAN", "no page is headed"),
        ("RESSOURCES", "PRODUCTION", "`PRODUCTION`"),
        ("Redevance", "Forfait", "no row `Redevance"),
    ] {
        let tables = replace(5, from, to);
        match why(&tables, "balance") {
            Why::UnknownLayout(what) => assert!(what.contains(says), "{from}: {what}"),
            other => panic!("{from}: {other:?}"),
        }
    }
}

/// The figures of January to October 2025 and 2026 change places under heads that stay. Every sum
/// still holds, and the growth rates give it away.
#[test]
fn two_exchanged_years_are_refused() {
    let tables = changed(5, |piece| {
        let figure = piece.up < 625.0 && piece.up > 350.0;
        let by = match piece.left {
            left if figure && (345.0..372.0).contains(&left) => 53.5,
            left if figure && (398.0..420.0).contains(&left) => -53.5,
            _ => return,
        };
        piece.left += by;
        piece.right += by;
    });
    let Why::FailedChecks(which) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(which[0].contains("Var (%)"), "{which:?}");
}

/// The head moves most of a column to the left and the figures stay.
#[test]
fn a_year_that_stands_over_no_column_is_refused() {
    let tables = changed(5, |piece| {
        if piece.up > 640.0 && piece.up < 690.0 {
            piece.left -= 40.0;
            piece.right -= 40.0;
        }
    });
    let Why::UnknownLayout(what) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(what.contains("does not stand over a column"), "{what}");
}

#[test]
fn a_report_of_another_month_than_its_title_says_is_refused() {
    let tables = read((OCTOBER_2026.0, month(2025, 10)));
    let Why::UnknownLayout(what) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(what.contains("2025"), "{what}");
}

/// A figure that does not make its total is left out, and the rest of the table stays.
#[test]
fn a_figure_that_does_not_add_up_is_left_out() {
    let tables = replace(5, "2774", "2874");
    let balance = table(&tables, "balance");
    let [left] = balance.left_out.values.as_slice() else {
        panic!("{:?}", balance.left_out);
    };
    assert_eq!(
        (left.label.as_str(), left.printed.as_str()),
        ("Ressources / Resources", "2874")
    );
    assert_eq!(left.column, "January-October 2026 provisional");
    assert_eq!(row(balance, "Ressources").values[3], None);
    assert_eq!(row(balance, "Pétrole").values[3], Some(1035.0));
}

/// A growth rate under a year is no figure of that year.
#[test]
fn a_percentage_among_the_figures_is_not_a_figure() {
    let tables = replace(5, "1615", "16%");
    let balance = table(&tables, "balance");
    let [left] = balance.left_out.rows.as_slice() else {
        panic!("{:?}", balance.left_out);
    };
    assert_eq!(left.label, "Gaz naturel / Natural gas");
    assert!(left.why.contains("16%"), "{}", left.why);
}

/// In the reports of 2023 the mark `(3)` stands so close to the first column that it could be the
/// number 3 in parentheses.
#[test]
fn a_footnote_mark_is_not_a_figure() {
    let tables = changed(5, |piece| {
        if ["(3)", "(4)"].contains(&piece.text.trim()) && piece.up > 350.0 {
            piece.left += 28.0;
            piece.right += 28.0;
        }
    });
    let balance = table(&tables, "balance");
    assert!(balance.left_out.rows.is_empty(), "{:?}", balance.left_out);
    assert_eq!(row(balance, "Solde avec").values[1], Some(-6248.0));
}

#[test]
fn a_page_that_is_a_picture_is_named() {
    let mut placed = placed(OCTOBER_2026.0);
    for page in &mut placed.pages {
        page.pieces.clear();
    }
    let tables = read_energy_report(&placed, OCTOBER_2026.1);
    let Why::Unreadable(pages) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(pages.contains(&5), "{pages:?}");
}

// ------------------------------------------------------------------ in an answer

fn asked(table: Option<&str>, issue: Option<&str>) -> ReadTableArgs {
    ReadTableArgs {
        publication: REPORT.to_owned(),
        issue: issue.map(str::to_owned),
        table: table.map(str::to_owned),
        first_year: None,
        limit: None,
        offset: None,
    }
}

#[tokio::test]
async fn the_deficit_is_one_call_away() {
    let server = Site::start().server();
    let Json(answer) = server
        .read_publication_table(Parameters(asked(None, None)))
        .await
        .expect("read");
    let data = &answer.data;
    assert_eq!(data.table.as_deref(), Some("balance"));
    assert_eq!(data.title, "Primary energy balance");
    let deficit = data
        .rows
        .iter()
        .find(|row| row.label.starts_with("Solde avec comptabilisation"))
        .expect("the deficit");
    assert_eq!(
        deficit.values["January-October 2026 provisional"],
        Some(-5923.0)
    );
    assert_eq!(answer.source.portal, "energiemines");
    let url = answer.source.url.as_deref().expect("an address");
    assert!(url.ends_with("octobre_2026.pdf#page=5"), "{url}");
}

#[tokio::test]
async fn what_is_not_a_table_is_still_read_as_text() {
    let server = Site::start().server();
    let Json(answer) = server
        .read_publication_text(Parameters(ReadTextArgs {
            publication: REPORT.to_owned(),
            issue: None,
            find: Some("sidi marzoug".to_owned()),
            from_page: None,
            pages: None,
        }))
        .await
        .expect("read");
    assert_eq!(answer.data.found_on.as_deref(), Some([17, 20].as_slice()));

    let failure = server
        .read_publication_table(Parameters(asked(Some("prices"), None)))
        .await
        .map(|_| ())
        .expect_err("no such table");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&failure).contains("balance"), "{}", said(&failure));
    assert!(
        said(&failure).contains("read_publication_text"),
        "{}",
        said(&failure)
    );
}

/// A question about the deficit finds the table; the report itself keeps its place and its id.
#[tokio::test]
async fn a_search_finds_the_table_and_the_report() {
    let server = Site::start().server();
    let found = async |query: &str| -> Vec<String> {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .expect("searched")
            .0;
        hits.results.into_iter().map(|hit| hit.id).collect()
    };
    let table = "energiemines:sheet:monthly-report_balance";
    for query in ["déficit énergétique", "energy deficit", "العجز الطاقي"] {
        let ids = found(query).await;
        assert_eq!(ids[0], table, "{query}: {ids:?}");
        assert!(ids.contains(&"energiemines:sheet:monthly-report".to_owned()));
    }
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: table.to_owned(),
        }))
        .await
        .expect("fetched")
        .0;
    assert!(
        document.text.contains("| 2025 result: 793"),
        "{}",
        document.text
    );
}
