//! What a client's declared capabilities change: nothing (#174).
//!
//! `docs/01-program/COMPATIBILITY.md` says the servers use tools and nothing else: no
//! sampling, elicitation or roots request is ever sent, whatever the client declares, and
//! the tool results are the same for every client. The suite's own client declares no
//! capabilities (`common::client_asking_for`), so until this file nothing connected a client
//! that declared them all, and a future change that began to depend on one would have passed
//! every test.
//!
//! The second half checks the document: the table "Protocol feature support" has a row for
//! every capability a server declares, every row of the capability register in
//! `SECURITY-MODEL.md`, every client capability this file declares and every feature of a
//! hand-written list of the specification's, and its statuses agree with the register; the
//! tests it names exist; and the oldest revision it states is the first the suite simulates
//! (ADR-0011 decision 8).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]
// The sampling and roots types are deprecated in rmcp 3.12 (SEP-2577), and this file exists
// to declare them: the point is a client that still does.
#![allow(deprecated)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use rmcp::ErrorData as McpError;
use rmcp::handler::client::ClientHandler;
use rmcp::model::{
    ClientCapabilities, ClientConfig, CreateMessageRequestParams, CreateMessageResult,
    CustomRequest, CustomResult, ElicitRequestParams, ElicitResult, ElicitationAction,
    Implementation, ListRootsResult, ProtocolVersion,
};
use rmcp::service::RequestContext;
use rmcp::{RoleClient, ServerHandler};
use serde_json::{Value, json};

mod common;

use common::{Client, connect, connect_handler};

/// The revisions a client might arrive speaking, as `client_simulation.rs` lists them.
const REVISIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2024_11_05,
    ProtocolVersion::V_2025_03_26,
    ProtocolVersion::V_2025_06_18,
    ProtocolVersion::V_2025_11_25,
    ProtocolVersion::V_2026_07_28,
];

/// Every capability a client can declare, in the 2026-07-28 revision's vocabulary: the
/// three optional features, the two open-ended maps, and the tasks extension in its map.
fn every_client_capability() -> ClientCapabilities {
    serde_json::from_value(json!({
        "experimental": { "anything": {} },
        "extensions": { "io.modelcontextprotocol/tasks": {} },
        "roots": { "listChanged": true },
        "sampling": { "tools": {}, "context": {} },
        "elicitation": { "form": { "schemaValidation": true }, "url": {} }
    }))
    .expect("a valid capabilities object")
}

/// The keys of the object above: what the feature table must have a row for.
const DECLARED_CLIENT_CAPABILITIES: [&str; 5] = [
    "experimental",
    "extensions",
    "roots",
    "sampling",
    "elicitation",
];

/// A client that declares everything and records every request a server sends it.
#[derive(Clone)]
struct Everything {
    version: ProtocolVersion,
    received: Arc<Mutex<Vec<String>>>,
}

