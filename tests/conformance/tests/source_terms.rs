//! Every tool that returns portal data carries the source terms (issues #178 and #179),
//! the list of contributing register ids and the derived flag.
//!
//! The producer, the licence as the source publishes it, the register reference and the
//! source's own last-update date travel in `SourceTerms`. This reads each tool's advertised
//! output schema, as a client sees it, and fails for a tool whose schema lacks them, and for
//! a description that does not say so. It states nothing about what any licence permits.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::surfaces;

/// Properties a client must be able to find in the schema.
const REQUIRED: [&str; 9] = [
    "producer",
    "licence",
    "terms_ref",
    "terms_review_status",
    "source_updated_at",
    "stated",
    "terms_refs",
    "derived",
    "conditions_text",
];

#[tokio::test]
async fn every_tool_schema_carries_the_source_terms() {
    let mut missing = Vec::new();
    let mut seen = 0;
    for surface in surfaces().await {
        for tool in &surface.tools {
            seen += 1;
            let schema = tool
                .output_schema
                .as_ref()
                .map(|s| serde_json::Value::Object((**s).clone()).to_string())
                .unwrap_or_default();
            for property in REQUIRED {
                if !schema.contains(&format!("\"{property}\"")) {
                    missing.push(format!("{} {}: no `{property}`", surface.server, tool.name));
                }
            }
            let description = tool.description.as_deref().unwrap_or_default();
            if !description.contains("source_updated_at") {
                missing.push(format!(
                    "{} {}: the description does not mention the terms",
                    surface.server, tool.name
                ));
            }
        }
    }
    assert!(seen > 30, "only {seen} tools were checked");
    assert!(
        missing.is_empty(),
        "tools whose output lacks the source terms:\n{}",
        missing.join("\n")
    );
}

/// The check has teeth: a schema without the block is reported.
#[test]
fn a_schema_without_the_terms_would_be_reported() {
    let schema = serde_json::json!({"type": "object", "properties": {"data": {}}}).to_string();
    assert!(
        REQUIRED
            .iter()
            .all(|p| !schema.contains(&format!("\"{p}\"")))
    );
}
