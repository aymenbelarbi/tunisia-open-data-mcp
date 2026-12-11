//! The two-tool door, against real portals: search, copy an id, read it back.
//!
//! ```sh
//! cargo test -p tn-conformance --features live-tests --test deep_research_live -- --ignored --nocapture
//! ```
//!
//! # What only this can prove
//!
//! `client_simulation.rs` proves `search` answers in the contract's shape and
//! that `fetch` refuses an id from somewhere else. Both run with the network
//! unplugged, and neither can prove the thing the pair exists for: that an id
//! **this server issued** is one **this server accepts**.
//!
//! Nothing offline can. The id's key is a portal's own primary key — a CKAN
//! UUID, a scraped agency name, an interior-ministry slug — so an id that round
//! trips is a fact about a real row, and a test with no row has nothing to
//! carry through.
//!
//! # The id is copied, never rebuilt
//!
//! Every assertion below takes `results[0].id` as a string and sends that string
//! back. A test that reassembled `portal:kind:key` from parts would prove only
//! that the test agrees with itself, while the interesting failure — `search`
//! emitting a key `fetch` cannot resolve — passed straight through it. The whole
//! trip goes through JSON in both directions for the same reason: `search` and
//! `fetch` exist for clients that speak nothing else.
//!
//! # A `curl` probe is not a measurement of what this code can reach
//!
//! Worth writing down, because it very nearly scoped this file to three
//! portals instead of five.
//!
//! Before these tests existed, `curl https://<host>/` was run against all seven
//! portals from the machine they were written on. DNS resolved everywhere.
//! Three answered — `catalog.agridata.tn`, `catalogue-data.transport.tn`,
//! `www.environnement.gov.tn` — and four did not: `catalog.data.gov.tn` and
//! `opendata.interieur.gov.tn` with *certificate not OK*, `dataportal.ins.tn`
//! and `www.openculture.gov.tn` at TLS connect. The obvious reading was that
//! this file could only cover the three, and it was wrong.
//!
//! **Every one of these tests passes.** `tn_http` does not use the system trust
//! store: it carries a vendored Sectigo intermediate and a TunTrust anchor and
//! builds a `TlsProfile` per host. `curl` on the same machine, through the same
//! network, has neither. So the failures measured `curl`'s configuration, and
//! this code's reach is a different question with a different answer — one that
//! only running it can give.
//!
//! Two things follow. Nothing from that probe belongs in
//! `docs/07-reference/RECON-2026-08.md`, which is the evidence base for what the
//! *portals* do. And a portal that does not answer here is worth one more look
//! before it is called down, because the pin refusing an intercepting proxy's
//! certificate is the pin *working* — the reasoning `tuntrust_chain.rs` already
//! carries about tests that once blamed their environment.
//!
//! # Skipping is not passing
//!
//! Every test here returns early and **green** when a portal does not answer —
//! the convention `crates/tn-ckan-server/tests/common/mod.rs` explains at
//! length. These are ministry websites that go down, and a suite that fails
//! whenever one does is a suite people stop running. The cost is that a skip
//! looks like a pass, so each one says so on stdout under `--nocapture`, and
//! **a skipped run is not evidence the tools work.**

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::sync::Arc;

use rmcp::model::ProtocolVersion;
use serde_json::Value;
use tn_ckan_server::{CkanMcpServer, PortalId, PortalRegistry};

mod common;

use common::{Client, call_one, connect, text_of};

/// The revision to drive these at.
///
/// One, not three. `client_simulation.rs` covers the negotiation matrix
/// offline; repeating it here would triple the load on a government portal to
/// re-prove something that needs no portal at all.
const REVISION: ProtocolVersion = ProtocolVersion::V_2025_06_18;

// Each test passes its own query rather than sharing one, and the environment
// ministry is why. `eau` matches thousands of rows on the CKAN portals and
// **nothing at all** there: that catalogue is seven agency workbooks whose
// searchable text is an agency code, a file name and a French label, and not one
// of the seven contains those three letters. The first run of this file printed
// `eau matched no documents; skipping the fetch` and passed — a green test that
// had exercised nothing, on the one server whose key is scraped rather than
// issued and therefore the one most worth exercising.
//
// So each query is chosen to match something structural: `inventaire` is in
// every environment file name by the ministry's own URL scheme. Which is what
// makes an empty result below a finding rather than a shrug.

