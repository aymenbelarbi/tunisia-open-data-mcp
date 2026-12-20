//! The client's call paths, over a portal served from a local socket (#276).
//!
//! The integration tests of this crate used to be live-only and ignored, so what decides
//! which data reaches a model (the envelope check, the capability gates, the local column
//! projection, the page clamp) was exercised only by other crates' tests. Each test here
//! serves canned CKAN envelopes through [`CkanClient::over`] and records the requests it
//! saw. No portal is contacted and no feature is needed.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::{Arc, Mutex};

use tn_ckan_client::{
    Capabilities, CkanClient, CkanClientConfig, CkanError, DatastoreQuery, StatusShow,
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

    /// Always HTTP 200 with `body`.
    async fn answering(body: serde_json::Value) -> Self {
        let body = body.to_string();
        Self::serving(move |_| ("200 OK", body.clone())).await
    }

    fn client(&self, capabilities: Capabilities) -> CkanClient {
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
        CkanClient::over(http, config, capabilities)
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn with_datastore() -> Capabilities {
    Capabilities {
        datastore: true,
        ..Capabilities::default()
    }
}

fn envelope(result: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "success": true, "result": result })
}

/// An openculture-shaped resource: one column's name contains a comma, as three of the
/// 6,529 recorded column ids do.
fn comma_table() -> serde_json::Value {
    envelope(serde_json::json!({
        "fields": [
            { "id": "_id", "type": "int" },
            { "id": "gov_name_f", "type": "text" },
            { "id": "musees,sites et monuments", "type": "text" },
            { "id": "Visites", "type": "numeric" },
        ],
        "records": [
            { "_id": 1, "gov_name_f": "Tunis", "musees,sites et monuments": "Bardo", "Visites": 1200 },
            { "_id": 2, "gov_name_f": "Sousse", "musees,sites et monuments": null, "Visites": null },
        ],
        "total": 2,
    }))
}

