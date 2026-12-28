//! The agriculture observatory's daily rainfall reports (#586, #588), against a local copy of its
//! pages.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{Site, ceiling, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{
    Entry, HowOften, Kind, ListIssuesArgs, PublicationIssues, PublicationSearchArgs,
    PublicationText, PublicationsMcpServer, ReadTextArgs, issues_of,
};

const RAIN: &str = "onagri/daily-rainfall";
const DECEMBER_28: &str = "/uploads/1798446506_6af3e3468e02d182abfe.pdf";
const DECEMBER_25: &str = "/uploads/1798188576_733c65d2679804b41327.pdf";
const DECEMBER_8: &str = "/uploads/1796803548_f4894425b5e8214a40d2.pdf";
const LIST: &str = "/Pluviometrie-journaliere/fr/181?limit=100&page=1";

/// The page of the site's search for reports whose title has these words.
fn search(words: &str, page: usize) -> String {
    format!("/search_3/fr/181?limit=100&titre={words}&page={page}")
}

/// The site with the pages recorded on 2026-12-28. A month that is not recorded has no report, as
/// June 2014 has none.
fn site() -> Site {
    let site = Site::start();
    let nothing = recorded_of("onagri", "pluie-recherche-2014-06.html");
    for month in [
        "mai+2014",
        "juin+2014",
        "juillet+2014",
        "janvier+2027",
        "fevrier+2027",
    ] {
        site.put(&search(month, 1), nothing.clone());
    }
    for (path, name) in [
        (LIST.to_owned(), "pluie-2026-12-28-page-1.html"),
        (search("2026", 1), "pluie-recherche-2026-page-1.html"),
        (search("2026", 2), "pluie-recherche-2026-page-2.html"),
        (search("decembre+2026", 1), "pluie-recherche-2026-12.html"),
        (search("novembre+2026", 1), "pluie-recherche-2026-11.html"),
        (search("novembre+2014", 1), "pluie-recherche-2014-11.html"),
        (search("septembre+2025", 1), "pluie-recherche-2025-09.html"),
        (
            search("september+2025", 1),
            "pluie-recherche-2025-09-september.html",
        ),
        (DECEMBER_28.to_owned(), "pluies-24h-2026-12-28.pdf"),
        (DECEMBER_25.to_owned(), "pluviometrie-2026-12-25.pdf"),
        (DECEMBER_8.to_owned(), "pluies-24h-2026-12-08.pdf"),
    ] {
        site.put(&path, recorded_of("onagri", name));
    }
    site
}

async fn listed(
    server: &PublicationsMcpServer,
    year: Option<u16>,
    limit: Option<u32>,
) -> Result<ResultEnvelope<PublicationIssues>, ToolFailure> {
    server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: RAIN.to_owned(),
            year,
            limit,
            offset: None,
        }))
        .await
        .map(|Json(envelope)| envelope)
}

async fn read(
    server: &PublicationsMcpServer,
    day: Option<&str>,
) -> Result<ResultEnvelope<PublicationText>, ToolFailure> {
    server
        .read_publication_text(Parameters(ReadTextArgs {
            publication: RAIN.to_owned(),
            issue: day.map(str::to_owned),
            find: None,
            from_page: None,
            pages: None,
        }))
        .await
        .map(|Json(envelope)| envelope)
}

/// The day of each way a title was written since 2014, as a Python program reads it. The list of
/// 2026-12-28 has 4,051 titles in these 57 ways.
#[test]
fn every_way_of_writing_a_title_gives_its_day() {
    let titles = String::from_utf8(recorded_of("", "second-reader-rain-days.tsv")).unwrap();
    let mut read = 0;
    for line in titles.lines().skip(1) {
        let (title, day) = line.split_once('\t').expect("a title and a day");
        let issues = issues_of(
            Kind::DailyRainfall,
            &[Entry {
                title: title.to_owned(),
                url: url::Url::parse("https://www.onagri.nat.tn/uploads/a.pdf").unwrap(),
            }],
        );
        let issue = issues
            .first()
            .unwrap_or_else(|| panic!("no day in `{title}`"));
        assert_eq!(issue.id, day, "{title}");
        assert_eq!(
            (issue.period.start(), issue.period.end()),
            (day.to_owned(), day.to_owned())
        );
        read += 1;
    }
    assert_eq!(read, 57);
}

