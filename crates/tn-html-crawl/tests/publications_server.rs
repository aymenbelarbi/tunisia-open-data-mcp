//! The publications server, against a local copy of the finance ministry's site (#566, #571).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod publication_watch;

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use publication_watch::{Signal, look, totals_off};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_html_crawl::publications::{
    FinancesClient, PublicationFetchArgs, PublicationSearchArgs, PublicationTable,
    PublicationsMcpServer, ReadTableArgs, Status,
};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure};

const SYNTHESE: &str =
    "/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat";
const RESSOURCES: &str = "/fr/les-indicateurs/ressources";
const DEPENSES: &str = "/fr/les-indicateurs/depenses";
const USER: &str = "/sites/default/files/users/user93/";

const PUBLICATIONS: [&str; 6] = [
    "finances/public-finance-indicators",
    "finances/tax-revenue",
    "finances/non-tax-revenue",
    "finances/borrowing",
    "finances/expenditure",
    "finances/debt-service",
];

fn recorded(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/publications/finances")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The ministry's pages and files, and every path that was asked for.
#[derive(Clone)]
struct Site {
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    asked: Arc<Mutex<Vec<String>>>,
    addr: std::net::SocketAddr,
}

impl Site {
    fn start() -> Self {
        let mut files = HashMap::new();
        for (path, name) in [
            (SYNTHESE.to_owned(), "page-synthese-2026-12-28.html"),
            (RESSOURCES.to_owned(), "page-ressources-2026-12-28.html"),
            (DEPENSES.to_owned(), "page-depenses-2026-12-28.html"),
            (
                format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls"),
                "indicateurs-2026-09-01.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20Recettes_fiscales_fr.xls"),
                "recettes-fiscales-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20Recettes_non_fiscales.xls"),
                "recettes-non-fiscales-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20ressources_emprunts_fr.xls"),
                "emprunts-2026-07-31.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20repartition_economique_des_depenses_fr_LF2026.xls"),
                "depenses-2026-08-04.xls",
            ),
            (
                format!("{USER}S%C3%A9rie%20service%20de%20la%20dette%20publique.xls"),
                "service-dette-2026-07-31.xls",
            ),
        ] {
            files.insert(path, recorded(name));
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let site = Self {
            files: Arc::new(Mutex::new(files)),
            asked: Arc::default(),
            addr: listener.local_addr().expect("addr"),
        };
        let serving = site.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut buf = [0_u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                serving.asked.lock().unwrap().push(path.clone());
                let body = serving.files.lock().unwrap().get(&path).cloned();
                let (line, kind, body) = match body {
                    Some(b) if path.contains(".xls") => ("200 OK", "application/vnd.ms-excel", b),
                    Some(b) => ("200 OK", "text/html; charset=utf-8", b),
                    None => ("503 Service Unavailable", "text/plain", b"down".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {line}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        site
    }

    fn client(&self) -> FinancesClient {
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            tn_http::HostAllowlist::from_hosts([self.addr.to_string()]),
            tn_http::PortalClientConfig {
                retry: tn_http::RetryPolicy::none(),
                refuse_plaintext: false,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client");
        let base = url::Url::parse(&format!("http://{}/", self.addr)).expect("url");
        FinancesClient::over(http, base)
    }

    fn server(&self) -> PublicationsMcpServer {
        PublicationsMcpServer::over(self.client())
    }

    fn asked(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    fn put(&self, path: &str, body: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_owned(), body);
    }

    fn go_dark(&self) {
        self.files.lock().unwrap().clear();
    }
}

/// The most requests `tool` may cause, from the table every server is held to.
fn ceiling(tool: &str) -> usize {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    let line = format!("tn-publications-mcp {tool} single-entity ");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .find_map(|l| l.strip_prefix(&line)?.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("no ceiling for {tool}"))
}

/// Everything a failure tells the model, as one text.
fn said(failure: &ToolFailure) -> String {
    format!(
        "{} {}",
        failure.message(),
        failure.suggestion().unwrap_or_default()
    )
}

fn args(publication: &str, first_year: Option<u16>) -> Parameters<ReadTableArgs> {
    Parameters(ReadTableArgs {
        publication: publication.to_owned(),
        first_year,
        limit: None,
        offset: None,
    })
}

async fn read(
    server: &PublicationsMcpServer,
    publication: &str,
    first_year: Option<u16>,
) -> Result<ResultEnvelope<PublicationTable>, ToolFailure> {
    server
        .read_publication_table(args(publication, first_year))
        .await
        .map(|Json(envelope)| envelope)
}

/// MCP-11 § 5: one question, one call, two requests, and none for the next question.
#[tokio::test]
async fn one_call_gives_the_plan_and_the_result_of_2025_and_the_plan_of_2026() {
    let site = Site::start();
    let server = site.server();
    let answer = read(&server, "finances/public-finance-indicators", Some(2025))
        .await
        .expect("read");
    let table = &answer.data;
    let columns: Vec<(u16, Status, &str)> = table
        .columns
        .iter()
        .map(|c| (c.year, c.status, c.at.as_str()))
        .collect();
    assert_eq!(
        columns,
        [
            (2025, Status::BudgetLaw, "BK"),
            (2025, Status::Result, "BL"),
            (2026, Status::BudgetLaw, "BM"),
        ]
    );
    let deficit = &table.rows[0];
    assert_eq!(
        (deficit.at, deficit.label.as_str()),
        (8, "Déficit Budgétaire (*)")
    );
    // Each value names its year and its status. In a bare list, an assistant that counts along it
    // took a neighbouring year in 8 of 3,580 cells (docs/07-reference/ASSISTANT-QUESTIONS.md).
    assert_eq!(
        serde_json::to_value(deficit).unwrap()["values"],
        serde_json::json!({
            "2025 budget_law": -10_150.0,
            "2025 result": -9_249.059_999_999_99,
            "2026 budget_law": -11_365.0,
        })
    );
    assert_eq!(deficit.unit.as_deref(), Some("million TND"));
    assert_eq!(table.file_name, "indicateurs des fin pub LF2026.xls");
    let source = answer.source.url.as_deref().unwrap();
    assert!(
        source.ends_with("/indicateurs%20des%20fin%20pub%20LF2026.xls"),
        "{source}"
    );
    assert_eq!(answer.source.portal, "finances");
    assert!(table.page.ends_with(SYNTHESE), "{}", table.page);

    assert_eq!(site.asked(), 2, "the page and the file");
    read(&server, "finances/public-finance-indicators", None)
        .await
        .expect("again");
    assert_eq!(
        site.asked(),
        2,
        "a second question about a file asks nothing"
    );
}

/// On an empty cache no tool causes more requests than its line in the table (CODE-11).
#[tokio::test]
async fn no_tool_causes_more_requests_than_its_ceiling() {
    let query = || {
        Parameters(PublicationSearchArgs {
            query: "dette".to_owned(),
        })
    };
    let site = Site::start();
    site.server().list_publications().await.expect("list");
    assert_eq!(site.asked(), ceiling("list_publications"));
    site.server().search(query()).await.expect("search");
    assert_eq!(site.asked(), ceiling("search"));
    read(&site.server(), "finances/debt-service", None)
        .await
        .expect("read");
    assert_eq!(site.asked(), ceiling("read_publication_table"));
    let site = Site::start();
    let id = "finances:sheet:debt-service".to_owned();
    site.server()
        .fetch(Parameters(PublicationFetchArgs { id }))
        .await
        .expect("fetch");
    assert_eq!(site.asked(), ceiling("fetch"));
}

/// Two calls at once share the page and the download.
#[tokio::test(flavor = "multi_thread")]
async fn two_calls_at_once_cause_one_download() {
    let site = Site::start();
    let server = site.server();
    let (one, two) = tokio::join!(
        read(&server, "finances/tax-revenue", None),
        read(&server, "finances/tax-revenue", None)
    );
    assert_eq!(one.unwrap().data.rows, two.unwrap().data.rows);
    assert_eq!(site.asked(), 2);
}

#[tokio::test]
async fn five_years_are_the_default_and_the_rest_is_announced() {
    let site = Site::start();
    let server = site.server();
    for publication in PUBLICATIONS {
        let short = read(&server, publication, None).await.expect(publication);
        assert_eq!(
            short.data.columns.first().unwrap().year,
            2022,
            "{publication}"
        );
        assert_eq!(
            short.data.columns.last().unwrap().year,
            2026,
            "{publication}"
        );
        let left_out = short.data.columns_left_out.as_ref().expect("announced");
        assert_eq!(left_out.count + short.data.columns.len(), 63);
        assert_eq!(left_out.first_year, 1986);
        assert_eq!(short.data.returned, short.data.total_rows, "{publication}");

        let all = read(&server, publication, Some(1986))
            .await
            .expect(publication);
        assert_eq!(all.data.columns.len(), 63);
        assert!(all.data.columns_left_out.is_none());
        for row in all.data.rows.iter().filter(|row| !row.values.is_empty()) {
            assert_eq!(row.values.len(), 63, "{publication} row {}", row.at);
        }

        // #567 allows 60,000 and 150,000 characters, what a client accepts. These are the
        // bounds that docs/05-architecture/publications-program.md states.
        let size = |answer: &ResultEnvelope<PublicationTable>| {
            serde_json::to_string(answer).unwrap().chars().count()
        };
        println!(
            "{publication}: {} by default, {} for all years",
            size(&short),
            size(&all)
        );
        assert!(size(&short) < 9_000, "{publication}: {}", size(&short));
        assert!(size(&all) < 36_000, "{publication}: {}", size(&all));
    }
}

#[tokio::test]
async fn rows_are_paged() {
    let site = Site::start();
    let server = site.server();
    let page = server
        .read_publication_table(Parameters(ReadTableArgs {
            publication: "finances/expenditure".to_owned(),
            first_year: Some(2026),
            limit: Some(3),
            offset: Some(2),
        }))
        .await
        .unwrap()
        .0
        .data;
    assert_eq!(page.returned, 3);
    assert_eq!(page.next_offset, Some(5));
    assert!(page.total_rows > 5);
    assert_eq!(page.rows[0].label, "Moyens des Services");
}

#[tokio::test]
async fn bad_arguments_are_refused_with_the_valid_ones() {
    let site = Site::start();
    let server = site.server();
    let unknown = read(&server, "finances/budget", None).await.unwrap_err();
    assert_eq!(unknown.kind(), ToolErrorKind::InvalidArguments);
    let told = said(&unknown);
    for publication in PUBLICATIONS {
        assert!(told.contains(publication), "{told}");
    }
    let future = read(&server, "finances/expenditure", Some(2040))
        .await
        .unwrap_err();
    assert_eq!(future.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&future).contains("2026"), "{future:?}");
}

/// The list answers with the site down, because it is the program's own.
#[tokio::test]
async fn the_list_asks_the_site_nothing() {
    let site = Site::start();
    site.go_dark();
    let list = site.server().list_publications().await.unwrap().0.data;
    let ids: Vec<&str> = list
        .publications
        .iter()
        .map(|p| p.publication.as_str())
        .collect();
    assert_eq!(ids, PUBLICATIONS);
    assert_eq!(site.asked(), 0);
    for publication in &list.publications {
        assert_eq!(publication.first_year, 1986);
        assert!(
            publication
                .page
                .starts_with("https://www.finances.gov.tn/fr/")
        );
    }
}

/// The registry's description of a file is a claim. It is checked against the file.
#[tokio::test]
async fn the_list_describes_what_the_files_hold() {
    let site = Site::start();
    let server = site.server();
    let list = server.list_publications().await.unwrap().0.data;
    for publication in &list.publications {
        let table = read(&server, &publication.publication, Some(1986))
            .await
            .unwrap()
            .data;
        assert_eq!(table.columns[0].year, publication.first_year);
        assert_eq!(table.title, publication.title);
        match &table.unit {
            Some(unit) => assert_eq!(unit, &publication.unit),
            None => assert!(publication.unit.contains("GDP"), "{}", publication.unit),
        }
    }
}

#[tokio::test]
async fn search_understands_the_three_languages() {
    let server = Site::start().server();
    for (query, publication) in [
        ("budget deficit", "public-finance-indicators"),
        ("déficit budgétaire", "public-finance-indicators"),
        ("عجز الميزانية", "public-finance-indicators"),
        ("tax revenue", "tax-revenue"),
        ("recettes fiscales", "tax-revenue"),
        ("TVA", "tax-revenue"),
        ("الأداء على القيمة المضافة", "tax-revenue"),
        ("gas pipeline", "non-tax-revenue"),
        ("redevance gazoduc", "non-tax-revenue"),
        ("emprunts extérieurs", "borrowing"),
        ("القروض الخارجية", "borrowing"),
        ("public sector wages", "expenditure"),
        ("rémunérations publiques", "expenditure"),
        ("نفقات الأجور", "expenditure"),
        ("debt repayment", "debt-service"),
        ("service de la dette", "debt-service"),
        ("خدمة الدين", "debt-service"),
    ] {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .unwrap()
            .0;
        let first = hits
            .results
            .first()
            .unwrap_or_else(|| panic!("nothing for {query}"));
        assert_eq!(first.id, format!("finances:sheet:{publication}"), "{query}");
    }
    let nothing = server
        .search(Parameters(PublicationSearchArgs {
            query: "rainfall in Bizerte".to_owned(),
        }))
        .await
        .unwrap()
        .0;
    assert!(nothing.results.is_empty());
    assert_eq!(nothing.caveats[0].reason, "no_match");
}

#[tokio::test]
async fn fetch_reads_what_search_found() {
    let site = Site::start();
    let server = site.server();
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: "finances:sheet:debt-service".to_owned(),
        }))
        .await
        .unwrap()
        .0;
    assert_eq!(document.id, "finances:sheet:debt-service");
    for expected in [
        "million TND",
        "Service de la Dette Publique",
        "2025 result: 24441.5",
        "2026 budget_law: 23057",
        "Dette Intérieure: En % (fraction)",
    ] {
        assert!(
            document.text.contains(expected),
            "no `{expected}` in\n{}",
            document.text
        );
    }
    for id in [
        "finances:sheet:budget",
        "environnement:sheet:ANGED",
        "debt-service",
    ] {
        let refused = server
            .fetch(Parameters(PublicationFetchArgs { id: id.to_owned() }))
            .await
            .map(|_| ())
            .unwrap_err();
        assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments, "{id}");
    }
}

