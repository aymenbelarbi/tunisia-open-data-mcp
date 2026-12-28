//! The energy ministry's monthly reports and yearly balances: the list and the text (#581),
//! against a local copy of its page.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{ENERGY_PAGE, Site, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tn_publications::{
    ListIssuesArgs, PublicationFetchArgs, PublicationIssues, PublicationSearchArgs,
    PublicationsMcpServer, ReadTextArgs,
};

const REPORT: &str = "energiemines/monthly-report";
const BALANCE: &str = "energiemines/annual-balance";

async fn listed(
    server: &PublicationsMcpServer,
    publication: &str,
    year: Option<u16>,
) -> Result<PublicationIssues, ToolFailure> {
    server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: publication.to_owned(),
            year,
            limit: Some(200),
            offset: None,
        }))
        .await
        .map(|Json(envelope)| envelope.data)
}

fn text_of(publication: &str, issue: Option<&str>) -> ReadTextArgs {
    ReadTextArgs {
        publication: publication.to_owned(),
        issue: issue.map(str::to_owned),
        find: None,
        from_page: None,
        pages: None,
    }
}

/// The 86 reports of the page recorded on 2026-12-28, from the newest. Every one of them counts
/// from January, whatever its title says: "janvier 2025", "mai 2020" or a bare "2023".
#[tokio::test]
async fn every_monthly_report_is_listed_and_counts_from_january() {
    let server = Site::start().server();
    let list = listed(&server, REPORT, None).await.expect("listed");

    let mut months: Vec<String> = Vec::new();
    for (year, from, to) in [
        (2017, 9, 12),
        (2019, 12, 12),
        (2020, 2, 12),
        (2021, 1, 12),
        (2022, 1, 12),
        (2023, 1, 12),
        (2024, 1, 12),
        (2025, 1, 12),
        (2026, 1, 10),
    ] {
        months.extend((from..=to).map(|month| format!("{year}-{month:02}")));
    }
    assert_eq!(months.len(), 86);
    let mut found: Vec<&str> = list.issues.iter().map(|i| i.issue.as_str()).collect();
    assert_eq!(found[0], "2026-10");
    found.sort_unstable();
    assert_eq!(found, months);
    assert_eq!(list.total, Some(86));
    for issue in &list.issues {
        let (year, _) = issue.issue.split_once('-').expect("a month");
        assert_eq!(issue.period_start, format!("{year}-01-01"), "{issue:?}");
        assert!(issue.period_end.starts_with(&issue.issue), "{issue:?}");
        assert!(issue.file.contains("/fileadmin/"), "{issue:?}");
    }
}

/// The balance of each year since 2010, the report the ministry writes on some of them, and its
/// review of ten years.
#[tokio::test]
async fn every_yearly_balance_is_listed() {
    let server = Site::start().server();
    let list = listed(&server, BALANCE, None).await.expect("listed");
    let mut found: Vec<&str> = list.issues.iter().map(|i| i.issue.as_str()).collect();
    found.sort_unstable();
    let mut wanted: Vec<String> = (2010..=2025).map(|year| year.to_string()).collect();
    wanted.extend(["2020", "2021", "2022", "2023", "2025"].map(|year| format!("{year}-report")));
    wanted.push("2010-2019".to_owned());
    wanted.sort_unstable();
    assert_eq!(found, wanted);
    let review = list
        .issues
        .iter()
        .find(|issue| issue.issue == "2010-2019")
        .expect("the review");
    assert_eq!(
        (review.period_start.as_str(), review.period_end.as_str()),
        ("2010-01-01", "2019-12-31")
    );
}

/// A month without a report is named as such, with the months of that year there are.
#[tokio::test]
async fn a_missing_month_is_said_to_be_missing() {
    let server = Site::start().server();
    for (issue, says) in [
        ("2018-05", "It has none for 2018 at all"),
        ("2020-01", "Of 2020 it has: 2020-02, 2020-03"),
        ("2026-11", "The newest is for 2026-10"),
    ] {
        let failure = server
            .read_publication_text(Parameters(text_of(REPORT, Some(issue))))
            .await
            .map(|_| ())
            .expect_err("no such report");
        assert_eq!(failure.kind(), ToolErrorKind::NotFound, "{issue}");
        assert!(said(&failure).contains(says), "{issue}: {}", said(&failure));
    }
}

/// Both publications stand on one page, and it is asked once.
#[tokio::test]
async fn one_page_serves_both_publications() {
    let site = Site::start();
    let server = site.server();
    listed(&server, REPORT, Some(2026)).await.expect("listed");
    listed(&server, BALANCE, Some(2025)).await.expect("listed");
    assert_eq!(*site.asked.lock().unwrap(), [ENERGY_PAGE]);
}

/// A page that lost most of its reports changed; the ministry did not withdraw them.
#[tokio::test]
async fn a_page_with_too_few_reports_is_refused() {
    let site = Site::start();
    let page = String::from_utf8(recorded_of(
        "energiemines",
        "page-publications-2026-12-28.html",
    ))
    .unwrap();
    for (publication, gone, kept) in [
        (REPORT, "Conjoncture énergétique à fin", 36),
        (BALANCE, "Bilan", 0),
    ] {
        site.put(
            ENERGY_PAGE,
            page.replace(gone, "Autre document").into_bytes(),
        );
        let failure = listed(&site.server(), publication, None)
            .await
            .map(|_| ())
            .expect_err("a changed page");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::UpstreamRejected,
            "{publication}"
        );
        assert!(
            said(&failure).contains(&format!("found {kept}")),
            "{publication}: {}",
            said(&failure)
        );
    }
}

/// The text of a report, with the ministry that published it.
#[tokio::test]
async fn a_report_is_read_as_text() {
    let server = Site::start().server();
    let Json(answer) = server
        .read_publication_text(Parameters(ReadTextArgs {
            from_page: Some(5),
            ..text_of(REPORT, None)
        }))
        .await
        .expect("read");
    let text = &answer.data.pages[0].text;
    for line in ["BILAN D'ENERGIE PRIMAIRE", "Unité: ktep-pci"] {
        assert!(text.contains(line), "{line} is not in:\n{text}");
    }
    assert_eq!(answer.data.issue.issue, "2026-10");
    assert_eq!(answer.source.portal, "energiemines");
    assert!(
        answer.data.page.ends_with(ENERGY_PAGE),
        "{}",
        answer.data.page
    );
}

/// A question about energy finds the energy ministry, and its document can be fetched.
#[tokio::test]
async fn a_question_about_energy_finds_the_report() {
    let server = Site::start().server();
    for query in [
        "prix du brent",
        "crude oil production",
        "consommation d'électricité",
        "إنتاج الكهرباء",
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .expect("searched")
            .0
            .results;
        let first = hits
            .first()
            .unwrap_or_else(|| panic!("nothing for {query}"));
        assert_eq!(first.id, "energiemines:sheet:monthly-report", "{query}");
        assert_eq!(first.portal, "energiemines");
        assert!(first.url.as_deref().unwrap().ends_with(ENERGY_PAGE));
    }
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: "energiemines:sheet:monthly-report".to_owned(),
        }))
        .await
        .expect("fetched")
        .0;
    assert!(document.text.contains("BILAN D'ENERGIE PRIMAIRE"));
}
