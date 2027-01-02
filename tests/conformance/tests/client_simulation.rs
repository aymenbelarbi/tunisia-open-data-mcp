//! Every server, driven as an old client would drive it.
//!
//! # The claim this exists to check
//!
//! "Works with any MCP client" was, until this file, a hope. The suite next
//! door — `client_portability.rs` — reads what a server *advertises*, which is
//! the right check for schema shape and the wrong one for everything a client
//! does at runtime. This drives a real client through a real handshake and a
//! real `tools/call`, over an in-memory pipe, at every protocol revision the SDK
//! knows.
//!
//! # The five revisions, and why each is here
//!
//! | Version | Why it is in the list |
//! |---|---|
//! | `2024-11-05` | The first revision. No `structuredContent`, no `outputSchema` — a client here sees only `content`. |
//! | `2025-03-26` | Where Streamable HTTP and tool annotations arrive; still no structured output. |
//! | `2025-06-18` | Where structured output arrives, and where most deployed clients are. |
//! | `2025-11-25` | The newest revision with an `initialize` handshake. |
//! | `2026-07-28` | What these servers *prefer*, pinned by `ServerIdentity`. Stateless: connected through `server/discover`. |
//!
//! [`REVISIONS`] is checked against `ProtocolVersion::KNOWN_VERSIONS`, so a revision
//! a future SDK learns joins this suite or fails it, rather than going untested
//! (MCP-02 found `2025-03-26` missing).
//!
//! The pin to `2026-07-28` is the interesting one. It is a preference, not a
//! floor: `ServerIdentity`'s own documentation says older clients still
//! negotiate, and nothing checked that. If a future change narrowed
//! `supported_protocol_versions` to the pinned revision — a one-line, entirely
//! plausible change — every client older than 2026 would stop connecting, and
//! the only symptom would be in the field.
//!
//! # No network, and no `structuredContent`
//!
//! Servers are built with nothing to connect to, which is a supported state
//! rather than a compromise: `PortalRegistry::connect(&[])` must serve when
//! every portal is down. And the assertions read `content[0].text` and never
//! `structuredContent`, because that is precisely what a 2024-11-05 client can
//! see — reading the structured field would test the modern path twice and the
//! old path never.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, ProtocolVersion};

mod common;

use common::{Client, arguments, connect, text_of};

/// The revisions a client might arrive speaking. See the module note.
const REVISIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2024_11_05,
    ProtocolVersion::V_2025_03_26,
    ProtocolVersion::V_2025_06_18,
    // The newest revision with an `initialize` handshake, and what most
    // deployed clients speak.
    ProtocolVersion::V_2025_11_25,
    // Stateless: connected through `server/discover`, not `initialize`.
    ProtocolVersion::V_2026_07_28,
];

/// One CKAN server with no portals, which is the offline-supported state.
async fn ckan() -> tn_ckan_server::CkanMcpServer {
    tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    )
}

/// The suite covers every revision the SDK can speak, not a hand-picked few.
#[test]
fn every_revision_the_sdk_knows_is_simulated() {
    let tested: Vec<&str> = REVISIONS.iter().map(ProtocolVersion::as_str).collect();
    let known: Vec<&str> = ProtocolVersion::KNOWN_VERSIONS
        .iter()
        .map(ProtocolVersion::as_str)
        .collect();
    assert_eq!(
        tested, known,
        "a revision the SDK negotiates is not simulated here, so nothing checks that a \
         client speaking it can connect"
    );
}

/// Every server answers a client four protocol revisions older than its pin.
#[tokio::test]
async fn every_server_negotiates_down_to_the_first_revision() {
    for version in REVISIONS {
        for (name, negotiated) in negotiations(version.clone()).await {
            assert_eq!(
                negotiated.as_str(),
                version.as_str(),
                "{name} would not meet a client asking for {}; it answered {}. \
                 The `2026-07-28` pin in `ServerIdentity` is a preference, not a floor — \
                 narrowing `supported_protocol_versions` to it disconnects every client \
                 older than 2026, and the only symptom is in the field.",
                version.as_str(),
                negotiated.as_str()
            );
        }
    }
}