/// A page without its file is a changed page, never an empty answer, and is not kept.
#[tokio::test]
async fn a_page_without_its_file_is_an_error_that_names_the_page() {
    let site = Site::start();
    let page = String::from_utf8(recorded("page-depenses-2026-12-28.html")).unwrap();
    site.put(DEPENSES, page.replace("_des_depenses_", "_x_").into_bytes());
    let server = site.server();
    let failure = read(&server, "finances/expenditure", None)
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
    let told = said(&failure);
    assert!(
        told.contains("depenses") && told.contains(DEPENSES),
        "{told}"
    );
    assert!(!failure.is_retryable());
    // The page's other file is still there, and is read.
    read(&server, "finances/debt-service", None)
        .await
        .expect("the other file");

    site.put(DEPENSES, page.into_bytes());
    read(&server, "finances/expenditure", None)
        .await
        .expect("read as soon as it is back");
}

/// Two files that fit are not chosen between.
#[tokio::test]
async fn two_files_for_one_publication_are_refused() {
    let site = Site::start();
    let page = String::from_utf8(recorded("page-synthese-2026-12-28.html")).unwrap();
    let extra = format!("<a href=\"{USER}indicateurs%20LF2027.xls\">Télécharger</a></body>");
    site.put(SYNTHESE, page.replace("</body>", &extra).into_bytes());
    let failure = read(&site.server(), "finances/public-finance-indicators", None)
        .await
        .unwrap_err();
    let told = said(&failure);
    assert!(
        told.contains("indicateurs LF2027.xls") && told.contains("LF2026"),
        "{told}"
    );
}

