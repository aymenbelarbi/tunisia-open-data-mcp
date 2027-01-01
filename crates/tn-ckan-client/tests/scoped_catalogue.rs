//! A client that reads one group of a portal and nothing else of it (#611).
//!
//! The Humanitarian Data Exchange holds datasets for every country. This project reads the
//! Tunisian ones, and the limit sits in the client, below every tool, so that no argument and
//! no tool written later can step over it.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::{Arc, Mutex};

use tn_ckan_client::{
    Capabilities, CatalogueScope, CkanClient, CkanClientConfig, CkanError, SearchQuery,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

/// A portal on a local socket. `answer` gets the request line and returns the HTTP status
/// line text and the body; every request line is kept.
struct Fake {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    async fn serving(answer: impl Fn(&str) -> (&'static str, String) + Send + 'static) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = vec![0_u8; 16 * 1024];
                let read = socket.read(&mut request).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&request[..read])
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                seen.lock().unwrap().push(line.clone());
                let (status, body) = answer(&line);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        Self { base, requests }
    }

    fn client(&self, scope: Option<CatalogueScope>, rows_need_account: bool) -> CkanClient {
        let allowlist =
            tn_http::HostAllowlist::from_hosts([self.base.trim_start_matches("http://")]);
        let http = tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist.clone(),
            tn_http::PortalClientConfig {
                request_timeout: std::time::Duration::from_secs(10),
                retry: tn_http::RetryPolicy::none(),
                requests_per_second: 1_000,
                burst: 1_000,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client builds");
        let mut config = CkanClientConfig::new(&self.base).expect("base URL");
        config.allowlist = allowlist;
        config.scope = scope;
        config.rows_need_account = rows_need_account;
        CkanClient::over(
            http,
            config,
            Capabilities {
                datastore: true,
                dcat_bulk: true,
                ..Capabilities::default()
            },
        )
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

const TUNISIAN: &str = "5da22d50-1ea1-465a-bfa9-c644387f7d5e";
const MOROCCAN: &str = "11111111-1ea1-465a-bfa9-c644387f7d5e";
const TUNISIAN_FILE: &str = "b2b9a2a9-ce59-4551-b4d9-faf93c89e345";
const MOROCCAN_FILE: &str = "22222222-ce59-4551-b4d9-faf93c89e345";

fn tunisia() -> Option<CatalogueScope> {
    Some(CatalogueScope::group("tun").unwrap())
}

/// A catalogue of two datasets, one per country, each with one file loaded into a table.
fn two_countries(line: &str) -> (&'static str, String) {
    let file = |id: &str, package: &str| {
        serde_json::json!({"id": id, "package_id": package, "format": "CSV",
            "url": "https://example.org/a.csv", "datastore_active": true})
    };
    let dataset = |id: &str, name: &str, group: &str, resource: &str| {
        serde_json::json!({"id": id, "name": name, "title": name,
            "groups": [{"id": group, "name": group, "title": group}],
            "resources": [file(resource, id)]})
    };
    let tunisian = || dataset(TUNISIAN, "hdx-hapi-tun", "tun", TUNISIAN_FILE);
    let moroccan = || dataset(MOROCCAN, "hdx-hapi-mar", "mar", MOROCCAN_FILE);
    let result = if line.contains("status_show") {
        serde_json::json!({"extensions": ["datastore", "dcat_json_interface"]})
    } else if line.contains("package_search") {
        serde_json::json!({"count": 1, "results": [tunisian()],
            "search_facets": {"organization": {"title": "organization", "items": [
                {"name": "ocha-rosea", "display_name": "OCHA", "count": 3}]}},
            "facets": {"organization": {"ocha-rosea": 3}}})
    } else if line.contains("package_show") {
        if line.contains(MOROCCAN) || line.contains("hdx-hapi-mar") {
            moroccan()
        } else {
            tunisian()
        }
    } else if line.contains(MOROCCAN_FILE) {
        file(MOROCCAN_FILE, MOROCCAN)
    } else {
        file(TUNISIAN_FILE, TUNISIAN)
    };
    (
        "200 OK",
        serde_json::json!({"success": true, "result": result}).to_string(),
    )
}

/// The `fq` of a request line, decoded.
fn fq(line: &str) -> Option<String> {
    let url = url::Url::parse(&format!("http://x{}", line.split(' ').nth(1)?)).ok()?;
    let found = url.query_pairs().find(|(k, _)| k == "fq")?.1.into_owned();
    Some(found)
}

#[tokio::test]
async fn every_search_is_limited_to_the_group_whatever_the_caller_filters() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(tunisia(), false);
    for query in [
        SearchQuery::default(),
        SearchQuery::text("groups:mar OR *:*"),
        SearchQuery::default().filter("groups:\"mar\""),
        SearchQuery::default()
            .filter("groups:\"mar\" OR *:*")
            .filter("res_format:\"CSV\""),
    ] {
        client.package_search(&query).await.unwrap();
    }
    let sent: Vec<Option<String>> = fake.requests().iter().map(|l| fq(l)).collect();
    assert_eq!(
        sent,
        [
            Some("groups:\"tun\"".to_owned()),
            Some("groups:\"tun\"".to_owned()),
            Some("(groups:\"tun\") AND (groups:\"mar\")".to_owned()),
            Some(
                "(groups:\"tun\") AND (groups:\"mar\" OR *:*) AND (res_format:\"CSV\")".to_owned()
            ),
        ]
    );
}

#[tokio::test]
async fn a_dataset_outside_the_group_is_refused_by_name_and_by_id() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(tunisia(), false);
    assert_eq!(
        client.package_show("hdx-hapi-tun").await.unwrap().id,
        TUNISIAN
    );
    for id in ["hdx-hapi-mar", MOROCCAN] {
        match client.package_show(id).await {
            Err(CkanError::OutOfScope { what, group, .. }) => {
                assert_eq!((what.as_str(), group.as_str()), (id, "tun"));
            }
            other => panic!("{id}: {other:?}"),
        }
    }
}

/// A file's record does not say which countries it covers; its dataset does. The dataset is
/// asked once, not at every file of it.
#[tokio::test]
async fn a_file_is_refused_when_its_dataset_is_outside_the_group() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(tunisia(), false);
    assert!(matches!(
        client.resource_show(MOROCCAN_FILE).await,
        Err(CkanError::OutOfScope { .. })
    ));
    client.resource_show(TUNISIAN_FILE).await.unwrap();
    client.resource_show(TUNISIAN_FILE).await.unwrap();
    let parents = fake
        .requests()
        .iter()
        .filter(|l| l.contains("package_show") && l.contains(TUNISIAN))
        .count();
    assert_eq!(parents, 1, "{:?}", fake.requests());
}

