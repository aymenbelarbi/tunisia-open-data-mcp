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

// ------------------------------------------------------------------- naming

#[tokio::test]
async fn every_tool_name_is_lowercase_snake_case() {
    // The SEP allows `[A-Za-z0-9_.-]`; this family narrows to snake_case so the
    // catalogue reads as one surface rather than three.
    for surface in surfaces().await {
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
    // `search` and `fetch` are declared by all four servers and are exempt,
    // because their names are not this project's to choose: the deep-research
    // contract fixes them. **The hazard above is not thereby resolved, only
    // recorded.** If these routers are ever composed, four `search` tools
    // cannot be renamed apart — they would have to be merged into one that fans
    // out across the composed portals, which is a design decision and not a
    // rename. That is the debt this exemption carries.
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

#[tokio::test]
async fn every_tool_description_helps_a_model_choose() {
    // A description is the only thing a model has when picking between tools,
    // and this corpus needs the caveats stated up front — which resource types
    // are readable, which portal holds what.
    for surface in surfaces().await {
        for tool in &surface.tools {
            let description = tool.description.as_ref().unwrap_or_else(|| {
                panic!("{}: `{}` has no description", surface.server, tool.name)
            });

            assert!(
                description.len() >= 80,
                "{}: `{}` has a {}-character description; too terse to choose from",
                surface.server,
                tool.name,
                description.len()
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
    for surface in surfaces().await {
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
            assert_eq!(
                annotations.open_world_hint,
                Some(true),
                "{at}: openWorldHint — every tool reads a government portal"
            );
        }
    }
}

// ------------------------------------------------------------------ schemas

#[tokio::test]
async fn every_tool_declares_both_schemas() {
    for surface in surfaces().await {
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
        // Nothing here implements prompts or resources; advertising them would
        // invite a client to call a method that returns `method not found`.
        assert!(
            surface.info.capabilities.prompts.is_none(),
            "{}",
            surface.server
        );
        assert!(
            surface.info.capabilities.resources.is_none(),
            "{}",
            surface.server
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