/// A connected client per server type, all four, at one client revision.
///
/// One function rather than four blocks because `connect` erases the server
/// type: whatever it is handed, it returns the same
/// `RunningService<RoleClient, ClientConfig>`. Every test below iterates this, so
/// a fifth server joins the suite by joining this list.
async fn clients(version: ProtocolVersion) -> Vec<(&'static str, Client)> {
    vec![
        (
            "tn-opendata-mcp",
            connect(ckan().await, version.clone()).await,
        ),
        (
            "tn-ins-mcp",
            connect(
                tn_ins_client::InsMcpServer::new().expect("INS server"),
                version.clone(),
            )
            .await,
        ),
        (
            "tn-environnement-mcp",
            connect(
                tn_html_crawl::EnvironnementMcpServer::new().expect("environment server"),
                version.clone(),
            )
            .await,
        ),
        (
            "tn-interieur-mcp",
            connect(
                tn_html_crawl::InterieurMcpServer::new().expect("interior server"),
                version.clone(),
            )
            .await,
        ),
        (
            "tn-publications-mcp",
            connect(
                tn_publications::PublicationsMcpServer::new().expect("publications server"),
                version.clone(),
            )
            .await,
        ),
        (
            "tn-geo-mcp",
            connect(tn_geo_server::GeoMcpServer::new(), version).await,
        ),
    ]
}

/// The negotiated version each server reports, for one client revision.
async fn negotiations(version: ProtocolVersion) -> Vec<(&'static str, ProtocolVersion)> {
    let mut out = Vec::new();
    for (name, client) in clients(version).await {
        out.push((name, peer_version(&client)));
        let _ = client.cancel().await;
    }
    out
}

fn peer_version(client: &Client) -> ProtocolVersion {
    client
        .peer_info()
        .expect("the server sent its info")
        .protocol_version
        .clone()
}

/// A tool answer is readable without understanding structured output.
///
/// `list_portals` needs no network and no arguments, which is what makes it the
/// probe: any failure here is the protocol path, not a portal.
///
/// The assertion deliberately never touches `structuredContent`. A client on
/// `2024-11-05` has no such field, and if `content` were ever left empty —
/// which is what happens if a tool returns structured output alone — that
/// client would receive a successful, entirely blank answer.
#[tokio::test]
async fn a_tool_answer_is_readable_without_structured_content() {
    for version in REVISIONS {
        let client = connect(ckan().await, version.clone()).await;

        let result = client
            .call_tool(CallToolRequestParams::new("list_portals"))
            .await
            .expect("the call completes");

        assert_ne!(
            result.is_error,
            Some(true),
            "list_portals failed at {}",
            version.as_str()
        );

        let text = result
            .content
            .iter()
            .filter_map(|c| c.as_text().map(|t| t.text.as_str()))
            .collect::<String>();

        assert!(
            !text.trim().is_empty(),
            "at {} the answer carried no text content, so a client without \
             `structuredContent` would show the model an empty successful result",
            version.as_str()
        );
        // The whole answer, not a summary of it. `data` is empty here because
        // the registry was built with no portals — that is the offline state,
        // and an empty list is a real answer. What matters is that the *shape*
        // arrives: a client with no `structuredContent` must be able to parse
        // this text and find everything the modern client is handed.
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| {
            panic!(
                "at {} the text is not JSON: {e}: {text:.200}",
                version.as_str()
            )
        });
        assert!(
            parsed.get("data").is_some() && parsed.get("source").is_some(),
            "at {} the text content is not the whole envelope: {text:.200}",
            version.as_str()
        );

        let structured = result.structured_content.as_ref();
        if let Some(structured) = structured {
            assert_eq!(
                &parsed,
                structured,
                "at {} the text and the structured content disagree, so the two \
                 halves of this family's clients are being told different things",
                version.as_str()
            );
        }

        let _ = client.cancel().await;
    }
}

