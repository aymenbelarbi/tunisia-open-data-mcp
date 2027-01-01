//! The monthly budget through the publications server, against a local copy of the finance
//! ministry's site (#565, #577).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod publication_watch;
mod publisher_sites;

use std::sync::Arc;

use publication_watch::{Signal, look_month};
use publisher_sites::{DECEMBER_2025, Site, ceiling, list, recorded, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{Caveat, FieldClass, ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{
    HowOften, LeftOutValue, ListIssuesArgs, PublicationFetchArgs, PublicationIssues,
    PublicationSearchArgs, PublicationTable, PublicationsMcpServer, Publisher, ReadTableArgs,
    Status,
};

const MONTHLY: &str = "finances/monthly-budget";

fn asking(issue: Option<&str>, table: Option<&str>) -> ReadTableArgs {
    ReadTableArgs {
        publication: MONTHLY.to_owned(),
        issue: issue.map(str::to_owned),
        table: table.map(str::to_owned),
        first_year: None,
        find: None,
        limit: None,
        offset: None,
    }
}

async fn read(
    server: &PublicationsMcpServer,
    args: ReadTableArgs,
) -> Result<ResultEnvelope<PublicationTable>, ToolFailure> {
    server
        .read_publication_table(Parameters(args))
        .await
        .map(|Json(envelope)| envelope)
}

async fn issues(
    server: &PublicationsMcpServer,
    year: Option<u16>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<PublicationIssues, ToolFailure> {
    server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: MONTHLY.to_owned(),
            year,
            limit,
            offset,
        }))
        .await
        .map(|Json(envelope)| envelope.data)
}

/// A list of `pages` pages with the ministry's titles in its order, then `Budget Citoyen` to
/// the end. Every file is one that is not there.
fn whole_list(site: &Site, pages: usize) {
    let titles = String::from_utf8(recorded("../second-reader-titles.tsv")).unwrap();
    let mut titles = titles
        .lines()
        .skip(1)
        .map(|line| line.split('\t').next().unwrap().to_owned())
        .chain(std::iter::repeat("Budget Citoyen 2015".to_owned()));
    for number in 0..pages {
        let entries: String = titles
            .by_ref()
            .take(10)
            .enumerate()
            .map(|(n, title)| {
                format!(
                    "<li><div class=\"wrpDocList\"><div class=\"ttr ttr-{n}\">{title}</div>\
                     <a href=\"/files/{number}-{n}.pdf\">T</a></div></li>"
                )
            })
            .collect();
        let html = format!(
            "<ul>{entries}</ul><ul><li class=\"pager__item\"><a href=\"?page={}\">Fin</a></li></ul>",
            pages - 1
        );
        site.put(&list(number), html.into_bytes());
    }
}

fn change(site: &Site, path: &str, from: &str, to: &str) {
    let mut files = site.files.lock().unwrap();
    let html = String::from_utf8(files[path].clone()).unwrap();
    assert!(html.contains(from), "{from}");
    files.insert(path.to_owned(), html.replace(from, to).into_bytes());
}