/// The JSON a tool answered with, or why it did not.
///
/// The refusal is *returned* rather than panicked on, and that distinction is
/// the whole reason this helper exists. `fetch` rejecting an id it cannot read
/// arrives as an `isError` tool result (MCP-06 made `InvalidArguments` one), and
/// at the level of this helper a refusal and a broken server both come back as
/// "no document". Only the caller knows which it is asking about, so only the
/// caller can say what a refusal means. An earlier version panicked here, and the most important
/// message in this file was unreachable: breaking `search` so it emitted a slug
/// instead of a UUID failed with *"failed as a protocol error"* instead of
/// naming the round trip.
async fn ask(client: &Client, tool: &str, argument: &str, value: &str) -> Result<Value, String> {
    match call_one(client, tool, argument, value).await {
        Ok(result) if result.is_error == Some(true) => {
            Err(format!("tool error: {:.300}", text_of(&result)))
        }
        Ok(result) => {
            let text = text_of(&result);
            serde_json::from_str(&text)
                .map_err(|e| format!("answered with non-JSON: {e}: {text:.200}"))
        }
        Err(e) => Err(format!("refused the request: {e}")),
    }
}

/// Search, take the first id **verbatim**, fetch it, and read the document.
///
/// The one function every test here calls, so the "copied, never rebuilt" rule
/// is written once and visible in one place.
async fn round_trip(server: &str, client: &Client, query: &str) {
    // A search that cannot answer is a portal that is not answering, which is a
    // normal Tuesday here — skip, loudly, per the module note.
    let hits = match ask(client, "search", "query", query).await {
        Ok(hits) => hits,
        Err(why) => {
            println!("{server}: search could not answer ({why}); skipping rather than failing");
            return;
        }
    };

    let results = hits
        .get("results")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{server}: search answered without a `results` array: {hits}"));

    // Each hit cites its own record (TOOL-07): every hit citing the same bare API
    // endpoint named the portal, not the source. INS has no page per cube, so its hits
    // carry no `url` and are not counted.
    let urls: Vec<&str> = results
        .iter()
        .filter_map(|hit| hit.get("url").and_then(Value::as_str))
        .collect();
    let distinct: std::collections::BTreeSet<&str> = urls.iter().copied().collect();
    assert_eq!(
        distinct.len(),
        urls.len(),
        "{server}: two hits cite the same URL, so a citation cannot tell them apart: {urls:?}"
    );

    // Not a skip. `search` answering means the catalogue was reachable, and
    // every query here is chosen to match something structural — so zero hits
    // is the catalogue having changed shape, which is the drift these servers
    // exist to surface. A skip would hide it behind a green test.
    let first = results.first().unwrap_or_else(|| {
        panic!(
            "{server}: the catalogue answered and `{query}` matched nothing. That query was \
             picked because it cannot miss on an unchanged catalogue, so this is upstream \
             drift rather than an unlucky search."
        )
    });

    // Verbatim. See the module note — reassembling this from parts would make
    // the test agree with itself and prove nothing about the server.
    let id = first
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{server}: a search hit has no `id`: {first}"))
        .to_owned();

    println!("{server}: {} hits, fetching `{id}`", results.len());

    // No skip here, and that asymmetry with `search` above is deliberate. The
    // portal answered a moment ago, so a refusal now is not the portal being
    // down — it is this server declining an id it issued itself, which is the
    // one failure the two-tool contract cannot absorb: a deep-research client
    // can do nothing but copy the id it was given.
    let document = ask(client, "fetch", "id", &id).await.unwrap_or_else(|why| {
        panic!(
            "{server}: `{id}` came out of this server's own `search`, and its own \
                 `fetch` would not read it back — {why}"
        )
    });

    assert_eq!(
        document.get("id").and_then(Value::as_str),
        Some(id.as_str()),
        "{server}: fetch echoed a different id than it was asked for, so a client cannot \
         correlate the answer with its request: {document:.300}"
    );

    let text = document
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{server}: the document has no `text`: {document:.300}"));
    assert!(
        !text.trim().is_empty(),
        "{server}: fetch returned an empty document for `{id}`. A deep-research client shows \
         `text` to the model and has nothing else to show."
    );

    // Provenance moved into `metadata` rather than being dropped — the whole
    // argument in `tn_mcp_common::discovery`'s module note. If it were dropped,
    // this path would be the one place in the family that answers without
    // saying where the answer came from.
    let portal = document
        .pointer("/metadata/portal")
        .and_then(Value::as_str)
        .unwrap_or_else(|| {
            panic!("{server}: the document carries no `metadata.portal`: {document:.300}")
        });
    assert!(
        id.starts_with(&format!("{portal}:")),
        "{server}: the document says it came from `{portal}` and its id says `{id}`"
    );
}

