//! What a call writes to the application log, and what the data-handling page says it writes (#226).
//!
//! A distinctive search string sent through a real client and a real server must appear nowhere
//! in the captured log on the success path, and on the failure path only inside the clipped
//! `reason` of the failure line. Every field the call logs must be named on the page, so a new
//! field cannot be added without saying what it holds.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::collections::BTreeSet;
use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServiceError};
use tn_ckan_server::{CkanMcpServer, PortalRegistry};
use tn_conformance::root;
use tn_observability::Metrics;

const CANARY: &str = "CANARY-7f3a91-zebra-quartz";
const PAGE: &str = "docs/04-ops-reference/DATA-HANDLING.md";

async fn connect() -> RunningService<RoleClient, ()> {
    connect_to(CkanMcpServer::with_metrics(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::connect(&[]).await),
        Arc::new(Metrics::new()),
    ))
    .await
}

async fn connect_to(server: impl rmcp::ServerHandler) -> RunningService<RoleClient, ()> {
    let (server_io, client_io) = tokio::io::duplex(16 * 1024);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_io).await.expect("client handshake")
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    arguments: &[(&str, &str)],
) -> Result<CallToolResult, ServiceError> {
    let mut map = serde_json::Map::new();
    for (name, value) in arguments {
        map.insert((*name).into(), (*value).into());
    }
    client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(map))
        .await
}

/// Everything logged while `run` runs, as JSON lines, at `info` and above.
async fn logged<F: std::future::Future>(run: F) -> (F::Output, String) {
    logged_at(tracing::Level::INFO, run).await
}

