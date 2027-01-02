//! `search` and `fetch` return the same facts as the typed tools they sit beside (#217).
//!
//! Six servers declare the generic pair for clients that can call nothing else. The pair is a
//! second door to what the typed tools already read, and nothing compared the two: a change to
//! the window or the matching rule of one side could not fail a test. These cases ask both
//! sides the same question of one offline fixture, served from a local socket, and compare the
//! facts: which datasets, under which ids and titles, with which counts, in which language,
//! and what each side asked the portal for.
//!
//! # What is compared, per server
//!
//! | Server | Generic | Typed | Facts compared |
//! |---|---|---|---|
//! | `tn-opendata-mcp` | `search` | `search_tunisian_open_data` | dataset ids, titles, page links, terms, the window asked of the portal, and that a short answer says how many matched |
//! | `tn-opendata-mcp` | `fetch` | `get_dataset_metadata` | title, page link, terms, every resource's name and format, the harvested-copy caveat |
//! | `tn-interieur-mcp` | `search` | `search_interior_datasets` | slugs for a French and for an Arabic query, the Arabic title, the page link, the count |
//! | `tn-environnement-mcp` | `search` | `list_environment_inventories` | agencies, links |
//! | `tn-ins-mcp` | `search` / `fetch` | `list_ins_cubes` / `describe_ins_cube` | cube ids and names, dimensions |
//! | `tn-geo-mcp` | `search` / `fetch` | `find_administrative_areas` | the units a name finds, their codes and names, and the units inside the one fetched |
//!
//! # Divergences that stay, and why
//!
//! Each is asserted below, so it cannot change unnoticed, and listed in
//! `docs/04-ops-reference/TOOL-REFERENCE.md` (§ `search` and `fetch`, the generic pair):
//!
//! - **Window.** `search` asks each portal for the default window (ten datasets) and cannot
//!   page; the typed tool takes `limit` and `offset`. `search` says so when a portal held more
//!   (`truncated` caveat, with the counts), which the typed tool states as `total_matched`.
//! - **No window on the interior and environment servers' `search`.** It returns every match; the
//!   typed interior tool returns 25 by default and says `matched`.
//! - **INS `search` reads cubes only.** The typed `search_ins_indicators` searches the indicator
//!   dictionary, a different corpus (2.3 MB); the comparison is with `list_ins_cubes`.
//! - **The geography `search` stops at 50 units** and says so; `find_administrative_areas` pages.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use serde_json::{Value, json};

use common::{fixture, loopback_http, serve_routes, serve_routes_logged};

async fn call<S>(server: S, calls: Vec<(&str, Value)>) -> Vec<Value>
where
    S: rmcp::ServerHandler + Send + 'static,
{
    let client = common::connect(server, ProtocolVersion::V_2025_06_18).await;
    let mut answers = Vec::new();
    for (tool, arguments) in calls {
        let mut request = CallToolRequestParams::new(tool.to_owned());
        if let Value::Object(map) = arguments {
            request = request.with_arguments(map);
        }
        let result = client.call_tool(request).await.expect("answered");
        assert_ne!(result.is_error, Some(true), "{tool} failed: {result:?}");
        answers.push(result.structured_content.expect("structured content"));
    }
    let _ = client.cancel().await;
    answers
}

fn strings<'a>(items: &'a [Value], key: &str) -> Vec<&'a str> {
    items
        .iter()
        .map(|i| i.get(key).and_then(Value::as_str).unwrap_or_default())
        .collect()
}

fn array<'a>(value: &'a Value, pointer: &str) -> &'a [Value] {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("no list at {pointer} in {value}"))
}

// ------------------------------------------------------------------------------ CKAN

