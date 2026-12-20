//! The tools of the two ministry programs, counted against a local socket (#362).
//!
//! Each tool is called on a cold cache against a socket that serves the recorded pages and
//! counts the paths it was asked. The count must equal the line in
//! `tests/conformance/golden/request-ceilings.txt`. The catalogue crawl of the interior
//! ministry is driven to its worst case: a portal that states a catalogue far longer than
//! the crawl will read.
//!
//! Offline: nothing here reaches a real host.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::{Read as _, Write as _};
use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{
    DatasetArgs, DivisionArgs, EnvironnementClient, EnvironnementFetchArgs, EnvironnementMcpServer,
    EnvironnementSearchArgs, InterieurClient, InterieurMcpServer, InteriorFetchArgs,
    InteriorSearchArgs, SearchArgs,
};

/// The ceiling the golden table records for `tool` of `server`.
fn ceiling(server: &str, tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some(server) && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for {server} {tool}"))
}

fn fixture(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(root.join("fixtures").join(name))
        .or_else(|_| std::fs::read_to_string(root.join("../../fixtures/html").join(name)))
        .expect("fixture")
}

type Paths = Arc<Mutex<Vec<String>>>;

/// A socket that answers a path with `route(path) -> (status, body)` and keeps the paths.
fn serve(route: impl Fn(&str) -> (u16, Vec<u8>) + Send + 'static) -> (std::net::SocketAddr, Paths) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let paths: Paths = Arc::default();
    let kept = Arc::clone(&paths);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0_u8; 8192];
            let read = stream.read(&mut buf).unwrap_or(0);
            let text = String::from_utf8_lossy(&buf[..read]).into_owned();
            let path = text
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_owned();
            kept.lock().unwrap().push(path.clone());
            let (status, body) = route(&path);
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: text/html; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (addr, paths)
}

fn http(addr: std::net::SocketAddr) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([addr.to_string()]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            requests_per_second: 1_000,
            burst: 1_000,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client")
}

fn interior(
    route: impl Fn(&str) -> (u16, Vec<u8>) + Send + 'static,
) -> (InterieurMcpServer, Paths) {
    let (addr, paths) = serve(route);
    let client = InterieurClient::over(
        http(addr),
        url::Url::parse(&format!("http://{addr}/")).expect("url"),
    );
    (InterieurMcpServer::over(client), paths)
}

fn total(paths: &Paths) -> usize {
    paths.lock().unwrap().len()
}

/// The French listing page, stating a catalogue of 9,990 datasets: 999 pages of ten.
fn long_french_listing() -> String {
    fixture("interieur-listing-2026-08-15.html")
        .replace("<strong>210</strong>", "<strong>9990</strong>")
}

fn long_arabic_listing() -> String {
    fixture("interieur-listing-ar-2026-12-11.html")
        .replace("<strong>210</strong>", "<strong>9990</strong>")
}

#[tokio::test]
async fn the_catalogue_crawl_reads_sixty_listing_pages_at_most_in_each_language() {
    let (server, paths) = interior({
        let (french, arabic) = (long_french_listing(), long_arabic_listing());
        move |path| {
            let page = if path.starts_with("/ar/") {
                &arabic
            } else {
                &french
            };
            (200, page.clone().into_bytes())
        }
    });
    server
        .search_interior_datasets(Parameters(SearchArgs {
            query: Some("sécurité".to_owned()),
            ..SearchArgs::default()
        }))
        .await
        .expect("a French search");
    assert_eq!(total(&paths), 60, "{:?}", paths.lock().unwrap().len());
    assert!(paths.lock().unwrap().iter().all(|p| p.starts_with("/fr/")));

    // An Arabic query also reads the Arabic listing, held apart: the second crawl is
    // another sixty at most. The ceiling of the table is the two together.
    server
        .search_interior_datasets(Parameters(SearchArgs {
            query: Some("السلامة".to_owned()),
            ..SearchArgs::default()
        }))
        .await
        .expect("an Arabic search");
    assert_eq!(total(&paths), 120);
    assert_eq!(
        total(&paths),
        ceiling("tn-interieur-mcp", "search_interior_datasets")
    );
}

#[tokio::test]
async fn the_deep_search_and_fetch_of_the_ministry_make_the_requests_the_table_states() {
    let listing = fixture("interieur-listing-2026-08-15.html");
    let detail = fixture("interieur-detail-2026-08-15.html");
    let route = move |path: &str| {
        if path.contains("/catalog/") {
            (200, detail.clone().into_bytes())
        } else {
            (200, listing.clone().into_bytes())
        }
    };
    let (server, paths) = interior(route.clone());
    server
        .search(Parameters(InteriorSearchArgs {
            query: "sécurité".to_owned(),
        }))
        .await
        .expect("hits");
    // The fixture states 210 datasets: 21 pages, each once.
    assert_eq!(total(&paths), 21);
    assert!(total(&paths) <= ceiling("tn-interieur-mcp", "search"));

    let (server, paths) = interior(route);
    let id = tn_mcp_common::DocumentId::new(
        "interieur",
        tn_mcp_common::DocumentKind::Dataset,
        "accidents-de-la-route",
    )
    .expect("an id")
    .to_string();
    let _ = server.fetch(Parameters(InteriorFetchArgs { id })).await;
    assert!(
        total(&paths) <= ceiling("tn-interieur-mcp", "fetch"),
        "{:?}",
        paths.lock().unwrap()
    );
}

