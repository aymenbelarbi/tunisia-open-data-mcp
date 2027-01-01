//! The water observatory's monthly posts (#606), on pages recorded on 2027-01-01 and cut to their
//! titles and texts.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{Site, ceiling, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tn_publications::{
    ListIssuesArgs, PublicationIssues, PublicationText, PublicationsMcpServer, ReadTextArgs,
};

const REPORTS: &str = "watchwater/monthly-alerts";

fn list_at(number: usize) -> String {
    format!("/fr/blog/publications/?page={number}")
}

/// The first three pages of the list and its last, which here follows them.
fn observatory() -> (Site, PublicationsMcpServer) {
    let site = Site::start();
    for (number, recorded) in [(1, 1), (2, 2), (3, 3), (4, 29)] {
        let page = recorded_of(
            "watchwater",
            &format!("list-2027-01-01-page-{recorded}.html"),
        );
        site.put(&list_at(number), page);
    }
    for (path, name) in [
        (
            "2026/12/8/193-carte-de-la-soif-novembre-2026",
            "post-2026-11",
        ),
        (
            "2026/11/9/190-carte-de-la-soif-octobre-2026",
            "post-2026-10",
        ),
        (
            "2026/1/10/174-bilan-annuel-des-alertes-carte-de-la-soif-2025",
            "post-2025",
        ),
        // A post of 2022 in the place of that of January 2026.
        ("2026/2/5/176-carte-de-la-soif-janvier-2026", "post-2022-03"),
    ] {
        let post = recorded_of("watchwater", &format!("{name}.html"));
        site.put(&format!("/fr/blog/{path}/"), post);
    }
    let server = site.server();
    (site, server)
}

async fn list(server: &PublicationsMcpServer, year: Option<u16>) -> PublicationIssues {
    let asked = ListIssuesArgs {
        publication: REPORTS.to_owned(),
        year,
        limit: Some(200),
        offset: None,
    };
    let answer = server.list_publication_issues(Parameters(asked)).await;
    answer.map(|Json(envelope)| envelope.data).expect("listed")
}

async fn read(
    server: &PublicationsMcpServer,
    issue: Option<&str>,
) -> Result<PublicationText, ToolFailure> {
    let asked = ReadTextArgs {
        publication: REPORTS.to_owned(),
        issue: issue.map(str::to_owned),
        find: None,
        from_page: None,
        pages: None,
    };
    let answer = server.read_publication_text(Parameters(asked)).await;
    answer.map(|Json(envelope)| {
        assert_eq!(
            envelope.source.terms.publisher_kind.as_deref(),
            Some("citizen_reports")
        );
        envelope.data
    })
}

/// Typed from the page. The newest post is the first on the list.
#[tokio::test]
async fn the_newest_month_is_read_as_the_observatory_wrote_it() {
    let (site, server) = observatory();
    let text = read(&server, None).await.unwrap();
    assert_eq!(text.issue.issue, "2026-11");
    assert_eq!(text.issue.period_start, "2026-11-01");
    assert_eq!(text.issue.period_end, "2026-11-30");
    let page = &text.pages[0].text;
    for said in [
        "141 alertes ont été recensés au cours du mois de Novembre 2026.",
        "121 cas de coupures et de perturbations",
        "Le gouvernorat de Mednine arrive en tête avec 26 alertes",
        "9 cas de fuites d’eau",
    ] {
        assert!(page.contains(said), "{said}\n{page}");
    }
    // The account that wrote the post, and the words around it on the page.
    assert!(!page.contains("Publié par"), "{page}");
    assert!(text.note.unwrap().contains("not a measurement"));
    assert!(site.asked() <= ceiling("read_publication_text"));
}

#[tokio::test]
async fn a_month_and_a_year_are_issues_and_a_feast_is_none() {
    let (_site, server) = observatory();
    let all = list(&server, None).await;
    let ids: Vec<&str> = all
        .issues
        .iter()
        .map(|issue| issue.issue.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "2026-11", "2026-10", "2026-09", "2026-08", "2026-07", "2026-06", "2026-05", "2026-04",
            "2026-03", "2026-02", "2026-01", "2025", "2025-12"
        ]
    );
    assert!(all.issues.iter().all(|issue| !issue.read_as_tables));
    let year = read(&server, Some("2025")).await.unwrap();
    assert_eq!(year.issue.period_start, "2025-01-01");
    assert!(year.pages[0].text.contains("3 064 alertes"));
}

/// The post of October 2026 says "September" in its first line. Its title and its text say October.
#[tokio::test]
async fn the_title_names_the_month() {
    let (_site, server) = observatory();
    let text = read(&server, Some("2026-10")).await.unwrap();
    assert!(text.pages[0].text.contains("208 alertes"));
    assert!(text.pages[0].text.contains("mois d'Octobre 2026"));
}

/// Of March 2022 the site shows a picture with the figures in it.
#[tokio::test]
async fn a_picture_is_said_to_be_one() {
    let (_site, server) = observatory();
    let text = read(&server, Some("2026-01")).await.unwrap();
    let page = &text.pages[0].text;
    assert!(page.contains("has a picture, which is not read"), "{page}");
}

#[tokio::test]
async fn a_month_without_a_post_is_not_found() {
    let (_site, server) = observatory();
    let refused = read(&server, Some("2023-07")).await.unwrap_err();
    assert_eq!(
        refused.kind(),
        ToolErrorKind::NotFound,
        "{}",
        said(&refused)
    );
}

/// A full last page is followed by an address that answers 404.
#[tokio::test]
async fn the_end_of_the_list_is_not_an_error() {
    let site = Site::start();
    for number in [1, 2] {
        let page = recorded_of("watchwater", &format!("list-2027-01-01-page-{number}.html"));
        site.put(&list_at(number), page);
    }
    site.put(
        &list_at(3),
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    );
    let server = site.server();
    let all = list(&server, Some(2026)).await;
    // Four months stand on the first page and five on the second.
    assert_eq!(all.issues.len(), 9);
}

/// A list without posts is a page that changed, not an observatory that stopped.
#[tokio::test]
async fn a_list_without_posts_is_refused() {
    let site = Site::start();
    site.put(&list_at(1), b"<html><body>Accueil</body></html>".to_vec());
    let refused = read(&site.server(), None).await.unwrap_err();
    assert_eq!(
        refused.kind(),
        ToolErrorKind::UpstreamRejected,
        "{}",
        said(&refused)
    );
}
