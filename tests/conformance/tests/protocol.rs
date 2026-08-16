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

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::Tool;
use tn_ckan_server::{CkanMcpServer, PortalRegistry};
use tn_html_crawl::{EnvironnementMcpServer, InterieurMcpServer};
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
    let interieur = InterieurMcpServer::new().expect("interior server");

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
        Surface {
            server: "tn-interieur-mcp",
            tools: interieur.tool_router_surface(),
            info: interieur.get_info(),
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

/// The opt-out marker for a document whose counts are deliberately not ours.
///
/// Modelled on `check-docs.sh`'s `refuted-endpoint-documented`: explicit, so a
/// new document cannot drift by accident, and greppable, so every exemption can
/// be read in one command. A colon and a reason follow it, and
/// `every_historical_count_opt_out_states_a_reason` insists on the reason.
const HISTORICAL_COUNT: &str = "<!-- historical-count:";

/// Every markdown document this repository publishes.
///
/// **This used to be two hand-written lists of six.** Both were inclusion lists,
/// which is the shape that fails silently: a document not on the list is not
/// checked, and nothing anywhere says it is missing. The lists were themselves
/// written *because* a guard scoped to `README.md` had certified `README.md`
/// while five other files drifted — and then they froze at the six files that
/// happened to exist, so `SECURITY-MODEL.md`, `COMPATIBILITY.md`, `PORTAL-MATRIX.md`
/// and everything written since were unguarded for the same reason, one level up.
///
/// So the rule is a walk with an explicit opt-out. A document that legitimately
/// states a count which is not this repository's carries `HISTORICAL_COUNT` and
/// says why. Measured before the change: exactly two documents need it.
///
/// `CHANGELOG.md`'s **released** sections are excluded structurally rather than
/// by marker: they record counts that were true when written, and editing
/// history to satisfy a test would be the wrong repair.
///
/// Its `## Unreleased` section is a different thing and is **included**. That
/// reasoning had a hole exactly where it mattered — the section describes the
/// present, not the past, and it is where the anti-drift work was being written
/// up while it drifted. It said "Three regions so far" when there were eight
/// across two documents, and "2 conformance files → 7" when there were eleven.
/// Neither would have been caught, because the file was skipped whole.
fn published_prose() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }

    let root = tn_conformance::root();
    let mut paths = vec![root.join("README.md")];
    walk(&root.join("docs"), &mut paths);
    walk(&root.join("examples"), &mut paths);
    paths.sort();

    let mut documents = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if text.contains(HISTORICAL_COUNT) {
            continue;
        }
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        documents.push((name, text));
    }

    // The changelog's unreleased section only — everything from `## Unreleased`
    // to the first released heading. Sliced rather than marked, because a
    // marker inside the section would have to move every release.
    let changelog = root.join("CHANGELOG.md");
    if let Ok(text) = std::fs::read_to_string(&changelog)
        && let Some((_, rest)) = text.split_once("## Unreleased")
    {
        let unreleased = rest.split("\n## v").next().unwrap_or(rest);
        documents.push((
            "CHANGELOG.md (## Unreleased)".to_owned(),
            unreleased.to_owned(),
        ));
    }

    assert!(
        documents.len() > 20,
        "found only {} markdown documents — the walk is broken, and a broken walk is a \
         guard that passes because it checked nothing",
        documents.len()
    );
    documents
}

/// An opt-out with no reason is an opt-out nobody can review.
///
/// The marker exists so a document may say something true that this guard would
/// otherwise call drift — `COMPATIBILITY.md` counts the names the original specs
/// prescribed, not the tools that ship. That is a judgement, and a judgement
/// with no stated basis is indistinguishable from someone silencing a failure.
#[test]
fn every_historical_count_opt_out_states_a_reason() {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = vec![root.join("README.md")];
    walk(&root.join("docs"), &mut paths);
    walk(&root.join("examples"), &mut paths);
    paths.sort();

    let mut opted_out = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some((_, rest)) = text.split_once(HISTORICAL_COUNT) else {
            continue;
        };
        let reason = rest.split("-->").next().unwrap_or("").trim();
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        assert!(
            reason.len() >= 30,
            "`{name}` opts out of the count guards with `{HISTORICAL_COUNT}{reason} -->`, \
             which says nothing a reviewer can weigh. Write why the counts in this document \
             are not this repository's."
        );
        opted_out.push(name);
    }

    // Not a cap, a record: the exemptions should be few enough to read, and a
    // number that starts climbing means the rule is being worked around rather
    // than the documents being fixed.
    assert!(
        opted_out.len() <= 4,
        "{} documents now opt out of the count guards ({}). Each one is a document nothing \
         checks; if the list is growing, the rule is wrong or the documents are.",
        opted_out.len(),
        opted_out.join(", ")
    );
}

