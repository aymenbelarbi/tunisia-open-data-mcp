//! The tools of one portal, counted: how many upstream requests one call makes (#362).
//!
//! Each tool of `tn-opendata-mcp` that is not a fan-out is called once against a loopback
//! portal that counts what it is asked, on a cold cache, and the count must equal the line
//! in `tests/conformance/golden/request-ceilings.txt`. The fan-outs are counted in
//! `tests/request_ceilings.rs`, which can drive them to their worst case.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::*;
use crate::server::tests::{answering_portal, loopback_client_unpaced};

const RESOURCE: &str = "11111111-1111-4111-8111-111111111111";
const PACKAGE: &str = "22222222-2222-4222-8222-222222222222";
const FILE: &str = "https://data.example.invalid/mesures.csv";

fn ceiling(tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some("tn-opendata-mcp") && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for {tool}"))
}

fn ok(result: serde_json::Value) -> String {
    serde_json::json!({ "success": true, "result": result }).to_string()
}

/// A loopback portal that answers like CKAN for one dataset, one resource and a table.
async fn counted(format: &str) -> (String, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let format = format.to_owned();
    let base = answering_portal(move |line| {
        let action = line
            .split_whitespace()
            .nth(1)
            .and_then(|t| t.split('?').next())
            .and_then(|p| p.rsplit('/').next())
            .unwrap_or_default()
            .to_owned();
        log.lock().unwrap().push(action.clone());
        match action.as_str() {
            "package_search" => {
                include_str!("../../../../fixtures/ckan/data-gov-tn/package_search_rows1.json")
                    .to_owned()
            }
            "group_list" => {
                include_str!("../../../../fixtures/ckan/data-gov-tn/group_list.json").to_owned()
            }
            "organization_list" => ok(serde_json::json!(["dgacta", "avfa"])),
            "package_show" => ok(serde_json::json!({
                "id": PACKAGE, "name": "mesures", "title": "Mesures",
                "resources": [{ "id": RESOURCE, "format": format, "url": FILE,
                                "datastore_active": true }],
            })),
            "resource_show" => ok(serde_json::json!({
                "id": RESOURCE, "package_id": PACKAGE, "name": "mesures", "format": format,
                "url": FILE, "datastore_active": true,
            })),
            _ => ok(serde_json::json!({
                "fields": [{ "id": "_id", "type": "int" }, { "id": "a", "type": "text" }],
                "records": [{ "_id": 1, "a": "x" }],
                "total": 1,
            })),
        }
    })
    .await;
    (base, seen)
}

async fn server_over(base: &str, portals: &[PortalId]) -> CkanMcpServer {
    let clients: BTreeMap<_, _> = portals
        .iter()
        .map(|id| {
            (
                *id,
                loopback_client_unpaced(
                    base,
                    tn_ckan_client::Capabilities {
                        datastore: true,
                        ..tn_ckan_client::Capabilities::default()
                    },
                ),
            )
        })
        .collect();
    let registry = PortalRegistry::from_clients(clients);
    crate::registry::tests::settle(&registry).await;
    CkanMcpServer::new("test", Arc::new(registry))
}

fn count(seen: &Arc<Mutex<Vec<String>>>) -> usize {
    seen.lock().unwrap().len()
}