#[tokio::test]
async fn the_divisions_join_reads_four_pages_and_names_the_one_that_did_not_answer() {
    use tn_html_crawl::{CAPITALS, DELEGATIONS_COUNTED, DELEGATIONS_LISTED, IMADAS_COUNTED};
    let pages: Vec<(&str, String)> = vec![
        (
            DELEGATIONS_LISTED,
            fixture("interieur-delegations-listed-2026-08-17.html"),
        ),
        (
            DELEGATIONS_COUNTED,
            fixture("interieur-delegations-counted-2026-08-17.html"),
        ),
        (
            IMADAS_COUNTED,
            fixture("interieur-imadas-counted-2026-08-17.html"),
        ),
        (CAPITALS, fixture("interieur-capitals-2026-08-17.html")),
    ];
    let (server, paths) = interior(move |path| {
        // The capitals dataset is withdrawn; the other three answer.
        pages
            .iter()
            .filter(|(slug, _)| *slug != CAPITALS)
            .find(|(slug, _)| path.contains(slug))
            .map_or((404, b"not found".to_vec()), |(_, page)| {
                (200, page.clone().into_bytes())
            })
    });
    let answer = server
        .get_administrative_divisions(Parameters(DivisionArgs {
            governorate: None,
            include_delegation_names: None,
        }))
        .await
        .expect("three of four datasets are enough")
        .0;
    assert_eq!(
        total(&paths),
        ceiling("tn-interieur-mcp", "get_administrative_divisions"),
        "{:?}",
        paths.lock().unwrap()
    );
    assert_eq!(answer.data.sources_unavailable.len(), 1);
    assert!(
        answer.data.sources_unavailable[0].contains(CAPITALS),
        "{:?}",
        answer.data.sources_unavailable
    );
}

#[tokio::test]
async fn a_dataset_whose_french_page_is_a_placeholder_costs_one_more_request() {
    let placeholder = fixture("interieur-french-placeholder-2026-08-17.html");
    let arabic = fixture("interieur-arabic-imadas-2026-08-17.html");
    let (server, paths) = interior(move |path| {
        let page = if path.starts_with("/ar/") {
            &arabic
        } else {
            &placeholder
        };
        (200, page.clone().into_bytes())
    });
    let _ = server
        .get_interior_dataset(Parameters(DatasetArgs {
            slug: "spanned".to_owned(),
            table: None,
            limit: None,
            offset: None,
        }))
        .await;
    assert_eq!(
        total(&paths),
        ceiling("tn-interieur-mcp", "get_interior_dataset"),
        "{:?}",
        paths.lock().unwrap()
    );
}

// ------------------------------------------------------------ the environment ministry

fn environment() -> (EnvironnementMcpServer, Paths) {
    let page = fixture("environnement_open_data.html");
    let workbook = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/xlsx/inventaire_ANGED.xlsx"),
    )
    .expect("a workbook");
    let (addr, paths) = serve(move |path| {
        if path.ends_with(".xlsx") {
            (200, workbook.clone())
        } else {
            (200, page.clone().into_bytes())
        }
    });
    let client = EnvironnementClient::over(
        http(addr),
        url::Url::parse(&format!("http://{addr}/open-data")).expect("url"),
    );
    (EnvironnementMcpServer::over(client), paths)
}

#[tokio::test]
async fn the_environment_tools_make_the_requests_the_table_states() {
    let program = "tn-environnement-mcp";
    let (server, paths) = environment();
    server.list_environment_inventories().await.expect("list");
    assert_eq!(
        total(&paths),
        ceiling(program, "list_environment_inventories")
    );

    let (server, paths) = environment();
    let _ = server
        .read_environment_inventory(Parameters(tn_html_crawl::ReadArgs {
            agency: "ANGED".to_owned(),
            limit: None,
            offset: None,
            sheet: None,
        }))
        .await;
    assert_eq!(
        total(&paths),
        ceiling(program, "read_environment_inventory")
    );

    let (server, paths) = environment();
    server
        .search(Parameters(EnvironnementSearchArgs {
            query: "ANGED".to_owned(),
        }))
        .await
        .expect("hits");
    assert_eq!(total(&paths), ceiling(program, "search"));

    let (server, paths) = environment();
    let id = tn_mcp_common::DocumentId::new(
        "environnement",
        tn_mcp_common::DocumentKind::Sheet,
        "ANGED",
    )
    .expect("an id")
    .to_string();
    let _ = server
        .fetch(Parameters(EnvironnementFetchArgs { id }))
        .await;
    assert_eq!(total(&paths), ceiling(program, "fetch"));
}
