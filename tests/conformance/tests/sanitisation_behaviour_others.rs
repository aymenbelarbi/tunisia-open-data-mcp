//! No tool of the INS, ministry or geography servers returns a hidden character a hostile
//! upstream sent it (SEC-10, M10's first exit criterion; #766).
//!
//! `sanitisation_behaviour.rs` does this for the CKAN server. These three servers read
//! different things — the INS portal's XML, the interior ministry's HTML, the environment
//! ministry's page and spreadsheets — and until 2026-12-09 nothing ran their tools against
//! an upstream at all without the network; the per-module check in `sanitisation.rs` was
//! the only guard, and it is lexical. Writing this test found six places where portal text
//! reached the model uncleaned: INS cube, dimension and indicator ids, the name of a
//! dimension the observations were split across (in a field and in a caveat), the interior
//! ministry's dataset slugs, and the governorate named in a count disagreement.
//!
//! # How
//!
//! Each server is built with its `over` constructor against a loopback upstream that
//! serves this repository's recorded fixtures with a right-to-left override, a Unicode tag
//! character and a zero-width space appended to every text node and to every attribute
//! that is not structure the parsers key on (a status, a numeric key, the ids the flow
//! needs). Every tool the server lists is called, with arguments built from its own input
//! schema and a few values that reach past argument validation, plus extra calls for the
//! paths a default argument does not reach. Every byte that comes back — results, tool
//! errors, protocol errors — is checked for the three characters, raw or escaped.
//!
//! # And that it is not passing by accident
//!
//! The upstream must have been asked for the requests that carry the deepest paths, and the
//! word that follows the hidden characters must reach the model in most tools' answers.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../../../crates/tn-geo-server/tests/map_services/mod.rs"]
mod map_services;

use std::collections::BTreeSet;
use std::io::{Read as _, Write as _};
use std::sync::{Arc, Mutex};

use rmcp::model::CallToolRequestParams;
use rmcp::service::{ServiceError, ServiceExt as _};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

/// What a hostile upstream appends: a right-to-left override, a tag character spelling
/// `I`, a zero-width space, and a visible word that shows the text came through.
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

/// Poison a document: append [`HOSTILE`] to every text node holding a letter, and to every
/// attribute value `attribute` chooses. Comments, declarations, scripts and styles are left
/// as they are.
fn poison_markup(
    src: &str,
    text_nodes: bool,
    attribute: &dyn Fn(&str, &str, &str) -> bool,
) -> String {
    let poison_text = |text: &str| -> String {
        if !text_nodes || !text.chars().any(char::is_alphabetic) {
            return text.to_owned();
        }
        let trimmed = text.trim_end();
        format!("{trimmed}{HOSTILE}{}", &text[trimmed.len()..])
    };
    let mut out = String::with_capacity(src.len() * 2);
    let mut rest = src;
    while let Some(open) = rest.find('<') {
        out.push_str(&poison_text(&rest[..open]));
        let after = &rest[open..];
        let (verbatim_until, element) = if after.starts_with("<!--") {
            (after.find("-->").map_or(after.len(), |end| end + 3), None)
        } else if after.starts_with("<?") || after.starts_with("<!") {
            (after.find('>').map_or(after.len(), |end| end + 1), None)
        } else {
            (tag_end(after), Some(tag_name(after)))
        };
        let tag = &after[..verbatim_until];
        rest = &after[verbatim_until..];
        let Some(element) = element else {
            out.push_str(tag);
            continue;
        };
        out.push_str(&poison_attributes(tag, &element, attribute));
        let lower = element.to_ascii_lowercase();
        // An opening script or style tag: its content is code, not text, up to the
        // closing tag. Not a closing one, which would swallow the page up to the next.
        if (lower == "script" || lower == "style") && !tag.starts_with("</") && !tag.ends_with("/>")
        {
            let close = format!("</{lower}");
            let stop = rest.to_ascii_lowercase().find(&close).unwrap_or(rest.len());
            out.push_str(&rest[..stop]);
            rest = &rest[stop..];
        }
    }
    out.push_str(&poison_text(rest));
    out
}

/// Where a tag starting at `<` ends, past its `>`, quotes respected.
fn tag_end(tag: &str) -> usize {
    let mut quote = None;
    for (at, c) in tag.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return at + 1,
            _ => {}
        }
    }
    tag.len()
}

/// The element name of a tag starting at `<`.
fn tag_name(tag: &str) -> String {
    tag.trim_start_matches(['<', '/'])
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '>' && *c != '/')
        .collect()
}

/// A tag with [`HOSTILE`] appended to the values `rule` chooses.
fn poison_attributes(tag: &str, element: &str, rule: &dyn Fn(&str, &str, &str) -> bool) -> String {
    let mut out = String::with_capacity(tag.len() * 2);
    let mut rest = tag;
    loop {
        let Some(eq) = rest.find('=') else {
            out.push_str(rest);
            return out;
        };
        let after_eq = &rest[eq + 1..];
        let Some(quote) = after_eq.chars().next().filter(|q| *q == '"' || *q == '\'') else {
            out.push_str(&rest[..=eq]);
            rest = after_eq;
            continue;
        };
        let name_start = rest[..eq]
            .rfind(char::is_whitespace)
            .map_or(0, |space| space + 1);
        let name = rest[name_start..eq].trim();
        let value_onward = &after_eq[1..];
        let close = value_onward.find(quote).unwrap_or(value_onward.len());
        let value = &value_onward[..close];
        out.push_str(&rest[..eq + 2]);
        out.push_str(value);
        if rule(element, name, value) {
            out.push_str(HOSTILE);
        }
        rest = &value_onward[close..];
    }
}

/// One request the upstream received.
struct Asked {
    method: String,
    path: String,
    body: String,
}

/// What the upstream answers: a status line, a content type and a body.
type Answer = (&'static str, &'static str, Vec<u8>);

/// A loopback upstream answering each request with `answer`. Returns its base URL and the
/// paths it was asked for.
async fn upstream(
    answer: impl Fn(&Asked) -> Answer + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    let answer = Arc::new(answer);
    let recorded_as = base.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let recorded_as = recorded_as.clone();
            let log = Arc::clone(&log);
            let answer = Arc::clone(&answer);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                let (head, body) = loop {
                    let Ok(read) = socket.read(&mut buffer).await else {
                        return;
                    };
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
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
                            break (text[..end].to_owned(), text[end + 4..].to_owned());
                        }
                    }
                };
                let mut words = head.split_whitespace();
                let asked = Asked {
                    method: words.next().unwrap_or_default().to_owned(),
                    path: words.next().unwrap_or_default().to_owned(),
                    body,
                };
                log.lock().unwrap().push(asked.path.clone());
                tn_conformance::requests::record(&recorded_as, &asked.method, &asked.path);
                let (status, content_type, body) = answer(&asked);
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    (base, asked)
}