impl Everything {
    fn new(version: ProtocolVersion) -> Self {
        Self {
            version,
            received: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn note(&self, what: &str) {
        self.received.lock().unwrap().push(what.to_owned());
    }

    fn requests(&self) -> Vec<String> {
        self.received.lock().unwrap().clone()
    }
}

impl ClientHandler for Everything {
    fn get_info(&self) -> ClientConfig {
        let mut info = ClientConfig::new(
            every_client_capability(),
            Implementation::new("capable-client", "0"),
        );
        info.protocol_version = self.version.clone();
        info
    }

    async fn ping(&self, _context: RequestContext<RoleClient>) -> Result<(), McpError> {
        self.note("ping");
        Ok(())
    }

    async fn create_message(
        &self,
        _params: CreateMessageRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<CreateMessageResult, McpError> {
        self.note("sampling/createMessage");
        Err(McpError::internal_error("not expected", None))
    }

    async fn list_roots(
        &self,
        _context: RequestContext<RoleClient>,
    ) -> Result<ListRootsResult, McpError> {
        self.note("roots/list");
        Ok(ListRootsResult::default())
    }

    async fn create_elicitation(
        &self,
        _request: ElicitRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, McpError> {
        self.note("elicitation/create");
        Ok(ElicitResult::new(ElicitationAction::Decline))
    }

    async fn on_custom_request(
        &self,
        request: CustomRequest,
        _context: RequestContext<RoleClient>,
    ) -> Result<CustomResult, McpError> {
        self.note(&request.method);
        Err(McpError::internal_error("not expected", None))
    }
}

/// What the suite compares between two clients: the whole tool list and the answer to a
/// call that needs no portal, so a difference can only come from the server's reading of the
/// client.
async fn observe(
    list: impl std::future::Future<Output = Vec<rmcp::model::Tool>>,
    call: impl std::future::Future<Output = Result<rmcp::model::CallToolResult, rmcp::ServiceError>>,
) -> (Value, Value) {
    let tools = serde_json::to_value(list.await).expect("serialises");
    let result = call.await.expect("the call is answered");
    (tools, comparable(&result))
}

/// What stands in for the moment an answer was made.
const THE_MOMENT: &str = "THE-MOMENT";

/// A result as it is compared between two clients: whole, except for the moment it was made.
///
/// `source.retrieved_at` is the server's clock to the second. Two calls made one after the
/// other can fall either side of a tick, and then they differ there and nowhere else, which
/// says nothing about the client: on 2027-01-01 that failed this file on a hosted runner,
/// `15:57:41Z` against `15:57:42Z`. The value is replaced, not removed, so a result that
/// carries the field still differs from one that does not.
fn comparable(result: &rmcp::model::CallToolResult) -> Value {
    let mut value = serde_json::to_value(result).expect("serialises");
    fix_the_moment(&mut value);
    value
}

/// Replace every `retrieved_at` string, in the structured result and in the text block that
/// repeats it as JSON.
fn fix_the_moment(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key == "retrieved_at" && inner.is_string() {
                    *inner = json!(THE_MOMENT);
                } else {
                    fix_the_moment(inner);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(fix_the_moment),
        Value::String(text) => {
            if let Ok(mut repeated) = serde_json::from_str::<Value>(text)
                && (repeated.is_object() || repeated.is_array())
            {
                fix_the_moment(&mut repeated);
                *text = repeated.to_string();
            }
        }
        _ => {}
    }
}

fn fetch_with_a_bad_id() -> rmcp::model::CallToolRequestParams {
    rmcp::model::CallToolRequestParams::new("fetch").with_arguments(common::arguments("id", "zzz"))
}

/// The generic part: connect both kinds of client to one server, compare, check the log.
async fn compare<S, F>(name: &str, make: F, version: &ProtocolVersion)
where
    S: ServerHandler + Send + 'static,
    F: Fn() -> S,
{
    let plain: Client = connect(make(), version.clone()).await;
    let handler = Everything::new(version.clone());
    let capable = connect_handler(make(), handler.clone(), version.clone()).await;

    let a = observe(
        async { plain.list_all_tools().await.expect("tools/list") },
        plain.call_tool(fetch_with_a_bad_id()),
    )
    .await;
    let b = observe(
        async { capable.list_all_tools().await.expect("tools/list") },
        capable.call_tool(fetch_with_a_bad_id()),
    )
    .await;
    assert_eq!(
        a.0, b.0,
        "{name} at {version}: tools/list depends on the client"
    );
    assert_eq!(
        a.1, b.1,
        "{name} at {version}: a tool result depends on the client's capabilities"
    );
    // The error path above and a success, which carries `structuredContent` where the
    // revision has it: `list_portals` needs no portal answer, and the INS server has no
    // such tool, so only the servers that list it are compared on it.
    if a.0.to_string().contains("\"list_portals\"") {
        let call = || rmcp::model::CallToolRequestParams::new("list_portals");
        let plain_ok = plain.call_tool(call()).await.expect("answered");
        let capable_ok = capable.call_tool(call()).await.expect("answered");
        assert_eq!(
            comparable(&plain_ok),
            comparable(&capable_ok),
            "{name} at {version}: a successful result depends on the client's capabilities"
        );
    }

    // A server that were going to ask would have asked by now; give it a moment longer.
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(
        handler.requests(),
        Vec::<String>::new(),
        "{name} at {version} sent the client a request of its own"
    );
    let _ = plain.cancel().await;
    let _ = capable.cancel().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_client_declaring_every_capability_gets_the_same_results_and_no_request() {
    for version in REVISIONS {
        let registry = Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await);
        compare(
            "tn-opendata-mcp",
            || tn_ckan_server::CkanMcpServer::new("tn-opendata-mcp", Arc::clone(&registry)),
            version,
        )
        .await;
        compare(
            "tn-ins-mcp",
            || tn_ins_client::InsMcpServer::new().expect("INS server"),
            version,
        )
        .await;
        compare(
            "tn-environnement-mcp",
            || tn_html_crawl::EnvironnementMcpServer::new().expect("environment server"),
            version,
        )
        .await;
        compare(
            "tn-interieur-mcp",
            || tn_html_crawl::InterieurMcpServer::new().expect("interior server"),
            version,
        )
        .await;
        compare(
            "tn-publications-mcp",
            || tn_publications::PublicationsMcpServer::new().expect("publications server"),
            version,
        )
        .await;
        compare("tn-geo-mcp", tn_geo_server::GeoMcpServer::new, version).await;
    }
}

/// The comparison above forgives a tick of the clock between two calls and nothing else.
#[test]
fn two_results_a_second_apart_compare_equal_and_any_other_difference_does_not() {
    let answered = |moment: &str, licence: Value| {
        let structured = json!({
            "data": [],
            "source": {"portal": "p", "retrieved_at": moment, "terms": {"licence": licence}},
        });
        let mut value = json!({
            "content": [{"type": "text", "text": structured.to_string()}],
            "isError": false,
            "structuredContent": structured,
        });
        fix_the_moment(&mut value);
        value
    };
    let first = answered("2027-01-01T15:57:41Z", Value::Null);
    assert_eq!(
        first,
        answered("2027-01-01T15:57:42Z", Value::Null),
        "two answers a second apart are the same answer"
    );
    assert!(
        !first.to_string().contains("15:57:41"),
        "the text block still carries the moment: {first}"
    );
    assert_ne!(
        first,
        answered("2027-01-01T15:57:41Z", json!("CC-BY-4.0")),
        "a difference elsewhere is still a difference"
    );

    let mut with = json!({"source": {"portal": "p", "retrieved_at": "2027-01-01T15:57:41Z"}});
    let mut without = json!({"source": {"portal": "p"}});
    fix_the_moment(&mut with);
    fix_the_moment(&mut without);
    assert_ne!(
        with, without,
        "a result that carries the moment differs from one that does not"
    );
}

/// The methods of features the servers do not offer, as the table says: each is
/// `-32601` at `initialize` time, with the capability declared by the client or not.
#[tokio::test]
async fn every_method_of_a_declined_feature_is_method_not_found() {
    use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};

    use rmcp::ServiceExt as _;
    let server = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let capabilities = serde_json::to_value(every_client_capability()).expect("serialises");
    let initialize = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": capabilities,
            "clientInfo": {"name": "capable-client", "version": "0"}
        }
    });
    write
        .write_all(format!("{initialize}\n").as_bytes())
        .await
        .expect("send");
    let answer: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(
        answer["result"]["capabilities"],
        json!({"tools": {}, "resources": {}}),
        "the server declares more than tools and the bare resources of ADR-0014"
    );
    write
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .await
        .expect("send");