/// And the surface a client is offered is the same at every revision.
///
/// A server that advertised fewer tools to an older client would be a subtler
/// version of not supporting it at all.
#[tokio::test]
async fn the_tool_surface_does_not_shrink_for_an_older_client() {
    let mut seen: Option<Vec<String>> = None;

    for version in REVISIONS {
        let client = connect(ckan().await, version.clone()).await;
        let mut names: Vec<String> = client
            .list_all_tools()
            .await
            .expect("tools/list answers")
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();

        match &seen {
            None => seen = Some(names),
            Some(first) => assert_eq!(first, &names, "the surface differs at {}", version.as_str()),
        }
        let _ = client.cancel().await;
    }

    assert!(
        seen.is_some_and(|names| !names.is_empty()),
        "no tools were listed at any revision, so this proves nothing"
    );
}

// ------------------------------------------------ the two-tool door, called
//
// `client_portability.rs` reads what `search` and `fetch` *advertise* — the
// names, the single string argument, the schema subset. Nothing called them.
// Eight tools across four servers went in with their whole runtime path
// unexercised, and the property they exist for is a runtime one: an id `search`
// hands out is an id `fetch` takes back.
//
// # Only one of these four servers can be asked a question offline
//
// **CKAN is the exception, and the rest of this suite is built on it.**
// `PortalRegistry::connect(&[])` is a supported state, so `search` iterates zero
// portals and answers `{"results": []}` with no request made. The other three
// have no such state: `InsMcpServer`, `EnvironnementMcpServer` and
// `InterieurMcpServer` each consult their catalogue before they can answer
// anything, and consulting it means a request to a ministry website.
//
// The first version of this file ignored that and asserted `search`'s shape on
// all four. It passed — and took **44 seconds**, because it was firing nine
// real requests at `dataportal.ins.tn`, `www.environnement.gov.tn` and
// `opendata.interieur.gov.tn` on every `cargo test --workspace`. That is the
// defect `live_gating.rs` was written for, arriving from a direction that guard
// cannot see: it checks that tests *inside* a `live-tests` gate carry
// `#[ignore]`, and a test with no gate at all is outside its reach.
//
// So the split below is not fastidiousness, it is the rule:
//
// - **`fetch`'s refusal is offline on all four.** Every server compares the
//   id's portal segment against its own *before* looking anything up, so a
//   foreign id is refused with no request made. Measured: well under a second.
// - **`search`'s shape is asserted on CKAN only.** The other three are covered
//   by `deep_research_live.rs`, gated and `#[ignore]`d, where hitting a portal
//   is the point and the person running it meant to.
//
// Anything added here gets the same question asked of it: can it answer with
// the network unplugged? If not, it belongs in the live file.

use rmcp::ServiceError;

/// With no portal available, `search` is a retryable tool error, at every revision.
///
/// Until #150 it answered `{"results": []}` as a success here, which a client reads as
/// "Tunisia publishes nothing on this". The contract's `results` shape is asserted by the
/// unit tests of `tn_ckan_server` (they have a portal that answers) and, against the real
/// portals, by `deep_research_live.rs`.
///
/// CKAN only, and read the banner above for why: it is the one server here that can be
/// driven with the network unplugged.
#[tokio::test]
async fn search_with_no_portal_available_is_a_retryable_error() {
    for version in REVISIONS {
        let client = connect(ckan().await, version.clone()).await;

        let result = client
            .call_tool(
                CallToolRequestParams::new("search").with_arguments(arguments("query", "eau")),
            )
            .await
            .unwrap_or_else(|e| {
                panic!(
                    "search failed as a protocol error at {}, so a client cannot tell a \
                     portal outage from a broken server: {e}",
                    version.as_str()
                )
            });

        assert_eq!(
            result.is_error,
            Some(true),
            "search answered a success at {} with no portal available: {:.300}",
            version.as_str(),
            text_of(&result)
        );
        let text = text_of(&result);
        assert!(
            text.contains("No portal") && text.contains("retry"),
            "the refusal should say no portal answered and that retrying can help: {text:.300}"
        );

        let _ = client.cancel().await;
    }
}