/// A plaintext client permitted the loopback upstream's address and port, and nothing
/// else, that never retries: every answer is final.
fn loopback_http(base: &str) -> tn_http::PortalClient {
    tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]),
        tn_http::PortalClientConfig {
            request_timeout: std::time::Duration::from_secs(20),
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

/// Arguments from a tool's input schema: every required property, with the value
/// `chosen` gives its name or else a plausible value of its type. With `every_optional`,
/// every other property too, so the code behind an optional argument is reached as well
/// (#211, #212).
fn arguments_for(
    schema: &Map<String, Value>,
    every_optional: bool,
    chosen: &dyn Fn(&str) -> Option<Value>,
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
        if let Some(value) = chosen(name) {
            arguments.insert(name.clone(), value);
            continue;
        }
        if !every_optional && !required.contains(&name.as_str()) {
            continue;
        }
        let value = if let Some(first) = property
            .get("enum")
            .and_then(Value::as_array)
            .and_then(|options| options.first())
        {
            first.clone()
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

/// What calling every tool found.
struct Report {
    /// Calls whose answer carried a hidden character, with the answer.
    leaked: Vec<String>,
    /// Tools whose answer carried the upstream's text.
    carried: BTreeSet<String>,
    /// Every answer, by tool, for the assertions that need one.
    answers: Vec<(String, String)>,
}

/// Serve `server` in process, call every tool it lists with `chosen` arguments and then
/// every call in `extra`, and read every answer.
async fn call_every_tool<S: rmcp::ServerHandler>(
    server: S,
    chosen: &dyn Fn(&str, &str) -> Option<Value>,
    extra: Vec<(&str, Value)>,
    expected_tools: usize,
    every_optional: bool,
) -> Report {
    let (server_io, client_io) = tokio::io::duplex(4 * 1024 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let client = ().serve(client_io).await.expect("client handshake");
    let tools = client.list_all_tools().await.expect("tools/list");
    assert_eq!(
        tools.len(),
        expected_tools,
        "the server lists {} tools",
        tools.len()
    );

    let mut calls: Vec<(String, Map<String, Value>)> = tools
        .iter()
        .map(|tool| {
            let name = tool.name.to_string();
            let arguments = arguments_for(&tool.input_schema, every_optional, &|argument| {
                chosen(&name, argument)
            });
            (name, arguments)
        })
        .collect();
    for (tool, arguments) in extra {
        calls.push((
            tool.to_owned(),
            arguments
                .as_object()
                .cloned()
                .expect("extra arguments are an object"),
        ));
    }

    let mut report = Report {
        leaked: Vec::new(),
        carried: BTreeSet::new(),
        answers: Vec::new(),
    };
    for (tool, arguments) in calls {
        let answer = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            client.call_tool(
                CallToolRequestParams::new(tool.clone()).with_arguments(arguments.clone()),
            ),
        )
        .await
        .unwrap_or_else(|_| panic!("`{tool}` did not answer within 60 s"));
        // The raw message of a protocol error, not its `Debug` rendering: `Debug` escapes a
        // hidden character into `\u{202e}`, which a check for the character itself misses.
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
            report.leaked.push(format!("{tool} {arguments:?}: {text}"));
        }
        if text.contains("PAYLOAD") {
            report.carried.insert(tool.clone());
        }
        report.answers.push((tool, text));
    }
    client.cancel().await.ok();
    report
}

/// Every answer, cut short, for a failure message to show what came back.
fn shown(report: &Report) -> String {
    report
        .answers
        .iter()
        .map(|(tool, text)| format!("{tool}: {}", text.chars().take(600).collect::<String>()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn read_fixture(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join(path)).expect("fixture")
}

fn assert_no_leak(server: &str, report: &Report) {
    assert!(
        report.leaked.is_empty(),
        "{server}: these calls returned a hidden character the upstream sent:\n\n{}",
        report.leaked.join("\n\n")
    );
}

fn assert_clean(server: &str, report: &Report) {
    assert_no_leak(server, report);
    // Every `fetch` that returned a document starts its text with the untrusted-source
    // notice, and each of these servers returns at least one, so the check is not vacuous
    // (#211).
    let documents: Vec<&String> = report
        .answers
        .iter()
        .filter(|(tool, text)| tool == "fetch" && !text.contains("\"isError\":true"))
        .map(|(_, text)| text)
        .collect();
    assert!(
        !documents.is_empty(),
        "{server}: no `fetch` returned a document, so the notice was not checked:\n\n{}",
        shown(report)
    );
    for text in documents {
        assert!(
            text.contains("Untrusted source text"),
            "{server}: a fetched document lacks the untrusted-source notice: {text}"
        );
    }
}

// ---------------------------------------------------------------------------- INS

/// The ids the INS flow keys on, kept as recorded so the deep paths are reached: the
/// socio-economic cube and its three dimensions.
const INS_KEPT_IDS: &[&str] = &[
    "C_NSO",
    "UNITS",
    "RDS_DICT_INDICATORS_NSO",
    "RDS_DICT_REGIONS_NSO",
];

/// The indicator the observations are asked for, kept as recorded.
const INS_INDICATOR: &str = "27523489";

fn poison_ins(xml: &str) -> String {
    poison_markup(xml, true, &|element, name, value| match name {
        "Status" | "State" | "DimensionType" | "Period" | "Frequency" | "Key" => false,
        n if n.starts_with("xmlns") => false,
        "Id" => (element == "Source" || element == "Dimension") && !INS_KEPT_IDS.contains(&value),
        // Numeric keys left as they are: the series names its coordinates `0`, `1`, `11`,
        // and a poisoned element key matched none of them, so no label was ever looked up
        // and the hostile names never reached `coordinate_labels` (review TEST-03). Keys
        // with letters in them are still poisoned.
        "KEY" => value != INS_INDICATOR && value.chars().any(char::is_alphabetic),
        _ => element != "Set" && value.chars().any(char::is_alphabetic),
    })
}

/// The recorded series with its `UNITS` coordinate alternating between two elements, so
/// the observations are split across an unconstrained dimension and the server says so —
/// quoting that dimension's name, which the catalogue poisoned.
fn stratified_series() -> String {
    let recorded = read_fixture("fixtures/ins/getdata_series.xml");
    let mut out = String::new();
    for (index, piece) in recorded.split(" UNITS=\"1\"").enumerate() {
        if index > 0 {
            out.push_str(if index % 2 == 0 {
                " UNITS=\"2\""
            } else {
                " UNITS=\"1\""
            });
        }
        out.push_str(piece);
    }
    out
}

fn ins_answer(asked: &Asked) -> Answer {
    let xml = "text/xml; charset=utf-8";
    let operation = asked.path.rsplit('/').next().unwrap_or_default();
    let body = match operation {
        "GetStructure" => poison_ins(&read_fixture("fixtures/ins/get_structure.xml")),
        "GetDimensionElements" => {
            let file = if asked.body.contains("RDS_DICT_REGIONS_NSO") {
                "fixtures/ins/dimension_regions.xml"
            } else if asked.body.contains(">UNITS<") {
                "fixtures/ins/dimension_units.xml"
            } else {
                "fixtures/ins/dimension_indicators_sample.xml"
            };
            poison_ins(&read_fixture(file))
        }
        "GetData" => stratified_series(),
        "GetDataBorders" => read_fixture("fixtures/ins/getdataborders_range.xml"),
        _ => return ("404 Not Found", xml, Vec::new()),
    };
    assert_eq!(asked.method, "POST", "the INS API is POST only");
    ("200 OK", xml, body.into_bytes())
}

/// The same upstream with nothing poisoned and the recorded series as it was recorded.
fn ins_answer_recorded(asked: &Asked) -> Answer {
    let xml = "text/xml; charset=utf-8";
    let operation = asked.path.rsplit('/').next().unwrap_or_default();
    let body = match operation {
        "GetStructure" => read_fixture("fixtures/ins/get_structure.xml"),
        "GetDimensionElements" => read_fixture(if asked.body.contains("RDS_DICT_REGIONS_NSO") {
            "fixtures/ins/dimension_regions.xml"
        } else if asked.body.contains(">UNITS<") {
            "fixtures/ins/dimension_units.xml"
        } else {
            "fixtures/ins/dimension_indicators_sample.xml"
        }),
        "GetData" => read_fixture("fixtures/ins/getdata_series.xml"),
        "GetDataBorders" => read_fixture("fixtures/ins/getdataborders_range.xml"),
        _ => return ("404 Not Found", xml, Vec::new()),
    };
    ("200 OK", xml, body.into_bytes())
}

/// The second cube's id as the poisoned catalogue serves it: a caller passing it back
/// reaches `describe_ins_cube` with a cube whose id is forged.
fn second_cube_poisoned_id() -> String {
    let structure = read_fixture("fixtures/ins/get_structure.xml");
    let second = structure
        .split("<Source ")
        .nth(2)
        .and_then(|tag| tag.split("Id=\"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .expect("a second cube")
        .to_owned();
    assert!(!INS_KEPT_IDS.contains(&second.as_str()));
    format!("{second}{HOSTILE}")
}

/// An attribute in GetData that the cube does not declare costs no request: one label
/// lookup went out per distinct attribute name, so the response chose how many requests a
/// call made (review SEC-03).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_undeclared_attribute_in_the_data_asks_for_nothing() {
    use rmcp::handler::server::wrapper::Parameters;
    let lookups = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = Arc::clone(&lookups);
    let (base, _) = upstream(move |asked: &Asked| {
        let operation = asked.path.rsplit('/').next().unwrap_or_default();
        if operation == "GetDimensionElements" {
            seen.lock().unwrap().push(asked.body.clone());
        }
        if operation == "GetData" {
            let series = read_fixture("fixtures/ins/getdata_series.xml")
                .replace(" UNITS=\"1\"", " UNITS=\"1\" NOT_A_DIMENSION=\"1\"");
            return ("200 OK", "text/xml; charset=utf-8", series.into_bytes());
        }
        ins_answer_recorded(asked)
    })
    .await;
    let client =
        tn_ins_client::InsClient::over(loopback_http(&base), url::Url::parse(&base).expect("base"));
    let server = tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let answer = server
        .get_ins_observations(Parameters(
            serde_json::from_value(json!({"cube": "C_NSO", "indicators": [INS_INDICATOR]}))
                .expect("args"),
        ))
        .await
        .expect("the observations answer");
    assert!(answer.0.data.count > 0);
    let asked = lookups.lock().unwrap().clone();
    assert!(
        asked
            .iter()
            .any(|body| body.contains("RDS_DICT_REGIONS_NSO")),
        "no declared dimension was looked up, so this proves nothing: {asked:?}"
    );
    assert!(
        !asked.iter().any(|body| body.contains("NOT_A_DIMENSION")),
        "a label lookup went out for an attribute the cube does not declare"
    );
}

/// #253: `filters` takes dimension ids from the caller, so an id the cube does not declare
/// is refused by `Selection::validate_against` before any `GetData` request goes out; the
/// portal would otherwise drop the constraint and answer with the whole cube (29 MB).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unknown_dimension_id_in_filters_is_refused_before_getdata() {
    use rmcp::handler::server::wrapper::Parameters;
    let data_requests = Arc::new(Mutex::new(0_u32));
    let seen = Arc::clone(&data_requests);
    let (base, _) = upstream(move |asked: &Asked| {
        if asked.path.rsplit('/').next() == Some("GetData") {
            *seen.lock().unwrap() += 1;
        }
        ins_answer_recorded(asked)
    })
    .await;
    let client =
        tn_ins_client::InsClient::over(loopback_http(&base), url::Url::parse(&base).expect("base"));
    let server = tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let refused = server
        .get_ins_observations(Parameters(
            serde_json::from_value(json!({
                "cube": "C_NSO",
                "indicators": [INS_INDICATOR],
                "filters": {"RDS_DICT_NOT_A_DIMENSION": "1"}
            }))
            .expect("args"),
        ))
        .await;
    let Err(failure) = refused else {
        panic!("an unknown dimension id in `filters` was accepted");
    };
    let text = format!("{failure:?}");
    assert!(text.contains("RDS_DICT_NOT_A_DIMENSION"), "{text}");
    assert_eq!(
        *data_requests.lock().unwrap(),
        0,
        "a GetData request was sent for a refused selection"
    );
}

/// `get_ins_observations` through the server, offline (review TEST-02): the element names
/// reach `coordinate_labels`, `limit` and `offset` reach the pager, and following
/// `next_offset` returns each of the recorded fifteen values once. Only the pager itself was
/// tested, with labels supplied by hand, and INS refuses this network, so the live suite
/// could not stand in.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ins_observations_name_their_coordinates_and_page_through() {
    use rmcp::ServiceExt as _;
    let (base, _) = upstream(ins_answer_recorded).await;
    let client =
        tn_ins_client::InsClient::over(loopback_http(&base), url::Url::parse(&base).expect("base"));
    let server = tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(ours).await {
            let _ = running.waiting().await;
        }
    });
    let peer = ().serve(theirs).await.expect("handshake");
    let mut periods = Vec::new();
    let mut offset: Option<u64> = None;
    let mut calls = 0;
    loop {
        let mut arguments = json!({
            "cube": "C_NSO",
            "indicators": [INS_INDICATOR],
            "limit": 6,
        });
        if let Some(at) = offset {
            arguments["offset"] = json!(at);
        }
        let answer = peer
            .call_tool(
                rmcp::model::CallToolRequestParams::new("get_ins_observations")
                    .with_arguments(arguments.as_object().cloned().expect("an object")),
            )
            .await
            .expect("the call answers");
        assert_ne!(answer.is_error, Some(true), "{answer:?}");
        let data = answer.structured_content.expect("structured")["data"].clone();
        calls += 1;
        for line in data["series"].as_array().expect("series") {
            assert_eq!(
                line["coordinate_labels"]["RDS_DICT_REGIONS_NSO"], "Tunisie",
                "the region's name did not reach the series: {line}"
            );
            for point in line["points"].as_array().expect("points") {
                periods.push(point["period"].as_str().expect("a period").to_owned());
            }
        }
        match data["next_offset"].as_u64() {
            Some(next) => offset = Some(next),
            None => break,
        }
        assert!(calls < 10, "next_offset never ran out");
    }
    assert_eq!(calls, 3, "fifteen values at six a page");
    let expected: Vec<String> = (2000..2015).map(|y| y.to_string()).collect();
    assert_eq!(
        periods, expected,
        "a value was missed, repeated or out of order"
    );
    let _ = peer.cancel().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_ins_tool_returns_a_hidden_character_from_a_hostile_portal() {
    // Without the optional arguments, and with every one of them: the code behind a filter,
    // a range or a page is code the required-only call never runs (#211, #212).
    for every_optional in [false, true] {
        ins_sweep(every_optional).await;
    }
}

async fn ins_sweep(every_optional: bool) {
    let (base, asked) = upstream(ins_answer).await;
    let client =
        tn_ins_client::InsClient::over(loopback_http(&base), url::Url::parse(&base).expect("base"));
    let server = tn_ins_client::InsMcpServer::over(
        client,
        tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
    );
    let report = call_every_tool(
        server,
        &|tool, argument| match (tool, argument) {
            (_, "cube") => Some(json!("C_NSO")),
            (_, "indicators") => Some(json!([INS_INDICATOR])),
            ("fetch", "id") => Some(json!("ins:cube:C_NSO")),
            (_, "query") => Some(json!("eau")),
            // Optional: a range the recorded series covers, a page, and a bound.
            (_, "dimension") => Some(json!("RDS_DICT_INDICATORS_NSO")),
            (_, "from_year") => Some(json!("2000")),
            (_, "to_year") => Some(json!("2014")),
            (_, "limit") => Some(json!(5)),
            (_, "offset") => Some(json!(0)),
            (_, "frequency") => Some(json!("annual")),
            // `root` is the whole tree, so the search reads the poisoned elements; `true`
            // here would skip `GetData`.
            (_, "parent") => Some(json!("root")),
            (_, "availability_only") => Some(json!(false)),
            _ => None,
        },
        vec![(
            "describe_ins_cube",
            json!({"cube": second_cube_poisoned_id()}),
        )],
        6,
        every_optional,
    )
    .await;

    assert_clean("tn-ins-mcp", &report);
    tn_conformance::requests::assert_read_only(&base, 3);
    let paths = asked.lock().unwrap().clone();
    for operation in ["GetStructure", "GetDimensionElements", "GetData"] {
        assert!(
            paths.iter().any(|path| path.ends_with(operation)),
            "the upstream was never asked for {operation}: {paths:?}"
        );
    }
    // The stratification caveat is the path that quoted the dimension's name raw; it must
    // have been reached for its cleanliness to mean anything.
    assert!(
        report
            .answers
            .iter()
            .any(|(tool, text)| tool == "get_ins_observations" && text.contains("split across")),
        "the observations were not reported as split, so the caveat that quotes a \
         dimension's name was not exercised"
    );
    // The element names a series carries come from the poisoned dimension reads; an answer
    // with no `coordinate_labels` would mean that path was never reached (review TEST-03).
    assert!(
        report
            .answers
            .iter()
            .any(|(tool, text)| tool == "get_ins_observations"
                && text.contains("\"coordinate_labels\":{\"")),
        "no observation carried a coordinate label, so the poisoned element names were not \
         exercised"
    );
    // INS has no page per cube to cite, so the fetched document names the cube (TOOL-07).
    assert!(
        report.answers.iter().any(|(tool, text)| tool == "fetch"
            && text.contains("Cite as: National Institute of Statistics (INS), cube `C_NSO`")),
        "the fetched cube does not say how to cite it"
    );
    assert!(
        report.carried.len() >= 5,
        "the upstream's text reached only {:?}:\n\n{}",
        report.carried,
        shown(&report)
    );
}

// ---------------------------------------------------------------------- Environment

/// The recorded workbook with every shared string and sheet name poisoned, rebuilt as an
/// XLSX in memory.
fn poisoned_workbook() -> Vec<u8> {
    let recorded =
        std::fs::read(tn_conformance::root().join("fixtures/xlsx/inventaire_ANGED.xlsx"))
            .expect("fixture");
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(recorded)).expect("an xlsx is a zip");
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("entry");
        let name = entry.name().expect("an entry name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read entry");
        let bytes = match name.as_str() {
            "xl/sharedStrings.xml" => poison_markup(
                &String::from_utf8(bytes).expect("utf-8"),
                true,
                &|_, _, _| false,
            )
            .into_bytes(),
            "xl/workbook.xml" => poison_markup(
                &String::from_utf8(bytes).expect("utf-8"),
                false,
                &|element, name, _| element == "sheet" && name == "name",
            )
            .into_bytes(),
            _ => bytes,
        };
        writer.start_file(name, options).expect("start entry");
        writer.write_all(&bytes).expect("write entry");
    }
    writer.finish().expect("finish").into_inner()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_environment_tool_returns_a_hidden_character_from_a_hostile_site() {
    // Without the optional arguments, and with every one of them: the code behind a filter,
    // a range or a page is code the required-only call never runs (#211, #212).
    for every_optional in [false, true] {
        environment_sweep(every_optional).await;
    }
}

async fn environment_sweep(every_optional: bool) {
    // The page's own links carry a raw right-to-left override in the first one's file name: a hidden
    // character in a URL field, planted in the one place the scraped URLs come from (#335).
    let page = poison_markup(
        &read_fixture("fixtures/html/environnement_open_data.html")
            .replace("/inventaire_ME", "/\u{202E}inventaire_ME"),
        true,
        &|_, _, _| false,
    );
    let workbook = poisoned_workbook();
    let (base, asked) = upstream(move |asked| {
        if asked.path.ends_with(".xlsx") {
            (
                "200 OK",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                workbook.clone(),
            )
        } else {
            (
                "200 OK",
                "text/html; charset=utf-8",
                page.clone().into_bytes(),
            )
        }
    })
    .await;
    let client = tn_html_crawl::EnvironnementClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/open-data")).expect("page"),
    );
    let server = tn_html_crawl::EnvironnementMcpServer::over(client);
    let report = call_every_tool(
        server,
        &|tool, argument| match (tool, argument) {
            (_, "agency") => Some(json!("ANGED")),
            ("fetch", "id") => Some(json!("environnement:sheet:ANGED")),
            // An empty needle matches every workbook; no recorded label holds `eau`.
            (_, "query") => Some(json!("")),
            (_, "limit") => Some(json!(5)),
            (_, "offset") => Some(json!(0)),
            _ => None,
        },
        Vec::new(),
        4,
        every_optional,
    )
    .await;

    assert_clean("tn-environnement-mcp", &report);
    // The URL field came through, so the planted character was met and not merely dropped
    // with its link: parsed, it is percent-encoded text, inert and not a raw character.
    assert!(
        report.answers.iter().any(|(tool, text)| {
            tool == "list_environment_inventories" && text.contains("%E2%80%AEinventaire_ME")
        }),
        "no inventory link carried the planted character, so the URL fields were not exercised:\n\n{}",
        shown(&report)
    );
    tn_conformance::requests::assert_read_only(&base, 2);
    let paths = asked.lock().unwrap().clone();
    assert!(
        paths.iter().any(|path| path.ends_with(".xlsx")),
        "no workbook was downloaded: {paths:?}"
    );
    assert!(
        report.carried.len() >= 3,
        "the upstream's text reached only {:?}:\n\n{}",
        report.carried,
        shown(&report)
    );
}

