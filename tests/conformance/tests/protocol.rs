//! Protocol conformance across every server in the family.
//!
//! # Why this suite exists
//!
//! Most MCP regressions are protocol-shape deviations, not business-logic bugs:
//! a tool renamed, a description that stops explaining the choice, an output
//! schema quietly dropped, a result envelope that loses its provenance on one
//! server but not the others. Each is invisible to a per-crate test — the crate
//! still passes — and each degrades every client.
//!
//! So the checks here are deliberately **cross-cutting**: they compare servers
//! against each other and against one written-down contract, rather than
//! re-testing what each crate already tests about itself.
//!
//! # No network
//!
//! Every server is built in-process with nothing to connect to. That is not a
//! compromise: `PortalRegistry::connect(&[])` is a supported state — the
//! bundled server must serve when every portal is down — so the tool surface,
//! schemas and identity are all available without a single request. A
//! conformance suite that needed live portals would be a suite that stops
//! running the day a portal does.
//!
//! # What this does not check
//!
//! Full JSON Schema validation of responses against declared schemas. The
//! schemas are *derived* from the Rust types by `schemars` and the responses
//! are *serialized* from those same types, so conformance between them holds by
//! construction; adding a validator would test `serde` and `schemars`, not this
//! project. What is checked instead is everything that derivation does **not**
//! guarantee: naming, description quality, envelope consistency across servers,
//! and determinism.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;

use tn_conformance::surfaces;

mod common;

/// One binary's whole advertised contract: its tools and what it says at `initialize`.
struct Contract {
    server: String,
    tools: Vec<rmcp::model::Tool>,
    instructions: String,
    capabilities: serde_json::Value,
}

/// All ten shipped binaries: the five recommended servers, then the four single-portal
/// ones, which are the bundle's router with routes removed and instructions rewritten.
async fn contracts() -> Vec<Contract> {
    use rmcp::ServerHandler as _;
    let mut all: Vec<Contract> = surfaces()
        .await
        .into_iter()
        .map(|s| Contract {
            server: s.server.to_owned(),
            tools: s.tools,
            capabilities: serde_json::to_value(&s.info.capabilities).expect("serialises"),
            instructions: s.info.instructions.unwrap_or_default(),
        })
        .collect();
    for (name, portal) in common::BINARIES {
        let server = common::single_portal_server(name, portal);
        all.push(Contract {
            server: name.to_owned(),
            tools: server.tool_router_surface(),
            capabilities: serde_json::to_value(&server.get_info().capabilities)
                .expect("serialises"),
            instructions: server.get_info().instructions.unwrap_or_default(),
        });
    }
    all
}

// ------------------------------------------------------------------- naming

#[tokio::test]
async fn every_tool_name_is_lowercase_snake_case() {
    // The SEP allows `[A-Za-z0-9_.-]`; this family narrows to snake_case so the
    // catalogue reads as one surface rather than three.
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let name = tool.name.as_ref();
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{}: `{name}` is not lowercase snake_case",
                surface.server
            );
            assert!(
                (3..=64).contains(&name.len()),
                "{}: `{name}` has an implausible length",
                surface.server
            );
        }
    }
}

#[tokio::test]
async fn tool_names_are_unique_within_and_across_servers() {
    // The bundled server may one day compose these routers. Two tools sharing a
    // name would silently shadow one another at that point.
    //
    // `search` and `fetch` are declared by all six servers and are exempt,
    // because their names are not this project's to choose: the deep-research
    // contract fixes them. **The hazard above is not thereby resolved, only
    // recorded.** If these routers are ever composed, four `search` tools
    // cannot be renamed apart — they would have to be merged into one that fans
    // out across the composed portals, which is a design decision and not a
    // rename. That is the debt this exemption carries.
    //
    // What the four `search` tools return is held against the typed tools they mirror
    // by `search_fetch_consistency.rs`, with its three standing differences (#217).
    let mut seen: BTreeMap<String, &'static str> = BTreeMap::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
            if NOT_ENVELOPE_SHAPED.contains(&tool.name.as_ref()) {
                continue;
            }
            let name = tool.name.to_string();
            if let Some(previous) = seen.insert(name.clone(), surface.server) {
                assert_eq!(
                    previous, surface.server,
                    "`{name}` is declared by both {previous} and {}",
                    surface.server
                );
            }
        }
    }
    assert!(
        seen.len() >= 15,
        "expected the full family surface, got {}",
        seen.len()
    );
}

// -------------------------------------------------------------- descriptions

/// What the tool's author wrote: the description without the sentence about source terms.
///
/// `tn_mcp_common::advertised` appends that sentence, 183 characters long, to every tool
/// whose answer carries terms (#178). Measured with it, a description of two words passed
/// the length rule below, so the rule could not fail for any such tool (#192).
fn authored(description: &str) -> &str {
    description
        .strip_suffix(tn_mcp_common::surface::TERMS_SENTENCE)
        .map_or(description, str::trim_end)
}

#[tokio::test]
async fn every_tool_description_helps_a_model_choose() {
    // A description is the only thing a model has when picking between tools,
    // and this corpus needs the caveats stated up front — which resource types
    // are readable, which portal holds what.
    let mut with_terms = 0;
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let description = tool.description.as_ref().unwrap_or_else(|| {
                panic!("{}: `{}` has no description", surface.server, tool.name)
            });
            let authored = authored(description);
            if authored.len() < description.len() {
                with_terms += 1;
            }

            assert!(
                authored.len() >= 80,
                "{}: `{}` has a {}-character description of its own; too terse to choose from",
                surface.server,
                tool.name,
                authored.len()
            );
            assert!(
                !description.contains("  "),
                "{}: `{}` has doubled spaces from a broken line continuation",
                surface.server,
                tool.name
            );
            assert!(
                description.trim() == description.as_ref(),
                "{}: `{}` description has stray whitespace",
                surface.server,
                tool.name
            );
        }
    }
    assert!(
        with_terms > 0,
        "no description ended with the sentence about source terms, so `authored` measured \
         nothing: the sentence changed place or wording, and the length rule is back to \
         counting it"
    );
}

