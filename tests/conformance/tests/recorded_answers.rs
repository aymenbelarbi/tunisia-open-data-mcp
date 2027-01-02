//! One recorded answer per tool family, pinned whole (#201).
//!
//! `golden/tool-schemas/` pins what a tool *advertises*. This pins what it *says*: a fixed
//! request, the portal's recorded bytes served from a local socket, and the complete result
//! envelope that comes back through a real client — values, provenance, caveat wording and
//! warnings included. Rewording a caveat, renaming a warning or dropping a field the portal
//! sent now fails a named test instead of passing every other check.
//!
//! # The families
//!
//! A family is a server crate's way of reading a portal, which is what the caveats and
//! warnings are written per:
//!
//! | Family | Tool | Recorded bytes |
//! |---|---|---|
//! | CKAN catalogue search | `search_tunisian_open_data` | `fixtures/ckan/data-gov-tn/package_search_rows1.json` |
//! | CKAN dataset metadata | `get_dataset_metadata` | `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json` |
//! | Places with coordinates | `find_cultural_sites` | `fixtures/ckan/openculture/first_rows_2026-12-25.json` |
//! | INS statistics | `list_ins_cubes` | `fixtures/ins/get_structure.xml` |
//! | Environment ministry | `list_environment_inventories` | `fixtures/html/environnement_open_data.html` |
//! | Interior ministry | `search_interior_datasets` | `crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html` |
//! | Geography | `find_administrative_areas`, `find_containing_areas`, `list_geographic_layers` | the tables in `crates/tn-geo/data/`, which the program carries |
//! | Places and zones | `find_geographic_features` | `fixtures/geo/sousse-schools-1.json`, and the dated copy of the schools that the program carries |
//! | Grids | `read_grid_values` | `fixtures/geo/grid-parts` |
//! | Choice of a source | `find_geographic_sources`, once for each purpose | the tables of sources and indicators, which the program carries |
//! | Evidence | `get_geographic_evidence` | `fixtures/geo/use-case-parts` |
//!
//! # What is scrubbed
//!
//! Only what differs between runs by construction: the loopback address of the local portal
//! (written `MOCK`) and the clock (`retrieved_at` and the fields the envelope derives from it,
//! written `NOW`). Nothing else is touched, so a changed value is a failure.
//!
//! # Accepting a change
//!
//! On a mismatch the test writes what it saw under `target/` and prints the `cp` that
//! accepts it. The golden diff is read in review, as for the tool schemas; see
//! `docs/01-program/TESTING-STRATEGY.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;
#[path = "../../../crates/tn-geo-server/tests/grid_publishers/mod.rs"]
mod grid_publishers;
#[path = "../../../crates/tn-geo-server/tests/map_services/mod.rs"]
mod map_services;

use std::collections::BTreeMap;
use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use serde_json::{Value, json};

use common::{fixture, loopback_http, serve_routes};

/// Where the recorded answers live.
fn golden_dir() -> std::path::PathBuf {
    tn_conformance::root().join("tests/conformance/golden/recorded-answers")
}

/// Replace what differs between runs by construction, and nothing else.
fn scrub(value: &mut Value, address: &str) {
    match value {
        Value::String(text) => {
            if text.contains(address) {
                *text = text.replace(address, "MOCK");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| scrub(v, address)),
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key == "retrieved_at" && inner.is_string() {
                    *inner = json!("NOW");
                } else {
                    scrub(inner, address);
                }
            }
        }
        _ => {}
    }
}

/// Call `tool` with `arguments` on `server` and return the request and the whole answer.
async fn record<S>(server: S, address: &str, tool: &str, arguments: Value) -> Value
where
    S: rmcp::ServerHandler + Send + 'static,
{
    let client = common::connect(server, ProtocolVersion::V_2025_06_18).await;
    let mut request = CallToolRequestParams::new(tool.to_owned());
    if let Value::Object(map) = &arguments {
        request = request.with_arguments(map.clone());
    }
    let result = client
        .call_tool(request)
        .await
        .expect("the call is answered");
    let mut answer = json!({
        "request": { "tool": tool, "arguments": arguments },
        "is_error": result.is_error.unwrap_or(false),
        "result": result.structured_content.clone().unwrap_or(Value::Null),
    });
    scrub(&mut answer, address);
    let _ = client.cancel().await;
    answer
}