async fn one_portal(format: &str) -> (CkanMcpServer, Arc<Mutex<Vec<String>>>) {
    let (base, seen) = counted(format).await;
    let server = server_over(&base, &[PortalId::DataGovTn]).await;
    // Whatever the registry asked while settling is not the call's.
    seen.lock().unwrap().clear();
    (server, seen)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tools_that_read_one_thing_make_the_requests_the_table_states() {
    let (server, seen) = one_portal("CSV").await;

    server.list_portals().await.expect("portals");
    assert_eq!(count(&seen), ceiling("list_portals"), "list_portals");

    server
        .list_themes(Parameters(PortalArgs { portal: None }))
        .await
        .expect("themes");
    assert_eq!(count(&seen), ceiling("list_themes"), "list_themes");
    seen.lock().unwrap().clear();

    server
        .list_organizations(Parameters(PortalArgs { portal: None }))
        .await
        .expect("organisations");
    assert_eq!(count(&seen), ceiling("list_organizations"));
    seen.lock().unwrap().clear();

    // A format asks the portal which spellings it holds, then searches.
    let search = catalog::SearchArgs {
        query: Some("eau".to_owned()),
        format: Some("CSV".to_owned()),
        ..Default::default()
    };
    let _ = server.search_tunisian_open_data(Parameters(search)).await;
    assert_eq!(count(&seen), ceiling("search_tunisian_open_data"));
    seen.lock().unwrap().clear();

    server
        .get_dataset_metadata(Parameters(DatasetArgs {
            portal: None,
            dataset: PACKAGE.to_owned(),
        }))
        .await
        .expect("metadata");
    assert_eq!(count(&seen), ceiling("get_dataset_metadata"));
    seen.lock().unwrap().clear();

    server
        .get_resource_schema(Parameters(ResourceArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
        }))
        .await
        .expect("schema");
    assert_eq!(count(&seen), ceiling("get_resource_schema"));
    seen.lock().unwrap().clear();

    server
        .query_tabular_dataset(Parameters(rows::QueryArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            filters: None,
            query: None,
            fields: None,
            sort: None,
            limit: None,
            offset: None,
        }))
        .await
        .expect("rows");
    assert_eq!(count(&seen), ceiling("query_tabular_dataset"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reading_a_file_costs_the_resource_the_package_and_one_download() {
    // The download itself is served from the process (`serve_canned`); the portal sees the
    // two documents that describe the file, and the file host sees one GET.
    let (server, seen) = one_portal("CSV").await;
    server.downloads.serve_canned(
        FILE,
        include_bytes!("../../../../fixtures/csv/agridata_sample.csv").to_vec(),
    );
    server
        .read_tabular_resource(Parameters(rows::ReadArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            limit: None,
            offset: None,
            sheet: None,
        }))
        .await
        .expect("rows");
    let downloads = 1;
    assert_eq!(
        count(&seen) + downloads,
        ceiling("read_tabular_resource"),
        "{:?}",
        seen.lock().unwrap()
    );
    seen.lock().unwrap().clear();

    let (server, seen) = one_portal("PDF").await;
    server.downloads.serve_canned(
        FILE,
        include_bytes!("../../../../fixtures/pdf/rapport_minimal_2026-12-18.pdf").to_vec(),
    );
    server
        .read_pdf_resource(Parameters(rows::PdfArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            pages: None,
            from_page: None,
        }))
        .await
        .expect("pages");
    assert_eq!(
        count(&seen) + downloads,
        ceiling("read_pdf_resource"),
        "{:?}",
        seen.lock().unwrap()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fetch_reads_a_dataset_in_one_request_and_a_file_in_the_most_it_states() {
    let (server, seen) = one_portal("CSV").await;
    server.downloads.serve_canned(
        FILE,
        include_bytes!("../../../../fixtures/csv/agridata_sample.csv").to_vec(),
    );
    let id = |kind: tn_mcp_common::DocumentKind, key: &str| {
        tn_mcp_common::DocumentId::new("data-gov-tn", kind, key)
            .expect("an id")
            .to_string()
    };
    let dataset = server
        .fetch(Parameters(DeepFetchArgs {
            id: id(tn_mcp_common::DocumentKind::Dataset, PACKAGE),
        }))
        .await;
    assert!(dataset.is_ok(), "{:?}", dataset.err());
    assert_eq!(count(&seen), 1);
    seen.lock().unwrap().clear();

    let file = server
        .fetch(Parameters(DeepFetchArgs {
            id: id(tn_mcp_common::DocumentKind::Resource, RESOURCE),
        }))
        .await;
    assert!(file.is_ok(), "{:?}", file.err());
    let downloads = 1;
    assert_eq!(
        count(&seen) + downloads,
        ceiling("fetch"),
        "{:?}",
        seen.lock().unwrap()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_asks_each_portal_once() {
    let (base, seen) = counted("CSV").await;
    let server = server_over(&base, &PortalId::ALL).await;
    seen.lock().unwrap().clear();
    server
        .search(Parameters(DeepSearchArgs {
            query: "eau".to_owned(),
        }))
        .await
        .expect("hits");
    assert_eq!(count(&seen), ceiling("search"));
    assert_eq!(count(&seen), PortalId::ALL.len());
}