/// An id from somewhere else is refused, on every server, with no lookup.
///
/// The failure this guards is the worst shape a defect can take: `fetch`
/// resolving an unrecognised portal against a default would return a real
/// document that is the *wrong* document, and look exactly like success.
/// `tn_mcp_common::id` exists for this, and `CkanMcpServer::configured_portal`
/// carries the note about deliberately not using `portal_or_default`.
///
/// Offline on purpose: the portal check runs before anything is fetched, so
/// this is the half of the two-tool door that a machine with no network still
/// proves.
#[tokio::test]
async fn fetch_refuses_an_id_from_another_server_rather_than_resolving_it() {
    // A well-formed id for a portal no server in this family fronts, and two
    // that are not ids at all. All three must be refused by name, not by
    // reaching a portal and finding nothing.
    let strangers = [
        "somewhere-else:dataset:0123abcd-0000-0000-0000-000000000000",
        "not-an-id",
        "data-gov-tn:parcel:0123abcd",
    ];

    // At every revision: MCP-06 made these tool errors, and a revision this skipped
    // is one where nothing checked a client could read the refusal.
    for version in REVISIONS {
        for (name, client) in clients(version.clone()).await {
            // A well-formed id for this server's own portal and kind, with a key its
            // `search` could not have issued. The server checks the key, and must
            // answer with `fetch`'s remedy, not a named tool's — a client that has
            // only `search` and `fetch` cannot follow `get_dataset_metadata`.
            // The statistics and environment servers can only tell a forged key by
            // asking the portal, so they are not offline cases here; their `fetch`
            // refusals are `describe_ins_cube`'s and `read_environment_inventory`'s.
            let forged: &[&str] = match name {
                "tn-opendata-mcp" => &["data-gov-tn:dataset:referentiel-national-d-arret"],
                "tn-interieur-mcp" => &["interieur:dataset:Not_A_Slug"],
                "tn-geo-mcp" => &["ins:area:99"],
                _ => &[],
            };
            for stranger in strangers.iter().chain(forged).copied() {
                let outcome = client
                    .call_tool(
                        CallToolRequestParams::new("fetch")
                            .with_arguments(arguments("id", stranger)),
                    )
                    .await;

                // A tool error, not a JSON-RPC `-32602` (MCP-06): a protocol error
                // carries a message and nothing else, and many clients do not show
                // the model even that — so the one sentence it can act on, where
                // ids come from, would never reach it.
                let message = match outcome {
                    Err(ServiceError::McpError(e)) => panic!(
                        "{name} / fetch(`{stranger}`) was refused as a protocol error, which a \
                     client may not show the model at all: {}",
                        e.message
                    ),
                    Err(other) => panic!("{name} / fetch(`{stranger}`) failed oddly: {other}"),
                    Ok(result) if result.is_error == Some(true) => text_of(&result),
                    Ok(result) => panic!(
                        "{name} / fetch accepted `{stranger}` and returned a document. An id \
                     this server did not issue must never resolve: {:.300}",
                        text_of(&result)
                    ),
                };

                assert!(
                    message.contains("search"),
                    "{name} / fetch(`{stranger}`) refused without telling the caller where ids \
                 come from, which is the one thing the model can act on: {message}"
                );
                // A forged key is refused by `fetch` itself, before any portal is asked:
                // offline, a refusal that waited for the portal would say the portal is
                // unreachable and hide which remedy it would have given.
                if forged.contains(&stranger) {
                    assert!(
                        message.contains("is not an id this server's `search` issued"),
                        "{name} / fetch(`{stranger}`) was not refused as an id `search` could \
                     not have issued: {message}"
                    );
                }
                // The refusal is an error message, not a catalogue, and it names no tool
                // but `search`. `edge.rs` makes the same assertion about the `401` body.
                for other in [
                    "read_tabular_resource",
                    "get_dataset_metadata",
                    "search_interior_datasets",
                    "get_interior_dataset",
                    "describe_ins_cube",
                    "list_ins_cubes",
                    "list_environment_inventories",
                    "read_environment_inventory",
                ] {
                    assert!(
                        !message.contains(other),
                        "{name} / fetch(`{stranger}`) at {} sends the model to `{other}`, \
                     which a search-and-fetch client cannot call: {message}",
                        version.as_str()
                    );
                }
            }

            let _ = client.cancel().await;
        }
    }
}