/// The first sentence of a search description says which search to pick, and each `find_*`
/// tool says when to prefer it to the general search (#478).
///
/// A program without the general search has nothing to prefer a `find_*` tool to. There the
/// description says what the tool is not for and names the tool that is, when the program has
/// one (#745, ADR-0033).
#[tokio::test]
async fn the_search_tools_say_which_to_pick_and_each_find_tool_says_when() {
    let mut offenders = Vec::new();
    for surface in common::all_surfaces().await {
        let names: Vec<&str> = surface.tools.iter().map(|t| &*t.name).collect();
        for tool in &surface.tools {
            let description = tool.description.as_deref().unwrap_or_default();
            let first = description.split(". ").next().unwrap_or_default();
            let at = |what: &str| format!("{} / {}: {what}", surface.server, tool.name);
            if tool.name == "search" {
                if !first.contains("only if your client can call just `search` and `fetch`") {
                    offenders.push(at("first sentence does not say when to use `search`"));
                }
                let named = first.split('`').skip(1).step_by(2);
                if !named
                    .clone()
                    .any(|n| n != "search" && n != "fetch" && names.contains(&n))
                {
                    offenders.push(at("first sentence names no richer search tool that exists"));
                }
            }
            if tool.name == "search_tunisian_open_data"
                && !(first.contains("whenever") && first.contains("`search`"))
            {
                offenders.push(at("first sentence does not say it is the one to pick"));
            }
            if tool.name.starts_with("find_")
                && let Some(what) = find_tool_fault(&tool.name, description, &names)
            {
                offenders.push(at(what));
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

/// What is wrong with the description of a `find_*` tool on a program that has the tools
/// `names`, if anything is.
fn find_tool_fault(tool: &str, description: &str, names: &[&str]) -> Option<&'static str> {
    const GENERAL: &str = "search_tunisian_open_data";
    if names.contains(&GENERAL) {
        let said = description.to_lowercase().contains("prefer")
            && description.contains(&format!("`{GENERAL}`"));
        return (!said).then_some("does not say when to prefer it to the general search");
    }
    if description.contains(GENERAL) {
        return Some("sends the caller to the general search, which this program does not have");
    }
    let Some((_, limits)) = description.split_once("Not ") else {
        return Some("does not say what it is not for, in a sentence that begins with `Not`");
    };
    let named = limits.split('`').skip(1).step_by(2);
    let others = names.iter().any(|name| *name != tool);
    (others && !named.into_iter().any(|n| n != tool && names.contains(&n)))
        .then_some("says what it is not for and names no tool of this program that is")
}

/// The rule above bites on both kinds of program.
#[test]
fn a_find_tool_is_held_to_the_tools_its_program_has() {
    let general = ["find_a", "search_tunisian_open_data"];
    let none = ["find_a", "find_b"];
    let prefers = "Prefer it to `search_tunisian_open_data` for cooperatives.";
    let limits = "Finds a unit. Not for a point: that is `find_b`.";
    assert_eq!(find_tool_fault("find_a", prefers, &general), None);
    assert!(find_tool_fault("find_a", limits, &general).is_some());
    assert_eq!(find_tool_fault("find_a", limits, &none), None);
    assert!(find_tool_fault("find_a", prefers, &none).is_some());
    assert!(find_tool_fault("find_a", "Finds a unit.", &none).is_some());
    assert!(find_tool_fault("find_a", "Finds a unit. Not for a point.", &none).is_some());
    assert!(find_tool_fault("find_a", "Finds a unit. Not `find_a`.", &none).is_some());
    assert_eq!(
        find_tool_fault("find_a", "Finds a unit. Not for a point.", &["find_a"]),
        None
    );
}

/// The length rule counts the author's words, not the appended sentence.
#[test]
fn the_length_rule_does_not_count_the_appended_sentence() {
    let terse = format!("List INS cubes. {}", tn_mcp_common::surface::TERMS_SENTENCE);
    assert!(
        terse.len() >= 80,
        "the case must be one the old rule passed"
    );
    assert_eq!(authored(&terse), "List INS cubes.");
    assert_eq!(authored("No sentence appended."), "No sentence appended.");
}

// -------------------------------------------------------------- annotations

/// Every tool has a human title and says it only reads.
///
/// A client that is told nothing must assume the worst: the specification's
/// defaults are `readOnlyHint: false` and `destructiveHint: true`, so a family
/// whose whole claim is safe, read-only access was presented as thirty-five
/// tools that might delete something, each behind an approval prompt, under a
/// snake_case name (MCP-04, TOOL-13).
///
/// Each tool declares its annotations in its own `#[tool]` rather than inheriting
/// them from a default, and this asserts every one: a tool that writes would
/// have to say so, and fail here until someone decides what it should claim.
/// `read_only.rs` checks the behaviour; this checks what is advertised about it.
#[tokio::test]
async fn every_tool_is_annotated_read_only_and_titled() {
    for surface in common::all_surfaces().await {
        let mut titles = std::collections::BTreeSet::new();
        for tool in &surface.tools {
            let at = format!("{} / {}", surface.server, tool.name);
            let title = tool
                .title
                .as_deref()
                .unwrap_or_else(|| panic!("{at} has no title"));
            assert!(
                !title.trim().is_empty() && title != tool.name.as_ref(),
                "{at}: the title must be words a person reads, not the name again: {title:?}"
            );
            assert!(
                titles.insert(title.to_owned()),
                "{at}: two tools on one server share the title {title:?}"
            );
            let annotations = tool
                .annotations
                .as_ref()
                .unwrap_or_else(|| panic!("{at} has no annotations"));
            // `2025-03-26` has annotations and no top-level `title`: there, the
            // annotations' own title is the only name a person is shown.
            assert_eq!(
                annotations.title.as_deref(),
                Some(title),
                "{at}: annotations.title, which a 2025-03-26 client shows"
            );
            assert_eq!(annotations.read_only_hint, Some(true), "{at}: readOnlyHint");
            assert_eq!(
                annotations.destructive_hint,
                Some(false),
                "{at}: destructiveHint defaults to true when absent"
            );
            assert_eq!(
                annotations.idempotent_hint,
                Some(true),
                "{at}: idempotentHint"
            );
            assert!(
                annotations.open_world_hint.is_some(),
                "{at}: openWorldHint is absent; `golden/open-world.txt` records its value"
            );
        }
    }
}

/// `<program> <tool> <last column>` of a golden file, comments and blank lines left out.
fn golden_columns(file: &str) -> Vec<(String, String, Vec<String>)> {
    std::fs::read_to_string(
        tn_conformance::root()
            .join("tests/conformance/golden")
            .join(file),
    )
    .unwrap_or_else(|e| panic!("{file}: {e}"))
    .lines()
    .map(str::trim)
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    .map(|line| {
        let mut words = line.split_whitespace().map(str::to_owned);
        let program = words.next().expect("a program");
        let tool = words.next().expect("a tool");
        (program, tool, words.collect())
    })
    .collect()
}

/// Three tools whose call asks no publisher and that are annotated as if it did. They shipped
/// that way, the annotation is part of their published contract, and each answers from what the
/// program knows of its publishers: the two of #571 from the list of what they serve,
/// `list_portals` from what it measured of them at start-up. Nothing may join them.
const SHIPPED_AS_OPEN: &[(&str, &str)] = &[
    ("tn-opendata-mcp", "list_portals"),
    ("tn-publications-mcp", "list_publications"),
    ("tn-publications-mcp", "search"),
];

/// What is wrong with an `openWorldHint` of `open` on a tool that makes at most `ceiling`
/// requests in one call, if anything is.
fn open_world_fault(program: &str, tool: &str, open: bool, ceiling: u32) -> Option<String> {
    match (open, ceiling) {
        (false, 1..) => Some(format!(
            "{program} {tool} makes up to {ceiling} requests in one call and says it reads \
             nothing outside the program"
        )),
        (true, 0) if !SHIPPED_AS_OPEN.contains(&(program, tool)) => Some(format!(
            "{program} {tool} makes no request and says it reads something outside the program"
        )),
        _ => None,
    }
}

/// `openWorldHint` is true for a tool that reads a publisher and false for one that answers
/// from tables in the program; a tool that does both reads a publisher (#745, ADR-0033).
///
/// The value of each tool is a line of `golden/open-world.txt`, so a change is a diff somebody
/// reads, and each line agrees with the number of requests `golden/request-ceilings.txt`
/// gives the tool, which the crate tests measure against a counting server.
#[tokio::test]
async fn each_tool_says_truthfully_whether_it_reads_a_publisher() {
    let recorded: std::collections::BTreeMap<(String, String), bool> =
        golden_columns("open-world.txt")
            .into_iter()
            .map(|(program, tool, rest)| {
                let open = match rest.as_slice() {
                    [value] if value == "true" => true,
                    [value] if value == "false" => false,
                    other => panic!("{program} {tool}: {other:?} is not true or false"),
                };
                ((program, tool), open)
            })
            .collect();
    let mut seen = std::collections::BTreeMap::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
            let open = tool.annotations.as_ref().and_then(|a| a.open_world_hint);
            seen.insert(
                (surface.server.to_owned(), tool.name.to_string()),
                open.expect("openWorldHint"),
            );
        }
    }
    assert_eq!(
        recorded, seen,
        "golden/open-world.txt and the tools disagree about who reads a publisher"
    );

    let ceilings = golden_columns("request-ceilings.txt");
    assert_eq!(ceilings.len(), recorded.len(), "a tool has no ceiling");
    let faults: Vec<String> = ceilings
        .into_iter()
        .filter_map(|(program, tool, rest)| {
            let ceiling = rest.get(1).and_then(|n| n.parse().ok()).expect("a ceiling");
            let open = *recorded.get(&(program.clone(), tool.clone()))?;
            open_world_fault(&program, &tool, open, ceiling)
        })
        .collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The rule above bites in both directions, and only the shipped exceptions pass it.
#[test]
fn a_wrong_open_world_hint_is_a_fault_either_way() {
    assert!(open_world_fault("p", "reads_a_portal", false, 1).is_some());
    assert!(open_world_fault("p", "reads_a_table", true, 0).is_some());
    assert_eq!(open_world_fault("p", "reads_a_portal", true, 3), None);
    assert_eq!(open_world_fault("p", "reads_a_table", false, 0), None);
    for (program, tool) in SHIPPED_AS_OPEN {
        assert_eq!(open_world_fault(program, tool, true, 0), None);
    }
}

// ------------------------------------------------------------------ schemas

/// Tools that combine sources and say which one is missing, by name (#150, #152).
///
/// `search` on the bundled server and `get_ins_observations` carry a `source_status`
/// list. The other combining tools (`list_portals`, `get_administrative_divisions`, the
/// climate-station listing) name missing sources in their own fields and are not yet on
/// the shared shape; adding one here is the step that moves it.
const COMBINING_WITH_SOURCE_STATUS: &[(&str, &str)] = &[
    ("tn-opendata-mcp", "search"),
    ("tn-ins-mcp", "get_ins_observations"),
];

#[tokio::test]
async fn combining_tools_declare_a_source_status_in_their_output() {
    let surfaces = surfaces().await;
    for (server, name) in COMBINING_WITH_SOURCE_STATUS {
        let tool = surfaces
            .iter()
            .filter(|s| s.server == *server)
            .flat_map(|s| s.tools.iter())
            .find(|t| t.name == *name)
            .unwrap_or_else(|| panic!("{server} has no `{name}`"));
        let output = serde_json::to_string(&tool.output_schema).expect("output schema");
        assert!(
            output.contains("\"source_status\""),
            "{server} `{name}` combines sources but its output has no `source_status`"
        );
    }
}

#[tokio::test]
async fn every_tool_declares_both_schemas() {
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let input = serde_json::to_value(&tool.input_schema).expect("input schema");
            assert_eq!(
                input.get("type").and_then(|t| t.as_str()),
                Some("object"),
                "{}: `{}` input schema is not an object",
                surface.server,
                tool.name
            );

            // Without an output schema a client cannot validate
            // `structured_content`, and the envelope's caveats degrade to prose
            // the model may skip.
            let output = tool.output_schema.as_ref().unwrap_or_else(|| {
                panic!(
                    "{}: `{}` declares no output schema",
                    surface.server, tool.name
                )
            });
            let output = serde_json::to_value(output).expect("output schema");
            assert_eq!(
                output.get("type").and_then(|t| t.as_str()),
                Some("object"),
                "{}: `{}` output schema is not an object",
                surface.server,
                tool.name
            );
        }
    }
}

