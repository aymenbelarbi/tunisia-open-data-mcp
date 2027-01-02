//! A server computes the tools it advertises once (#479).
//!
//! `tools/list` used to flatten every schema again on every call. On 2026-12-21 that took
//! 4.5 ms for the twenty tools of `tn-opendata-mcp`, against 2.5 ms for a reference server on
//! the official Python SDK serving the same list, and the rate fell when callers arrived
//! together. These tests fail if a server goes back to rebuilding the list per call, or if a
//! clone of a server (the HTTP edge clones it for every request) stops sharing the list.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use rmcp::ServerHandler as _;
use rmcp::model::Tool;

/// `again` must be the tools of `first`, not a second flattening of them: a flattened schema
/// is a new allocation, a reused one is the same `Arc`.
fn reused(server: &str, first: &[Tool], again: &[Tool], looked_up: Option<Tool>) {
    assert!(!first.is_empty(), "{server} advertises no tool");
    assert_eq!(first.len(), again.len(), "{server}: the two lists differ");
    for (a, b) in first.iter().zip(again) {
        assert_eq!(a.name, b.name, "{server}: the two lists differ in order");
        assert!(
            Arc::ptr_eq(&a.input_schema, &b.input_schema),
            "{server}: `{}` was flattened again for the second list",
            a.name
        );
    }
    let one = looked_up.unwrap_or_else(|| panic!("{server}: its first tool cannot be looked up"));
    let listed = first
        .iter()
        .find(|tool| tool.name == one.name)
        .unwrap_or_else(|| panic!("{server}: looked up a tool it does not list"));
    assert!(
        Arc::ptr_eq(&one.input_schema, &listed.input_schema),
        "{server}: a single lookup of `{}` flattened it again",
        one.name
    );
}

#[tokio::test]
async fn every_server_builds_its_tool_list_once_and_its_clones_share_it() {
    let ckan = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    let first = ckan.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-opendata-mcp",
        &first,
        &ckan.clone().tool_router_surface(),
        name.and_then(|name| ckan.get_tool(&name)),
    );

    let ins = tn_ins_client::InsMcpServer::new().expect("INS server");
    let first = ins.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-ins-mcp",
        &first,
        &ins.clone().tool_router_surface(),
        name.and_then(|name| ins.get_tool(&name)),
    );

    let env = tn_html_crawl::EnvironnementMcpServer::new().expect("environment server");
    let first = env.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-environnement-mcp",
        &first,
        &env.clone().tool_router_surface(),
        name.and_then(|name| env.get_tool(&name)),
    );

    let interieur = tn_html_crawl::InterieurMcpServer::new().expect("interior server");
    let first = interieur.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-interieur-mcp",
        &first,
        &interieur.clone().tool_router_surface(),
        name.and_then(|name| interieur.get_tool(&name)),
    );

    let publications = tn_publications::PublicationsMcpServer::new().expect("publications server");
    let first = publications.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-publications-mcp",
        &first,
        &publications.clone().tool_router_surface(),
        name.and_then(|name| publications.get_tool(&name)),
    );

    let geo = tn_geo_server::GeoMcpServer::new();
    let first = geo.tool_router_surface();
    let name = first.first().map(|tool| tool.name.to_string());
    reused(
        "tn-geo-mcp",
        &first,
        &geo.clone().tool_router_surface(),
        name.and_then(|name| geo.get_tool(&name)),
    );
}