/// The portal tokens the servers emit are the ones `id.rs` documents.
///
/// `DocumentId::parse` deliberately does not resolve the portal segment — the
/// crate cannot know what portals exist, and says so. The consequence is that
/// the grammar in `id.rs`'s module note and the tokens the servers actually put
/// on the wire are two statements of one fact with nothing comparing them.
/// That is this repository's recurring shape, and it is the one it keeps paying
/// for.
///
/// **Neither side is retyped here.** The CKAN tokens come from
/// `PortalId::as_str` through `PortalId::ALL`; the three single-portal tokens
/// are read out of each server's own refusal message, which names the shape it
/// serves; and the documented set is parsed from `id.rs` on disk.
#[tokio::test]
async fn every_portal_token_a_server_emits_is_one_the_grammar_documents() {
    use std::collections::BTreeSet;

    let documented = documented_portal_tokens();
    assert_eq!(
        documented.len(),
        16,
        "the grammar in `id.rs` no longer lists eleven portals; if that is deliberate the \
         count here moves with it: {documented:?}"
    );

    let mut emitted: BTreeSet<String> = tn_ckan_server::PortalId::ALL
        .iter()
        .map(|p| p.as_str().to_owned())
        .collect();

    // The others do not expose their `PORTAL` const, and re-declaring it
    // here would be the copy this test exists to forbid. Their refusal names it
    // — offline, since the portal check precedes any lookup.
    for (name, client) in clients(ProtocolVersion::V_2025_06_18).await {
        if name == "tn-opendata-mcp" {
            let _ = client.cancel().await;
            continue;
        }
        let outcome = client
            .call_tool(
                CallToolRequestParams::new("fetch")
                    .with_arguments(arguments("id", "somewhere-else:dataset:x")),
            )
            .await;
        let message = match outcome {
            Err(ServiceError::McpError(e)) => e.message.to_string(),
            Ok(result) => text_of(&result),
            Err(other) => panic!("{name} / fetch failed oddly: {other}"),
        };
        let tokens = tokens_in(&message);
        assert!(
            !tokens.is_empty(),
            "{name} / the refusal no longer names the id shape it serves, so neither a model \
             nor this test can learn it: {message}"
        );
        emitted.extend(tokens);
        let _ = client.cancel().await;
    }

    let undocumented: Vec<&String> = emitted.difference(&documented).collect();
    assert!(
        undocumented.is_empty(),
        "these servers emit portal tokens the grammar in \
         `crates/tn-mcp-common/src/id.rs` does not list: {undocumented:?}. An id nothing \
         documents is one no reader can check and no second server could ever route."
    );

    let unemitted: Vec<&String> = documented.difference(&emitted).collect();
    assert!(
        unemitted.is_empty(),
        "the grammar lists portal tokens no server emits: {unemitted:?}. Either a server \
         stopped issuing them or the grammar outlived the portal."
    );
}

/// The portal alternatives from `id.rs`'s ABNF, read off disk.
fn documented_portal_tokens() -> std::collections::BTreeSet<String> {
    let source =
        std::fs::read_to_string(tn_conformance::root().join("crates/tn-mcp-common/src/id.rs"))
            .expect("id.rs is readable");

    let mut tokens = std::collections::BTreeSet::new();
    let mut inside = false;
    for line in source.lines() {
        let Some(text) = line.strip_prefix("//!") else {
            continue;
        };
        let text = text.trim();
        if text.starts_with("portal =") {
            inside = true;
        } else if inside && !text.starts_with('/') {
            // The continuation lines begin with `/`; anything else ends the rule.
            break;
        }
        if inside {
            for quoted in text.split('"').skip(1).step_by(2) {
                tokens.insert(quoted.to_owned());
            }
        }
    }
    assert!(
        !tokens.is_empty(),
        "no `portal =` rule found in `id.rs`; the grammar moved and this guard is now \
         checking nothing"
    );
    tokens
}

