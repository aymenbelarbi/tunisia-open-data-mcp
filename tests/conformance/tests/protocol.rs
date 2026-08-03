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
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::Tool;
use tn_ckan_server::{CkanMcpServer, PortalRegistry};
use tn_html_crawl::EnvironnementMcpServer;
use tn_ins_client::InsMcpServer;

/// One server's advertised surface, captured without any network.
struct Surface {
    server: &'static str,
    tools: Vec<Tool>,
    info: rmcp::model::ServerInfo,
}

async fn surfaces() -> Vec<Surface> {
    let ckan = CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::connect(&[]).await),
    );
    let ins = InsMcpServer::new().expect("INS server");
    let env = EnvironnementMcpServer::new().expect("environment server");

    vec![
        Surface {
            server: "tn-opendata-mcp",
            tools: ckan.tool_router_surface(),
            info: ckan.get_info(),
        },
        Surface {
            server: "tn-ins-mcp",
            tools: ins.tool_router_surface(),
            info: ins.get_info(),
        },
        Surface {
            server: "tn-environnement-mcp",
            tools: env.tool_router_surface(),
            info: env.get_info(),
        },
    ]
}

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
    let mut seen: BTreeMap<String, &'static str> = BTreeMap::new();
    for surface in surfaces().await {
        for tool in &surface.tools {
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

#[tokio::test]
async fn every_result_is_wrapped_in_the_family_envelope() {
    // The contract that makes provenance and caveats uniform. A server that
    // returns a bare payload would look fine in isolation and break the
    // convention every other server teaches the model to expect.
    for surface in surfaces().await {
        for tool in &surface.tools {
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
    let schema = serde_json::to_string(
        &serde_json::to_value(any.tools.first().unwrap().output_schema.as_ref().unwrap()).unwrap(),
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

// -------------------------------------------------------- documented counts

/// The English word for a small number, for prose that spells counts out.
///
/// Only the range a tool surface plausibly occupies. Beyond it the README
/// should use digits, and so should this.
fn spelled(n: usize) -> String {
    const WORDS: [&str; 21] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), ToString::to_string)
}

/// The README must state the real number of tools, per server and in total.
///
/// This guards the defect that produced it. The README claimed "twelve tools"
/// while `tools/list` returned fifteen, and the examples claimed seven where
/// the bundled server returned nine — numbers a first-time reader disproves
/// with the very first command they run. Nothing in the tree noticed, because
/// the tool surface was guarded and the prose about it was not.
///
/// Deliberately checks the *rendered numeral*, not a comment or a marker: the
/// thing that misleads a reader is the word on the page.
#[tokio::test]
async fn the_readme_states_the_real_tool_counts() {
    let readme = include_str!("../../../README.md");

    let mut total = 0;
    for surface in surfaces().await {
        let count = surface.tools.len();
        total += count;

        // e.g. `### \`tn-ins-mcp\` — national statistics (4 tools)`
        let heading = format!("({count} tools)");
        assert!(
            readme.contains(&heading),
            "README has no `{heading}` heading for {} — it serves {count} tools. \
             Update the section heading in `## 7. All fifteen tools`.",
            surface.server
        );
    }

    let spelled_total = spelled(total);
    assert!(
        readme.contains(&format!("{spelled_total} tools")),
        "README never says `{spelled_total} tools`, but the family serves {total}. \
         Update the status blockquote and the `## All … tools` heading."
    );

    // And the stale number must be gone, not merely joined by the right one.
    for wrong in [total.saturating_sub(1), total + 1] {
        let phrase = format!("{} tools", spelled(wrong));
        assert!(
            !readme.contains(&phrase),
            "README still says `{phrase}`; the family serves {total}"
        );
    }
}
