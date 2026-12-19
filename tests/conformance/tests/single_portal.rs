//! A single-portal binary lists only the tools its portal can serve (TOOL-06, MCP-07).
//!
//! `tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-transport-mcp` and `tn-openculture-mcp` each
//! serve one CKAN portal through the same server as the bundle. They used to advertise all
//! twenty tools: on `tn-datagovtn-mcp` nine of them could only fail, with "portal `transport`
//! is not served here" (worded "is not configured on this server" until M11), and every tool
//! called without `portal` failed on the
//! three binaries without the national catalog. `list_portals` named `tn-opendata-mcp` as its
//! source whatever binary answered.
//!
//! This holds each binary to the opposite, over an in-memory pipe and a portal that is never
//! reached: every tool it lists, called with no arguments, fails for some other reason or
//! answers, and none says its portal is not served. The advertised surfaces are pinned in
//! `golden/single-portal-surface.txt`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use tn_ckan_server::CkanMcpServer;

use common::{BINARIES, single_portal_server as server};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_tool_a_single_portal_binary_lists_says_its_portal_is_missing() {
    for (name, portal) in BINARIES {
        let client = common::connect(server(name, portal), ProtocolVersion::V_2025_06_18).await;
        let tools = client.list_all_tools().await.expect("tools/list");
        assert!(!tools.is_empty(), "{name} lists no tools");
        for tool in &tools {
            let outcome = client
                .call_tool(CallToolRequestParams::new(tool.name.to_string()))
                .await;
            let said = match &outcome {
                Ok(result) => common::text_of(result),
                Err(e) => e.to_string(),
            };
            assert!(
                !said.contains("is not served here"),
                "{name} lists `{}`, which cannot run on it: {said}",
                tool.name
            );
        }
        let _ = client.cancel().await;
    }
}

/// `list_portals` names the binary that answered, and counts only its portals.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_portals_names_the_binary_that_answered() {
    for (name, portal) in BINARIES {
        let client = common::connect(server(name, portal), ProtocolVersion::V_2025_06_18).await;
        let result = client
            .call_tool(CallToolRequestParams::new("list_portals"))
            .await
            .expect("list_portals answers");
        let structured = result
            .structured_content
            .expect("list_portals returns structured content");
        assert_eq!(
            structured
                .pointer("/source/portal")
                .and_then(|v| v.as_str()),
            Some(name),
            "{name}'s list_portals names another server"
        );
        let listed = structured
            .pointer("/data")
            .and_then(|d| d.as_array())
            .map_or(0, Vec::len);
        assert_eq!(listed, 1, "{name} reports {listed} portals, and serves one");
        let _ = client.cancel().await;
    }
}

/// Each binary's instructions name its own portal, and none claims four, or the national
/// catalog's fallback where there is no national catalog.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_single_portal_binary_describes_only_its_portal() {
    use rmcp::ServerHandler as _;
    for (name, portal) in BINARIES {
        let instructions = server(name, portal)
            .get_info()
            .instructions
            .expect("instructions");
        assert!(
            !instructions.contains("across four CKAN portals"),
            "{name} claims four portals"
        );
        assert!(
            instructions.contains(&format!("`{portal}`")),
            "{name}'s instructions do not name `{portal}`"
        );
        assert!(
            !instructions.contains("harvests the sector portals, so when"),
            "{name} offers the national catalog as a fallback it cannot reach"
        );
        // The numbered list stays numbered from one.
        assert!(instructions.contains("1. ") && instructions.contains("2. "));
        assert!(!instructions.contains("3. "), "{name} skips a number");
    }
}

/// What each binary advertises is a reviewed record, like the bundle's.
#[test]
fn the_single_portal_surfaces_match_the_golden_record() {
    let mut lines = Vec::new();
    for (name, portal) in BINARIES {
        for tool in CkanMcpServer::advertised_for(&[portal]) {
            lines.push(format!("{name} {}", tool.name));
        }
    }
    lines.sort();
    let actual = lines.join("\n");
    let golden = include_str!("../golden/single-portal-surface.txt")
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        actual, golden,
        "\nA single-portal surface changed. If deliberate, update \
         tests/conformance/golden/single-portal-surface.txt to:\n\n{actual}\n"
    );
}
