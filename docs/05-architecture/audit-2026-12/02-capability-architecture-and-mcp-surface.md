# 2. Capability architecture and MCP surface design

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q009 to Q020: 12 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category owns the shape of the capability surface the servers present to an assistant: what the organising principle of the tools is, how coarse or fine they are, how they are grouped and named, which capabilities are reusable across portals, which MCP primitive (tool, resource or prompt) carries which information, whether anything may change state, how discovery works, and the conventions every tool follows. It answers the questions [Q009](#q009) to [Q020](#q020).

What it leaves to neighbours:

- Product definition and what counts as in scope: category 1.
- Result shapes, caveats, error semantics and failure handling in detail: category 7.
- Protocol behaviour, client interoperability and the developer experience of the MCP wire: category 8.
- Versioning, deprecation and how the surface may change over time: category 9.
- Canonical data models and cross-source identifiers: categories 4 and 5.

## Current-state architecture

Fact only; every claim below is taken from the records for [Q009](#q009) to [Q020](#q020) and was re-opened in the code.

- Source first, then operation. Eight binaries ship (`docs/01-program/ARCHITECTURE.md:58-70`). The four recommended servers advertise 20, 6, 5 and 4 tools (35 lines in `tests/conformance/golden/tool-surface.txt`, per [Q009](#q009), [Q010](#q010)).
- Inside the bundled CKAN server there are generic operations that take a `portal` argument, and nine tools that can only answer from one named portal, listed in `PORTAL_TOOLS` (`crates/tn-ckan-server/src/server.rs:236-246`). A server lists a portal-bound tool only if it serves that portal ([Q012](#q012)).
- The server declares the tools capability only (`crates/tn-mcp-common/src/identity.rs:96`). Resource and prompt listing requests answer method-not-found, pinned by `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found`. No completions, sampling or elicitation exist (a source search recorded under [Q014](#q014)). A curated prompt exists only as markdown (`examples/prompts/flagship-path.md:1-12`). All reference data, such as the portal and theme lists, is served by tools ([Q015](#q015)).
- Size is bounded: each server's tool list has a byte budget enforced by `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget` (`tests/conformance/tests/protocol.rs:593-617`). Input schemas are pinned by golden files and `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` ([Q010](#q010), [Q018](#q018)).
- Naming is tested: lowercase snake_case, sorted and stable lists, read-only and title annotations on every tool (`tests/conformance/tests/protocol.rs::every_tool_name_is_lowercase_snake_case`, `::tools_list_is_sorted_and_stable_on_every_server`, `::every_tool_is_annotated_read_only_and_titled`). Names are unique across servers except `search` and `fetch`, which all four servers declare (`tests/conformance/tests/protocol.rs:64-91`) ([Q011](#q011), [Q013](#q013)).
- Read-only is mechanically enforced by source scans (`tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`, `::no_code_in_this_family_calls_datastore_search_sql`) ([Q016](#q016)).
- Shared conventions: one result envelope, nine error kinds (`crates/tn-mcp-common/src/error.rs:62-98`), a shared paging window, and a test that every capped tool can be read past its cap (`tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`). Only one tool accepts a sort expression and no tool aggregates (grep recorded under [Q020](#q020)).
- The deep-research `search` on the bundle gathers portals in parallel; a portal that fails or runs out of time is dropped and reported only to the log, because the result type has no field for it (`crates/tn-ckan-server/src/server.rs:1161-1168`, `crates/tn-ckan-server/src/server.rs:1497-1522`) ([Q019](#q019)).

What does not exist: a written organising principle or granularity rule (searched in `Claude.md`, `CONTRIBUTING.md`, ARCHITECTURE and COMPATIBILITY documents, per [Q009](#q009)); written criteria for tool versus resource versus prompt ([Q015](#q015)); a new-tool overlap checklist in `CONTRIBUTING.md` ([Q013](#q013)); any measurement of how accurately assistants choose among the tools ([Q010](#q010)); a single normative reference for units and null rules ([Q018](#q018)).

## Assessment

Status picture, counted from the twelve records. Decisions: two are recorded as decided ([Q016](#q016), [Q017](#q017)) and ten are undecided; none is in conflict. For [Q018](#q018) and [Q020](#q020) the compatibility policy decides parts of the contract (the versioned tool surface, shape-only output schemas, the error form), but units, null semantics, identifier formats, ordering, paging, filtering, sorting and aggregation conventions have no authoritative decision, so both are undecided. Implementation: four are implemented ([Q009](#q009), [Q010](#q010), [Q016](#q016), [Q017](#q017)), seven partly ([Q011](#q011) to [Q014](#q014), [Q018](#q018) to [Q020](#q020)) and one not at all ([Q015](#q015)). Evidence: seven are verified by passing tests ([Q010](#q010), [Q011](#q011), [Q014](#q014), [Q016](#q016), [Q017](#q017), [Q018](#q018), [Q020](#q020)) and five by code reading only.

Adequacy. The surface is coherent and unusually well guarded: read-only, naming, schemas, size and routing are pinned by tests. The weakness is that the design is by precedent, not rule. The principles live in a ledger of built-and-declined tools and in test constants, so a size budget is raised by editing a constant and a new source has no rule to follow ([Q009](#q009), [Q010](#q010), [Q011](#q011)).

Material points:

- The deep-research `search` returns an empty successful result when every portal failed, truncates silently to ten datasets per portal, and cannot page ([CR-005](code-review.md#cr-005), [CR-026](code-review.md#cr-026), [Q019](#q019), [Q020](#q020)). `fetch` lists resource ids it then refuses ([CR-028](code-review.md#cr-028)). The failure paths of this pair are untested ([CR-029](code-review.md#cr-029), [TD-012](tech-debt-register.md#td-012)).
- `search` and `fetch` duplicate typed tools and have already diverged, for example the Interior `search` matches French titles only ([CR-033](code-review.md#cr-033), [Q013](#q013)).
- Interior and Environment tools depart from the family paging convention: Environment `fetch` returns 50 rows without a signal and the Interior server returns an empty page for an offset past the end ([CR-031](code-review.md#cr-031), [CR-110](code-review.md#cr-110), [Q020](#q020)).
- ARCHITECTURE.md overstates uniformity of the layering ([CR-152](code-review.md#cr-152), [Q012](#q012)), and the README says every tool returns the envelope although `search` and `fetch` do not ([CR-069](code-review.md#cr-069)).
- Server handler, dispatch and search/fetch argument code is copied across four server families ([TD-022](tech-debt-register.md#td-022)).
- Output units, null-versus-omitted rules and determinism are not stated per tool ([Q018](#q018), [Q019](#q019)).
- Tools-only forgoes resource URIs, workflow prompts and argument completion; the benefit is unmeasured ([Q014](#q014), [Q015](#q015)).

## Target direction (proposed)

Everything here is proposed and needs approval by the named owner.

1. Write one decision record for the capability surface: the layered principle (source binary, generic operations, evidence-gated task tools, search/fetch adapter), granularity criteria, the verb vocabulary and exemptions, and the reuse boundary ([#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139)). Alternative: a single flat namespace across sources; it would reduce per-source duplication but changes names, which the compatibility policy treats as a major change. The proposal is therefore to defer any namespace rename until evaluation evidence exists; that is for the Technical Lead to approve.
2. Correct the architecture document's section on what varies by portal to match the portal-bound tool table and per-portal modules ([#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207)).
3. Add a new-tool overlap checklist and a consistency test between `search`/`fetch` and the typed tools, or derive the pair from the typed implementations ([#217](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/217)). Trade-off: derivation removes drift but couples the adapter to the typed code.
4. Publish a normative tool-contract reference generated from the golden schemas, plus a checked table of units, null rules and determinism ([#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215), [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215)).
5. Make the deep-research door signal total and partial failure and truncation, and follow the family paging conventions ([#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150)); align Interior and Environment paging ([#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154)). Prefer aliases over renames when date arguments are unified.
6. Decide whether to expose resources, prompts and completions, and for which servers, with written tool/resource/prompt criteria ([#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140)). Alternative: stay tools-only, the lowest-risk baseline, at the cost of stable dataset URIs. Any addition would be additive and pass through the same sanitisation.
7. Keep the read-only invariant; any write tool would first need a decision record and an extended guard ([Q016](#q016), no gap raised).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
|---|---|---|---|
| Organising principle, granularity criteria, naming vocabulary and reuse boundary of the capability surface | Technical Lead | [Q009](#q009), [Q010](#q010), [Q011](#q011), [Q012](#q012) | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139), [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) |
| How overlap between tools is identified and whether the search/fetch pair stays an adapter or is generated | Technical Lead | [Q013](#q013) | [#217](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/217) |
| Whether to expose MCP resources, prompts and completions, and the criteria that choose between tool, resource and prompt | Product Owner | [Q014](#q014), [Q015](#q015) | [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140), [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) |
| How determinism and best-effort behaviour are stated to clients, including deep-search failure signalling | Technical Lead | [Q019](#q019) | [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) |
| The normative tool contract and common conventions: units, null-versus-omitted semantics, identifier formats, ordering, paging, filtering, sorting, aggregation and date-range naming | Technical Lead | [Q018](#q018), [Q020](#q020) | [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215), [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215) |

The existing epic [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) already lists resources, prompts and completions; no owner decision for it is recorded.

## Validation plan

Tests that exist today and would carry the proposals:

- `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record`, `::every_tool_list_fits_its_budget`, `::every_tool_name_is_lowercase_snake_case`, `::tools_list_is_sorted_and_stable_on_every_server`, `::every_tool_is_annotated_read_only_and_titled`.
- `tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`.
- `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`.
- `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found`, which would have to change deliberately if resources or prompts are added.

Tests and measurements that do not exist yet (proposed): a verb-prefix conformance test; a search/fetch-versus-typed-tool consistency test; offline tests of the failure paths of `search`, `fetch` and `get_resource_schema` ([TD-012](tech-debt-register.md#td-012)); a test that each tool description states determinism; a check that the generated contract reference matches the golden files; a client evaluation of tool-selection accuracy before the surface is consolidated or grown past the byte budget (the open evaluation epic [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) already asks for tool-selection evaluation). Reviews needed: Technical Lead approval of the decision record, Product Owner decision on resources and prompts, and review of the contract reference by someone who has not written the tools.

## Cross-references

- [Q001](01-product-boundary-and-value-proposition.md#q001) to [Q008](01-product-boundary-and-value-proposition.md#q008) (category 1): product boundary and the faithful-versus-derived rule that decides which tools may transform data.
- [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059) (category 5): source reuse terms that bear on resources and fetch.
- Category 7 questions on envelopes, caveats and error kinds: own the result shape the conventions here rely on.
- Category 8 questions on client behaviour and protocol revisions: own how clients treat tool lists, caching and unadvertised methods.
- Category 9 questions on versioning: own the compatibility classification of any rename or additive primitive proposed here.
- Category 4 questions on canonical identifiers: own cross-source identifiers, absent today ([Q012](#q012)).

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 2 | 10 | 0 | 0 |
| 2.1 Capability decomposition | 5 | 0 | 5 | 0 | 0 |
| 2.2 MCP primitives and interaction patterns | 4 | 2 | 2 | 0 | 0 |
| 2.3 Capability contracts | 3 | 0 | 3 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 4 | 7 | 1 | 0 |
| 2.1 Capability decomposition | 5 | 2 | 3 | 0 | 0 |
| 2.2 MCP primitives and interaction patterns | 4 | 2 | 1 | 1 | 0 |
| 2.3 Capability contracts | 3 | 0 | 3 | 0 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 12 | 7 | 5 | 0 | 0 | 0 | 0 |
| 2.1 Capability decomposition | 5 | 2 | 3 | 0 | 0 | 0 | 0 |
| 2.2 MCP primitives and interaction patterns | 4 | 3 | 1 | 0 | 0 | 0 | 0 |
| 2.3 Capability contracts | 3 | 2 | 1 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 3 | 0 | 9 | 0 |
| 2.1 Capability decomposition | 5 | 1 | 0 | 4 | 0 |
| 2.2 MCP primitives and interaction patterns | 4 | 2 | 0 | 2 | 0 |
| 2.3 Capability contracts | 3 | 0 | 0 | 3 | 0 |

## Answer records

## 2.1 Capability decomposition

<a id="q009"></a>

### Q009 — What is the organizing principle for MCP capabilities: government institution, data domain, dataset, entity, business task, or operation?

| Field | Value |
|---|---|
| Subcategory | 2.1 Capability decomposition |
| Decision status | `UNDECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No repository document states an organising principle as a rule; documents only describe the resulting shape, so the decision is UNDECIDED. The shape itself exists in code and the golden files, and was traced rather than test-pinned as a principle; resolving it needs the accountable technical owner.

**Current state (fact).**

The surface is organised by **source system first, then by operation, with a thin layer of domain tasks**. Eight binaries ship (`docs/01-program/ARCHITECTURE.md:58-70`): the bundled `tn-opendata-mcp` (20 tools over four CKAN portals), `tn-ins-mcp` (6), `tn-interieur-mcp` (5), `tn-environnement-mcp` (4) and four single-portal debug builds of the CKAN server. The golden record has 35 lines for the four recommended servers (`tests/conformance/golden/tool-surface.txt`) and 53 for the single-portal builds (`tests/conformance/golden/single-portal-surface.txt`).

Inside the CKAN server the tools split three ways: catalogue and file operations that take a `portal` argument (`search_tunisian_open_data`, `get_dataset_metadata`, `get_resource_schema`, `query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource`, `list_portals`, `list_themes`, `list_organizations`); nine business-task tools tied to one portal and to pinned resources (`find_transport_stops`, `find_cultural_sites`, `get_climate_observations`, `find_crop_production_data` and five more, listed in `PORTAL_TOOLS`, `crates/tn-ckan-server/src/server.rs:228-246`); and the generic `search`/`fetch` pair. INS and the two HTML servers are organised by their own entities (cube, indicator, governorate, agency inventory). Government institution is therefore the unit of a binary only for INS, Interior and Environment; the four CKAN portals are bundled on purpose (`README.md:225-240`).

No document says 'organise by X'. `ARCHITECTURE.md:23-25` states the purpose (make unlike sources answer in one shape) and `COMPATIBILITY.md:406-424` records which prescribed per-spec tools became which shipped tools.

**Evidence.**

- doc — `docs/01-program/ARCHITECTURE.md:58-70` — Names the four server implementations and eight binaries; describes state, not an organising principle.
- doc — `README.md:225-240` — Table of the eight binaries with 'reach for it when' guidance, and the stated reason the bundled CKAN server is preferred over four single-portal ones.
- code — `crates/tn-ckan-server/src/server.rs:228-246` — PORTAL_TOOLS: nine task tools bound to a single portal, hidden on binaries that do not serve that portal.
- code — `tests/conformance/golden/tool-surface.txt` — The published surface: generic operations plus domain tasks plus the search/fetch pair per server.
- doc — `docs/01-program/COMPATIBILITY.md:406-424` — Ledger of how 33 prescribed per-portal tools became shipped tools; the surface was re-cut from per-spec lists, not derived from a stated principle.
- absence — `grep -n -iE "organi[sz]ing principle|capability model|granularity" Claude.md CONTRIBUTING.md docs/01-program/ARCHITECTURE.md docs/01-program/COMPATIBILITY.md` — No output: none of the repo-contract and policy documents states a tool-organisation principle (only the external-guidance handbook, docs/MCP-Server-Engineering-Handbook.md, discusses granularity).

**Assessment.**

Inference: the mixed scheme is coherent in practice (institution-level binaries where the source is a distinct system, operation-level tools where the source is uniform, task tools only where measured data justified them, see the 'not built' rows in `COMPATIBILITY.md:485-521`), but it lives in code and ledger rows, so a contributor adding a source has no rule telling them which pattern applies. `ARCHITECTURE.md:84-91` records prohibitions (no dynamic registration, no microservices) rather than a positive principle. The four single-portal builds exist mostly for debugging, which blurs whether 'portal' is a capability boundary or a deployment variant. The 'six' choices in the question (institution, domain, dataset, entity, task, operation) are all present in some tool, which is the finding.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write a short decision record stating the layered principle already in force: (1) a binary per distinct source technology/institution (CKAN family bundled, INS, Interior, Environment); (2) inside it, generic operation tools parameterised by `portal`/`cube`; (3) a business-task tool only when measured data supports it and a pinned resource map exists; (4) the `search`/`fetch` pair as a client-compatibility adapter. Alternatives: per-institution servers only (loses sibling-portal fallback documented at README.md:235-240), or per-dataset tools (rejected in practice by the 309-schema crop data finding at COMPATIBILITY.md:443). Trade-off: a stated rule makes future additions reviewable but constrains experimentation.

**Validation.** Technical Lead sign-off on the record; the record is linked from ARCHITECTURE.md and CONTRIBUTING.md and each existing tool is classified against it in a table that a conformance test can check against tool-surface.txt.

**Related questions.** [Q010](#q010), [Q011](#q011), [Q012](#q012), [Q013](#q013), [Q014](#q014), [Q041](04-canonical-data-model-and-semantic-interoperability.md#q041)

**GitHub work.**

- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q010"></a>

### Q010 — Should the server expose a small number of general-purpose tools, many narrowly specialized tools, or a layered combination—and what criteria determine the right granularity?

| Field | Value |
|---|---|
| Subcategory | 2.1 Capability decomposition |
| Decision status | `UNDECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Granularity criteria are not stated as a rule anywhere authoritative (only one narrow decision, no SQL tool, is), so UNDECIDED. A layered surface exists and its size budget and stability are enforced by passing conformance tests, hence TEST_VERIFIED for what is implemented.

**Current state (fact).**

The implemented answer is a **layered combination**: 20 tools on the bundle, 6 on INS, 5 Interior, 4 Environment (`tests/conformance/golden/tool-surface.txt`). Generic tools (`query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource`, `search_tunisian_open_data`) sit beside nine narrow task tools. One general-purpose capability was deliberately refused: CKAN `datastore_search_sql` is not offered because model-written SQL is an injection surface (schema text of `query_tabular_dataset`; `docs/01-program/ARCHITECTURE.md` and the ban in `tests/conformance/tests/read_only.rs`).

Size is controlled: `LIST_BUDGET` caps each server's `tools/list` at 61,000 / 15,000 / 7,000 / 13,000 bytes and the test `every_tool_list_fits_its_budget` passed (`tests/conformance/tests/protocol.rs:593-617`). The bundle was 136 KB before output schemas were stripped to shapes and is held at about 55-61 KB (`protocol.rs:571-584`; `docs/01-program/COMPATIBILITY.md:79-93`). Task tools were built or declined on measured evidence: e.g. `find_taxi_lines` ships text-search only because its resources lost their header rows, and a road-safety lookup is **not built** because 2015 is the newest year any title names (`COMPATIBILITY.md:463`, `:521`).

**Evidence.**

- code — `tests/conformance/golden/tool-surface.txt` — 35 published tool lines across the four recommended servers.
- test — `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget` — Passed in test_all.log: each server's tools/list is within its byte budget (bundle 61,000).
- code — `tests/conformance/tests/protocol.rs:571-584` — LIST_BUDGET constants and the stated history (136 KB to ~55 KB) behind the granularity-versus-context-cost trade-off.
- doc — `docs/01-program/COMPATIBILITY.md:485-521` — Decision rows for tools not built, each justified by a re-measured figure; the only place criteria for building a task tool are visible.
- code — `crates/tn-ckan-server/src/server.rs:228-246` — Nine narrow tools versus eleven general ones in the same router.
- doc — `docs/MCP-Server-Engineering-Handbook.md:147-153` — External-guidance handbook recommends single-purpose tools over general executors; it is guidance, not a repository decision.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` — Passed: guard that the general SQL endpoint is never called, the one general-purpose capability refused by design.

**Assessment.**

The mix suits the corpus (heterogeneous tables, 3.7% DataStore coverage) and keeps the bundle under a measured context budget, but the criteria that decided each tool are scattered across ledger rows. Risk: the budget is a ceiling raised by editing a constant (it was raised from 60,000 on 2026-12-11), so growth is reviewable but not principled. No measurement exists of model tool-selection accuracy versus catalogue size; evaluation is open work in epic #83 (M21). Inference: 20 tools is near the point where the 9 portal-bound tools, which only matter for one portal each, are the first candidates for a different grouping.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: state granularity criteria in the decision record (see [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139)): a task tool only when (a) a pinned or typed contract exists, (b) measured coverage supports a useful answer, (c) the generic path cannot give the model the same result in two calls; keep generic tools portal-parameterised; keep a byte budget per server and require an evaluation run (epic #83) before exceeding it. Alternatives: collapse the nine task tools into one `find_places` with a `kind` argument (fewer tools, weaker per-tool contracts); keep as is.

**Validation.** Decision record reviewed; M21 evaluation (#83) reports tool-selection accuracy at 20 versus a consolidated surface before any consolidation is accepted.

**Related questions.** [Q009](#q009), [Q011](#q011), [Q012](#q012), [Q013](#q013), [Q019](#q019)

**GitHub work.**

- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q011"></a>

### Q011 — How should tools be grouped and named so that clients can discover the right capability without being overwhelmed by a large catalog?

| Field | Value |
|---|---|
| Subcategory | 2.1 Capability decomposition |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Name format is enforced and documented as policy only in test comments, and no grouping rule is stated, so UNDECIDED. Naming and sorting are implemented and tested, but grouping beyond verb prefixes and per-binary filtering is absent, hence PARTIAL. Resolving 'how should tools be grouped and named' needs the Technical Lead to adopt a rule, so the class is HUMAN_DECISION_REQUIRED (consistent with Q009/Q010).

**Current state (fact).**

Names are lowercase snake_case, 3-64 characters (`every_tool_name_is_lowercase_snake_case`, `tests/conformance/tests/protocol.rs:43-62`, passed). Apart from `search` and `fetch`, every name begins with one of six verbs (`list_`, `get_`, `search_`, `find_`, `read_`, `query_`); `routing.rs` uses that list only to recognise tool-like names in descriptive text (`tests/conformance/tests/routing.rs:25-60`), and no test requires a new tool to use one of them. Names are unique within and across servers except `search` and `fetch`, which are exempt because the deep-research contract fixes them (`protocol.rs:65-100`; the comment records this as debt). `tools/list` is sorted and stable (`protocol.rs:322-351`). Every tool has a human `title` (`every_tool_is_annotated_read_only_and_titled`) and a description of at least 80 characters (`every_tool_description_helps_a_model_choose`, `protocol.rs:102-130`). Server `instructions` give a three-point orientation before any call (`crates/tn-ckan-server/src/server.rs:24-44`, test `every_server_explains_its_corpus_before_the_first_call`), and `routing.rs` checks that every tool named in text exists on that server (`every_tool_a_server_names_is_one_it_serves`).

Grouping is by binary and by filtering: single-portal builds hide the nine tools tied to other portals (`server.rs:228-246`; `tests/conformance/tests/single_portal.rs`). There is no namespace prefix by source, no tool grouping metadata, no category tags; the bundle shows a flat list of 20. The deep-research `search`/`fetch` names collide conceptually with `search_tunisian_open_data` and per-server searches.

**Evidence.**

- test — `tests/conformance/tests/protocol.rs::every_tool_name_is_lowercase_snake_case` — Passed: snake_case and length bounds across all servers.
- test — `tests/conformance/tests/protocol.rs::tools_list_is_sorted_and_stable_on_every_server` — Passed: sorted, deterministic tools/list.
- test — `tests/conformance/tests/routing.rs::every_tool_a_server_names_is_one_it_serves` — Passed: text that routes the model names only tools the server has.
- test — `tests/conformance/tests/single_portal.rs::no_tool_a_single_portal_binary_lists_says_its_portal_is_missing` — Passed: single-portal binaries list only tools their portal can serve.
- code — `tests/conformance/tests/protocol.rs:65-100` — Declared exemption and debt for four `search` and four `fetch` tools.
- absence — `grep -rniE "tool_group|category|namespace" crates/tn-mcp-common/src/surface.rs crates/tn-mcp-common/src/identity.rs` — No output: no grouping metadata is attached to tools. A broader grep for group/category/tag in meta or annotation code across crates/ found nothing either (one hit is a CKAN dataset 'Tags' doc comment).

**Assessment.**

Naming is disciplined and machine-checked; discoverability for a 20-tool bundle depends on verb prefixes, descriptions and instructions. Weaknesses: (1) `search` vs `search_tunisian_open_data` vs `search_interior_datasets` vs `search_ins_indicators` differ in contract (the generic one takes only `query` and cannot page, see Q020); (2) the verb vocabulary is a test convention, not a written rule; (3) no evidence on how clients with tool-count limits behave, and the project does not know. The 5-minute `ttlMs` cache of `tools/list` is documented (`COMPATIBILITY.md:60-78`).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: put the verb vocabulary and the 'exactly these names are fixed by an external contract' exemption into the decision record ([#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139)) and have CONTRIBUTING.md require a new tool to name its layer. Do not add namespace prefixes before a client-behaviour evaluation (#83) shows a benefit, because renames are a major bump (`COMPATIBILITY.md:149-165`).

**Validation.** Decision record merged; a conformance test asserts every tool name starts with a listed verb or is on the fixed-name list.

**Related questions.** [Q009](#q009), [Q010](#q010), [Q013](#q013), [Q020](#q020)

**GitHub work.**

- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q012"></a>

### Q012 — Which capabilities should be reusable across datasets, and which require dataset-specific behavior or contracts?

| Field | Value |
|---|---|
| Subcategory | 2.1 Capability decomposition |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** ARCHITECTURE.md:41-56 describes, in present tense ('Not "should be" — is, today', :28), which plumbing values vary by portal; it does not state a rule for which capabilities should be reusable across datasets and which need dataset-specific contracts, and this record's own decision gap says that boundary is unrecorded, so UNDECIDED. The reusable layers and the dataset-specific modules were traced in code (CODE_VERIFIED); cross-source identity is missing, so PARTIAL. ARCHITECTURE.md is inaccurate in two places (it omits per-portal tool membership and counts fifteen rmcp references where server.rs has 19); that is a documentation defect tracked as [#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207), not a disagreement about the reuse boundary itself. Setting the boundary is a Technical Lead decision.

**Current state (fact).**

**Reusable across datasets (and portals):** the envelope, caveat vocabulary, error taxonomy and instrumented dispatch (`docs/01-program/ARCHITECTURE.md:30-39`); the paging `Window` (`crates/tn-mcp-common/src/window.rs:44-80`); accent folding, one implementation guarded by `tests/conformance/tests/one_implementation.rs`; the 24-governorate name table (`crates/tn-mcp-common/src/governorates.rs`); tabular and PDF reading by resource id for any CKAN portal (`query_tabular_dataset`, `read_tabular_resource`, `read_pdf_resource`, each taking `portal`).

**Dataset-specific:** two committed resource maps, `crates/tn-ckan-server/resources/openculture.toml` and `transport.toml`, loaded with `include_str!` (`crates/tn-ckan-server/src/resource_map.rs:36-38`), with validation dates; the climate, taxi, places, crop, water and cooperative tools that hard-code `PortalId::Agridata`, transport or culture (`crates/tn-ckan-server/src/agri.rs:295`, `climate.rs:495`); the Interior administrative-division join; the Environment workbook reader; INS cube/dimension logic.

`ARCHITECTURE.md:41-56` says everything portal-specific is 'a value looked up by host or by `PortalId`, never a branch copied into a server'. The code has the `PORTAL_TOOLS` table (`server.rs:228-246`) and per-portal tool modules, so the sentence overstates uniformity; it also says all fifteen `rmcp` references in `tn-ckan-server` are in `server.rs` (`ARCHITECTURE.md:84-87`), where `grep -c rmcp crates/tn-ckan-server/src/server.rs` gives 19 and `registry.rs` has one more. Governorate names are matched through the shared table by the CKAN server (`crates/tn-ckan-server/src/catalog.rs:381`, `taxi.rs:617`) and by the Interior division join (`crates/tn-html-crawl/src/divisions.rs:579-591`), but the INS client does not use it: its region dimension carries the portal's own element names and ISO codes, and `tn-ins-client` has no reference to `tn_mcp_common::governorate` (grep below). There is no shared identifier across sources.

**Evidence.**

- doc — `docs/01-program/ARCHITECTURE.md:41-56` — 'What varies by portal, and only these': a present-tense description of portal-specific plumbing (protocol, profile, rate/retry, TLS, pinned maps); it does not decide which capabilities are reusable.
- doc — `docs/01-program/ARCHITECTURE.md:84-87` — Claims all fifteen rmcp references in tn-ckan-server are in server.rs.
- command — `grep -c rmcp crates/tn-ckan-server/src/server.rs; grep -rln rmcp crates/tn-ckan-server/src/` — 19 in server.rs; files: registry.rs and server.rs. The doc count of fifteen is stale.
- code — `crates/tn-ckan-server/src/server.rs:228-246` — Per-portal task tools: portal-specific behaviour expressed as tool routing, not only as a profile value.
- code — `crates/tn-ckan-server/src/resource_map.rs:36-38` — Pinned per-portal resource maps compiled into the binary.
- code — `crates/tn-mcp-common/src/governorates.rs:1-25` — Shared governorate vocabulary reused by several crates.
- test — `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation` — Passed: only one accent-folding implementation exists in the workspace.
- code — `crates/tn-html-crawl/src/divisions.rs:579-591` — Interior governorate matching goes through the shared tn_mcp_common::governorate table.
- absence — `grep -rn "governorate\|same_place" crates/tn-ins-client/src --include=*.rs | grep tn_mcp_common` — No output: the INS client does not use the shared governorate table.

**Assessment.**

The reuse seam is well placed (shared result shape, windowing, folding, tabular reading), and dataset-specific knowledge is isolated to pinned maps and task tools with validation dates. Weaknesses: the doc rule is stricter than the code; the transport map's validity against the live portal is unknown because the portal has not answered since 2026-10-12 (`COMPATIBILITY.md:101`); cross-source entities (governorate, delegation, region) have no shared identifier, so a question joining INS and Interior data is manual (prior-audit theme; shared identity is Q041). Inference: adding a fifth CKAN portal requires touching `PORTAL_TOOLS`, host maps and profiles, which the doc does not say.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: correct ARCHITECTURE.md to list the three portal-aware places (profile, PORTAL_TOOLS, host-to-portal map) and add the boundary rule to the decision record ([#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139)): generic tools take a `portal`/`cube` argument; a dataset-specific contract needs a pinned map with a validated date and a live revalidation test. Cross-source identity belongs to Q041.

**Validation.** ARCHITECTURE.md matches `grep -n PortalId:: crates/tn-ckan-server/src`; the decision record lists reusable layers and pinned-map criteria.

**Related questions.** [Q009](#q009), [Q010](#q010), [Q041](04-canonical-data-model-and-semantic-interoperability.md#q041), [Q013](#q013)

**GitHub work.**

- [#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207) ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#251](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/251) Operations and spec documents state the rate limits, caches and measurements the code implements — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252) Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q013"></a>

### Q013 — How will overlapping capabilities be identified and prevented from evolving into duplicated or contradictory tools?

| Field | Value |
|---|---|
| Subcategory | 2.1 Capability decomposition |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No written process or policy for spotting overlap exists, so UNDECIDED. Several mechanical guards exist (unique names, one-implementation, golden surface) but no overlap review, so PARTIAL; assessed by reading the guards and searching for a process.

**Current state (fact).**

Mechanisms that prevent drift: tool names unique across servers except `search`/`fetch` (`tests/conformance/tests/protocol.rs:65-100`); the golden tool and schema records make every addition or rename a reviewable diff (`protocol.rs:408-500`, `docs/01-program/COMPATIBILITY.md:149-186`); primitives with one implementation (`tests/conformance/tests/one_implementation.rs`); provenance built only by two named constructors (`tests/conformance/tests/provenance.rs`); every tool name that a server's text mentions must exist on that server, and every `read_*` tool must be named somewhere in its server's text (`tests/conformance/tests/routing.rs:61-124`); a ledger records the fate of all 33 prescribed tools (`COMPATIBILITY.md:406-424`).

Overlaps that exist today: four servers each declare `search` and `fetch`, with the `protocol.rs` comment admitting that composing routers would force a merge, 'a design decision and not a rename'; the bundle's `search` calls the same `catalog::search` as `search_tunisian_open_data` but with only `query` set, so it takes the default window of ten datasets per portal (`crates/tn-ckan-server/src/catalog.rs:60`), cannot page, and reports a portal that did not answer only in the log because `SearchHits` has no field for it (`crates/tn-ckan-server/src/server.rs:1130-1171`); `fetch` of a dataset and `get_dataset_metadata` return overlapping content, and `fetch` of a resource duplicates `read_tabular_resource`; Interior and Environment `search` overlap their typed searches, and Interior's `search` folds and matches the French title, category and producer only (`crates/tn-html-crawl/src/interieur_server.rs:446-480`), whereas `search_interior_datasets` matches an Arabic query against the Arabic listing (`interieur_server.rs:782-788`). `CONTRIBUTING.md` has no 'adding a tool' step.

**Evidence.**

- code — `tests/conformance/tests/protocol.rs:65-100` — Uniqueness guard with the recorded `search`/`fetch` exemption and its stated debt.
- code — `tests/conformance/tests/one_implementation.rs:1-40` — Guard that prevents a fourth accent-fold copy; example of divergence prevention at code level, not at capability level.
- doc — `docs/01-program/COMPATIBILITY.md:406-424` — Ledger accounting for every prescribed tool; the only capability inventory.
- code — `crates/tn-ckan-server/src/server.rs:1111-1202` — Generic `search` delegates to `catalog::search` with only `query` set (default window, no paging) and logs, rather than returns, any portal that did not answer: same engine as `search_tunisian_open_data`, narrower contract.
- absence — `grep -n -iE "new tool|adding a tool|golden|tool-surface" CONTRIBUTING.md docs/06-runbooks/*.md` — No output (exit 1): no contributor step for adding a tool or reviewing overlap. Broader grep over Claude.md and docs/01-program found only statements that the golden file pins the surface (Claude.md:43, COMPATIBILITY.md:160-180, SECURITY-MODEL.md:26), not an overlap-review step.
- test — `tests/conformance/tests/routing.rs::every_reading_tool_is_named_by_its_servers_text` — Passed: every tool whose name starts with `read_` is named in its server's instructions or schema text. It does not cover other verbs, so it is a routing guard, not an overlap check.
- code — `crates/tn-html-crawl/src/interieur_server.rs:446-480` — Interior `search` matches the folded query against French title, category and producer only.

**Assessment.**

The guards stop silent divergence of shared primitives and silent surface changes, but nothing compares what tools do. The `search`/`fetch` pair is an acknowledged duplication that already diverges in behaviour (Interior Arabic matching, the fixed ten-per-portal window, no signal for a missing portal). Risk is moderate: the pair is an adapter for deep-research clients, so some duplication is intended, but the contradiction cases are real.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a short 'new or changed tool' checklist to CONTRIBUTING.md (which layer, which existing tool it could be, which golden files change, which contract fields it shares) and a test that `search`/`fetch` agree with the typed tools on the facts they both return (ids, coverage counts, language note). Alternative: generate `search`/`fetch` from the typed implementations so they cannot drift.

**Validation.** CONTRIBUTING.md checklist reviewed; a conformance test compares `search` hits with `search_tunisian_open_data` results for the same query offline on a fixture.

**Related questions.** [Q009](#q009), [Q011](#q011), [Q012](#q012), [Q019](#q019), [Q020](#q020)

**GitHub work.**

- [#217](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/217) New-tool overlap review and a test that search and fetch return the same facts as the typed tools — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#266](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/266) Format-to-tool routing guidance comes from one place instead of three diverging copies — Engineering P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## 2.2 MCP primitives and interaction patterns

<a id="q014"></a>

### Q014 — Which capabilities belong in MCP Tools, which information should be exposed as Resources, and which repeatable interaction patterns merit Prompts?

| Field | Value |
|---|---|
| Subcategory | 2.2 MCP primitives and interaction patterns |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Only Tools are implemented; whether Resources and Prompts should exist is tracked as an open item (#82) with no recorded decision, so UNDECIDED. The Tools-only state is confirmed by a passing test and code search.

**Current state (fact).**

Every server declares only the `tools` capability (`crates/tn-mcp-common/src/identity.rs:96`). `resources/list`, `resources/templates/list` and `prompts/list` answer method-not-found at every protocol revision on every server, pinned by `an_unadvertised_method_is_not_found` (`tests/conformance/tests/client_simulation.rs:714-760`, passed in test_all.log). No completions, logging, tasks, sampling, elicitation or roots (`grep` below). Datasets have stable identifiers (`portal:dataset:<uuid>` via `DocumentId`, `crates/tn-mcp-common/src/id.rs`) that the `fetch` tool resolves, which is what would be exposed as resources.

A curated prompt exists only as markdown (`examples/prompts/flagship-path.md`), not as an MCP prompt. Epic #82 (M20, open) lists 'resources, prompts, completions' as items MCP-10 and TOOL-30 with an acceptance of at least one resource template and one prompt per server; no owner decision is recorded in #68 for it.

**Evidence.**

- code — `crates/tn-mcp-common/src/identity.rs:96` — ServerCapabilities built with enable_tools() only.
- test — `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found` — Passed: resources/list, resources/templates/list and prompts/list return -32601 on every server and revision.
- absence — `grep -rnE 'enable_resources|enable_prompts|enable_completions|enable_logging|enable_tasks|#\[prompt|list_resources|list_prompts' --include=*.rs crates servers tests` — 2 lines, both the client calls in tests/conformance/tests/client_simulation.rs:738-749; no server-side implementation.
- code — `examples/prompts/flagship-path.md:1` — The only curated prompt is a markdown file shipped as an example, not an MCP prompt.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — M20 'Capability expansion beyond parity' lists MCP resources, prompts and completions (MCP-10, TOOL-30) as open P2/P3 work.
- external — <https://modelcontextprotocol.io/specification/2025-11-25/server/resources> — Per the MCP specification: the protocol defines resources as application-controlled context identified by URI and prompts as user-controlled templates; tools are model-controlled.

**Assessment.**

Tools-only is a valid and widely supported baseline and gives every client full capability, but it forgoes: stable URIs for datasets and governorate/portal profiles (resources), parameterised workflows such as 'find a dataset, check queryability, read rows' (prompts), and argument completion for `portal`, `theme`, `agency`, `cube`. The `search`/`fetch` pair already behaves like a resource listing/reading surface for clients that cannot use anything else. Client support for resources and prompts is uneven (from the client documentation read for this audit; not re-verified here), so a Tools-only default with additive resources is lower risk than a switch. Adding capabilities would change `server/discover` output and the golden test (`client_simulation.rs:714` says where to update).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (Product Owner decision): keep Tools as the only required primitive; add (a) resource templates for datasets and cubes that return the same text as `fetch`, (b) two or three prompts for the documented workflows, (c) completions for enumerated arguments, each behind the same sanitisation. Decide scope under #82. Alternative: stay tools-only and document why. Trade-off: more surface to keep stable and to sanitise (resource content is portal text) against better discoverability for clients that surface prompts and resources to users.

**Validation.** Product Owner decision recorded on #82/#68; if accepted, a conformance test lists the resource templates and prompts per server and the prompt text is checked by routing.rs-style tests.

**External sources.**

- Model Context Protocol specification, resources and prompts — modelcontextprotocol.io — <https://modelcontextprotocol.io/specification/2025-11-25/server/resources> — retrieved 2026-12-11

**Related questions.** [Q015](#q015), [Q017](#q017), [Q020](#q020), [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033)

**GitHub work.**

- [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions — Decision P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q015"></a>

### Q015 — What criteria determine whether information is best represented as a callable operation, a discoverable resource, or a reusable prompt template?

| Field | Value |
|---|---|
| Subcategory | 2.2 MCP primitives and interaction patterns |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document states criteria for choosing tool, resource or prompt, so UNDECIDED; only one primitive exists, so no criteria are applied anywhere (NOT_IMPLEMENTED), established by reading the capability builder and searching the authoritative documents. The protocol's definitions of the primitives are external input, but they do not choose the criteria for this product; adopting criteria is a Product Owner decision, so the class is HUMAN_DECISION_REQUIRED.

**Current state (fact).**

No criteria are written. The practical rule in force is 'everything is a tool': even static or slowly changing reference information is a tool call, for example `list_portals` (portal coverage, status), `list_themes`, `list_organizations`, `list_ins_cubes`, `list_environment_inventories` and `get_administrative_divisions`. Identifiable documents are fetched through the `fetch` tool by opaque id (`crates/tn-ckan-server/src/server.rs:1207-1260`). The Engineering Handbook states generic external guidance (resources for identifiable data with stable URIs, tools for parameterised work) at `docs/MCP-Server-Engineering-Handbook.md:190-198` (Part V, Resource design), but it is not a repository decision and no tool was classified against it. The MCP specification distinguishes the primitives by who controls them: model (tools), application (resources), user (prompts), according to the MCP specification (see the external sources).

**Evidence.**

- code — `crates/tn-mcp-common/src/identity.rs:96` — Only tools are enabled, so every classification outcome is 'tool'.
- code — `crates/tn-ckan-server/src/server.rs:651-700` — list_portals: a status and coverage reference exposed as a tool because no resource primitive exists.
- doc — `docs/MCP-Server-Engineering-Handbook.md:190-198` — Part V 'Resource design': external guidance on stable URIs and resource_link; not a repository rule and no tool was classified against it.
- absence — `grep -n -iE "resource template|resources/list|prompts/list|primitive" Claude.md CONTRIBUTING.md docs/01-program/ARCHITECTURE.md docs/01-program/COMPATIBILITY.md docs/01-program/TRANSPORTS.md` — No output (exit 1): no authoritative document defines when to use each primitive. A broader grep over docs/01-program and docs/05-architecture found only crate-boundaries.md mentions of example prompts as a directory.
- external — <https://modelcontextprotocol.io/specification/2025-11-25/server/tools> — Per the MCP specification: tools are model-controlled; resources are application-controlled context; prompts are user-controlled templates.

**Assessment.**

Without criteria, the decision in Q014 will be made ad hoc. Candidate criteria that fit this corpus (inference): *tool* when the call takes parameters, hits an upstream portal, or can fail (all current tools); *resource* when the content is a stable, citeable document with an id and a retrieval date (dataset record, cube description, governorate table, portal profile) and a client UI may want to attach it; *prompt* when a multi-step workflow repeats and benefits from user selection (flagship path: list_portals, search, get_dataset_metadata, read rows). Risks to weigh: resources carry portal-authored text, so each must pass the same sanitiser; clients that expose only tools would see no benefit.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: adopt the three criteria above in the decision record ([#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) covers whether to build) and revisit after one client evaluation. No code change until Q014 is decided.

**Validation.** Criteria recorded; each existing `list_*`/`get_*` tool classified in a table as 'stays a tool' or 'also a resource'; reviewed with at least two client types.

**External sources.**

- Model Context Protocol specification, server concepts — modelcontextprotocol.io — <https://modelcontextprotocol.io/specification/2025-11-25/server/tools> — retrieved 2026-12-11

**Related questions.** [Q014](#q014), [Q017](#q017), [Q009](#q009)

**GitHub work.**

- [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions — Decision P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q016"></a>

### Q016 — Which capabilities are strictly read-oriented, and are any state-changing or side-effecting operations actually required in the product?

| Field | Value |
|---|---|
| Subcategory | 2.2 MCP primitives and interaction patterns |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Product Owner |

**Why these statuses.** COMPATIBILITY.md states 'Every tool only reads' as a client contract rule (:72-78) and ARCHITECTURE.md lists read-only as a workspace invariant (:39), so DECIDED. Behaviour and annotations are enforced by passing tests, so IMPLEMENTED and TEST_VERIFIED. Whether a write is ever required is a product question but none is currently claimed.

**Current state (fact).**

All tools are read-only. `docs/01-program/ARCHITECTURE.md:39` lists 'Read-only: everywhere' as an invariant. Every `#[tool]` declares `read_only_hint = true`, `destructive_hint = false`, `idempotent_hint = true`, `open_world_hint = true` (for example `crates/tn-ckan-server/src/server.rs:845-856`), and `every_tool_is_annotated_read_only_and_titled` fails if a tool does not (`tests/conformance/tests/protocol.rs:150-199`). `no_code_in_this_family_can_write_to_a_portal` scans all Rust sources for forbidden CKAN write actions, HTTP verbs and DataStore mutation (`tests/conformance/tests/read_only.rs:119-180`). The CKAN SQL endpoint is also refused (`read_only.rs:438-470`). `COMPATIBILITY.md:72-78` states 'Every tool only reads' as part of the client contract and records why annotations are written explicitly.

No product document requires a state-changing operation: the product is a reader of public portals. Local side effects exist but are not user-visible state: in-memory caches, an optional INS disk cache directory (`TN_INS_CACHE_DIR`), and a drift baseline file written by the CKAN runtime (`crates/tn-ckan-server/src/runtime.rs:198`); the `readOnlyHint` refers to the upstream and user data, not to these. Outbound fetches are `GET` through the allowlisted client only.

**Evidence.**

- doc — `docs/01-program/ARCHITECTURE.md:39` — Read-only invariant 'No write operation exists to be disabled'.
- doc — `docs/01-program/COMPATIBILITY.md:72-78` — Contract rule 'Every tool only reads': every tool carries readOnlyHint true / destructiveHint false, written per tool so a writing tool would have to declare it, enforced by protocol.rs.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` — Passed: source scan finds no write-capable calls.
- test — `tests/conformance/tests/protocol.rs::every_tool_is_annotated_read_only_and_titled` — Passed: every advertised tool carries the four annotations and a title.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` — Passed: the general SQL endpoint is never called.
- code — `crates/tn-ckan-server/src/server.rs:845-856` — Example of annotations on a tool declaration.

**Assessment.**

Strong and mechanically enforced. Limits (inference): the scan is textual, so a new write path through an unforeseen library call would pass it; `openWorldHint: true` is correct. A purely local state change (cache clear, refresh) is not exposed and no use case for one is documented. A requirement for state-changing capabilities (saved queries, alerts, subscriptions) would be new product scope and would trigger authentication and audit design, which do not exist (no per-caller identity; see security category).

**Target recommendation (proposal, not an approved decision).**

No change proposed because the product is read-only by decision and tested. If future scope adds side effects (watchlists, notifications), require a decision record plus changed annotations and a tier in the guard before any code lands.

**Validation.** Continue running the two conformance tests; any proposal for a write tool must fail them first and be accepted by the Product Owner.

**Related questions.** [Q014](#q014), [Q017](#q017), [Q020](#q020)

**GitHub work.**

No issue: Read-only is decided, implemented and enforced by passing conformance tests; no requirement for a state-changing capability exists in the repository or the open issues, so no work is warranted.

---

<a id="q017"></a>

### Q017 — Which capabilities should be discoverable statically, and which need dynamic or context-dependent discovery?

| Field | Value |
|---|---|
| Subcategory | 2.2 MCP primitives and interaction patterns |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** ARCHITECTURE.md and COMPATIBILITY.md state that the tool list is compiled in and not dynamic, so DECIDED. The static surface and its cache hints are exercised by passing tests; dynamic discovery is done by ordinary tools, so IMPLEMENTED.

**Current state (fact).**

**Static:** the tool list. Every tool is a typed `#[tool]`, with 'no dynamic tool registration' (`docs/01-program/ARCHITECTURE.md:86-88`), and `tools/list` and `server/discover` are identical for every caller for the life of the process, served with `ttlMs: 300000` and `cacheScope: public` (`crates/tn-mcp-common/src/surface.rs:1-30`, `:70-90`; `docs/01-program/COMPATIBILITY.md:60-69`). The list is filtered once per binary by `PORTAL_TOOLS` (`crates/tn-ckan-server/src/server.rs:228-246`). No server declares `tools.listChanged`; the reason (a stateless restarted process has no subscription) is documented in `surface.rs:20-30`. Tests `a_modern_client_is_told_the_surface_is_cacheable` and `an_older_client_is_not_sent_cache_hints` (`tests/conformance/tests/client_simulation.rs:654-712`) and `the_served_tool_list_is_the_certified_one` passed. The first `tools/list` answers within 5 s with every portal blackholed (`servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe`, passed).

**Dynamic, via tools:** portal reachability and coverage (`list_portals`, `server.rs:651-700`); themes and organisations read from the portal at call time (`list_themes`, `server.rs:760-790`); INS cube catalogue and per-cube dimensions (`list_ins_cubes`, `describe_ins_cube`, `search_ins_indicators`); Interior and Environment inventories (`list_environment_inventories`); resource schemas (`get_resource_schema`); climate stations (`list_climate_stations`). `portal` and other enumerations are static JSON-schema enums compiled into the schema. Tool availability is not tied to portal health: a tool for a portal that is down stays listed and fails at call time.

**Evidence.**

- doc — `docs/01-program/ARCHITECTURE.md:86-88` — 'No dynamic tool registration': the surface is a committed golden file.
- doc — `docs/01-program/COMPATIBILITY.md:60-69` — tools/list and server/discover carry a five-minute TTL because the list is compiled in and identical for all callers.
- code — `crates/tn-mcp-common/src/surface.rs:1-30` — Why the surface is static, why listChanged is not declared, and why the TTL is five minutes.
- test — `tests/conformance/tests/client_simulation.rs::a_modern_client_is_told_the_surface_is_cacheable` — Passed: ttlMs and cacheScope are sent to clients on the 2026-07-28 revision.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` — Passed: the static list is served before any portal check completes.
- code — `crates/tn-ckan-server/src/server.rs:760-790` — list_themes reads group_list from the portal at call time: dynamic discovery is a tool call.

**Assessment.**

The split is sound: tool shape is static (so renames are reviewable and cacheable) and corpus facts are dynamic (portal status, themes, cubes). Gaps: (1) there are no completions, so enumerable arguments (`theme`, `organization`, `agency`, `cube`) can only be discovered by calling a list tool first; the routing text does steer to the list tools (`routing.rs`). (2) The `list_portals` coverage numbers come from compiled profiles (measured dates in the profile), not live probes, so 'dynamic' there means reachability only. (3) The five-minute window means a deploy that renames an argument can be acted on stale by a client for up to five minutes, accepted in the document. No change proposed beyond #82's completions item.

**Target recommendation (proposal, not an approved decision).**

No change proposed to the static/dynamic split. Argument completions are folded into the resources/prompts/completions decision ([#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140)).

**Validation.** Keep the cache-hint and golden-surface tests; if completions are accepted under #82, add a conformance test listing completable arguments.

**Related questions.** [Q014](#q014), [Q015](#q015), [Q016](#q016), [Q018](#q018)

**GitHub work.**

No issue: The static surface and dynamic discovery split is decided, implemented and tested; the only missing piece, argument completions, is covered by the Q014 decision gap and open epic #82.

---

## 2.3 Capability contracts

<a id="q018"></a>

### Q018 — What input and output contract should each capability expose, including types, required and optional fields, defaults, constraints, units, and null semantics?

| Field | Value |
|---|---|
| Subcategory | 2.3 Capability contracts |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** COMPATIBILITY.md decides parts of the contract: the tool surface is the versioned API (:149-165), output schemas carry shape and no prose (:80-93), and errors have a fixed JSON form (:95-110). No authoritative document decides the rest of what the question asks about: units, null-versus-omitted semantics, id formats, ordering, or what `limit` counts per tool. Because those core parts are undecided, the status is UNDECIDED rather than DECIDED; choosing them is a Technical Lead decision. Input contracts are complete and tested, but output field meaning is stripped from output schemas and not documented in one place, so PARTIAL; the input side is TEST_VERIFIED.

**Current state (fact).**

**Inputs:** every tool has a JSON Schema with `additionalProperties: false`, required fields marked, optional fields typed as nullable (`["string","null"]`), numeric `default`, `minimum` and `maximum` (for example `limit` 1-500 default 50 on `query_tabular_dataset`, default 100 on `get_climate_observations`), date `pattern`s for `from`/`to` and `yyyy` years, and enums for `portal` (`tests/conformance/golden/tool-schemas/tn-opendata-mcp.json`). Unknown arguments are refused by name (`an_argument_the_tool_does_not_take_is_refused_by_name`, `tests/conformance/tests/client_simulation.rs:763-812`, passed), malformed dates are refused before any portal call (`a_malformed_date_or_year_is_refused_before_any_portal_is_asked`, passed), and counts state their window in the schema (`every_count_states_its_window_in_the_schema`, `tests/conformance/tests/client_portability.rs:457`, passed). Each server's whole schema is a golden file compared per JSON path (`tests/conformance/tests/protocol.rs:451-500`).

**Outputs:** every structured tool returns `ResultEnvelope<T>` with `data`, `source` (`portal`, optional redacted `url`, RFC 3339 UTC `retrieved_at`), `caveats` and `warnings` (`crates/tn-mcp-common/src/envelope.rs:262-317`); `search` and `fetch` are fixed by an external contract instead (`crates/tn-mcp-common/src/discovery.rs:15-35`). Output schemas carry structure only: every `description` was dropped to cut the bundle's tool list from 136 KB to ~55 KB (`docs/01-program/COMPATIBILITY.md:80-93`), so field meaning (for example units; INS observations carry `unit: Option<String>`, `crates/tn-ins-client/src/observations.rs:985-987`) is in tool descriptions, instructions and answers, not in the machine schema. Rules for null versus omitted are by serde attribute per field (caveats and warnings are omitted when empty), not stated in a document. An argument that only matters with another is silently ignored without it in at least one case: `within_km` (declared `min 0`, default 25, `crates/tn-ckan-server/src/places.rs:143-146`) is used only inside the branch that has a search point (`places.rs:554-559`), so `within_km` without coordinates is ignored, whereas a half coordinate pair is refused (`places.rs:391-401`).

**Evidence.**

- code — `tests/conformance/golden/tool-schemas/tn-opendata-mcp.json` — Per-argument types, defaults, bounds, patterns and enums as served to clients.
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: advertised schemas equal the committed record.
- test — `tests/conformance/tests/client_simulation.rs::an_argument_the_tool_does_not_take_is_refused_by_name` — Passed: additionalProperties false is enforced at dispatch.
- test — `tests/conformance/tests/client_portability.rs::every_count_states_its_window_in_the_schema` — Passed: each count/limit argument states default and maximum.
- doc — `docs/01-program/COMPATIBILITY.md:80-93` — Output schemas are shapes; prose and units descriptions were removed and recorded as a deliberate loosening.
- code — `crates/tn-mcp-common/src/envelope.rs:262-317` — ResultEnvelope, Provenance and optional-field serialisation rules.
- code — `crates/tn-ckan-server/src/places.rs:544-559` — within_km is applied only inside `if let Some(origin) = near`; without a point it is silently ignored (the schema states min 0, default 25 at places.rs:143-146).
- doc — `docs/01-program/COMPATIBILITY.md:149-165` — Decision: the tool surface is the versioned public API, with a bump table for input and output changes. It does not decide units or null semantics.

**Assessment.**

Inputs are a real contract and one of the repository's strengths. The weak side is the output contract: clients and evaluators cannot learn units, null/absent semantics, id formats or ordering from the schema, and no single document lists per-tool inputs, outputs, defaults and units (README tool sections and tool descriptions carry fragments; README.md:663 says every tool returns the same envelope, and only a later section, README.md:825, excepts `search` and `fetch`). Nullable-optional (`["x","null"]`) and omitted are both accepted for inputs, which is portable but means 'null' has no distinct meaning on input. Units differ in meaning under one name: `limit` counts rows, observations (INS counts values across series), hits, or datasets depending on the tool.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: generate a reference page per tool from the golden schemas plus a hand-written contract table covering units (km, degrees, years, rows versus values), null versus omitted rules, id formats, ordering guarantees and default windows, and check it in CI against the golden files so it cannot drift. Alternative: restore selected output descriptions (units only) within the byte budget. Trade-off: schema size versus self-describing output.

**Validation.** A doc-generation test fails when the golden schemas change without the reference; the reference states units and null rules for every output field in at least the bundle's 20 tools.

**Related questions.** [Q019](#q019), [Q020](#q020), [Q017](#q017), [Q012](#q012)

**GitHub work.**

- [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215) Normative tool-contract reference: paging, limit, units, null rules and every per-tool exception — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q019"></a>

### Q019 — How deterministic should each tool be, and how will nondeterministic, approximate, or best-effort behavior be described to clients?

| Field | Value |
|---|---|
| Subcategory | 2.3 Capability contracts |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document sets a determinism policy for tools, so UNDECIDED. Caveats and ordering rules exist for some cases (PARTIAL), but fan-out search and live-portal dependence are not described to clients; established by tracing code, not by any determinism test of search.

**Current state (fact).**

All tools advertise `idempotentHint: true`, meaning repeating a call changes nothing, which is true of effects but not of results (`docs/01-program/COMPATIBILITY.md:70-78`). Results depend on live portals: every envelope stamps `source.retrieved_at` (`crates/tn-mcp-common/src/envelope.rs:262-285`); parsed files use a 24 h freshness window plus 24 h stale grace (`crates/tn-cache/src/policy.rs:146-157`), and an answer served stale carries a `stale` caveat; the DataStore row path caches nothing (`crates/tn-ckan-server/src/rows.rs:306`).

Deterministic by construction: windows and paging (`limit` clamp, `next_offset`, `crates/tn-mcp-common/src/window.rs`); fixed ordering for places (`places_that_share_a_name_sort_the_same_way_every_time`, `crates/tn-ckan-server/src/places.rs:1355`, passed) and taxi lines (`taxi_lines_page_in_a_fixed_order`, `crates/tn-ckan-server/src/taxi.rs:486`, passed); ambiguous station or measurement names are errors listing candidates, not a silent choice.

Non-deterministic or best-effort: catalogue search ranking is the portal's own Solr ranking; the generic `search` queries all portals in parallel with a 20 s budget each (`crates/tn-ckan-server/src/server.rs:1477`, `:1161-1202`), drops a portal that misses the budget and tells only the log (comment at `:1163-1166`), concatenates portal results in registry order, and, because a failed or late portal only goes to `missed` (`server.rs:1499-1519`) and the result is built from `answered` alone, returns an empty successful result when every portal failed; a call that overruns the dispatch deadline is reported as `portal_unavailable` (`crates/tn-mcp-common/src/instrument.rs:639-650`). Heuristics are labelled through caveats: `uncertain_header`, `partial_coverage`, `truncated`, `stale`, `plaintext`, `portal_sourced_text` (`crates/tn-mcp-common/src/envelope.rs:23-80`). Tool descriptions do not state which tools are time-dependent or best-effort.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:23-80` — Six-tag caveat vocabulary used to describe approximate or degraded results.
- code — `crates/tn-ckan-server/src/server.rs:1161-1202` — Deep search fan-out: failed or late portals are logged only; results are built from answered portals, so total failure yields an empty successful result.
- code — `crates/tn-cache/src/policy.rs:146-157` — Parsed-file cache freshness: 24 h plus 24 h stale grace.
- test — `crates/tn-ckan-server/src/places.rs::places_that_share_a_name_sort_the_same_way_every_time` — Passed: deterministic ordering for equal names.
- test — `crates/tn-ckan-server/src/taxi.rs::taxi_lines_page_in_a_fixed_order` — Passed: stable paging order.
- doc — `docs/01-program/COMPATIBILITY.md:274-280` — 'What is deliberately not promised': result contents are not versioned; portals change what they publish.
- code — `crates/tn-mcp-common/src/instrument.rs:639-650` — A call that overruns its deadline becomes a PortalUnavailable tool error.
- doc — `docs/07-reference/AUDIT-2026-11-27.md:552-560` — Prior audit TOOL-09 asked for concurrent search with a PartialCoverage caveat naming a timed-out portal.

**Assessment.**

Result contents are explicitly outside the compatibility promise, which is honest, and degradation is mostly surfaced through caveats. The notable gap is the deep `search` door: it is the only tool whose result can silently omit a whole portal or be wholly empty after total failure, and its contract (`SearchHits { results }`) has no field to say so; the code comment at `server.rs:1163-1166` acknowledges this. The prior audit's TOOL-09 recommended a partial-coverage caveat naming a timed-out portal (`docs/07-reference/AUDIT-2026-11-27.md:552-560`); the concurrency half was delivered, the caveat was not, because the contract has no field for it. `idempotentHint` may be read by a client as 'same answer', which is not promised. No test measures run-to-run variation of any tool against recorded portals.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) add a determinism line to each tool description (live-data dependent; ordering rule; best-effort where applicable) generated from a small table checked by a conformance test; (2) make deep `search` fail with `portal_unavailable` when every portal missed and put a one-line note in the first result's text or the log-visible `metadata` when some portals missed (the fixed contract has no other field); (3) document that `idempotentHint` refers to effects. Alternative: add a typed `search_tunisian_open_data`-style multi-portal tool with a proper envelope and steer capable clients to it.

**Validation.** Offline test with scripted portals: all fail yields isError; one fails yields a visible note; tool descriptions pass a test that each states its time-dependence class.

**Related questions.** [Q018](#q018), [Q020](#q020), [Q013](#q013), [Q010](#q010)

**GitHub work.**

- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q020"></a>

### Q020 — What common conventions should all tools follow for naming, filtering, pagination, sorting, aggregation, errors, provenance, and metadata?

| Field | Value |
|---|---|
| Subcategory | 2.3 Capability contracts |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** COMPATIBILITY.md decides some conventions: the error form and tags (:95-110), shape-only output schemas (:80-93), read-only annotations and titles (:72-78) and the versioning of the surface (:149-165). Naming and paging rules exist only as test behaviour and code comments, and nothing authoritative decides filtering, sorting, aggregation, date-range naming or what `limit` counts, so the set of conventions the question asks for is UNDECIDED; choosing them is a Technical Lead decision. Naming, errors, provenance and paging are implemented and tested, but filtering, sorting, date-range naming and offset handling differ between tool families and aggregation is absent, so PARTIAL.

**Current state (fact).**

**Naming:** lowercase snake_case (`protocol.rs:43-62`); the six-verb list in `routing.rs:25` recognises tool names in text and is not enforced on names. **Pagination:** a shared `Window::new(default, max)` per tool; `limit` is clamped silently (`limit: 0` becomes 1, `crates/tn-mcp-common/src/window.rs:1-35`), `next_offset` is returned only when more remains, and every capped tool must be readable past its cap (`every_capped_tool_can_read_past_its_cap`, `tests/conformance/tests/paging.rs:47`, passed); a negative offset is refused (`a_negative_offset_is_refused_rather_than_clamped`, `tests/conformance/tests/instrumentation.rs:1167`, passed). `search_ins_indicators` is the one declared no-paging tool (`paging.rs:40-45`). **Sorting:** only `query_tabular_dataset` accepts a `sort` expression (`crates/tn-ckan-server/src/rows.rs:70-72`; the only other `sort` fields are CKAN client request structs); other tools use fixed orders. **Filtering:** per-tool shapes: `filters` as column-to-value map on `query_tabular_dataset` and INS, `governorate`, `theme`, `organization`, `tags`, `spatial_name` as separate arguments elsewhere. **Aggregation:** none; tools return rows or table descriptions, never computed aggregates (grep below finds only comments). **Errors:** nine kinds, tool results with `isError: true`, a JSON body `{error, message, retryable, suggestion}` plus `_meta` key `tn-gov-data/error` (`crates/tn-mcp-common/src/error.rs:62-98`; `COMPATIBILITY.md:95-110`). **Provenance:** every envelope has `source.portal`, redacted URL and `retrieved_at`; hand-built provenance is banned by `tests/conformance/tests/provenance.rs`. **Metadata:** title and four annotations on every tool (`protocol.rs:150-199`).

**Departures:** date ranges are `from`/`to` (climate) but `from_year`/`to_year` (INS); PDF paging is `from_page`/`pages` while others use `offset`; `limit` counts different things (rows, INS values across series, hits, datasets); `search` and `fetch` have no limit/offset/total and no envelope (`discovery.rs:15-35`); `search_interior_datasets` and `read_environment_inventory` skip `offset` rows without `check_offset` (`crates/tn-html-crawl/src/interieur_server.rs:821-827`, `environnement_server.rs:411-423`), so an offset past the end returns an empty page where tools using `check_offset` refuse it; the Environment `fetch` calls `read_environment_inventory` with no limit (default window 50, `environnement_server.rs:100`) and renders only the returned rows, dropping `total_rows` and `next_offset` (`environnement_server.rs:556-570`); the `portal` argument documentation is compiled text that says it defaults to `data-gov-tn` (`crates/tn-ckan-server/src/rows.rs:50`, `catalog.rs:97`) on every binary, while single-portal builds default to the portal they serve (`server.rs:228-234`).

**Evidence.**

- test — `tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap` — Passed: each tool with a cap offers a way past it, except the declared exemption.
- test — `tests/conformance/tests/instrumentation.rs::a_negative_offset_is_refused_rather_than_clamped` — Passed: offset validation convention.
- test — `tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope` — Passed: every tool but search/fetch has `data` and `source` in its output schema.
- code — `crates/tn-mcp-common/src/error.rs:62-98` — The nine-kind error taxonomy shared by every server.
- code — `crates/tn-ckan-server/src/rows.rs:49-90` — query_tabular_dataset arguments: sort, filters, fields, limit, offset: the only sorting and projection surface.
- code — `crates/tn-ins-client/src/server.rs:236-262` — INS arguments: from_year/to_year strings and a limit that counts values across series, differing from the CKAN date and limit conventions.
- code — `crates/tn-mcp-common/src/discovery.rs:15-35` — search/fetch exempt from the envelope because the external contract fixes their shape.
- absence — `grep -rniE '\bjoin(s|ed)? (across|between) datasets|group_by|groupby|aggregat' --include=*.rs crates servers` — 8 lines, all comments (checked): no aggregation capability.
- code — `crates/tn-html-crawl/src/environnement_server.rs:546-570` — Environment fetch reads the inventory with limit/offset None and renders only the returned rows; total_rows and next_offset are not carried into the fetched text.
- absence — `grep -rn "check_offset" crates --include=*.rs` — Used only in tn-mcp-common, agri.rs and tn-ins-client observations.rs; not in tn-html-crawl, so Interior and Environment offsets past the end are not refused.
- doc — `docs/01-program/COMPATIBILITY.md:95-110` — Decided convention: errors are tool results with a fixed JSON body and _meta key; error tags are part of the contract.

**Assessment.**

Naming, errors, provenance and envelope conventions are exemplary and enforced; paging is largely shared but the exceptions are unannounced to clients. Sorting and aggregation are largely absent, which pushes any ranking or counting onto the model and means a model asked for 'the largest' or 'total' must page all rows (and cannot see a total in most tools). Date naming and `limit` semantics are inconsistent enough to cause wrong calls (inference). None of these divergences is tracked by an open issue except in the broad epics (#82 for aggregates).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write the conventions as one normative page (see [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215)), choose canonical names for date ranges and state per-tool what `limit` counts; fix the paging divergences (offset past the end via `check_offset`, truncation signal on Environment `fetch`, `search` totals); decide separately, under #82, whether bounded aggregates or sorts are in scope. Renames are a major bump (`COMPATIBILITY.md:149-165`), so prefer adding aliases and documenting before removing.

**Validation.** A conformance test checks that every tool with offset refuses or flags an offset past the end, that every date-range argument matches the chosen names, and that the reference page lists every convention exception.

**Related questions.** [Q018](#q018), [Q019](#q019), [Q011](#q011), [Q014](#q014), [Q016](#q016)

**GitHub work.**

- [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215) Normative tool-contract reference: paging, limit, units, null rules and every per-tool exception — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q009](#q009), [Q010](#q010), [Q011](#q011), [Q012](#q012) |
| [#207](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/207) ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q012](#q012) |
| [#251](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/251) Operations and spec documents state the rate limits, caches and measurements the code implements | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q012](#q012) |
| [#252](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/252) Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q012](#q012) |
| [#217](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/217) New-tool overlap review and a test that search and fetch return the same facts as the typed tools | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q013](#q013) |
| [#266](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/266) Format-to-tool routing guidance comes from one place instead of three diverging copies | Engineering | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q013](#q013) |
| [#140](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/140) Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions | Decision | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q014](#q014), [Q015](#q015) |
| [#215](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/215) Normative tool-contract reference: paging, limit, units, null rules and every per-tool exception | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q018](#q018), [Q020](#q020) |
| [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q019](#q019), [Q020](#q020) |
| [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q020](#q020) |
