//! Properties of the tool catalog that this crate relies on rather than
//! implements.
//!
//! `tools/list` ordering is a caching contract: clients and prompt caches key
//! on the response, so a catalog that reshuffles between calls invalidates them
//! for no reason. rmcp already guarantees it —
//! `ToolRouter::list_all` sorts by name — which is precisely why this crate
//! does not wrap `ToolRouter`.
//!
//! A guarantee nobody checks is a guarantee that quietly disappears at the next
//! upgrade, so it is checked here.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::model::Tool;
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_mcp_common::{Caveat, Provenance, ResultEnvelope, ServerIdentity};

/// Stand-in for a real server's state.
#[derive(Debug, Clone)]
struct Server;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
struct SearchArgs {
    /// Free-text query.
    q: String,
}

fn route(name: &'static str) -> ToolRoute<Server> {
    ToolRoute::new_dyn(
        Tool::new(
            name,
            "a tool",
            std::sync::Arc::new(
                serde_json::json!({"type": "object", "properties": {}})
                    .as_object()
                    .expect("object schema")
                    .clone(),
            ),
        ),
        |_ctx| Box::pin(async { Ok(rmcp::model::CallToolResult::success(vec![]).into()) }),
    )
}

/// The order tools were registered in, chosen to be nothing like sorted order.
const REGISTRATION_ORDER: &[&str] = &[
    "search_datasets",
    "get_resource_rows",
    "list_organizations",
    "describe_dataset",
    "annual_series",
];

#[test]
fn the_tool_catalog_is_sorted_regardless_of_registration_order() {
    let mut router: ToolRouter<Server> = ToolRouter::new();
    for name in REGISTRATION_ORDER {
        router.add_route(route(name));
    }

    let tools = router.list_all();
    let listed: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    let mut expected: Vec<&str> = REGISTRATION_ORDER.to_vec();
    expected.sort_unstable();

    assert_eq!(
        listed, expected,
        "rmcp stopped sorting `tools/list`; ordering must now be enforced here"
    );
}

#[test]
fn the_catalog_is_identical_across_repeated_calls() {
    // `ToolRouter` stores routes in a `HashMap`, whose iteration order varies
    // between runs and even between iterations. Only the sort makes the output
    // stable, so listing twice is a real check, not a tautology.
    let mut router: ToolRouter<Server> = ToolRouter::new();
    for name in REGISTRATION_ORDER {
        router.add_route(route(name));
    }

    let first: Vec<String> = router
        .list_all()
        .iter()
        .map(|t| t.name.to_string())
        .collect();
    for _ in 0..16 {
        let again: Vec<String> = router
            .list_all()
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        assert_eq!(again, first, "tools/list must not reshuffle between calls");
    }
}

#[test]
fn merging_two_routers_in_either_order_yields_the_same_catalog() {
    // The bundled binary composes per-portal routers. Composition order is an
    // implementation detail and must not leak into the tool list.
    let build = |names: &[&'static str]| {
        let mut r: ToolRouter<Server> = ToolRouter::new();
        for n in names {
            r.add_route(route(n));
        }
        r
    };

    let mut a_then_b = build(&["search_datasets", "describe_dataset"]);
    a_then_b.merge(build(&["annual_series", "list_organizations"]));

    let mut b_then_a = build(&["annual_series", "list_organizations"]);
    b_then_a.merge(build(&["search_datasets", "describe_dataset"]));

    let names = |r: &ToolRouter<Server>| -> Vec<String> {
        r.list_all().iter().map(|t| t.name.to_string()).collect()
    };
    assert_eq!(names(&a_then_b), names(&b_then_a));
}

// `tool_names_fit_the_specs_shape` was here and has been deleted rather than
// repaired. It walked `REGISTRATION_ORDER` — five names invented in this file,
// above, chosen to be nothing like sorted order for the tests that need that —
// and checked them against a snake_case predicate. No shipped tool name was
// examined, no `ToolRouter` was built, and rmcp's own validation was never
// called, so it certified that a constant in a test file was spelled the way
// the test file spelled it.
//
// The real check is `every_tool_name_is_lowercase_snake_case` in
// `tests/conformance/tests/protocol.rs`, which runs the same predicate over
// `surfaces()` — every name all four servers actually publish.

#[test]
fn an_envelope_serializes_into_the_shape_a_tool_returns() {
    // End-to-end on the success path: what a client actually receives.
    let envelope = ResultEnvelope::new(
        vec!["referentiel-national-d-arret".to_owned()],
        Provenance::new("transport", 1_785_000_000)
            .from_url("https://data.transport.tn/api/3/action/package_search"),
    )
    .with_caveats([
        Caveat::Truncated {
            returned: 1,
            limit: 1,
        },
        Caveat::PortalSourcedText,
    ]);

    let json = serde_json::to_value(&envelope).expect("serializes");
    assert!(json.get("data").is_some());
    assert_eq!(
        json.pointer("/source/portal").and_then(|v| v.as_str()),
        Some("transport")
    );
    assert_eq!(
        json.pointer("/source/retrieved_at")
            .and_then(|v| v.as_str()),
        Some("2026-07-25T17:20:00Z")
    );

    let warnings = json
        .get("warnings")
        .and_then(|v| v.as_array())
        .expect("warnings");
    assert_eq!(warnings.len(), 2, "each caveat needs a readable sentence");

    // The schema a client sees for arguments is derived, not hand-written.
    let args = serde_json::to_value(schemars::schema_for!(SearchArgs)).unwrap();
    assert!(args.pointer("/properties/q").is_some());
}

#[test]
fn server_identity_is_wired_for_tools_only() {
    let info = ServerIdentity::new("tn-opendata-mcp", "0.1.0")
        .with_instructions("Read-only access to Tunisian government open data.")
        .into_server_info();

    assert_eq!(info.protocol_version.as_str(), "2026-07-28");
    assert!(info.capabilities.tools.is_some());
    assert!(info.instructions.is_some());
}