/// Tools whose shape is fixed by somebody else's contract.
///
/// `search` and `fetch` implement the two-tool interface deep-research clients
/// require, and that interface fixes the top-level keys: `{"results": […]}` and
/// the document itself. Wrapping them in this family's envelope would put the
/// hits under `data`, where a client reading `results` by name finds nothing —
/// so the choice is between breaking the convention and breaking the tool.
///
/// Provenance is not lost, it moves: each hit carries its redacted `url`, and
/// each document carries portal, retrieval time and rendered caveats in
/// `metadata`, which the contract leaves open for exactly this. See
/// `tn_mcp_common::discovery`.
///
/// Named rather than pattern-matched, and listed here rather than skipped
/// silently, because the next tool that finds the envelope inconvenient must
/// still fail this test.
const NOT_ENVELOPE_SHAPED: &[&str] = &["search", "fetch"];

#[tokio::test]
async fn every_result_is_wrapped_in_the_family_envelope() {
    // The contract that makes provenance and caveats uniform. A server that
    // returns a bare payload would look fine in isolation and break the
    // convention every other server teaches the model to expect.
    for surface in surfaces().await {
        for tool in &surface.tools {
            if NOT_ENVELOPE_SHAPED.contains(&tool.name.as_ref()) {
                continue;
            }
            let schema = serde_json::to_value(tool.output_schema.as_ref().unwrap()).unwrap();
            let properties = schema
                .get("properties")
                .and_then(|p| p.as_object())
                .unwrap_or_else(|| {
                    panic!(
                        "{}: `{}` output schema has no properties",
                        surface.server, tool.name
                    )
                });

            for required in ["data", "source"] {
                assert!(
                    properties.contains_key(required),
                    "{}: `{}` output is not a ResultEnvelope — missing `{required}`",
                    surface.server,
                    tool.name
                );
            }
        }
    }
}

