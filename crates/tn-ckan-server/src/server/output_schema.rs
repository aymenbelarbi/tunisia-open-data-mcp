//! The tools that download a file, their structured results against their output schemas
//! (#532): `read_tabular_resource`, `read_pdf_resource` and `fetch` of a resource id.
//!
//! A file is downloaded only from a portal's own host, which cannot be a loopback socket, so
//! these are checked here, where a test can hand the server the file's bytes
//! (`Downloads::serve_canned`, compiled for tests only). Everything else is the path a
//! client's `tools/call` takes: the server's handler over an in-memory pipe, the schema from
//! the same connection's `tools/list`. The other tools are checked in `tn-conformance`,
//! `tests/perf_harness/output_schema.rs` and `output_schema_rest.rs`, with the same
//! validator, included here by path.
//!
//! **The portal answers and the small files in this module are written for the test. They
//! are not recordings.** The workbook and the one-page PDF are the files in `fixtures/`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::sync::Arc;

use rmcp::service::ServiceExt as _;
use serde_json::{Value, json};

use super::*;
use crate::server::tests::{answering_portal, loopback_client_unpaced};

#[path = "../../../../tests/conformance/src/json_schema.rs"]
#[allow(unreachable_pub)]
mod json_schema;

/// The tools this module checks. `tn-conformance` reads this line to know that a served tool
/// it cannot drive is checked here, and the test below fails unless it checks exactly these.
const CHECKED_HERE: &[&str] = &["fetch", "read_pdf_resource", "read_tabular_resource"];

const RESOURCE: &str = "11111111-1111-4111-8111-111111111111";
const FILE: &str = "https://data.example.invalid/fichier";

const XLSX: &[u8] = include_bytes!("../../../../fixtures/xlsx/inventaire_ANGED.xlsx");
const PDF: &[u8] = include_bytes!("../../../../fixtures/pdf/rapport_minimal_2026-12-18.pdf");

/// A PDF of two pages of text.
fn two_pages() -> Vec<u8> {
    let page = |contents: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R \
             /Resources << /Font << /F1 3 0 R >> >> >>"
        )
    };
    let stream = |n: u32| {
        let text = format!(
            "BT /F1 11 Tf 40 700 Td (Page {n} d'un rapport de test, avec une couche de texte \
             reelle. Les chiffres de ce rapport sont fictifs.) Tj ET"
        );
        format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len())
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        page(5),
        stream(1),
        page(7),
        stream(2),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (n, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", n + 1));
    }
    let xref = out.len();
    let size = objects.len() + 1;
    out.push_str(&format!("xref\n0 {size}\n0000000000 65535 f \n"));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    out.into_bytes()
}