/// A CKAN server fronting `portals`, or `None` if none of them answered.
async fn ckan(name: &'static str, portals: &[PortalId]) -> Option<CkanMcpServer> {
    let registry = PortalRegistry::connect(portals).await;
    let up: Vec<&str> = registry
        .snapshot()
        .into_iter()
        .filter(|portal| portal.status.is_available())
        .map(|portal| portal.profile.id.as_str())
        .collect();

    if up.is_empty() {
        println!(
            "{name}: none of {:?} answered; skipping rather than failing",
            portals.iter().map(|p| p.as_str()).collect::<Vec<_>>()
        );
        return None;
    }
    println!("{name}: fronting {up:?}");
    Some(CkanMcpServer::new(name, Arc::new(registry)))
}

/// agridata and transport, which is what a TLS-intercepted network can reach.
#[tokio::test]
#[ignore = "searches and fetches from two live CKAN portals"]
async fn a_ckan_id_survives_the_trip_from_search_to_fetch() {
    let Some(server) = ckan(
        "tn-opendata-mcp",
        &[PortalId::Agridata, PortalId::Transport],
    )
    .await
    else {
        return;
    };
    let client = connect(server, REVISION).await;
    round_trip("tn-opendata-mcp", &client, "eau").await;
    let _ = client.cancel().await;
}

/// The national catalog, whose ids are the reason the portal is in the id.
///
/// Separate from the test above rather than folded into it: the slug
/// `station-climatique-…-fieldclimate` exists on `data-gov-tn` **and** on
/// `agridata` with different UUIDs, which is the fixture `id.rs` cites as the
/// reason CKAN keys are UUIDs and never slugs. When this portal is reachable,
/// this is the test that walks that ground.
#[tokio::test]
#[ignore = "searches and fetches from the national catalog"]
async fn a_national_catalog_id_survives_the_same_trip() {
    let Some(server) = ckan("tn-datagovtn-mcp", &[PortalId::DataGovTn]).await else {
        return;
    };
    let client = connect(server, REVISION).await;
    round_trip("tn-datagovtn-mcp", &client, "eau").await;
    let _ = client.cancel().await;
}

/// The environment ministry, whose key is scraped rather than issued.
///
/// The interesting one. Every other key here is a portal's own primary key,
/// validated upstream; this is a filename stem pulled off a web page, and
/// `EnvironnementMcpServer::search` drops any workbook whose agency will not
/// make a well-formed id. So a page redesign that changed
/// `inventaire_ANPE.xlsx` to something with a space in it would empty `search`
/// silently, and only a live run would see it.
#[tokio::test]
#[ignore = "crawls the environment ministry's inventory page"]
async fn a_scraped_environment_key_survives_the_same_trip() {
    let server = tn_html_crawl::EnvironnementMcpServer::new().expect("environment server");
    let client = connect(server, REVISION).await;
    round_trip("tn-environnement-mcp", &client, "inventaire").await;
    let _ = client.cancel().await;
}

/// The interior ministry, whose portal answers an unknown address with `200`.
#[tokio::test]
#[ignore = "crawls opendata.interieur.gov.tn"]
async fn an_interior_slug_survives_the_same_trip() {
    let server = tn_html_crawl::InterieurMcpServer::new().expect("interior server");
    let client = connect(server, REVISION).await;
    round_trip("tn-interieur-mcp", &client, "eau").await;
    let _ = client.cancel().await;
}

/// INS, whose keys are cube identifiers.
#[tokio::test]
#[ignore = "hits the live INS portal"]
async fn an_ins_cube_id_survives_the_same_trip() {
    let server = tn_ins_client::InsMcpServer::new().expect("INS server");
    let client = connect(server, REVISION).await;
    round_trip("tn-ins-mcp", &client, "eau").await;
    let _ = client.cancel().await;
}
