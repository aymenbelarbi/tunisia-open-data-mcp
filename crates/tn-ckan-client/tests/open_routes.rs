//! A catalogue whose robots file closes the Action API, read by the pages it leaves open (#811,
//! ADR-0040).
//!
//! The portal here answers as the culture catalogue did on 2027-01-02, with its records cut to
//! three. Whatever a test asks, [`Portal::drop`] checks that nothing was requested under
//! `/api/`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

#[path = "support/fake_portal.rs"]
mod fake_portal;

use std::sync::Arc;

use fake_portal::Fake;
use serde_json::{Value, json};
use tn_ckan_client::{
    CkanClient, CkanError, DatastoreQuery, Reading, RecordedCatalogue, SearchQuery,
    THEMES_NOT_STATED,
};

const MONUMENTS: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const LIBRARIES: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const FESTIVALS: &str = "aaaaaaaa-0000-4000-8000-000000000003";
const MONUMENTS_TABLE: &str = "bbbbbbbb-0000-4000-8000-000000000001";
const LIBRARIES_FILE: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const FESTIVALS_TABLE: &str = "bbbbbbbb-0000-4000-8000-000000000003";
const MINISTRY: &str = "cccccccc-0000-4000-8000-000000000001";

/// One dataset of the portal as it is today: number, title, last change, its file.
#[derive(Clone)]
struct Published(&'static str, &'static str, &'static str, &'static str);

const AS_RECORDED: [Published; 2] = [
    Published(
        MONUMENTS,
        "Monuments classés",
        "2026-06-05T10:00:00",
        MONUMENTS_TABLE,
    ),
    Published(
        LIBRARIES,
        "Bibliothèques publiques",
        "2025-01-01T10:00:00",
        LIBRARIES_FILE,
    ),
];
const NEW: Published = Published(
    FESTIVALS,
    "Festivals d'été",
    "2027-01-01T10:00:00",
    FESTIVALS_TABLE,
);

/// The copy published with the program: two datasets, read long ago.
fn recorded() -> Arc<RecordedCatalogue> {
    let dataset = |Published(id, title, modified, file): &Published, slug: &str, table: bool| {
        json!({"id": id, "name": slug, "title": title, "metadata_modified": modified,
            "organization": {"id": MINISTRY, "name": "ministere", "title": "Ministère"},
            "groups": [{"name": "patrimoine", "title": "Patrimoine"}],
            "tags": [{"name": "2020"}],
            "resources": [{"id": file, "package_id": id, "format": "CSV",
                "url": "http://www.openculture.gov.tn/a.csv", "datastore_active": table}]})
    };
    let [monuments, libraries] = &AS_RECORDED;
    let text = json!({
        "recorded_at": 1_000_000, "extensions": ["datastore", "dcat_json_interface"],
        "themes": [{"name": "budget"}, {"name": "patrimoine"}],
        "publishers": [{"id": MINISTRY, "name": "ministere", "title": "Ministère"},
                       {"id": "", "name": "theatre"}],
        "datasets": [dataset(monuments, "monuments", true), dataset(libraries, "bibliotheques", false)],
    });
    Arc::new(RecordedCatalogue::read(&text.to_string()).expect("a recorded list"))
}

