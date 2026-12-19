# 8. MCP protocol, client interoperability, and developer experience

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q087 to Q095: 9 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category asks whether the Model Context Protocol (MCP, the open protocol AI clients use to call tools on a server) surface of the server family is well defined, consistently implemented and tested, whether it works across the clients people actually use, and whether a developer can discover, understand and integrate it. It answers questions [Q087](#q087) to [Q095](#q095). The audit finds a deliberately narrow, well-tested tools-only protocol surface, and a client-compatibility story whose documentation claims more than the repository can prove. Most open items are documentation, validation and owner decisions, not defects in the protocol code.

What this category owns:

- supported protocol revisions and transports ([Q087](#q087)) and the lifecycle, negotiation and session behaviour ([Q088](#q088));
- which optional protocol features exist and how absence is communicated ([Q089](#q089));
- which clients must work, how that is tested, and how client differences are handled ([Q090](#q090), [Q091](#q091), [Q092](#q092));
- developer discovery, documentation, metadata and tool naming and schema design ([Q093](#q093), [Q094](#q094), [Q095](#q095)).

What it leaves to neighbours:

- Protocol security, authentication, OAuth 2.1 and the threat model for untrusted portal text belong to category 11.
- Versioning of tool contracts, deprecation policy and release comparison belong to category 9.
- Protocol efficiency (response size, payload doubling, latency budgets) belongs to category 12; this category only records where it touches client behaviour.
- Hosting, deployment and network design are out of scope for the whole audit.

## Current-state architecture

Fact only. Each family server is a binary that wraps the shared MCP library code and speaks the protocol through the `rmcp` software development kit (SDK), locked at version 3.12.1 in the audit tree ([Q087](#q087), [Q088](#q088)).

- **Identity and capabilities.** `crates/tn-mcp-common/src/identity.rs:90-101` builds the server description for every server: the preferred protocol revision `2026-07-28`, instructions, a website URL and the tools capability only. A test asserts all server types agree (`tests/conformance/tests/protocol.rs::every_server_pins_the_same_protocol_version`). The pin is a preference, not a floor: clients using the revisions from `2024-11-05` to `2025-11-25` negotiate at their own revision through `initialize` ([Q087](#q087)).
- **Transports.** Standard input and output is the default; Streamable HTTP is selected by configuration. HTTP with server-sent events is documented as closed and not built (`docs/01-program/TRANSPORTS.md:13-37`). Remote mode runs with sessions off and plain JSON responses on one path (`crates/tn-mcp-remote/src/serve.rs:189-210`), so no per-connection business state exists ([Q088](#q088)).
- **Surface hints.** The tool list and the `server/discover` answer for the newest revision are built in one place with a five-minute cache hint (`crates/tn-mcp-common/src/surface.rs:53-88`).
- **Dispatch.** Every tool call passes one function with a 600-second deadline, a cancellation race, argument checks and a response budget (`crates/tn-mcp-common/src/instrument.rs:126-325`). A progress heartbeat is created only when the client sends a progress token (`crates/tn-mcp-common/src/instrument.rs:224-275`).
- **Errors and output.** Failures are tool results with text and metadata, never structured content (`crates/tn-mcp-common/src/error.rs:240-281`). Schemas are flattened to a portable subset (`crates/tn-mcp-common/src/portable.rs:72-82`).
- **Client matrix.** `docs/01-program/COMPATIBILITY.md:214-223` names client families and marks two as tested ([Q090](#q090)).
- **Tests.** The conformance suite under `tests/conformance/tests/` runs a simulated client built with the SDK and no declared capabilities (`tests/conformance/tests/common/mod.rs:30-53`) at five protocol revisions, plus a real HTTP lifecycle at two ([Q087](#q087), [Q090](#q090)).
- **Discovery.** Golden files pin the tool surface and schemas (`tests/conformance/golden/`); the README tool reference is checked for tool names and counts only ([Q093](#q093)).

What does not exist, and how that was verified:

- Resources, prompts, completions, logging, tasks, sampling, elicitation and roots: a search of crates, servers and tests for the SDK calls that enable them returned nothing ([Q089](#q089)). Unadvertised list methods answer `-32601` at all five revisions.
- Any branch on client identity or declared capability: a search for client-information reads found only two test fixtures ([Q091](#q091), [Q092](#q092)).
- A dated record of any named client product being run: a search of docs, examples and the README found only the prior audit text ([Q090](#q090)).
- A registry descriptor, bundle manifest or `llms.txt` file: a directory search printed nothing ([Q093](#q093), [Q094](#q094)).
- Any repository test of the SDK-owned wire errors (unsupported version, header mismatch) ([Q088](#q088)).

## Assessment

Status picture, counted from the nine records: decisions are recorded for four questions ([Q087](#q087), [Q088](#q088), [Q092](#q092), [Q095](#q095)) and undecided for five ([Q089](#q089), [Q090](#q090), [Q091](#q091), [Q093](#q093), [Q094](#q094)). Implementation is complete for three ([Q087](#q087), [Q088](#q088), [Q091](#q091)) and partial for six. Evidence is test-verified for four ([Q087](#q087), [Q088](#q088), [Q089](#q089), [Q095](#q095)), code-verified for four ([Q091](#q091) to [Q094](#q094)) and conflicting for one ([Q090](#q090)).

Adequacy. The design keeps variance low on purpose: tools only, no session state, no dependence on client identity, explicit paging arguments, and a text mirror of every structured answer. That is a sound choice for a read-only family, and the mechanical rules (names, closed schemas, dated figures, routing text, byte budgets) are well guarded ([Q088](#q088), [Q091](#q091), [Q095](#q095)).

Contradictions and gaps.

- The client matrix says "Tested" for two clients while no dated run exists, which breaches the repository's own evidence rule in `CONTRIBUTING.md` ([Q090](#q090)). The one client-specific design choice, no structured content on errors, rests on an unreproduced third-party report.
- The suite client is the same SDK as the server and declares no capabilities, so SDK-shared defects and capability variation are untested ([Q090](#q090), [Q091](#q091)).
- SDK-owned wire behaviour (unsupported-version error, headers, 404 and 405 mapping, cancellation on HTTP disconnect) has no repository test, so an SDK upgrade can change it silently ([Q087](#q087), [Q088](#q088)).
- The four single-portal binaries are checked for names and routing only ([CR-063](code-review.md#cr-063), [Q090](#q090)).
- `fetch` lists PDF resources as fetchable and then refuses them ([CR-028](code-review.md#cr-028), [Q092](#q092)).
- A progress write is awaited without a bound inside dispatch ([CR-136](code-review.md#cr-136), [Q091](#q091)); worst-case retry latency exceeds typical client timeouts ([CR-036](code-review.md#cr-036)).
- No document lists supported and unsupported protocol features or client-capability behaviour ([Q089](#q089), [Q091](#q091)).
- README argument tables are unchecked against schemas, limits are not reachable through MCP, and no registry descriptor exists ([Q093](#q093), [Q094](#q094)).
- Tool selection is steered but never measured, and the shared `search` and `fetch` names collide if several servers are installed together ([Q092](#q092), [Q095](#q095)).

## Target direction (proposed)

Everything below is proposed and needs owner approval.

1. **Make the claims match the evidence first.** Downgrade the two "Tested" cells until a dated client-verification log exists, and add a guard that fails on an unlinked claim: [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175). Alternative: leave the cells and add a caveat. Trade-off: the downgrade is honest at once but looks weaker to readers.
2. **Pin SDK-owned behaviour.** Add raw HTTP conformance tests for version errors, required headers, 404 and 405 mapping, and disconnect cancellation: [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172). Add a non-SDK client run and protocol suites for the single-portal binaries: [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173). This costs test time, and a second client stack adds maintenance, but it is the only way to see SDK-shared faults.
3. **Keep tools-only and write it down.** Record the v1 feature boundary and document the supported and unsupported features and client-capability behaviour: [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174), [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174). The alternative, adding resources or prompts, widens the surface and the test burden and is a product choice.
4. **Fix the two small defects.** Make `fetch` stop advertising PDF ids it refuses ([#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181)) and bound the progress write ([#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180)).
5. **Developer experience.** Publish registry and bundle descriptors ([#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189), [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189)), guard README argument tables ([#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239)), add client configurations ([#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190)), write the tool-authoring checklist ([#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192), [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192)), and French and Arabic guides ([#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191)).
6. **Measure tool selection** with an opt-in evaluation harness before rewriting descriptions ([#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176), [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176)), and decide how `search` and `fetch` behave when servers are combined ([#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110)).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by |
|---|---|---|---|
| Which optional MCP features the family offers in v1 (resources, prompts, completions, Tasks) | Product Owner | [Q089](#q089) | [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) |
| Which clients and transports are v1 targets, and who records dated verification | Product Owner | [Q090](#q090) | [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110), [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175) |
| Response-size target and how client-capability differences are treated | Technical Lead | [Q091](#q091) | [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) |
| Publishing channels and machine-readable descriptors | Product Owner | [Q093](#q093), [Q094](#q094) | [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189), [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) |
| Minimum integration documentation set per client, and audience languages | Product Owner | [Q094](#q094) | [#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190), [#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191) |

Two further owner confirmations are requested on questions whose position is already recorded as decided, so they are not listed as open decisions above. For [Q087](#q087) the Technical Lead is asked to confirm the protocol floor and the rule for retiring a revision, which `docs/01-program/COMPATIBILITY.md` documents as no floor ([#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141), item 23 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)). For [Q095](#q095) the Product Owner is asked how the generic `search` and `fetch` tools behave when several servers are installed together ([#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110)).

## Validation plan

Tests that exist and passed in the baseline run:

- `tests/conformance/tests/protocol.rs::every_server_pins_the_same_protocol_version`, `the_tool_schemas_match_the_golden_record`, `every_tool_description_helps_a_model_choose`.
- `tests/conformance/tests/client_simulation.rs::every_server_negotiates_down_to_the_first_revision`, `every_revision_the_sdk_knows_is_simulated`, `an_unadvertised_method_is_not_found`, `a_tool_answer_is_readable_without_structured_content`.
- `tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http`, `an_initializing_client_still_calls_over_http`.
- `tests/conformance/tests/instrumentation.rs::a_long_call_reports_progress_before_its_result`, `a_call_the_client_cancels_is_dropped` (in-process client only).
- `tests/conformance/tests/client_portability.rs::every_input_schema_is_in_the_subset_every_client_reads`.
- `tests/conformance/tests/documented_counts.rs::every_tool_the_family_serves_appears_in_the_readme` (names only).

Tests or measurements that do not exist yet (proposed):

- raw HTTP tests for SDK-owned MUST behaviour and disconnect cancellation ([#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172));
- a run by a client built on a different SDK, and protocol suites for the single-portal binaries ([#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173));
- a test with a capability-declaring client ([#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174)) and a stalled-reader test for the progress write ([#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180));
- a fetch-then-read test for a PDF resource id ([#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181));
- a README-versus-schema argument guard ([#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239));
- a tool-selection evaluation reporting per-model rates before and after description changes ([#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176)).

Reviews and sign-offs: the Product Owner approves the v1 client and feature boundary; the Technical Lead approves test additions and any SDK upgrade; a dated client-verification log is signed by whoever runs each client.

## Cross-references

- [Q009](02-capability-architecture-and-mcp-surface.md#q009), [Q011](02-capability-architecture-and-mcp-surface.md#q011): how capabilities are organised and how tools are grouped and named to avoid overwhelming clients; category 2 owns those principles, this category only checks the advertised result.
- [Q019](02-capability-architecture-and-mcp-surface.md#q019): how deterministic tools are and how approximate behaviour is described to clients; owned by category 2.
- [Q038](04-canonical-data-model-and-semantic-interoperability.md#q038): machine-readable definitions, units and code lists; owned by category 4.
- [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052): source attribution, caveats and limitations in answers; owned by category 5.
- [Q096](09-evolution-versioning-and-extensibility.md#q096) to [Q099](09-evolution-versioning-and-extensibility.md#q099): category 9 owns versioning of tool contracts, deprecation and release-to-release contract tests.
- [Q139](11-security-architecture.md#q139): handling of malformed messages, unexpected sequences and version inconsistencies without exposing internal information; owned by category 11.
- [Q158](11-security-architecture.md#q158), [Q161](11-security-architecture.md#q161): category 11 owns prompt injection and the separation of data from instructions.
- [Q184](12-performance-architecture.md#q184): balance of static and dynamic capability discovery as the catalogue grows; owned by category 12.
- [Q223](12-performance-architecture.md#q223): propagation of cancellation to underlying work; owned by category 12.
- [Q237](12-performance-architecture.md#q237): performance evaluation across clients and usage patterns; owned by category 12.
- [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#76](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/76), [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80), [#81](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/81), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82), [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83): existing GitHub issues for OAuth, owner decisions and the open epics this category relies on.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 4 | 5 | 0 | 0 |
| 8.1 Protocol and transport behavior | 3 | 2 | 1 | 0 | 0 |
| 8.2 Client interoperability | 3 | 1 | 2 | 0 | 0 |
| 8.3 Developer experience and discoverability | 3 | 1 | 2 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 3 | 6 | 0 | 0 |
| 8.1 Protocol and transport behavior | 3 | 2 | 1 | 0 | 0 |
| 8.2 Client interoperability | 3 | 1 | 2 | 0 | 0 |
| 8.3 Developer experience and discoverability | 3 | 0 | 3 | 0 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 9 | 4 | 4 | 0 | 0 | 1 | 0 |
| 8.1 Protocol and transport behavior | 3 | 3 | 0 | 0 | 0 | 0 | 0 |
| 8.2 Client interoperability | 3 | 0 | 2 | 0 | 0 | 1 | 0 |
| 8.3 Developer experience and discoverability | 3 | 1 | 2 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 4 | 1 | 4 | 0 |
| 8.1 Protocol and transport behavior | 3 | 1 | 1 | 1 | 0 |
| 8.2 Client interoperability | 3 | 2 | 0 | 1 | 0 |
| 8.3 Developer experience and discoverability | 3 | 1 | 0 | 2 | 0 |

## Answer records

## 8.1 Protocol and transport behavior

<a id="q087"></a>

### Q087 — Which MCP protocol versions and transport mechanisms will be supported, and what compatibility requirements determine that choice?

| Field | Value |
|---|---|
| Subcategory | 8.1 Protocol and transport behavior |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED because COMPATIBILITY.md and TRANSPORTS.md state the protocol preference, the no-floor rule and the closed HTTP+SSE decision; IMPLEMENTED and TEST_VERIFIED because five conformance tests that passed in test_all.log drive real handshakes at every SDK-known revision. EXTERNALLY_VERIFIABLE because the remaining open questions (what the specification currently requires, which client revisions are in use) are answered by the specification and client vendors, not by this code.

**Current state (fact).**

**Protocol versions.** Every server pins MCP `2026-07-28` as its preferred revision (`ServerIdentity::into_server_info`, `crates/tn-mcp-common/src/identity.rs:90-101`), and a conformance test asserts all four server types agree (`protocol.rs::every_server_pins_the_same_protocol_version`). The pin is a preference, not a floor: rmcp's supported list is not narrowed, so clients on `2024-11-05`, `2025-03-26`, `2025-06-18` and `2025-11-25` negotiate at their own revision through `initialize`, and a `2026-07-28` client uses `server/discover` (`docs/01-program/COMPATIBILITY.md:15-53`). `client_simulation.rs` lists the five revisions (`:53-62`), compares the list with `ProtocolVersion::KNOWN_VERSIONS` (`every_revision_the_sdk_knows_is_simulated`) and asserts each server answers at the revision asked for (`every_server_negotiates_down_to_the_first_revision`). An `initialize` that names `2026-07-28` is answered at `2025-11-25` (`an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake`).

**Transports.** Two: stdio (default) and Streamable HTTP selected by `TN_MCP_TRANSPORT=http`; anything else falls back to stdio (`docs/01-program/TRANSPORTS.md:13-31`). Remote mode runs rmcp's `StreamableHttpService` with `legacy_session_mode = false` and `json_response = true` on the single path `/mcp` (`crates/tn-mcp-remote/src/serve.rs:193-210`). HTTP+SSE is documented as a closed decision and is not built (`TRANSPORTS.md:33-37`). Real HTTP is exercised at `2026-07-28` and `2025-11-25` only (`remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http`, `an_initializing_client_still_calls_over_http`); the three older revisions run over an in-memory pipe.

**Compatibility requirements recorded.** The stated drivers are: most deployed clients still initialise on 2025-11-25 or earlier (`COMPATIBILITY.md:41-46`), an HTTP+SSE-only client is explicitly unsupported (`:223,269-272`), and an OAuth-only client cannot connect to a token-protected server (`:221,258-267`). Owner decision #68 item 23 ('choose a protocol floor') is still unticked in the issue.

**Evidence.**

- code — `crates/tn-mcp-common/src/identity.rs:90-101` — Pins ProtocolVersion::V_2026_07_28 and declares only the tools capability.
- doc — `docs/01-program/COMPATIBILITY.md:15-53` — States the 2026-07-28 preference, 'a preference, not a floor', and the initialize / server/discover split.
- doc — `docs/01-program/TRANSPORTS.md:13-37` — Two transports, stdio default, unrecognised value falls back to stdio, HTTP+SSE closed decision.
- test — `tests/conformance/tests/client_simulation.rs::every_server_negotiates_down_to_the_first_revision` — Passed in test_all.log: all four servers answer at each of the five revisions asked for.
- test — `tests/conformance/tests/client_simulation.rs::every_revision_the_sdk_knows_is_simulated` — Passed: the simulated list equals rmcp's KNOWN_VERSIONS, so a revision the SDK adds fails the suite until simulated.
- test — `tests/conformance/tests/protocol.rs::every_server_pins_the_same_protocol_version` — Passed: every server advertises 2026-07-28 and the tools capability only.
- test — `tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http` — Passed: a real rmcp client in Discover mode negotiates 2026-07-28 against the real HTTP edge.
- test — `tests/conformance/tests/remote_lifecycle.rs::an_initializing_client_still_calls_over_http` — Passed: a 2025-11-25 client initialises and calls over real HTTP.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::the_initialize_handshake_an_older_client_sends_still_answers` — Passed: the real stdio binary answers an initialize at 2025-11-25 and lists 20 tools.
- code — `crates/tn-mcp-remote/src/serve.rs:189-210` — legacy_session_mode=false, json_response=true, Origin enforcement, single StreamableHttpService on /mcp.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 23 'Protocol policy (M11): choose a protocol floor (keep 2024-11-05, or set 2025-06-18)' is unticked; item 20 asks whether ChatGPT is a v1 target, which decides OAuth.
- external — <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports> — 2026-07-28 defines stdio and Streamable HTTP; HTTP+SSE is deprecated (as read in the MCP specification for this audit).

**Assessment.**

The version and transport policy is documented, consistent across servers and exercised by passing tests; supporting every SDK-known revision exceeds the specification minimum and is the right default while most deployed clients initialise. Limits: (1) wire-level version behaviour (the `-32022` unsupported-version error, HTTP 400 mapping, header requirements) is delegated to rmcp 3.12.1 and no repository test asserts it (`grep -rnE "32022|32020|HEADER_MISMATCH|UNSUPPORTED_PROTOCOL_VERSION" crates servers tests --include=*.rs` returned nothing); (2) the three oldest revisions are tested over an in-memory pipe, not HTTP; (3) the 'real client' in the suite is rmcp itself, so a bug shared by SDK client and server would not be seen (inference); (4) the Cargo lock holds rmcp 3.12.1 while the crate registry listed 3.13.0 as published on 2026-12-09 when it was checked for this audit, so protocol behaviour moves with SDK upgrades. The 'floor' question the owner was asked in #68 item 23 is effectively answered by the documented policy (no floor, tested to 2024-11-05) but has not been confirmed by the owner in the issue.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the preference-not-floor policy and dual-era operation; have the owner tick #68 item 23 with an explicit statement of the oldest revision supported and the trigger for dropping one (for example when rmcp removes it from KNOWN_VERSIONS, which already fails the suite). Add wire-level negative tests (see Q088) rather than changing policy. Alternative considered: set a floor at 2025-06-18; rejected for now because it would disconnect clients with no evidence of benefit, and the cost of keeping older revisions is a test list, not code. Dependency: owner answer on ChatGPT/OAuth (#68 item 20, #57) decides whether HTTP clients that cannot send a static bearer header are in scope.

**Validation.** Owner ticks #68 item 23 with the policy sentence; `cargo test -p tn-conformance --test client_simulation --test remote_lifecycle --test protocol` stays green; an rmcp upgrade that drops or adds a revision fails `every_revision_the_sdk_knows_is_simulated` before release.

**External sources.**

- MCP specification 2026-07-28, Versioning — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning> — retrieved 2026-12-11
- MCP specification 2026-07-28, Transports (stdio, Streamable HTTP) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports> — retrieved 2026-12-11

**Related questions.** [Q088](#q088), [Q089](#q089), [Q090](#q090), [Q096](09-evolution-versioning-and-extensibility.md#q096), [Q139](11-security-architecture.md#q139)

**GitHub work.**

- [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141) Decide the MCP protocol-version floor and the rule for retiring old protocol revisions — Decision P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q088"></a>

### Q088 — How will initialization, capability negotiation, session state, request sequencing, and protocol-version differences be handled consistently?

| Field | Value |
|---|---|
| Subcategory | 8.1 Protocol and transport behavior |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED: COMPATIBILITY.md and TRANSPORTS.md state the stateless-core rule and 'no transport-bound state'. IMPLEMENTED and TEST_VERIFIED for the positive lifecycle paths (passing negotiation, discover, cache-hint and unknown-method tests); the SDK-delegated negative paths are untested, which is raised as a gap rather than as a missing implementation. CODE_VERIFIABLE because everything is determinable from code, tests and the SDK source.

**Current state (fact).**

**Initialisation and negotiation** are done by rmcp; the repository supplies one `ServerConfig` per server with name, version, instructions, website URL, the pinned version and the tools capability only (`crates/tn-mcp-common/src/identity.rs:90-101`). A client on a revision with a handshake sends `initialize` and is answered at its own revision; a `2026-07-28` client sends `server/discover` instead, which each handler overrides and builds in one place with `ttlMs: 300000` and `cacheScope: public` (`crates/tn-mcp-common/src/surface.rs:53-88`). Older peers are sent neither hint (`client_simulation.rs::an_older_client_is_not_sent_cache_hints`).

**Session state.** Remote mode switches sessions off (`legacy_session_mode = false`, `crates/tn-mcp-remote/src/serve.rs:193`), so no session id is issued and no per-connection business state is kept; the tool list is fixed for the life of the process and identical for every caller (`surface.rs:3-36`). Paging inside tool results is by explicit `offset`/`next_offset` arguments, not by server-held cursors (`crates/tn-mcp-common/src/window.rs`, `tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`).

**Request sequencing.** There is no ordering requirement between calls: each `tools/call` passes through one `dispatch` with a 600 s deadline, a cancellation race, argument policing and a response budget (`crates/tn-mcp-common/src/instrument.rs:126-325`). Cancellation by `notifications/cancelled` is tested over an in-process client (`instrumentation.rs::a_call_the_client_cancels_is_dropped`); for HTTP the docs say closing the connection cancels and that a cancel notification is answered 202 and ignored (`COMPATIBILITY.md:240-250`), which no repository test exercises over HTTP.

**Version differences.** The tool surface does not shrink for older clients (`client_simulation.rs::the_tool_surface_does_not_shrink_for_an_older_client`), and tool answers are readable from `content` alone (`a_tool_answer_is_readable_without_structured_content`).

**Evidence.**

- code — `crates/tn-mcp-common/src/surface.rs:53-88` — tool_list and discovery build the complete, cacheable list and discover result in one place.
- code — `crates/tn-mcp-remote/src/serve.rs:189-210` — Sessions off (legacy_session_mode=false) and plain-JSON responses; the SDK service is built per config.
- code — `crates/tn-mcp-common/src/instrument.rs:126-325` — Single dispatch path: deadline, cancellation, argument policing, budget for every call regardless of transport.
- doc — `docs/01-program/COMPATIBILITY.md:141-147` — States 'Stateless core. No hidden per-connection business state' and deterministic catalogs.
- doc — `docs/01-program/TRANSPORTS.md:80-86` — Principle: no transport-bound state; a server value is built per session and nothing a tool returns depends on the transport.
- test — `tests/conformance/tests/client_simulation.rs::a_modern_client_is_told_the_surface_is_cacheable` — Passed: modern client receives ttlMs 300000 / public on tools/list and server/discover.
- test — `tests/conformance/tests/client_simulation.rs::the_tool_surface_does_not_shrink_for_an_older_client` — Passed: same tool names at each revision.
- test — `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found` — Passed: resources/list, resources/templates/list and prompts/list answer -32601 at every revision on every server.
- test — `tests/conformance/tests/remote_lifecycle.rs::neither_lifecycle_connects_without_the_token` — Passed: both lifecycles are refused at the edge without the bearer token.
- test — `tests/conformance/tests/instrumentation.rs::a_call_the_client_cancels_is_dropped` — Passed: cancellation via notification drops the call (in-process client, not HTTP).
- absence — `grep -rnE "32022|32020|HEADER_MISMATCH|UNSUPPORTED_PROTOCOL_VERSION|resultType|result_type" crates servers tests --include=*.rs` — Only surface.rs:75,102 (resultType on tools/list). No test asserts the unsupported-version error, header-mismatch error or resultType on tools/call; those are rmcp behaviour.
- external — <https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning> — 2026-07-28 removes initialize, requires per-request protocol version and client capabilities in _meta, and requires an unsupported-version error (as read in the MCP specification for this audit).

**Assessment.**

The design is consistent: one identity builder, one dispatch path, one place for surface hints, no server-held state. The residual risk is concentrated in behaviour that lives in rmcp and is not asserted here: required-header rejection, `-32022`, HTTP 404/405 mapping, `resultType` on call results, `io.modelcontextprotocol/serverInfo` in result `_meta` (a SHOULD whose presence is unverified), and cancellation when an HTTP client drops a plain-JSON request (the docs claim rmcp cancels on disconnect; reading the code and tests could not confirm it for non-SSE responses, and no wire capture was made; the 600 s deadline bounds it). Legacy HTTP clients are served with no session id; whether every legacy client tolerates that is a client-behaviour question not established. An SDK upgrade is therefore also a protocol-behaviour change with no negative-test net (inference).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a small conformance file that talks raw HTTP to the real edge and pins the SDK-owned behaviours the specification makes MUST (missing or contradicting `MCP-Protocol-Version`/`Mcp-Method` header, unsupported protocol version, unknown method over HTTP, GET/DELETE on `/mcp`, `resultType` on `tools/call`, serverInfo in `_meta`), plus one test that drops an HTTP connection mid-call and observes the tool stop. Alternatives: rely on rmcp's own test suite (cheaper, but an upgrade could silently change behaviour); accept as is. Trade-off: raw-wire tests encode rmcp 3.12 behaviour and need updating on upgrades, which is the point.

**Validation.** New tests fail when the SDK behaviour is altered (prove by pinning a deliberately wrong status in a scratch run); a recorded wire capture of one initialize, one discover and one tools/call over HTTP is attached to the issue; HTTP-disconnect test shows the tool future dropped before its deadline.

**External sources.**

- MCP specification 2026-07-28, Versioning — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning> — retrieved 2026-12-11
- MCP specification 2026-07-28, Transports (stdio, Streamable HTTP) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports> — retrieved 2026-12-11

**Related questions.** [Q087](#q087), [Q089](#q089), [Q091](#q091), [Q134](11-security-architecture.md#q134), [Q139](11-security-architecture.md#q139), [Q223](12-performance-architecture.md#q223)

**GitHub work.**

- [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172) Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q089"></a>

### Q089 — Which protocol features and optional capabilities will be supported, and how will unsupported or client-dependent features be communicated?

| Field | Value |
|---|---|
| Subcategory | 8.1 Protocol and transport behavior |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED because no repository document or issue decision states which optional protocol features the family will or will not offer; resources, prompts, completions and tasks are open roadmap items (#82: MCP-10/TOOL-30, and MCP-24 marked 'needs owner') with no recorded decision. PARTIAL because tools, progress, cancellation, annotations and cache hints exist while the optional server features are absent and no document lists them. TEST_VERIFIED for what is declared and refused (passing tests); HUMAN_DECISION_REQUIRED because the scope is a product trade-off.

**Current state (fact).**

**Supported.** The only capability declared is `tools`, without `listChanged` (`crates/tn-mcp-common/src/identity.rs:90-101`, test `identity::tests::only_the_tools_capability_is_declared`). Beyond that: titled, read-only-annotated tools with input and output schemas (`protocol.rs::every_tool_is_annotated_read_only_and_titled`, `every_tool_declares_both_schemas`), `tools/list` and `server/discover` cache hints, progress notifications for calls that carry a progress token (heartbeat every 5 s, `crates/tn-mcp-common/src/progress.rs:46`), cancellation and a 600 s deadline (`instrument.rs:139`), and a fixed `search`/`fetch` pair on every server for deep-research clients (`client_portability.rs::every_server_offers_search_and_fetch_with_one_string_argument`).

**Not supported.** Resources, resource templates, prompts, completions, logging, tasks, sampling, elicitation and roots are not implemented: `grep -rnE "enable_logging|enable_resources|enable_prompts|enable_completions|enable_tasks|create_message|elicit|list_roots|task_support" crates servers tests --include=*.rs` returns nothing. No server-initiated request exists. The curated flagship prompt is markdown only (`examples/prompts/flagship-path.md`).

**How absence is communicated.** By not declaring the capability and by refusing the methods: `resources/list`, `resources/templates/list` and `prompts/list` answer `-32601` at all five revisions on all four servers (`client_simulation.rs::an_unadvertised_method_is_not_found`). Optional features that need a client (sampling, elicitation) are never requested, so a client lacking them is unaffected. No document in `docs/` or the README lists which protocol features are unsupported (grep of README.md, `docs/01-program/*.md` and KNOWN-LIMITATIONS.md for prompts/resources/sampling/elicitation finds only the examples pointer at README.md:479); the only statements are code comments (`identity.rs:85-88`) and a test comment (`protocol.rs:360-362`). Roadmap items MCP-10 (resources/prompts/completions) and MCP-24 (Tasks, MCP Apps) are open work items in epics #82 and in the prior audit (`docs/07-reference/AUDIT-2026-11-27.md:1910,1928`).

**Evidence.**

- code — `crates/tn-mcp-common/src/identity.rs:83-101` — Doc comment and code: declares tools only, 'no prompts, no resources and no subscriptions'.
- test — `crates/tn-mcp-common/src/identity.rs::only_the_tools_capability_is_declared` — Passed (identity::tests::only_the_tools_capability_is_declared in test_all.log): prompts and resources are None.
- test — `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found` — Passed: unadvertised list methods answer METHOD_NOT_FOUND at all five revisions on all four servers.
- test — `tests/conformance/tests/protocol.rs::every_tool_is_annotated_read_only_and_titled` — Passed: every tool carries title and read-only/non-destructive/idempotent/open-world annotations.
- test — `tests/conformance/tests/instrumentation.rs::a_long_call_reports_progress_before_its_result` — Passed: a call with a progress token receives notifications/progress before its result.
- test — `tests/conformance/tests/client_portability.rs::every_server_offers_search_and_fetch_with_one_string_argument` — Passed: every server offers the search/fetch pair with one string argument.
- absence — `grep -rnE "enable_logging|enable_resources|enable_prompts|enable_completions|enable_tasks|create_message|elicit|list_roots|task_support" crates servers tests --include=*.rs` — No matches: no logging, resources, prompts, completions, tasks, sampling, elicitation or roots code exists.
- absence — `grep -n -iE "prompts|resources/list|sampling|elicitation|completion" README.md docs/01-program/COMPATIBILITY.md docs/01-program/TRANSPORTS.md docs/04-ops-reference/KNOWN-LIMITATIONS.md` — Only two hits: README.md:479 (pointer to the markdown prompt set) and COMPATIBILITY.md:520 ('sampling' in the sense of data sampling). No user-facing statement of which MCP protocol features are unsupported.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — Open M20 epic lists MCP-10 / TOOL-30 (resources, templates, prompts, completions) and MCP-24 (Tasks, MCP Apps, marked 'needs owner') as unticked work items; no decision on v1 scope is recorded.
- external — <https://modelcontextprotocol.io/specification/2026-07-28/deprecated> — Sampling, Roots and MCP logging are deprecated in 2026-07-28 with earliest removal on or after 2027-07-28 (as read in the MCP specification for this audit), so their absence carries no exposure.

**Assessment.**

Declaring only what is implemented is correct protocol practice and is tested. The family is intentionally tool-centric, and for a read-only data server the deprecated features (sampling, roots, MCP logging) are rightly absent. Weaknesses: (1) the scope decision is implicit: the roadmap treats resources/prompts as expansion, but no owner decision records that tools-only is the intended v1 boundary; (2) there is no consolidated, user-facing statement of supported and unsupported features, so a client author learns it only by receiving `-32601`; (3) clients that favour resources or prompts for data discovery get nothing to browse (inference; client usage patterns not measured). Tasks is an opt-in extension; with a 600 s deadline and calls that can approach client timeouts (see Q091) its absence is a trade-off, not a defect.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) the Product Owner records in #68/COMPATIBILITY.md that v1 is a tools-only surface with progress, cancellation and search/fetch, and which of resources, prompts, completions and Tasks are planned (MCP-10, MCP-24) or declined; (b) add a short 'Protocol feature support' table to COMPATIBILITY.md listing each MCP feature as supported, not supported or deprecated-in-2026-07-28, with what a client observes; (c) if resources/prompts are adopted, declare each capability only with a non-empty list and extend `an_unadvertised_method_is_not_found` accordingly, as MCP-10's acceptance already requires. Alternatives: expose datasets as resource templates first (cheap, high discoverability) or stay tools-only until client demand is shown. Trade-off: every added capability widens the tested and versioned surface (COMPATIBILITY.md semver table).

**Validation.** Owner decision recorded; COMPATIBILITY.md table exists and a doc check ties each 'supported' row to a declared capability; `protocol.rs` asserts that every declared capability has a non-empty list (MCP-10 acceptance).

**External sources.**

- MCP specification 2026-07-28 (versioning, lifecycle, transports) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28> — retrieved 2026-12-11
- MCP specification 2026-07-28, Deprecated features — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/deprecated> — retrieved 2026-12-11

**Related questions.** [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q015](02-capability-architecture-and-mcp-surface.md#q015), [Q088](#q088), [Q091](#q091), [Q093](#q093), [Q138](11-security-architecture.md#q138)

**GitHub work.**

- [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions — Decision P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## 8.2 Client interoperability

<a id="q090"></a>

### Q090 — Which MCP clients and client behaviors must the server interoperate with, and how will compatibility be tested rather than assumed?

| Field | Value |
|---|---|
| Subcategory | 8.2 Client interoperability |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CONFLICTING` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED because the owner has not decided which clients are v1 targets (#68 items 20 and 29 are open) even though COMPATIBILITY.md lists client families. PARTIAL because protocol and schema compatibility are tested with a simulated rmcp client while no named client product has a recorded test. CONFLICTING because COMPATIBILITY.md labels Claude Desktop and Cursor 'Tested' while the repository holds no dated client test and the same document says no suite can check a product's behaviour. HUMAN_DECISION_REQUIRED because choosing the client set and running dated manual tests are owner actions.

**Current state (fact).**

**Clients named.** `docs/01-program/COMPATIBILITY.md:214-223` has a matrix: Claude Desktop (stdio) **Tested**, Cursor (stdio) **Tested**, any stdio client and hosted token connectors **Expected to work**, a no-auth hosted connector via public mode, a deep-research client via `search`/`fetch`, a client requiring OAuth 2.1 **Not supported**, an HTTP+SSE-only client **Not supported**. Ready-made configs exist only for Claude Desktop, Cursor, a CLI and a hosted deployment (`examples/claude-desktop/`, `examples/cursor/`, `examples/cli/`, `examples/hosted/`); the Claude Code command appears in `examples/README.md:42`.

**What is actually tested.** Two suites test without a client product (`COMPATIBILITY.md:197-212`): `client_portability.rs` checks that every advertised input schema avoids `$ref`, `$defs`, `oneOf`, `anyOf`, `allOf` and `not` (`every_input_schema_is_in_the_subset_every_client_reads`), and `client_simulation.rs` drives an rmcp client through a real handshake and `tools/call` at five revisions, reading only `content`. The simulated client is `Implementation::new("conformance-client")` with `ClientCapabilities::default()` (`tests/conformance/tests/common/mod.rs:34-41`) over an in-memory pipe; `remote_lifecycle.rs` uses an rmcp HTTP client; `servers/tn-opendata-mcp/tests/first_response.rs` pipes JSON-RPC into the real binary. All of these ran and passed in `test_all.log`.

**Not established.** No file records a dated run of any named client (product, version, OS, date). Searching docs, examples and the README for a client-verification or client-tests log finds only the prior audit text; the prior audit finding (MCP-13 / DOC-18, 'Tested' with no recorded evidence) is still open work in epic #76 and #68 item 29 (who records dated tests for Claude Desktop, Cursor, VS Code, ChatGPT) is unticked. CONTRIBUTING.md:11-17 requires marking things UNKNOWN when they cannot be verified. The Cursor behaviour cited in COMPATIBILITY.md:112-117 is a third-party bug report that 'was not reproduced here'. The four single-portal binaries are covered for their advertised surface (golden list), portal routing and list_portals wording only, not by the protocol, schema, annotation or sanitisation suites (`tests/conformance/tests/single_portal.rs`; review finding [CR-063](code-review.md#cr-063)).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:197-223` — Client matrix: Claude Desktop and Cursor 'Tested', others 'Expected to work' or 'Not supported'; says no suite can check a specific product's behaviour.
- doc — `CONTRIBUTING.md:11-17` — Evidence rule: describe as verified only with a backing probe; otherwise mark UNKNOWN.
- code — `tests/conformance/tests/common/mod.rs:34-52` — The simulated client is rmcp with default (empty) ClientCapabilities connected over an in-memory duplex pipe.
- test — `tests/conformance/tests/client_portability.rs::every_input_schema_is_in_the_subset_every_client_reads` — Passed: no $ref/$defs/union keywords in any advertised input schema.
- test — `tests/conformance/tests/client_simulation.rs::a_tool_answer_is_readable_without_structured_content` — Passed: list_portals answer is parseable from text content alone at all five revisions.
- test — `tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http` — Passed: rmcp HTTP client against the real edge.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::the_initialize_handshake_an_older_client_sends_still_answers` — Passed: raw JSON-RPC piped into the real binary lists 20 tools.
- test — `tests/conformance/tests/handshake_examples.rs::every_snippet_file_shows_the_stateless_form` — Passed: documented hand-run requests use the stateless form.
- absence — `grep -rniE "client-verification|client-tests" docs examples README.md --include=*.md -l | grep -v 09-archive` — Only docs/07-reference/AUDIT-2026-11-27.md matches (as a proposal); no client-verification or client-tests log exists in the tree.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 29 'Client verification (M14): who records dated tests for Claude Desktop, Cursor, VS Code and ChatGPT' and item 20 'Is ChatGPT a v1 target' are unticked.
- issue — [#76](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/76) — M14 epic carries MCP-13 / DOC-18: the matrix says Tested with no recorded evidence; done-when is a CLIENT-VERIFICATION log and a test that fails on an unlinked 'Tested.'.

**Assessment.**

What can be checked without a client in the room is checked well: schema subset, five-revision negotiation, text-only readability, error shape. What cannot be established is behaviour in the products people use. The matrix therefore overstates evidence for two rows (a documentation defect against the repository's own evidence rule), and the one concrete client-specific design choice (no structuredContent on errors) rests on an unreproduced third-party report. The simulated client uses the same SDK as the server and declares no capabilities, so SDK-shared defects and client-capability variation are not exercised (inference). OAuth-only clients are excluded by decision and documented. Client choice for v1 (ChatGPT, VS Code, Windsurf, Zed, Gemini CLI, Codex) is open. Single-portal binaries are outside the protocol suites.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) Product Owner fixes the v1 client list and, for each, the transport and auth path (decides #68 items 20 and 29). (2) Downgrade the two 'Tested' cells to 'Expected to work, no dated test recorded' immediately, then add `docs/07-reference/CLIENT-VERIFICATION.md` with one row per client x version x OS x transport x date plus a transcript of `list_portals` and one failing call, and a conformance test that rejects 'Tested.' without a link into it (the MCP-13 acceptance). (3) Add one cross-implementation interop run (for example the TypeScript SDK client or the MCP Inspector CLI against the stdio binary and the HTTP edge) so protocol bugs shared by the Rust client and server are visible. (4) Run the protocol, schema and annotation suites over each single-portal binary. Alternatives: automate product tests (not feasible for closed GUI clients); keep the matrix as stated (breaks the evidence rule). Trade-off: manual client tests need a human per release and will age; dating each row makes that visible.

**Validation.** CLIENT-VERIFICATION.md has at least one dated row per remaining 'Tested' label; a conformance test fails when COMPATIBILITY.md says 'Tested.' without a link; an interop run output from a non-Rust client is attached; single_portal suites cover schema, annotations and budgets.

**External sources.**

- MCP clients and SDKs overview — Model Context Protocol project — <https://modelcontextprotocol.io/docs/2026-07-28/sdk> — retrieved 2026-12-11

**Related questions.** [Q087](#q087), [Q088](#q088), [Q091](#q091), [Q092](#q092), [Q094](#q094), [Q099](09-evolution-versioning-and-extensibility.md#q099)

**GitHub work.**

- [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175) Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110) Decide the v1 client and transport targets and how search and fetch behave across installed servers — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173) A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q091"></a>

### Q091 — How will the MCP behave when clients differ in their support for Tools, Resources, Prompts, streaming, progress notifications, sampling, elicitation, or other protocol capabilities?

| Field | Value |
|---|---|
| Subcategory | 8.2 Client interoperability |
| Decision status | `UNDECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** UNDECIDED because no document states an overall policy for clients that differ in capability support: COMPATIBILITY.md does state two specific rules (no structuredContent on errors, :112-117; progress/cancellation/deadline, :225-254), but nothing covers resources, prompts, sampling, elicitation or roots, and the rest is a by-product of the tools-only design. IMPLEMENTED because the server asks nothing of clients, answers readable text for clients without structured content, and sends progress only when asked. CODE_VERIFIED because the absence of client-capability use was shown by grep and the paths were traced; the supporting tests use a client with empty capabilities, so capability variation itself is not test-verified.

**Current state (fact).**

**Tools.** The only capability offered, so every client that can call a tool works the same way. The tool list is identical at every revision and for every caller (`tests/conformance/tests/client_simulation.rs::the_tool_surface_does_not_shrink_for_an_older_client`).

**Structured vs text output.** Every successful tool returns structured content mirrored as a JSON text block; the suite reads only `content` at all five revisions so a client without `structuredContent` sees the whole envelope (`a_tool_answer_is_readable_without_structured_content`, `COMPATIBILITY.md:207-209`). Error results carry text and `_meta` but no `structuredContent` (`crates/tn-mcp-common/src/error.rs:260-280`; `COMPATIBILITY.md:112-117`). Input and output schemas are flattened to a subset (`crates/tn-mcp-common/src/portable.rs:72-82,205-239`).

**Streaming and progress.** Remote mode answers with plain JSON unless a notification precedes the result (`serve.rs:194-197`). Progress notifications are sent only when the request carries a progress token and only after 5 s (`instrument.rs:224-233`, `progress.rs:46`); `a_quick_call_sends_no_progress` and `a_long_call_reports_progress_before_its_result` passed. A client that does not reset its timeout on progress must allow for the slowest call; the dispatch deadline is 600 s (`instrument.rs:139`) and a review found worst-case retry arithmetic above typical client timeouts (inference for client defaults; [CR-036](code-review.md#cr-036)).

**Sampling, elicitation, roots, prompts, resources.** Not used: `grep -rnE "peer_info|client_info|clientInfo|client_capabilities|ClientCapabilities|create_message|elicit|list_roots" crates servers --include=*.rs` finds only test fixtures, so no behaviour branches on what a client declares and no server-initiated request is sent. Prompts and resources are not offered, so a client lacking them loses nothing the server provides, and a client that supports them gets nothing extra (Q089). `search`/`fetch` exist for clients that can only call a fixed pair (`README.md:798-830`).

**Evidence.**

- absence — `grep -rnE "peer_info|client_info|clientInfo|client_capabilities|ClientCapabilities|create_message|elicit|list_roots" crates servers --include=*.rs` — Only two test fixtures (crates/tn-mcp-remote/tests/edge.rs:126, servers/tn-opendata-mcp/tests/first_response.rs:287) send clientInfo; no server code reads client identity or capabilities.
- code — `crates/tn-mcp-common/src/error.rs:240-281` — Failures are tool results with text and _meta, never structured_content; only unknown tool and internal faults are protocol errors.
- code — `crates/tn-mcp-common/src/instrument.rs:224-275` — Heartbeat created only if a progress token exists; select races call, deadline, cancellation and heartbeat.
- code — `crates/tn-mcp-remote/src/serve.rs:189-198` — Sessions off; plain JSON responses unless a notification precedes the result.
- doc — `docs/01-program/COMPATIBILITY.md:225-254` — Documents progress, cancellation and the deadline, including that a client without progress-reset must allow for the slowest call.
- test — `tests/conformance/tests/client_simulation.rs::a_tool_answer_is_readable_without_structured_content` — Passed: text-only read of the whole envelope at all five revisions.
- test — `tests/conformance/tests/instrumentation.rs::a_quick_call_sends_no_progress` — Passed: no progress notification without need.
- test — `tests/conformance/tests/instrumentation.rs::a_long_call_reports_progress_before_its_result` — Passed: progress arrives for a call carrying a token.
- test — `tests/conformance/tests/client_portability.rs::every_server_offers_search_and_fetch_with_one_string_argument` — Passed: fixed search/fetch pair for clients that cannot call arbitrary tools.
- code — `tests/conformance/tests/common/mod.rs:34-41` — The suite client is built with ClientCapabilities::default(), so no test runs a client that declares sampling, elicitation or roots.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item MCP-12: the 1 MiB response budget counts the payload twice (structured plus text mirror) and sits far above what clients display; a lower target waits on #68 item 15.

**Assessment.**

Because the server never negotiates beyond tools, client variance is mostly avoided rather than handled, which is a robust choice for a read-only family. Residual differences: (1) the doubled payload (structured plus text) can overrun client output limits and costs context (MCP-12, open); (2) clients that do not honour `progressToken`/timeout-reset will still time out on the slowest calls, and there is no Tasks fallback; (3) a client that validates every result against the output schema and fails on error results is handled only by omitting `structuredContent`, an unreproduced third-party report (Q090); (4) a progress write is awaited inside the dispatch `select`, so a client that stops reading can stall the call, deadline and cancellation until the write returns ([CR-136](code-review.md#cr-136), not tracked; code read only); (5) no document says how capability differences are treated, so integrators infer it.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write a short 'Client capability behaviour' section in COMPATIBILITY.md (tools only; text always complete; structuredContent present on success only; progress only on request; nothing depends on sampling, elicitation or roots); bound the heartbeat write with a timeout or detach it so a stalled client cannot hold the call; decide the per-call response size target (#68 item 15, MCP-12) so oversize behaviour on constrained clients is a stated number. Alternatives: add Tasks for slow INS reads (MCP-24) or lower the deadline; both are product trade-offs left to the owner. Add one test with a client declaring sampling/elicitation/roots to prove the server ignores them.

**Validation.** A test with a client that declares all client capabilities and a client that stops reading progress shows calls still complete or cancel within the deadline; COMPATIBILITY.md section exists and a doc check ties it to the tests; the response-size target is recorded and asserted per tool.

**External sources.**

- MCP specification 2026-07-28, Progress and Cancellation patterns — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/progress> — retrieved 2026-12-11

**Related questions.** [Q089](#q089), [Q090](#q090), [Q092](#q092), [Q078](07-workflow-orchestration-results-and-failure-semantics.md#q078), [Q082](07-workflow-orchestration-results-and-failure-semantics.md#q082), [Q223](12-performance-architecture.md#q223), [Q237](12-performance-architecture.md#q237)

**GitHub work.**

- [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180) A client that stops reading progress notifications cannot hold a tool call past its deadline — Engineering P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q092"></a>

### Q092 — What client-side assumptions must the server avoid, particularly around client identity, context, tool selection, and interpretation of returned content?

| Field | Value |
|---|---|
| Subcategory | 8.2 Client interoperability |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED because COMPATIBILITY.md and the README state the specific rules (read content not structuredContent, ids are opaque and copied, unknown caveats are read as qualifications, annotations are declared not defaulted), though no single document lists all client assumptions to avoid. PARTIAL because several rules are enforced and tested while at least one advertised path (fetch of non-tabular resource ids) and the model-side interpretation of untrusted text are only labelled. CODE_VERIFIED from traced code and passing tests; CODE_VERIFIABLE because the claims are determinable from the repository.

**Current state (fact).**

**Client identity.** Not used: no server code reads client info or declared capabilities (grep in Q091), and the single-portal and bundled servers answer every caller the same way. In HTTP mode the bearer token is not an identity (`crates/tn-mcp-remote/src/auth.rs:14-36`).

**Context.** No tool depends on conversation context or earlier calls; follow-up reads carry explicit arguments (`offset`, `next_offset`, `next_page`, opaque `id`). `fetch` ids are `portal:kind:key` and a server refuses an id it did not issue rather than resolving it elsewhere (`crates/tn-mcp-common/src/id.rs:126-235`, `client_simulation.rs::fetch_refuses_an_id_from_another_server_rather_than_resolving_it`). README says ids must be copied, not constructed (`README.md:816-823`).

**Tool selection.** The server cannot control it, so it steers it: each tool has a title and a description of at least 80 characters (`protocol.rs::every_tool_description_helps_a_model_choose`), server instructions of at least 200 characters explain the corpus and require translating English queries to French or Arabic (`crates/tn-ckan-server/src/server.rs:24-45`, `protocol.rs::every_server_explains_its_corpus_before_the_first_call`, `english_queries.rs::every_server_says_to_translate_an_english_query`), text that names tools may only name tools the same server serves (`routing.rs::every_tool_a_server_names_is_one_it_serves`), and every tool declares read-only, non-destructive, idempotent annotations so clients need not guess (`protocol.rs::every_tool_is_annotated_read_only_and_titled`). Annotations are hints a client may ignore; the read-only property itself is tested separately (`tests/conformance/tests/read_only.rs`, not re-read here).

**Interpretation of returned content.** Output text is the JSON envelope with `source`, `caveats` and `warnings`; free text from portals is labelled with a `portal_sourced_text` caveat and cleaned of hidden characters, and the instructions say to treat it as untrusted (`crates/tn-mcp-common/src/envelope.rs:73-78`, `server.rs:43-45`). Unknown caveat variants are to be read as 'something is qualified' (`COMPATIBILITY.md:189-195`). Known defect: `fetch` on a dataset lists every resource as `fetch <portal>:resource:<uuid>`, but fetching a PDF resource id is refused as unsupported although `read_pdf_resource` exists (review finding [CR-028](code-review.md#cr-028), reproduced offline by the reviewer; `crates/tn-ckan-server/src/server.rs:1321-1376`). There is no evaluation of how any model actually selects tools or reads results (TOOL-27, #83, not started).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:72-93` — Annotations are declared on every tool because clients must otherwise assume not-read-only/destructive; output schemas are shapes only.
- doc — `docs/01-program/COMPATIBILITY.md:189-195` — Clients should treat unknown caveats as 'something is qualified about this result I do not understand'.
- doc — `README.md:816-823` — Ids are opaque and must be copied from search results, not constructed; a guessed id is refused.
- code — `crates/tn-ckan-server/src/server.rs:24-45` — Server instructions: files not tables, harvesting, translate English queries, treat portal free text as untrusted.
- code — `crates/tn-ckan-server/src/server.rs:1321-1376` — fetch_dataset lists every resource as fetchable; fetch_resource sends every id to the tabular reader, which refuses PDFs.
- code — `crates/tn-tabular/src/mcp.rs:62-66` — The UnsupportedFormat refusal that fetch_resource returns for a PDF says 'PDF and GeoJSON resources cannot be parsed by this server', although read_pdf_resource exists.
- code — `crates/tn-mcp-common/src/envelope.rs:20-79` — Caveat vocabulary including portal_sourced_text, a label rather than a defence.
- test — `tests/conformance/tests/client_simulation.rs::fetch_refuses_an_id_from_another_server_rather_than_resolving_it` — Passed: fetch refuses ids not issued by this server.
- test — `tests/conformance/tests/routing.rs::every_tool_a_server_names_is_one_it_serves` — Passed: descriptions and instructions only name tools the server has.
- test — `tests/conformance/tests/protocol.rs::every_server_explains_its_corpus_before_the_first_call` — Passed: instructions of at least 200 characters on every server.
- test — `tests/conformance/tests/english_queries.rs::every_server_says_to_translate_an_english_query` — Passed: every server tells the model to translate English queries.
- absence — `grep -rnE "peer_info|client_info|clientInfo|client_capabilities" crates servers --include=*.rs` — No server code branches on client identity or capabilities.
- issue — [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) — M21 epic: no evaluation of tool selection from a model's point of view (TOOL-27); not started, needs owner (models, budget).

**Assessment.**

The server is built to need nothing from the client: no identity, no context, no declared capability, explicit continuation arguments. Gaps: (1) the rules are scattered across README, COMPATIBILITY and tests rather than listed as 'assumptions to avoid'; (2) tool selection is shaped by descriptions but never measured, so ambiguity between overlapping tools (for example the generic `search` and `search_tunisian_open_data`, which the docs rely on the model to disambiguate) is unmeasured; (3) `fetch` can send a search-and-fetch-only client to a dead end for PDFs, the audience `fetch` exists for; (4) 'treat as untrusted' depends on the consuming model; the server labels and cleans but cannot enforce interpretation (Category 11 owns the threat model: Q158, Q161); (5) annotations are hints, trusted only if the client trusts the server.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add to CONTRIBUTING.md/COMPATIBILITY.md a short 'What a client may not be assumed to do' list (identity, prior context, structuredContent, tool order, capability support, obeying labels); fix `fetch` so PDF resource ids are readable through it or are not advertised ([CR-028](code-review.md#cr-028)); and run the opt-in tool-selection evaluation (TOOL-27, #83) to replace assumption with a measured selection rate. Alternatives: drop the generic `search`/`fetch` pair on servers where the named tools suffice (rejected: deep-research clients need it). Trade-off: evaluation needs model budget, which only the owner can approve.

**Validation.** A fetch-of-every-advertised-id test over fixtures passes for PDF, CSV and XLSX resources; the written assumptions list exists and each item names the test that holds it; the evaluation harness reports tool-selection rates per model with a date.

**External sources.**

- MCP specification 2026-07-28, Tools (annotations are untrusted hints) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/server/tools> — retrieved 2026-12-11

**Related questions.** [Q091](#q091), [Q093](#q093), [Q095](#q095), [Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q158](11-security-architecture.md#q158), [Q161](11-security-architecture.md#q161), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)

**GitHub work.**

- [#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181) fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs — Bug P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#255](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/255) Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#265](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/265) Failure paths of the search and fetch door and schema tool are tested by behaviour, not by reading source text — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#276](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/276) CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#279](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/279) Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure — Bug P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#290](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/290) Source comments and vendored asset headers cite tests and measurements that exist in the repository — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#306](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/306) Offline tests cover the partial-failure, caveat and row-reading branches of list, find and row tools — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## 8.3 Developer experience and discoverability

<a id="q093"></a>

### Q093 — How will developers discover available capabilities, understand their intended use, inspect their schemas, and learn about dataset coverage and limitations?

| Field | Value |
|---|---|
| Subcategory | 8.3 Developer experience and discoverability |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED because the discovery channels beyond the protocol (registry entry, MCPB bundle, aggregate server, resources) are owner-decision roadmap items with no recorded decision (#80, #68 items 18-19). PARTIAL because protocol-level discovery of tools, schemas and coverage works while registry and machine-readable coverage artefacts are absent. CODE_VERIFIED because the paths were read and the absence of registry files was checked by command; HUMAN_DECISION_REQUIRED because publishing channels need an accountable owner.

**Current state (fact).**

**Capabilities and intended use.** A developer or client lists capabilities with `tools/list` (one complete page, cacheable five minutes, `crates/tn-mcp-common/src/surface.rs:53-88`) or `server/discover`, and gets, per tool, a title, a description, annotations and input and output schemas. Each server's `serverInfo` carries a description and `websiteUrl` (`identity.rs:42-44,90-101`, `protocol.rs::every_server_describes_itself_and_links_to_the_project`) and instructions of at least 200 characters explaining the corpus (`protocol.rs::every_server_explains_its_corpus_before_the_first_call`). The surface is also kept in the tree: `tests/conformance/golden/tool-surface.txt` (35 tools: 20, 6, 5 and 4 on the four main servers) and one `tool-schemas/*.json` per server compared as JSON (`protocol.rs::the_tool_schemas_match_the_golden_record`). README §7 lists every tool with arguments (`README.md:757-960`); a test requires each shipped tool name to appear backticked in the README (`documented_counts.rs::every_tool_the_family_serves_appears_in_the_readme`) and counts are checked.

**Schemas.** Advertised input schemas are the portable subset: closed (`additionalProperties:false`), counts state `minimum`/`maximum`/`default` from one `Window` constant, formats and defaults are standard (`client_portability.rs::every_input_schema_is_closed_and_uses_only_standard_keywords`, `every_count_states_its_window_in_the_schema`). Output schemas carry shape only; field meaning lives in tool descriptions, instructions, the README and each answer's `warnings` (`COMPATIBILITY.md:80-93`).

**Coverage and limitations.** `list_portals` reports availability, detected CKAN capabilities, measured DataStore coverage and plaintext status, with each count tied to its `dataset_count_measured` date (`crates/tn-ckan-server/src/server.rs:651-662`; `dated_figures.rs::list_portals_dates_every_dataset_count`); every figure a server states must carry a date (`dated_figures.rs::every_figure_a_server_states_says_when_it_was_measured`). Subject tools (`find_crop_production_data`, `find_water_resource_data`, `find_agricultural_cooperatives`) say which tables exist and state regional coverage in a caveat. Written limits are in `docs/04-ops-reference/KNOWN-LIMITATIONS.md`, README §8 and §13 and PORTAL-MATRIX.md. Those documents are not served by the MCP and no resource or prompt exposes them.

**Not present.** No `server.json` MCP Registry descriptor, MCPB manifest, `llms.txt` or OpenAPI-style catalogue exists (`find . -maxdepth 3 -name server.json -o -name manifest.json -o -name llms.txt -o -name '*.mcpb'` printed nothing outside `target/`); the registry and bundle work is MCP-15/DOC-15 in open epic #80, which says the only install route today is clone and build. README §7 argument tables are hand-written; only tool names and counts are checked against the tree, not argument names or descriptions (`grep -rniE "README" tests/conformance/tests/*.rs | grep -iE "argument|schema|propert"` matches only a comment).

**Evidence.**

- code — `crates/tn-mcp-common/src/surface.rs:53-88` — tools/list and server/discover produced in one place, complete and cacheable.
- code — `crates/tn-ckan-server/src/server.rs:651-662` — list_portals tool and description: availability, capabilities, measured coverage, dated counts.
- doc — `README.md:757-960` — Tool reference per server with arguments; states tool names are pinned by the golden file.
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: every tool's title, description, schemas and annotations match tests/conformance/golden/tool-schemas/*.json.
- test — `tests/conformance/tests/documented_counts.rs::every_tool_the_family_serves_appears_in_the_readme` — Passed: each served tool name appears backticked in README.md (names only, not arguments).
- test — `tests/conformance/tests/dated_figures.rs::every_figure_a_server_states_says_when_it_was_measured` — Passed: every measurement quoted in instructions, descriptions and schema descriptions carries a date.
- test — `tests/conformance/tests/dated_figures.rs::list_portals_dates_every_dataset_count` — Passed: list_portals attaches the measurement date to each dataset count.
- test — `tests/conformance/tests/protocol.rs::every_server_describes_itself_and_links_to_the_project` — Passed: serverInfo has websiteUrl and a 'Read-only access to' description on every server.
- test — `tests/conformance/tests/client_portability.rs::every_count_states_its_window_in_the_schema` — Passed: advertised counts state minimum, maximum and default in the schema.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:1-40` — Written limitations with dates; a Markdown document not served through MCP.
- absence — `find . -maxdepth 3 ( -name server.json -o -name manifest.json -o -name llms.txt -o -name '*.mcpb' ) -not -path './target/*'` — No registry descriptor, MCPB manifest, llms.txt or catalogue file exists.
- issue — [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80) — M18: no MCPB bundle, no MCP Registry entry, no cargo-binstall/Homebrew, configs for two clients; MCP-15 needs owner.

**Assessment.**

Discovery through the protocol is solid and unusually well-guarded: surface, schemas, instructions and dated figures are all pinned by tests, and a tool list fits a stated byte budget (`protocol.rs::every_tool_list_fits_its_budget`, 61,000 bytes for the bundled server). Weak points: (1) limits and coverage detail live in Markdown a client cannot reach, and coverage is partly dated prose inside descriptions rather than a structured field (inference); (2) the README argument tables can drift from schemas because only names and counts are checked (prior audit found the tool reference wrong for 10 of 18 tool entries; names are now guarded, arguments are not); (3) the 20-tool bundle is a large list for a model (budgeted, but no measurement of its selection effect; see Q095); (4) nothing helps a developer find the project outside GitHub, since no registry or bundle exists; (5) the INS, environment and interior servers have no `list_portals` equivalent, so their coverage is learned from instructions and descriptions (inference from the tool lists).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) generate or verify the README argument tables from the advertised schemas (extend the derived-region mechanism that already exists, `scripts/regenerate-inventories.sh`) so argument names, types and ranges cannot drift; (b) publish a registry descriptor (`server.json`) and, when the owner decides, an MCPB bundle per MCP-15; (c) expose limitations and coverage as MCP resources only if the owner adopts resources (Q089), otherwise keep them in tools and instructions; (d) give the non-CKAN servers a small coverage/limitations answer in their instructions or a listing tool. Alternatives: keep the README as the single human reference and rely on tools/list for machines (current). Trade-off: each added artefact needs a drift guard, which this repository already knows how to write.

**Validation.** A test parses README argument tables and fails on a rename or removed argument in a schema; `mcp-publisher validate server.json` passes in CI and the registry lists the server (MCP-15 acceptance); a client run lists tools, reads instructions and answers 'which portals are queryable' from `list_portals` alone.

**External sources.**

- MCP specification 2026-07-28, Tools and server discovery — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28> — retrieved 2026-12-11

**Related questions.** [Q011](02-capability-architecture-and-mcp-surface.md#q011), [Q017](02-capability-architecture-and-mcp-surface.md#q017), [Q038](04-canonical-data-model-and-semantic-interoperability.md#q038), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q089](#q089), [Q094](#q094), [Q095](#q095), [Q184](12-performance-architecture.md#q184)

**GitHub work.**

- [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239) README tool-reference argument tables are generated from or checked against the advertised tool schemas — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252) Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#253](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/253) INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q094"></a>

### Q094 — What documentation, examples, metadata, and machine-readable descriptions are needed for reliable tool selection and integration?

| Field | Value |
|---|---|
| Subcategory | 8.3 Developer experience and discoverability |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED because the required documentation, example and metadata set is not defined by any decision: client configs, French and Arabic guides, registry entries and an example gallery are open roadmap items needing owner choices (#68 items 28-29, epics #76, #80, #81). PARTIAL because a README, five example sets, golden schemas and server metadata exist while important parts are missing. CODE_VERIFIED from files read and absence checks; HUMAN_DECISION_REQUIRED because audience and languages are product decisions.

**Current state (fact).**

**Exists.** (1) README with install, connect, a worked example, response envelope, error handling, a tool reference, portals, configuration, troubleshooting and limits (`README.md:101-124` contents, sections 5-13). (2) Examples: `examples/claude-desktop/` and `examples/cursor/` (config plus README), `examples/cli/` (hand-run JSON-RPC), `examples/hosted/` (remote deployment with `env.example`) and `examples/prompts/flagship-path.md` (a prompt walk-through that states 'these are prompts', verified-dated figures); the hand-run requests are checked to use the stateless form (`handshake_examples.rs::every_snippet_file_shows_the_stateless_form`), and README tool counts and names are checked. (3) Operations and reference docs under `docs/04-ops-reference` (KNOWN-LIMITATIONS, PORTAL-MATRIX, ENDPOINT-REFERENCE, DEPLOYMENT) and `docs/01-program/COMPATIBILITY.md`. (4) Machine-readable: the tool surface and schemas at runtime, and the golden JSON schema files in `tests/conformance/golden/tool-schemas/`; `serverInfo` description and `websiteUrl`; server instructions.

**Missing or partial.** No MCP Registry `server.json` or MCPB manifest; no ready-made config for VS Code, Windsurf, Zed, Gemini CLI, Codex or ChatGPT (MCP-14; the Claude Code command appears once in `examples/README.md:42`); no French or Arabic documentation or prompt gallery although catalogue content is French and Arabic and instructions already tell models to translate (DOC-13, epic #81); no recorded transcript gallery of prompt to tool calls to answer; no icons (needs artwork, #93); no MCP prompts or resources, so the flagship prompt is markdown only (MCP-10, #82). CONTRIBUTING.md has no 'Adding or renaming a tool' section; it says only that tool name and schema changes are API changes needing a migration note (`CONTRIBUTING.md:178`), so how to document a new tool is not written down (`grep -n -iE "adding or renaming|break-it" CONTRIBUTING.md` prints nothing; DOC-17, epic #76). The client matrix claims verification that does not exist (Q090).

**Evidence.**

- doc — `README.md:757-960` — Tool reference, response envelope and tool tables; the reader-facing integration document.
- doc — `examples/README.md:42` — The only Claude Code add command in the examples; no other client has a ready-made configuration beyond Claude Desktop and Cursor.
- doc — `examples/prompts/flagship-path.md:1-30` — Prompt walk-through with dated measured figures; markdown only, not an MCP prompt.
- test — `tests/conformance/tests/handshake_examples.rs::every_snippet_file_shows_the_stateless_form` — Passed: hand-run examples in README, examples/cli, examples/hosted and troubleshooting use the stateless handshake.
- test — `tests/conformance/tests/documented_counts.rs::every_tool_the_family_serves_appears_in_the_readme` — Passed: names of served tools appear in the README.
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: machine-readable schemas are pinned in the tree.
- doc — `docs/01-program/COMPATIBILITY.md:149-185` — Tool names and schemas are API; the golden files and semver table govern change.
- absence — `grep -n -iE "adding or renaming|break-it|tool description" CONTRIBUTING.md` — No output: CONTRIBUTING.md has no section on adding, renaming or documenting a tool. Its only related rule is one line (CONTRIBUTING.md:178: tool name and schema changes are API changes and need a migration note) plus the 'a number in prose is a claim' rule at :41.
- absence — `find . -maxdepth 3 ( -name server.json -o -name manifest.json -o -name llms.txt -o -name '*.mcpb' ) -not -path './target/*'` — No registry descriptor or bundle manifest in the tree.
- issue — [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80) — M18: configs for 2 clients only; MCP-14 (VS Code, Claude Code, Windsurf, Zed, Gemini CLI, Codex, ChatGPT configs) and MCP-15 (registry, MCPB) open.
- issue — [#81](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/81) — M19: no French or Arabic documentation, prompts or glossary; all example questions English; gallery of recorded transcripts not built.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Items 28 (audience and languages) and 29 (client verification) are unticked.

**Assessment.**

For the supported local path (Claude Desktop or Cursor over stdio) the documentation is thorough and its counts and snippets are guarded; the weakness is breadth and verification. Missing configs and registry entries make integration for other clients a guess; the absent French and Arabic material leaves the likely audience (Tunisian journalists, researchers, civil servants per the roadmap) without native-language guidance; no transcripts show a model choosing tools; and no written contributor rule keeps new tools documented consistently. The 'machine-readable description' need is met at runtime by tools/list but not for discovery before install. Whether more machine-readable artefacts (OpenAPI-like catalogue, llms.txt) would help MCP clients is not established; the protocol already serves schemas.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define the minimum integration set per supported client as an owner decision (config file, one-line install command, verified-by date) and track it in CLIENT-VERIFICATION (Q090); add the CONTRIBUTING 'Adding or renaming a tool' checklist (code, golden, README, COMPATIBILITY ledger, instructions, changelog; DOC-17); publish server.json and an MCPB bundle (Q093); add French and Arabic guides and a dated transcript gallery produced by script (DOC-13 in #81). Alternatives: English README only plus protocol discovery (cheapest; excludes the likely audience). Trade-off: every translated or recorded artefact needs a drift check, which the existing 'a number in prose is a claim' rule can extend to.

**Validation.** Each v1 client has a config and a verified-dated entry; CONTRIBUTING has the checklist and a test fails when a tool lacks a README row and golden entry; FR and AR guides exist with 'verified <date>' marks and pass check-docs; server.json validates.

**External sources.**

- MCP Registry — Model Context Protocol project — <https://modelcontextprotocol.io/registry> — retrieved 2026-12-11 (existence of registry only; not read in detail)

**Related questions.** [Q090](#q090), [Q093](#q093), [Q095](#q095), [Q038](04-canonical-data-model-and-semantic-interoperability.md#q038)

**GitHub work.**

- [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190) Ready-made, test-parsed client configurations exist for every client named as a v1 target — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192) CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191) French and Arabic user guides, a FR/AR/EN glossary and a scripted, dated prompt-to-answer gallery — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q095"></a>

### Q095 — How will tool names, descriptions, input schemas, output schemas, and examples be designed to reduce ambiguity for both developers and AI clients?

| Field | Value |
|---|---|
| Subcategory | 8.3 Developer experience and discoverability |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED because COMPATIBILITY.md states the design rules for names, closed input schemas, shape-only output schemas, annotations and the tools-as-API versioning table. PARTIAL because the rules are enforced by tests but the description-quality gate is minimal, authoring guidance is unwritten, examples are ad hoc and no measurement shows the design reduces ambiguity for models. TEST_VERIFIED for the shape rules that passed in test_all.log; CODE_VERIFIABLE because what is designed is determinable from the code, with effectiveness left as a separate measurement gap.

**Current state (fact).**

**Names.** Lowercase snake_case, 3 to 64 characters, plain identifiers, unique within and across the four servers (`protocol.rs::every_tool_name_is_lowercase_snake_case`, `tool_names_are_unique_within_and_across_servers`, `client_portability.rs::every_tool_name_is_a_plain_identifier_within_sixty_four_characters`). Verb-led families (`list_`, `get_`, `search_`, `find_`, `read_`, `query_`) are what `routing.rs` recognises. The surface is pinned by `tests/conformance/golden/tool-surface.txt` and renaming is a major change (`COMPATIBILITY.md:149-185`). Exception: every server declares generic `search` and `fetch`, exempt from the uniqueness test because the deep-research contract fixes the names; the test comment records that four `search` tools could not be composed into one router by renaming (`protocol.rs:65-79`).

**Descriptions and titles.** Each tool has a human title mirrored in annotations and a description of at least 80 characters without stray whitespace (`protocol.rs::every_tool_description_helps_a_model_choose`, `every_tool_is_annotated_read_only_and_titled`); descriptions and instructions may only name tools their server serves (`routing.rs::every_tool_a_server_names_is_one_it_serves`, `every_reading_tool_is_named_by_its_servers_text`); figures in them must be dated (`dated_figures.rs::every_figure_a_server_states_says_when_it_was_measured`); no Rust path may reach a client (`protocol.rs::nothing_advertised_names_a_rust_path`); the generic pair carries shared sentences that tell the model to prefer the named tools and to copy ids (`crates/tn-mcp-common/src/discovery.rs:175-182`). The query arguments say which language to write in (`english_queries.rs::every_query_argument_names_the_language_to_write_it_in`).

**Input schemas.** Closed (`additionalProperties:false`), only standard formats, no `default:null`, no `$ref`/`$defs`/`oneOf`/`anyOf` (`client_portability.rs::every_input_schema_is_closed_and_uses_only_standard_keywords`, `every_input_schema_is_in_the_subset_every_client_reads`); counts state minimum, maximum and default (`every_count_states_its_window_in_the_schema`); undeclared arguments are refused by name at dispatch (`client_simulation.rs::an_argument_the_tool_does_not_take_is_refused_by_name`). Nullable optional arguments are written as type arrays such as `["integer","null"]` (`tests/conformance/golden/tool-schemas/tn-opendata-mcp.json`).

**Output schemas.** Every tool declares one (`protocol.rs::every_tool_declares_both_schemas`) as shape only, with every `description`/`title` removed and the caveat union reduced to six tags; four named `oneOf` unions remain by choice (`client_portability.rs::every_output_union_is_one_we_chose`; `COMPATIBILITY.md:80-93`). What fields mean is in descriptions, instructions, the README and each answer's `warnings`.

**Examples.** No example field or convention exists. Examples appear inside some argument descriptions (for instance `sort`: 'such as `annee desc`'), in the README worked example and `examples/prompts/flagship-path.md`. The golden schemas pin the exact text, so a rewording fails the build until accepted (`protocol.rs::the_tool_schemas_match_the_golden_record`), and `tools/list` size is budgeted per server (`every_tool_list_fits_its_budget`).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:122-147` — Closed input schemas, schemas state what the code applies, windows as minimum/maximum/default, errors as tool results.
- doc — `docs/01-program/COMPATIBILITY.md:149-185` — Tool names and schemas are API with a semver table; golden files pin them.
- code — `crates/tn-mcp-common/src/discovery.rs:175-182` — Shared descriptions for search/fetch: prefer the named tools; copy ids exactly.
- code — `tests/conformance/tests/protocol.rs:65-79` — search/fetch exempt from uniqueness; comment records the composition hazard as unresolved debt.
- test — `tests/conformance/tests/protocol.rs::every_tool_name_is_lowercase_snake_case` — Passed: names are lowercase snake_case of 3-64 characters.
- test — `tests/conformance/tests/protocol.rs::every_tool_description_helps_a_model_choose` — Passed: descriptions exist, are at least 80 characters, have no doubled or stray whitespace (protocol.rs:102-132). This is the only check on description quality as such; routing and dated-figure tests constrain other parts of the text.
- test — `tests/conformance/tests/protocol.rs::every_tool_declares_both_schemas` — Passed: every tool has an object input and output schema.
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: titles, descriptions, schemas and annotations match golden files.
- test — `tests/conformance/tests/protocol.rs::nothing_advertised_names_a_rust_path` — Passed: no Rust path leaks into advertised text.
- test — `tests/conformance/tests/client_portability.rs::every_input_schema_is_closed_and_uses_only_standard_keywords` — Passed: closed schemas, standard formats, no default:null.
- test — `tests/conformance/tests/client_portability.rs::every_output_union_is_one_we_chose` — Passed: the four remaining output unions are the named ones.
- test — `tests/conformance/tests/routing.rs::every_tool_a_server_names_is_one_it_serves` — Passed: text that routes the model names only tools the server has.
- test — `tests/conformance/tests/client_simulation.rs::an_argument_the_tool_does_not_take_is_refused_by_name` — Passed: stray arguments are refused by name instead of silently ignored.
- absence — `grep -n -iE "adding or renaming|break-it|description" CONTRIBUTING.md` — No output: no written guidance on writing tool names, descriptions or schemas for contributors.
- issue — [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) — M21: no evaluation of tool selection from a model's point of view (TOOL-27); not started.

**Assessment.**

Structural ambiguity is well controlled for machines: closed schemas, stated ranges, refused stray arguments, stable names, routing checks, dated figures and byte budgets. Limits: (1) the only description-quality assertion is length at least 80 characters, so whether a description states what the tool returns, when to use it and what to call next is by convention, not by test (the routing and dated-figure tests cover parts); (2) stripping descriptions from output schemas keeps lists small but leaves a client without field meanings in the schema (a recorded trade-off, `COMPATIBILITY.md:80-93`); (3) the generic `search`/`fetch` names cannot be disambiguated if several family servers are installed into a client that flattens tool names (inference; clients that prefix tool names by server are unaffected), a risk the repository itself records as debt; (4) the bundled server exposes 20 tools and the near-duplicate pairs (`search` vs `search_tunisian_open_data`, `query_tabular_dataset` vs `read_tabular_resource`) rely on description wording to be told apart, which is unmeasured (TOOL-27); (5) `fetch` ids can mislead for PDFs (Q092); (6) examples have no convention. Nothing here shows that a model does choose correctly.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) write the tool-authoring rules next to the checklist in CONTRIBUTING.md (name pattern, first sentence says what it returns, says when to prefer it over its nearest sibling, states ranges and next tool, one dated figure at most, example only where a value format is non-obvious) and extend `every_tool_description_helps_a_model_choose` to assert what can be asserted mechanically; (b) run the TOOL-27 evaluation to see which tool pairs a model confuses and rewrite those descriptions, re-accepting the golden files per the semver table; (c) the owner decides how `search`/`fetch` behave if the family is aggregated or several servers are installed together (MCP-18, #68 item 18): merge into one fan-out `search`, or document that clients must namespace. Alternatives: keep the current rules (cheap; no evidence of effectiveness); add per-tool examples (costs tokens in every tools/list, already budgeted at 61,000 bytes for the bundled server).

**Validation.** CONTRIBUTING.md carries the rules and the test enforces each mechanical one; the evaluation harness reports per-model tool-selection rates before and after any description rewrite; a scripted run with two family servers in one client shows no name collision or a documented workaround.

**External sources.**

- MCP specification 2026-07-28, Tools (names, annotations, input and output schemas) — Model Context Protocol project — <https://modelcontextprotocol.io/specification/2026-07-28/server/tools> — retrieved 2026-12-11

**Related questions.** [Q011](02-capability-architecture-and-mcp-surface.md#q011), [Q009](02-capability-architecture-and-mcp-surface.md#q009), [Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q092](#q092), [Q093](#q093), [Q094](#q094), [Q096](09-evolution-versioning-and-extensibility.md#q096), [Q159](11-security-architecture.md#q159)

**GitHub work.**

- [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192) CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110) Decide the v1 client and transport targets and how search and fetch behave across installed servers — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#273](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/273) Dead public API, misplaced rustdoc and stale doc comments removed or corrected — Engineering P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#141](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/141) Decide the MCP protocol-version floor and the rule for retiring old protocol revisions | Decision | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q087](#q087) |
| [#172](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/172) Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q088](#q088) |
| [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions | Decision | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q089](#q089) |
| [#174](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/174) COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q089](#q089), [Q091](#q091) |
| [#175](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/175) Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q090](#q090) |
| [#110](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/110) Decide the v1 client and transport targets and how search and fetch behave across installed servers | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q090](#q090), [Q095](#q095) |
| [#173](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/173) A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q090](#q090) |
| [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180) A client that stops reading progress notifications cannot hold a tool call past its deadline | Engineering | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q091](#q091) |
| [#181](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/181) fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs | Bug | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q092](#q092) |
| [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task | Validation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q092](#q092), [Q095](#q095) |
| [#255](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/255) Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q092](#q092) |
| [#265](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/265) Failure paths of the search and fetch door and schema tool are tested by behaviour, not by reading source text | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q092](#q092) |
| [#276](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/276) CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q092](#q092) |
| [#279](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/279) Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure | Bug | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q092](#q092) |
| [#290](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/290) Source comments and vendored asset headers cite tests and measurements that exist in the repository | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q092](#q092) |
| [#306](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/306) Offline tests cover the partial-failure, caveat and row-reading branches of list, find and row tools | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q092](#q092) |
| [#189](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/189) Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q093](#q093), [Q094](#q094) |
| [#239](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/239) README tool-reference argument tables are generated from or checked against the advertised tool schemas | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q093](#q093) |
| [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252) Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q093](#q093) |
| [#253](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/253) INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q093](#q093) |
| [#190](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/190) Ready-made, test-parsed client configurations exist for every client named as a v1 target | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q094](#q094) |
| [#192](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/192) CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q094](#q094), [Q095](#q095) |
| [#191](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/191) French and Arabic user guides, a FR/AR/EN glossary and a scripted, dated prompt-to-answer gallery | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q094](#q094) |
| [#273](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/273) Dead public API, misplaced rustdoc and stale doc comments removed or corrected | Engineering | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q095](#q095) |