/// #166: every server's `search` hit names its portal and the time it was retrieved, beside
/// the contract's own keys. The behaviour is checked per server by the hit-building tests of
/// each crate; this holds the shared schema.
#[tokio::test]
async fn every_search_hit_names_its_portal_and_retrieval_time() {
    for surface in surfaces().await {
        let search = surface
            .tools
            .iter()
            .find(|t| t.name == "search")
            .unwrap_or_else(|| panic!("{} has no `search`", surface.server));
        let schema = serde_json::to_value(search.output_schema.as_ref().unwrap()).unwrap();
        let hit = schema
            .pointer("/properties/results/items")
            .unwrap_or_else(|| panic!("{}: `search` has no hit schema", surface.server));
        // A hit may be a `$ref` into `$defs`; the property names are what matter.
        let text = hit.to_string()
            + &schema
                .get("$defs")
                .map(ToString::to_string)
                .unwrap_or_default();
        for key in ["portal", "retrieved_at"] {
            assert!(
                text.contains(&format!("\"{key}\"")),
                "{}: a `search` hit does not carry `{key}`",
                surface.server
            );
        }
    }
}

#[tokio::test]
async fn the_envelope_schema_documents_the_caveat_vocabulary() {
    // Caveats are how staleness, truncation and plaintext transport reach the
    // model. If the vocabulary vanished from the schema, a client could not
    // learn it.
    let surface = surfaces().await;
    let any = surface.first().expect("at least one server");
    // An *enveloped* tool, not simply the first one. `search` and `fetch` sort
    // ahead of most names and return the deep-research contract's shape, which
    // has no caveat vocabulary to document — reading the vocabulary off one of
    // those would fail for the right reason and report the wrong one.
    let enveloped = any
        .tools
        .iter()
        .find(|t| !NOT_ENVELOPE_SHAPED.contains(&t.name.as_ref()))
        .expect("at least one tool returns the family envelope");
    let schema = serde_json::to_string(
        &serde_json::to_value(enveloped.output_schema.as_ref().unwrap()).unwrap(),
    )
    .unwrap();

    for tag in [
        "stale",
        "truncated",
        "partial_coverage",
        "plaintext_transport",
        "transformed_text",
    ] {
        assert!(
            schema.contains(tag),
            "the envelope schema no longer documents the `{tag}` caveat"
        );
    }
}

// -------------------------------------------------------------- determinism

#[tokio::test]
async fn tools_list_is_sorted_and_stable_on_every_server() {
    // `tools/list` output is a client-cache key. Reshuffling invalidates caches
    // for no reason.
    for surface in surfaces().await {
        let names: Vec<&str> = surface.tools.iter().map(|t| t.name.as_ref()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(
            names, sorted,
            "{}: tools/list is not sorted",
            surface.server
        );
    }

    // And stable across independent constructions of the same server.
    let first: Vec<Vec<String>> = surfaces()
        .await
        .iter()
        .map(|s| s.tools.iter().map(|t| t.name.to_string()).collect())
        .collect();
    let second: Vec<Vec<String>> = surfaces()
        .await
        .iter()
        .map(|s| s.tools.iter().map(|t| t.name.to_string()).collect())
        .collect();
    assert_eq!(first, second, "tool surface differs between constructions");
}

// ------------------------------------------------------------------ identity

#[tokio::test]
async fn every_server_pins_the_same_protocol_version() {
    // A family that negotiated differently per binary would be a family with
    // three compatibility stories.
    for surface in surfaces().await {
        assert_eq!(
            surface.info.protocol_version.as_str(),
            "2026-07-28",
            "{} advertises a different protocol version",
            surface.server
        );
        assert!(
            surface.info.capabilities.tools.is_some(),
            "{} does not declare the tools capability",
            surface.server
        );
        // Nothing here implements prompts; advertising them would invite a client to
        // call a method that returns `method not found`.
        assert!(
            surface.info.capabilities.prompts.is_none(),
            "{}",
            surface.server
        );
        // ADR-0014: `resources` is declared by a program that lists the one tool with a
        // preview page, and by no other.
        let previews = surface
            .tools
            .iter()
            .any(|tool| tool.name == tn_ckan_server::PREVIEWED_TOOL);
        assert_eq!(
            surface.info.capabilities.resources.is_some(),
            previews,
            "{} declares resources: {}, lists the previewed tool: {previews}",
            surface.server,
            surface.info.capabilities.resources.is_some()
        );
    }
}

#[tokio::test]
async fn every_server_explains_its_corpus_before_the_first_call() {
    for surface in surfaces().await {
        let instructions = surface
            .info
            .instructions
            .as_ref()
            .unwrap_or_else(|| panic!("{} has no instructions", surface.server));
        assert!(
            instructions.len() >= 200,
            "{}: instructions are {} characters; a model learns the quirks from failures instead",
            surface.server,
            instructions.len()
        );
        assert!(
            !surface.info.server_info.name.is_empty(),
            "{} has no name",
            surface.server
        );
    }
}

// ------------------------------------------------------------------- golden

#[tokio::test]
async fn the_tool_surface_matches_the_golden_record() {
    // A rename or removal shows up as a reviewable diff rather than as a
    // client breaking in the field. Update `golden/tool-surface.txt`
    // deliberately when the surface is meant to change.
    let mut lines = Vec::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
            lines.push(format!("{} {}", surface.server, tool.name));
        }
    }
    lines.sort();
    let actual = lines.join("\n");

    // The golden file carries a header explaining how to regenerate it, so a
    // reviewer opening it is not left guessing. Strip comments and blanks.
    let golden = include_str!("../golden/tool-surface.txt")
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        actual.trim_end(),
        golden,
        "\nThe tool surface changed. If deliberate, update \
         tests/conformance/golden/tool-surface.txt to:\n\n{actual}\n"
    );
}

/// Every tool's whole advertised shape — title, description, both schemas and
/// annotations — matches a reviewed record, for all ten binaries (CODE-18, #201).
///
/// `tool-surface.txt` pins names, and a name is only half of what a client binds to.
/// Renaming an argument, narrowing its type, dropping an output field or rewording the
/// description a model chooses by merged without a diff anyone had to read. Each server's
/// surface is now kept whole in `golden/tool-schemas/<server>.json`, as served —
/// after `portable`, with titles and annotations — and compared as JSON, so line endings
/// and key order do not matter and everything else does.
///
/// On a mismatch the test writes what it saw under `target/` — never into the source
/// tree — and names each differing JSON path per tool, then prints the `cp` that accepts
/// it. Accepting it is a decision: `COMPATIBILITY.md` says which changes are breaking.
#[tokio::test]
async fn the_tool_schemas_match_the_golden_record() {
    let golden_dir = tn_conformance::root().join("tests/conformance/golden/tool-schemas");
    let seen_dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tool-schemas");
    let mut failures = Vec::new();

    for surface in contracts().await {
        let actual = serde_json::to_value(&surface.tools).expect("tools serialise");
        let file = format!("{}.json", surface.server);
        let golden = std::fs::read_to_string(golden_dir.join(&file))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        if golden.as_ref() == Some(&actual) {
            continue;
        }

        std::fs::create_dir_all(&seen_dir).expect("target dir");
        let mut rendered = serde_json::to_string_pretty(&actual).expect("renders");
        rendered.push('\n');
        std::fs::write(seen_dir.join(&file), rendered).expect("write what was seen");

        let mut paths = Vec::new();
        match &golden {
            Some(golden) => differences(golden, &actual, &mut String::new(), &mut paths),
            None => paths.push("(no golden record, or it is not JSON)".to_owned()),
        }
        let shown = paths.len().min(40);
        failures.push(format!(
            "{} — {} differing path(s){}:\n  {}\n  accept with: cp {} {}",
            surface.server,
            paths.len(),
            if paths.len() > shown {
                ", first 40"
            } else {
                ""
            },
            paths.get(..shown).unwrap_or_default().join("\n  "),
            seen_dir.join(&file).display(),
            golden_dir.join(&file).display(),
        ));
    }

    assert!(
        failures.is_empty(),
        "\nThe advertised tool schemas changed. If deliberate — and COMPATIBILITY.md says \
         whether it is a breaking change — accept each file below.\n\n{}\n",
        failures.join("\n\n")
    );
}

