//! The monthly budget bulletins, from recorded pages (#565, #577).
//!
//! `second-reader-bulletins.tsv` holds the figures as Poppler finds them, line by line, and
//! `second-reader-titles.tsv` the period of every title as another program reads it. Both are
//! written without this project's code (`fixtures/publications/README.md`).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use tn_html_crawl::CrawlError;
use tn_html_crawl::publications::{
    Entry, Issue, Kind, Month, PAGES, Refused, Series, SeriesColumn, SeriesRow, Why, issues_of,
    period_of, read_bulletin, read_list,
};
use tn_tabular::{IngestLimits, PlacedPages, PlacedText};
use url::Url;

type Tables = BTreeMap<&'static str, Result<Series, Refused>>;

const TABLES: [&str; 7] = [
    "balance",
    "borrowing",
    "expenditure",
    "non-tax-revenue",
    "public-debt",
    "tax-revenue",
    "treasury-operations",
];

fn recorded(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/publications")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text(name: &str) -> String {
    String::from_utf8(recorded(name)).expect("utf-8")
}

fn placed(name: &str) -> PlacedPages {
    let pages: Vec<u32> = PAGES.collect();
    tn_tabular::extract_placed_text(&recorded(name), &IngestLimits::default(), &pages)
        .expect("the recorded bulletin is read")
}

const DECEMBER: Month = Month {
    year: 2025,
    month: 12,
};
const MARCH: Month = Month {
    year: 2019,
    month: 3,
};

const BULLETINS: [(&str, Month); 2] = [
    ("finances/bulletin-2025-12.pdf", DECEMBER),
    ("finances/bulletin-2019-03.pdf", MARCH),
];

fn december() -> PlacedPages {
    placed("finances/bulletin-2025-12.pdf")
}

fn table<'a>(tables: &'a Tables, id: &str) -> &'a Series {
    match &tables[id] {
        Ok(series) => series,
        Err(refused) => panic!("{id}: {refused:?}"),
    }
}

fn row<'a>(series: &'a Series, label: &str) -> &'a SeriesRow {
    let mut found = series.rows.iter().filter(|row| row.label.contains(label));
    let row = found.next().unwrap_or_else(|| panic!("no row `{label}`"));
    assert!(found.next().is_none(), "two rows `{label}`");
    row
}

fn value(series: &Series, label: &str, column: &str) -> Option<f64> {
    let at = series
        .columns
        .iter()
        .position(|c| c.key() == column)
        .unwrap_or_else(|| panic!("no column `{column}`"));
    row(series, label).values[at]
}

// ------------------------------------------------------------------ titles and lists

#[test]
fn a_title_gives_its_period_or_none() {
    for (title, start, end) in [
        (
            "Pluviométrie du 25 décembre 2026",
            "2026-12-25",
            "2026-12-25",
        ),
        (
            "Pluviométire du 14 octobre 2014",
            "2014-10-14",
            "2014-10-14",
        ),
        (
            "Pluviométrie du 1er janvier 2026",
            "2026-01-01",
            "2026-01-01",
        ),
        (
            "Mercuriale Bir El Kassaa Juillet 2026",
            "2026-07-01",
            "2026-07-31",
        ),
        (
            "Conjoncture énergétique à fin août 2026",
            "2026-01-01",
            "2026-08-31",
        ),
        (
            "CONJONCTURE ENERGETIQUE A FIN FEVRIER 2024",
            "2024-01-01",
            "2024-02-29",
        ),
        ("à fin Janvier2022", "2022-01-01", "2022-01-31"),
        ("à fin Avril et Mai 2018", "2018-01-01", "2018-05-31"),
        ("A fin 2012 et juillet 2013", "2013-01-01", "2013-07-31"),
        ("à fin 2019", "2019-01-01", "2019-12-31"),
        (
            "النتائج الوقتية لتنفيذ ميزانية الدولة إلى موفى جويلية 2025",
            "2025-01-01",
            "2025-07-31",
        ),
        ("نشرية أفريل 2024", "2024-04-01", "2024-04-30"),
    ] {
        let period = period_of(title).unwrap_or_else(|| panic!("no period in `{title}`"));
        assert_eq!(
            (period.start().as_str(), period.end().as_str()),
            (start, end),
            "{title}"
        );
    }
    for title in [
        "Budget Citoyen 2025",
        "Rapport sur le budget de l'Etat pour l'année 2013",
        "Résultats provisoires",
        "à fin Décembre",
        "novembre_0",
        "à fin Juillet 20255",
        "",
    ] {
        assert_eq!(period_of(title), None, "{title}");
    }
}