/// MCP-11 § 5: one question, one call.
#[tokio::test]
async fn one_call_gives_the_newest_month_beside_the_year_before() {
    let site = Site::start();
    let server = site.server();
    let answer = read(&server, asking(None, None)).await.expect("read");
    let table = &answer.data;
    assert_eq!(table.table.as_deref(), Some("balance"));
    let issue = table.issue.as_ref().unwrap();
    assert_eq!(issue.issue, "2025-12");
    assert_eq!(
        (issue.period_start.as_str(), issue.period_end.as_str()),
        ("2025-01-01", "2025-12-31")
    );
    assert_eq!(table.sheet, "page 5");
    assert_eq!(table.columns.last().unwrap().status, Status::Provisional);
    let revenue = serde_json::to_value(&table.rows[0]).unwrap();
    assert_eq!(revenue["label"], "Ressources budgétaires / Budget revenue");
    assert_eq!(
        revenue["values"]["January-December 2025 provisional"],
        49_699.2
    );
    assert_eq!(
        revenue["values"]["January-December 2024 provisional"],
        47_011.0
    );
    assert_eq!(revenue["values"]["2025 budget_law"], 50_028.0);
    assert!(revenue["printed"].as_str().unwrap().starts_with("49 699,2"));
    // The address opens the PDF on the page of the table.
    let url = answer.source.url.as_deref().unwrap();
    assert!(url.ends_with("cembre%202025.pdf#page=5"), "{url}");
    let classes = serde_json::to_value(&answer).unwrap()["field_classes"].to_string();
    assert!(classes.contains("rows[].label"), "{classes}");

    assert_eq!(site.asked(), 2, "the list and the file");
    for table in ["tax-revenue", "public-debt"] {
        read(&server, asking(Some("2025-12"), Some(table)))
            .await
            .expect(table);
    }
    assert_eq!(
        site.asked(),
        2,
        "the other tables of a bulletin ask nothing"
    );
}

#[tokio::test]
async fn every_table_fits_in_an_answer() {
    let site = Site::start();
    let server = site.server();
    let list = server.list_publications().await.unwrap().0.data;
    let monthly = list
        .publications
        .iter()
        .find(|p| p.publication == MONTHLY)
        .unwrap();
    assert_eq!(monthly.how_often, HowOften::Monthly);
    assert_eq!((monthly.first_year, monthly.tables.len()), (2018, 7));
    for named in &monthly.tables {
        let answer = read(&server, asking(None, Some(&named.table)))
            .await
            .expect(&named.table);
        assert_eq!(answer.data.title, named.title);
        assert_eq!(answer.data.table.as_ref(), Some(&named.table));
        assert_eq!(answer.data.returned, answer.data.total_rows);
        let size = serde_json::to_string(&answer).unwrap().chars().count();
        println!("{}: {size}", named.table);
        assert!(size < 20_000, "{}: {size}", named.table);
    }
}

/// A month is written in several ways, and names the bulletin that runs to it.
#[tokio::test]
async fn a_month_finds_its_bulletin() {
    let site = Site::start();
    let server = site.server();
    for issue in ["2025-12", "2025-12-31", "2025"] {
        let answer = read(&server, asking(Some(issue), None)).await.expect(issue);
        assert_eq!(answer.data.issue.unwrap().issue, "2025-12", "{issue}");
    }
    // On the second page of the list. Its file is not in the local copy.
    let failure = read(&server, asking(Some("2025-01"), None))
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
    let asked = site.asked.lock().unwrap().clone();
    assert_eq!(asked[2], list(1));
    assert!(asked[3].contains("Janvier"), "{}", asked[3]);
    assert_eq!(asked.len(), 4);
}

#[tokio::test]
async fn a_month_that_is_not_there_is_refused_with_those_that_are() {
    let site = Site::start();
    let server = site.server();
    // Later than the newest: the first page is enough to know.
    let later = read(&server, asking(Some("2026-11"), None))
        .await
        .unwrap_err();
    assert_eq!(later.kind(), ToolErrorKind::NotFound);
    assert!(said(&later).contains("2026-11") && said(&later).contains("2025-12"));
    assert_eq!(site.asked(), 1);

    // Before the layouts that were checked: nothing is asked.
    let site = Site::start();
    let early = read(&site.server(), asking(Some("2015-06"), None))
        .await
        .unwrap_err();
    assert_eq!(early.kind(), ToolErrorKind::UnsupportedResource);
    assert!(said(&early).contains("read_publication_text"));
    assert_eq!(site.asked(), 0);

    // The ministry never listed April 2018 alone, only a bulletin that runs to May.
    whole_list(&site, 19);
    let missing = read(&site.server(), asking(Some("2018-04"), None))
        .await
        .unwrap_err();
    assert_eq!(missing.kind(), ToolErrorKind::NotFound);
    let told = said(&missing);
    assert!(told.contains("no monthly bulletin for 2018-04"), "{told}");
    assert!(
        told.contains("2018-05") && told.contains("2018-12"),
        "{told}"
    );
    assert!(!told.contains("2017"), "{told}");
}