/// The portal segment of each `portal:kind:<…>` shape quoted in a refusal. A server that reads
/// several publishers names one for each.
fn tokens_in(message: &str) -> Vec<String> {
    let shape = |span: &str| {
        let mut parts = span.split(':');
        let portal = parts.next()?;
        let kind = parts.next()?;
        let rest = parts.next()?;
        (rest.starts_with('<')
            && matches!(kind, "dataset" | "resource" | "sheet" | "cube" | "area")
            && !portal.is_empty()
            && portal.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        .then(|| portal.to_owned())
    };
    message.split('`').filter_map(shape).collect()
}

/// A client that asks for `2026-07-28` through `initialize` is met at the newest
/// revision that still has the handshake.
///
/// `2026-07-28` has no `initialize`: a client of it discovers. A client that sends
/// `initialize` naming it anyway — an older client library told the newest version
/// string, or a proxy that rewrites it — must be met at `2025-11-25`, the newest
/// revision where the handshake it is performing exists, not refused and not told
/// a revision whose lifecycle it is not following (MCP-02).
#[tokio::test]
async fn an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake() {
    use rmcp::ServiceExt as _;

    async fn negotiated<S: rmcp::ServerHandler + Send + 'static>(server: S) -> ProtocolVersion {
        let (server_io, client_io) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let client = common::client_asking_for(ProtocolVersion::V_2026_07_28)
            .serve(client_io)
            .await
            .expect("the initialize handshake completes");
        let version = peer_version(&client);
        let _ = client.cancel().await;
        version
    }

    let answers = [
        ("tn-opendata-mcp", negotiated(ckan().await).await),
        (
            "tn-ins-mcp",
            negotiated(tn_ins_client::InsMcpServer::new().expect("INS server")).await,
        ),
        (
            "tn-environnement-mcp",
            negotiated(tn_html_crawl::EnvironnementMcpServer::new().expect("environment")).await,
        ),
        (
            "tn-interieur-mcp",
            negotiated(tn_html_crawl::InterieurMcpServer::new().expect("interior")).await,
        ),
        (
            "tn-publications-mcp",
            negotiated(tn_publications::PublicationsMcpServer::new().expect("publications server"))
                .await,
        ),
        (
            "tn-geo-mcp",
            negotiated(tn_geo_server::GeoMcpServer::new()).await,
        ),
    ];
    for (name, version) in answers {
        assert_eq!(
            version.as_str(),
            ProtocolVersion::LATEST_WITH_INITIALIZE.as_str(),
            "{name} answered an `initialize` naming 2026-07-28 with {}",
            version.as_str()
        );
    }
}

/// A modern client is told the tool list may be cached, by anyone, for five minutes.
///
/// The 2026-07-28 revision makes `ttlMs` and `cacheScope` required on `tools/list`
/// and `server/discover`. The SDK fills them when a server leaves them out, with
/// zero and private, which is correct for a surface that varies and wrong for one
/// compiled in: every modern client re-fetched a whole tool list on every
/// connection (MCP-03, MCP-20).
#[tokio::test]
async fn a_modern_client_is_told_the_surface_is_cacheable() {
    use rmcp::model::{CacheScope, RequestMetaObject};

    for (name, client) in clients(ProtocolVersion::V_2026_07_28).await {
        let list = client.list_tools(None).await.expect("tools/list");
        assert_eq!(
            list.ttl_ms,
            Some(tn_mcp_common::SURFACE_TTL_MS),
            "{name}: tools/list ttlMs"
        );
        assert_eq!(
            list.cache_scope,
            Some(CacheScope::Public),
            "{name}: tools/list cacheScope"
        );
        assert!(!list.tools.is_empty(), "{name} listed no tools");

        let found = client
            .discover(RequestMetaObject::new())
            .await
            .expect("server/discover");
        assert_eq!(
            found.ttl_ms,
            tn_mcp_common::SURFACE_TTL_MS,
            "{name}: discover ttlMs"
        );
        assert_eq!(
            found.cache_scope,
            CacheScope::Public,
            "{name}: discover cacheScope"
        );
        let _ = client.cancel().await;
    }
}