    let methods = [
        // `resources/list`, `resources/read` and `resources/templates/list` are answered
        // by this server since ADR-0014; `table_preview.rs` covers them, and the servers
        // that still refuse them.
        ("resources/subscribe", json!({"uri": "x://y"})),
        ("resources/unsubscribe", json!({"uri": "x://y"})),
        ("prompts/list", json!({})),
        ("prompts/get", json!({"name": "x"})),
        (
            "completion/complete",
            json!({"ref": {"type": "ref/prompt", "name": "x"}, "argument": {"name": "a", "value": "b"}}),
        ),
        ("logging/setLevel", json!({"level": "info"})),
        ("tasks/get", json!({"taskId": "x"})),
        ("tasks/list", json!({})),
        ("tasks/result", json!({"taskId": "x"})),
        ("tasks/cancel", json!({"taskId": "x"})),
    ];
    for (index, (method, params)) in methods.iter().enumerate() {
        let request =
            json!({"jsonrpc": "2.0", "id": index + 10, "method": method, "params": params});
        write
            .write_all(format!("{request}\n").as_bytes())
            .await
            .expect("send");
        let line = lines.next_line().await.unwrap().unwrap();
        let answer: Value = serde_json::from_str(&line).expect("JSON");
        assert_eq!(
            answer["error"]["code"], -32601,
            "{method} was answered {line}"
        );
    }

