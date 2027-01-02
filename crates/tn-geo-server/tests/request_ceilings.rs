//! Each tool of the geography program, called once, against its line in
//! `tests/conformance/golden/request-ceilings.txt` (#362, #744).
//!
//! The tools here answer from tables in the program, so the ceiling of each is 0. What proves it
//! is that the crate has nothing to send a request with: a module that names an HTTP client fails
//! the second test, and its tools then need a counting server as in the other crates.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use rmcp::handler::server::wrapper::Parameters;
use tn_geo_server::GeoMcpServer;
use tn_geo_server::areas::FindAreasArgs;
use tn_geo_server::containing::ContainingArgs;
use tn_geo_server::documents::{AreaFetchArgs, AreaSearchArgs};
use tn_geo_server::layers::ListLayersArgs;

fn ceiling(tool: &str) -> usize {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/golden/request-ceilings.txt");
    std::fs::read_to_string(path)
        .expect("the golden table")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next() == Some("tn-geo-mcp") && parts.next() == Some(tool))
                .then(|| parts.nth(1).expect("a ceiling").parse().expect("a number"))
        })
        .unwrap_or_else(|| panic!("no line for tn-geo-mcp {tool}"))
}

#[tokio::test]
async fn every_tool_answers_with_no_network_and_its_ceiling_says_so() {
    let server = GeoMcpServer::new();

    let found = server
        .find_administrative_areas(Parameters(FindAreasArgs {
            query: Some("Sousse".to_owned()),
            ..FindAreasArgs::default()
        }))
        .await
        .expect("an answer");
    assert!(found.0.data.matched > 0);
    assert_eq!(ceiling("find_administrative_areas"), 0);

    let holds = server
        .find_containing_areas(Parameters(ContainingArgs {
            latitude: 36.8008,
            longitude: 10.1800,
            level: None,
        }))
        .await
        .expect("an answer");
    assert_eq!(holds.0.data.governorates.map_or(0, |found| found.len()), 1);
    assert_eq!(ceiling("find_containing_areas"), 0);

    let layers = server
        .list_geographic_layers(Parameters(ListLayersArgs::default()))
        .await
        .expect("an answer");
    assert!(!layers.0.data.layers.is_empty());
    assert_eq!(ceiling("list_geographic_layers"), 0);

    let hits = server
        .search(Parameters(AreaSearchArgs {
            query: "Sousse".to_owned(),
        }))
        .await
        .expect("an answer");
    assert_eq!(ceiling("search"), 0);
    let id = hits.0.results.first().expect("a hit").id.clone();
    let document = server
        .fetch(Parameters(AreaFetchArgs { id }))
        .await
        .expect("a document");
    assert!(document.0.text.contains("Sousse"));
    assert_eq!(ceiling("fetch"), 0);
}

#[test]
fn the_crate_has_nothing_to_send_a_request_with() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read = 0;
    for entry in std::fs::read_dir(src).expect("the sources").flatten() {
        let source = std::fs::read_to_string(entry.path()).expect("a source file");
        assert!(
            !source.contains("HttpClient"),
            "{} names an HTTP client: count its requests against a local server and state the \
             ceiling in request-ceilings.txt",
            entry.path().display()
        );
        read += 1;
    }
    assert!(read > 4, "only {read} files were read");
}