#[tokio::test]
async fn a_success_false_envelope_is_an_api_error_with_the_portals_words() {
    let portal = Fake::answering(serde_json::json!({
        "success": false,
        "error": { "__type": "Validation Error", "message": "q: bad syntax" },
    }))
    .await;
    let error = portal
        .client(with_datastore())
        .package_search(&tn_ckan_client::SearchQuery::text("("))
        .await
        .expect_err("a refusal");
    match error {
        CkanError::Api {
            action,
            message,
            error_type,
            ..
        } => {
            assert_eq!(action, "package_search");
            assert_eq!(message, "q: bad syntax");
            assert_eq!(error_type.as_deref(), Some("Validation Error"));
        }
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn a_success_false_envelope_without_detail_still_fails() {
    let portal = Fake::answering(serde_json::json!({ "success": false })).await;
    let error = portal
        .client(with_datastore())
        .package_show("anything")
        .await
        .expect_err("a refusal");
    assert!(
        matches!(&error, CkanError::Api { message, .. } if message == "no error detail supplied"),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_success_true_envelope_with_no_result_is_a_missing_result_not_an_empty_answer() {
    let portal = Fake::answering(serde_json::json!({ "success": true })).await;
    let error = portal
        .client(with_datastore())
        .package_show("anything")
        .await
        .expect_err("nothing to return");
    assert!(
        matches!(&error, CkanError::MissingResult { action, .. } if action == "package_show"),
        "{error:?}"
    );
    assert!(!error.is_transient(), "asking again will not make a result");
}

#[tokio::test]
async fn an_http_500_is_a_transport_error_that_may_be_tried_again() {
    let portal = Fake::serving(|_| ("500 Internal Server Error", "boom".to_owned())).await;
    let error = portal
        .client(with_datastore())
        .status_show()
        .await
        .expect_err("a server error");
    assert!(matches!(error, CkanError::Http(_)), "{error:?}");
    assert!(error.is_transient(), "a 500 may clear: {error:?}");
}

#[tokio::test]
async fn datastore_calls_are_refused_without_the_datastore_and_make_no_request() {
    let portal = Fake::answering(comma_table()).await;
    let client = portal.client(Capabilities::default());
    let search = client
        .datastore_search("r", 10, 0)
        .await
        .expect_err("no DataStore");
    let query = client
        .datastore_query("r", &DatastoreQuery::new(10))
        .await
        .expect_err("no DataStore");
    for error in [search, query] {
        assert!(
            matches!(&error, CkanError::Unsupported { capability, .. } if *capability == "datastore_search"),
            "{error:?}"
        );
    }
    assert!(
        portal.requests().is_empty(),
        "a refused call must not reach the portal"
    );
}

#[tokio::test]
async fn dcat_pages_are_refused_without_the_interface_and_clamped_to_page_one_with_it() {
    let without = Fake::answering(serde_json::json!([])).await;
    let error = without
        .client(Capabilities::default())
        .dcat_page(1)
        .await
        .expect_err("no dcat interface");
    assert!(
        matches!(&error, CkanError::Unsupported { capability, .. } if capability.contains("dcat")),
        "{error:?}"
    );
    assert!(without.requests().is_empty());

    let with = Fake::answering(serde_json::json!([{ "title": "a" }, { "title": "b" }])).await;
    let client = with.client(Capabilities {
        dcat_bulk: true,
        ..Capabilities::default()
    });
    let page = client
        .dcat_page(0)
        .await
        .expect("page zero is read as page one");
    assert_eq!(page.len(), 2);
    client.dcat_page(7).await.expect("page seven");
    let requests = with.requests();
    assert!(
        requests[0].starts_with("GET /dcat.json?page=1 "),
        "{requests:?}"
    );
    assert!(
        requests[1].starts_with("GET /dcat.json?page=7 "),
        "{requests:?}"
    );
}

#[tokio::test]
async fn a_column_name_containing_a_comma_is_projected_locally_and_never_sent_in_fields() {
    let portal = Fake::answering(comma_table()).await;
    let client = portal.client(with_datastore());
    let query = DatastoreQuery::new(10).fields([
        "gov_name_f".to_owned(),
        "musees,sites et monuments".to_owned(),
    ]);
    let page = client
        .datastore_query("815055b3-d334-467e-b51d-c08f0d4a905c", &query)
        .await
        .expect("the projection is done here");

    let ids: Vec<&str> = page.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["gov_name_f", "musees,sites et monuments"]);
    assert_eq!(page.records.len(), 2);
    for record in &page.records {
        let mut keys: Vec<&str> = record.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["gov_name_f", "musees,sites et monuments"]);
    }
    // Nulls survive the projection as nulls, not as empty strings or absent keys.
    assert_eq!(
        page.records[1].get("musees,sites et monuments"),
        Some(&serde_json::Value::Null)
    );
    let requests = portal.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(
        !requests[0].contains("fields="),
        "the comma name was sent to CKAN, which re-splits it: {}",
        requests[0]
    );
    assert!(
        requests[0].contains("resource_id=815055b3"),
        "{}",
        requests[0]
    );
}

#[tokio::test]
async fn a_projected_column_the_resource_lacks_is_refused_as_ckan_refuses_it() {
    let portal = Fake::answering(comma_table()).await;
    let query = DatastoreQuery::new(10)
        .fields(["musees,sites et monuments".to_owned(), "absente".to_owned()]);
    let error = portal
        .client(with_datastore())
        .datastore_query("r", &query)
        .await
        .expect_err("a column that is not there");
    match error {
        CkanError::Api {
            action,
            message,
            error_type,
            ..
        } => {
            assert_eq!(action, "datastore_search");
            assert_eq!(error_type.as_deref(), Some("Validation Error"));
            assert!(message.contains("absente"), "{message}");
            assert!(
                message.contains("this resource has:") && message.contains("gov_name_f"),
                "the refusal names what the resource has: {message}"
            );
        }
        other => panic!("expected the CKAN-shaped refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn distinct_cannot_be_combined_with_a_comma_named_column() {
    let portal = Fake::answering(comma_table()).await;
    let query = DatastoreQuery::new(10)
        .fields(["musees,sites et monuments".to_owned()])
        .distinct();
    let error = portal
        .client(with_datastore())
        .datastore_query("r", &query)
        .await
        .expect_err("distinct would answer a narrower question");
    assert!(
        matches!(&error, CkanError::Unsupported { capability, .. } if *capability != "datastore_search"),
        "a distinct refusal has its own capability name, not the generic one: {error:?}"
    );
    assert!(portal.requests().is_empty(), "refused before any request");
}

#[tokio::test]
async fn a_plain_projection_is_sent_to_the_portal_as_fields() {
    let portal = Fake::answering(comma_table()).await;
    let query = DatastoreQuery::new(10).fields(["gov_name_f".to_owned(), "Visites".to_owned()]);
    portal
        .client(with_datastore())
        .datastore_query("r", &query)
        .await
        .expect("answered");
    let requests = portal.requests();
    assert!(
        requests[0].contains("fields=gov_name_f%2CVisites"),
        "{}",
        requests[0]
    );
}

#[tokio::test]
async fn null_values_in_records_reach_the_caller_as_null() {
    let portal = Fake::answering(comma_table()).await;
    let page = portal
        .client(with_datastore())
        .datastore_search("r", 10, 0)
        .await
        .expect("answered");
    assert_eq!(page.total, Some(2));
    assert_eq!(
        page.records[1].get("Visites"),
        Some(&serde_json::Value::Null)
    );
    assert_eq!(
        page.records[0].get("Visites"),
        Some(&serde_json::json!(1200))
    );
}

#[tokio::test]
async fn capabilities_are_read_from_a_status_show_served_by_the_portal() {
    for (label, body, version) in [
        (
            "openculture, recorded 2.5.3 (legacy)",
            include_str!("../../../fixtures/ckan/openculture/status_show.json"),
            "2.5.3",
        ),
        (
            "openculture, hand-built current 2.11.7",
            include_str!("../../../fixtures/ckan/openculture/status_show_2_11_7_handbuilt.json"),
            "2.11.7",
        ),
    ] {
        let served: serde_json::Value = serde_json::from_str(body).expect("fixture");
        // `status_show` returns the `result` member, so it is served in an envelope.
        let portal = Fake::answering(envelope(served["result"].clone())).await;
        let status: StatusShow = portal
            .client(Capabilities::default())
            .status_show()
            .await
            .expect(label);
        let capabilities = Capabilities::from_status(&status);
        assert_eq!(
            capabilities.ckan_version.as_deref(),
            Some(version),
            "{label}"
        );
        assert!(capabilities.supports_row_queries(), "{label}");
        assert!(capabilities.supports_bulk_export(), "{label}");
        assert!(portal.requests()[0].contains("/status_show"), "{label}");
    }
}

/// A malformed filter is refused by the client itself: the fake portal records no
/// request at all (#214).
#[tokio::test]
async fn a_malformed_filter_makes_no_request() {
    let portal = Fake::answering(envelope(serde_json::json!({}))).await;
    let client = portal.client(with_datastore());

    let error = client
        .package_search(&tn_ckan_client::SearchQuery::default().filter("a:b) OR (c:d"))
        .await
        .expect_err("unbalanced");
    assert!(
        matches!(error, CkanError::InvalidArgument { .. }),
        "{error:?}"
    );

    assert!(portal.requests().is_empty(), "{:?}", portal.requests());
}

#[tokio::test]
async fn an_id_that_is_not_a_name_or_uuid_is_refused_without_a_request() {
    let portal = Fake::answering(serde_json::json!({ "success": true, "result": {} })).await;
    let client = portal.client(with_datastore());
    for bad in ["", "../status_show", "a/b", "a?id=1", "A B", "x%2Fy"] {
        let error = client.package_show(bad).await.expect_err("refused");
        assert!(
            matches!(error, CkanError::InvalidArgument { .. }),
            "`{bad}`: {error:?}"
        );
    }
    // A resource id is a UUID only; a dataset slug is not one.
    for bad in [
        "",
        "../x",
        "referentiel-national-d-arret",
        "7940df8b-7f90-4b59-83e4",
    ] {
        let error = client.resource_show(bad).await.expect_err("refused");
        assert!(
            matches!(error, CkanError::InvalidArgument { .. }),
            "`{bad}`: {error:?}"
        );
    }
    assert!(portal.requests().is_empty(), "no request was made");
}