#[test]
fn every_title_of_the_ministrys_list_has_the_period_the_second_reader_gives() {
    let titles = text("second-reader-titles.tsv");
    let mut read = 0;
    for line in titles.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let period = period_of(fields[0]);
        let start = period.map(|p| p.start()).unwrap_or_default();
        let end = period.map(|p| p.end()).unwrap_or_default();
        assert_eq!(
            (start.as_str(), end.as_str()),
            (fields[1], fields[2]),
            "{}",
            fields[0]
        );
        read += 1;
    }
    assert_eq!(read, 183);
}

fn list_page(number: usize) -> (String, Url) {
    let html = text(&format!("finances/list-2026-12-28-page-{number}.html"));
    let mut url = Url::parse(
        "https://www.finances.gov.tn/fr/telechargement?field_secteur_et_domaines_target_id=75",
    )
    .unwrap();
    if number > 0 {
        url.query_pairs_mut()
            .append_pair("page", &number.to_string());
    }
    (html, url)
}

#[test]
fn a_page_of_the_list_gives_its_documents_and_the_last_page() {
    for (number, documents) in [(0, 10), (1, 10), (2, 10), (18, 6)] {
        let (html, url) = list_page(number);
        let page = read_list(&html, &url, number).expect("the recorded page is read");
        assert_eq!(
            (page.entries.len(), page.last),
            (documents, 18),
            "page {number}"
        );
        for entry in &page.entries {
            assert_eq!(entry.url.host_str(), Some("www.finances.gov.tn"));
            assert!(entry.url.path().ends_with(".pdf"), "{}", entry.url);
        }
    }
    let (html, url) = list_page(0);
    let first = &read_list(&html, &url, 0).unwrap().entries[0];
    assert_eq!(
        first.title,
        "Résultats Provisoires de l'Exécution du Budget de l'Etat à fin Décembre 2025"
    );
    assert_eq!(
        first.url.as_str(),
        "https://www.finances.gov.tn/sites/default/files/2026-02/R%C3%A9sultats%20provisoires%20de\
         %20l%27ex%C3%A9cution%20du%20Budget%20%C3%A0%20fin%20D%C3%A9cembre%202025.pdf"
    );
}

