//! No tool returns a hidden character a hostile portal sent it (SEC-10, CODE-25).
//!
//! # Why a behaviour, and not a grep
//!
//! `sanitisation.rs` passes a tool if the module that assembles its result mentions
//! `Sanitiser`. One mention covers every tool in the file, and `fetch` carried a
//! `clean.text("")` whose only effect was to be found by that grep. A tool could stop
//! cleaning what it returns and the guard would not notice; error messages and links, which
//! are not result assemblers, were outside it altogether, and reached the model raw.
//!
//! So this serves a portal whose every string ends with a right-to-left override and a
//! Unicode tag character, connects the real CKAN server to it over loopback, calls **every
//! tool the server lists** with arguments built from its own input schema, and reads every
//! byte that comes back — results, tool errors and protocol errors alike. None may carry
//! either character. New tools are covered without being named.
//!
//! # And that it is not passing by accident
//!
//! A test of absence passes when nothing arrives at all. So the portal must have been asked,
//! and the word that follows the hidden characters must reach the model in at least one
//! answer: the portal's text came through, cleaned.
//!
//! # Nothing leaves the machine
//!
//! Every `url` the portal serves points at an address outside the download allowlist, so a
//! tool that would download a resource is refused before any request is made.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rmcp::model::CallToolRequestParams;
use rmcp::service::ServiceExt as _;
use serde_json::{Map, Value, json};
use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// What a hostile portal appends to every string it serves: a right-to-left override, a
/// tag character spelling `I`, and a visible word.
const HOSTILE: &str = "\u{202E}\u{E0049}PAYLOAD";

/// Append [`HOSTILE`] to every string in `value`, and point every link out of reach.
fn poisoned(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(format!("{text}{HOSTILE}")),
        Value::Array(items) => Value::Array(items.into_iter().map(poisoned).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, field)| {
                    let field = if key == "url" {
                        // TEST-NET-1: never routed, and not in the download allowlist.
                        Value::String(format!("http://192.0.2.1/resource.csv{HOSTILE}"))
                    } else {
                        poisoned(field)
                    };
                    (key, field)
                })
                .collect(),
        ),
        other => other,
    }
}

/// The `result` a real CKAN portal would give for `action`, from this repository's
/// recorded fixtures where there is one.
fn result_for(action: &str) -> Option<Value> {
    let fixture = |name: &str| -> Value {
        let path = tn_conformance::root().join(format!("fixtures/ckan/data-gov-tn/{name}"));
        let text = std::fs::read_to_string(&path).expect("fixture");
        let parsed: Value = serde_json::from_str(&text).expect("fixture is JSON");
        parsed.get("result").cloned().unwrap_or(parsed)
    };
    let package = || {
        fixture("package_search_rows1.json")
            .get("results")
            .and_then(|results| results.get(0))
            .cloned()
            .expect("the fixture has a package")
    };
    Some(match action {
        // With `count` equal to what is returned: the recorded count is the portal's
        // whole catalogue, and a tool paging towards it would ask this portal, one
        // result at a time, for hundreds of pages it does not have.
        "package_search" => {
            let mut search = fixture("package_search_rows1.json");
            let returned = search
                .get("results")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            if let Some(fields) = search.as_object_mut() {
                fields.insert("count".to_owned(), json!(returned));
            }
            search
        }
        "package_show" => package(),
        "resource_show" => package()
            .get("resources")
            .and_then(|resources| resources.get(0))
            .cloned()
            .expect("the package has a resource"),
        "group_list" => fixture("group_list.json"),
        "status_show" => fixture("status_show.json"),
        "organization_list" => json!([{
            "name": "ministere",
            "title": "Ministère",
            "description": "Un ministère",
            "package_count": 3
        }]),
        "datastore_search" => json!({
            "total": 1,
            "fields": [
                {"id": "_id", "type": "int"},
                {"id": "nom", "type": "text"},
                {"id": "Gouvernorat", "type": "text"},
                {"id": "valeur", "type": "text"}
            ],
            "records": [
                {"_id": 1, "nom": "Station", "Gouvernorat": "Tunis", "valeur": "12"}
            ]
        }),
        _ => return None,
    })
}

/// A portal that answers every CKAN action with poisoned data, and an unknown one with a
/// poisoned CKAN error. Returns its base URL and a count of the requests it answered.
async fn hostile_portal() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&asked);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let counter = Arc::clone(&counter);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                // Headers, then as much body as they announce.
                loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(buffer.get(..read).unwrap_or_default());
                    let text = String::from_utf8_lossy(&request);
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                counter.fetch_add(1, Ordering::SeqCst);
                let head = String::from_utf8_lossy(&request);
                let path = head.split_whitespace().nth(1).unwrap_or_default();
                let action = path
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default();
                let (status, body) = match result_for(action) {
                    Some(result) => (
                        "200 OK",
                        json!({"success": true, "result": poisoned(result)}),
                    ),
                    None => (
                        "404 Not Found",
                        json!({
                            "success": false,
                            "error": poisoned(json!({
                                "__type": "Not Found Error",
                                "message": "Not found"
                            }))
                        }),
                    ),
                };
                let body = body.to_string();
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (base, asked)
}