/// The file of 17 July 2014 also stands on the list as that of 17 December. Both days are listed;
/// the same document read twice, because a page moved meanwhile, is one.
#[test]
fn one_file_under_two_days_is_two_reports() {
    let of = |title: &str| Entry {
        title: title.to_owned(),
        url: url::Url::parse("https://www.onagri.nat.tn/uploads/pluviometrie/17-07-2014.pdf")
            .unwrap(),
    };
    let july = "Pluviométire du 17 juillet 2014";
    let entries = [of(july), of("Pluviométrie du 17 décembre 2014"), of(july)];
    let days: Vec<(String, usize)> = issues_of(Kind::DailyRainfall, &entries)
        .into_iter()
        .map(|issue| (issue.id, issue.also_at.len()))
        .collect();
    assert_eq!(
        days,
        [("2014-07-17".to_owned(), 0), ("2014-12-17".to_owned(), 0)]
    );
}

/// One search and the file, whatever the year.
#[tokio::test]
async fn a_named_day_takes_one_search_and_its_file() {
    let site = site();
    let answer = read(&site.server(), Some("2026-12-25"))
        .await
        .expect("read");
    assert_eq!(
        *site.asked.lock().unwrap(),
        [search("decembre+2026", 1), DECEMBER_25.to_owned()]
    );
    assert!(2 <= ceiling("read_publication_text"));
    let report = &answer.data;
    assert_eq!(
        (
            report.issue.issue.as_str(),
            report.issue.period_start.as_str(),
            report.issue.period_end.as_str(),
            report.total_pages,
        ),
        ("2026-12-25", "2026-12-25", "2026-12-25", 2)
    );
    let page = &report.pages[0].text;
    for says in ["جندوبة", "170,3", "المعدل"] {
        assert!(page.contains(says), "{says}: {page}");
    }
}

/// The first page of the list starts with the newest uploads and goes on with those of 2014.
#[tokio::test]
async fn the_newest_report_stands_on_the_first_page() {
    let site = site();
    site.put(
        DECEMBER_28,
        recorded_of("onagri", "pluies-24h-2026-12-08.pdf"),
    );
    let answer = read(&site.server(), None).await.expect("read");
    assert_eq!(answer.data.issue.issue, "2026-12-28");
    assert_eq!(
        *site.asked.lock().unwrap(),
        [LIST.to_owned(), DECEMBER_28.to_owned()]
    );
}

/// Reports whose titles are written in another way, or that stand on the list twice.
#[tokio::test]
async fn a_day_is_found_whatever_its_title_looks_like() {
    let site = site();
    let table = recorded_of("onagri", "pluviometrie-2026-12-25.pdf");
    let server = site.server();
    for (day, file, searches) in [
        ("2014-11-06", "/uploads/pluviometrie/", 1),
        ("2014-11-03", "/uploads/pluviometrie/03_11_2014.pdf", 0),
        ("2025-09-30", "/uploads/pluviometrie/", 1),
        (
            "2025-09-24",
            "/uploads/pluviometrie/pluvio%2024-09-2025.pdf",
            1,
        ),
        ("2026-11-29", "/uploads/", 1),
    ] {
        let before = site.asked();
        let failure = read(&server, Some(day)).await.expect_err("no such file");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::PortalUnavailable,
            "{day}: {failure:?}"
        );
        let asked = site.asked.lock().unwrap()[before..].to_vec();
        assert_eq!(asked.len(), searches + 1, "{day}: {asked:?}");
        let last = asked.last().unwrap();
        assert!(
            last.starts_with(file) && last.ends_with(".pdf"),
            "{day}: {last}"
        );
        site.put(last, table.clone());
        let report = read(&server, Some(day)).await.expect("read").data;
        assert_eq!(report.issue.issue, day);
        assert_eq!(report.issue.also_at.len(), usize::from(day == "2014-11-03"));
    }
}