/// Compare `answer` with `golden/recorded-answers/<name>.json`, whole.
fn matches_golden(name: &str, answer: &Value) {
    let file = format!("{name}.json");
    let golden = std::fs::read_to_string(golden_dir().join(&file))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    if golden.as_ref() == Some(answer) {
        return;
    }
    let seen_dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("recorded-answers");
    std::fs::create_dir_all(&seen_dir).expect("target dir");
    let mut rendered = serde_json::to_string_pretty(answer).expect("renders");
    rendered.push('\n');
    std::fs::write(seen_dir.join(&file), rendered).expect("write what was seen");
    panic!(
        "\nThe recorded answer `{name}` changed. If deliberate — caveat and warning wording is \
         part of the contract, see COMPATIBILITY.md — read the diff against the golden file and \
         accept it with:\n  cp {} {}\n",
        seen_dir.join(&file).display(),
        golden_dir().join(&file).display(),
    );
}

fn ckan_server(address: &str) -> tn_ckan_server::CkanMcpServer {
    let http = loopback_http(address);
    let base = format!("http://{address}");
    let mut config = tn_ckan_client::CkanClientConfig::new(&base).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([address]);
    let client =
        tn_ckan_client::CkanClient::over(http, config, tn_ckan_client::Capabilities::default());
    let clients: BTreeMap<tn_ckan_server::PortalId, tn_ckan_client::CkanClient> =
        [(tn_ckan_server::PortalId::DataGovTn, client)]
            .into_iter()
            .collect();
    tn_ckan_server::CkanMcpServer::new(
        "tn-datagovtn-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::from_clients(clients)),
    )
}