#[test]
fn a_page_that_lost_documents_is_an_error() {
    let (html, url) = list_page(0);
    let nine = html.replacen("wrpDocList", "wrpDoc", 1);
    let none = html.replace("wrpDocList", "wrpDoc");
    let alone = html.replace("pager__item", "pages");
    for (html, number, found, expected) in [
        (&nine, 0, 9, 10),
        (&none, 0, 0, 10),
        (&none, 18, 0, 1),
        // Without its links to the other pages, this would look like the whole list.
        (&alone, 0, 10, 11),
    ] {
        match read_list(html, &url, number) {
            Err(CrawlError::ShapeChanged {
                found: f,
                expected: e,
                ..
            }) => assert_eq!((f, e), (found, expected)),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn every_month_of_2024_and_2025_is_listed_with_its_period() {
    let mut entries = Vec::new();
    for number in 0..3 {
        let (html, url) = list_page(number);
        entries.extend(read_list(&html, &url, number).unwrap().entries);
    }
    let issues = issues_of(Kind::Bulletin, &entries);
    for year in [2024, 2025] {
        let months: BTreeSet<u8> = issues
            .iter()
            .filter(|issue| issue.period.last.year == year)
            .map(|issue| issue.period.last.month)
            .collect();
        assert_eq!(months, (1..=12).collect(), "{year}");
    }
    assert!(issues.iter().all(|issue| !issue.replaced));
    // The half-yearly reports and the citizen budget of these pages are other documents.
    assert_eq!((entries.len(), issues.len()), (30, 26));
}

#[test]
fn of_two_files_for_one_month_the_later_upload_is_first_and_the_other_is_marked() {
    let entry = |title: &str, file: &str| Entry {
        title: title.to_owned(),
        url: Url::parse(&format!("https://www.finances.gov.tn/{file}")).unwrap(),
    };
    let title = "Résultats Provisoires de l'Exécution de Budget de l'Etat à fin Avril 2017";
    let issues = issues_of(
        Kind::Bulletin,
        &[
            entry(title, "new.pdf"),
            entry("Budget Citoyen 2017", "citizen.pdf"),
            entry(title, "old.pdf"),
            // The same file again: a document was added while the pages were read.
            entry(title, "old.pdf"),
            entry(
                "Résultats Provisoires de l'Exécution de Budget",
                "no-period.pdf",
            ),
        ],
    );
    let seen: Vec<(&str, bool)> = issues
        .iter()
        .map(|issue: &Issue| (issue.url.path(), issue.replaced))
        .collect();
    assert_eq!(seen, [("/new.pdf", false), ("/old.pdf", true)]);
}

// ------------------------------------------------------------------ the tables

#[test]
fn the_seven_tables_of_december_2025_are_read_with_their_columns() {
    let tables = read_bulletin(&december(), DECEMBER);
    assert_eq!(tables.keys().copied().collect::<Vec<_>>(), TABLES);
    for (id, page, rows) in [
        ("balance", 5, 29),
        ("tax-revenue", 6, 17),
        ("non-tax-revenue", 7, 8),
        ("expenditure", 8, 16),
        ("treasury-operations", 9, 14),
        ("borrowing", 10, 24),
        ("public-debt", 11, 15),
    ] {
        let series = table(&tables, id);
        assert_eq!(series.sheet, format!("page {page}"), "{id}");
        assert_eq!(series.unit.as_deref(), Some("million TND"), "{id}");
        let keys: Vec<String> = series.columns.iter().map(SeriesColumn::key).collect();
        assert_eq!(
            keys,
            [
                "2022 result",
                "2023 result",
                "2025 budget_law",
                "January-November 2024 provisional",
                "January-November 2025 provisional",
                "January-December 2024 provisional",
                "January-December 2025 provisional",
            ],
            "{id}"
        );
        assert_eq!(series.rows.len(), rows, "{id}");
        assert!(
            series.left_out.rows.is_empty(),
            "{id}: {:?}",
            series.left_out
        );
        assert!(
            series.left_out.values.is_empty(),
            "{id}: {:?}",
            series.left_out
        );
    }
}

/// Read by eye on the pages.
#[test]
fn figures_stand_under_their_row_and_column() {
    let tables = read_bulletin(&december(), DECEMBER);
    let year = "January-December 2025 provisional";
    let tax = table(&tables, "tax-revenue");
    assert_eq!(value(tax, "Impôts directs", year), Some(19_424.3));
    assert_eq!(value(tax, "Impôts directs", "2022 result"), Some(14_390.0));
    assert_eq!(value(tax, "Impôts directs", "2023 result"), Some(16_030.8));
    assert_eq!(
        value(tax, "Impôts directs", "2025 budget_law"),
        Some(19_358.0)
    );
    let direct = row(tax, "Impôts directs");
    assert_eq!(
        direct.printed.as_deref(),
        Some("19 424,3 | 17 801,9 | 17 089,8 | 15 821,7 | 19 358,0 | 16 030,8 | 14 390,0")
    );

    // `Dette Intérieure` stands twice on this page: under the interest, then under the principal.
    let balance = table(&tables, "balance");
    let interest = value(balance, "Intérêts, dette intérieure", year).unwrap();
    let principal = value(balance, "Principal, dette intérieure", year).unwrap();
    assert!(interest < principal, "{interest} {principal}");
    let of = row(balance, "Intérêts, dette intérieure").of;
    assert_eq!(of, Some(row(balance, "Charges de financement").at));

    // A share has its own unit, and a year without one is empty.
    let burden = row(balance, "Pression fiscale");
    assert_eq!(burden.unit.as_deref(), Some("% of GDP"));
    assert_eq!(value(balance, "Pression fiscale", year), Some(25.9));

    // Lines without a figure for a year leave it empty, and their neighbours stay in place.
    let borrowing = table(&tables, "borrowing");
    assert_eq!(
        value(borrowing, "Bons du trésor à 52 semaines", year),
        Some(2_602.7)
    );
    assert_eq!(value(borrowing, "Coopération bilatérale", year), None);
}

/// The ministry's yearly workbooks are other files, read by another reader. They hold the budget
/// laws and the results that a bulletin prints beside the months.
#[test]
fn the_bulletins_and_the_yearly_workbooks_agree() {
    let mut compared = 0;
    for (id, workbook, labels) in [
        (
            "tax-revenue",
            "finances/recettes-fiscales-2026-07-31.xls",
            &[
                ("Impôts directs", "Impôts Directs"),
                ("TVA", "TVA"),
                ("Total /", "Total"),
            ][..],
        ),
        (
            "non-tax-revenue",
            "finances/recettes-non-fiscales-2026-07-31.xls",
            &[
                ("Redevance gazoduc", "Redevance Gazoduc"),
                ("Revenus des participations", "Revenus des Participations"),
            ][..],
        ),
        (
            "public-debt",
            "finances/service-dette-2026-07-31.xls",
            &[(
                "Service de la dette publique",
                "Service de la Dette Publique",
            )][..],
        ),
    ] {
        let grid = tn_tabular::read_grid(
            &recorded(workbook),
            tn_tabular::TabularFormat::Xls,
            &IngestLimits::default(),
            None,
        )
        .expect("the workbook is read");
        let yearly = tn_html_crawl::publications::read_series(&grid).expect("the layout is known");
        for (name, month) in BULLETINS {
            let Ok(series) = &read_bulletin(&placed(name), month)[id] else {
                continue;
            };
            for (label, theirs) in labels {
                let printed = row(series, label);
                let kept = yearly
                    .rows
                    .iter()
                    .find(|row| row.label.trim().eq_ignore_ascii_case(theirs))
                    .unwrap_or_else(|| panic!("no row `{theirs}`"));
                for (column, ours) in series.columns.iter().zip(&printed.values) {
                    let Some(at) = yearly.columns.iter().position(|c| {
                        column.months.is_none()
                            && (c.year, c.status) == (column.year, column.status)
                    }) else {
                        continue;
                    };
                    let (ours, other) = (ours.expect("printed"), kept.values[at].expect("kept"));
                    println!("{name} {label} {}: {ours} {other}", column.key());
                    assert!(
                        (ours - other).abs() < 0.11,
                        "{name} {label} {}: {ours} {other}",
                        column.key()
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 20, "{compared}");
}

#[test]
fn every_row_is_a_line_the_second_reader_found() {
    let mut lines: BTreeMap<(String, String), Vec<Vec<String>>> = BTreeMap::new();
    for line in text("second-reader-bulletins.tsv").lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        lines
            .entry((fields[0].to_owned(), format!("page {}", fields[1])))
            .or_default()
            .push(fields[2].split('|').map(plain).collect());
    }
    let mut figures = 0;
    for (name, month) in BULLETINS {
        for series in read_bulletin(&placed(name), month).values().flatten() {
            let known = &lines[&(name.to_owned(), series.sheet.clone())];
            for row in &series.rows {
                let printed: Vec<String> = row
                    .printed
                    .as_deref()
                    .expect("a row of a page keeps its print")
                    .split(" | ")
                    .map(plain)
                    .filter(|cell| cell.starts_with(|c: char| c.is_ascii_digit() || c == '-'))
                    .collect();
                assert!(
                    known.iter().any(|line| line.starts_with(&printed)),
                    "{name}, {}: {} {printed:?}",
                    series.sheet,
                    row.label
                );
                figures += printed.len();
            }
        }
    }
    assert!(figures > 900, "{figures}");
}

fn plain(cell: &str) -> String {
    cell.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')'))
        .collect()
}

#[test]
fn the_form_used_before_december_2021_is_read_too() {
    let tables = read_bulletin(&placed("finances/bulletin-2019-03.pdf"), MARCH);
    let balance = table(&tables, "balance");
    let keys: Vec<String> = balance.columns.iter().map(SeriesColumn::key).collect();
    assert_eq!(
        keys,
        [
            "2016 result",
            "2017 result",
            "January 2018 provisional",
            "January 2019 provisional",
            "January-February 2018 provisional",
            "January-February 2019 provisional",
            "January-March 2018 provisional",
            "January-March 2019 provisional",
            "2018 amended_budget_law",
            "2018 provisional",
            "2019 budget_law",
        ]
    );
    // This row has only an Arabic label beside its figures. The French one is a line lower,
    // beside its growth rates.
    let spending = table(&tables, "expenditure");
    assert!(
        row(spending, "Emprunts extérieurs pour projets")
            .values
            .iter()
            .flatten()
            .count()
            > 8
    );
    assert_eq!(table(&tables, "non-tax-revenue").sheet, "page 7");

    // The older form has no table of treasury operations. Pages 6, 8 and 10 were not recorded.
    let refused = tables["treasury-operations"].as_ref().unwrap_err();
    assert_eq!(refused.why, Why::Unreadable(vec![6, 8]));
}

// ------------------------------------------------------------------ what is refused

/// The bulletin of December with every text of one page passed through `change`.
fn changed(page: u32, change: impl Fn(&mut PlacedText)) -> Tables {
    let mut placed = december();
    for piece in placed
        .pages
        .iter_mut()
        .filter(|p| p.number == page)
        .flat_map(|p| &mut p.pieces)
    {
        change(piece);
    }
    read_bulletin(&placed, DECEMBER)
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

fn refusal<'a>(tables: &'a Tables, id: &str) -> &'a Why {
    match &tables[id] {
        Err(refused) => &refused.why,
        Ok(_) => panic!("{id} was read"),
    }
}

#[test]
fn a_total_that_is_not_its_parts_is_left_out_and_its_parts_stay() {
    let tables = replace(7, "4 745,7", "4 845,7");
    let series = table(&tables, "non-tax-revenue");
    let year = "January-December 2025 provisional";
    assert_eq!(value(series, "Total /", year), None);
    assert!(value(series, "Redevance gazoduc", year).is_some());
    let left_out = &series.left_out.values;
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].column, year);
    assert_eq!(left_out[0].printed, "4 845,7");
    assert_eq!(left_out[0].why, "it is not the sum of its parts");
    // The other columns of the row are given.
    assert_eq!(row(series, "Total /").values.iter().flatten().count(), 6);
}

#[test]
fn when_another_sum_confirms_the_total_its_doubtful_parts_are_left_out() {
    // Customs collections: the only row beside `Régime intérieur` that makes the total.
    let december = read_bulletin(&december(), DECEMBER);
    let tax = table(&december, "tax-revenue");
    let printed = row(tax, "Régime douanier").printed.clone().unwrap();
    let first = printed.split(" | ").next().unwrap().to_owned();
    let tables = replace(6, &first, "1 000,0");
    let series = table(&tables, "tax-revenue");
    let year = "January-December 2025 provisional";
    assert!(value(series, "Total /", year).is_some());
    assert_eq!(value(series, "Régime douanier", year), None);
    assert_eq!(value(series, "Régime intérieur", year), None);
    assert_eq!(series.left_out.values.len(), 2);
}

#[test]
fn a_table_with_many_figures_that_do_not_agree_is_refused() {
    // Every figure of the year loses its last digit before the comma.
    let tables = changed(6, |piece| {
        if piece.right < 90.0 && piece.text.contains(',') && !piece.text.contains('%') {
            piece.text = "1,0".to_owned();
        }
    });
    let Why::FailedChecks(which) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert!(which.len() > 4, "{which:?}");
    // The other pages are untouched.
    table(&tables, "balance");
}

/// The ministry leaves growth rates of an earlier month under amounts it has corrected.
#[test]
fn a_growth_rate_is_held_against_a_figure_only_when_no_sum_confirms_it() {
    let year = "January-December 2025 provisional";
    // Direct taxes are the sum of their parts and make the total: the rate is the stale one.
    let confirmed = replace(6, "9,1%", "29,1%");
    let series = table(&confirmed, "tax-revenue");
    assert!(series.left_out.values.is_empty(), "{:?}", series.left_out);
    assert_eq!(value(series, "Impôts directs", year), Some(19424.3));

    // Two totals of the page are wrong, so nothing confirms their parts any more.
    let alone = changed(8, |piece| match piece.text.trim() {
        "58 470,6" => piece.text = "58 570,6".to_owned(),
        "1,2%" => piece.text = "9,2%".to_owned(),
        _ => {}
    });
    let series = table(&alone, "expenditure");
    let operating = &series.left_out.values;
    let operating = operating.iter().find(|left| left.printed == "2 808,6");
    let why = &operating.expect("the figure over the wrong rate").why;
    assert_eq!(why, "it does not fit the growth of 9,2% printed under it");
}

#[test]
fn a_share_that_does_not_follow_from_its_amounts_is_left_out() {
    let tables = replace(11, "60,8%", "66,8%");
    let series = table(&tables, "public-debt");
    let [left] = series.left_out.values.as_slice() else {
        panic!("{:?}", series.left_out);
    };
    assert_eq!(left.printed, "66,8%");
    assert_eq!(left.why, "it is not the share of the row above");
}

/// The table has one sum in each column. When it fails in all seven, no column is worse than the
/// others, and more than one figure in ten is in doubt.
#[test]
fn a_table_with_more_than_one_doubtful_figure_in_ten_is_refused() {
    let totals = [
        "4 745,7", "4 661,4", "2 549,6", "2 333,8", "4 429,0", "4 500,5", "4 165,5",
    ];
    let wrong = |many: usize| {
        changed(7, |piece| {
            if totals[..many].contains(&piece.text.trim()) {
                piece.text = piece.text.replacen(' ', " 1", 1).replace(",", "");
                piece.text.truncate(5);
                piece.text.push_str(",9");
            }
        })
    };
    let some = wrong(3);
    assert_eq!(table(&some, "non-tax-revenue").left_out.values.len(), 3);
    let all = wrong(7);
    let Why::FailedChecks(which) = refusal(&all, "non-tax-revenue") else {
        panic!("{:?}", all["non-tax-revenue"]);
    };
    assert_eq!(which.len(), 1, "{which:?}");
}

/// The amounts of two years change places, with their growth rates, under headings that stay.
/// Every sum still holds. The rates do not lie: one now compares 2024 with a later year.
#[test]
fn two_exchanged_years_are_refused() {
    let tables = changed(6, |piece| {
        if !piece.text.contains(',') {
            return;
        }
        let by = match piece.right {
            right if right < 90.0 => 40.0,
            right if right < 128.0 => -40.0,
            _ => return,
        };
        piece.left += by;
        piece.right += by;
    });
    let Why::FailedChecks(which) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert!(which[0].contains("a later year"), "{which:?}");
}

#[test]
fn a_heading_or_a_column_nobody_pinned_is_refused() {
    for (page, from, to, id, says) in [
        (
            6,
            "LF",
            "LFX",
            "tax-revenue",
            "the heading `LFX` is not known",
        ),
        (
            6,
            "End November",
            "End Movember",
            "tax-revenue",
            "End Movember",
        ),
        (
            9,
            "End November",
            "End October",
            "treasury-operations",
            "one column is headed",
        ),
        (
            6,
            "Recettes Fiscales",
            "Recettes",
            "tax-revenue",
            "no page is headed",
        ),
        (
            11,
            "2023",
            "2021",
            "public-debt",
            "do not follow each other",
        ),
    ] {
        let tables = replace(page, from, to);
        match refusal(&tables, id) {
            Why::UnknownLayout(what) => assert!(what.contains(says), "{from}: {what}"),
            other => panic!("{from}: {other:?}"),
        }
    }
}

/// The bulletin of February 2025 prints `2024 2024` under `January` on page 9.
#[test]
fn a_month_over_one_year_twice_is_refused() {
    let tables = changed(9, |piece| {
        if piece.text.trim() == "2025" && piece.right < 80.0 {
            piece.text = "2024".to_owned();
        }
    });
    let Why::UnknownLayout(what) = refusal(&tables, "treasury-operations") else {
        panic!("{:?}", tables["treasury-operations"]);
    };
    assert!(what.contains("not a year and the one before"), "{what}");
}

/// Without its mark, the budget law of 2025 would pass for the result of 2025.
#[test]
fn a_column_that_lost_its_mark_is_not_taken_for_a_result() {
    let tables = changed(6, |piece| {
        let text = piece.text.trim();
        if text == "LF" || text == "م ق" || text == "ق م" {
            piece.text = " ".to_owned();
        }
    });
    let Why::UnknownLayout(what) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert!(what.contains("do not follow each other"), "{what}");
}

/// The same when the years without a mark do follow each other, which no gap gives away.
#[test]
fn a_result_of_the_newest_year_is_refused() {
    let tables = changed(6, |piece| {
        let text = piece.text.trim();
        let next = match text {
            "LF" | "م ق" | "ق م" => " ",
            "2023" => "2024",
            "2022" => "2023",
            _ => return,
        };
        piece.text = next.to_owned();
    });
    let Why::UnknownLayout(what) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert_eq!(what, "nothing says what the column of 2025 holds");
}

/// The head of the table moves one column to the right, and the figures stay.
#[test]
fn a_year_that_stands_over_no_column_is_refused() {
    let whole = december();
    let page = whole.pages.iter().find(|page| page.number == 6).unwrap();
    let years = page.pieces.iter().find(|p| p.text.trim() == "2022");
    let years = years.unwrap().up;
    let tables = changed(6, |piece| {
        if piece.up > years - 1.0 {
            piece.left += 40.0;
            piece.right += 40.0;
        }
    });
    let Why::UnknownLayout(what) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert_eq!(what, "the year 2025 does not stand over a column");
}

#[test]
fn two_columns_with_one_heading_are_refused() {
    let tables = changed(6, |piece| {
        if piece.text.trim() == "End November" {
            piece.text = "End December".to_owned();
        } else if piece.text.contains("نوفمبر") || piece.text.contains("ربمفون") {
            piece.text = " ".to_owned();
        }
    });
    let Why::UnknownLayout(what) = refusal(&tables, "tax-revenue") else {
        panic!("{:?}", tables["tax-revenue"]);
    };
    assert!(what.contains("two columns are headed"), "{what}");
}

#[test]
fn a_bulletin_of_another_month_than_its_title_says_is_refused() {
    let october = Month {
        year: 2025,
        month: 10,
    };
    for (id, table) in read_bulletin(&december(), october) {
        let refused = table.expect_err(id);
        assert!(matches!(&refused.why, Why::UnknownLayout(what) if what.contains("month 10")));
    }
}

#[test]
fn a_missing_row_is_named_and_an_unknown_one_too() {
    let tables = replace(9, "Drawings/ Tirages /  تاضارتقﻹا", "Drawings");
    match refusal(&tables, "treasury-operations") {
        Why::UnknownLayout(what) => assert!(what.contains("Tirages extérieurs"), "{what}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_page_that_is_a_picture_is_named() {
    let mut placed = december();
    for page in &mut placed.pages {
        page.pieces.clear();
    }
    for (id, table) in read_bulletin(&placed, DECEMBER) {
        let refused = table.expect_err(id);
        assert_eq!(refused.why, Why::Unreadable((5..=11).collect()), "{id}");
        assert_eq!(refused.page, Some(5));
    }
}