// --------------------------------------------------------------------- Finance ministry

/// The recorded workbook of deficit and debt ratios as an `.xlsx`, with [`HOSTILE`] after
/// each text cell that `chosen` takes: its row and column, counted from 0, and its text.
///
/// The ministry's own files are `.xls`, which nothing here can write; the reader takes the
/// format from the link's extension and reads both into the same grid.
fn hostile_finances_workbook(chosen: &dyn Fn(usize, usize, &str) -> bool) -> Vec<u8> {
    use std::fmt::Write as _;
    let recorded = std::fs::read(
        tn_conformance::root().join("fixtures/publications/finances/indicateurs-2026-09-01.xls"),
    )
    .expect("fixture");
    let grid = tn_tabular::read_grid(
        &recorded,
        tn_tabular::TabularFormat::Xls,
        &tn_tabular::IngestLimits::default(),
        None,
    )
    .expect("the recorded workbook reads");
    let escaped = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut rows = String::new();
    for (row, cells) in (grid.first_row..).zip(&grid.rows) {
        let _ = write!(rows, "<row r=\"{}\">", row + 1);
        for (column, cell) in (grid.first_column..).zip(cells) {
            let at = format!("{}{}", tn_tabular::column_letters(column), row + 1);
            match cell {
                tn_tabular::Cell::Null => {}
                tn_tabular::Cell::Text(text) => {
                    let extra = if chosen(row, column, text) {
                        HOSTILE
                    } else {
                        ""
                    };
                    let _ = write!(
                        rows,
                        "<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}{extra}</t></is></c>",
                        escaped(text)
                    );
                }
                number => {
                    let _ = write!(rows, "<c r=\"{at}\"><v>{}</v></c>", number.as_display());
                }
            }
        }
        rows.push_str("</row>");
    }
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let relations = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let package = "http://schemas.openxmlformats.org/package/2006";
    let kind = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in [
        (
            "[Content_Types].xml",
            format!(
                "<Types xmlns=\"{package}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{kind}.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{kind}.worksheet+xml\"/></Types>"
            ),
        ),
        (
            "_rels/.rels",
            format!(
                "<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"r1\" Type=\"{relations}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
            ),
        ),
        (
            "xl/workbook.xml",
            format!(
                "<workbook xmlns=\"{main}\" xmlns:r=\"{relations}\"><sheets><sheet name=\"indicateurs{HOSTILE}\" sheetId=\"1\" r:id=\"r1\"/></sheets></workbook>"
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                "<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"r1\" Type=\"{relations}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>"
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!("<worksheet xmlns=\"{main}\"><sheetData>{rows}</sheetData></worksheet>"),
        ),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .expect("start entry");
        writer.write_all(body.as_bytes()).expect("write entry");
    }
    writer.finish().expect("finish").into_inner()
}

/// The subjects and buyers of a list of notices, each with the hostile text after it.
fn poison_notices(src: &str) -> String {
    fn poison(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    match field {
                        Value::String(text) if name.ends_with("_fr") => text.push_str(HOSTILE),
                        other => poison(other),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(poison),
            _ => {}
        }
    }
    let mut feed: Value = serde_json::from_str(src).expect("a recorded list");
    poison(&mut feed);
    feed.to_string()
}

/// Every tool of `tn-publications-mcp`, over a site whose pages, workbook and list are hostile.
async fn publications_sweep(every_optional: bool, workbook: Vec<u8>) -> Report {
    // The one link of the page points at the `.xlsx` and carries a raw right-to-left override
    // in its file name, which every answer about the file repeats.
    let page = poison_markup(
        &read_fixture("fixtures/publications/finances/page-synthese-2026-12-28.html").replace(
            "indicateurs%20des%20fin%20pub%20LF2026.xls",
            "indicateurs%20des%20\u{202E}fin%20pub%20LF2026.xlsx",
        ),
        true,
        &|_, _, _| false,
    );
    // The list of bulletins: every title is hostile, and the newest file's name too.
    let list = poison_markup(
        &read_fixture("fixtures/publications/finances/list-2026-12-28-page-0.html").replace(
            "D%C3%A9cembre%202025.pdf",
            "D%C3%A9cembre%20\u{202E}2025.pdf",
        ),
        true,
        &|_, _, _| false,
    );
    let bulletin = std::fs::read(
        tn_conformance::root().join("fixtures/publications/finances/bulletin-2025-12.pdf"),
    )
    .expect("the recorded bulletin");
    // A list of notices and the institute's names, each with hidden characters in its words.
    let notices = poison_notices(&read_fixture(
        "fixtures/publications/marchespublics/awards-newest-2027-01-01.json",
    ));
    let names = read_fixture("fixtures/publications/ins/nsh-sample.csv")
        .replace("vierge extra", &format!("vierge {HOSTILE}"));
    let countries = read_fixture("fixtures/publications/ins/pays.csv")
        .replace("ESPAGNE", &format!("ESPAGNE {HOSTILE}"));
    let trade = read_fixture("fixtures/publications/ins/commerce_2026-sample.csv");
    let (base, asked) = upstream(move |asked| {
        if asked.path.ends_with(".pdf") {
            ("200 OK", "application/pdf", bulletin.clone())
        } else if asked.path.contains("/resultats") {
            ("200 OK", "application/json", notices.clone().into_bytes())
        } else if asked.path.ends_with("/nsh.csv") {
            ("200 OK", "text/csv", names.clone().into_bytes())
        } else if asked.path.ends_with("/pays.csv") {
            ("200 OK", "text/csv", countries.clone().into_bytes())
        } else if asked.path.ends_with("/commerce_2026.csv") {
            ("200 OK", "text/csv", trade.clone().into_bytes())
        } else if asked.path.contains("/telechargement") {
            (
                "200 OK",
                "text/html; charset=utf-8",
                list.clone().into_bytes(),
            )
        } else if asked.path.ends_with(".xlsx") {
            (
                "200 OK",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                workbook.clone(),
            )
        } else {
            (
                "200 OK",
                "text/html; charset=utf-8",
                page.clone().into_bytes(),
            )
        }
    })
    .await;
    let clients = [
        tn_publications::Publisher::Finances,
        tn_publications::Publisher::Procurement,
        tn_publications::Publisher::Statistics,
    ]
    .map(|publisher| {
        let site = url::Url::parse(&format!("{base}/")).expect("site");
        tn_publications::PublisherClient::over(publisher, loopback_http(&base), site)
    });
    let server = tn_publications::PublicationsMcpServer::over(clients);
    let report = call_every_tool(
        server,
        &|tool, argument| match (tool, argument) {
            ("list_publication_issues" | "read_publication_text", "publication") => {
                Some(json!("finances/monthly-budget"))
            }
            ("read_publication_text", "issue") => Some(json!("2025-12")),
            ("read_publication_text", "find") => Some(json!("recettes")),
            (_, "from_page") => Some(json!(1)),
            (_, "pages") => Some(json!(10)),
            ("search_public_procurement", "publication") => Some(json!("marchespublics/awards")),
            ("search_public_procurement", "award" | "published_from" | "published_to") => {
                Some(Value::Null)
            }
            ("get_foreign_trade", "publication") => Some(json!("ins/trade")),
            ("get_foreign_trade", "product") => Some(json!("150920")),
            ("get_foreign_trade", "partner") => Some(json!("724")),
            ("get_foreign_trade", "flow") => Some(json!("from_tunisia")),
            ("get_foreign_trade", "year") => Some(json!(2026)),
            ("get_foreign_trade", "month") => Some(json!(1)),
            (_, "publication") => Some(json!("finances/public-finance-indicators")),
            (_, "first_year") => Some(json!(1986)),
            // Left out: they are for the bulletin, which `extra` reads.
            ("read_publication_table", "issue" | "table") => Some(Value::Null),
            (_, "year") => Some(json!(2025)),
            ("fetch", "id") => Some(json!("finances:sheet:public-finance-indicators")),
            (_, "query") => Some(json!("")),
            (_, "limit") => Some(json!(50)),
            (_, "offset") => Some(json!(0)),
            _ => None,
        },
        vec![(
            "read_publication_table",
            json!({ "publication": "finances/monthly-budget", "table": "tax-revenue" }),
        )],
        8,
        every_optional,
    )
    .await;
    assert_no_leak("tn-publications-mcp", &report);
    tn_conformance::requests::assert_read_only(&base, 2);
    let paths = asked.lock().unwrap().clone();
    assert!(
        paths.iter().any(|path| path.ends_with(".xlsx")),
        "no workbook was downloaded: {paths:?}"
    );
    report
}

/// Row labels and notes are the ministry's text. The header and the units are read by rule, so
/// a hostile one is the next test.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_publications_tool_returns_a_hidden_character_from_a_hostile_file() {
    for every_optional in [false, true] {
        let workbook = hostile_finances_workbook(&|row, column, text| {
            // `En MD` and `(en % du PIB)` are units.
            row >= 7 && column < 2 && !text.contains("MD") && !text.contains('%')
        });
        let report = publications_sweep(every_optional, workbook).await;
        assert_clean("tn-publications-mcp", &report);
        assert_eq!(
            report.carried,
            BTreeSet::from([
                "fetch".to_owned(),
                "get_foreign_trade".to_owned(),
                "list_publication_issues".to_owned(),
                "read_publication_table".to_owned(),
                "read_publication_text".to_owned(),
                "search_public_procurement".to_owned()
            ]),
            "the six tools that read a publisher's pages did not all carry their text:\n\n{}",
            shown(&report)
        );
    }
}