fn ckan_portal() -> String {
    serve_routes(vec![
        (
            "package_search",
            fixture("ckan/data-gov-tn/package_search_rows1.json"),
            "application/json",
        ),
        (
            "package_show",
            fixture("ckan/data-gov-tn/package_show_harvested_2026-12-11.json"),
            "application/json",
        ),
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_catalogue_search_answer_is_pinned() {
    let address = ckan_portal();
    let answer = record(
        ckan_server(&address),
        &address,
        "search_tunisian_open_data",
        json!({ "query": "climat" }),
    )
    .await;
    matches_golden("ckan-search_tunisian_open_data", &answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_dataset_metadata_answer_is_pinned() {
    let address = ckan_portal();
    let answer = record(
        ckan_server(&address),
        &address,
        "get_dataset_metadata",
        json!({ "dataset": "987a03fc-e505-4e8a-acd2-5de181daa2d3" }),
    )
    .await;
    matches_golden("ckan-get_dataset_metadata", &answer);
}

/// Five tables of the culture portal, one recorded row each: decimal coordinates, degrees with
/// minutes and seconds, and a name given in Arabic only.
///
/// Scrubbed besides the address and the clock: the date the resource map was last checked, which
/// `scripts/stamp-resource-map.sh` moves, and the caveat on its age, which appears by the day the
/// test runs and is held by `an_answer_says_when_its_map_was_last_checked` in `places.rs`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_place_answer_is_pinned() {
    let recorded: Value =
        serde_json::from_str(&fixture("ckan/openculture/first_rows_2026-12-25.json"))
            .expect("the recorded rows");
    let routes = recorded["tables"]
        .as_object()
        .expect("tables")
        .iter()
        .map(|(id, table)| {
            let fields: Vec<Value> = table["columns"]
                .as_array()
                .expect("columns")
                .iter()
                .map(|name| json!({ "id": name, "type": "text" }))
                .collect();
            let page = json!({
                "success": true,
                "result": { "fields": fields, "records": [table["row"]], "total": 1 },
            });
            let id: &'static str = Box::leak(id.clone().into_boxed_str());
            (id, page.to_string(), "application/json")
        })
        .collect();
    let address = serve_routes(routes);
    let config = {
        let mut config =
            tn_ckan_client::CkanClientConfig::new(&format!("http://{address}")).expect("base URL");
        config.allowlist = tn_http::HostAllowlist::from_hosts([address.as_str()]);
        config
    };
    let client = tn_ckan_client::CkanClient::over(
        loopback_http(&address),
        config,
        tn_ckan_client::Capabilities {
            datastore: true,
            ..tn_ckan_client::Capabilities::default()
        },
    );
    let server = tn_ckan_server::CkanMcpServer::new(
        "tn-openculture-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::from_clients(
            [(tn_ckan_server::PortalId::Openculture, client)]
                .into_iter()
                .collect(),
        )),
    );
    let mut answer = record(
        server,
        &address,
        "find_cultural_sites",
        json!({ "near_latitude": 35.8256, "near_longitude": 10.6084, "within_km": 300 }),
    )
    .await;
    answer["result"]["data"]["map_validated_at"] = json!("STAMP");
    answer["result"]["caveats"]
        .as_array_mut()
        .expect("caveats")
        .retain(|caveat| {
            !caveat
                .to_string()
                .contains("last checked against the portal")
        });
    matches_golden("ckan-find_cultural_sites", &answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_ins_answer_is_pinned() {
    let address = serve_routes(vec![(
        "GetStructure",
        fixture("ins/get_structure.xml"),
        "text/xml",
    )]);
    let client = tn_ins_client::InsClient::over(
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    let server = tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let answer = record(server, &address, "list_ins_cubes", json!({})).await;
    matches_golden("ins-list_ins_cubes", &answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_environment_answer_is_pinned() {
    let address = serve_routes(vec![(
        "open-data",
        fixture("html/environnement_open_data.html"),
        "text/html; charset=utf-8",
    )]);
    let client = tn_html_crawl::EnvironnementClient::over(
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/open-data")).expect("url"),
    );
    let server = tn_html_crawl::EnvironnementMcpServer::over(client);
    let answer = record(server, &address, "list_environment_inventories", json!({})).await;
    matches_golden("environnement-list_environment_inventories", &answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_publications_answer_is_pinned() {
    let recorded = |name: &str| {
        std::fs::read(
            tn_conformance::root()
                .join("fixtures/publications/finances")
                .join(name),
        )
        .expect("fixture")
    };
    let address = serve_routes(vec![
        (
            "synthese",
            recorded("page-synthese-2026-12-28.html"),
            "text/html; charset=utf-8",
        ),
        (
            "indicateurs%20des",
            recorded("indicateurs-2026-09-01.xls"),
            "application/vnd.ms-excel",
        ),
    ]);
    let client = tn_publications::PublisherClient::over(
        tn_publications::Publisher::Finances,
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    let server = tn_publications::PublicationsMcpServer::over([client]);
    let answer = record(
        server,
        &address,
        "read_publication_table",
        json!({"publication": "finances/public-finance-indicators", "first_year": 2024}),
    )
    .await;
    matches_golden("publications-read_publication_table", &answer);
}

/// Page 2 of the finance law of 2027, in Arabic.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn read_publication_text() {
    let recorded = |name: &str| {
        std::fs::read(
            tn_conformance::root()
                .join("fixtures/publications/finances")
                .join(name),
        )
        .expect("fixture")
    };
    let address = serve_routes(vec![
        (
            "telechargement",
            recorded("laws-2026-12-28-page-0.html"),
            "text/html; charset=utf-8",
        ),
        (
            "LF2027",
            recorded("loi-2027-pages-1-4.pdf"),
            "application/pdf",
        ),
    ]);
    let client = tn_publications::PublisherClient::over(
        tn_publications::Publisher::Finances,
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    let server = tn_publications::PublicationsMcpServer::over([client]);
    let answer = record(
        server,
        &address,
        "read_publication_text",
        json!({"publication": "finances/finance-laws", "from_page": 2, "pages": 1}),
    )
    .await;
    matches_golden("publications-read_publication_text", &answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_interior_answer_is_pinned() {
    let page = std::fs::read_to_string(
        tn_conformance::root()
            .join("crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html"),
    )
    .expect("fixture");
    let address = serve_routes(vec![("GET", page, "text/html; charset=utf-8")]);
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let answer = record(server, &address, "search_interior_datasets", json!({})).await;
    matches_golden("interieur-search_interior_datasets", &answer);
}

/// What the geography program answers from its recorded tables alone: a delegation created after 2012, a point near several borders, and the list of layers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_geography_answers_are_pinned() {
    for (tool, arguments) in [
        (
            "find_administrative_areas",
            json!({ "query": "Ain Jeloula", "level": "delegation" }),
        ),
        (
            "find_containing_areas",
            json!({ "latitude": 36.8008, "longitude": 10.1865 }),
        ),
        ("list_geographic_layers", json!({})),
    ] {
        let server = tn_geo_server::GeoMcpServer::new();
        let answer = record(server, "no portal", tool, arguments).await;
        matches_golden(&format!("geo-{tool}"), &answer);
    }
}

/// A grid at a point, in two months of which the second is not published yet. The clock stands at
/// the day of the recording.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_answer_about_rain_is_pinned() {
    let publishers = grid_publishers::GridPublishers::start();
    let (server, _) = publishers.server();
    let arguments = json!({
        "layer": "rainfall",
        "latitude": 35.678,
        "longitude": 10.096,
        "from": "2026-11",
        "to": "2026-12"
    });
    let answer = record(server, "no portal", "read_grid_values", arguments).await;
    matches_golden("geo-read_grid_values", &answer);
}

/// The plan for a question of each purpose: the same subject where it can be, because what the
/// purpose changes is then the only difference.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_plans_are_pinned() {
    for (purpose, arguments) in [
        (
            "locate",
            json!({ "indicator": "school", "within": "Sousse Medina", "purpose": "locate" }),
        ),
        (
            "measure",
            json!({ "indicator": "rainfall", "within": "Sbikha", "from": "2026-11" }),
        ),
        (
            "compare",
            json!({
                "indicator": "elevation",
                "latitude": 36.806,
                "longitude": 10.181,
                "purpose": "compare"
            }),
        ),
        (
            "trend",
            json!({
                "indicator": "rainfall",
                "within": "Sbikha",
                "from": "2026-01",
                "to": "2026-11",
                "purpose": "trend"
            }),
        ),
        (
            "context",
            json!({
                "indicator": "rainfall",
                "within": "Sbikha",
                "from": "2026-11",
                "purpose": "context"
            }),
        ),
    ] {
        let (server, _) = grid_publishers::GridPublishers::start().server();
        let answer = record(server, "no portal", "find_geographic_sources", arguments).await;
        matches_golden(&format!("geo-find_geographic_sources-{purpose}"), &answer);
    }
}

/// The rain of a month in a delegation with what helps to understand it: the use case on
/// agriculture, whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_evidence_is_pinned() {
    let (server, _) = grid_publishers::GridPublishers::of_the_use_cases().server();
    let arguments = json!({
        "indicator": "rainfall",
        "within": "Sbikha",
        "from": "2026-11",
        "purpose": "context"
    });
    let answer = record(server, "no portal", "get_geographic_evidence", arguments).await;
    matches_golden("geo-get_geographic_evidence", &answer);
}

/// Two layers of one category: the city's map answers and the ministry's file does not, so the
/// dated copy stands in for it. Three features of the two, and what the answer says of each.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_recorded_answer_about_places_is_pinned() {
    let address = serve_routes(vec![(
        "C05_Equipements_publics",
        fixture("geo/sousse-schools-1.json"),
        "application/geo+json",
    )]);
    let server = tn_geo_server::GeoMcpServer::over(
        url::Url::parse(&format!("http://{address}/")).expect("url"),
        Arc::new(tn_cache::SystemClock),
    );
    let answer = record(
        server,
        &address,
        "find_geographic_features",
        json!({
            "category": "school",
            "near_latitude": 35.8256,
            "near_longitude": 10.6084,
            "within_km": 2,
            "limit": 3
        }),
    )
    .await;
    matches_golden("geo-find_geographic_features", &answer);
}