    // `ping` is part of the base protocol and is answered.
    write
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"ping\"}\n")
        .await
        .expect("send");
    let answer: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(answer["result"], json!({}));
}

// ------------------------------------------------------------------ the document

/// The rows of the table "Protocol feature support": feature, side, status, tests.
struct Row {
    feature: String,
    status: String,
    tests: Vec<String>,
}

fn compatibility() -> String {
    std::fs::read_to_string(tn_conformance::root().join("docs/01-program/COMPATIBILITY.md"))
        .expect("the compatibility policy")
}

fn feature_table() -> Vec<Row> {
    let text = compatibility();
    let section = text
        .split("## Protocol feature support")
        .nth(1)
        .expect("a section `## Protocol feature support`");
    let section = section.split("\n## ").next().unwrap_or(section);
    section
        .lines()
        .skip_while(|l| !l.starts_with("| Feature |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            assert!(cells.len() >= 7, "a short row: {line}");
            Row {
                feature: cells[1].trim_matches('`').to_owned(),
                status: cells[3].to_owned(),
                tests: cells[5]
                    .split('`')
                    .skip(1)
                    .step_by(2)
                    .map(str::to_owned)
                    .collect(),
            }
        })
        .collect()
}

/// Every feature of the 2026-07-28 revision's server and client sides that this repository
/// has a position on. Hand-written on purpose: the specification changes, and a feature it
/// adds is a reason to read the table again, not something to be derived.
const SPECIFICATION_FEATURES: &[&str] = &[
    "initialize",
    "server/discover",
    "ping",
    "tools",
    "tools/list_changed",
    "resources",
    "prompts",
    "completions",
    "logging",
    "tasks",
    "pagination",
    "subscriptions",
    "progress",
    "cancellation",
    "sampling",
    "elicitation",
    "roots",
    "experimental",
    "extensions",
];

const STATUSES: &[&str] = &[
    "supported",
    "declined for v1",
    "not supported",
    "deprecated, not supported",
];