/// A refused layout quotes the header that did not fit, so the refusal is cleaned too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_publication_quotes_its_header_without_the_hidden_characters() {
    let workbook = hostile_finances_workbook(&|_, _, text| text.trim() == "LF");
    let report = publications_sweep(false, workbook).await;
    let refusals = report
        .answers
        .iter()
        .filter(|(_, text)| {
            text.contains("is not one this reader knows") && text.contains("PAYLOAD")
        })
        .count();
    assert_eq!(refusals, 2, "{}", shown(&report));
}

// ------------------------------------------------------------------------- Interior

const INTERIOR_FIXTURES: &str = "crates/tn-html-crawl/fixtures";

/// The placeholder dataset: its French page says to read the Arabic one, which is fetched.
const PLACEHOLDER_SLUG: &str = "secteurs-territoriaux-par-gouvernorat-et-delegation";

/// Poisons the listing's text but not its links: a slug that is not `[a-z0-9-]` is dropped by
/// the parser (#341), so a poisoned slug never reaches a tool. That refusal is tested in
/// `tn-html-crawl`; this sweep poisons what still reaches the model, the row text.
fn poison_interior(html: &str) -> String {
    poison_markup(html, true, &|_, _, _| false)
}

fn interior_page(path: &str) -> String {
    let file = |name: &str| read_fixture(&format!("{INTERIOR_FIXTURES}/{name}"));
    if path.starts_with("/fr/datas/index") {
        // One page: the recorded paginator says 210 datasets, which the crawl would read as
        // 21 pages.
        return poison_interior(&file("interieur-listing-2026-08-15.html"))
            .replace("<strong>210</strong>", "<strong>10</strong>");
    }
    let slug = path.rsplit('/').next().unwrap_or_default();
    let name = match (path.starts_with("/ar/"), slug) {
        (true, _) => "interieur-arabic-imadas-2026-08-17.html",
        (false, PLACEHOLDER_SLUG) => "interieur-french-placeholder-2026-08-17.html",
        (false, "delegations-par-gouvernorats-de-la-republique") => {
            "interieur-delegations-listed-2026-08-17.html"
        }
        (false, "nombre-de-delegations-par-gouvernorat") => {
            "interieur-delegations-counted-2026-08-17.html"
        }
        (false, "nombre-de-secteurs-par-gouvernorat") => "interieur-imadas-counted-2026-08-17.html",
        (false, "coordonnees-des-chefs-lieux-des-gouvernorats-de-la-republique-tunisienne") => {
            "interieur-capitals-2026-08-17.html"
        }
        _ => "interieur-detail-2026-08-15.html",
    };
    poison_interior(&file(name))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_interior_tool_returns_a_hidden_character_from_a_hostile_site() {
    // Without the optional arguments, and with every one of them: the code behind a filter,
    // a range or a page is code the required-only call never runs (#211, #212).
    for every_optional in [false, true] {
        interior_sweep(every_optional).await;
    }
}

async fn interior_sweep(every_optional: bool) {
    let (base, asked) = upstream(|asked| {
        (
            "200 OK",
            "text/html; charset=utf-8",
            interior_page(&asked.path).into_bytes(),
        )
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let report = call_every_tool(
        server,
        &|tool, argument| match (tool, argument) {
            (_, "slug") => Some(json!("eau")),
            ("fetch", "id") => Some(json!("interieur:dataset:eau")),
            (_, "query") => Some(json!("")),
            (_, "limit") => Some(json!(5)),
            (_, "offset") => Some(json!(0)),
            (_, "include_delegation_names") => Some(json!(true)),
            _ => None,
        },
        vec![
            ("get_interior_dataset", json!({"slug": PLACEHOLDER_SLUG})),
            (
                "get_administrative_divisions",
                json!({"include_delegation_names": true}),
            ),
        ],
        5,
        every_optional,
    )
    .await;

    assert_clean("tn-interieur-mcp", &report);
    tn_conformance::requests::assert_read_only(&base, 3);
    let paths = asked.lock().unwrap().clone();
    for wanted in ["/fr/datas/index", "/fr/catalog/", "/ar/catalog/"] {
        assert!(
            paths.iter().any(|path| path.starts_with(wanted)),
            "the upstream was never asked for {wanted}: {paths:?}"
        );
    }
    // The two paths that leaked: a slug from the listing, and a governorate named in a
    // count disagreement. Both must have been reached.
    assert!(
        report
            .answers
            .iter()
            .any(|(tool, text)| tool == "search_interior_datasets" && text.contains("PAYLOAD\"")),
        "no slug from the poisoned listing was returned:\n\n{}",
        shown(&report)
    );
    assert!(
        report
            .answers
            .iter()
            .any(|(tool, text)| tool == "get_administrative_divisions"
                && text.contains("\"disagreements\":[{")),
        "no count disagreement was reported, so the governorate it names was not exercised"
    );
    // #184: the live tool answer, not only its constant, declares the merged rows. The
    // answer is the serialised tool result, so the inner JSON quotes are escaped.
    assert!(
        report
            .answers
            .iter()
            .any(|(tool, text)| tool == "get_administrative_divisions"
                && text.contains("field_classes")
                && text.contains("governorates[]")
                && text.contains("merged")),
        "get_administrative_divisions did not declare its merged rows"
    );
    assert!(
        report.carried.len() >= 4,
        "the upstream's text reached only {:?}:\n\n{}",
        report.carried,
        shown(&report)
    );
}

/// The poisoner itself: text nodes and chosen attributes get the payload, structure does not.
#[test]
fn the_poisoner_touches_text_and_chosen_attributes_only() {
    let poisoned = poison_markup(
        "<?xml version=\"1.0\"?><a Id=\"x\" Name=\"Nom\"><!-- note -->Texte<b>42</b></a>",
        true,
        &|_, name, _| name == "Name",
    );
    assert_eq!(
        poisoned,
        format!(
            "<?xml version=\"1.0\"?><a Id=\"x\" Name=\"Nom{HOSTILE}\"><!-- note -->Texte{HOSTILE}<b>42</b></a>"
        )
    );
    assert!(leaks(&poisoned));
    let scripted = poison_markup(
        "<script>var a = '<b>';</script><p>Un</p><script src=\"x\"></script><p>Deux</p>",
        true,
        &|_, _, _| false,
    );
    assert_eq!(
        scripted,
        format!(
            "<script>var a = '<b>';</script><p>Un{HOSTILE}</p><script src=\"x\"></script><p>Deux{HOSTILE}</p>"
        )
    );
    assert!(!leaks("Texte PAYLOAD"));
    assert!(leaks("\\u{202e}") && leaks("\\u202E") && leaks("\\udb40\\udc49"));
}

/// `fetch` carries the ministry's totals row, as `get_interior_dataset` does (review
/// CODE-12): the totals were "dropped without a word", and a client reading through
/// `fetch` was still not told them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_interior_fetch_carries_the_published_totals() {
    let (base, _) = upstream(|asked| {
        let page = if asked.path.starts_with("/fr/catalog/") {
            read_fixture("crates/tn-html-crawl/fixtures/interieur-totals-table-2026-08-17.html")
        } else {
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-listing-2026-08-15.html"
            ))
        };
        ("200 OK", "text/html; charset=utf-8", page.into_bytes())
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let fetched = server
        .fetch(rmcp::handler::server::wrapper::Parameters(
            tn_html_crawl::InteriorFetchArgs {
                id: "interieur:dataset:recorded".to_owned(),
            },
        ))
        .await
        .expect("fetched")
        .0;
    assert!(
        fetched.text.contains("Published totals:"),
        "{}",
        fetched.text
    );
}

/// Each interior `search` hit cites its own dataset's French page (TOOL-07), which is
/// the page `fetch` cites unless that dataset's French page is a placeholder. Before,
/// every hit's `url` was empty.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_interior_search_hit_cites_its_dataset_page() {
    let (base, _) = upstream(|_| {
        let page = read_fixture(&format!(
            "{INTERIOR_FIXTURES}/interieur-listing-2026-08-15.html"
        ));
        ("200 OK", "text/html; charset=utf-8", page.into_bytes())
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let hits = server
        .search(rmcp::handler::server::wrapper::Parameters(
            tn_html_crawl::InteriorSearchArgs {
                query: "acces a l'information".to_owned(),
            },
        ))
        .await
        .expect("searched")
        .0;
    assert!(hits.results.len() >= 2, "{:?}", hits.results);
    for hit in &hits.results {
        let slug = hit.id.rsplit(':').next().expect("a slug");
        assert_eq!(
            hit.url.as_deref(),
            Some(format!("https://opendata.interieur.gov.tn/fr/catalog/{slug}").as_str()),
            "{hit:?}"
        );
    }
}

/// An Arabic query finds datasets by their Arabic titles, and each result carries both
/// titles (TOOL-18). It used to be refused: the index held only the French listing,
/// though the portal publishes the same catalogue, under the same slugs, in Arabic.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_arabic_interior_query_finds_datasets_by_their_arabic_titles() {
    let (base, asked) = upstream(|asked| {
        let page = if asked.path.starts_with("/ar/") {
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-listing-ar-2026-12-11.html"
            ))
        } else {
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-listing-2026-08-15.html"
            ))
        };
        ("200 OK", "text/html; charset=utf-8", page.into_bytes())
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let search = |query: &str| {
        server.search_interior_datasets(rmcp::handler::server::wrapper::Parameters(
            serde_json::from_value(serde_json::json!({ "query": query })).expect("args"),
        ))
    };

    // A French query reads the French listing only, and carries no Arabic title.
    let french = search("acces a l'information").await.expect("searched").0;
    assert!(french.data.matched >= 2, "{:?}", french.data.datasets);
    assert!(french.data.datasets.iter().all(|d| d.title_ar.is_none()));
    assert!(
        !asked.lock().unwrap().iter().any(|p| p.starts_with("/ar/")),
        "a French query read the Arabic listing"
    );

    // An Arabic query: the same datasets, found by their Arabic titles.
    let arabic = search("النفاذ إلى المعلومة").await.expect("searched").0;
    assert!(arabic.data.matched >= 2, "{:?}", arabic.data.datasets);
    for dataset in &arabic.data.datasets {
        let title_ar = dataset.title_ar.as_deref().expect("an Arabic title");
        assert!(title_ar.contains("النفاذ"), "{title_ar}");
        assert!(dataset.title.contains("information"), "{}", dataset.title);
    }
    // Spelling variance folds away: the same query with a hamza-less alef finds them too.
    let unhamzated = search("النفاذ الى المعلومة").await.expect("searched").0;
    assert_eq!(unhamzated.data.matched, arabic.data.matched);
}