/// Every binary's `instructions` string — what a model reads before it calls anything — is a
/// reviewed record (#201).
///
/// The text is a compile-time constant, rewritten per portal for the single-portal binaries,
/// and until now was held only by substring assertions: a reworded sentence, a dropped
/// caveat or a renumbered list passed every test. Each binary's text is kept whole in
/// `golden/instructions/<server>.txt`. On a mismatch the test writes what it saw under
/// `target/`, names the first differing line and prints the `cp` that accepts it; a golden
/// diff is read by the reviewer, not copied blindly.
#[tokio::test]
async fn the_server_instructions_match_the_golden_record() {
    let golden_dir = tn_conformance::root().join("tests/conformance/golden/instructions");
    let seen_dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("instructions");
    let mut failures = Vec::new();

    for contract in contracts().await {
        let file = format!("{}.txt", contract.server);
        // The file ends in the newline an editor adds; the text itself does not.
        let golden = std::fs::read_to_string(golden_dir.join(&file)).ok();
        let golden = golden.as_deref().map(|t| t.strip_suffix('\n').unwrap_or(t));
        if golden == Some(contract.instructions.as_str()) {
            continue;
        }
        std::fs::create_dir_all(&seen_dir).expect("target dir");
        std::fs::write(seen_dir.join(&file), format!("{}\n", contract.instructions))
            .expect("write what was seen");
        let first = golden.map_or_else(
            || "(no golden record)".to_owned(),
            |g| {
                let mut old = g.lines();
                let mut new = contract.instructions.lines();
                let mut number = 1;
                loop {
                    match (old.next(), new.next()) {
                        (Some(a), Some(b)) if a == b => number += 1,
                        (a, b) => {
                            break format!(
                                "line {number}: was {:?}, now {:?}",
                                a.unwrap_or("(end)"),
                                b.unwrap_or("(end)")
                            );
                        }
                    }
                }
            },
        );
        failures.push(format!(
            "{} — {first}\n  accept with: cp {} {}",
            contract.server,
            seen_dir.join(&file).display(),
            golden_dir.join(&file).display(),
        ));
    }

    assert!(
        failures.is_empty(),
        "\nA server's instructions changed. If deliberate — models read this text before \
         every call, and COMPATIBILITY.md says whether it is a breaking change — read the \
         diff and accept each file below.\n\n{}\n",
        failures.join("\n\n")
    );
}

/// JSON pointers at which `golden` and `actual` differ, tools named rather than numbered.
fn differences(
    golden: &serde_json::Value,
    actual: &serde_json::Value,
    at: &mut String,
    out: &mut Vec<String>,
) {
    use serde_json::Value;
    match (golden, actual) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for key in keys {
                let len = at.len();
                at.push('/');
                at.push_str(&key.replace('~', "~0").replace('/', "~1"));
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => differences(x, y, at, out),
                    (Some(_), None) => out.push(format!("{at} removed")),
                    (None, Some(_)) => out.push(format!("{at} added")),
                    (None, None) => {}
                }
                at.truncate(len);
            }
        }
        // The top level is a list of tools: pair them by name, so one added tool is
        // one difference rather than every tool after it.
        (Value::Array(a), Value::Array(b)) if at.is_empty() => {
            let named = |list: &Vec<Value>| -> BTreeMap<String, Value> {
                list.iter()
                    .map(|tool| {
                        let name = tool
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                            .to_owned();
                        (name, tool.clone())
                    })
                    .collect()
            };
            let (a, b) = (named(a), named(b));
            let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for name in names {
                let len = at.len();
                at.push_str(name);
                match (a.get(name), b.get(name)) {
                    (Some(x), Some(y)) => differences(x, y, at, out),
                    (Some(_), None) => out.push(format!("{at} removed")),
                    (None, Some(_)) => out.push(format!("{at} added")),
                    (None, None) => {}
                }
                at.truncate(len);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for index in 0..a.len().max(b.len()) {
                let len = at.len();
                at.push_str(&format!("/{index}"));
                match (a.get(index), b.get(index)) {
                    (Some(x), Some(y)) => differences(x, y, at, out),
                    (Some(_), None) => out.push(format!("{at} removed")),
                    (None, Some(_)) => out.push(format!("{at} added")),
                    (None, None) => {}
                }
                at.truncate(len);
            }
        }
        (x, y) if x != y => out.push(format!("{at} changed")),
        _ => {}
    }
}

// -------------------------------------------------------------------- size