#[test]
fn the_feature_table_has_a_row_for_every_feature_that_matters() {
    let rows = feature_table();
    let have: BTreeSet<&str> = rows.iter().map(|r| r.feature.as_str()).collect();
    let mut missing = Vec::new();

    // What the register in SECURITY-MODEL.md names.
    let security =
        std::fs::read_to_string(tn_conformance::root().join("docs/01-program/SECURITY-MODEL.md"))
            .expect("the security model");
    let register: Vec<(String, String)> = security
        .split("## Capability register")
        .nth(1)
        .expect("a register")
        .lines()
        .skip_while(|l| !l.starts_with("| Capability |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            (cells[1].trim_matches('`').to_owned(), cells[2].to_owned())
        })
        .collect();
    assert!(register.len() >= 10, "the register was not read");

    for (name, status) in &register {
        match rows.iter().find(|r| &r.feature == name) {
            None => missing.push(format!("the register's `{name}` has no row")),
            Some(row) => {
                if (status == "declared") != (row.status == "supported") {
                    missing.push(format!(
                        "`{name}` is `{status}` in the register and `{}` in the table",
                        row.status
                    ));
                }
            }
        }
    }
    for name in DECLARED_CLIENT_CAPABILITIES
        .iter()
        .chain(SPECIFICATION_FEATURES)
    {
        if !have.contains(name) {
            missing.push(format!("`{name}` has no row"));
        }
    }
    for row in &rows {
        if !STATUSES.contains(&row.status.as_str()) {
            missing.push(format!("`{}` has the status `{}`", row.feature, row.status));
        }
        if row.tests.is_empty() {
            missing.push(format!("`{}` names no test", row.feature));
        }
    }
    // ADR-0011 decision 5: the optional server features are declined for v1, in those words.
    // `resources` left this list with ADR-0014: one static page is served.
    for name in ["prompts", "completions", "tasks"] {
        if let Some(row) = rows.iter().find(|r| r.feature == name)
            && row.status != "declined for v1"
        {
            missing.push(format!(
                "`{name}` is `{}`, not `declined for v1`",
                row.status
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "\nThe table `Protocol feature support` in docs/01-program/COMPATIBILITY.md:\n{}",
        missing.join("\n")
    );
}

#[tokio::test]
async fn every_capability_a_server_declares_has_a_supported_row() {
    let rows = feature_table();
    for surface in tn_conformance::surfaces().await {
        let declared = serde_json::to_value(&surface.info.capabilities).expect("serialises");
        for (name, value) in declared.as_object().expect("an object") {
            if value.is_null() {
                continue;
            }
            let row = rows.iter().find(|r| &r.feature == name);
            assert!(
                row.is_some_and(|r| r.status == "supported"),
                "{} declares `{name}` and the table has no `supported` row for it",
                surface.server
            );
        }
    }
}

#[test]
fn every_test_the_table_names_exists() {
    let root = tn_conformance::root();
    let mut files = Vec::new();
    for dir in ["crates", "servers", "tests"] {
        tn_conformance::rust_sources(&root.join(dir), &mut files);
    }
    let sources: Vec<String> = files
        .iter()
        .map(|f| std::fs::read_to_string(f).expect("source"))
        .collect();
    let mut missing = Vec::new();
    for row in feature_table() {
        for test in &row.tests {
            let needle = format!("fn {test}(");
            if !sources.iter().any(|s| s.contains(&needle)) {
                missing.push(format!(
                    "`{}` names `{test}`, which is not a test",
                    row.feature
                ));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// ADR-0011 decision 8: "the oldest supported revision" in the policy is the first revision
/// the suite simulates, so a revision dropped from one is dropped from the other.
#[test]
fn the_stated_oldest_revision_is_the_first_one_the_suite_simulates() {
    let text = compatibility();
    let stated = text
        .split("**Oldest revision served: `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .expect("the policy states `**Oldest revision served: `…`**`");

    let simulation = std::fs::read_to_string(
        tn_conformance::root().join("tests/conformance/tests/client_simulation.rs"),
    )
    .expect("the simulation suite");
    let first = simulation
        .split("const REVISIONS")
        .nth(1)
        .and_then(|rest| rest.split("ProtocolVersion::V_").nth(1))
        .and_then(|rest| rest.split(',').next())
        .expect("a first entry in REVISIONS")
        .replace('_', "-");
    assert_eq!(
        stated, first,
        "the policy and the simulated revisions disagree"
    );
    assert_eq!(
        REVISIONS[0].as_str(),
        first,
        "this file's list and client_simulation.rs's disagree"
    );
}