/// Everything logged while `run` runs, as JSON lines, at `level` and above.
async fn logged_at<F: std::future::Future>(level: tracing::Level, run: F) -> (F::Output, String) {
    #[derive(Clone, Default)]
    struct Sink(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let sink = Sink::default();
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_span_list(true)
        .with_max_level(level)
        .with_writer(move || writer.clone())
        .finish();
    // See `instrumentation.rs::logged` for why a second dispatcher is kept alive.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::callsite::rebuild_interest_cache();
    let output = run.await;
    let text = String::from_utf8_lossy(
        &sink
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
    .into_owned();
    (output, text)
}

fn events(log: &str) -> Vec<serde_json::Value> {
    log.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Every field name a logged event or one of its spans carries.
fn field_names(log: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for event in events(log) {
        // The MCP library's own lines are held at `info` in production and are described
        // on the page by a sentence, not field by field.
        if event
            .get("target")
            .and_then(|t| t.as_str())
            .is_some_and(|t| t.starts_with("rmcp"))
        {
            continue;
        }
        if let Some(fields) = event.get("fields").and_then(|f| f.as_object()) {
            names.extend(fields.keys().filter(|k| *k != "message").cloned());
        }
        for span in event
            .get("spans")
            .and_then(|s| s.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(fields) = span.as_object() {
                names.extend(fields.keys().filter(|k| *k != "name").cloned());
            }
        }
    }
    names
}

#[tokio::test]
async fn a_search_string_is_not_logged_on_the_success_path() {
    let ((), log) = logged(async {
        let client = connect().await;
        let _ = call(&client, "search_tunisian_open_data", &[("query", CANARY)]).await;
        let ok = call(&client, "list_portals", &[]).await.expect("answered");
        assert_ne!(ok.is_error, Some(true));
        client.cancel().await.ok();
    })
    .await;
    assert!(!log.is_empty(), "nothing was captured");
    let leaking: Vec<&str> = log
        .lines()
        .filter(|l| l.contains(CANARY) && !l.contains("tool call failed"))
        .collect();
    assert!(
        leaking.is_empty(),
        "the search string reached the log outside a failure reason:\n{leaking:#?}"
    );
}

#[tokio::test]
async fn a_search_string_on_the_failure_path_is_only_in_the_clipped_reason() {
    let ((), log) = logged(async {
        let client = connect().await;
        let result = call(
            &client,
            "get_dataset_metadata",
            &[("portal", CANARY), ("dataset", CANARY)],
        )
        .await
        .expect("a tool error");
        assert_eq!(result.is_error, Some(true));
        client.cancel().await.ok();
    })
    .await;
    let mut quoted = 0;
    for event in events(&log) {
        let text = event.to_string();
        if !text.contains(CANARY) {
            continue;
        }
        quoted += 1;
        assert_eq!(
            event.pointer("/fields/message"),
            Some(&"tool call failed".into()),
            "the string reached a line other than the failure line: {text}"
        );
        // Only the `reason` field may hold it, and that field is clipped.
        let mut without_reason = event.clone();
        if let Some(fields) = without_reason
            .get_mut("fields")
            .and_then(|f| f.as_object_mut())
        {
            fields.remove("reason");
        }
        assert!(
            !without_reason.to_string().contains(CANARY),
            "the string is outside the `reason` field: {text}"
        );
        let reason = event
            .pointer("/fields/reason")
            .and_then(|r| r.as_str())
            .expect("a reason");
        assert!(
            reason.chars().count() <= 301,
            "the reason is not clipped: {} characters",
            reason.chars().count()
        );
    }
    assert!(
        quoted > 0,
        "the failure never quoted the string, so nothing was checked"
    );
}

/// #718: a point a caller asks about can be where the caller stands. No line holds it, whether
/// the call was answered, refused by the tool, or refused before the tool ran, and the caller
/// still reads what was refused. Read at `debug`, past the level a deployment logs at.
#[tokio::test]
async fn a_coordinate_reaches_no_line_of_the_log() {
    const ACCEPTED: (f64, f64) = (36.718_293, 10.182_934);
    const REFUSED: f64 = 136.718_293;
    let (tools, log) = logged_at(tracing::Level::DEBUG, async {
        let mut tools = BTreeSet::new();
        for client in [
            connect().await,
            connect_to(tn_geo_server::GeoMcpServer::over(
                // Nobody listens there, so the tools that ask a publisher ask nobody.
                url::Url::parse("http://127.0.0.1:1/").expect("an address"),
                std::sync::Arc::new(tn_cache::SystemClock),
            ))
            .await,
        ] {
            for tool in client.list_all_tools().await.expect("the tool list") {
                let properties = tool.input_schema.get("properties").cloned();
                let names: Vec<String> = properties
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                    .map(|p| p.keys().cloned().collect())
                    .unwrap_or_default();
                let named = |part: &str| names.iter().find(|name| name.contains(part)).cloned();
                let (Some(latitude), Some(longitude)) = (named("latitude"), named("longitude"))
                else {
                    continue;
                };
                for (first, second, quoted) in [
                    (ACCEPTED.0.into(), ACCEPTED.1.into(), None),
                    (REFUSED.into(), ACCEPTED.1.into(), Some("136.718293")),
                    ("36,718293".into(), ACCEPTED.1.into(), Some("36,718293")),
                    (ACCEPTED.0.into(), serde_json::Value::Null, None),
                ] {
                    let mut arguments = serde_json::Map::new();
                    arguments.insert(latitude.clone(), first);
                    arguments.insert(longitude.clone(), second);
                    if names.iter().any(|name| name == "category") {
                        arguments.insert("category".to_owned(), "hill_lake".into());
                    }
                    if names.iter().any(|name| name == "indicator") {
                        arguments.insert("indicator".to_owned(), "sea_depth".into());
                    }
                    if names.iter().any(|name| name == "layer") {
                        // A service that is told the point, in its address.
                        arguments.insert("layer".to_owned(), "sea-depth".into());
                    }
                    let request =
                        CallToolRequestParams::new(tool.name.clone()).with_arguments(arguments);
                    let said = format!("{:?}", client.call_tool(request).await);
                    if let Some(value) = quoted {
                        assert!(said.contains(value), "{}: {said}", tool.name);
                    }
                }
                tools.insert(tool.name.to_string());
            }
            client.cancel().await.ok();
        }
        tools
    })
    .await;
    assert!(tools.len() >= 4, "only {tools:?} take a point");
    assert!(tools.contains("find_containing_areas"), "{tools:?}");
    assert!(log.contains("tool call failed"), "nothing was refused");
    let holding: Vec<&str> = log
        .lines()
        .filter(|line| {
            ["718293", "182934"].iter().any(|part| line.contains(part))
                && !line.contains("\"target\":\"rmcp")
        })
        .collect();
    assert!(holding.is_empty(), "a coordinate was logged:\n{holding:#?}");
}

#[tokio::test]
async fn every_field_a_call_logs_is_named_on_the_data_handling_page() {
    let ((), log) = logged(async {
        let client = connect().await;
        let _ = call(&client, "list_portals", &[]).await;
        let _ = call(
            &client,
            "get_dataset_metadata",
            &[("portal", "x"), ("dataset", "y")],
        )
        .await;
        client.cancel().await.ok();
    })
    .await;
    let page = std::fs::read_to_string(root().join(PAGE)).unwrap_or_else(|e| panic!("{PAGE}: {e}"));
    let table = page
        .split("## Fields the application logs")
        .nth(1)
        .unwrap_or_else(|| panic!("{PAGE} has no `Fields the application logs` section"));
    let names = field_names(&log);
    assert!(
        names.contains("tool") && names.contains("outcome"),
        "{names:?}"
    );
    for name in names {
        assert!(
            table.contains(&format!("`{name}`")),
            "a call logs the field `{name}`, which {PAGE} does not list"
        );
    }
}

/// #547: "Both parties SHOULD log cancellation reasons for debugging."
#[tokio::test]
async fn the_end_of_a_subscription_is_logged_with_its_request_and_reason() {
    let long = "i".repeat(5_000);
    let ((), log) = logged_at(tracing::Level::DEBUG, async {
        let version = rmcp::model::ProtocolVersion::V_2026_07_28;
        let (_, mut wire) = common::every_program_on_the_wire().await.remove(0);
        for id in ["sub-1", &long] {
            wire.send(&serde_json::json!({
                "jsonrpc": "2.0", "id": id, "method": "subscriptions/listen",
                "params": {"notifications": {}, "_meta": {
                    "io.modelcontextprotocol/protocolVersion": version.as_str(),
                    "io.modelcontextprotocol/clientCapabilities": {},
                    "io.modelcontextprotocol/clientInfo": {"name": "wire", "version": "0"},
                }},
            }))
            .await;
            // The acknowledgment, the cancellation and the final result.
            for _ in 0..3 {
                wire.next().await;
            }
        }
    })
    .await;
    let lines: Vec<_> = events(&log)
        .into_iter()
        .filter(|event| event.pointer("/fields/message") == Some(&"ending a subscription".into()))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["level"], "DEBUG");
    assert_eq!(lines[0]["fields"]["request_id"], "sub-1");
    assert_eq!(lines[0]["fields"]["reason"], tn_mcp_common::NOTHING_TO_SEND);
    // The client chose the id, so it is cut.
    let shown = lines[1]["fields"]["request_id"].as_str().expect("text");
    assert!(shown.chars().count() <= 65, "{shown}");

    let page = std::fs::read_to_string(root().join(PAGE)).unwrap_or_else(|e| panic!("{PAGE}: {e}"));
    let row = page
        .lines()
        .find(|line| line.contains("`ending a subscription`"))
        .unwrap_or_else(|| panic!("{PAGE} does not describe the line"));
    for name in lines[0]["fields"].as_object().expect("fields").keys() {
        assert!(
            name == "message" || row.contains(&format!("`{name}`")),
            "{PAGE} does not name `{name}` in: {row}"
        );
    }
}

#[test]
fn every_field_of_the_edge_events_is_named_on_the_page() {
    let observability =
        std::fs::read_to_string(root().join("docs/04-ops-reference/OBSERVABILITY.md"))
            .expect("OBSERVABILITY.md");
    let events = observability
        .split("### Security events of the remote edge")
        .nth(1)
        .expect("the edge events section")
        .split("\n### ")
        .next()
        .expect("section body");
    let page = std::fs::read_to_string(root().join(PAGE)).unwrap_or_else(|e| panic!("{PAGE}: {e}"));
    let table = page
        .split("## Fields the application logs")
        .nth(1)
        .expect("fields section");
    let mut seen = 0;
    // The section has two tables. The first has a row per event and lists the fields in its last
    // cell; the one under `| Field |` explains the fields and names one in each first cell.
    let (events, explained) = events
        .split_once("\n| Field | What it holds |\n")
        .expect("the table that explains the fields");
    for name in explained
        .lines()
        .skip_while(|l| l.starts_with("|---"))
        .take_while(|l| l.starts_with("| `"))
        .filter_map(|l| l.split('`').nth(1))
    {
        seen += 1;
        assert!(
            table.contains(&format!("`{name}`")),
            "the explained edge field `{name}` is not on {PAGE}"
        );
    }
    assert!(seen >= 4, "too few explained fields were read ({seen})");
    for row in events.lines().filter(|l| l.starts_with("| `")) {
        // The last cell lists the fields; every backticked word in it is a field name.
        let cell = row.trim_end_matches('|').rsplit('|').next().unwrap_or("");
        // Values in parentheses (`status` (`401`)) are not field names.
        let mut bare = String::new();
        let mut depth = 0_u32;
        for ch in cell.chars() {
            match ch {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ if depth == 0 => bare.push(ch),
                _ => {}
            }
        }
        for name in bare.split('`').skip(1).step_by(2) {
            seen += 1;
            assert!(
                table.contains(&format!("`{name}`")),
                "the edge event field `{name}` is not on {PAGE}"
            );
        }
    }
    assert!(seen >= 12, "too few edge fields were read ({seen})");
}
