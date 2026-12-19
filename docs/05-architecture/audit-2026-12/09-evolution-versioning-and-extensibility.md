# 9. Evolution, versioning, and extensibility

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q096 to Q102: 7 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how the family of servers is meant to change over time without breaking the clients that use it: what is versioned and by what rule, how a breaking change is announced and detected, how the interface is kept steady while the government portals underneath it change, and how new portals, sources, languages, geographic layers or third-party code could be added. It answers the question range [Q096](#q096) to [Q102](#q102). It deliberately stays at the level of rules, checks and proposals. The tools themselves belong to category 2, the individual source adapters to category 3.

- Owned here: the compatibility policy (`docs/01-program/COMPATIBILITY.md`), the deprecation procedure, the golden-file contract tests, the "add a portal or source" path, and the (absent) extension model.
- Left to the tool-surface category: what each tool does, its arguments, its output schema design and the result envelope's content.
- Left to the source-adapter category: how each portal is reached, parsed and kept honest.
- Left to the data-model and quality categories: whether a canonical cross-source model, indicators, languages or geography layers should exist (category 4; see [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033) to [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036), [Q239](04-canonical-data-model-and-semantic-interoperability.md#q239) and [Q243](04-canonical-data-model-and-semantic-interoperability.md#q243)).
- Left to the security category: the trust boundary that any extension mechanism would have to respect.

## Current-state architecture

Fact only. Every claim below was read at the audit commit.

The tool surface is declared the public API and is versioned with semantic-versioning rules. A renamed or removed tool, a new required input, a removed or retyped output field and a removed enum variant are major changes. A new tool, optional field or enum variant is minor (`docs/01-program/COMPATIBILITY.md:149-185`). Caveat and error tags and environment variables sit on the same table ([Q096](#q096)). The workspace version is 0.6.0 but no release has been published, so the policy has never run against a published baseline ([Q096](#q096), [Q097](#q097); issue [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55)).

The breaking-change procedure has four steps: land the new beside the old, mark the old deprecated in its description, ship at least one minor release with both, then remove in the next major with a changelog migration note (`docs/01-program/COMPATIBILITY.md:342-352`). No deprecation marker exists in code and no tool has ever been deprecated ([Q097](#q097)). No server declares `listChanged`; clients learn of surface changes only through a five-minute cache hint (`docs/01-program/COMPATIBILITY.md:60-67`).

Change detection is done by golden files in `tests/conformance/golden/`: `tool-surface.txt` pins tool names, `single-portal-surface.txt` pins the single-portal binaries by name, and `tool-schemas/` holds the full advertised shape for four servers (`tn-opendata-mcp`, `tn-ins-mcp`, `tn-interieur-mcp`, `tn-environnement-mcp`), listed with `ls` at the audit commit. The comparison tests are `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` and `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record`; both passed in the central baseline run ([Q099](#q099)). Goldens are updated by copying a file, and are compared to the current tree, not to a release.

Result contents are explicitly not promised: portals changing what they publish is treated as drift, not a version change (`docs/01-program/COMPATIBILITY.md:274-285`). Tools return tables with the portal's own column names; there is no canonical model, schema-version field or mapping layer ([Q098](#q098)). Resource identifiers follow a three-segment grammar documented in `crates/tn-mcp-common/src/id.rs:20-30`, checked by `tests/conformance/tests/client_simulation.rs::every_portal_token_a_server_emits_is_one_the_grammar_documents`, but the grammar has no row in the versioning table ([Q096](#q096)).

Adding a CKAN portal is a code change touching several hand-maintained places: the portal enum and profile (`crates/tn-ckan-server/src/profile.rs:15-45`), a pin table of nine entries (`crates/tn-ckan-server/src/server.rs:236-246`), the id grammar and its test, a new binary, goldens and README counts ([Q100](#q100)). No written "how to add a portal" guide exists; a repository search for it found nothing ([Q100](#q100)).

What does not exist, verified by searching the Rust sources and documents (search commands are recorded in the answer records): any plugin, connector trait, sandbox, tenant or entitlement concept ([Q101](#q101), [Q102](#q102)); any extension point; any MCP resources, prompts or completions; any language-translation or shared geography layer ([Q100](#q100)). Portal base URLs are deliberately not configurable (`docs/01-program/COMPATIBILITY.md:330-334`).

## Assessment

Status picture, counted from the seven records: four questions are decided ([Q096](#q096), [Q097](#q097), [Q098](#q098), [Q099](#q099)) and three are undecided ([Q100](#q100), [Q101](#q101), [Q102](#q102)). None is fully implemented: five are partially implemented and two are not implemented. Two are test-verified ([Q096](#q096), [Q099](#q099)) and five are code-verified only.

Strengths: the versioning policy is written, specific and enforced by a detection gate that shows the differing JSON path. Duplication among first-party crates is guarded by `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation` and `::no_binary_starts_its_own_transport` ([Q102](#q102)).

Material weaknesses:

- The rule is applied by human judgement. No test checks that a golden change carried the right bump or a changelog note, and no check compares against a previous release, which cannot exist until one is cut ([Q097](#q097), [Q099](#q099), [TD-023](tech-debt-register.md#td-023)).
- Identifier grammar and query meaning are not classified in the table, and a description reword is a patch, so a semantic change can ship as a patch ([Q096](#q096)).
- Schema goldens cover four of the eight binaries under `servers/` (counted in the tree at the audit commit); the single-portal binaries are pinned by name only although their descriptions differ, for example the portal argument default text ([Q099](#q099), [TD-023](tech-debt-register.md#td-023), [CR-063](code-review.md#cr-063)).
- The deprecation step "mark it in the description" is untested and has no machine-readable form ([Q097](#q097)).
- For pinned culture and transport tools it is not stated which output fields are interface and which are source columns, so a portal rename can change answers without any version signal ([Q098](#q098)).
- Adding a source is expensive in bookkeeping, with hard-coded counts spread over tests ([Q100](#q100), [CR-174](code-review.md#cr-174)).
- Extension is neither offered nor refused in any decision record; the absence is consistent with the security rules, but customer logic and connector requests have no answer ([Q101](#q101), [Q102](#q102)).
- Documentation claims "Tested" client compatibility without recorded evidence ([TD-036](tech-debt-register.md#td-036)).

## Target direction (proposed)

Everything here is a proposal until the named owner approves it.

1. Complete the compatibility table. Add rows for the id grammar (adding a portal or kind is minor; changing segment shape is major) and for query semantics (a changed meaning of an existing argument is major even when the schema is unchanged), and state that the envelope is covered by the output-field row. Keep package-level semantic versioning as the single version number rather than adding a per-tool version field; a `contractVersion` field would be cheaper to check but duplicates it. Addresses [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139). The first release number ([#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) item 8) is a prerequisite baseline.
2. Mechanise the deprecation and release check. A fixed deprecation text convention asserted by a conformance test, and a release-time check that any golden difference against the previous tag has a matching changelog entry. The alternative, relying on the manual procedure, is cheaper but depends on discipline. Addresses [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202).
3. Widen the contract goldens: schema goldens for all binaries, a previous-tag comparison, and a few recorded request and answer pairs per tool family as behavioural goldens. Trade-off: more goldens raise review cost on each accepted change. Addresses [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201).
4. Record, per tool, which output fields are interface-owned and which are source-owned, keeping the no-normalisation default. A thin mapping layer for pinned tools is an alternative but invents field names, which conflicts with the repository's rule against inventing schema fields. Addresses [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203).
5. Keep "new source means reviewed code change", and make it cheaper: a written guide, one declaration from which the portal token list and pin table are derived, and a small source-adapter contract for non-CKAN sources. Runtime-loaded portal configuration is the rejected alternative because hostnames are a security control. Addresses [#193](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/193).
6. Put the extension model to the owner as a decision. The answers to [Q101](#q101) and [Q102](#q102) propose composition at the MCP layer (third parties publish their own server following the envelope, caveat and id conventions) in preference to in-process plugins, which would share an address space with the sanitisers. A published external conformance profile would become a new compatibility surface to maintain. Addresses [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) and [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109); admission criteria for sources, languages and geography are in [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by |
|---|---|---|---|
| Source-addition and capability-expansion policy: admission criteria for new institutions, and where languages, geography layers and analytics live | Product Owner | [Q100](#q100) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |
| Extension model: third-party connectors, customer logic and derived indicators supported or refused, and the trust boundary if supported | Product Owner | [Q101](#q101) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |
| Extension governance and isolation: in-process versus out-of-process, who approves a connector, who owns data contracts (depends on the previous row) | Technical Lead (Security Owner review for any in-process option) | [Q102](#q102) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |

Related open owner questions already exist in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (items 18, 26, 28) and [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).

## Validation plan

Tests that exist today:

- `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` and `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` (surface and schema drift).
- `tests/conformance/tests/single_portal.rs::the_single_portal_surfaces_match_the_golden_record` (names only for single-portal binaries).
- `tests/conformance/tests/client_simulation.rs::every_revision_the_sdk_knows_is_simulated` and `::an_argument_the_tool_does_not_take_is_refused_by_name`.
- `tests/conformance/tests/protocol.rs::the_envelope_schema_documents_the_caveat_vocabulary`.
- `crates/tn-mcp-common/src/id.rs::a_fourth_segment_is_refused_rather_than_folded_into_the_key`.
- `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation`.

Not yet existing, proposed: a conformance test failing when the id grammar changes without a reviewed update; a deprecation-text test; a previous-tag surface comparison with changelog check, which can only be demonstrated on a rehearsal release; schema goldens for the four single-portal binaries; a fixture test showing a renamed upstream column does not change interface fields; a rehearsal that adds a fake portal and touches only the documented places.

Reviews and sign-offs: Technical Lead approval of the table rows and release check; Data Steward approval of the interface versus source field statement; Product Owner decision records for the three open decisions; Security Owner review before any in-process extension is considered.

## Cross-references

- Tool-surface questions (category 2): own tool design, naming and envelope content; this category only versions them.
- [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033) to [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036), [Q239](04-canonical-data-model-and-semantic-interoperability.md#q239), [Q243](04-canonical-data-model-and-semantic-interoperability.md#q243): canonical entities, measures and derived indicators, languages and administrative geography (category 4); they decide whether the interface-versus-source split can ever be replaced by a model.
- Source-adapter questions in category 3: own portal-specific behaviour and resource-map revalidation, including the live tests gated off the default suite.
- The first release ([#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55)), which the proposed previous-release checks depend on, is tracked as an existing GitHub issue rather than by a question in this audit.
- Security questions (category 11): own the allowlist and sanitisation boundary that constrain any extension model.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 7 | 4 | 3 | 0 | 0 |
| 9.1 Contract and schema evolution | 4 | 4 | 0 | 0 | 0 |
| 9.2 Platform extensibility | 3 | 0 | 3 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 7 | 0 | 5 | 2 | 0 |
| 9.1 Contract and schema evolution | 4 | 0 | 4 | 0 | 0 |
| 9.2 Platform extensibility | 3 | 0 | 1 | 2 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 7 | 2 | 5 | 0 | 0 | 0 | 0 |
| 9.1 Contract and schema evolution | 4 | 2 | 2 | 0 | 0 | 0 | 0 |
| 9.2 Platform extensibility | 3 | 0 | 3 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 7 | 2 | 0 | 5 | 0 |
| 9.1 Contract and schema evolution | 4 | 2 | 0 | 2 | 0 |
| 9.2 Platform extensibility | 3 | 0 | 0 | 3 | 0 |

## Answer records

## 9.1 Contract and schema evolution

<a id="q096"></a>

### Q096 — How will tool contracts, Resource identifiers, schemas, canonical entities, and query semantics be versioned?

| Field | Value |
|---|---|
| Subcategory | 9.1 Contract and schema evolution |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED for tool names, input/output schemas (which include the result envelope), caveat/error tags and env vars: COMPATIBILITY.md states the rule; PARTIAL because resource identifiers, canonical entities (none exist) and query semantics have no stated versioning rule; TEST_VERIFIED for the golden-file mechanism that passed; resolving the remaining scope needs an owner choice.

**Current state (fact).**

The tool surface is declared the public API and versioned with semantic-versioning rules: rename/removal, new required input, narrowed type, removed or retyped output field and removed enum variant are major; new tool, optional field, new output field, new enum variant are minor (`COMPATIBILITY.md:149-185`). Caveat and error tags are part of the contract; a new one is a minor bump (COMPATIBILITY.md:95-101). Environment variables are versioned on the same table (COMPATIBILITY.md:287-297). Tool names are pinned by `tests/conformance/golden/tool-surface.txt` and the full advertised shape (title, description, input/output schema, annotations) of four servers by `golden/tool-schemas/*.json`; both comparison tests passed in the baseline run. The Cargo workspace version is 0.6.0 but no release has been published (COMPATIBILITY.md:354-355; issue #55). The result envelope (`data`, `source`, `caveats`, `warnings`; `crates/tn-mcp-common/src/envelope.rs:302-317`) is part of every envelope-returning tool's advertised outputSchema, so its shape is pinned by the schema goldens for the four servers that have one (checked: every non-search/fetch tool in `golden/tool-schemas/tn-ins-mcp.json` and `tn-opendata-mcp.json` has exactly these four output properties) and falls under the table's 'output field removed or retyped' row. Resource identifiers use the grammar `portal:kind:key` with three segments, documented in a doc comment in `crates/tn-mcp-common/src/id.rs:20-30`; a conformance test checks that every portal token a server emits is one the grammar lists (`client_simulation.rs:480-495`), but the grammar has no row in the versioning table. There is no version marker in an id, the envelope or any tool output; the only version a client sees is the package version in serverInfo (`ServerIdentity::new(..., env!("CARGO_PKG_VERSION"))`, e.g. `crates/tn-ckan-server/src/server.rs:1736`). There is no canonical cross-source entity schema, so none can be versioned; no MCP Resources are served. Query semantics (what `q`, `filters`, `limit` mean) are covered only indirectly by the schema goldens' description text; description rewording is a patch change (COMPATIBILITY.md:164).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:149-185` — Tools-as-API semver table and statement that the tool surface is the public API; golden files named as the pin.
- test — `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` — Passed in test_all.log: tool names per server equal tests/conformance/golden/tool-surface.txt.
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed in test_all.log: whole advertised shape of 4 servers equals golden/tool-schemas/*.json.
- code — `crates/tn-mcp-common/src/id.rs:20-30` — Resource-id grammar is a documented 3-segment form with a closed list of portals and kinds; no version component.
- code — `crates/tn-mcp-common/src/envelope.rs:302-317` — ResultEnvelope has data/source/caveats/warnings and no schema or contract version field.
- absence — `grep -rniE "schema_version|contract_version|api_version" crates servers --include=*.rs` — No output: no version field exists in code.
- doc — `docs/01-program/COMPATIBILITY.md:354-359` — No version of the project has been published; migration notes are written in CHANGELOG.md before first release.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decision 8 (first version number) is open; #55 tracks the unexecuted publish jobs.
- command — `python3 -c "import json;[print(t['name'],sorted((t.get('outputSchema') or {}).get('properties',{}))) for t in json.load(open('tests/conformance/golden/tool-schemas/tn-opendata-mcp.json'))]"` — Every tool except search/fetch advertises output properties exactly [caveats, data, source, warnings]: the envelope shape is in the schema golden.
- code — `tests/conformance/tests/client_simulation.rs:480-495` — Test parses the id grammar from id.rs and asserts it lists seven portal tokens and that emitted tokens are documented; no version classification.

**Assessment.**

Strong for the surface a model binds to (names, input and output schemas including the envelope), with a compiler-like diff gate. Gaps (inference): the id grammar is a contract clients copy back to `fetch`, yet a change to it or to query meaning is not classified in the semver table; query semantics sit in description text, which the policy lets change as a patch, so a semantic change can ship as patch. The semver rule is applied by human judgement ('this table's call, not the test's', COMPATIBILITY.md:184-185); no test checks that a golden change was accompanied by the right bump. Schema goldens exist for four of eight binaries (see Q099). Canonical entities are not applicable until a cross-source model exists.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: extend the compatibility table with rows for the id grammar (adding a portal/kind = minor; changing segment shape = major) and query semantics (changed meaning of an existing argument = major, even if the schema is unchanged), and make the envelope's coverage by the 'output field' row explicit. Keep package-level semver as the single version number rather than adding a per-tool version field; alternative of a `contractVersion` in server metadata is cheaper to check but duplicates semver. Decide the first release number (#68 item 8) so the policy has a baseline.

**Validation.** Review of the amended COMPATIBILITY.md; a conformance test that fails on an unreviewed id-grammar change; a dry-run comparison of a release candidate against the published baseline (see Q099).

**Related questions.** [Q097](#q097), [Q098](#q098), [Q099](#q099), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103)

**GitHub work.**

- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q097"></a>

### Q097 — What backward-compatibility guarantees will apply, and how will breaking changes be identified, announced, deprecated, and migrated?

| Field | Value |
|---|---|
| Subcategory | 9.1 Contract and schema evolution |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED: COMPATIBILITY.md states the guarantees and the breaking-change procedure as policy; PARTIAL: identification is mechanised by golden tests but deprecation marking, announcement and migration have no in-code mechanism and have never been exercised (nothing published); CODE_VERIFIED by tracing the tests and searching for a deprecation mechanism. CODE_VERIFIABLE: the policy is already decided; what remains is engineering that can be checked in code and CI.

**Current state (fact).**

Policy: breaking changes follow a four-step procedure: land new beside old, mark the old deprecated in its description, ship at least one minor release with both, remove in the next major with a CHANGELOG migration note naming old name, new name and argument mapping (`COMPATIBILITY.md:342-352`). Before first release a breaking change lands in one step but the migration note is still written (COMPATIBILITY.md:354-359); the first case was TOOL-15 in `get_ins_observations`. Two documented changes were accepted without a major bump because no release carried the old behaviour (undeclared arguments refused, tightened schemas; COMPATIBILITY.md:122-139). Identification: any change to tool names or advertised shape fails the two golden tests and prints the differing JSON path and the `cp` to accept (`protocol.rs:408-499`). The README tool count is asserted against the golden (COMPATIBILITY.md:172-176). A new caveat/error tag is a minor bump listed under Added; clients are told to treat unknown caveats as qualified results (COMPATIBILITY.md:187-195). Clients are told of surface changes only by a five-minute cache hint; no server declares `listChanged` (COMPATIBILITY.md:60-67). No deprecation field or marker exists in code, no tool has ever been deprecated, and 0.6.0 is unpublished (#55).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:342-359` — Breaking-change procedure and the pre-release exception.
- doc — `docs/01-program/COMPATIBILITY.md:187-195` — Adding an enum variant is minor; clients should treat unknown caveats as qualified results.
- doc — `docs/01-program/COMPATIBILITY.md:122-139` — Two accepted tightenings without a major bump, with reasons.
- code — `tests/conformance/tests/protocol.rs:408-499` — Golden tests list the differing JSON path per tool and the accept command; acceptance is a human decision.
- absence — `grep -rniE "deprecat" crates servers --include=*.rs | grep -viE "sse|ring|compatible|site-local|format controls"` — After filtering, no output (7 unfiltered hits, all about SSE, TLS providers or Unicode): no tool or schema deprecation marker in code.
- doc — `docs/01-program/COMPATIBILITY.md:60-67` — No server declares listChanged; five minutes is the bound a client may act on a stale list.
- issue — [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55) — First release (publish jobs never executed); no version has been published, so no migration was ever needed or exercised.

**Assessment.**

Good documentation and a strong detection gate. Limitations (inference): the 'deprecated in its description' step is untested and a description reword is a patch; no way to tell a client machine-readably that a tool is deprecated; no test checks that a removed tool's deprecation preceded removal or that CHANGELOG carries a migration note; announcement channel is CHANGELOG only. Because nothing is published, the procedure is unproven. Migration note format is unspecified beyond old/new/mapping.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: before first release, add a release-time check (script or test) that, for any golden diff against the previous tag, the CHANGELOG has a matching Breaking/Deprecated entry; adopt a fixed deprecation text convention (e.g. a `[DEPRECATED since x.y: use Z]` prefix) asserted by a conformance test once any tool is deprecated; consider the MCP tool-level metadata only if the spec offers a standard field. Alternatives: rely on the existing manual procedure (cheaper, relies on discipline). Depends on first release and Q099.

**Validation.** A rehearsal release in which a tool is deprecated, then removed in a major: golden diff fails, CHANGELOG check passes only with the migration note.

**Related questions.** [Q096](#q096), [Q099](#q099), [Q098](#q098)

**GitHub work.**

- [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202) Deprecation convention written; CI fails when contract changes since the last release lack a migration note — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q098"></a>

### Q098 — How will dataset schema changes be separated from MCP interface changes so that source evolution does not unnecessarily break client integrations?

| Field | Value |
|---|---|
| Subcategory | 9.1 Contract and schema evolution |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** DECIDED: COMPATIBILITY.md says result contents and portal drift are not versioned and not promised; PARTIAL: the separation exists by construction (generic table tools, drift signals, pinned maps) but tools that expose portal column names directly couple clients to source schemas and there is no canonical layer; CODE_VERIFIED by reading, no test proves the decoupling.

**Current state (fact).**

Policy: result contents are explicitly not promised; portals changing what they publish is 'the weather', surfaced as drift signals and not version bumps; a drifted resource map is a bug fix, not a version bump (`COMPATIBILITY.md:274-285`, :384-404). Mechanisms that keep the MCP interface stable while sources move: tools return tables with the portal's own column names rather than normalised records (309 distinct schemas for crop data, 30 distinct column sets across 31 interior datasets; COMPATIBILITY.md:443-444, :530-534); CKAN behaviour is chosen from detected capabilities at runtime, not versions (COMPATIBILITY.md:384-386); pinned resource maps (`crates/tn-ckan-server/resources/openculture.toml`, `transport.toml`) are revalidated by live tests and carry a `map_validated_at` date; the output schema is a shape in which prose and per-variant caveat fields were removed. Not separated: for the pinned culture and transport tools the output fields derive from the maps' column spellings, so a portal rename changes the maps and possibly answers; there is no canonical cross-source model, no schema-version field in answers, and no mapping layer between portal columns and a stable client-facing name (absence grep below).

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:274-285` — Result contents, log wording and internal crate APIs are not promised.
- doc — `docs/01-program/COMPATIBILITY.md:384-404` — Capabilities detected at runtime; pinned maps revalidated; drift is not a version event.
- doc — `docs/01-program/COMPATIBILITY.md:443-444` — Crop/water tools return tables, since 309 distinct schemas exist; normalisation was declined.
- code — `crates/tn-ckan-server/src/server.rs:236-246` — Nine tools are bound to a portal by hand-written pins and depend on that portal's resource maps.
- absence — `grep -rniE 'canonical (model|schema)|unified (model|schema)|common schema' --include=*.rs crates servers` — No output: no canonical cross-source schema exists.
- absence — `grep -rniE "schema_version|contract_version" crates servers --include=*.rs` — No hits: answers do not declare a schema version.

**Assessment.**

The decoupling is mostly by not normalising (inference): the interface stays stable because it is generic, which pushes source schema churn onto the caller for tabular tools. This protects against false normalisation but means a column rename upstream is visible to clients as changed content in tools that return source columns. The pinned-map tools are the exposed edge: no test says which of their output fields are interface and which are source. Live revalidation tests exist but are gated off the default suite.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record, per tool, whether output fields are interface-owned (stable, versioned) or source-owned (passed through, unversioned), and mark source-owned fields in the output schema description or an extension key; keep the no-normalisation default until a canonical model is decided (Q103-Q105 area). Alternative: a thin mapping layer from portal column names to stable names for the pinned tools only. Trade-off: mapping adds maintenance and invented field names, conflicting with the 'never invent schema fields' hard rule (CONTRIBUTING.md:34-35).

**Validation.** Review of a per-tool field ownership table; a test that renaming a column in a recorded fixture does not alter interface-owned fields.

**Related questions.** [Q096](#q096), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q097](#q097)

**GitHub work.**

- [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203) Each tool's documentation separates interface-owned output fields from pass-through source fields — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q099"></a>

### Q099 — How will automated contract tests verify that new releases preserve expected behavior for existing tools and clients?

| Field | Value |
|---|---|
| Subcategory | 9.1 Contract and schema evolution |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** DECIDED: COMPATIBILITY.md and CONTRIBUTING.md make the golden/conformance suite the gate; PARTIAL: tests pin the current surface but compare nothing against a previous release, schema goldens cover four of eight binaries and no behavioural regression of answers against a baseline exists; TEST_VERIFIED by named tests that passed.

**Current state (fact).**

The conformance crate (`tests/conformance`, 36 test files) runs on every build. Contract-related checks that passed in the baseline run: tool names and whole advertised shapes match goldens (`the_tool_surface_matches_the_golden_record`, `the_tool_schemas_match_the_golden_record`); single-portal binary surfaces match `golden/single-portal-surface.txt` (`the_single_portal_surfaces_match_the_golden_record`); tool lists are sorted and stable; every tool is annotated read-only and titled; every revision the SDK knows is simulated and a real client handshake and `tools/call` run at each (`client_simulation.rs`), including older clients not receiving cache hints; undeclared arguments are refused by name; ids parse and refuse a fourth segment; doc counts are asserted against the tree (`documented_counts.rs`). Limits observed: `golden/tool-schemas/` has JSON for four servers only (opendata, ins, interieur, environnement); the four single-portal binaries are pinned by tool name only. Goldens are regenerated by `cp`, so they detect change, not wrongness, and they are compared to the current tree, not to a published release. Offline fixtures replay recorded portal bytes; live tests are gated behind `live-tests` and not run in the audit.

**Evidence.**

- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: advertised schemas of four servers equal the golden JSON.
- test — `tests/conformance/tests/single_portal.rs::the_single_portal_surfaces_match_the_golden_record` — Passed: single-portal binaries match single-portal-surface.txt (names only).
- test — `tests/conformance/tests/client_simulation.rs::every_revision_the_sdk_knows_is_simulated` — Passed: protocol revisions simulated equal the SDK list.
- test — `tests/conformance/tests/client_simulation.rs::an_argument_the_tool_does_not_take_is_refused_by_name` — Passed: undeclared arguments refused.
- test — `crates/tn-mcp-common/src/id.rs::a_fourth_segment_is_refused_rather_than_folded_into_the_key` — Passed: id grammar arity enforced (unit test inside id.rs tests module).
- code — `tests/conformance/tests/protocol.rs:451-499` — Schema golden test compares JSON per server and prints differing paths; accept is a manual cp.
- absence — `ls tests/conformance/golden/tool-schemas` — Four files only: tn-environnement-mcp, tn-ins-mcp, tn-interieur-mcp, tn-opendata-mcp.

**Assessment.**

Good protection against unintended surface drift and protocol regressions. Weaknesses: no baseline-release comparison (cannot be done until a release exists); no 'old client scripts still work' replay of recorded calls and answers; single-portal binaries lack schema goldens although they serve the same tools with portal-conditional descriptions (for example the `portal` argument doc says `Defaults to data-gov-tn` at crates/tn-ckan-server/src/server.rs:1545, whereas a single-portal server defaults to the portal it has, server.rs:232-234); semver classification is not tested. Passing means the surface equals what was last accepted, not that behaviour is preserved.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) extend schema goldens to the four single-portal binaries; (2) after the first tag, add a CI job that diffs the surface against the previous release tag and requires a CHANGELOG entry; (3) keep a small set of recorded request/answer pairs per tool (offline fixtures already exist) as behavioural goldens for existing tools. Trade-off: more goldens raise review cost on each accepted change.

**Validation.** CI shows the new goldens and the baseline-diff job failing on a deliberate break and passing on a compatible change.

**Related questions.** [Q097](#q097), [Q096](#q096), [Q098](#q098)

**GitHub work.**

- [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201) Golden contract record pins tool objects, schemas and server instructions of all eight binaries — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#301](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/301) GitHub Actions starts jobs again so every guard, scan and drift check yields a verdict — Validation P1 — milestone [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2)
- [#302](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/302) CI installs the Rust toolchain and fuzz tooling once per run, with caches — Engineering P3 — milestone [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2)
- [#303](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/303) Evaluate replacing the awk and bash CI parsers of YAML and Markdown with typed tooling — Investigation P3 — milestone [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2)
- [#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344) Rustdoc builds cleanly under -D warnings: a public doc comment links to a private constant in the PDF reader — Bug P2 — milestone [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2)

---

## 9.2 Platform extensibility

<a id="q100"></a>

### Q100 — How will new government institutions, sources, datasets, domains, languages, geographic layers, and analytical capabilities be added without tightly coupling the architecture?

| Field | Value |
|---|---|
| Subcategory | 9.2 Platform extensibility |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED: no document states an extensibility architecture or a rule for adding institutions, languages, geography layers or analytics (new sources are open owner decision 26 in #68); PARTIAL: CKAN portals are a data value not a crate and shared crates exist, but other source types and cross-cutting additions are code changes; CODE_VERIFIED by tracing the additions path.

**Current state (fact).**

CKAN portals are configuration of one codebase: four portals are variants of `PortalId` with a `PortalProfile` (`crates/tn-ckan-server/src/profile.rs:15-45`, `:200-203`), and four single-portal binaries are 19-20-line mains over the same server (`servers/tn-agridata-mcp/src/main.rs`). Shared behaviour is in crates (`tn-http`, `tn-ckan-client`, `tn-cache`, `tn-mcp-security`) with a hard rule to prefer shared crates and keep portal quirks out of them (`CONTRIBUTING.md:38-40`); `one_implementation.rs` guards single implementations. Non-CKAN sources have their own crates and servers (INS, interior crawl, environment workbooks). Adding a portal still touches: the enum and `ALL`, the profile, a hand-written `PORTAL_TOOLS` table of nine pins (`server.rs:236-246`) checked by a test that reads source text, the id grammar's closed portal list and a client-simulation test that asserts seven tokens (`client_simulation.rs:480-495`), goldens and README counts. Portal base URLs are deliberately not configurable (COMPATIBILITY.md:330). Languages: no language layer exists; the interior server reads some Arabic-only portal pages and labels their Arabic column names (`crates/tn-html-crawl/src/divisions.rs:190-206`), and a governorate table matches French, Arabic and Latin names (`crates/tn-mcp-common/src/governorates.rs:1-15`); nothing translates. Geographic layers: beyond that governorate name table and the interior divisions join, there is no shared geographic identifier or geography spine. Analytics: tools only; no resources, prompts or completions are served (M20, #82). No written 'how to add a portal' guide was found; the prior audit raised this as DOC-17 (AUDIT-2026-11-27.md:1310-1317, milestone M14, open epic #76) and CONTRIBUTING.md still has no such section.

**Evidence.**

- code — `crates/tn-ckan-server/src/profile.rs:15-45` — PortalId enum and ALL list of four portals.
- code — `crates/tn-ckan-server/src/profile.rs:200-203` — PortalProfile::of maps each portal to its profile (const).
- code — `crates/tn-ckan-server/src/server.rs:236-246` — Nine portal-tied tools pinned by hand.
- code — `tests/conformance/tests/client_simulation.rs:480-495` — Test hard-codes the count of seven portal tokens in the id grammar.
- code — `tests/conformance/tests/single_portal.rs:32-37` — Four single-portal binaries listed by hand.
- doc — `CONTRIBUTING.md:38-40` — Rule: shared crate for cross-portal rules, quirks stay out of shared crates.
- doc — `docs/01-program/COMPATIBILITY.md:330` — Portal base URL deliberately not configurable: a security control, changed only by code review.
- absence — `grep -rniE "how to add|adding a (new )?(portal|source)" --include=*.md docs CONTRIBUTING.md Claude.md README.md` — Only hit is the prior audit's DOC-17 recommendation (docs/07-reference/AUDIT-2026-11-27.md:1316) to add such a guide; no guide exists. A broader grep for 'new portal|adding a portal|new source|adding a server/tool' over the same files outside the archive also finds only that audit text.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decision 26 (new sources) and 28 (audience and languages) are open; #82 (M20) not started.
- doc — `docs/07-reference/AUDIT-2026-11-27.md:1310-1317` — Prior audit finding DOC-17: adding a tool or portal is not written down; recommends CONTRIBUTING sections. Still unfixed at the audit commit.
- code — `crates/tn-mcp-common/src/governorates.rs:1-15` — Governorate name table matching French, Arabic and Latin spellings (TOOL-17); the only cross-language geography helper.

**Assessment.**

Coupling is moderate (inference): a new CKAN portal is cheap in logic but expensive in bookkeeping, and the closed id grammar and per-binary mains mean every addition is a release. That is consistent with the security stance (hostnames are code) but leaves languages, geography layers and analytics without an architectural slot. Whether institutions with non-CKAN, non-HTML sources should get their own crate each, or share an adapter trait, is not decided.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep 'new source = reviewed code change' (consistent with the allowlist rule) and make it cheap and safe: write a how-to-add guide; derive the portal token list and pin table from one declaration with a test; define a small source-adapter contract (search, fetch, provenance, caveats) so non-CKAN sources follow the INS/interior pattern. Defer languages and geography to owner decisions 26, 28 and Q103-Q106. Alternatives: runtime-loaded portal config (rejected by the existing allowlist rationale).

**Validation.** Dry-run adding a fake portal following the guide, with a PR touching only listed places and the suite passing; owner sign-off on decisions 26 and 28.

**Related questions.** [Q101](#q101), [Q102](#q102), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q096](#q096)

**GitHub work.**

- [#193](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/193) Adding a portal, tool or source follows one documented path, with portal lists derived from one place — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#331](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/331) Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle — Engineering P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q101"></a>

### Q101 — What extension points should exist for third-party connectors, customer-specific logic, derived indicators, and domain-specific capabilities?

| Field | Value |
|---|---|
| Subcategory | 9.2 Platform extensibility |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** UNDECIDED: no authoritative document accepts or refuses extension points; NOT_IMPLEMENTED: no plugin, registry, scripting or configuration hook exists (searched); CODE_VERIFIED by absence search; resolving requires an accountable product and security choice.

**Current state (fact).**

The family has no extension mechanism. Tools are compiled into binaries through `#[tool]` routers; the tool list is fixed at build and pinned by goldens. COMPATIBILITY.md states internal crate APIs are not public and only the MCP surface and environment variables are (`COMPATIBILITY.md:283-285`). Portal base URLs are not configurable because hostnames are a security control (COMPATIBILITY.md:330), and no env var can repoint a portal or load a resource map (:334). Hard rules: no write operations ever, every portal response untrusted (`CONTRIBUTING.md:30-37`). The only configuration seams are env vars (transport, auth, cache dir, log format) and, for hosted use, a bearer token; there is no tenant, entitlement or customer concept (absence grep below). Derived indicators: none; tools return source data, with no computed or cross-source indicators (see Q103-Q105 neighbours). Roadmap items that would add extension-like capability are open and owner-gated: an aggregated server with `TN_TOOLSETS` (MCP-18 in epic M18, #80; #68 item 18) and MCP Apps/Tasks extensions (MCP-24 in epic M20, #82, whose owner actions ask 'MCP Apps / Tasks extensions: in scope?').

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:283-285` — Internal crate APIs are explicitly not public; only MCP surface and env vars are.
- doc — `docs/01-program/COMPATIBILITY.md:330-334` — No env var may repoint a portal or load a map; a security rationale.
- doc — `CONTRIBUTING.md:28-37` — Hard rules: no writes; untrusted portal responses; shared-crate rule.
- absence — `grep -rniE "dyn (Connector|Plugin|Source)|plugin|extension_point|wasm|libloading|dlopen" crates servers --include=*.rs` — Only hits are the internal `Connector` trait in crates/tn-ckan-server/src/registry.rs, a seam by which the portal registry opens a portal client (also used by test doubles); it is not exposed through any public surface and no dynamic loading exists.
- absence — `grep -rniE "tenant|entitlement|quota" crates servers --include=*.rs` — Hits are only the governor rate-limiter Quota in crates/tn-http/src/client.rs; no customer, tenant or entitlement concept.
- issue — [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80) — Epic M18 (open) carries MCP-18, an aggregated tn-gov-data-mcp with TN_TOOLSETS, marked needs owner.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — Epic M20 (open, not started) carries MCP-24 (MCP Apps / Tasks extensions, needs owner) and owner action 'MCP Apps / Tasks extensions: in scope?'.
- code — `crates/tn-ckan-server/src/registry.rs:179-184` — The only Connector trait is pub(crate), a test seam, not an extension point.

**Assessment.**

The absence is consistent with the project's security and no-write rules and is cheaper than a plugin system; but because it is nowhere stated as a decision, requests for customer logic or third-party connectors have no answer. Any extension that runs code in-process would cross the trust boundary the sanitisation and TLS rules protect (inference). Out-of-process composition (a separate MCP server, which already works with MCP clients) is a de facto extension path that needs no code here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide, and record, that the supported extension model is composition at the MCP layer (third parties ship their own MCP server that follows the shared envelope, caveat and id conventions) and not in-process plugins; publish the envelope/caveat/id conventions as a short external contract; treat derived indicators as separate, clearly-labelled tools in this repo only when the Data Steward approves a methodology. Alternatives: in-process connector trait for vetted crates (higher security review burden); WASM sandbox (high cost). Customer-specific logic: out of scope unless a commercial owner defines a customer.

**Validation.** Signed decision record; if composition is chosen, a conformance fixture that a third-party-style server passes the envelope/id checks.

**Related questions.** [Q100](#q100), [Q102](#q102), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q102"></a>

### Q102 — How will extensions be isolated, governed, versioned, and prevented from creating duplicated logic or incompatible data contracts?

| Field | Value |
|---|---|
| Subcategory | 9.2 Platform extensibility |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** UNDECIDED: no governance rule for extensions exists because no extensions exist; NOT_IMPLEMENTED for third-party extension isolation, versioning and governance; internal duplication control exists and is cited as context; CODE_VERIFIED.

**Current state (fact).**

There are no extensions to isolate or govern, so the question is about future design. Relevant existing controls apply to first-party code: the `one_implementation.rs` suite fails when accent folding or hidden-character definitions are duplicated and when binaries start their own transport (`one_implementation.rs::accent_folding_has_one_implementation`, `no_binary_starts_its_own_transport`), with a CONTRIBUTING rule to prefer shared crates (`CONTRIBUTING.md:38-39`); lexical and behavioural sanitisation suites force all portal text through shared sanitisers; the envelope and caveat vocabulary are shared and pinned (`protocol.rs::the_envelope_schema_documents_the_caveat_vocabulary`); the id grammar is one definition. Crate versions are workspace-uniform (0.6.0) and internal APIs carry no stability promise, so a third-party crate depending on them would break silently. No isolation (process, sandbox, permissions) mechanism exists for extension code.

**Evidence.**

- test — `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation` — Passed: duplicate logic in the family is detected by test.
- test — `tests/conformance/tests/one_implementation.rs::no_binary_starts_its_own_transport` — Passed: transport lives in one place.
- test — `tests/conformance/tests/protocol.rs::the_envelope_schema_documents_the_caveat_vocabulary` — Passed: caveat vocabulary is part of the advertised schema.
- doc — `CONTRIBUTING.md:38-40` — Shared-crate rule and quirks rule.
- doc — `docs/01-program/COMPATIBILITY.md:283-285` — Internal crate APIs are not public; no stability promise for extension authors.
- absence — `grep -rniE "sandbox|seccomp|namespace|isolate" crates servers --include=*.rs` — Hits are comments about a sandboxed test environment in crates/tn-http/src/rate.rs and crates/tn-http/tests/portal_characterisation.rs, and the word 'namespace' in a doc comment in crates/tn-mcp-common/src/id.rs:211; no extension isolation mechanism exists.

**Assessment.**

Duplication and contract divergence among first-party crates are well guarded by tests; the same guards would not reach third-party code. Whether extensions run in-process (version-coupled to unstable internal APIs, same address space as sanitisers) or out-of-process (isolated by construction, governed by an external contract test) is the central choice and is blocked on the Q101 decision. Governance roles (who approves a new connector, who owns data contracts) are not defined.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: conditional on Q101 choosing MCP-level composition: define an external conformance profile (envelope, caveats, id grammar, read-only annotations, provenance) that a connector must pass, version that profile with the same semver table, and keep one registry document of approved connectors with owner and licence status. Reject in-process plugins unless a Security Owner review accepts the loss of the sanitisation boundary. Trade-off: a published profile is a new compatibility surface to maintain.

**Validation.** Profile test suite run against the first-party servers and one reference external server; Security Owner sign-off on the isolation model.

**Related questions.** [Q101](#q101), [Q100](#q100), [Q096](#q096), [Q099](#q099)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q096](#q096) |
| [#202](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/202) Deprecation convention written; CI fails when contract changes since the last release lack a migration note | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q097](#q097) |
| [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203) Each tool's documentation separates interface-owned output fields from pass-through source fields | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q098](#q098) |
| [#201](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/201) Golden contract record pins tool objects, schemas and server instructions of all eight binaries | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q099](#q099) |
| [#301](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/301) GitHub Actions starts jobs again so every guard, scan and drift check yields a verdict | Validation | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) | [Q099](#q099) |
| [#302](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/302) CI installs the Rust toolchain and fuzz tooling once per run, with caches | Engineering | P3 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) | [Q099](#q099) |
| [#303](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/303) Evaluate replacing the awk and bash CI parsers of YAML and Markdown with typed tooling | Investigation | P3 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) | [Q099](#q099) |
| [#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344) Rustdoc builds cleanly under -D warnings: a public doc comment links to a private constant in the PDF reader | Bug | P2 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) | [Q099](#q099) |
| [#193](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/193) Adding a portal, tool or source follows one documented path, with portal lists derived from one place | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q100](#q100) |
| [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q100](#q100), [Q101](#q101), [Q102](#q102) |
| [#331](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/331) Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle | Engineering | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q100](#q100) |