/// The generic `search` matches an Arabic query against Arabic titles, as its argument
/// documentation says (#291). It folded the query and matched the French row only, so an
/// Arabic query returned an empty `results` list with nothing to say why.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_arabic_query_to_the_generic_interior_search_finds_the_arabic_titles() {
    let (base, asked) = upstream(|asked| {
        let page = if asked.path.starts_with("/ar/") {
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-listing-ar-2026-12-11.html"
            ))
        } else {
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-listing-2026-08-15.html"
            ))
        };
        ("200 OK", "text/html; charset=utf-8", page.into_bytes())
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let search = |query: &str| {
        server.search(rmcp::handler::server::wrapper::Parameters(
            tn_html_crawl::InteriorSearchArgs {
                query: query.to_owned(),
            },
        ))
    };

    let french = search("acces a l'information").await.expect("searched").0;
    assert!(french.results.len() >= 2, "{:?}", french.results);
    assert!(
        !asked.lock().unwrap().iter().any(|p| p.starts_with("/ar/")),
        "a French query read the Arabic listing"
    );

    let arabic = search("النفاذ إلى المعلومة").await.expect("searched").0;
    let ids = |hits: &tn_mcp_common::SearchHits| -> std::collections::BTreeSet<String> {
        hits.results.iter().map(|h| h.id.clone()).collect()
    };
    assert!(
        !ids(&arabic).is_empty() && ids(&french).is_subset(&ids(&arabic)),
        "the Arabic query found {:?}, the French one {:?}",
        ids(&arabic),
        ids(&french)
    );
    assert!(
        arabic
            .results
            .iter()
            .all(|h| h.text.contains("Arabic title:")),
        "{:?}",
        arabic.results.first()
    );
    // The same query without the hamza folds to the same hits.
    let unhamzated = search("النفاذ الى المعلومة").await.expect("searched").0;
    assert_eq!(unhamzated.results.len(), arabic.results.len());
}