/// Days without a report get the nearest ones, and no answer.
#[tokio::test]
async fn a_day_without_a_report_names_the_nearest() {
    for (day, says, requests) in [
        // Between two of the same month.
        ("2026-12-26", ["2026-12-25", "2026-12-28"], 1),
        // The last of its month, and the first.
        ("2026-11-30", ["2026-11-29", "2026-12-01"], 2),
        // Not out yet.
        ("2027-01-02", ["2026-12-28", "none after it"], 3),
        // Before the first.
        ("2014-06-15", ["2014-05-01 to 2014-07-31", "2 July 2014"], 3),
    ] {
        let site = site();
        let failure = read(&site.server(), Some(day))
            .await
            .expect_err("no report");
        assert_eq!(failure.kind(), ToolErrorKind::NotFound, "{day}");
        let told = said(&failure);
        assert!(told.contains(day), "{day}: {told}");
        for says in says {
            assert!(told.contains(says), "{day}: {says}: {told}");
        }
        assert_eq!(site.asked(), requests, "{day}: {:?}", site.asked);
    }
    let site = site();
    let failure = read(&site.server(), Some("2013-12-25"))
        .await
        .expect_err("too early");
    assert!(said(&failure).contains("2 July 2014"), "{}", said(&failure));
    assert_eq!(site.asked(), 0);
}

#[tokio::test]
async fn a_report_is_named_by_its_day() {
    let site = site();
    let server = site.server();
    for wrong in ["2026", "2026-12", "25 décembre", "2026-12-32", "2026-13-01"] {
        let failure = read(&server, Some(wrong)).await.expect_err("not a day");
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "{wrong}");
        assert!(
            said(&failure).contains("a day such as `2026-12-25`"),
            "{}",
            said(&failure)
        );
    }
    assert_eq!(site.asked(), 0);
}

/// The 151 entries of 2026 are 148 days: three have two uploads.
#[tokio::test]
async fn the_days_of_a_year_are_listed_from_the_newest() {
    let site = site();
    let answer = listed(&site.server(), Some(2026), Some(200))
        .await
        .expect("listed");
    let list = &answer.data;
    assert_eq!((list.returned, list.total), (148, Some(148)));
    let days: Vec<&str> = list
        .issues
        .iter()
        .map(|issue| issue.issue.as_str())
        .collect();
    assert_eq!(
        (days[0], days[1], days[147]),
        ("2026-12-28", "2026-12-25", "2026-01-05")
    );
    assert!(days.is_sorted_by(|a, b| a > b), "{days:?}");
    let twice: Vec<&str> = list
        .issues
        .iter()
        .filter(|issue| !issue.also_at.is_empty())
        .map(|issue| issue.issue.as_str())
        .collect();
    assert_eq!(twice, ["2026-10-23", "2026-10-20", "2026-05-16"]);
    assert_eq!(
        *site.asked.lock().unwrap(),
        [search("2026", 1), search("2026", 2)]
    );
    let partial = |caveat: &Caveat| matches!(caveat, Caveat::PartialCoverage { .. });
    assert!(!answer.caveats.iter().any(partial), "{:?}", answer.caveats);
}