/// The English word for a small number, for prose that spells counts out.
///
/// Covers the range a tool surface plausibly occupies. It stopped at twenty
/// once, and the twenty-first tool made the guard demand `21 tools` of a README
/// that correctly said `twenty-one` — a guard failing on its own gap rather
/// than on drift.
fn spelled(n: usize) -> String {
    const ONES: [&str; 20] = [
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
    ];
    const TENS: [&str; 5] = ["twenty", "thirty", "forty", "fifty", "sixty"];

    if let Some(word) = ONES.get(n) {
        return (*word).to_owned();
    }
    let Some(tens) = TENS.get(n / 10 - 2) else {
        return n.to_string();
    };
    match n % 10 {
        0 => (*tens).to_owned(),
        unit => format!("{tens}-{}", ONES.get(unit).copied().unwrap_or_default()),
    }
}

/// Every document that states a tool count must state a real one.
///
/// This guards the defect that produced it, twice over.
///
/// **First version:** the README claimed "twelve tools" while `tools/list`
/// returned fifteen, and the examples claimed seven where the bundled server
/// returned nine — numbers a first-time reader disproves with the very first
/// command they run. Nothing noticed, because the tool surface was guarded and
/// the prose about it was not.
///
/// **Then the guard itself proved too narrow.** It read `README.md` and nothing
/// else, and in the same turn it was passing, five other files drifted:
/// `repo-architecture.md` said eighteen, `dependency-matrix.md` and both
/// example READMEs said nine, `RUST-SHARED-CRATES.md` said "nine of the
/// fifteen". A guard scoped to one file certifies that one file.
///
/// So the rule is now negative rather than positive, which is what makes it
/// general: **no listed document may contain an `N tools` phrase whose N is not
/// a count some combination of servers actually serves.** New drift fails
/// without anyone remembering to extend a per-file expectation.
///
/// Deliberately checks the *rendered numeral*, spelled or in digits: the thing
/// that misleads a reader is the word on the page.
#[tokio::test]
async fn every_document_that_states_a_tool_count_states_a_real_one() {
    let documents = published_prose();

    let surfaces = surfaces().await;
    let total: usize = surfaces.iter().map(|s| s.tools.len()).sum();

    // Every number that may legitimately precede the word "tools" — which is
    // any subset of the servers, not just one server or all of them. The README
    // tells readers that running the bundled server *and* `tn-ins-mcp` together
    // gives 19, and that sentence is true.
    let counts: Vec<usize> = surfaces.iter().map(|s| s.tools.len()).collect();
    let mut legitimate: BTreeSet<usize> = BTreeSet::new();
    for mask in 1..(1_usize << counts.len()) {
        legitimate.insert(
            counts
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, c)| *c)
                .sum(),
        );
    }

    // The README still has to state the counts, not merely avoid wrong ones —
    // absence is its own kind of drift.
    let readme = include_str!("../../../README.md");
    for surface in &surfaces {
        let count = surface.tools.len();
        let heading = format!("({count} tools)");
        assert!(
            readme.contains(&heading),
            "README has no `{heading}` heading for {} — it serves {count} tools. \
             The per-server headings live under `## 7. All {} tools`.",
            surface.server,
            spelled(total)
        );
    }
    assert!(
        readme.contains(&format!("{} tools", spelled(total))),
        "README never says `{} tools`, but the family serves {total}",
        spelled(total)
    );

    // And nowhere in the published prose may a count appear that is not real.
    for (path, text) in &documents {
        for wrong in 1..=40_usize {
            if legitimate.contains(&wrong) {
                continue;
            }
            for phrase in [
                format!("{wrong} tools"),
                format!("{} tools", spelled(wrong)),
            ] {
                assert!(
                    !states_count(text, &phrase),
                    "`{path}` says `{phrase}`. The family serves {total} tools across \
                     {} servers ({}); no combination of them serves {wrong}.\n\n\
                     If this document deliberately counts something else — the names a \
                     spec prescribed, a measurement taken on a date — mark it with \
                     `{HISTORICAL_COUNT} … -->` and say so.",
                    surfaces.len(),
                    surfaces
                        .iter()
                        .map(|s| format!("{} {}", s.server, s.tools.len()))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
    }
}

/// Every tool count the README writes as a bare numeral must be real too.
///
/// The test above looks for the phrase `N tools`, and the README states counts
/// two other ways that phrase does not reach — both of which had drifted, and
/// both silently, in a document written for someone who has never used an MCP
/// server:
///
/// - § 3's table has a **`Tools` column**, and every one of its seven rows said
///   `13` against a surface of 17. The mermaid diagram four lines below it said
///   17, so the page disagreed with itself on the screen.
/// - § 4 tells a reader to pipe `tools/list` into `wc -l` and says
///   **`# expect: 9`**. That is the very first command the install instructions
///   give, and following it produced 17.
///
/// Neither is prose, so neither can be caught by looking for words. This reads
/// the two shapes structurally and holds them to the same set of real counts.
#[tokio::test]
async fn every_tool_count_written_as_a_bare_numeral_is_real() {
    let readme = include_str!("../../../README.md");
    let surfaces = surfaces().await;
    let counts: Vec<usize> = surfaces.iter().map(|s| s.tools.len()).collect();
    let mut legitimate: BTreeSet<usize> = BTreeSet::new();
    for mask in 1..(1_usize << counts.len()) {
        legitimate.insert(
            counts
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, c)| *c)
                .sum(),
        );
    }

    let cell = |line: &str, index: usize| -> Option<String> {
        line.split('|')
            .nth(index)
            .map(|c| c.trim().trim_matches('*').trim().to_owned())
    };

    // A `Tools` column, wherever one appears.
    let mut column: Option<usize> = None;
    for line in readme.lines() {
        if !line.trim_start().starts_with('|') {
            column = None;
            continue;
        }
        if let Some(at) = line
            .split('|')
            .position(|c| c.trim().eq_ignore_ascii_case("Tools"))
        {
            column = Some(at);
            continue;
        }
        let Some(at) = column else { continue };
        let Some(value) = cell(line, at) else {
            continue;
        };
        let Ok(stated) = value.parse::<usize>() else {
            continue;
        };
        assert!(
            legitimate.contains(&stated),
            "README's `Tools` column says {stated} on the row `{}`, and no combination of \
             servers serves {stated} ({}).",
            line.trim(),
            counts
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(" + ")
        );
    }

    // `# expect: N` beside a piped `tools/list`.
    let mut checked = 0;
    for (at, _) in readme.match_indices("# expect: ") {
        let rest = readme.get(at + "# expect: ".len()..).unwrap_or_default();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let Ok(stated) = digits.parse::<usize>() else {
            continue;
        };
        checked += 1;
        assert!(
            legitimate.contains(&stated),
            "README tells the reader to `# expect: {stated}` from a tool listing, and no \
             server serves {stated} tools."
        );
    }
    assert!(
        checked > 0,
        "the README no longer has an `# expect: N` line, so this half of the guard is \
         checking nothing — either restore the check-it-runs command or delete this"
    );
}