/// The most each server's tool list may weigh, compact JSON, in bytes.
///
/// Measured after TOOL-14 — 55, 13, 6 and 11 KB — and set a little above, so growth is
/// a decision. The bundled server was 136 KB, 106 KB of it output schemas.
///
/// `tn-opendata-mcp` was raised from 60,000 on 2026-12-11, for TOOL-25's `portal` on
/// every dataset and resource (60,313 bytes). TOOL-19 and TOOL-20 had been cut to fit
/// under the old figure first. Raised again to 62,000 for #150: `search` names the portals
/// it left out and says when a window was cut (61,378 bytes, the two optional keys of
/// its output schema). Raised again on 2026-12-18 for #178, which puts the `terms` block
/// (producer, licence as published, register id, source update date) in the output schema of
/// every tool and one sentence in its description: 77,810, 19,653, 9,849 and 16,326 bytes.
/// About 750 bytes per tool is the schema of the block, inlined because the advertised
/// schemas carry no `$defs`. #179 adds `terms_refs`, `derived` and the reserved
/// `conditions_text` to that block: 81,406, 20,685, 10,537 and 17,186 bytes.
///
/// `tn-opendata-mcp` was raised from 82,500 to 83,500 on 2026-12-18 for #166, which puts
/// `portal` and `retrieved_at` on every search hit. The same change set added reading
/// caveats to two descriptions (#196, #270, #285, #382), and those were cut first: 83,001
/// bytes before the cut, 82,725 after. #235 then adds the optional `label` and `notes` of a
/// schema column and a sentence saying where the reference lists are, and #255 words the
/// `portal` argument neutrally on the eight tools that repeat it. #284 says what the
/// taxi governorate filter reads and that `within_km` needs a point.
///
/// Raised for #165, which adds `period_start`, `period_end` and `update_frequency` to the
/// `terms` block of every tool. Advertised schemas carry no property descriptions, so the
/// cost is the three keys and their types, about 160 bytes a tool and not reducible by
/// wording: 89,214, 22,487, 11,775 and 18,706 bytes. `tn-opendata-mcp` 83,500 to 89,300,
/// `tn-ins-mcp` 21,000 to 22,600, `tn-environnement-mcp` 10,800 to 11,900,
/// `tn-interieur-mcp` 17,600 to 18,800.
///
/// Raised again for #184, which adds the optional `field_classes` list (path and class,
/// four-value enum) to the envelope of every tool, about 100 bytes a tool: 92,940, 23,315,
/// 12,189 and 19,327 bytes. `tn-opendata-mcp` 89,300 to 93,050, `tn-ins-mcp` 22,600 to
/// 23,400, `tn-environnement-mcp` 11,900 to 12,250, `tn-interieur-mcp` 18,800 to 19,400.
///
/// Raised again for #233, which adds `raw_value` and an optional `unit` to climate readings,
/// `unit_not_stated` to climate measurements and four optional companions to INS series and
/// points (`period_start`, `period_end`, `unit_currency`, `unit_is_subunit`): 93,028 and
/// 23,477 bytes. `tn-opendata-mcp` 93,050 to 93,150, `tn-ins-mcp` 23,400 to 23,550.
///
/// Raised again for #224 and #228, which add the gazetteer's optional codes (`ins_code`,
/// `iso_code`; `region_ins_code`, `region_iso_code` on INS series) to the division, taxi and
/// INS search and series outputs and `match_kind` to taxi lines: 93,228, 23,643 and 19,425
/// bytes. `tn-opendata-mcp` 93,150 to 93,350, `tn-ins-mcp` 23,550 to 23,700,
/// `tn-interieur-mcp` 19,400 to 19,500.
///
/// Raised again for #314, which adds `unreadable_dates` to climate observations: 93,433
/// bytes. `tn-opendata-mcp` 93,350 to 93,500.
///
/// Raised again for #358, which adds the optional `value_state` to INS points: 23,790 bytes.
/// `tn-ins-mcp` 23,700 to 23,850.
///
/// The four single-portal binaries were added in #173 at the sizes they had: 73,424
/// (`tn-agridata-mcp`), 49,563 (`tn-datagovtn-mcp`), 59,580 (`tn-transport-mcp`) and 59,470
/// bytes (`tn-openculture-mcp`), each with about a hundred bytes of room, as the others have.
///
/// `tn-agridata-mcp` carries the climate tool, so #314's `unreadable_dates` reaches it too:
/// 73,509 bytes once both changes are in. `tn-agridata-mcp` 73,500 to 73,600.
///
/// Raised again for #445 (ADR-0014), which names the table preview page on
/// `read_tabular_resource`: 210 bytes on each of the five programs that list the tool, 124
/// for the two `_meta` keys and 86 for one sentence of description. There was nothing in
/// the addition to trim. `tn-opendata-mcp` 93,500 to 93,750 (93,643 bytes),
/// `tn-agridata-mcp` 73,600 to 73,800 (73,719), `tn-datagovtn-mcp` 49,600 to 49,850
/// (49,773), `tn-transport-mcp` 59,650 to 59,850 (59,790), `tn-openculture-mcp` 59,550 to
/// 59,750 (59,680). The dated entry ADR-0011 decision 4 asks for is in
/// `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #213, which declares `maxLength`, `maxItems` and `maxProperties` on every
/// free-text, list and map argument: 94,204 bytes (`tn-opendata-mcp`), 24,001
/// (`tn-ins-mcp`), 12,253 (`tn-environnement-mcp`), 19,553 (`tn-interieur-mcp`), 74,200
/// (`tn-agridata-mcp`), 50,126 (`tn-datagovtn-mcp`), 60,191 (`tn-transport-mcp`) and 60,065
/// (`tn-openculture-mcp`). The keywords are the point of the change; nothing could be
/// trimmed. The dated entry is in `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #214, which rewords the `fields` and `sort` argument descriptions of
/// `query_tabular_dataset` to state the grammar and the refusal: 218 bytes on each of the
/// five programs that list the tool. 94,422 bytes (`tn-opendata-mcp`), 74,418
/// (`tn-agridata-mcp`), 50,344 (`tn-datagovtn-mcp`), 60,409 (`tn-transport-mcp`) and 60,283
/// (`tn-openculture-mcp`); their budgets rose by 78 to 117 bytes above that. The dated entry
/// is in `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #279, which gives `get_interior_dataset` a row window (`table`, `limit`,
/// `offset` in, `next_offset` and `rows_total` out) and rewrites two descriptions. The
/// sentences were cut to what a caller needs; the three arguments and two fields are the
/// feature. `tn-interieur-mcp` 19,650 to 20,400 (20,300 bytes).
///
/// Raised again for #257, which adds `title_ar_script` and `notes_ar_script` (the script of
/// the portal's `title_ar` and `notes_ar`) and rewords the instruction and field descriptions
/// that called those fields Arabic. 94,557 bytes (`tn-opendata-mcp`), 20,416
/// (`tn-interieur-mcp`), 74,553 (`tn-agridata-mcp`), 50,479 (`tn-datagovtn-mcp`), 60,544
/// (`tn-transport-mcp`) and 60,418 (`tn-openculture-mcp`); their budgets rose by 50 to 120
/// bytes above that. The dated entry is in `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #343: each place tool (`find_cultural_sites`, `find_cultural_events`,
/// `find_transport_stops`) gains one sentence naming the tools that return the full source row,
/// 165 bytes a tool. 95,052 bytes (`tn-opendata-mcp`), 60,709 (`tn-transport-mcp`) and 60,748
/// (`tn-openculture-mcp`); their budgets rose by 91 to 102 bytes above that.
///
/// Raised again for #358: the optional `value_states` counts on the columns of
/// `query_tabular_dataset` and `read_tabular_resource` and on `get_climate_observations`, one
/// shared schema definition. 96,173 bytes (`tn-opendata-mcp`), 75,674 (`tn-agridata-mcp`),
/// 51,199 (`tn-datagovtn-mcp`), 61,429 (`tn-transport-mcp`) and 61,468 (`tn-openculture-mcp`);
/// their budgets rose by 100 to 130 bytes above that.
///
/// Raised again for #538: a count (`limit`, `pages`) loses its `minimum` and `maximum` and its
/// description gains the sentence that says what happens outside the range, about 41 bytes an
/// argument. 96,644 bytes (`tn-opendata-mcp`), 24,155 (`tn-ins-mcp`), 75,957
/// (`tn-agridata-mcp`), 51,395 (`tn-datagovtn-mcp`), 61,743 (`tn-transport-mcp`) and 61,734
/// (`tn-openculture-mcp`); their budgets rose by 93 to 116 bytes above that. The dated entry is
/// in `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #577: `tn-publications-mcp` reads the monthly budget bulletin. The tool
/// `list_publication_issues`, the arguments `issue` and `table`, and what an answer says of a
/// bulletin take it from 14,005 to 20,016 bytes, and its budget to 20,100.
///
/// Raised again for #570: each output schema lists a seventh caveat tag, `transformed_text`, 19
/// bytes a tool, and `read_pdf_resource` says that Arabic is in the order it is read. 97,100 bytes
/// (`tn-opendata-mcp`), 12,356 (`tn-environnement-mcp`), 76,337 (`tn-agridata-mcp`), 51,680
/// (`tn-datagovtn-mcp`), 62,066 (`tn-transport-mcp`) and 62,057 (`tn-openculture-mcp`); their
/// budgets rose by 94 to 120 bytes above that. The dated entry is in
/// `docs/01-program/COMPATIBILITY.md`.
///
/// Raised again for #578: `tn-publications-mcp` reads finance laws, half-yearly reports and debt
/// brochures as text. 24,980 bytes, of which the tool `read_publication_text` is 4,548. And for
/// #579: its argument `find` and the pages that have the words, 25,293 bytes. The design allows
/// this program 30,000 with its three publishers (`docs/05-architecture/publications-program.md`).
/// Ten tables of the energy report for #582: 26,011 bytes. The yearly energy balance for #583:
/// 26,275 bytes. The wholesale food prices for #589: 26,646 bytes. The daily rainfall for #586:
/// 26,953 bytes, and its two tables for #587: 27,252 bytes.
/// The argument `find` of its tables for #659: 27,425 bytes.
///
/// Raised again for #611: every answer says what kind of publisher it comes from
/// (`publisher_kind`), and the CKAN servers read a fifth portal, `hdx`, whose records name who
/// collected the data and what limits it. 99,211 bytes (`tn-opendata-mcp`), 24,495
/// (`tn-ins-mcp`), 12,532 (`tn-environnement-mcp`), 20,495 (`tn-interieur-mcp`), 27,689
/// (`tn-publications-mcp`), 78,272 (`tn-agridata-mcp`), 53,395 (`tn-datagovtn-mcp`), 63,869
/// (`tn-transport-mcp`) and 63,860 (`tn-openculture-mcp`).
///
/// Raised again for #595, #600, #602 and #612, for `tn-publications-mcp` alone: two tools and
/// seventeen publications more, 39,311 bytes.
///
/// `tn-geo-mcp` began with 21,333 bytes. Raised for #749, its tool on places with the 19
/// categories a caller may ask for: 30,455 bytes. Raised for #755, its tool on grids with their 19
/// names: 36,553 bytes. Raised for #773 to #775, the plan and the evidence over several sources
/// with their 59 indicators, and a ready next call on the tools that read one thing: 59,394 bytes.
/// The day of a check without an answer, for #761, made it 59,436, and what that day means, for
/// #765, 59,486.
/// ADR-0033 reviews the program at 60,000.
///
/// Lowered for #698 on every server. The source of an answer has two fields more, `route` and
/// `transport`, 70 bytes a tool, and output schemas lost their `default` keywords, which told a
/// client nothing. Together from 754 bytes less (`tn-environnement-mcp`) to 2,652
/// (`tn-opendata-mcp`).
const LIST_BUDGET: &[(&str, usize)] = &[
    ("tn-opendata-mcp", 96_650),
    ("tn-ins-mcp", 23_620),
    ("tn-environnement-mcp", 11_880),
    ("tn-interieur-mcp", 19_730),
    ("tn-publications-mcp", 38_530),
    ("tn-geo-mcp", 59_500),
    ("tn-agridata-mcp", 76_170),
    ("tn-datagovtn-mcp", 51_850),
    ("tn-transport-mcp", 62_120),
    ("tn-openculture-mcp", 62_070),
];