/// The portal's answer to one request line, from what it publishes now.
fn answer(line: &str, published: &[Published]) -> (&'static str, String) {
    let html = "<!DOCTYPE html><title>404</title>".to_owned();
    let path = line.split(' ').nth(1).unwrap_or_default();
    let graph = |records: &[Published]| {
        let mut graph = vec![json!({"@id": format!("http://p/organization/{MINISTRY}"),
            "@type": "foaf:Organization", "foaf:name": "Ministère"})];
        for Published(id, title, modified, file) in records {
            let file = format!("http://p/dataset/{id}/resource/{file}");
            graph.push(
                json!({"@id": format!("http://p/dataset/{id}"), "@type": "dcat:Dataset",
                "dct:identifier": id, "dct:title": title, "dct:modified": {"@value": modified},
                "dct:publisher": {"@id": format!("http://p/organization/{MINISTRY}")},
                "dcat:keyword": "2020", "dcat:distribution": {"@id": file}}),
            );
            graph.push(
                json!({"@id": file, "@type": "dcat:Distribution", "dct:format": "CSV",
                "dcat:accessURL": {"@id": "http://www.openculture.gov.tn/a.csv"}}),
            );
        }
        graph
    };
    if let Some(page) = path.strip_prefix("/catalog.jsonld?page=") {
        // Two datasets a page, the latest change first.
        let page: usize = page.parse().expect("a page number");
        let mut sorted = published.to_vec();
        sorted.sort_by_key(|dataset| std::cmp::Reverse(dataset.2));
        let on_it: Vec<Published> = sorted.into_iter().skip((page - 1) * 2).take(2).collect();
        let mut graph = graph(&on_it);
        graph.push(json!({"@id": path, "@type": "hydra:PagedCollection",
            "hydra:totalItems": published.len()}));
        return ("200 OK", json!({"@graph": graph}).to_string());
    }
    if let Some(id) = path
        .strip_prefix("/dataset/")
        .and_then(|rest| rest.strip_suffix(".jsonld"))
    {
        return match published.iter().find(|dataset| dataset.0 == id) {
            Some(dataset) => (
                "200 OK",
                json!({"@graph": graph(std::slice::from_ref(dataset))}).to_string(),
            ),
            None => ("404 NOT FOUND", html),
        };
    }
    if path.starts_with("/datastore/dump/") {
        if !path.contains(MONUMENTS_TABLE) && !path.contains(FESTIVALS_TABLE) {
            return ("404 NOT FOUND", html);
        }
        if path.contains("&q=") {
            return ("500 INTERNAL SERVER ERROR", html);
        }
        let asked = |key: &str| {
            path.split(['?', '&'])
                .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
                .and_then(|number| number.parse::<usize>().ok())
                .expect(key)
        };
        let rows: Vec<Value> = (1..=5)
            .map(|n| json!([n, if n % 2 == 0 { "Sfax" } else { "Tunis" }, n * 10]))
            .skip(asked("offset"))
            .take(asked("limit"))
            .collect();
        return (
            "200 OK",
            json!({"fields": [{"id": "_id", "type": "int"}, {"id": "gov", "type": "text"},
                {"id": "visites", "type": "numeric"}], "records": rows})
            .to_string(),
        );
    }
    ("500 INTERNAL SERVER ERROR", html)
}

struct Portal {
    fake: Fake,
}

impl Portal {
    async fn with(published: &[Published]) -> Self {
        let published = published.to_vec();
        Self {
            fake: Fake::serving(move |line| answer(line, &published)).await,
        }
    }

    fn client(&self) -> CkanClient {
        self.fake
            .client(|config| config.reading = Reading::OpenRoutes(recorded()))
    }

    fn asked(&self) -> Vec<String> {
        self.fake
            .requests()
            .iter()
            .map(|line| line.split(' ').nth(1).unwrap_or_default().to_owned())
            .collect()
    }
}

impl Drop for Portal {
    fn drop(&mut self) {
        for path in self.asked() {
            assert!(
                !path.starts_with("/api/"),
                "a closed page was asked for: {path}"
            );
        }
    }
}

#[tokio::test]
async fn every_question_is_answered_without_the_action_api() {
    let portal = Portal::with(&AS_RECORDED).await;
    let client = portal.client();
    assert!(
        client
            .status_show()
            .await
            .unwrap()
            .extensions
            .contains(&"datastore".to_owned())
    );
    let found = client
        .package_search(&SearchQuery::text("monument").filter("groups:\"patrimoine\""))
        .await
        .unwrap();
    assert_eq!(
        (found.count, found.results[0].name.as_str()),
        (1, "monuments")
    );
    assert_eq!(client.group_list().await.unwrap(), ["budget", "patrimoine"]);
    assert_eq!(
        client.organization_list().await.unwrap(),
        ["ministere", "theatre"]
    );
    assert_eq!(client.distinct_values("res_format").await.unwrap(), ["CSV"]);
    // By slug and by number, with what the open page leaves out put back.
    for id in ["monuments", MONUMENTS] {
        let dataset = client.package_show(id).await.unwrap();
        assert_eq!(dataset.name, "monuments");
        assert_eq!(dataset.groups[0].name, "patrimoine");
        assert_eq!(dataset.organization.unwrap().name, "ministere");
        assert!(dataset.resources[0].datastore_active);
    }
    let file = client.resource_show(LIBRARIES_FILE).await.unwrap();
    assert_eq!(
        (file.package_id.as_deref(), file.datastore_active),
        (Some(LIBRARIES), false)
    );
    let rows = client
        .datastore_search(MONUMENTS_TABLE, 2, 4)
        .await
        .unwrap();
    assert_eq!((rows.records.len(), rows.total), (1, Some(5)));
    for closed in [
        client.group_show("budget").await.err(),
        client.organization_show("x").await.err(),
    ] {
        assert!(
            matches!(closed, Some(CkanError::Unsupported { .. })),
            "{closed:?}"
        );
    }
}