/// An older client is sent neither field: they do not exist in its revision.
#[tokio::test]
async fn an_older_client_is_not_sent_cache_hints() {
    for version in REVISIONS.iter().filter(|v| v.has_initialize()) {
        for (name, client) in clients(version.clone()).await {
            let list = client.list_tools(None).await.expect("tools/list");
            assert!(
                list.ttl_ms.is_none() && list.cache_scope.is_none(),
                "{name} sent a {} client fields its revision does not define",
                version.as_str()
            );
            let _ = client.cancel().await;
        }
    }
}

/// A method a server does not advertise is refused as not found (MCP-19).
///
/// Every server declares the tools capability; the CKAN family also declares resources,
/// for the one page `table_preview.rs` checks (ADR-0014). Nothing else is declared. Until
/// rmcp 3.11 the SDK's defaults still answered `resources/list`, `prompts/list` and the
/// rest with an empty `200`, so a client probing what a server offers got two
/// contradictory answers. rmcp now refuses them with `-32601` unless the capability is
/// declared; this keeps it that way, at every revision, on every server.
#[tokio::test]
async fn an_unadvertised_method_is_not_found() {
    use rmcp::ServiceError;
    use rmcp::model::ErrorCode;

    fn not_found<T: std::fmt::Debug>(
        outcome: Result<T, ServiceError>,
        name: &str,
        method: &str,
        version: &str,
    ) {
        match outcome {
            Err(ServiceError::McpError(error)) => assert_eq!(
                error.code,
                ErrorCode::METHOD_NOT_FOUND,
                "{name} answered {method} at {version} with {error:?}"
            ),
            other => panic!("{name} answered {method} at {version}: {other:?}"),
        }
    }

    for version in REVISIONS {
        for (name, client) in clients(version.clone()).await {
            let at = version.as_str();
            // The one server here that declares resources; what it serves is checked in
            // `table_preview.rs`.
            if name != "tn-opendata-mcp" {
                not_found(
                    client.list_resources(None).await,
                    name,
                    "resources/list",
                    at,
                );
                not_found(
                    client.list_resource_templates(None).await,
                    name,
                    "resources/templates/list",
                    at,
                );
            }
            not_found(client.list_prompts(None).await, name, "prompts/list", at);
            let _ = client.cancel().await;
        }
    }
}

/// An argument the tool does not take is refused by name, on every server (TOOL-08).
///
/// Every input schema says `additionalProperties: false`, and dispatch makes it true.
/// Until M11 a misspelt or invented argument was dropped without a word: a search
/// with `organisation` came back as an unfiltered search, a correct-looking answer
/// to a question nobody asked. `fetch` is asked on every server because every server
/// has it and it needs no portal; `list_portals` because it takes no arguments at all.
#[tokio::test]
async fn an_argument_the_tool_does_not_take_is_refused_by_name() {
    for version in REVISIONS {
        for (name, client) in clients(version.clone()).await {
            let mut sent = arguments("id", "not-an-id");
            sent.insert("organisation".into(), "x".into());
            let result = client
                .call_tool(CallToolRequestParams::new("fetch").with_arguments(sent))
                .await
                .unwrap_or_else(|e| panic!("{name}: refused as a protocol error: {e}"));
            assert_eq!(
                result.is_error,
                Some(true),
                "{name} accepted `organisation`"
            );
            let text = text_of(&result);
            assert!(
                text.contains("`organisation`") && text.contains("`id`"),
                "{name} at {}: the refusal must name the stray argument and the one \
                 `fetch` takes: {text}",
                version.as_str()
            );
            assert!(
                !text.contains("is not a document id"),
                "{name}: the tool ran before its arguments were checked: {text}"
            );
            let _ = client.cancel().await;
        }
        let client = connect(ckan().await, version.clone()).await;
        let result = client
            .call_tool(
                CallToolRequestParams::new("list_portals").with_arguments(arguments("lang", "fr")),
            )
            .await
            .expect("a tool error");
        assert_eq!(result.is_error, Some(true), "list_portals accepted `lang`");
        assert!(
            text_of(&result).contains("takes no arguments"),
            "{}",
            text_of(&result)
        );
        let _ = client.cancel().await;
    }
}