#[tokio::test]
async fn arguments_of_the_other_kind_are_refused() {
    let site = Site::start();
    let server = site.server();
    let yearly = |issue: Option<&str>, table: Option<&str>| ReadTableArgs {
        publication: "finances/tax-revenue".to_owned(),
        ..asking(issue, table)
    };
    for (args, says) in [
        (yearly(Some("2025-11"), None), "first_year"),
        (yearly(None, Some("balance")), "first_year"),
        (
            ReadTableArgs {
                first_year: Some(2024),
                find: None,
                ..asking(None, None)
            },
            "issue",
        ),
        (asking(None, Some("wages")), "tax-revenue"),
        (asking(Some("last month"), None), "2025-11"),
    ] {
        let failure = read(&server, args).await.unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
        assert!(said(&failure).contains(says), "{failure:?}");
    }
    let failure = server
        .list_publication_issues(Parameters(ListIssuesArgs {
            publication: "finances/tax-revenue".to_owned(),
            year: None,
            limit: None,
            offset: None,
        }))
        .await
        .map(|_| ())
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&failure).contains("read_publication_table"));
    assert_eq!(site.asked(), 0);
}

#[tokio::test]
async fn the_issues_of_a_year_or_the_newest_are_listed() {
    let site = Site::start();
    let server = site.server();
    let newest = issues(&server, None, None, None).await.expect("listed");
    assert_eq!((newest.returned, newest.next_offset), (12, Some(12)));
    assert_eq!(newest.total, None, "the list was not read to its end");
    assert_eq!(newest.issues[0].issue, "2025-12");
    assert!(newest.issues[0].file.ends_with("cembre%202025.pdf"));
    assert!(newest.issues.iter().all(|issue| issue.read_as_tables));
    assert_eq!(site.asked(), 2);
    // The window after it is on the third page.
    let next = issues(&server, None, None, Some(12)).await.expect("listed");
    assert_eq!(next.issues[0].issue, "2024-12");
    assert_eq!(site.asked(), 3);

    let site = Site::start();
    whole_list(&site, 19);
    let server = site.server();
    let year = issues(&server, Some(2017), None, None)
        .await
        .expect("listed");
    let mut months: Vec<&str> = year.issues.iter().map(|i| i.issue.as_str()).collect();
    months.sort_unstable();
    assert_eq!(year.total, Some(months.len()));
    assert_eq!(
        (months[0], months[months.len() - 1]),
        ("2017-01", "2017-12")
    );
    assert!(year.issues.iter().all(|issue| !issue.read_as_tables));
    assert_eq!(site.asked(), 19);
    let none = issues(&server, Some(1999), None, None)
        .await
        .expect("listed");
    assert_eq!((none.returned, none.total), (0, Some(0)));
    assert_eq!(site.asked(), 19);
}

