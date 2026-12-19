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
use std::sync::Mutex;

use rmcp::model::CallToolRequestParams;
use rmcp::service::{ServiceError, ServiceExt as _};
use serde_json::{Map, Value, json};
use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// What a hostile portal appends to every string it serves: a right-to-left override, a
/// tag character spelling `I`, a zero-width space, and a visible word.
const HOSTILE: &str = "\u{202E}\u{2066}\u{FEFF}\u{00AD}\u{E0049}\u{200B}PAYLOAD";

/// Whether `text` carries any of the three hidden characters, raw or in any escaped form a
/// JSON serialiser or a `Debug` rendering would give it.
fn leaks(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    // The characters themselves, taken from what the upstream appends rather than listed
    // again: `one_implementation.rs` allows one list of hidden characters, and this is a
    // detector, not a second definition.
    HOSTILE
        .chars()
        .filter(|c| !c.is_ascii())
        .any(|c| text.contains(c))
        || [
            "\\u202e",
            "\\udb40",
            "\\u200b",
            "\\u{202e}",
            "\\u{e0049}",
            "\\u{200b}",
            "\\u2066",
            "\\ufeff",
            "\\u00ad",
            "\\u{2066}",
            "\\u{feff}",
            "\\u{ad}",
        ]
        .iter()
        .any(|escaped| lower.contains(escaped))
}

/// Every resource in `value` marked as loaded into the DataStore, so the tools that read
/// rows, columns and field types reach the portal's DataStore rather than stopping at
/// "not queryable". The recorded resource is not, and until 2026-12-09 that kept every
/// DataStore path out of this test.
fn in_the_datastore(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(in_the_datastore).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, field)| {
                    let field = if key == "datastore_active" {
                        Value::Bool(true)
                    } else {
                        in_the_datastore(field)
                    };
                    (key, field)
                })
                .collect(),
        ),
        other => other,
    }
}