/// The list costs one page while it is fresh, however many questions are asked of it.
#[tokio::test]
async fn searches_share_one_reading_of_the_list() {
    let portal = Portal::with(&AS_RECORDED).await;
    let client = portal.client();
    assert!(client.list_state().unwrap().published_copy);
    for _ in 0..5 {
        client
            .package_search(&SearchQuery::default())
            .await
            .unwrap();
        client.group_list().await.unwrap();
    }
    assert_eq!(portal.asked(), ["/catalog.jsonld?page=1"]);
    let state = client.list_state().unwrap();
    assert!(!state.published_copy && !state.stale && state.read_at > 1_000_000);
}

#[tokio::test]
async fn a_dataset_published_since_is_found_and_says_what_is_not_known() {
    let [monuments, libraries] = AS_RECORDED;
    let portal = Portal::with(&[NEW, monuments, libraries]).await;
    let client = portal.client();
    let found = client
        .package_search(&SearchQuery::text("festivals"))
        .await
        .unwrap();
    assert_eq!(found.count, 1);
    assert_eq!(
        found.results[0].name, FESTIVALS,
        "its number stands in for its slug"
    );
    assert!(found.results[0].extra.contains_key(THEMES_NOT_STATED));
    assert_eq!(client.list_state().unwrap().unfiled, 1);
    // Its file is asked about once: it is a table.
    for _ in 0..2 {
        let file = client.resource_show(FESTIVALS_TABLE).await.unwrap();
        assert!(file.datastore_active);
    }
    let asked = portal.asked();
    let about = |path: &str| asked.iter().filter(|asked| asked.starts_with(path)).count();
    assert_eq!(about("/datastore/dump/"), 1, "{asked:?}");
    // One page of the list was enough: it also showed a dataset that had not changed.
    assert_eq!(about("/catalog.jsonld"), 1, "{asked:?}");
}

/// A dataset that was taken down stays findable until every page was read again, and its own
/// page says at once that it is gone.
#[tokio::test]
async fn a_dataset_taken_down_is_not_found_by_its_own_page() {
    let [monuments, _] = AS_RECORDED;
    let portal = Portal::with(&[monuments]).await;
    let client = portal.client();
    let error = client.package_show("bibliotheques").await.unwrap_err();
    assert!(
        matches!(&error, CkanError::Api { error_type: Some(kind), .. } if kind == "Not Found Error"),
        "{error}"
    );
    assert_eq!(
        client
            .package_search(&SearchQuery::default())
            .await
            .unwrap()
            .count,
        1
    );
}

#[tokio::test]
async fn a_portal_that_is_down_is_answered_for_from_the_list_and_says_so() {
    let fake = Fake::serving(|_| ("503 SERVICE UNAVAILABLE", String::new())).await;
    let client = fake.client(|config| config.reading = Reading::OpenRoutes(recorded()));
    assert!(
        client.status_show().await.is_err(),
        "the check reports an outage"
    );
    for _ in 0..3 {
        assert_eq!(
            client
                .package_search(&SearchQuery::text("monuments"))
                .await
                .unwrap()
                .count,
            1
        );
    }
    let state = client.list_state().unwrap();
    assert!(state.stale && state.published_copy);
    assert_eq!(state.read_at, 1_000_000);
    assert_eq!(
        fake.requests().len(),
        1,
        "a portal that is down is left alone for a while"
    );
}