/// When a document is added, the ones below move down a page. A copy of the old second page
/// would miss the one that moved onto it.
#[tokio::test]
async fn a_new_upload_makes_the_later_pages_new_too() {
    let site = Site::start();
    let clock = Arc::new(tn_cache::ManualClock::new(1_798_000_000));
    let server =
        PublicationsMcpServer::over_with_clock([site.client(Publisher::Finances)], clock.clone());
    issues(&server, None, Some(1), None).await.expect("listed");
    assert_eq!(site.asked(), 1);
    // The second page is read ten hours after the first, so its copy outlives the first one's.
    clock.advance_secs(10 * 3600);
    issues(&server, None, None, None).await.expect("listed");
    assert_eq!(site.asked(), 2);
    change(
        &site,
        &list(0),
        "Budget%20%C3%A0%20fin%20D%C3%A9cembre%202025.pdf",
        "new.pdf",
    );
    clock.advance_secs(3 * 3600);
    // The old first page is served once while it is read again.
    issues(&server, None, Some(1), None).await.expect("listed");
    for _ in 0..100 {
        if site.asked() > 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let changed = issues(&server, None, None, None).await.expect("listed");
    assert!(
        changed.issues[0].file.ends_with("new.pdf"),
        "{}",
        changed.issues[0].file
    );
    let asked = site.asked.lock().unwrap().clone();
    assert_eq!(asked.last(), Some(&list(1)), "{asked:?}");
}

/// A bulletin whose title names no month is not guessed from its file's name, and not passed
/// over in silence: it may be the newest.
#[tokio::test]
async fn a_bulletin_without_a_month_is_reported() {
    let site = Site::start();
    change(&site, &list(0), "Etat à fin Décembre 2025 ", "Etat ");
    // The local copy holds one bulletin; the next month's address gives it too.
    let november = {
        let page = String::from_utf8(site.files.lock().unwrap()[&list(0)].clone()).unwrap();
        let links = page.split("href=\"").skip(1);
        let mut links = links.filter_map(|rest| rest.split('"').next());
        links.nth(1).expect("a second document").to_owned()
    };
    let says = |caveats: &[Caveat]| {
        caveats.iter().any(|caveat| {
            let said = caveat.describe();
            said.contains("names no month") && said.contains("cembre%202025.pdf")
        })
    };
    let server = site.server();
    let args = ListIssuesArgs {
        publication: MONTHLY.to_owned(),
        year: None,
        limit: Some(1),
        offset: None,
    };
    let Json(listed) = server
        .list_publication_issues(Parameters(args))
        .await
        .expect("listed");
    assert_eq!(listed.data.issues[0].issue, "2025-11");
    assert!(says(&listed.caveats), "{:?}", listed.caveats);
    // The newest month is asked for: the answer says that there may be a newer one.
    site.put(&november, recorded("bulletin-2025-12.pdf"));
    let newest = read(&server, asking(None, None)).await;
    let envelope = newest.as_ref().expect("the file has a column to November");
    assert_eq!(envelope.data.issue.as_ref().unwrap().issue, "2025-11");
    assert!(says(&envelope.caveats), "{:?}", envelope.caveats);
    let found = look_month(&newest);
    assert!(
        matches!(&found[..], [Signal::ChangedPage(what)] if what.contains("names no month")),
        "{found:?}"
    );
    // So does the refusal of a month that is not there, and not the answer for one that is.
    let failure = read(&server, asking(Some("2025-12"), None)).await;
    let failure = failure.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::NotFound);
    assert!(said(&failure).contains("names no month"), "{failure:?}");
    let named = read(&server, asking(Some("2025-11"), None)).await;
    let named = named.expect("read").caveats;
    assert!(!says(&named), "{named:?}");
}

/// The program never contacts a host outside its list, so it does not offer such a file either.
#[tokio::test]
async fn a_bulletin_on_another_host_is_not_listed() {
    let site = Site::start();
    change(
        &site,
        &list(0),
        DECEMBER_2025,
        "https://example.org/december.pdf",
    );
    let listed = issues(&site.server(), None, None, None)
        .await
        .expect("listed");
    assert_eq!(listed.issues[0].issue, "2025-11");
    assert!(
        listed
            .issues
            .iter()
            .all(|i| !i.file.contains("example.org")),
        "{:?}",
        listed.issues
    );
}