/// A file on another host is not a file of the ministry's.
#[tokio::test]
async fn a_link_to_another_host_is_not_followed() {
    let site = Site::start();
    let page = String::from_utf8(recorded("page-synthese-2026-12-28.html")).unwrap();
    let elsewhere = page.replace(
        &format!("{USER}indicateurs"),
        "https://files.example.com/indicateurs",
    );
    site.put(SYNTHESE, elsewhere.into_bytes());
    let failure = read(&site.server(), "finances/public-finance-indicators", None)
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
    assert!(!said(&failure).contains("example.com"), "{failure:?}");
}

/// A sheet that does not fit the rules gives no figure, the cell and the file's address.
#[tokio::test]
async fn an_unknown_layout_gives_no_figure() {
    let site = Site::start();
    let file = format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls");
    let workbook = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/inventaire-legacy.xls"),
    )
    .unwrap();
    site.put(&file, workbook);
    let failure = read(&site.server(), "finances/public-finance-indicators", None)
        .await
        .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    let told = said(&failure);
    assert!(told.contains("no header with the years"), "{told}");
    assert!(told.contains(&file), "{told}");
}

/// A sheet whose cells lie too far apart to be read is refused, and none of it is served (#572).
#[tokio::test]
async fn a_sheet_too_large_to_read_gives_no_figure() {
    let site = Site::start();
    let far = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tn-tabular/fixtures/far-cell.xls"
    );
    site.put(
        &format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls"),
        std::fs::read(far).unwrap(),
    );
    let failure = read(&site.server(), "finances/public-finance-indicators", None)
        .await
        .unwrap_err();
    let text = said(&failure);
    assert!(
        text.contains("larger grid than this server expands"),
        "{text}"
    );
}