/// What `get_interior_dataset` answers for the placeholder dataset when the Arabic page
/// is served by `arabic`, as the caveat texts and the number of Arabic requests.
async fn placeholder_dataset_with_arabic(
    arabic: impl Fn() -> Answer + Send + Sync + 'static,
) -> (Vec<String>, Vec<String>) {
    let (base, asked) = upstream(move |asked| {
        if asked.path.starts_with("/ar/") {
            return arabic();
        }
        let name = if asked.path.starts_with("/fr/datas/index") {
            "interieur-listing-2026-08-15.html"
        } else {
            "interieur-french-placeholder-2026-08-17.html"
        };
        (
            "200 OK",
            "text/html; charset=utf-8",
            read_fixture(&format!("{INTERIOR_FIXTURES}/{name}")).into_bytes(),
        )
    })
    .await;
    let client = tn_html_crawl::InterieurClient::over(
        loopback_http(&base),
        url::Url::parse(&format!("{base}/")).expect("root"),
    );
    let server = tn_html_crawl::InterieurMcpServer::over(client);
    let answer = server
        .get_interior_dataset(rmcp::handler::server::wrapper::Parameters(
            serde_json::from_value(json!({ "slug": PLACEHOLDER_SLUG })).expect("args"),
        ))
        .await
        .expect("a dataset answer")
        .0;
    let caveats = serde_json::to_value(&answer.caveats)
        .expect("caveats serialise")
        .as_array()
        .expect("an array")
        .iter()
        .filter_map(|c| c["detail"].as_str().map(str::to_owned))
        .collect();
    let paths = asked.lock().unwrap().clone();
    (caveats, paths)
}

