//! The notices of the public procurement site (#602), against answers recorded in Tunis on
//! 2027-01-01 and one page recorded on 2026-12-27.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{Site, ceiling, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{
    Notices, NoticesArgs, PublicationFetchArgs, PublicationSearchArgs, PublicationsMcpServer,
    ReadTableArgs,
};

const TENDERS: &str = "marchespublics/tenders";
const AWARDS: &str = "marchespublics/awards";

fn of(publication: &str) -> NoticesArgs {
    NoticesArgs {
        publication: publication.to_owned(),
        query: None,
        published_from: None,
        published_to: None,
        award: None,
        limit: None,
        offset: None,
    }
}

async fn ask(
    server: &PublicationsMcpServer,
    args: NoticesArgs,
) -> Result<ResultEnvelope<Notices>, ToolFailure> {
    let answer = server.search_public_procurement(Parameters(args)).await;
    answer.map(|Json(envelope)| envelope)
}

/// A copy of the site that answers one address.
fn answering(path: &str, name: &str) -> (Site, PublicationsMcpServer) {
    let site = Site::start();
    site.put(path, recorded_of("marchespublics", name));
    let server = site.server();
    (site, server)
}

#[tokio::test]
async fn a_search_goes_to_the_site_with_its_words_and_days() {
    let (site, server) = answering(
        "/fr/appels-doffres?draw=1&start=0&length=10&keywords=assurance&publication_date_from=2026-11-01&publication_date_to=2026-12-31",
        "tenders-assurance-2027-01-01.json",
    );
    let asked = NoticesArgs {
        query: Some("assurance".into()),
        published_from: Some("2026-11".into()),
        published_to: Some("2026-12".into()),
        ..of(TENDERS)
    };
    let answer = ask(&server, asked).await.expect("read").data;
    assert_eq!((answer.returned, answer.total), (3, 679));
    let third = &answer.notices[2];
    assert_eq!(third.id, "Tender-104949");
    assert_eq!(
        third.subject,
        "SOUSCRIPTION D'UN CONTRAT D'ASSURANCE POUR L'APAL ANNEES 2027-2028-2029"
    );
    assert_eq!(
        third.buyer,
        "Agence de Protection et d'Aménagement du Littoral"
    );
    assert_eq!(third.published, "2026-11-26 12:05:54");
    assert_eq!(third.closes.as_deref(), Some("2027-01-27 10:00:00"));
    assert_eq!(third.small_firms_only, Some(false));
    assert_eq!(
        third.page,
        "https://www.marchespublics.gov.tn/fr/appels-doffres/Tender-104949"
    );
    assert_eq!(site.asked(), 1);
}

/// Every line of a recorded answer is given, and nothing of it is changed.
#[tokio::test]
async fn every_notice_of_an_answer_is_given_as_it_stands() {
    for (publication, path, name) in [
        (
            TENDERS,
            "/fr/appels-doffres",
            "tenders-newest-2027-01-01.json",
        ),
        (AWARDS, "/fr/resultats", "awards-newest-2027-01-01.json"),
    ] {
        let (_site, server) = answering(&format!("{path}?draw=1&start=0&length=8"), name);
        let asked = NoticesArgs {
            limit: Some(8),
            ..of(publication)
        };
        let answer = ask(&server, asked).await.expect("read").data;
        let raw: serde_json::Value =
            serde_json::from_slice(&recorded_of("marchespublics", name)).unwrap();
        let lines = raw["data"].as_array().unwrap();
        assert_eq!(answer.notices.len(), lines.len());
        assert_eq!(answer.next_offset, Some(8));
        for (notice, line) in answer.notices.iter().zip(lines) {
            assert_eq!(notice.id, line["id"]);
            assert_eq!(notice.published, line["publication_date"]);
            let tender = if publication == AWARDS {
                &line["lot"]["tender"]
            } else {
                line
            };
            assert_eq!(notice.subject, tender["title_fr"]);
            assert_eq!(notice.buyer, tender["organization"]["name_fr"]);
            if publication == AWARDS {
                assert_eq!(notice.tender.as_deref(), tender["id"].as_str());
                let outcome = match line["award_category"].as_u64() {
                    Some(157) => "awarded",
                    Some(158) => "unsuccessful",
                    other => panic!("{other:?}"),
                };
                assert_eq!(notice.outcome.as_deref(), Some(outcome));
            }
        }
    }
}

/// The page of one award has what the list has not: amounts, and the firm.
#[tokio::test]
async fn an_award_gives_its_amounts_and_its_firm() {
    let (_site, server) = answering("/fr/resultats/Award-209019", "award-209019.html");
    let asked = NoticesArgs {
        award: Some("Award-209019".into()),
        ..of(AWARDS)
    };
    let answer = ask(&server, asked).await.expect("read").data;
    let award = answer.award.expect("an award");
    assert_eq!(award.tender.as_deref(), Some("Tender-104108"));
    assert_eq!(award.before_tax.as_deref(), Some("703713.02 TND"));
    assert_eq!(award.with_tax.as_deref(), Some("787735.532 TND"));
    assert_eq!(award.winners.len(), 1);
    assert_eq!(award.winners[0].company.as_deref(), Some("ZITOUNA TAKAFUL"));
    assert_eq!(
        award.winners[0].registry_number.as_deref(),
        Some("1183749M")
    );
    assert!(award.withheld.is_empty(), "{:?}", award.withheld);
}