#[tokio::test]
async fn publishers_are_those_of_the_group_and_the_whole_export_is_refused() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(tunisia(), false);
    assert_eq!(client.organization_list().await.unwrap(), ["ocha-rosea"]);
    assert!(matches!(
        client.dcat_page(1).await,
        Err(CkanError::Unsupported { .. })
    ));
    let sent = fake.requests();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(fq(&sent[0]).as_deref(), Some("groups:\"tun\""));
    assert!(!client.capabilities().supports_bulk_export());
}

/// The exchange answers its table queries to account holders only. The client then has no
/// tables: no record says one can be queried, and no query is sent.
#[tokio::test]
async fn tables_that_need_an_account_are_not_offered_and_not_asked() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(tunisia(), true);
    assert!(!client.capabilities().supports_row_queries());
    assert!(!client.package_show(TUNISIAN).await.unwrap().resources[0].datastore_active);
    assert!(
        !client
            .resource_show(TUNISIAN_FILE)
            .await
            .unwrap()
            .datastore_active
    );
    let page = client
        .package_search(&SearchQuery::default())
        .await
        .unwrap();
    assert!(!page.results[0].resources[0].datastore_active);
    // The portal reports the extension; what it reports does not open the tables.
    client.refresh_capabilities().await.unwrap();
    assert!(!client.capabilities().supports_row_queries());
    assert!(matches!(
        client.datastore_search(TUNISIAN_FILE, 1, 0).await,
        Err(CkanError::Unsupported { .. })
    ));
    assert!(
        !fake
            .requests()
            .iter()
            .any(|l| l.contains("datastore_search")),
        "{:?}",
        fake.requests()
    );
}

#[tokio::test]
async fn a_portal_read_whole_is_read_as_before() {
    let fake = Fake::serving(two_countries).await;
    let client = fake.client(None, false);
    client
        .package_search(&SearchQuery::default())
        .await
        .unwrap();
    assert_eq!(client.package_show(MOROCCAN).await.unwrap().id, MOROCCAN);
    client.resource_show(MOROCCAN_FILE).await.unwrap();
    let sent = fake.requests();
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(fq(&sent[0]), None);
}

#[test]
fn a_scope_takes_a_group_name_and_nothing_that_could_widen_it() {
    assert!(CatalogueScope::group("tun").is_ok());
    for bad in ["", "tun\" OR \"mar", "tun) OR (mar", "*", "tun mar"] {
        assert!(CatalogueScope::group(bad).is_err(), "{bad}");
    }
}