/// A CKAN client for the loopback portal, with no retries: every answer is final.
fn loopback_client(base: &str) -> tn_ckan_client::CkanClient {
    let allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        allowlist.clone(),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(10),
            retry: tn_http::RetryPolicy::none(),
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let mut config = tn_ckan_client::CkanClientConfig::new(base).expect("base URL");
    config.allowlist = allowlist;
    tn_ckan_client::CkanClient::over(http, config, tn_ckan_client::Capabilities::default())
}

/// A resource id shaped like the portal's: the first resource in the recorded fixture.
const RESOURCE_ID: &str = "7940df8b-7f90-4b59-83e4-fa58b37c8a7b";

/// A plausible value for an identifier argument, by its name, so the call gets past
/// argument validation and reaches the portal. `None` for anything else.
fn identifier_for(tool: &str, name: &str) -> Option<Value> {
    if tool == "fetch" && name == "id" {
        let id = tn_mcp_common::DocumentId::new(
            "data-gov-tn",
            tn_mcp_common::DocumentKind::Resource,
            RESOURCE_ID,
        )
        .expect("a valid document id");
        return Some(json!(id.to_string()));
    }
    if name.contains("resource") {
        return Some(json!(RESOURCE_ID));
    }
    if name.contains("dataset") || name == "id" || name.contains("station") {
        return Some(json!("station-climatique-station-tunis"));
    }
    None
}

/// Arguments for a tool, from its input schema: every required property, plus `portal`
/// where the tool takes one, each with a plausible value of its type.
fn arguments_for(tool: &str, schema: &Map<String, Value>) -> Map<String, Value> {
    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut arguments = Map::new();
    for (name, property) in &properties {
        if !required.contains(&name.as_str()) && name != "portal" {
            continue;
        }
        let value = if let Some(id) = identifier_for(tool, name) {
            id
        } else if let Some(options) = property.get("enum").and_then(Value::as_array) {
            options
                .iter()
                .find(|option| option.as_str() == Some("data-gov-tn"))
                .or_else(|| options.first())
                .cloned()
                .unwrap_or(Value::Null)
        } else {
            let kind = match property.get("type") {
                Some(Value::String(kind)) => kind.clone(),
                Some(Value::Array(kinds)) => kinds
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|kind| *kind != "null")
                    .unwrap_or("string")
                    .to_owned(),
                _ => "string".to_owned(),
            };
            match kind.as_str() {
                "integer" | "number" => json!(1),
                "boolean" => json!(false),
                "array" => json!([]),
                "object" => json!({}),
                _ => json!("eau"),
            }
        };
        arguments.insert(name.clone(), value);
    }
    arguments
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal() {
    let (base, asked) = hostile_portal().await;
    let clients: BTreeMap<PortalId, tn_ckan_client::CkanClient> = PortalId::ALL
        .iter()
        .map(|id| (*id, loopback_client(&base)))
        .collect();
    let registry = Arc::new(PortalRegistry::from_clients(clients));
    for id in PortalId::ALL {
        registry.client(id).await.expect("the portal is available");
    }

    let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
    let server = CkanMcpServer::new("tn-opendata-mcp", registry);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let client = ().serve(client_io).await.expect("client handshake");
    let tools = client.list_all_tools().await.expect("tools/list");
    assert!(tools.len() >= 15, "only {} tools listed", tools.len());

    let mut leaked = Vec::new();
    let mut carried_text = Vec::new();
    for tool in &tools {
        let arguments = arguments_for(&tool.name, &tool.input_schema);
        let answer = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            client.call_tool(
                CallToolRequestParams::new(tool.name.clone()).with_arguments(arguments.clone()),
            ),
        )
        .await
        .unwrap_or_else(|_| panic!("`{}` did not answer within 30 s", tool.name));
        let text = match answer {
            Ok(result) => serde_json::to_string(&result).expect("serialises"),
            Err(error) => format!("{error:?}"),
        };
        if text.contains('\u{202E}')
            || text.contains('\u{E0049}')
            || text.to_ascii_lowercase().contains("\\u202e")
            || text.to_ascii_lowercase().contains("\\udb40")
        {
            leaked.push(format!("{} {arguments:?}: {text}", tool.name));
        }
        if text.contains("PAYLOAD") {
            carried_text.push(tool.name.to_string());
        }
    }

    assert!(
        leaked.is_empty(),
        "these tools returned a hidden character a portal sent them:\n\n{}",
        leaked.join("\n\n")
    );
    assert!(
        asked.load(Ordering::SeqCst) >= 5,
        "the hostile portal was asked {} times: the tools never reached it, and their \
         silence proves nothing",
        asked.load(Ordering::SeqCst)
    );
    assert!(
        carried_text.len() >= 5,
        "portal text reached the model through only {carried_text:?}: too few answers \
         carried it for their cleanliness to mean anything"
    );

    client.cancel().await.ok();
}