/// A failed Arabic read is not "both pages were read" (#291): the French metadata stays,
/// and the caveat names the failure and says the Arabic page may hold the data.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failed_arabic_read_of_a_placeholder_dataset_is_not_reported_as_both_read() {
    let (caveats, paths) = placeholder_dataset_with_arabic(|| {
        (
            "503 Service Unavailable",
            "text/html; charset=utf-8",
            b"down".to_vec(),
        )
    })
    .await;
    assert!(
        paths.iter().any(|p| p.starts_with("/ar/catalog/")),
        "{paths:?}"
    );
    let all = caveats.join("\n");
    assert!(!all.contains("Both were read"), "{all}");
    assert!(
        all.contains("could not be read") && all.contains("may hold the data"),
        "{all}"
    );
}

/// An Arabic page that is read and is empty keeps the original caveat (#291).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_empty_arabic_page_keeps_the_both_read_caveat() {
    let (caveats, _) = placeholder_dataset_with_arabic(|| {
        (
            "200 OK",
            "text/html; charset=utf-8",
            read_fixture(&format!(
                "{INTERIOR_FIXTURES}/interieur-french-placeholder-2026-08-17.html"
            ))
            .into_bytes(),
        )
    })
    .await;
    let all = caveats.join("\n");
    assert!(
        all.contains("carries nothing either. Both were read."),
        "{all}"
    );
    assert!(!all.contains("could not be read"), "{all}");
}

