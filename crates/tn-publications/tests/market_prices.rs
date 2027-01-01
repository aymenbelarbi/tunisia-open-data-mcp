//! The wholesale prices of the agriculture observatory (#589), against a local copy of its pages.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use std::collections::BTreeMap;

use publisher_sites::{JULY_2025, JULY_2026, OCTOBER_2024, Site, prices_list, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tn_publications::{
    ListIssuesArgs, Month, PublicationFetchArgs, PublicationIssues, PublicationSearchArgs,
    PublicationTable, PublicationsMcpServer, ReadTableArgs, ReadTextArgs, Series, Why,
    read_market_prices,
};

const PRICES: &str = "onagri/wholesale-prices";

fn file(month: &str) -> String {
    let bytes = recorded_of("onagri", &format!("bir-el-kassaa-{month}.html"));
    String::from_utf8(bytes).expect("text")
}

fn month(year: u16, month: u8) -> Month {
    Month { year, month }
}

fn read(html: &str, of: Month) -> Result<Series, Why> {
    read_market_prices(html, of)
        .remove("prices")
        .expect("the table is read or refused")
        .map_err(|refused| refused.why)
}

fn refusal(html: &str, of: Month) -> String {
    match read(html, of).expect_err("refused") {
        Why::UnknownLayout(what) => what,
        other => panic!("{other:?}"),
    }
}

async fn listed(
    server: &PublicationsMcpServer,
    year: Option<u16>,
) -> Result<PublicationIssues, ToolFailure> {
    server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: PRICES.to_owned(),
            year,
            limit: Some(200),
            offset: None,
        }))
        .await
        .map(|Json(envelope)| envelope.data)
}

async fn table(
    server: &PublicationsMcpServer,
    issue: Option<&str>,
) -> Result<(PublicationTable, String), ToolFailure> {
    server
        .read_publication_table(Parameters(ReadTableArgs {
            publication: PRICES.to_owned(),
            issue: issue.map(str::to_owned),
            table: None,
            first_year: None,
            find: None,
            limit: None,
            offset: None,
        }))
        .await
        .map(|Json(envelope)| (envelope.data, envelope.source.url.expect("an address")))
}

/// The value of a product's row.
fn value(table: &PublicationTable, product: &str, column: &str) -> Option<f64> {
    let row = table.rows.iter().find(|row| row.label == product);
    row.unwrap_or_else(|| panic!("no {product}"))
        .values
        .get(column)
        .copied()
        .flatten()
}

/// Every month since July 2021, counted by hand on the list of 2026-12-28, from the newest. Half
/// months, which five titles of 2021 name, are no issues.
#[tokio::test]
async fn every_month_with_a_file_is_listed_from_the_newest() {
    let server = Site::start().server();
    let list = listed(&server, None).await.expect("listed");

    let mut months: Vec<String> = Vec::new();
    for (year, from, to) in [
        (2021, 7, 12),
        (2022, 4, 8),
        (2023, 8, 12),
        (2024, 1, 12),
        (2025, 1, 12),
        (2026, 1, 7),
    ] {
        months.extend((from..=to).map(|month| format!("{year}-{month:02}")));
    }
    months.reverse();
    assert_eq!(months.len(), 47);
    let read: Vec<&str> = list
        .issues
        .iter()
        .filter(|issue| issue.read_as_tables && !issue.replaced)
        .map(|issue| issue.issue.as_str())
        .collect();
    assert_eq!(read, months);
    assert_eq!(list.total, Some(list.issues.len()));
    for issue in &list.issues {
        assert!(!issue.title.contains("يوما"), "{issue:?}");
        assert!(!issue.title.contains("quinzaine"), "{issue:?}");
        assert_eq!(
            issue.period_start,
            format!("{}-01", issue.issue),
            "{issue:?}"
        );
        assert!(issue.period_end.starts_with(&issue.issue), "{issue:?}");
    }
    // The months before have a page and no file that is read.
    let march = list.issues.iter().find(|issue| issue.issue == "2018-03");
    let march = march.expect("March 2018");
    assert!(!march.read_as_tables);
    assert!(march.file.contains("/post/fr/"), "{march:?}");
}

/// January and February 2026 stand on the list as a file and as a page. The file is read.
#[tokio::test]
async fn of_two_entries_for_a_month_the_first_is_read() {
    let server = Site::start().server();
    let list = listed(&server, Some(2026)).await.expect("listed");
    let of = |month: &str| -> Vec<(bool, bool)> {
        list.issues
            .iter()
            .filter(|issue| issue.issue == month)
            .map(|issue| (issue.replaced, issue.file.contains("/uploads/")))
            .collect()
    };
    assert_eq!(of("2026-01"), [(false, true), (true, false)]);
    assert_eq!(of("2026-02"), [(false, true), (true, false)]);
    assert_eq!(of("2026-03"), [(false, true)]);
}