/// A cell with an error of the workbook is `null`, and the answer says why when it shows the cell
/// (#572). The deficit of 2025, BL8, is turned into `#DIV/0!`.
#[tokio::test]
async fn an_error_in_a_cell_is_named_when_the_cell_is_shown() {
    let site = Site::start();
    let mut workbook = recorded("indicateurs-2026-09-01.xls");
    // A NUMBER record: type 0x0203, 14 bytes, row 7, column 63. A BOOLERR record is type 0x0205,
    // and holds the error's code and a one where the number began.
    let record = workbook
        .windows(8)
        .position(|bytes| bytes == [0x03, 0x02, 14, 0, 7, 0, 63, 0])
        .unwrap();
    workbook[record] = 0x05;
    workbook[record + 10..record + 12].copy_from_slice(&[0x07, 1]);
    site.put(
        &format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls"),
        workbook,
    );
    let server = site.server();
    let table = read(&server, "finances/public-finance-indicators", None)
        .await
        .unwrap()
        .data;
    assert_eq!(table.rows[0].values["2025 result"], None);
    assert_eq!(table.rows[0].values["2025 budget_law"], Some(-10_150.0));
    assert_eq!(
        serde_json::to_value(&table.gaps).unwrap(),
        serde_json::json!([{"at": "BL8", "reason": "source_error"}])
    );
    let later = read(&server, "finances/public-finance-indicators", Some(2026))
        .await
        .unwrap()
        .data;
    assert!(later.gaps.is_empty(), "{:?}", later.gaps);
}

