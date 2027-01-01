//! The census and the household survey of the statistics institute (#594, #596): files of two
//! pages, read as text. The pages were recorded on 2026-12-27 and cut to their list of files; the
//! workbook was made for these tests.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{Site, ceiling, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{Caveat, ToolErrorKind, ToolFailure};
use tn_publications::{
    ListIssuesArgs, PublicationIssues, PublicationText, PublicationsMcpServer, ReadTextArgs,
};

const CENSUS: &str = "ins/census-2024";
const THEMES: &str = "ins/census-2024-themes";
const SURVEY: &str = "ins/household-survey-2021";
const WATER: &str = "pourcentage-des-menages-par-principale-source-d-eau-potable";

fn institute() -> (Site, PublicationsMcpServer) {
    let site = Site::start();
    for (path, name) in [
        (
            "recensement-general-de-la-population-et-de-lhabitat-2024",
            "page-census-2024.html",
        ),
        (
            "recensement-general-de-la-population-et-de-lhabitat-2024-analyses-thematiques",
            "page-census-2024-themes.html",
        ),
        (
            "enquete-nationale-sur-le-budget-la-consommation-et-le-niveau-de-vie-des-menages-2021",
            "page-household-survey-2021.html",
        ),
    ] {
        let page = String::from_utf8(recorded_of("ins", name)).unwrap();
        let here = page.replace("https://www.ins.tn", &format!("http://{}", site.addr));
        site.put(&format!("/enquetes/{path}"), here.into_bytes());
    }
    site.put(
        "/sites/default/files-ftp3/files/2025-09/Pourcentage%20des%20m%C3%A9nages%20par%20principale\
         %20source%20d%27eau%20potable_Final.xlsx",
        recorded_of("ins", "made-for-a-test.xlsx"),
    );
    let server = site.server();
    (site, server)
}

async fn list(server: &PublicationsMcpServer, publication: &str) -> PublicationIssues {
    let asked = ListIssuesArgs {
        publication: publication.to_owned(),
        year: None,
        limit: Some(200),
        offset: None,
    };
    let answer = server.list_publication_issues(Parameters(asked)).await;
    answer.map(|Json(envelope)| envelope.data).expect("listed")
}

async fn read(
    server: &PublicationsMcpServer,
    publication: &str,
    issue: Option<&str>,
    find: Option<&str>,
    from_page: Option<u32>,
) -> Result<(PublicationText, Vec<Caveat>), ToolFailure> {
    let asked = ReadTextArgs {
        publication: publication.to_owned(),
        issue: issue.map(str::to_owned),
        find: find.map(str::to_owned),
        from_page,
        pages: None,
    };
    let answer = server.read_publication_text(Parameters(asked)).await;
    answer.map(|Json(envelope)| (envelope.data, envelope.caveats))
}

/// 32, 69 and 7 files stood on the three pages.
#[tokio::test]
async fn every_file_of_a_page_is_listed_with_a_name_of_its_own() {
    let (_site, server) = institute();
    for (publication, files, archives, year) in [
        (CENSUS, 32, 0, "2024"),
        (THEMES, 69, 0, "2024"),
        (SURVEY, 7, 3, "2021"),
    ] {
        let listed = list(&server, publication).await;
        assert_eq!(listed.total, Some(files), "{publication}");
        let mut names: Vec<&String> = listed.issues.iter().map(|i| &i.issue).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), files, "{publication}: a name stands twice");
        let refused = listed
            .issues
            .iter()
            .filter(|i| i.not_read.is_some())
            .count();
        assert_eq!(refused, archives, "{publication}");
        assert!(
            listed
                .issues
                .iter()
                .all(|i| i.period_start.starts_with(year))
        );
        assert!(listed.issues.iter().all(|i| !i.read_as_tables));
    }
    let themes = list(&server, THEMES).await;
    let water = themes
        .issues
        .iter()
        .find(|i| i.issue == WATER)
        .expect(WATER);
    assert_eq!(
        water.title,
        "Pourcentage des ménages par principale source d'eau potable"
    );
}

#[tokio::test]
async fn a_workbook_is_read_sheet_by_sheet_with_its_row_numbers() {
    let (site, server) = institute();
    let (text, _) = read(&server, THEMES, Some(WATER), None, None)
        .await
        .expect("read");
    assert_eq!(
        text.total_pages, 4,
        "130 rows make three pages, and one more sheet"
    );
    let first = text.pages[0].text.clone();
    assert!(first.contains("Ensemble"), "{first}");
    assert!(
        first.contains("2 | Gouvernorat | Ménages |  | Taille moyenne"),
        "{first}"
    );
    assert!(
        first.contains("4 | Lieu 1 | 1001 | 2001 | 3.001"),
        "{first}"
    );
    let second = &text.pages[1].text;
    assert!(
        second.contains("3 |  | 2014 | 2024 | 2024"),
        "the head stands on every page: {second}"
    );
    assert!(!second.contains("| Lieu 1 |"), "{second}");
    assert!(site.asked() <= ceiling("read_publication_text"));

    let (text, _) = read(&server, THEMES, Some(WATER), None, Some(4))
        .await
        .expect("read");
    assert!(
        text.pages[0].text.contains("2 | Communal | 0.69"),
        "{}",
        text.pages[0].text
    );
    assert!(
        !format!("{text:?}").contains("caché"),
        "a hidden sheet is not given"
    );
    assert!(
        first.contains("hidden sheets, which are not given: Brouillon"),
        "{first}"
    );
}

#[tokio::test]
async fn a_place_is_found_in_a_workbook() {
    let (_site, server) = institute();
    let (text, _) = read(&server, THEMES, Some(WATER), Some("Lieu 130"), None)
        .await
        .expect("read");
    assert_eq!(text.found_on, Some(vec![3]));
    assert!(
        text.pages[0]
            .text
            .contains("133 | Lieu 130 | 1130 | 2130 | 3.13")
    );
}

/// The names are long, so words that only one of them has are enough.
#[tokio::test]
async fn a_file_is_named_by_words_of_its_own() {
    let (_site, server) = institute();
    let several = read(
        &server,
        THEMES,
        Some("ménages source eau potable"),
        None,
        None,
    )
    .await;
    let several = several.expect_err("the source, and the distance to it");
    assert_eq!(several.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&several).contains(WATER), "{}", said(&several));
    let named = read(&server, THEMES, Some("Migration externe"), None, None).await;
    // The copy of the site has no such file, so the refusal is the site's.
    assert_eq!(
        named.expect_err("no file").kind(),
        ToolErrorKind::PortalUnavailable
    );
}

#[tokio::test]
async fn what_is_not_read_says_why() {
    let (_site, server) = institute();
    let none = read(&server, CENSUS, None, None, None)
        .await
        .expect_err("no newest");
    assert!(
        said(&none).contains("list_publication_issues"),
        "{}",
        said(&none)
    );

    let archive = read(&server, SURVEY, Some("fichiersdepenses"), None, None).await;
    let archive = archive.expect_err("an archive");
    assert_eq!(archive.kind(), ToolErrorKind::UnsupportedResource);
    assert!(said(&archive).contains(".rar"), "{}", said(&archive));

    let unknown = read(&server, CENSUS, Some("poissons"), None, None)
        .await
        .expect_err("none");
    assert_eq!(
        unknown.kind(),
        ToolErrorKind::NotFound,
        "{}",
        said(&unknown)
    );
}
