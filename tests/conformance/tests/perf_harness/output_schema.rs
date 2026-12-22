//! Every structured result the harness can drive validates against its tool's output schema
//! (#457).
//!
//! The MCP specification says a server that declares an `outputSchema` must return
//! structured results that conform to it. The schema and the result come from one Rust type
//! here, but the schema is reshaped for clients on the way out (`tn_mcp_common::advertised`)
//! and the result is wrapped in the family envelope, so agreement by construction is a
//! belief, not a fact. Each tool the fixtures can drive is called once over the stdio
//! framing, and its `structuredContent` is checked against the `outputSchema` the same
//! connection lists. The tools with no recording are checked in `output_schema_rest.rs`.
//! The validator is `tn_conformance::json_schema`.

use tn_conformance::json_schema::validate;

use crate::cases::{self, Family, Step};
use crate::portal::Portal;
use crate::run::{self, Transport};

async fn check(family: Family, step: &Step) -> Vec<String> {
    let portal = Portal::start(cases::handler(family));
    let address = portal.address.clone();
    run::with_server!(family, address, make => {
        let connection = run::connect(make, Transport::Stdio, Transport::Stdio.revision()).await;
        let tools = connection.client.list_all_tools().await.expect("tools/list");
        let cost = run::call(&connection.client, &portal, step).await;
        connection.close().await;
        let tool = tools
            .iter()
            .find(|t| t.name == step.tool)
            .unwrap_or_else(|| panic!("{} is not listed", step.tool));
        let schema = serde_json::to_value(tool.output_schema.as_ref().expect("an output schema"))
            .expect("serialises");
        let mut errors = Vec::new();
        match cost.result.get("structuredContent") {
            Some(structured) if !cost.is_error => {
                validate(&schema, structured, &schema, "", &mut errors);
            }
            _ => errors.push(format!("answered without structured content: {}", cost.result)),
        }
        errors
            .into_iter()
            .map(|e| format!("{}: {e}", step.tool))
            .collect::<Vec<_>>()
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_structured_result_validates_against_its_output_schema() {
    let mut errors = Vec::new();
    let mut checked = 0;
    for (family, step) in cases::tool_cases() {
        errors.extend(check(family, &step).await);
        checked += 1;
    }
    assert!(checked >= 15, "only {checked} tools driven");
    assert!(
        errors.is_empty(),
        "structured results that do not match their output schema:\n  {}",
        errors.join("\n  ")
    );
}