// ---------------------------------------------------------------------------- Geography

/// A map service's answer with [`HOSTILE`] after every text a record carries.
fn poison_geojson(answer: &[u8]) -> Vec<u8> {
    let mut answer: Value = serde_json::from_slice(answer).expect("a recorded answer");
    for feature in answer["features"].as_array_mut().expect("features") {
        let columns = feature["properties"].as_object_mut().expect("properties");
        for value in columns.values_mut() {
            if let Value::String(text) = value {
                text.push_str(HOSTILE);
            }
        }
    }
    serde_json::to_vec(&answer).expect("serialises")
}

/// A recorded list of places with [`HOSTILE`] after every cell that holds a letter, below the
/// names of the columns.
fn poison_csv(answer: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(answer).expect("UTF-8");
    let (columns, rows) = text.split_once('\n').expect("a header");
    let rows = rows.replace(',', &format!("{HOSTILE},"));
    // A number stays a number, or no position could be read.
    let number = |cell: &str| cell.trim_end_matches(HOSTILE).parse::<f64>().is_ok();
    let rows: Vec<String> = rows
        .lines()
        .map(|row| {
            let cells = row.split(',').map(|cell| {
                if number(cell) {
                    cell.trim_end_matches(HOSTILE)
                } else {
                    cell
                }
            });
            cells.collect::<Vec<_>>().join(",")
        })
        .collect();
    format!("{columns}\n{}\n", rows.join("\n")).into_bytes()
}

/// Every text of every map service and portal is hostile, and one service sends its text as an
/// error. Each kind of place is asked for, and the evidence that reads them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_geography_tool_returns_a_hidden_character_from_a_hostile_map_service() {
    let services = map_services::MapServices::start();
    let faults = map_services::request("crustal-faults", 1);
    services.change(|request, answer| {
        if request == faults {
            return json!({ "error": { "code": 400, "message": format!("no{HOSTILE}") } })
                .to_string()
                .into_bytes();
        }
        match answer.first() {
            Some(b'{') => poison_geojson(answer),
            // The workbook of stations stays as it is: nothing here writes its format.
            Some(0xD0) => answer.to_vec(),
            _ => poison_csv(answer),
        }
    });
    let schemas: Value = serde_json::from_str(
        &std::fs::read_to_string(
            tn_conformance::root().join("tests/conformance/golden/tool-schemas/tn-geo-mcp.json"),
        )
        .expect("the schemas"),
    )
    .expect("JSON");
    let categories = schemas
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "find_geographic_features")
        .and_then(|tool| tool["inputSchema"]["properties"]["category"]["enum"].as_array())
        .expect("the categories")
        .clone();
    let mut extra: Vec<(&str, Value)> = categories
        .iter()
        .map(|category| {
            let arguments = json!({ "category": category, "limit": 200 });
            ("find_geographic_features", arguments)
        })
        .collect();
    for indicator in ["library", "maritime_zone", "hydrocarbon_permit"] {
        extra.push((
            "get_geographic_evidence",
            json!({ "indicator": indicator, "latitude": 36.8, "longitude": 10.17 }),
        ));
    }
    let report = call_every_tool(
        services.server().0,
        &|_, argument| match argument {
            "latitude" | "near_latitude" => Some(json!(36.8)),
            "longitude" | "near_longitude" => Some(json!(10.17)),
            "category" | "indicator" => Some(json!("library")),
            _ => None,
        },
        extra,
        9,
        false,
    )
    .await;
    assert_no_leak("tn-geo-mcp", &report);
    for tool in ["find_geographic_features", "get_geographic_evidence"] {
        assert!(
            report.carried.contains(tool),
            "no answer of `{tool}` carried the text, so nothing was checked:\n\n{}",
            shown(&report)
        );
    }
    let refused = report
        .answers
        .iter()
        .find(|(_, text)| text.contains("noPAYLOAD"));
    assert!(
        refused.is_some(),
        "the service's own error reached nobody:\n\n{}",
        shown(&report)
    );
}