/// Every figure of the four recorded files is that of a second reader, and nothing is left over.
#[test]
fn every_figure_is_the_one_a_second_reader_finds() {
    let bytes = recorded_of("", "second-reader-prices.tsv");
    let lines = String::from_utf8(bytes).expect("text");
    let mut wanted: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in lines.lines().skip(1) {
        let (month, row) = line.split_once('\t').expect("a month");
        wanted
            .entry(month.to_owned())
            .or_default()
            .push(row.to_owned());
    }
    assert_eq!(wanted.values().map(Vec::len).sum::<usize>(), 144);
    for (of, rows) in wanted {
        let (year, number) = of.split_once('-').expect("a month");
        let of_month = month(year.parse().unwrap(), number.parse().unwrap());
        let series = read(&file(&of), of_month).expect("read");
        assert!(series.left_out.rows.is_empty(), "{:?}", series.left_out);
        let mut group = String::new();
        let mut found = Vec::new();
        for row in &series.rows {
            if row.values.is_empty() {
                group = row.label.split(" / ").next().unwrap().to_owned();
                continue;
            }
            let values: Vec<String> = row
                .values
                .iter()
                .map(|value| value.map_or_else(String::new, |value| value.to_string()))
                .collect();
            found.push(format!("{group}\t{}\t{}", row.label, values.join("\t")));
        }
        assert_eq!(found, rows, "{of}");
    }
}

/// What a person asks first, in the words of the file: peaches, tomatoes and sardines of July 2026.
#[tokio::test]
async fn the_newest_month_is_read_in_two_requests() {
    let site = Site::start();
    let (table, address) = table(&site.server(), None).await.expect("read");
    assert_eq!(
        *site.asked.lock().unwrap(),
        [prices_list(1), JULY_2026.to_owned()]
    );
    assert!(address.ends_with(JULY_2026), "{address}");

    let issue = table.issue.as_ref().expect("an issue");
    assert_eq!(issue.issue, "2026-07");
    assert_eq!(
        (issue.period_start.as_str(), issue.period_end.as_str()),
        ("2026-07-01", "2026-07-31")
    );
    for (product, column, wanted) in [
        ("خوخ", "price 2026", 4235.0),
        ("خوخ", "price 2025", 2967.0),
        ("خوخ", "price change", 43.0),
        ("خوخ", "quantity 2026", 469.0),
        ("خوخ", "quantity 2025", 845.0),
        ("خوخ", "quantity change", -44.0),
        ("خوخ", "days", 27.0),
        ("طماطم", "price 2026", 682.0),
        ("طماطم", "price 2025", 880.0),
        ("سردينة", "price 2026", 3296.0),
        ("غلال أخرى", "quantity 2026", 1372.0),
    ] {
        assert_eq!(
            value(&table, product, column),
            Some(wanted),
            "{product} {column}"
        );
    }
    // A cell that the file leaves empty is not listed.
    let others = table
        .rows
        .iter()
        .find(|row| row.label == "غلال أخرى")
        .unwrap();
    assert!(!others.values.contains_key("price 2026"), "{others:?}");
    // 31 products and the three groups they stand in.
    let groups: Vec<&str> = table
        .rows
        .iter()
        .filter(|row| row.values.is_empty())
        .map(|row| row.label.as_str())
        .collect();
    assert_eq!(
        groups,
        ["الغلال / Fruit", "الخضر / Vegetables", "الأسماك / Fish"]
    );
    assert_eq!((table.returned, table.total_rows), (34, 34));

    let unit = table.unit.expect("a unit");
    assert!(
        unit.contains("millimes per kilogram") && unit.contains("tonnes"),
        "{unit}"
    );
    let note = table.note.expect("a note");
    for says in ["wholesale", "Bir El Kassaa", "within one file"] {
        assert!(note.to_lowercase().contains(&says.to_lowercase()), "{note}");
    }
}

/// An older month stands on the second page, as a page that links the file.
#[tokio::test]
async fn an_older_month_is_read_through_its_page() {
    let site = Site::start();
    let server = site.server();
    let (table, address) = table(&server, Some("2024-10")).await.expect("read");
    assert_eq!(
        *site.asked.lock().unwrap(),
        [
            prices_list(1),
            prices_list(2),
            "/post/fr/54816".to_owned(),
            OCTOBER_2024.to_owned(),
        ]
    );
    assert!(address.ends_with(OCTOBER_2024), "{address}");
    assert!(table.issue.as_ref().unwrap().file.ends_with(OCTOBER_2024));
    // Sold in one of the two years only.
    assert_eq!(value(&table, "تفاح صنف أول", "price 2024"), Some(5481.0));
    assert_eq!(value(&table, "تفاح صنف أول", "price 2023"), None);
    assert_eq!(value(&table, "قنارية بيضاء", "price 2023"), Some(9500.0));
    assert_eq!(value(&table, "قنارية بيضاء", "price 2024"), None);
    // Asked again, it comes from memory.
    self::table(&server, Some("2024-10")).await.expect("read");
    assert_eq!(site.asked(), 4);
}

