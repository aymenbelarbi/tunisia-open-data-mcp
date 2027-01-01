//! The Central Bank's tables (#600), against answers recorded in Tunis on 2027-01-01.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use std::sync::Arc;

use publisher_sites::{Site, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_cache::ManualClock;
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{
    PublicationTable, PublicationsMcpServer, Publisher, ReadTableArgs, Series, read_bank_table,
};

/// Noon of 31 December 2026.
const NOW: u64 = 1_798_718_400;

fn file(name: &str) -> String {
    String::from_utf8(recorded_of("bct", &format!("{name}.html"))).expect("text")
}

fn read(publication: &str, name: &str) -> Series {
    read_bank_table(&file(name), publication).expect("read")
}

fn value(series: &Series, label: &str, column: &str) -> Option<f64> {
    let place = series.columns.iter().position(|c| c.key() == column);
    let place = place.unwrap_or_else(|| panic!("no column {column}"));
    let row = series.rows.iter().find(|row| row.label.contains(label));
    row.unwrap_or_else(|| panic!("no row {label}")).values[place]
}

fn export(code: &str, indicators: u16, from: &str, to: &str) -> String {
    let all: String = (1..=indicators)
        .map(|n| format!(",%27V{code}{n:03}%27"))
        .collect();
    format!(
        "/bct/siteprod/stat_mens_csv.jsp?pilote=PL{code}&cat=%270%27{all}&db={from}&df={to}&la="
    )
}

/// A copy of the bank's site that answers one export, on 31 December 2026.
fn bank(path: &str, name: &str) -> (Site, PublicationsMcpServer) {
    let site = Site::start();
    site.put(path, file(name).into_bytes());
    let clients = Publisher::ALL.map(|publisher| site.client(publisher));
    let clock = Arc::new(ManualClock::new(NOW));
    let server = PublicationsMcpServer::over_with_clock(clients, clock);
    (site, server)
}

fn of(publication: &str) -> ReadTableArgs {
    ReadTableArgs {
        publication: publication.to_owned(),
        issue: None,
        table: None,
        first_year: None,
        find: None,
        limit: None,
        offset: None,
    }
}

async fn table(
    server: &PublicationsMcpServer,
    args: ReadTableArgs,
) -> Result<ResultEnvelope<PublicationTable>, ToolFailure> {
    let answer = server.read_publication_table(Parameters(args)).await;
    answer.map(|Json(envelope)| envelope)
}

fn columns(table: &PublicationTable) -> Vec<String> {
    table.columns.iter().map(|column| column.key()).collect()
}

/// What the answer says is not in it.
fn missing(answer: &ResultEnvelope<PublicationTable>) -> Option<&str> {
    answer.caveats.iter().find_map(|caveat| match caveat {
        Caveat::PartialCoverage { detail } => Some(detail.as_str()),
        _ => None,
    })
}

/// Typed from the answer's text, not from this reader.
#[test]
fn a_daily_rate_stands_under_its_day() {
    let rates = read("bct/daily-rates", "daily-rates-2026-12-23");
    assert_eq!(rates.rows.len(), 4);
    for (currency, day, rate) in [
        ("Dollar US", "2026-12-23", 3.13891),
        ("Dollar US", "2026-12-28", 3.14323),
        ("Euro", "2026-12-24", 3.32633),
        ("Yen (1000)", "2026-12-25", 19.07760),
        ("Dirham marocain (10)", "2026-12-28", 3.00900),
    ] {
        assert_eq!(value(&rates, currency, day), Some(rate), "{currency} {day}");
    }
}

/// The bank writes a year a line and a month a column. Here each month is a column of one row.
#[test]
fn a_rate_of_the_month_stands_under_its_month() {
    let rates = read("bct/money-market-rate", "money-market-2025");
    assert_eq!(rates.rows.len(), 1);
    assert_eq!(value(&rates, "TMM", "2025-01"), Some(7.99));
    assert_eq!(value(&rates, "TMM", "2025-12"), Some(7.49));
    assert_eq!(value(&rates, "TMM", "2026-12"), Some(6.99));
    assert_eq!(rates.columns.len(), 24);
}

/// The names of the debt table repeat under each sector. Every total is the sum of its parts to
/// the last printed digit, in all six quarters.
#[test]
fn the_debt_names_its_sector_and_adds_up() {
    let debt = read("bct/external-debt", "external-debt-2025-03");
    assert_eq!((debt.rows.len(), debt.columns.len()), (59, 6));
    let of = |label: &str| value(&debt, label, "2026-06").expect(label);
    assert_eq!(of("(general government)"), 54390.1);
    assert_eq!(of("(other sectors, long term: loans)"), 11644.3);
    assert_eq!(of("(gross external debt)"), 127714.4);
    for quarter in debt.columns.iter().map(|column| column.key()) {
        let of = |label: &str| value(&debt, label, &quarter).expect(label);
        let parts = of("(general government)")
            + of("(central bank)")
            + of("(banks other than the central bank)")
            + of("(other sectors)")
            + of("(direct investment: loans between companies)");
        assert!(
            (parts - of("(gross external debt)")).abs() < 0.3,
            "{quarter}"
        );
        for sector in ["general government", "central bank", "other sectors"] {
            let parts =
                of(&format!("({sector}, short term)")) + of(&format!("({sector}, long term)"));
            assert!(
                (parts - of(&format!("({sector})"))).abs() < 0.3,
                "{sector} {quarter}"
            );
        }
    }
    let mut labels: Vec<&str> = debt.rows.iter().map(|row| row.label.as_str()).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), 59, "two rows have one name");
}