/// Each server's `tools/list` fits its budget (TOOL-14).
///
/// A client that forwards definitions into context pays for every byte before the first
/// question, and pays it again whenever the list is fetched.
#[tokio::test]
async fn every_tool_list_fits_its_budget() {
    let mut over = Vec::new();
    for surface in common::all_surfaces().await {
        let size = serde_json::to_string(&surface.tools)
            .expect("serialises")
            .len();
        let budget = LIST_BUDGET
            .iter()
            .find(|(server, _)| *server == surface.server)
            .map(|(_, budget)| *budget)
            .unwrap_or_else(|| panic!("{} has no budget here", surface.server));

        eprintln!("{}: {size} bytes of {budget}", surface.server);
        if size > budget {
            over.push(format!("{}: {size} bytes, budget {budget}", surface.server));
        }
    }
    assert!(over.is_empty(), "{}", over.join("\n"));
}

/// Nothing a client is sent names a Rust path (TOOL-14).
///
/// Doc comments written for maintainers — "pass it through
/// `tn_mcp_security::redact_url`", "[`Self::datasets_matched`]" — reached every client in
/// output schemas, seventy-two times on the bundled server alone. Every `title` and
/// `description` string in a tool, its schemas included, is checked here.
#[tokio::test]
async fn nothing_advertised_names_a_rust_path() {
    fn texts<'a>(value: &'a serde_json::Value, out: &mut Vec<&'a str>) {
        match value {
            serde_json::Value::Object(object) => {
                for (key, inner) in object {
                    if (key == "description" || key == "title")
                        && let Some(text) = inner.as_str()
                    {
                        out.push(text);
                    }
                    texts(inner, out);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| texts(item, out)),
            _ => {}
        }
    }
    let mut offenders = Vec::new();
    for surface in common::all_surfaces().await {
        for tool in &surface.tools {
            let value = serde_json::to_value(tool).expect("serialises");
            let mut found = Vec::new();
            texts(&value, &mut found);
            for text in found {
                let rust_path = text.contains("::")
                    || text.contains("[`")
                    || text
                        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .any(|word| word.starts_with("tn_") && word.len() > 3);
                if rust_path {
                    offenders.push(format!("{} / {}: {text:.120}", surface.server, tool.name));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

/// Every server tells a client what it is and where it lives (MCP-11): a picker, a
/// registry and an MCPB manifest show the description and link to the project.
#[tokio::test]
async fn every_server_describes_itself_and_links_to_the_project() {
    for surface in surfaces().await {
        let info = &surface.info.server_info;
        assert_eq!(
            info.website_url.as_deref(),
            Some(tn_mcp_common::PROJECT_URL),
            "{} gives no websiteUrl",
            surface.server
        );
        assert!(
            info.description
                .as_deref()
                .is_some_and(|d| d.starts_with("Read-only access to")),
            "{} gives no description",
            surface.server
        );
    }
}

// ------------------------------------------------------------ capability register

/// Rows of the register in `SECURITY-MODEL.md`: capability name and whether it is `declared`.
fn capability_register() -> BTreeMap<String, bool> {
    let text =
        std::fs::read_to_string(tn_conformance::root().join("docs/01-program/SECURITY-MODEL.md"))
            .expect("the security model");
    text.split("## Capability register")
        .nth(1)
        .expect("a capability register section")
        .lines()
        .skip_while(|l| !l.starts_with("| Capability |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            let (name, status) = (
                cells.get(1).copied().unwrap_or(""),
                cells.get(2).copied().unwrap_or(""),
            );
            assert!(
                status == "declared" || status == "declined",
                "register status `{status}` is neither declared nor declined"
            );
            (name.trim_matches('`').to_owned(), status == "declared")
        })
        .collect()
}

/// ADR-0011 decision 6, the tripwire. A capability beyond tools, or a server-to-client
/// request (sampling, elicitation, roots), appears only with a register row that says
/// `declared`. Checked against what all ten binaries advertise and against the source.
#[tokio::test]
async fn the_capability_register_matches_what_is_declared_and_called() {
    let register = capability_register();
    let mut problems = Vec::new();

    let mut declared_anywhere = std::collections::BTreeSet::new();
    for contract in contracts().await {
        let caps = contract.capabilities.as_object().expect("an object");
        for (name, value) in caps {
            if value.is_null() {
                continue;
            }
            declared_anywhere.insert(name.clone());
            if register.get(name) != Some(&true) {
                problems.push(format!(
                    "{} declares `{name}`, which the register does not mark declared",
                    contract.server
                ));
            }
        }
    }
    for (name, declared) in &register {
        if *declared && !declared_anywhere.contains(name) {
            problems.push(format!(
                "the register says `{name}` is declared and no binary does"
            ));
        }
    }

    // (what the source must not contain, the register row it needs)
    let calls: &[(&str, &str)] = &[
        ("enable_prompts", "prompts"),
        ("enable_resources", "resources"),
        ("enable_completions", "completions"),
        ("enable_logging", "logging"),
        ("enable_tasks", "tasks"),
        ("enable_experimental", "experimental"),
        ("enable_sampling", "sampling"),
        ("enable_elicitation", "elicitation"),
        ("enable_roots", "roots"),
        ("create_message", "sampling"),
        ("CreateMessageRequest", "sampling"),
        ("elicit", "elicitation"),
        ("ElicitRequest", "elicitation"),
        ("list_roots", "roots"),
        ("ListRootsRequest", "roots"),
    ];
    let root = tn_conformance::root();
    let mut files = Vec::new();
    for dir in ["crates", "servers"] {
        tn_conformance::rust_sources(&root.join(dir), &mut files);
    }
    assert!(
        files.len() > 50,
        "the source walk found {} files",
        files.len()
    );
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        for (needle, row) in calls {
            if text.contains(needle) && register.get(*row) != Some(&true) {
                problems.push(format!(
                    "{} uses `{needle}` but the register row `{row}` is not declared",
                    tn_conformance::relative(&file, &root)
                ));
            }
        }
    }

    assert!(
        problems.is_empty(),
        "\nSee the capability register in docs/01-program/SECURITY-MODEL.md (ADR-0011 decision 6):\n{}",
        problems.join("\n")
    );
}

// ------------------------------------------------- verbs and the identifier grammar

/// The verbs ADR-0011 decision 3 allows at the start of a tool name. A new verb needs a
/// recorded reason, so adding one here is a deliberate edit that reviewers see.
const VERBS: &[&str] = &[
    "search", "find", "get", "list", "read", "describe", "query", "fetch",
];

/// Every tool name is one of the allowed verbs, alone (`search`, `fetch`) or followed by
/// `_` and a noun, across all ten binaries.
#[tokio::test]
async fn every_tool_name_starts_with_an_allowed_verb() {
    let mut bad = Vec::new();
    for contract in contracts().await {
        for tool in &contract.tools {
            let name = tool.name.as_ref();
            let verb = name.split('_').next().unwrap_or_default();
            let ok = VERBS.contains(&verb) && (name == verb || !name[verb.len() + 1..].is_empty());
            if !ok {
                bad.push(format!("{}: `{name}`", contract.server));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "tool names must start with one of {VERBS:?} (ADR-0011 decision 3); a new verb needs a \
         recorded reason:\n{}",
        bad.join("\n")
    );
}

/// Document identifiers: what `DocumentId::parse` accepts and refuses, kept whole in
/// `golden/identifier-grammar.txt` with the refusal wording. A change to the grammar in
/// `id.rs` changes this file, and the identifier policy says that is a contract change.
#[test]
fn the_identifier_grammar_matches_the_golden_record() {
    use tn_mcp_common::DocumentId;

    let cases = [
        "data-gov-tn:dataset:987a03fc-e505-4e8a-acd2-5de181daa2d3",
        "agridata:resource:189f21af-6c29-458f-bcef-8597bd82b526",
        "environnement:sheet:anged_2024",
        "finances:sheet:tax-revenue",
        "ins:cube:A1",
        "ins:area:3154",
        "interieur:dataset:route-securite",
        "x:dataset:k",
        " ins:cube:A1\n",
        "ins:cube",
        "ins",
        "",
        ":cube:A1",
        "ins::A1",
        "ins:cube:",
        "ins:table:A1",
        "ins:Cube:A1",
        "ins:cube:A:B",
        "ins:cube:A/B",
        "ins:cube:A%20B",
        "ins:cube:A B",
        "ins:cube:é",
        "ins:cube:A.B",
    ];
    let mut seen = String::new();
    for raw in cases {
        let line = match DocumentId::parse(raw) {
            Ok(id) => format!(
                "ok portal={} kind={} key={} display={id}",
                id.portal(),
                id_kind(&id),
                id.key()
            ),
            Err(e) => format!("refused: {}", e.message()),
        };
        seen.push_str(&format!("{raw:?}\t{line}\n"));
    }

    let golden = tn_conformance::root().join("tests/conformance/golden/identifier-grammar.txt");
    if std::fs::read_to_string(&golden).ok().as_deref() != Some(seen.as_str()) {
        let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("identifier-grammar.txt");
        std::fs::create_dir_all(out.parent().expect("a parent")).expect("target dir");
        std::fs::write(&out, &seen).expect("write what was seen");
        panic!(
            "the identifier grammar changed. If deliberate, read the diff and accept it with: \
             cp {} {}",
            out.display(),
            golden.display()
        );
    }
}

fn id_kind(id: &tn_mcp_common::DocumentId) -> String {
    // The kind is the second segment of the canonical rendering.
    id.to_string()
        .split(':')
        .nth(1)
        .unwrap_or_default()
        .to_owned()
}