/// The page of July 2025 links the file of June too, without a word a reader could click.
#[tokio::test]
async fn only_a_link_with_words_is_followed() {
    let site = Site::start();
    let failure = table(&site.server(), Some("2025-07"))
        .await
        .expect_err("another month");
    let asked = site.asked.lock().unwrap().clone();
    assert_eq!(asked.last().map(String::as_str), Some(JULY_2025));
    assert!(
        !asked.iter().any(|path| path.contains("rapp-6_2025")),
        "{asked:?}"
    );
    // The copy serves the file of April 2026 there: what a file says of itself must fit its title.
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    assert!(said(&failure).contains("2025, 2026"), "{}", said(&failure));
}

/// August 2024 links an address inside the observatory's network. Nothing is asked of it.
#[tokio::test]
async fn a_file_on_another_host_is_not_asked_for() {
    let site = Site::start();
    let failure = table(&site.server(), Some("2024-08"))
        .await
        .expect_err("no file");
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    assert!(
        said(&failure).contains("/post/fr/54818"),
        "{}",
        said(&failure)
    );
    assert_eq!(site.asked(), 3);
}

/// Before July 2021 the site has pictures and PDF files.
#[tokio::test]
async fn a_month_without_a_file_that_is_read_says_so() {
    let server = Site::start().server();
    for issue in ["2018-03", "2021-03"] {
        let failure = table(&server, Some(issue)).await.expect_err("not read");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::UnsupportedResource,
            "{issue}"
        );
        let said = said(&failure);
        assert!(said.contains("July 2021"), "{issue}: {said}");
        assert!(!said.contains("read_publication_text"), "{issue}: {said}");
    }
    for (issue, says) in [
        ("2022-11", "Of 2022 it has: 2022-04, 2022-05"),
        ("2026-12", "The newest is for 2026-07"),
    ] {
        let failure = table(&server, Some(issue))
            .await
            .expect_err("no such month");
        assert_eq!(failure.kind(), ToolErrorKind::NotFound, "{issue}");
        assert!(said(&failure).contains(says), "{issue}: {}", said(&failure));
    }
}

/// One thing changed in the file of July 2026, and nothing is served.
#[test]
fn a_file_with_another_layout_is_refused() {
    let html = file("2026-07");
    for (from, to, says) in [
        ("جويلية", "جوان", "June 2026"),
        ("(مليم/كلغ)", "(دينار/كلغ)", "دينار"),
        ("(طن)", "(كلغ)", "كلغ"),
        ("عدد الملاحظات (الأيام)", "عدد الملاحظات", "عدد الملاحظات"),
        ("معدل التطور الجملي للتزويد", "معدل التطور", "معدل التطور"),
        (">2025<", ">2024<", "2024"),
        ("الأسماك", "اللحوم", "اللحوم"),
        ("4&nbsp;235", "4&nbsp;235,5", "4 235,5"),
        ("خوخ", "", "no name"),
        ("القصعة", "القصعة (15 يوما)", "days"),
    ] {
        let from = if html.contains(from) {
            from.to_owned()
        } else {
            from.replace("&nbsp;", "\u{a0}")
        };
        assert!(html.contains(&from), "{from}");
        let what = refusal(&html.replace(&from, to), month(2026, 7));
        assert!(what.contains(says), "{from} -> {to}: {what}");
    }
    let what = refusal("<html><body>Page introuvable</body></html>", month(2026, 7));
    assert!(what.contains("no table"), "{what}");
}

/// The years of the head tell this year's price from last year's. Exchanged, they are refused.
#[test]
fn exchanged_years_are_refused() {
    let html = file("2026-07");
    let exchanged = html
        .replace(">2025<", ">x<")
        .replace(">2026<", ">2025<")
        .replace(">x<", ">2026<");
    refusal(&exchanged, month(2026, 7));
}

/// A printed change that does not follow from its two values takes the row out, by name.
#[test]
fn a_change_that_does_not_follow_takes_its_row_out() {
    let html = file("2026-07");
    let nbsp = |text: &str| text.replace(' ', "\u{a0}");
    let price = if html.contains("4&nbsp;235") {
        "4&nbsp;235".to_owned()
    } else {
        nbsp("4 235")
    };
    let html = html.replace(&price, "3235");
    let series = read(&html, month(2026, 7)).expect("the rest is read");
    let left_out = &series.left_out.rows;
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].label, "خوخ");
    assert!(left_out[0].why.contains("43"), "{left_out:?}");
    assert!(!series.rows.iter().any(|row| row.label == "خوخ"));
    assert_eq!(series.rows.len(), 33);
}