/// Every document that states how many *programs* exist must state the real number.
///
/// The sibling above guards tool counts. Nothing guarded binary counts, and on
/// 2026-08-16 that cost more than a wrong sentence.
///
/// `tn-interieur-mcp` was built, documented and merged in M5. Ten documents and
/// two build files went on saying seven — including `scripts/package-release.sh`
/// and the `Dockerfile`, which are not prose but *the lists that decide what
/// ships*. Every archive and every container image would have been one server
/// short, and nothing would have failed: a binary nobody names is a binary
/// nobody misses. The README meanwhile said "seven programs" directly above a
/// table with eight rows in it.
///
/// So this is not a documentation-tidiness test. It is the guard that would
/// have turned a silent release defect into a red build. The two build files
/// now derive their lists from `servers/` instead of repeating them; this holds
/// the prose to the same source of truth.
/// `crates` is checked alongside, because it was the unguarded twin.
///
/// Every argument above applied to `crates/` word for word, and nothing checked
/// it: "the eleven library crates" and "The eleven crates in `crates/`" were
/// headings above tables that the count guards never read, in the two documents
/// that are the inventory. Both are now generated, so they cannot go stale — but
/// the count is stated in six other places that are not.
#[test]
fn every_document_that_states_a_program_count_states_a_real_one() {
    let documents = published_prose();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let directories = |dir: &str| -> usize {
        let path = root.join(dir);
        std::fs::read_dir(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .count()
    };

    // Read from the tree rather than from a constant here, so this test cannot
    // become the eleventh place that says seven.
    let servers = directories("servers");
    let crates = directories("crates");
    assert!(
        servers > 1 && crates > 1,
        "found {servers} server and {crates} crate directories — the walk is broken"
    );

    // Absence is its own drift: the README must state it, not merely avoid
    // stating it wrongly.
    let readme = documents
        .iter()
        .find(|(path, _)| path == "README.md")
        .map(|(_, text)| text.as_str())
        .expect("README.md is in the published prose");
    assert!(
        states_count(readme, &format!("{} programs", spelled(servers)))
            || states_count(readme, &format!("{servers} programs")),
        "README never says how many programs there are, and there are {servers}"
    );

    // Each noun group with its directory, its real count, and the `in \`dir/\``
    // phrasing that names it.
    let subjects: [(usize, &str, &[&str]); 2] = [
        (
            servers,
            "servers/",
            &["binaries", "programs", "server programs"],
        ),
        (
            crates,
            "crates/",
            &["crates", "library crates", "shared crates"],
        ),
    ];

    for (path, text) in &documents {
        for (real, dir, nouns) in subjects {
            // Rule 1: a count larger than the number of directories is
            // impossible under any reading, subset or total.
            for wrong in (real + 1)..=24_usize {
                for noun in nouns {
                    for phrase in [
                        format!("{wrong} {noun}"),
                        format!("{} {noun}", spelled(wrong)),
                    ] {
                        assert!(
                            !states_count(text, &phrase),
                            "`{path}` says `{phrase}`, but only {real} directories exist \
                             under {dir}"
                        );
                    }
                }
            }

            // Rule 2: phrasings that can only mean *all* of them must say the
            // real number. A bare `N binaries` is deliberately not checked —
            // `dependency-matrix.md` says "anything two binaries need moves down
            // into a crate" and "five binaries are 26 lines long", and both are
            // true statements about a subset. Flagging those would make the
            // guard something people delete rather than something they trust.
            for wrong in 1..=24_usize {
                if wrong == real {
                    continue;
                }
                for noun in nouns {
                    for shape in [
                        format!("all {wrong} {noun}"),
                        format!("all {} {noun}", spelled(wrong)),
                        format!("the {wrong} {noun}"),
                        format!("the {} {noun}", spelled(wrong)),
                        format!("there are {wrong} {noun}"),
                        format!("there are {} {noun}", spelled(wrong)),
                        format!("{wrong} {noun} are built"),
                        format!("{} {noun} are built", spelled(wrong)),
                        format!("{wrong} {noun} in `{dir}`"),
                        format!("{} {noun} in `{dir}`", spelled(wrong)),
                    ] {
                        assert!(
                            !states_count(text, &shape),
                            "`{path}` says `{shape}`. {real} directories exist under {dir}"
                        );
                    }
                }
            }
        }
    }
}

/// Does `text` state exactly this count?
///
/// Case-insensitive, because prose capitalises at a sentence start —
/// `dependency-matrix.md` drifted as "Nine tools", mid-table.
///
/// Boundary-aware on the left, and both false positives it prevents were
/// produced by earlier drafts of this very function:
///
/// - `3 tools` matches inside `13 tools`, so a digit before the match
///   disqualifies it;
/// - `one tools` matches inside **`twenty-one tools`**, so a *hyphen* before
///   the match disqualifies it too. Spelled compounds are hyphenated, which
///   makes `-` part of the numeral rather than a separator.
fn states_count(text: &str, phrase: &str) -> bool {
    let (text, phrase) = (text.to_lowercase(), phrase.to_lowercase());
    text.match_indices(&phrase).any(|(at, _)| {
        text.get(..at)
            .and_then(|before| before.chars().next_back())
            .is_none_or(|c| !c.is_alphanumeric() && c != '-')
    })
}

// ------------------------------------------- the specs' own prescribed names

/// Every tool the original nine specs named must have a recorded outcome.
///
/// The nine server specs uploaded on 2026-07-31 name 33 tools. Sixteen ship
/// under different names, several were deliberately refused, and eight are
/// blocked by portals that do not answer — all defensible, and all worthless
/// unless a reader can find out which is which.
///
/// The per-spec § 0.1 blocks did not deliver that. They were written from
/// GitHub issue #28 rather than from the specs' own § 5 lists, so two names —
/// `listagriculturalcooperatives` and `liststopsbyarea` — had no outcome
/// anywhere and nobody noticed for weeks. This test makes that failure mode a
/// build failure: `COMPATIBILITY.md` must mention every prescribed name.
///
/// It deliberately does *not* check what the outcome says. A test cannot judge
/// whether "not built" is well-reasoned; it can insist the question was
/// answered somewhere a reader will find it.
#[test]
fn every_prescribed_tool_has_a_recorded_outcome() {
    // Transcribed from § 5 of each spec as uploaded, not from any later
    // revision of them — the point is to measure against what was asked for.
    const PRESCRIBED: [(&str, &str); 33] = [
        ("MCP-01", "searchdatasets"),
        ("MCP-01", "getdatasetdetails"),
        ("MCP-01", "getresourceschema"),
        ("MCP-01", "queryresourcerows"),
        ("MCP-01", "listorganizations"),
        ("MCP-01", "listthemes"),
        ("MCP-01", "getdownloadlink"),
        ("MCP-02", "getclimateobservations"),
        ("MCP-02", "getcropproduction"),
        ("MCP-02", "getwaterresources"),
        ("MCP-02", "listagriculturalcooperatives"),
        ("MCP-03", "searchstatisticalcubes"),
        ("MCP-03", "listcubedimensions"),
        ("MCP-03", "resolvedimensionelement"),
        ("MCP-03", "getobservations"),
        ("MCP-03", "refreshcatalogue"),
        ("MCP-04", "findneareststops"),
        ("MCP-04", "liststopsbyarea"),
        ("MCP-04", "findtaxilines"),
        ("MCP-05", "findculturalinstitutions"),
        ("MCP-05", "findculturalevents"),
        ("MCP-07", "listenvironmentfiles"),
        ("MCP-07", "getfilemetadata"),
        ("MCP-07", "queryenvironmentrecords"),
        ("MCP-07", "refreshenvironmentcatalogue"),
        ("MCP-08", "searchpetroleumcontracts"),
        ("MCP-08", "getenergybalance"),
        ("MCP-08", "getminingproduction"),
        ("MCP-08", "getusefuladdresses"),
        ("MCP-09", "listpublicdatasets"),
        ("MCP-09", "getdatasetinventorydetails"),
        ("MCP-09", "searchinventorybytheme"),
        ("MCP-09", "listopeninventories"),
    ];

    let ledger = include_str!("../../../docs/01-program/COMPATIBILITY.md");
    let mut missing: Vec<&str> = Vec::new();
    for (spec, name) in PRESCRIBED {
        if !ledger.contains(name) {
            missing.push(name);
            eprintln!("{spec} § 5 named `{name}`, and COMPATIBILITY.md never mentions it");
        }
    }
    assert!(
        missing.is_empty(),
        "{} of {} prescribed tools have no recorded outcome: {}. \
         Add each to `## Every tool the original specs named` — shipped under a new name, \
         refused with a reason, or blocked with its issue.",
        missing.len(),
        PRESCRIBED.len(),
        missing.join(", ")
    );
}