/// What a server answers from while the portal is marked unavailable: nothing is sent, and every
/// answer says that the list may be out of date.
#[tokio::test]
async fn a_client_told_not_to_ask_answers_from_the_list_it_shares() {
    let portal = Portal::with(&AS_RECORDED).await;
    let client = portal.client();
    let silent = client.without_asking().expect("it holds a list");
    let found = |client: CkanClient| async move {
        let text = SearchQuery::text("monuments");
        client.package_search(&text).await.unwrap().count
    };
    assert_eq!(found(silent.clone()).await, 1);
    assert_eq!(silent.group_list().await.unwrap(), ["budget", "patrimoine"]);
    assert!(portal.asked().is_empty(), "{:?}", portal.asked());
    assert!(silent.list_state().unwrap().stale);
    // What the client reads later is the other's list too, and still said to be stale.
    assert_eq!(found(client.clone()).await, 1);
    assert!(!client.list_state().unwrap().stale);
    let state = silent.list_state().unwrap();
    assert!(state.stale && !state.published_copy);
    // A client of an interface holds no list to answer from.
    assert!(portal.fake.client(|_| {}).without_asking().is_none());
}

/// A portal that takes the question and never answers it costs a search eight seconds once, not
/// the whole time a request may take.
#[tokio::test(start_paused = true)]
async fn a_search_does_not_wait_long_for_a_page_of_the_list() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let client = Fake::client_of(&base, |config| {
        config.reading = Reading::OpenRoutes(recorded());
    });
    let started = tokio::time::Instant::now();
    for _ in 0..2 {
        let all = client.package_search(&SearchQuery::default()).await;
        assert_eq!(all.unwrap().count, 2);
    }
    assert!(client.list_state().unwrap().stale);
    assert_eq!(started.elapsed().as_secs(), 8);
}

#[tokio::test]
async fn rows_are_counted_exactly_and_a_wrong_column_is_named() {
    let portal = Portal::with(&AS_RECORDED).await;
    let client = portal.client();
    let query = DatastoreQuery::new(1)
        .filter("gov", "Tunis")
        .sort("visites desc");
    let page = client
        .datastore_query(MONUMENTS_TABLE, &query)
        .await
        .unwrap();
    assert_eq!((page.total, page.records.len()), (Some(3), 1));
    assert_eq!(page.records[0]["visites"], 50);
    // The open page has no search over rows: the words are looked for here.
    let words = DatastoreQuery::new(10).text("sfax");
    let page = client
        .datastore_query(MONUMENTS_TABLE, &words)
        .await
        .unwrap();
    assert_eq!((page.total, page.records.len()), (Some(2), 2));
    let wrong = DatastoreQuery::new(1).filter("ville", "Tunis");
    let error = client
        .datastore_query(MONUMENTS_TABLE, &wrong)
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("this resource has: _id, gov, visites"),
        "{error}"
    );
    let error = client
        .datastore_search(LIBRARIES_FILE, 1, 0)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, CkanError::Api { error_type: Some(kind), .. } if kind == "Not Found Error")
    );
}

#[tokio::test]
async fn a_search_that_cannot_be_read_is_refused_before_any_request() {
    let portal = Portal::with(&AS_RECORDED).await;
    let error = portal
        .client()
        .package_search(&SearchQuery::text("metadata_modified:[2020 TO 2021]"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, CkanError::InvalidArgument { .. }),
        "{error}"
    );
    assert!(portal.asked().is_empty());
}

/// The file the culture program is published with.
#[tokio::test]
async fn the_recorded_culture_list_answers_on_its_own() {
    let fake = Fake::serving(|_| ("503 SERVICE UNAVAILABLE", String::new())).await;
    let culture = Arc::new(RecordedCatalogue::openculture().expect("the recorded list reads"));
    let client = fake.client(|config| config.reading = Reading::OpenRoutes(culture));
    let all = client
        .package_search(&SearchQuery::default().rows(1_000))
        .await
        .unwrap();
    assert_eq!(all.results.len() as u64, all.count);
    assert!(all.count >= 330, "{}", all.count);
    for dataset in &all.results {
        assert_ne!(dataset.name, dataset.id, "a dataset without its slug");
        assert!(!dataset.title.is_empty(), "{}", dataset.name);
        let body = dataset.organization.as_ref().expect("a publisher");
        assert_ne!(body.name, body.id, "a publisher without its slug");
        for file in &dataset.resources {
            assert_eq!(file.package_id.as_deref(), Some(dataset.id.as_str()));
        }
    }
    assert!(all.results.iter().any(|d| d.has_queryable_resource()));
    let text = serde_json::to_string(&all.results).unwrap();
    assert!(!text.contains('@'), "a mail address was recorded");
}