fn ckan_server(address: &str) -> tn_ckan_server::CkanMcpServer {
    let http = loopback_http(address);
    let mut config =
        tn_ckan_client::CkanClientConfig::new(&format!("http://{address}")).expect("base URL");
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

fn ckan_routes() -> Vec<(&'static str, String, &'static str)> {
    vec![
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
    ]
}

/// The window of the request line `package_search` was asked with (`rows=N`).
fn rows_asked(log: &[String]) -> Vec<u32> {
    log.iter()
        .filter(|line| line.contains("package_search"))
        .filter_map(|line| {
            let at = line.find("rows=")? + "rows=".len();
            line.get(at..)?
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_and_the_typed_catalogue_search_return_the_same_datasets() {
    let (address, log) = serve_routes_logged(ckan_routes());
    let answers = call(
        ckan_server(&address),
        vec![
            ("search", json!({ "query": "climat" })),
            (
                "search_tunisian_open_data",
                json!({ "query": "climat", "portal": "data-gov-tn" }),
            ),
            (
                "search_tunisian_open_data",
                json!({ "query": "climat", "portal": "data-gov-tn", "limit": 50 }),
            ),
        ],
    )
    .await;
    let (generic, typed, typed_wide) = (&answers[0], &answers[1], &answers[2]);

    let hits = array(generic, "/results");
    let datasets = array(typed, "/data/datasets");
    assert!(!hits.is_empty(), "the fixture holds a dataset: {generic}");

    // The same datasets, under the portal-qualified form of the same ids, with the same
    // titles and the same page links.
    let generic_ids: Vec<String> = strings(hits, "id")
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let typed_ids: Vec<String> = strings(datasets, "id")
        .iter()
        .map(|id| format!("data-gov-tn:dataset:{id}"))
        .collect();
    assert_eq!(
        generic_ids, typed_ids,
        "search and the typed search name different datasets"
    );
    assert_eq!(strings(hits, "title"), strings(datasets, "title"));
    assert_eq!(
        strings(hits, "url"),
        strings(datasets, "page_url"),
        "the two doors cite different pages"
    );
    for (hit, dataset) in hits.iter().zip(datasets) {
        assert_eq!(
            hit["terms"], dataset["terms"],
            "terms differ for {}",
            hit["id"]
        );
        assert_eq!(hit["portal"], dataset["portal"]);
    }

    // The window. `search` asks for the typed tool's default and cannot ask for more; the
    // typed tool asked for 50 sends 50. A change to either default fails here.
    let asked = rows_asked(&log.lock().unwrap());
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(
        asked.first(),
        asked.get(1),
        "`search` and the typed search ask the portal for different windows by default: {asked:?}"
    );
    assert_eq!(asked.get(2), Some(&50), "{asked:?}");

    // A short answer says how many matched, on both sides, and the figures agree.
    let total = typed["data"]["total_matched"]
        .as_u64()
        .expect("total_matched");
    let returned = typed["data"]["returned"].as_u64().expect("returned");
    assert!(
        total > returned,
        "the fixture holds more matches than it returns"
    );
    let truncated: Vec<&Value> = array(generic, "/caveats")
        .iter()
        .filter(|c| c["tag"] == "truncated")
        .collect();
    assert_eq!(
        truncated.len(),
        1,
        "a short `search` answer does not say it is short: {generic}"
    );
    let detail = truncated[0]["detail"].as_str().unwrap_or_default();
    assert!(
        detail.contains(&format!("{total} matching datasets"))
            && detail.contains(&format!("{returned} are returned")),
        "`search` states other counts than the typed tool's {total} and {returned}: {detail}"
    );
    assert!(typed["data"]["next_offset"].is_number());
    assert_eq!(
        typed_wide["data"]["total_matched"],
        typed["data"]["total_matched"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_search_with_no_answering_portal_is_an_error_not_an_empty_list() {
    // The other half of the window: a portal that did not answer is named, never dropped.
    let address = serve_routes::<String>(Vec::new());
    let client = common::connect(ckan_server(&address), ProtocolVersion::V_2025_06_18).await;
    let result = client
        .call_tool(
            CallToolRequestParams::new("search".to_owned())
                .with_arguments(json!({ "query": "climat" }).as_object().cloned().unwrap()),
        )
        .await
        .expect("answered");
    assert_eq!(result.is_error, Some(true), "{result:?}");
    let _ = client.cancel().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fetch_of_a_dataset_and_get_dataset_metadata_state_the_same_facts() {
    let address = serve_routes(ckan_routes());
    let id = "987a03fc-e505-4e8a-acd2-5de181daa2d3";
    let answers = call(
        ckan_server(&address),
        vec![
            (
                "fetch",
                json!({ "id": format!("data-gov-tn:dataset:{id}") }),
            ),
            (
                "get_dataset_metadata",
                json!({ "dataset": id, "portal": "data-gov-tn" }),
            ),
        ],
    )
    .await;
    let (document, typed) = (&answers[0], &answers[1]);
    let data = &typed["data"];
    let text = document["text"].as_str().expect("text");

    assert_eq!(document["title"], data["title"]);
    assert_eq!(
        document["url"], data["page_url"],
        "the two doors cite different pages"
    );
    assert_eq!(
        document["metadata"]["terms"], typed["source"]["terms"],
        "the two doors state different terms"
    );

    // Every resource the typed tool lists is in the document, by name and by format.
    for resource in array(typed, "/data/resources") {
        let name = resource["name"].as_str().expect("resource name");
        let format = resource["format"].as_str().expect("resource format");
        assert!(
            text.contains(&format!("{name} ({format})")),
            "`fetch` does not list resource `{name}` ({format}): {text}"
        );
    }
    assert_eq!(
        text.matches("\n- ").count(),
        array(typed, "/data/resources").len(),
        "`fetch` lists a different number of resources"
    );

    // The harvested-copy caveat is said by both, once the typed tool says it.
    let said = |caveats: &[Value]| {
        caveats.iter().any(|c| {
            c.as_str()
                .is_some_and(|c| c.contains("national catalog's copy"))
        })
    };
    let typed_caveats: Vec<Value> = array(typed, "/warnings").to_vec();
    assert!(said(&typed_caveats), "{typed}");
    assert!(
        said(array(document, "/metadata/caveats")),
        "`fetch` omits the harvested-copy caveat the typed tool states: {document}"
    );
}

// ------------------------------------------------------------------------ interior ministry

fn interior_server(address: &str) -> tn_html_crawl::InterieurMcpServer {
    tn_html_crawl::InterieurMcpServer::over(tn_html_crawl::InterieurClient::over(
        loopback_http(address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    ))
}

fn interior_routes() -> Vec<(&'static str, String, &'static str)> {
    let page = |name: &str| {
        std::fs::read_to_string(
            tn_conformance::root()
                .join("crates/tn-html-crawl/fixtures")
                .join(name),
        )
        .expect("fixture")
    };
    vec![
        (
            "/ar/datas/index",
            page("interieur-listing-ar-2026-12-11.html"),
            "text/html; charset=utf-8",
        ),
        (
            "/fr/datas/index",
            page("interieur-listing-2026-08-15.html"),
            "text/html; charset=utf-8",
        ),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_interior_search_and_the_typed_search_match_the_same_datasets_in_both_languages() {
    let address = serve_routes(interior_routes());
    // French and Arabic queries for the same reports: "accès" / "النفاذ".
    let answers = call(
        interior_server(&address),
        vec![
            ("search", json!({ "query": "accès" })),
            (
                "search_interior_datasets",
                json!({ "query": "accès", "limit": 200 }),
            ),
            ("search", json!({ "query": "النفاذ" })),
            (
                "search_interior_datasets",
                json!({ "query": "النفاذ", "limit": 200 }),
            ),
            ("search_interior_datasets", json!({ "query": "accès" })),
        ],
    )
    .await;

    for (generic, typed, language) in [
        (&answers[0], &answers[1], "French"),
        (&answers[2], &answers[3], "Arabic"),
    ] {
        let hits = array(generic, "/results");
        let datasets = array(typed, "/data/datasets");
        assert!(
            !hits.is_empty(),
            "the {language} query matches nothing: {generic}"
        );
        let generic_slugs: Vec<&str> = strings(hits, "id")
            .into_iter()
            .map(|id| id.rsplit(':').next().unwrap_or_default())
            .collect();
        assert_eq!(
            generic_slugs,
            strings(datasets, "slug"),
            "the {language} query finds different datasets through `search` and the typed search"
        );
        assert_eq!(strings(hits, "title"), strings(datasets, "title"));
        assert_eq!(
            typed["data"]["matched"].as_u64(),
            Some(hits.len() as u64),
            "the {language} count the typed tool states is not what `search` returns"
        );
        for (hit, dataset) in hits.iter().zip(datasets) {
            let page = hit["url"].as_str().unwrap_or_default();
            assert!(
                page.ends_with(dataset["slug"].as_str().unwrap_or("?")),
                "{page} does not name {}",
                dataset["slug"]
            );
        }
    }

    // The Arabic query is answered with the Arabic title on both sides: the language note.
    for (hit, dataset) in array(&answers[2], "/results")
        .iter()
        .zip(array(&answers[3], "/data/datasets"))
    {
        let arabic = dataset["title_ar"]
            .as_str()
            .expect("the typed answer carries `title_ar`");
        assert!(
            hit["text"].as_str().unwrap_or_default().contains(arabic),
            "`search` leaves out the Arabic title `{arabic}` the typed tool gives"
        );
    }

    // The window: the typed default is 25 and says how many matched; `search` has none, so
    // the typed tool's count is what `search` returns whole.
    let default = &answers[4];
    let matched = default["data"]["matched"].as_u64().expect("matched");
    assert_eq!(
        default["data"]["returned"].as_u64(),
        Some(matched.min(25)),
        "the typed default window is no longer 25"
    );
    assert_eq!(
        Some(matched),
        Some(array(&answers[0], "/results").len() as u64)
    );
}

// --------------------------------------------------------------------- environment ministry

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_environment_search_and_the_listing_name_the_same_inventories() {
    let address = serve_routes(vec![(
        "open-data",
        fixture("html/environnement_open_data.html"),
        "text/html; charset=utf-8",
    )]);
    let server =
        tn_html_crawl::EnvironnementMcpServer::over(tn_html_crawl::EnvironnementClient::over(
            loopback_http(&address),
            url::Url::parse(&format!("http://{address}/open-data")).expect("url"),
        ));
    let answers = call(
        server,
        vec![
            ("search", json!({ "query": "" })),
            ("list_environment_inventories", json!({})),
        ],
    )
    .await;
    let hits = array(&answers[0], "/results");
    let listed = array(&answers[1], "/data/workbooks");
    assert_eq!(
        hits.len(),
        listed.len(),
        "{} against {}",
        hits.len(),
        listed.len()
    );
    assert_eq!(
        answers[1]["data"]["count"].as_u64(),
        Some(hits.len() as u64),
        "the typed count is not what `search` returns"
    );
    let generic: BTreeSet<&str> = strings(hits, "url").into_iter().collect();
    let typed: BTreeSet<&str> = strings(listed, "url").into_iter().collect();
    assert_eq!(generic, typed, "the two doors link to different workbooks");
}

// ------------------------------------------------------------------------- finance ministry

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_publications_search_and_fetch_agree_with_the_list_and_the_table() {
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
            "depenses",
            recorded("page-depenses-2026-12-28.html"),
            "text/html; charset=utf-8",
        ),
        (
            "service%20de%20la%20dette",
            recorded("service-dette-2026-07-31.xls"),
            "application/vnd.ms-excel",
        ),
    ]);
    let client = tn_publications::PublisherClient::over(
        tn_publications::Publisher::Finances,
        loopback_http(&address),
        url::Url::parse(&format!("http://{address}/")).expect("url"),
    );
    let answers = call(
        tn_publications::PublicationsMcpServer::over([client]),
        vec![
            ("search", json!({ "query": "" })),
            ("list_publications", json!({})),
            ("fetch", json!({ "id": "finances:sheet:debt-service" })),
            (
                "read_publication_table",
                json!({ "publication": "finances/debt-service" }),
            ),
        ],
    )
    .await;
    let hits = array(&answers[0], "/results");
    let listed = array(&answers[1], "/data/publications");
    let generic: BTreeSet<&str> = strings(hits, "url").into_iter().collect();
    let typed: BTreeSet<&str> = strings(listed, "page").into_iter().collect();
    assert_eq!(generic, typed, "the two doors link to different pages");
    // A report is found table by table, and those of energy and rain also whole: the rest of them is
    // text.
    let named: Vec<String> = listed
        .iter()
        .flat_map(|publication| {
            let id = publication["publication"].as_str().expect("an id");
            let id = id.replacen('/', ":sheet:", 1);
            let whole = id.starts_with("energiemines:") || id.ends_with(":daily-rainfall");
            match publication["tables"].as_array() {
                Some(tables) if !tables.is_empty() => tables
                    .iter()
                    .map(|table| format!("{id}_{}", table["table"].as_str().expect("a table")))
                    .chain(whole.then(|| id.clone()))
                    .collect(),
                _ => vec![id],
            }
        })
        .collect();
    assert_eq!(
        strings(hits, "id"),
        named,
        "the two doors name different series"
    );

    // Every figure and every label of the typed table is in the fetched text, and it says
    // the same source and the same first year.
    let text = answers[2]["text"].as_str().expect("text");
    let table = &answers[3]["data"];
    for row in table["rows"].as_array().expect("rows") {
        assert!(
            text.contains(row["label"].as_str().expect("label")),
            "{row}"
        );
        for (key, value) in row["values"].as_object().expect("values") {
            // The document writes 5825 where JSON writes 5825.0.
            let written = value
                .as_f64()
                .map_or_else(|| "empty".to_owned(), |number| number.to_string());
            assert!(
                text.contains(&format!("{key}: {written}")),
                "{key} of {row}"
            );
        }
    }
    assert_eq!(answers[2]["url"], answers[3]["source"]["url"]);
}

// ------------------------------------------------------------------------------- geography

/// The code at the end of each id of a list of hits.
fn codes_of_hits(answer: &Value) -> Vec<String> {
    strings(array(answer, "/results"), "id")
        .into_iter()
        .map(|id| id.strip_prefix("ins:area:").expect("an area id").to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_geography_search_and_fetch_agree_with_the_typed_tool() {
    let answers = call(
        tn_geo_server::GeoMcpServer::new(),
        vec![
            ("search", json!({ "query": "سوسة جوهرة" })),
            (
                "find_administrative_areas",
                json!({ "query": "سوسة جوهرة" }),
            ),
            ("search", json!({ "query": "Ennour" })),
            ("find_administrative_areas", json!({ "query": "Ennour" })),
            ("fetch", json!({ "id": "ins:area:3154" })),
            (
                "find_administrative_areas",
                json!({ "within": "3154", "limit": 200 }),
            ),
            ("search", json!({ "query": "el" })),
            ("find_administrative_areas", json!({ "query": "el" })),
        ],
    )
    .await;

    for pair in [0, 2] {
        let (generic, typed) = (&answers[pair], &answers[pair + 1]);
        let areas = array(typed, "/data/areas");
        assert_eq!(codes_of_hits(generic), strings(areas, "code"));
        for (hit, area) in array(generic, "/results").iter().zip(areas) {
            let title = hit["title"].as_str().expect("a title");
            for key in ["name_fr", "name_ar"] {
                assert!(
                    title.contains(area[key].as_str().expect("a name")),
                    "{title}"
                );
            }
        }
    }

    // What `fetch` says of a delegation: itself, and every sector that the typed tool lists in it.
    let text = answers[4]["text"].as_str().expect("text");
    let inside = array(&answers[5], "/data/areas");
    assert!(!inside.is_empty());
    for sector in inside {
        for key in ["code", "name_fr"] {
            let value = sector[key].as_str().expect("text");
            assert!(text.contains(value), "`{value}` is not in the document");
        }
    }

    // More units than the pair can show: it stops at 50 and says how many there were.
    let matched = answers[7]["data"]["matched"].as_u64().expect("a count");
    assert!(matched > 50, "{matched} units match `el`");
    assert_eq!(codes_of_hits(&answers[6]).len(), 50);
    let said = answers[6]["caveats"].to_string();
    assert!(said.contains(&matched.to_string()), "{said}");
}

// ------------------------------------------------------------------------------------- INS

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_ins_search_and_fetch_agree_with_the_cube_listing_and_description() {
    let address = serve_routes(vec![(
        "GetStructure",
        fixture("ins/get_structure.xml"),
        "text/xml",
    )]);
    let server = tn_ins_client::InsMcpServer::over(
        tn_ins_client::InsClient::over(
            loopback_http(&address),
            url::Url::parse(&format!("http://{address}/")).expect("url"),
        ),
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let answers = call(
        server,
        vec![
            ("search", json!({ "query": "" })),
            ("list_ins_cubes", json!({})),
            ("fetch", json!({ "id": "ins:cube:C_NSO" })),
            ("describe_ins_cube", json!({ "cube": "C_NSO" })),
        ],
    )
    .await;
    let hits = array(&answers[0], "/results");
    let cubes = array(&answers[1], "/data/cubes");
    assert_eq!(hits.len(), cubes.len());
    let generic: Vec<String> = strings(hits, "id")
        .iter()
        .map(|id| id.rsplit(':').next().unwrap_or_default().to_owned())
        .collect();
    let typed: Vec<String> = strings(cubes, "id")
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(generic, typed, "the two doors list different cubes");
    assert_eq!(strings(hits, "title"), strings(cubes, "name"));

    // The cube's dimensions are in the fetched document, as the description lists them.
    let text = answers[2]["text"].as_str().expect("text");
    assert_eq!(
        answers[2]["title"], answers[3]["data"]["name"],
        "{}",
        answers[3]
    );
    for dimension in array(&answers[3], "/data/dimensions") {
        let id = dimension["id"].as_str().expect("dimension id");
        assert!(
            text.contains(id),
            "`fetch` leaves out dimension `{id}`: {text}"
        );
    }
}