/// What a client is served is exactly what the conformance suite certifies.
///
/// Every surface test — schemas, annotations, the golden record — reads
/// `tool_router_surface`, and a client reads `tools/list`. Each server serves the one
/// from the other, and this is the check that it goes on doing so: compared whole, as
/// JSON, on every server, at the pinned revision and an older one (M11 review).
#[tokio::test]
async fn the_served_tool_list_is_the_certified_one() {
    let certified: std::collections::BTreeMap<&str, serde_json::Value> = tn_conformance::surfaces()
        .await
        .into_iter()
        .map(|s| {
            (
                s.server,
                serde_json::to_value(&s.tools).expect("serialises"),
            )
        })
        .collect();
    for version in [ProtocolVersion::V_2026_07_28, ProtocolVersion::V_2025_06_18] {
        for (name, client) in clients(version.clone()).await {
            let served = client.list_tools(None).await.expect("tools/list").tools;
            assert_eq!(
                Some(&serde_json::to_value(&served).expect("serialises")),
                certified.get(name),
                "{name} at {} serves a tool list other than the one the suite certifies",
                version.as_str()
            );
            let _ = client.cancel().await;
        }
    }
}

/// A malformed date or year is refused by the real tool, at once and offline (TOOL-12).
///
/// The schema states the shapes; this proves the tools enforce them, and do so before
/// any portal is asked — a refusal the model can act on should not wait on a slow
/// portal, or be replaced by its outage.
#[tokio::test]
async fn a_malformed_date_or_year_is_refused_before_any_portal_is_asked() {
    let ckan = connect(ckan().await, ProtocolVersion::V_2026_07_28).await;
    let mut climate = arguments("station", "Bizerte");
    climate.insert("from".into(), "2019/01/01".into());
    let refused = ckan
        .call_tool(CallToolRequestParams::new("get_climate_observations").with_arguments(climate))
        .await
        .expect("a tool error");
    assert_eq!(refused.is_error, Some(true));
    let text = text_of(&refused);
    assert!(
        text.contains("`from`") && text.contains("YYYY-MM-DD"),
        "{text}"
    );
    let _ = ckan.cancel().await;

    // An INS that counts who reaches it: the refusal must come before anything does.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let reached = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&reached);
    let accepting = tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            drop(socket);
        }
    });
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([base.trim_start_matches("http://")]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let ins = connect(
        tn_ins_client::InsMcpServer::over(
            tn_ins_client::InsClient::over(http, url::Url::parse(&base).expect("base")),
            tn_cache::Cache::in_memory(tn_cache::policy::presets::ins_catalogue()),
        ),
        ProtocolVersion::V_2026_07_28,
    )
    .await;
    let mut observations = serde_json::Map::new();
    observations.insert("indicators".into(), serde_json::json!(["x"]));
    observations.insert("from_year".into(), "14".into());
    let refused = ins
        .call_tool(CallToolRequestParams::new("get_ins_observations").with_arguments(observations))
        .await
        .expect("a tool error");
    assert_eq!(refused.is_error, Some(true));
    let text = text_of(&refused);
    assert!(
        text.contains("`from_year`") && text.contains("four digits"),
        "{text}"
    );
    assert_eq!(
        reached.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "INS was asked before the year was checked"
    );
    let _ = ins.cancel().await;
    accepting.abort();
}