/// The local pages have a layout nobody pinned, or are not a bulletin at all.
#[tokio::test]
async fn a_bulletin_that_cannot_be_read_gives_no_figure() {
    let site = Site::start();
    // The recorded bulletin of March 2019 under the name of December 2025.
    site.put(DECEMBER_2025, recorded("bulletin-2019-03.pdf"));
    let server = site.server();
    for table in ["balance", "public-debt"] {
        let failure = read(&server, asking(None, Some(table))).await.unwrap_err();
        assert_eq!(
            failure.kind(),
            ToolErrorKind::UnsupportedResource,
            "{table}"
        );
        let told = said(&failure);
        assert!(told.contains("cembre%202025.pdf#page="), "{told}");
        assert!(told.contains("No figure is returned"), "{told}");
    }
    assert_eq!(site.asked(), 2);

    let site = Site::start();
    site.put(DECEMBER_2025, b"%PDF-1.7 broken".to_vec());
    let failure = read(&site.server(), asking(None, None)).await.unwrap_err();
    assert!(said(&failure).contains("cembre%202025.pdf"), "{failure:?}");
}

#[tokio::test]
async fn a_list_of_another_shape_is_an_error_that_names_the_page() {
    let site = Site::start();
    change(&site, &list(0), "wrpDocList", "documents");
    let failure = read(&site.server(), asking(None, None)).await.unwrap_err();
    let told = said(&failure);
    assert!(told.contains("/fr/telechargement?"), "{told}");

    // A list without a bulletin.
    let site = Site::start();
    let html = "<div class=\"wrpDocList\"><div class=\"ttr\">Budget Citoyen 2025</div>\
                <a href=\"/a.pdf\">T</a></div>";
    site.put(&list(0), html.as_bytes().to_vec());
    let failure = read(&site.server(), asking(None, None)).await.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::NotFound);
    assert!(
        said(&failure).contains("no monthly bulletin"),
        "{failure:?}"
    );
    assert_eq!(site.asked(), 1);
}

/// On an empty cache no tool causes more requests than its line in the table (CODE-11).
#[tokio::test]
async fn the_longest_list_stays_under_the_ceilings() {
    let site = Site::start();
    whole_list(&site, 60);
    issues(&site.server(), Some(1999), None, None)
        .await
        .expect("listed");
    assert_eq!(site.asked(), ceiling("list_publication_issues"));

    // A month on the last page that is read.
    let site = Site::start();
    let pages = ceiling("list_publication_issues");
    whole_list(&site, pages);
    let title = "Résultats Provisoires de l'Exécution du Budget de l'Etat à fin Avril 2018";
    change(&site, &list(pages - 1), "Budget Citoyen 2015", title);
    let failure = read(&site.server(), asking(Some("2018-04"), None))
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
    assert_eq!(site.asked(), ceiling("read_publication_table"));
}

#[tokio::test]
async fn search_finds_a_table_of_the_month_and_fetch_reads_it() {
    let site = Site::start();
    let server = site.server();
    for (query, table) in [
        ("monthly tax revenue", "tax-revenue"),
        ("recettes fiscales du mois", "tax-revenue"),
        ("المداخيل الجبائية الشهرية", "tax-revenue"),
        ("budget execution this month", "balance"),
        ("exécution du budget par mois", "balance"),
        ("monthly public debt", "public-debt"),
        ("encours mensuel de la dette", "public-debt"),
        ("fuel subsidies", "expenditure"),
        ("compensation carburants", "expenditure"),
        ("دعم المحروقات", "expenditure"),
        ("treasury bills month by month", "borrowing"),
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .unwrap()
            .0;
        let ids: Vec<&str> = hits.results.iter().map(|hit| hit.id.as_str()).collect();
        assert_eq!(
            ids.first(),
            Some(&format!("finances:sheet:monthly-budget_{table}").as_str()),
            "{query}: {ids:?}"
        );
    }
    assert_eq!(site.asked(), 0);
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: "finances:sheet:monthly-budget_tax-revenue".to_owned(),
        }))
        .await
        .expect("fetched")
        .0;
    assert!(
        document.text.contains("2025-01-01 to 2025-12-31"),
        "{}",
        document.text
    );
    assert!(document.text.contains("19424.3") || document.text.contains("19 424,3"));
}