/// Without a year the list is that of the newest report's year, and says so.
#[tokio::test]
async fn without_a_year_the_newest_year_is_listed() {
    let site = site();
    let answer = listed(&site.server(), None, None).await.expect("listed");
    let list = &answer.data;
    assert_eq!((list.returned, list.next_offset), (12, Some(12)));
    assert_eq!(list.issues[0].issue, "2026-12-28");
    assert_eq!(site.asked(), 3);
    assert!(3 <= ceiling("list_publication_issues"));
    let told = answer.caveats.iter().find_map(|caveat| match caveat {
        Caveat::PartialCoverage { detail } => Some(detail.clone()),
        _ => None,
    });
    let told = told.expect("a caveat");
    assert!(told.contains("2026") && told.contains("`year`"), "{told}");
}

/// A search that finds nothing says so in a row of its own. A page without that row has changed.
#[tokio::test]
async fn a_page_that_changed_is_not_an_empty_search() {
    let page = String::from_utf8(recorded_of("onagri", "pluie-recherche-2014-06.html")).unwrap();
    for (from, to) in [("App.no_results_found", ""), ("compteur", "autre")] {
        assert!(page.contains(from), "{from}");
        let site = site();
        site.put(&search("juin+2014", 1), page.replace(from, to).into_bytes());
        let failure = read(&site.server(), Some("2014-06-15"))
            .await
            .expect_err("changed");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::UpstreamRejected,
            "{from}: {failure:?}"
        );
    }
    // The list itself is never empty.
    let site = site();
    site.put(LIST, page.into_bytes());
    let failure = read(&site.server(), None).await.expect_err("changed");
    assert_eq!(
        failure.kind(),
        ToolErrorKind::UpstreamRejected,
        "{failure:?}"
    );
}

/// A short list of the last 24 hours, whose amounts stand after their stations.
#[tokio::test]
async fn a_list_of_24_hours_is_read_as_text() {
    let answer = read(&site().server(), Some("2026-12-08"))
        .await
        .expect("read");
    let report = &answer.data;
    let page = &report.pages[0].text;
    for says in ["خلال 24 ساعة الفارطة", "بنبلة 10", "مساكن 9", "العالية 4"]
    {
        assert!(page.contains(says), "{says}: {page}");
    }
    let note = report.note.as_deref().expect("a note");
    for says in ["24 hours", "millimetres", "governorate"] {
        assert!(note.contains(says), "{says}: {note}");
    }
}

/// Most short lists have a font that does not say which letters it draws. An amount without its
/// station is no answer, so nothing is given but the file's address.
#[tokio::test]
async fn a_list_whose_stations_cannot_be_read_is_refused() {
    let site = site();
    let server = site.server();
    let failure = read(&server, Some("2026-12-28"))
        .await
        .expect_err("refused");
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    let told = said(&failure);
    for says in ["2026-12-28", "stations", DECEMBER_28] {
        assert!(told.contains(says), "{says}: {told}");
    }
    for name in [
        "pluies-24h-2026-06-25",
        "pluies-24h-2026-10-23",
        "pluies-24h-2026-11-06",
    ] {
        let site = self::site();
        site.put(DECEMBER_28, recorded_of("onagri", &format!("{name}.pdf")));
        let failure = read(&site.server(), None).await.expect_err(name);
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource, "{name}");
    }
}

#[tokio::test]
async fn a_question_in_any_of_the_three_languages_finds_the_rain() {
    let site = site();
    let server = site.server();
    for question in [
        "how much rain fell in Jendouba",
        "rainfall this season",
        "pluviométrie journalière",
        "quantité de pluie tombée hier",
        "كميات الأمطار",
        "الأمطار في جندوبة",
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: question.to_owned(),
            }))
            .await
            .map(|Json(hits)| hits.results)
            .expect("found");
        assert!(
            hits[0].id.contains("daily-rainfall"),
            "{question}: {hits:?}"
        );
    }
    let Json(list) = server.list_publications().await.expect("listed");
    let rain = list
        .data
        .publications
        .iter()
        .find(|p| p.publication == RAIN);
    let rain = rain.expect("on the list");
    assert_eq!((rain.how_often, rain.first_year), (HowOften::Daily, 2014));
    assert_eq!(site.asked(), 0);
}