/// More than one row in ten that fails is not a slip of the observatory's.
#[test]
fn a_file_whose_changes_mostly_fail_is_refused() {
    let html = file("2026-07")
        .replace(">2 ", ">9 ")
        .replace(">2&nbsp;", ">9&nbsp;")
        .replace(">2\u{a0}", ">9\u{a0}");
    match read(&html, month(2026, 7)).expect_err("refused") {
        Why::FailedChecks(which) => assert!(which.len() > 3, "{which:?}"),
        other => panic!("{other:?}"),
    }
}

/// Two products of February 2024 have one name, and vegetables take two pages.
#[test]
fn a_name_that_stands_twice_is_given_twice() {
    let series = read(&file("2024-02"), month(2024, 2)).expect("read");
    let artichokes: Vec<Option<f64>> = series
        .rows
        .iter()
        .filter(|row| row.label == "قنارية")
        .map(|row| row.values[3])
        .collect();
    assert_eq!(artichokes, [Some(5459.0), Some(4000.0)]);
    assert_eq!(
        series
            .rows
            .iter()
            .filter(|row| row.values.is_empty())
            .count(),
        3
    );
}

/// The list says how many entries it has, and a page that shows fewer has changed.
#[tokio::test]
async fn a_list_that_lost_entries_is_refused() {
    for (from, to) in [
        ("à 100 sur", "à 101 sur"),
        ("Mercuriale Bir El Kassaa Juillet 2026", ""),
        ("compteur", "autre"),
    ] {
        let site = Site::start();
        for number in [1, 2] {
            let name = format!("prix-2026-12-28-page-{number}.html");
            let page = String::from_utf8(recorded_of("onagri", &name)).unwrap();
            assert!(page.contains(from) || number == 2);
            site.put(&prices_list(number), page.replace(from, to).into_bytes());
        }
        let failure = listed(&site.server(), Some(2025))
            .await
            .expect_err("changed");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::UpstreamRejected,
            "{from}: {failure:?}"
        );
        assert!(
            said(&failure).contains("/fr/62"),
            "{from}: {}",
            said(&failure)
        );
    }
}

#[tokio::test]
async fn a_question_in_any_of_the_three_languages_finds_the_prices() {
    let site = Site::start();
    let server = site.server();
    for question in [
        "wholesale price of tomatoes",
        "how much do vegetables cost",
        "prix des légumes au marché de gros",
        "prix du poisson à Bir El Kassaa",
        "أسعار الخضر والغلال",
        "سعر الطماطم في سوق الجملة",
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: question.to_owned(),
            }))
            .await
            .map(|Json(hits)| hits.results)
            .expect("found");
        assert_eq!(
            hits[0].id, "onagri:sheet:wholesale-prices_prices",
            "{question}: {hits:?}"
        );
    }
    assert_eq!(site.asked(), 0);
    let read = server
        .fetch(Parameters(PublicationFetchArgs {
            id: "onagri:sheet:wholesale-prices_prices".to_owned(),
        }))
        .await
        .map(|Json(document)| document)
        .expect("fetched");
    for says in [
        "2026-07-01",
        "خوخ",
        "price 2026: 4235",
        "millimes per kilogram",
    ] {
        assert!(read.text.contains(says), "{says}: {}", read.text);
    }
}

/// The files have no pages of text.
#[tokio::test]
async fn prices_are_not_read_as_text() {
    let failure = Site::start()
        .server()
        .read_publication_text(Parameters(ReadTextArgs {
            publication: PRICES.to_owned(),
            issue: None,
            find: None,
            from_page: None,
            pages: None,
        }))
        .await
        .map(|_| ())
        .expect_err("no text");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(
        said(&failure).contains("read_publication_table"),
        "{}",
        said(&failure)
    );
}

/// One product out of some forty.
#[tokio::test]
async fn a_product_is_picked_by_its_name() {
    let site = Site::start();
    let server = site.server();
    let find = async |words: &str| {
        server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: PRICES.to_owned(),
                issue: Some("2026-07".to_owned()),
                table: None,
                first_year: None,
                find: Some(words.to_owned()),
                limit: None,
                offset: None,
            }))
            .await
            .map(|Json(envelope)| envelope.data)
    };
    let peaches = find("خوخ").await.expect("peaches");
    assert_eq!(value(&peaches, "خوخ", "price 2026"), Some(4235.0));
    assert!(peaches.total_rows < 4, "{:?}", peaches.rows);
    let failure = find("chocolat").await.expect_err("no such product");
    assert!(said(&failure).contains("طماطم"), "{}", said(&failure));
}