/// `Variation en%` stands three times in the bank's table. The flows run from January.
#[test]
fn a_change_names_what_changed() {
    let payments = read("bct/external-payments", "payments-2026-07");
    assert_eq!(
        value(&payments, "imports of goods, change", "2026-09"),
        Some(13.1)
    );
    assert_eq!(
        value(&payments, "exports of goods, change", "2026-09"),
        Some(8.6)
    );
    assert_eq!(
        value(&payments, "debt service, change", "2026-07"),
        Some(-17.9)
    );
    assert_eq!(value(&payments, "days of imports", "2026-08"), Some(100.0));
    let months: Vec<_> = payments.columns.iter().map(|c| c.months.clone()).collect();
    assert_eq!(months[2].as_deref(), Some("January-September"));
}

/// The bank prints `-` where there is no rate: the old ouguiya ended in 2018.
#[test]
fn a_dash_is_no_figure() {
    let rates = read("bct/yearly-rates", "yearly-rates-2025");
    assert_eq!(value(&rates, "Dollar des USA", "2025"), Some(2.9966));
    assert_eq!(value(&rates, "(MRU)", "2025"), Some(0.7524));
    assert_eq!(value(&rates, "(MRO)", "2025"), None);
    assert!(rates.gaps.is_empty());
}

#[test]
fn another_table_than_the_known_one_is_refused() {
    let html = file("payments-2026-07").replace("Taux de couverture (en %)", "Taux de change");
    let error = read_bank_table(&html, "bct/external-payments").expect_err("refused");
    assert!(error.to_string().contains("Taux de couverture"), "{error}");

    let short = file("daily-rates-2026-12-23").replacen("23/12/2026", "", 1);
    read_bank_table(&short, "bct/daily-rates").expect_err("a date is missing");
}

/// The bank answers an unknown request with a page of apology under HTTP 200.
#[test]
fn a_page_without_the_tables_is_refused() {
    let page = "<html><body><h1>Problème rencontré</h1></body></html>";
    read_bank_table(page, "bct/daily-rates").expect_err("refused");
}

#[tokio::test]
async fn the_rate_of_a_day_is_one_column() {
    let (_site, server) = bank(
        &export("203130", 4, "20261214", "20261228"),
        "daily-rates-2026-12-23",
    );
    let answer = table(
        &server,
        ReadTableArgs {
            issue: Some("2026-12-28".into()),
            ..of("bct/daily-rates")
        },
    )
    .await
    .expect("read");
    assert_eq!(columns(&answer.data), ["2026-12-28"]);
    assert_eq!(answer.data.rows[1].values["2026-12-28"], Some(3.31259));
    assert_eq!(missing(&answer), None);
    let address = answer.source.url.expect("an address");
    assert!(
        address.ends_with("tableau_statistique_q.jsp?params=PL203130"),
        "{address}"
    );
}

/// #600: 27 December 2026 was a Sunday.
#[tokio::test]
async fn a_day_without_a_rate_says_so_and_gives_the_one_before() {
    let (_site, server) = bank(
        &export("203130", 4, "20261213", "20261227"),
        "daily-rates-2026-12-23",
    );
    let answer = table(
        &server,
        ReadTableArgs {
            issue: Some("2026-12-27".into()),
            ..of("bct/daily-rates")
        },
    )
    .await
    .expect("read");
    assert_eq!(columns(&answer.data), ["2026-12-25"]);
    let detail = missing(&answer).expect("a caveat");
    assert!(
        detail.contains("2026-12-27") && detail.contains("2026-12-25"),
        "{detail}"
    );
}

