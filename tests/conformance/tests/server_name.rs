//! Every result at revision 2026-07-28 names the server (#540).
//!
//! That revision has no session, so it asks a server to put its name and version in the
//! `_meta` of every result, under `io.modelcontextprotocol/serverInfo`. The object is the
//! one `server/discover` returns. A JSON-RPC error is not a result and carries none, and a
//! result at an earlier revision is as it was.
//!
//! The ten programs are asked over an in-memory pipe that carries the stdio framing, with
//! no portal reachable, and the answers are read as they are on the wire.

#![allow(clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Wire, every_program_on_the_wire};
use rmcp::model::ProtocolVersion;
use serde_json::{Value, json};
use tn_ckan_server::TABLE_PREVIEW_URI;
use tn_mcp_common::SERVER_INFO_META_KEY;

const NEWEST: ProtocolVersion = ProtocolVersion::V_2026_07_28;

/// The server's name in `answer`, which must be a result.
fn name_in<'a>(answer: &'a Value, what: &str) -> &'a Value {
    assert!(
        answer.get("result").is_some(),
        "{what}: no result: {answer}"
    );
    &answer["result"]["_meta"][SERVER_INFO_META_KEY]
}

/// Ask every program that has it for `method`, and require the name `server/discover` gives.
/// Returns how many programs were asked.
async fn every_answer_is_named(method: &str, params: Value, only_with_resources: bool) -> usize {
    let mut asked = 0;
    for (program, mut wire) in every_program_on_the_wire().await {
        let found = wire.ask(&NEWEST, "server/discover", json!({})).await;
        if only_with_resources && found["result"]["capabilities"].get("resources").is_none() {
            continue;
        }
        let what = format!("{program} {method}");
        let name = name_in(&found, &what);
        assert_eq!(name["name"], program, "{what}");
        assert_eq!(name["version"], env!("CARGO_PKG_VERSION"), "{what}");
        let answer = wire.ask(&NEWEST, method, params.clone()).await;
        assert_eq!(name_in(&answer, &what), name, "{what}");
        asked += 1;
    }
    asked
}

#[tokio::test]
async fn discovery_names_the_server() {
    assert_eq!(
        every_answer_is_named("server/discover", json!({}), false).await,
        10
    );
}

#[tokio::test]
async fn a_tool_list_names_the_server() {
    assert_eq!(
        every_answer_is_named("tools/list", json!({}), false).await,
        10
    );
}

#[tokio::test]
async fn a_resource_list_names_the_server() {
    assert_eq!(
        every_answer_is_named("resources/list", json!({}), true).await,
        5
    );
}

#[tokio::test]
async fn a_resource_template_list_names_the_server() {
    let method = "resources/templates/list";
    assert_eq!(every_answer_is_named(method, json!({}), true).await, 5);
}

#[tokio::test]
async fn a_resource_read_names_the_server() {
    let page = json!({"uri": TABLE_PREVIEW_URI});
    assert_eq!(every_answer_is_named("resources/read", page, true).await, 5);
}

#[tokio::test]
async fn the_end_of_a_subscription_names_the_server() {
    let nothing = json!({"notifications": {}});
    assert_eq!(
        every_answer_is_named("subscriptions/listen", nothing, false).await,
        10
    );
}

/// Call `tool` and return the answer, which must be a result.
async fn call(wire: &mut Wire, version: &ProtocolVersion, tool: &str, arguments: Value) -> Value {
    let params = json!({"name": tool, "arguments": arguments});
    let answer = wire.ask(version, "tools/call", params).await;
    assert!(answer.get("result").is_some(), "{tool}: {answer}");
    answer
}

#[tokio::test]
async fn a_tool_answer_and_a_tool_error_name_the_server() {
    let mut answered = 0;
    for (program, mut wire) in every_program_on_the_wire().await {
        let found = wire.ask(&NEWEST, "server/discover", json!({})).await;
        let name = name_in(&found, program);

        // Every program: an argument no tool takes, refused before the tool runs.
        let failed = call(&mut wire, &NEWEST, "search", json!({"no_such_argument": 1})).await;
        assert_eq!(failed["result"]["isError"], true, "{program}: {failed}");
        assert_eq!(name_in(&failed, program), name, "{program}");
        assert!(
            failed["result"]["_meta"][tn_mcp_common::ERROR_META_KEY].is_object(),
            "{program}: the error's own metadata is kept: {failed}"
        );

        // `list_portals` answers with no portal reachable, so it is a success anywhere.
        let listed = wire.ask(&NEWEST, "tools/list", json!({})).await;
        let has_portals = listed["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .any(|tool| tool["name"] == "list_portals");
        if has_portals {
            let good = call(&mut wire, &NEWEST, "list_portals", json!({})).await;
            assert_ne!(good["result"]["isError"], true, "{program}: {good}");
            assert_eq!(name_in(&good, program), name, "{program}");
            answered += 1;
        }
    }
    assert!(answered >= 1, "no successful answer was checked");
}

/// The revision removed `ping`, so the answer is an error, and an error names nobody. Another
/// request goes first: until one opens the session, the SDK answers a ping by itself, before
/// any handler sees it.
#[tokio::test]
async fn a_ping_and_a_refused_read_are_errors_and_carry_no_name() {
    for (program, mut wire) in every_program_on_the_wire().await {
        wire.ask(&NEWEST, "tools/list", json!({})).await;
        for (method, params) in [
            ("ping", json!({})),
            ("resources/read", json!({"uri": "ui://nothing/here"})),
        ] {
            let answer = wire.ask(&NEWEST, method, params).await;
            assert!(
                answer.get("result").is_none(),
                "{program} {method}: {answer}"
            );
            assert!(answer["error"]["code"].is_i64(), "{program}: {answer}");
            assert!(
                !answer.to_string().contains(SERVER_INFO_META_KEY),
                "{program} {method}: {answer}"
            );
        }
    }
}

#[tokio::test]
async fn a_result_at_an_earlier_revision_does_not_name_the_server() {
    let version = ProtocolVersion::V_2025_11_25;
    for (program, mut wire) in every_program_on_the_wire().await {
        let hello = wire.initialize(&version).await;
        assert_eq!(hello["result"]["serverInfo"]["name"], program);
        let mut requests = vec![
            ("ping", json!({})),
            ("tools/list", json!({})),
            (
                "tools/call",
                json!({"name": "search", "arguments": {"no_such_argument": 1}}),
            ),
        ];
        if hello["result"]["capabilities"].get("resources").is_some() {
            requests.extend([
                ("resources/list", json!({})),
                ("resources/templates/list", json!({})),
                ("resources/read", json!({"uri": TABLE_PREVIEW_URI})),
            ]);
        }
        for (method, params) in requests {
            let answer = wire.ask(&version, method, params).await;
            assert!(
                name_in(&answer, method).is_null(),
                "{program} {method}: {answer}"
            );
        }
    }
}