/// One publication can be withheld alone.
#[tokio::test]
async fn a_withheld_publication_says_why_and_the_others_go_on() {
    let site = Site::start();
    let server = site.server().withholding(
        "finances/borrowing",
        "row 32 was read one column to the right",
    );
    let failure = read(&server, "finances/borrowing", None).await.unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    let told = said(&failure);
    assert!(
        told.contains("row 32 was read") && told.contains(RESSOURCES),
        "{told}"
    );
    assert_eq!(site.asked(), 0);
    let list = server.list_publications().await.unwrap().0.data;
    let borrowing = list
        .publications
        .iter()
        .find(|p| p.publication == "finances/borrowing")
        .unwrap();
    assert!(borrowing.withheld.is_some());
    read(&server, "finances/tax-revenue", None)
        .await
        .expect("the others");
}

/// With the site down, the last copy is served for a day more, and says how old it is.
#[tokio::test]
async fn the_last_copy_is_served_with_its_age_and_then_no_more() {
    let site = Site::start();
    let clock = Arc::new(tn_cache::ManualClock::new(1_798_000_000));
    let server = PublicationsMcpServer::over_with_clock(site.client(), clock.clone());
    read(&server, "finances/debt-service", None)
        .await
        .expect("fresh");
    site.go_dark();

    clock.advance_secs(11 * 3600);
    let kept = read(&server, "finances/debt-service", None).await.unwrap();
    assert!(
        !kept
            .caveats
            .iter()
            .any(|c| matches!(c, Caveat::Stale { .. }))
    );

    clock.advance_secs(9 * 3600);
    let stale = read(&server, "finances/debt-service", None).await.unwrap();
    assert!(
        stale
            .caveats
            .iter()
            .any(|c| matches!(c, Caveat::Stale { age_seconds } if *age_seconds >= 20 * 3600)),
        "{:?}",
        stale.caveats
    );

    clock.advance_secs(30 * 3600);
    let gone = read(&server, "finances/debt-service", None)
        .await
        .unwrap_err();
    assert_eq!(gone.kind(), ToolErrorKind::PortalUnavailable);
}