/// ADR-0028: a person who wins is not named, nor is anyone under a label that is not known.
#[tokio::test]
async fn a_person_who_won_is_not_named() {
    let page = String::from_utf8(recorded_of("marchespublics", "award-209019.html")).unwrap();
    for (changed, says) in [
        (
            page.replace("Personne morale", "Personne physique"),
            "a person",
        ),
        (
            page.replace("<th>Personnalité juridique</th>", "<th>Nature</th>"),
            "does not say",
        ),
        (
            page.replace("Raison sociale fr", "Nom et prénom"),
            "Nom et prénom",
        ),
    ] {
        let site = Site::start();
        site.put("/fr/resultats/Award-209019", changed.into_bytes());
        let asked = NoticesArgs {
            award: Some("Award-209019".into()),
            ..of(AWARDS)
        };
        let answer = ask(&site.server(), asked).await.expect("read");
        let whole = serde_json::to_string(&answer.data).unwrap();
        assert!(!whole.contains("ZITOUNA"), "{whole}");
        let withheld = answer.data.award.expect("an award").withheld.join(" ");
        assert!(withheld.contains(says), "{withheld}");
    }
}

#[tokio::test]
async fn what_cannot_be_asked_is_refused_before_the_site_is() {
    let site = Site::start();
    let server = site.server();
    for (asked, says) in [
        (
            NoticesArgs {
                award: Some("209019".into()),
                ..of(AWARDS)
            },
            "Award-209019",
        ),
        (
            NoticesArgs {
                award: Some("Award-1/../../login".into()),
                ..of(AWARDS)
            },
            "Award-209019",
        ),
        (
            NoticesArgs {
                award: Some("Award-209019".into()),
                ..of(TENDERS)
            },
            AWARDS,
        ),
        (
            NoticesArgs {
                published_from: Some("01/12/2026".into()),
                ..of(TENDERS)
            },
            "2026-12",
        ),
        (
            NoticesArgs {
                published_from: Some("2026-12".into()),
                published_to: Some("2026-11".into()),
                ..of(TENDERS)
            },
            "after",
        ),
        (of("bct/daily-rates"), "read_publication_table"),
    ] {
        let refused = ask(&server, asked).await.expect_err("refused");
        assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments);
        assert!(said(&refused).contains(says), "{}", said(&refused));
    }
    assert_eq!(site.asked(), 0);
}

/// Without the header the site answers the same address with its page, under HTTP 200.
#[tokio::test]
async fn a_page_instead_of_the_lines_is_no_empty_answer() {
    let site = Site::start();
    for body in [
        "<!DOCTYPE html><html></html>",
        r#"{"authorized":false,"msg":"x"}"#,
    ] {
        site.put("/fr/appels-doffres?draw=1&start=0&length=10", body.into());
        let refused = ask(&site.server(), of(TENDERS)).await.expect_err("refused");
        assert_eq!(
            refused.kind(),
            ToolErrorKind::UpstreamRejected,
            "{}",
            said(&refused)
        );
    }
}

#[tokio::test]
async fn an_unreachable_site_says_where_it_answers() {
    let refused = ask(&Site::start().server(), of(TENDERS))
        .await
        .expect_err("down");
    assert!(
        said(&refused).contains("inside Tunisia"),
        "{}",
        said(&refused)
    );
}

#[tokio::test]
async fn the_other_tools_point_to_this_one() {
    let (site, server) = answering(
        "/fr/appels-doffres?draw=1&start=0&length=10",
        "tenders-newest-2027-01-01.json",
    );
    let args = ReadTableArgs {
        publication: TENDERS.into(),
        issue: None,
        table: None,
        first_year: None,
        find: None,
        limit: None,
        offset: None,
    };
    let refused = server.read_publication_table(Parameters(args)).await;
    let refused = refused.map(|_| ()).expect_err("no table");
    assert!(
        said(&refused).contains("search_public_procurement"),
        "{}",
        said(&refused)
    );

    for (query, id) in [
        ("appels d'offres travaux", "marchespublics:sheet:tenders"),
        ("who won the public contract", "marchespublics:sheet:awards"),
        ("صفقات عمومية طلب عروض", "marchespublics:sheet:tenders"),
    ] {
        let hits = server.search(Parameters(PublicationSearchArgs {
            query: query.into(),
        }));
        let Json(hits) = hits.await.expect("found");
        assert!(
            hits.results.iter().take(2).any(|hit| hit.id == id),
            "{query}: {hits:?}"
        );
    }
    let id = "marchespublics:sheet:tenders".to_owned();
    let Json(read) = server
        .fetch(Parameters(PublicationFetchArgs { id }))
        .await
        .expect("read");
    assert!(read.text.contains("Tender-"), "{}", read.text);
    assert!(site.asked() <= ceiling("search_public_procurement"));
}