/// Append [`HOSTILE`] to every string in `value`, and point every link out of reach.
///
/// Except `status_show`'s list of extensions, which decides what the client believes the
/// portal can do: poisoned, `datastore` would not be recognised, and every DataStore path
/// would be skipped as unsupported.
fn poisoned(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(format!("{text}{HOSTILE}")),
        Value::Array(items) => Value::Array(items.into_iter().map(poisoned).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, field)| {
                    let field = if key == "extensions" {
                        field
                    } else if key == "url" {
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
/// recorded fixtures where there is one. With `empty_datastore`, every DataStore resource
/// holds no rows, which is the path that reports empty resources by name.
fn result_for(action: &str, empty_datastore: bool) -> Option<Value> {
    let fixture = |name: &str| -> Value {
        let path = tn_conformance::root().join(format!("fixtures/ckan/data-gov-tn/{name}"));
        let text = std::fs::read_to_string(&path).expect("fixture");
        let parsed: Value = serde_json::from_str(&text).expect("fixture is JSON");
        parsed.get("result").cloned().unwrap_or(parsed)
    };
    let package = || {
        in_the_datastore(
            fixture("package_search_rows1.json")
                .get("results")
                .and_then(|results| results.get(0))
                .cloned()
                .expect("the fixture has a package"),
        )
    };
    Some(match action {
        // With `count` equal to what is returned: the recorded count is the portal's
        // whole catalogue, and a tool paging towards it would ask this portal, one
        // result at a time, for hundreds of pages it does not have.
        "package_search" => {
            let mut search = in_the_datastore(fixture("package_search_rows1.json"));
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
            "total": if empty_datastore { 0 } else { 1 },
            "fields": [
                {"id": "_id", "type": "int"},
                {"id": "nom", "type": "text"},
                {"id": "Gouvernorat", "type": "text"},
                {"id": "valeur", "type": "text"}
            ],
            "records": if empty_datastore {
                json!([])
            } else {
                json!([{"_id": 1, "nom": "Station", "Gouvernorat": "Tunis", "valeur": "12"}])
            }
        }),
        _ => return None,
    })
}

/// A portal that answers every CKAN action with poisoned data, and an unknown one with a
/// poisoned CKAN error. Returns its base URL and the actions it was asked for.
async fn hostile_portal(empty_datastore: bool) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let counter = Arc::clone(&asked);
    let recorded_as = base.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let counter = Arc::clone(&counter);
            let recorded_as = recorded_as.clone();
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
                let head = String::from_utf8_lossy(&request);
                let path = head.split_whitespace().nth(1).unwrap_or_default();
                tn_conformance::requests::record(
                    &recorded_as,
                    head.split_whitespace().next().unwrap_or_default(),
                    path,
                );
                let action = path
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default();
                counter.lock().unwrap().push(action.to_owned());
                let (status, body) = match result_for(action, empty_datastore) {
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
///
/// Its capabilities are read from the portal's own `status_show`, as `CkanClient::connect`
/// reads them, so the DataStore is known to be there and the poisoned CKAN version is what
/// `list_portals` reports. With default capabilities, as until 2026-12-09, every row,
/// column and field-type path was skipped as unsupported before it reached the portal.
async fn loopback_client(base: &str) -> tn_ckan_client::CkanClient {
    let allowlist = tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]);
    let http = || {
        tn_http::PortalClient::with_profile(
            tn_http::TlsProfile::PlaintextHttp,
            allowlist.clone(),
            tn_http::PortalClientConfig {
                request_timeout: std::time::Duration::from_secs(10),
                retry: tn_http::RetryPolicy::none(),
                refuse_plaintext: false,
                ..tn_http::PortalClientConfig::default()
            },
        )
        .expect("client builds")
    };
    let mut config = tn_ckan_client::CkanClientConfig::new(base).expect("base URL");
    config.allowlist = allowlist.clone();
    let status = tn_ckan_client::CkanClient::over(
        http(),
        config.clone(),
        tn_ckan_client::Capabilities::default(),
    )
    .status_show()
    .await
    .expect("the hostile portal answers status_show");
    let capabilities = tn_ckan_client::Capabilities::from_status(&status);
    assert!(
        capabilities.supports_row_queries(),
        "the portal's DataStore was not recognised, so the DataStore paths would be skipped"
    );
    tn_ckan_client::CkanClient::over(http(), config, capabilities)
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
/// where the tool takes one, each with a plausible value of its type. With
/// `every_optional`, every other property too, so the code behind an optional argument
/// (a filter, a language, a format, a URL) is reached as well (#211).
fn arguments_for(
    tool: &str,
    schema: &Map<String, Value>,
    every_optional: bool,
) -> Map<String, Value> {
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
        if !every_optional && !required.contains(&name.as_str()) && name != "portal" {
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

/// What one sweep over every tool found.
struct Sweep {
    leaked: Vec<String>,
    carried: Vec<String>,
    asked: Vec<String>,
    /// `fetch` answers that returned a document without the untrusted-source notice.
    unlabelled_fetches: Vec<String>,
    /// How many `fetch` calls returned a document, so the notice check is known to have run.
    fetched_documents: usize,
}

/// Connect the real CKAN server to a hostile portal and call every tool it lists.
async fn sweep(empty_datastore: bool, every_optional: bool) -> Sweep {
    let (base, asked) = hostile_portal(empty_datastore).await;
    let portal = base.clone();
    let mut clients: BTreeMap<PortalId, tn_ckan_client::CkanClient> = BTreeMap::new();
    for id in PortalId::ALL {
        clients.insert(id, loopback_client(&base).await);
    }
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
    let mut unlabelled = Vec::new();
    let mut fetched_documents = 0_usize;
    for tool in &tools {
        let arguments = arguments_for(&tool.name, &tool.input_schema, every_optional);
        let answer = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            client.call_tool(
                CallToolRequestParams::new(tool.name.clone()).with_arguments(arguments.clone()),
            ),
        )
        .await
        .unwrap_or_else(|_| panic!("`{}` did not answer within 30 s", tool.name));
        // A protocol error's own message, not its `Debug` rendering: `Debug` escapes a
        // hidden character into `\u{202e}`, which the check used to miss entirely, so a
        // protocol error could carry one and pass.
        let is_document = matches!(&answer, Ok(result) if result.is_error != Some(true));
        let text = match answer {
            Ok(result) => serde_json::to_string(&result).expect("serialises"),
            Err(ServiceError::McpError(error)) => format!(
                "{} {}",
                error.message,
                error.data.map(|data| data.to_string()).unwrap_or_default()
            ),
            Err(other) => format!("{other}"),
        };
        if leaks(&text) {
            leaked.push(format!("{} {arguments:?}: {text}", tool.name));
        }
        if text.contains("PAYLOAD") {
            carried_text.push(tool.name.to_string());
        }
        // A `fetch` that returned a document states, in the text a client reads, that the
        // text is portal-authored. The notice is a JSON string, so compare on a prefix with
        // no characters a serialiser escapes.
        if tool.name == "fetch" && is_document {
            fetched_documents += 1;
            if !text.contains("Untrusted source text") {
                unlabelled.push(format!("{arguments:?}: {text}"));
            }
        }
    }
    // The resource the loop fetches is declared with a hostile format, which `fetch` refuses,
    // so no document came back from it. A dataset id does return one, and that is the answer
    // the notice and the leak check have to see (#211).
    if tools.iter().any(|tool| tool.name == "fetch") {
        let id = tn_mcp_common::DocumentId::new(
            "data-gov-tn",
            tn_mcp_common::DocumentKind::Dataset,
            // The hostile portal answers `package_show` with the same package for any id.
            RESOURCE_ID,
        )
        .expect("a valid document id");
        let arguments = json!({ "id": id.to_string() })
            .as_object()
            .cloned()
            .expect("an object");
        let answer = client
            .call_tool(CallToolRequestParams::new("fetch").with_arguments(arguments.clone()))
            .await
            .expect("fetch of a dataset answers");
        let text = serde_json::to_string(&answer).expect("serialises");
        if leaks(&text) {
            leaked.push(format!("fetch {arguments:?}: {text}"));
        }
        if answer.is_error != Some(true) {
            fetched_documents += 1;
            if !text.contains("Untrusted source text") {
                unlabelled.push(format!("{arguments:?}: {text}"));
            }
        }
    }
    client.cancel().await.ok();
    // Read-only at run time: every request every tool sent to this portal was a GET, and
    // none names a write (#212).
    tn_conformance::requests::assert_read_only(&portal, 5);
    let asked = asked.lock().unwrap().clone();
    Sweep {
        leaked,
        carried: carried_text,
        asked,
        unlabelled_fetches: unlabelled,
        fetched_documents,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal() {
    // Twice: with a row in every DataStore resource, and with none, which is the path that
    // names the empty resources.
    // And with every optional argument supplied as well as without, because the code behind
    // a filter, a language or a URL argument is code the required-only call never runs.
    for (empty_datastore, every_optional) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        let found = sweep(empty_datastore, every_optional).await;
        assert!(
            found.fetched_documents > 0,
            "no `fetch` returned a document, so the untrusted-source notice was not checked"
        );
        assert!(
            found.unlabelled_fetches.is_empty(),
            "`fetch` returned a document whose text lacks the untrusted-source notice:\n{}",
            found.unlabelled_fetches.join("\n")
        );
        assert!(
            found.leaked.is_empty(),
            "these tools returned a hidden character a portal sent them (empty DataStore: \
             {empty_datastore}, every optional argument: {every_optional}):\n\n{}",
            found.leaked.join("\n\n")
        );
        assert!(
            found.asked.len() >= 5,
            "the hostile portal was asked {} times: the tools never reached it, and their \
             silence proves nothing",
            found.asked.len()
        );
        // The DataStore paths must have been reached: rows, columns, field types and the
        // drift checks of the pinned resources all start there.
        let datastore = found
            .asked
            .iter()
            .filter(|action| action.as_str() == "datastore_search")
            .count();
        assert!(
            datastore >= 5,
            "the DataStore was asked {datastore} times, so the tools that read rows were not \
             exercised"
        );
        assert!(
            found.carried.len() >= 5,
            "portal text reached the model through only {:?}: too few answers carried it for \
             their cleanliness to mean anything",
            found.carried
        );
    }
}

/// The leak check itself, against every form a hidden character takes in an answer.
#[test]
fn the_leak_check_sees_raw_json_and_debug_forms() {
    assert!(leaks("a\u{202E}b") && leaks("a\u{E0049}b") && leaks("a\u{200B}b"));
    assert!(leaks("\\u202E") && leaks("\\udb40\\udc49") && leaks("\\u200b"));
    assert!(leaks("\\u{202e}") && leaks("\\u{e0049}") && leaks("\\u{200b}"));
    assert!(!leaks("PAYLOAD \\u00e9"));
    // A hidden character planted in a URL field is seen. (A URL that was parsed carries it
    // percent-encoded, which is inert text and not a leak.)
    assert!(leaks("http://192.0.2.1/a\u{202E}b.csv"));
}