/// The ministry's own figures for the 2014 budget law do not agree with each other.
#[tokio::test]
async fn a_known_fault_of_the_source_is_told_with_the_year_it_is_in() {
    let server = Site::start().server();
    let recent = read(&server, "finances/public-finance-indicators", None)
        .await
        .unwrap();
    assert!(recent.data.known_faults.is_empty());
    let long = read(&server, "finances/public-finance-indicators", Some(2010))
        .await
        .unwrap();
    assert_eq!(long.data.known_faults.len(), 1);
    assert!(long.data.known_faults[0].contains("AF8"));
    // What the sentence says: a deficit of 5,852 and 5.7% of GDP, with a debt of 49.1%.
    let at = |row: usize| {
        long.data.rows.iter().find(|r| r.at == row).unwrap().values["2014 budget_law"].unwrap()
    };
    let by_deficit = at(8) / at(10);
    let by_debt = at(14) / at(16);
    assert!(
        (by_deficit / by_debt - 1.0).abs() > 0.2,
        "{by_deficit} {by_debt}"
    );
}

/// In four budget laws the ministry's line for foreign borrowing leaves out a part that its total
/// counts. The answer says so when one of those years is shown (#573).
#[tokio::test]
async fn foreign_borrowing_without_its_last_part_is_told() {
    let server = Site::start().server();
    let recent = read(&server, "finances/borrowing", None).await.unwrap();
    assert!(recent.data.known_faults.is_empty());
    let table = read(&server, "finances/borrowing", Some(2014))
        .await
        .unwrap()
        .data;
    assert_eq!(table.known_faults.len(), 2, "{:?}", table.known_faults);
    let at = |row: usize, letters: &str| {
        let column = table.columns.iter().find(|c| c.at == letters).unwrap();
        table.rows.iter().find(|r| r.at == row).unwrap().values[&column.key()].unwrap()
    };
    for (year, letters) in [(2014, "AF"), (2014, "AG"), (2015, "AI"), (2015, "AJ")] {
        let told = &table.known_faults[usize::from(year == 2015)];
        assert!(told.contains(&format!("{letters}22")), "{letters}: {told}");
        // Domestic, foreign and the last part make the total; the first two alone do not.
        assert_eq!(
            at(6, letters) + at(22, letters) + at(30, letters),
            at(32, letters)
        );
        assert!(at(30, letters) > 100.0);
    }
}

/// #573: the weekly look finds nothing on the ministry's site as it was recorded.
#[tokio::test]
async fn the_weekly_look_is_quiet_when_nothing_changed() {
    let site = Site::start();
    let server = site.server();
    for publication in PUBLICATIONS {
        let answer = read(&server, publication, None).await;
        assert_eq!(look(publication, &answer, 2026), [], "{publication}");
    }
}