/// The last copy is served with its age, for the list as for the file.
#[tokio::test]
async fn with_the_site_down_the_last_bulletin_is_served_with_its_age() {
    let site = Site::start();
    let clock = Arc::new(tn_cache::ManualClock::new(1_798_000_000));
    let server =
        PublicationsMcpServer::over_with_clock([site.client(Publisher::Finances)], clock.clone());
    read(&server, asking(None, None)).await.expect("fresh");
    site.go_dark();
    clock.advance_secs(20 * 3600);
    let stale = read(&server, asking(None, None)).await.expect("kept");
    assert!(
        stale
            .caveats
            .iter()
            .any(|c| matches!(c, Caveat::Stale { age_seconds } if *age_seconds >= 20 * 3600)),
        "{:?}",
        stale.caveats
    );
}

#[tokio::test]
async fn a_withheld_publication_is_not_read_or_listed() {
    let site = Site::start();
    let server = site
        .server()
        .withholding(MONTHLY, "page 8 was read one line too low");
    let table = read(&server, asking(None, None)).await.unwrap_err();
    let listed = issues(&server, None, None, None).await.unwrap_err();
    for failure in [table, listed] {
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        assert!(said(&failure).contains("page 8 was read"), "{failure:?}");
    }
    assert_eq!(site.asked(), 0);
}

/// What the weekly look at the live site reports, each once with a prepared bulletin.
#[tokio::test]
async fn the_weekly_look_is_quiet_or_names_the_change() {
    let site = Site::start();
    let quiet = read(&site.server(), asking(None, None)).await;
    assert_eq!(look_month(&quiet), []);

    let site = Site::start();
    site.put(DECEMBER_2025, recorded("bulletin-2019-03.pdf"));
    let layout = read(&site.server(), asking(None, None)).await;
    assert!(matches!(&look_month(&layout)[..], [Signal::NewLayout(_)]));

    let site = Site::start();
    change(&site, &list(0), "wrpDocList", "documents");
    let page = read(&site.server(), asking(None, None)).await;
    assert!(matches!(&look_month(&page)[..], [Signal::ChangedPage(_)]));

    let mut off = quiet.unwrap();
    off.data.left_out.values.push(LeftOutValue {
        label: "Total".to_owned(),
        column: "2025 budget_law".to_owned(),
        printed: "1,0".to_owned(),
        why: "it is not the sum of its parts".to_owned(),
    });
    assert!(
        matches!(&look_month(&Ok(off))[..], [Signal::TotalOff(what)] if what.contains("Total"))
    );
}

/// Labels are ours: spelled out and translated, where the page repeats and abbreviates.
#[test]
fn the_labels_of_a_bulletin_are_declared_as_ours() {
    let inventory = tn_publications::derived_field_inventory();
    assert!(inventory.contains(&(
        "read_publication_table",
        "rows[].label",
        FieldClass::Transformed
    )));
}

/// The figures that `tests/assistant-questions/questions.json` expects of a month are those of the
/// recorded bulletin (#579).
#[tokio::test]
async fn the_questions_about_a_month_expect_the_bulletins_figures() {
    let server = Site::start().server();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/assistant-questions/questions.json");
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut checked = 0;
    for question in file["questions"].as_array().unwrap() {
        if question["group"] != "month" {
            continue;
        }
        assert_eq!(question["publication"], MONTHLY, "{}", question["id"]);
        let table = read(&server, asking(None, question["table"].as_str()))
            .await
            .unwrap()
            .data;
        let row = table
            .rows
            .iter()
            .find(|row| row.label == question["row"].as_str().unwrap())
            .unwrap_or_else(|| panic!("{}: no such row", question["id"]));
        let columns = question["columns"].as_array().unwrap();
        let figures = question["figures"].as_array().unwrap();
        assert_eq!(columns.len(), figures.len(), "{}", question["id"]);
        for (column, figure) in columns.iter().zip(figures) {
            let value = row.values[column.as_str().unwrap()].expect("a value");
            assert_eq!(value.abs(), figure.as_f64().unwrap(), "{}", question["id"]);
            checked += 1;
        }
    }
    assert_eq!(checked, 16);
}