#[tokio::test]
async fn days_without_any_rate_are_not_found() {
    let (_site, server) = bank(
        &export("203130", 4, "20261213", "20261227"),
        "daily-rates-none",
    );
    let refused = table(
        &server,
        ReadTableArgs {
            issue: Some("2026-12-27".into()),
            ..of("bct/daily-rates")
        },
    )
    .await
    .expect_err("no line");
    assert_eq!(refused.kind(), ToolErrorKind::NotFound);
    assert!(said(&refused).contains("2004"), "{}", said(&refused));
}

/// Without a period the newest are shown, and the question is put once.
#[tokio::test]
async fn the_newest_are_shown_when_no_period_is_asked_for() {
    let (site, server) = bank(
        &export("203105", 12, "20250101", "20261231"),
        "money-market-2025",
    );
    for _ in 0..2 {
        let answer = table(&server, of("bct/money-market-rate"))
            .await
            .expect("read");
        assert_eq!(columns(&answer.data).len(), 12);
        assert_eq!(columns(&answer.data)[11], "2026-12");
    }
    assert_eq!(site.asked(), 1);
}

#[tokio::test]
async fn a_year_or_a_first_year_chooses_the_months() {
    let (_site, server) = bank(
        &export("203105", 12, "20250101", "20261231"),
        "money-market-2025",
    );
    let answer = table(
        &server,
        ReadTableArgs {
            first_year: Some(2025),
            ..of("bct/money-market-rate")
        },
    )
    .await
    .expect("read");
    assert_eq!(columns(&answer.data).len(), 24);

    let (_site, server) = bank(
        &export("203105", 12, "20250101", "20251231"),
        "money-market-2025",
    );
    let answer = table(
        &server,
        ReadTableArgs {
            issue: Some("2025-03".into()),
            ..of("bct/money-market-rate")
        },
    )
    .await
    .expect("read");
    assert_eq!(columns(&answer.data), ["2025-03"]);
}

/// A month inside a quarter is answered with its quarter.
#[tokio::test]
async fn a_month_names_its_quarter() {
    let (_site, server) = bank(
        &export("130200", 59, "20260401", "20260630"),
        "external-debt-2025-03",
    );
    let asked = ReadTableArgs {
        issue: Some("2026-05".into()),
        find: Some("gross external debt".into()),
        ..of("bct/external-debt")
    };
    let answer = table(&server, asked).await.expect("read");
    assert_eq!(columns(&answer.data), ["2026-06"]);
    assert_eq!(answer.data.rows.len(), 1);
    assert_eq!(answer.data.rows[0].values["2026-06"], Some(127714.4));
}

#[tokio::test]
async fn years_of_daily_rates_are_refused_before_the_bank_is_asked() {
    let (site, server) = bank("/", "daily-rates-none");
    for asked in [
        ReadTableArgs {
            first_year: Some(2010),
            ..of("bct/daily-rates")
        },
        ReadTableArgs {
            issue: Some("1999".into()),
            ..of("bct/daily-rates")
        },
        ReadTableArgs {
            issue: Some("yesterday".into()),
            ..of("bct/daily-rates")
        },
        ReadTableArgs {
            issue: Some("2025".into()),
            first_year: Some(2025),
            ..of("bct/yearly-rates")
        },
        ReadTableArgs {
            table: Some("balance".into()),
            ..of("bct/daily-rates")
        },
    ] {
        let refused = table(&server, asked).await.expect_err("refused");
        assert_eq!(
            refused.kind(),
            ToolErrorKind::InvalidArguments,
            "{}",
            said(&refused)
        );
    }
    assert_eq!(site.asked(), 0);
}

/// From abroad the bank's site answers with a page of maintenance and HTTP 500.
#[tokio::test]
async fn a_failure_says_that_the_site_answers_only_in_tunisia() {
    let (_site, server) = bank("/", "daily-rates-none");
    let failed = table(&server, of("bct/daily-rates"))
        .await
        .expect_err("down");
    assert!(
        said(&failed).contains("inside Tunisia"),
        "{}",
        said(&failed)
    );
}