struct Case {
    tool: &'static str,
    /// Which shape of the result this case shows.
    shape: &'static str,
    /// The resource's declared format, and the file its URL serves.
    format: &'static str,
    file: Vec<u8>,
    args: Value,
    /// JSON pointers into `structuredContent` and the value each must have.
    expect: Vec<(&'static str, Value)>,
}

fn cases() -> Vec<Case> {
    let csv = b"gouvernorat,valeur\nSfax,12\nSousse,\nGabes,7\n".to_vec();
    let id = |args: Value| {
        let mut all = json!({ "resource_id": RESOURCE });
        if let (Some(all), Value::Object(more)) = (all.as_object_mut(), args) {
            all.extend(more);
        }
        all
    };
    let document = format!("data-gov-tn:resource:{RESOURCE}");
    let case = |tool, shape, format, file: &[u8], args, expect| Case {
        tool,
        shape,
        format,
        file: file.to_vec(),
        args,
        expect,
    };
    vec![
        case(
            "read_tabular_resource",
            "a CSV with a blank cell, read whole",
            "CSV",
            &csv,
            id(json!({})),
            vec![("/data/total_rows_parsed", json!(3))],
        ),
        case(
            "read_tabular_resource",
            "a page cut at one row",
            "CSV",
            &csv,
            id(json!({ "limit": 1 })),
            vec![("/data/next_offset", json!(1))],
        ),
        case(
            "read_tabular_resource",
            "a header and no row",
            "CSV",
            b"gouvernorat,valeur\n",
            id(json!({})),
            vec![("/data/rows", json!([]))],
        ),
        case(
            "read_tabular_resource",
            "a workbook, with a sheet name",
            "XLSX",
            XLSX,
            id(json!({ "limit": 5 })),
            vec![("/data/next_offset", json!(5))],
        ),
        case(
            "read_pdf_resource",
            "every page",
            "PDF",
            PDF,
            id(json!({})),
            vec![("/data/total_pages", json!(1))],
        ),
        case(
            "read_pdf_resource",
            "one page of two, with the next",
            "PDF",
            &two_pages(),
            id(json!({ "pages": 1 })),
            vec![("/data/next_page", json!(2))],
        ),
        case(
            "fetch",
            "a table resource",
            "CSV",
            &csv,
            json!({ "id": document }),
            vec![("/metadata/portal", json!("data-gov-tn"))],
        ),
        case(
            "fetch",
            "a PDF resource",
            "PDF",
            PDF,
            json!({ "id": document }),
            vec![("/title", json!("data-gov-tn PDF resource"))],
        ),
    ]
}

/// A loopback portal describing one resource of `format`, whose file is `file`.
async fn server_of(format: &'static str, file: Vec<u8>) -> CkanMcpServer {
    let base = answering_portal(move |line| {
        let resource = json!({
            "id": RESOURCE, "package_id": RESOURCE, "name": "fichier", "format": format,
            "url": FILE,
        });
        let result = if line.contains("/resource_show") {
            resource
        } else {
            json!({ "id": RESOURCE, "name": "jeu", "title": "Jeu", "resources": [resource] })
        };
        json!({ "success": true, "result": result }).to_string()
    })
    .await;
    let clients = [(
        PortalId::DataGovTn,
        loopback_client_unpaced(&base, tn_ckan_client::Capabilities::default()),
    )]
    .into_iter()
    .collect();
    let registry = PortalRegistry::from_clients(clients);
    crate::registry::tests::settle(&registry).await;
    let server = CkanMcpServer::new("test", Arc::new(registry));
    server.downloads.serve_canned(FILE, file);
    server
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_results_of_the_tools_that_download_match_their_output_schema() {
    let mut errors = Vec::new();
    let mut checked = BTreeSet::new();
    for case in cases() {
        let server = server_of(case.format, case.file).await;
        let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let client = ().serve(client_io).await.expect("handshake");
        let tools = client.list_all_tools().await.expect("tools/list");
        let Value::Object(arguments) = case.args else {
            panic!("arguments are an object")
        };
        let result = client
            .call_tool(rmcp::model::CallToolRequestParams::new(case.tool).with_arguments(arguments))
            .await
            .expect("answered");
        client.cancel().await.ok();

        let tool = tools
            .iter()
            .find(|t| t.name == case.tool)
            .expect("the tool is listed");
        let schema = serde_json::to_value(tool.output_schema.as_ref().expect("an output schema"))
            .expect("serialises");
        let label = format!("{} ({})", case.tool, case.shape);
        match &result.structured_content {
            Some(structured) if result.is_error != Some(true) => {
                let mut found = Vec::new();
                json_schema::validate(&schema, structured, &schema, "", &mut found);
                for (pointer, wanted) in &case.expect {
                    if structured.pointer(pointer) != Some(wanted) {
                        found.push(format!(
                            "the case no longer shows its shape: {pointer} is not {wanted} in \
                             {structured}"
                        ));
                    }
                }
                errors.extend(found.into_iter().map(|e| format!("{label}: {e}")));
                checked.insert(case.tool);
            }
            _ => errors.push(format!(
                "{label}: answered without structured content: {result:?}"
            )),
        }
    }
    assert!(
        errors.is_empty(),
        "structured results that do not match their output schema:\n  {}",
        errors.join("\n  ")
    );
    assert_eq!(checked, CHECKED_HERE.iter().copied().collect());
}

/// The counts of the tools this module checks. `tn-conformance` reads this list to know that
/// they are proved here, and the test below proves exactly these.
const BROUGHT_INTO_RANGE_HERE: &[(&str, &str)] = &[
    ("read_pdf_resource", "pages"),
    ("read_tabular_resource", "limit"),
];

/// #538: a count outside the range its description states is answered, with a note.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_count_outside_its_range_is_answered_with_a_note() {
    for (tool, argument) in BROUGHT_INTO_RANGE_HERE {
        let case = cases()
            .into_iter()
            .find(|case| case.tool == *tool)
            .expect("a case for the tool");
        let server = server_of(case.format, case.file).await;
        let listed = server.tool_router_surface();
        let schema = listed
            .iter()
            .find(|listed| listed.name == *tool)
            .and_then(|listed| listed.input_schema.get("properties"))
            .and_then(|properties| properties.get(*argument))
            .expect("the tool is listed with the argument");
        assert!(schema.get("maximum").is_none(), "{tool}: {schema}");
        let (lowest, highest) =
            json_schema::range_in_words(schema).expect("the description states the range");

        let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let client = ().serve(client_io).await.expect("handshake");
        for (sent, used) in [(highest + 1, highest), (lowest - 1, lowest)] {
            let mut args = case.args.as_object().cloned().expect("an object");
            args.insert((*argument).to_owned(), json!(sent));
            let result = client
                .call_tool(rmcp::model::CallToolRequestParams::new(*tool).with_arguments(args))
                .await
                .expect("answered");
            assert_ne!(result.is_error, Some(true), "{tool}: {result:?}");
            let warnings = result
                .structured_content
                .and_then(|answer| answer.get("warnings").map(Value::to_string))
                .expect("an answer with warnings");
            assert!(
                warnings.contains(&format!("`{argument}` was {sent}"))
                    && warnings.contains(&format!("so {used} was used")),
                "{tool} {sent}: {warnings}"
            );
        }
        client.cancel().await.ok();
    }
}