/// #573: each thing the weekly look is for, shown once.
#[tokio::test]
async fn the_weekly_look_names_each_change() {
    let deficit = "finances/public-finance-indicators";
    let file = format!("{USER}indicateurs%20des%20fin%20pub%20LF2026.xls");

    // The page links the file no more.
    let site = Site::start();
    let page = String::from_utf8(recorded("page-synthese-2026-12-28.html")).unwrap();
    site.put(SYNTHESE, page.replace("indicateurs", "x").into_bytes());
    let found = look(deficit, &read(&site.server(), deficit, None).await, 2026);
    assert!(
        matches!(&found[..], [Signal::ChangedPage(_)]) && found[0].needs_action(),
        "{found:?}"
    );

    // The page links it, and it is gone.
    let site = Site::start();
    site.files.lock().unwrap().remove(&file);
    let found = look(deficit, &read(&site.server(), deficit, None).await, 2026);
    assert!(
        matches!(&found[..], [Signal::NoAnswer(_)]) && !found[0].needs_action(),
        "this site answers 503 for a missing file: {found:?}"
    );

    // Another workbook under the same name.
    let site = Site::start();
    let other = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/inventaire-legacy.xls");
    site.put(&file, std::fs::read(other).unwrap());
    let found = look(deficit, &read(&site.server(), deficit, None).await, 2026);
    assert!(
        matches!(&found[..], [Signal::NewLayout(_)]) && found[0].needs_action(),
        "{found:?}"
    );

    // One figure read wrong, in the newest column.
    let site = Site::start();
    for (publication, row) in [(deficit, 0), ("finances/tax-revenue", 0)] {
        let mut answer = read(&site.server(), publication, None).await;
        let values = &mut answer.as_mut().unwrap().data.rows[row].values;
        let newest = values.last_entry().unwrap().into_mut();
        *newest = newest.map(|value| value * 1.05);
        let found = look(publication, &answer, 2026);
        assert!(
            matches!(&found[..], [Signal::TotalOff(what)] if what.starts_with("BM:"))
                && found[0].needs_action(),
            "{publication}: {found:?}"
        );
    }

    // January, and no budget law for the new year yet.
    let found = look(deficit, &read(&site.server(), deficit, None).await, 2027);
    assert!(
        matches!(&found[..], [Signal::Late(_)]) && !found[0].needs_action(),
        "{found:?}"
    );
}

/// The ministry's own totals, over every year. They are the publisher's check on our reading:
/// 373 of 378 columns hold, and the other five are named in MCP-11 § 12.
#[tokio::test]
async fn the_ministrys_totals_add_up_but_for_five_columns() {
    let site = Site::start();
    let server = site.server();
    let mut off = Vec::new();
    for publication in PUBLICATIONS {
        let table = read(&server, publication, Some(1986)).await.unwrap().data;
        assert_eq!(table.columns.len(), 63);
        for what in totals_off(publication, &table.columns, &table.rows) {
            off.push(format!("{publication} {}", what.split(':').next().unwrap()));
        }
    }
    assert_eq!(
        off,
        [
            "finances/public-finance-indicators AF",
            "finances/borrowing AF",
            "finances/borrowing AG",
            "finances/borrowing AI",
            "finances/borrowing AJ",
        ]
    );
}

/// `tests/assistant-questions/questions.json` says what a right answer holds. Each figure is in
/// the workbook the question names, in a column of the status it names (#616).
#[tokio::test]
async fn the_assistants_questions_expect_the_files_figures() {
    let server = Site::start().server();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/assistant-questions/questions.json");
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut checked = 0;
    for question in file["questions"].as_array().unwrap() {
        let Some(publication) = question["publication"].as_str() else {
            continue;
        };
        let table = read(&server, publication, Some(1986)).await.unwrap().data;
        let statuses = question["status"].as_array().unwrap();
        for (n, figure) in question["figures"].as_array().unwrap().iter().enumerate() {
            let figure = figure.as_f64().unwrap();
            let status = &statuses[n.min(statuses.len() - 1)];
            let held = table.columns.iter().any(|about| {
                serde_json::to_value(about.status).unwrap() == *status
                    && table.rows.iter().any(|row| {
                        row.values
                            .get(&about.key())
                            .copied()
                            .flatten()
                            .is_some_and(|value| {
                                (value.abs() - figure).abs() < 0.05
                                    || (row.unit.is_some()
                                        && (value.abs() * 100.0 - figure).abs() < 0.05)
                            })
                    })
            });
            assert!(held, "{}: {figure} as {status}", question["id"]);
            checked += 1;
        }
    }
    assert_eq!(checked, 24);
}
