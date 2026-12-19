# 7. Workflow orchestration, results, and failure semantics

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q074 to Q086: 13 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how a multi-step question is turned into results, and what a caller is told when part of the work does not succeed. It owns where orchestration happens (in the model or in the server), how intermediate results keep their meaning, how large results are returned and paged, the shape of a result and the vocabulary that says whether it is complete, the contents of a failure, and the rules for combining several sources, retrying and falling back. The servers are read-only and stateless, so most of this is decided by how each tool is written and by the shared result and error types in `crates/tn-mcp-common`.

The category answers these question ranges: [Q074](#q074) to [Q077](#q077) (orchestration and intermediate results), [Q078](#q078) to [Q082](#q082) (result delivery, shape, paging, completeness, context) and [Q083](#q083) to [Q086](#q086) (failure kinds, failure content, multi-source handling, retry and fallback).

What it leaves to its neighbours:

- Protocol-level errors (JSON-RPC faults, capability negotiation, method-not-found) belong to category 8. Here only the tool-result error kinds are assessed.
- Which tools exist, their granularity and capability design belong to category 2.
- The size and token cost of results, and the duplication between caveats and warnings, belong to category 12. Here only the shape and the completeness signals are assessed.
- Freshness and cache age as a data-quality property belong to category 5; this category records only the effect on provenance.

## Current-state architecture

Fact only. Orchestration is done by the AI client through successive calls. The tool surface is a fixed list of tools, each answering one question from one source (`tests/conformance/golden/tool-surface.txt`; [Q074](#q074)). No tool accepts a plan, a list of steps or a cross-source request, and no query planner, join engine, workflow engine or dependency resolver exists; this was checked by searches recorded in [Q074](#q074) and [Q075](#q075). The only server-side envelope around a call is `dispatch`, which applies a 600 s deadline (`crates/tn-mcp-common/src/instrument.rs:139`). Sequence is guided by prose in the server instructions only (`crates/tn-ckan-server/src/server.rs:24-44`). No MCP prompts or resources are offered: only the `tools` capability is declared (`crates/tn-mcp-common/src/identity.rs:92-98`; [Q077](#q077), [Q078](#q078)).

Four tools combine sources, each in its own way ([Q085](#q085)). `list_portals` lists unavailable portals with a `partial_coverage` caveat and never fails (`crates/tn-ckan-server/src/server.rs:650-742`). The deep-research `search` queries all portals at once, drops those that failed, and returns an empty successful list if all fail (`crates/tn-ckan-server/src/server.rs:1139-1202`). `get_administrative_divisions` joins four datasets, keeps both figures where two datasets disagree, and fails entirely if an answering source changes shape (`crates/tn-html-crawl/src/divisions.rs:289-298`). A multi-indicator INS answer omits an indicator with no series without a caveat (`crates/tn-ins-client/src/server.rs:901-934`).

Results are inline and stateless. Every structured result uses `ResultEnvelope` with `data`, `source`, `caveats` and a `warnings` copy (`crates/tn-mcp-common/src/envelope.rs:264-317`); a conformance test enforces it for every tool except `search` and `fetch` (`tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope`; [Q079](#q079)). There is no result id, snapshot, continuation token or Resource. Paging is by offset with `next_offset` or `next_page` (`crates/tn-mcp-common/src/window.rs:44-75`; [Q080](#q080)). An oversize result is refused at 1 MiB, never cut (`crates/tn-mcp-common/src/instrument.rs:692-738`).

Completeness has six caveat tags, among them `truncated` and the free-text `partial_coverage` (`crates/tn-mcp-common/src/envelope.rs:23-78`; [Q081](#q081)). A complete answer carries no marker.

Failures use nine error kinds; only `portal_unavailable` is retryable by default (`crates/tn-mcp-common/src/error.rs:66-98`; [Q083](#q083)). A failure carries `error`, `message`, `retryable` and an optional free-text `suggestion` (`crates/tn-mcp-common/src/error.rs:240-281`; [Q084](#q084)). A deadline overrun is reported as `portal_unavailable` (`crates/tn-mcp-common/src/instrument.rs:639-652`).

Retry and fallback ([Q086](#q086)): the HTTP client retries transient failures with jittered backoff (`crates/tn-http/src/retry.rs:30-80`). The only fallback is the cache, which serves a complete stale value with a `stale` caveat and never stores a partial value (`crates/tn-cache/src/cache.rs:21-34`). There is no automatic switch between portals: an error only suggests another one (`crates/tn-ckan-server/src/registry.rs:1025-1038`). What does not exist: any server-side partial-result policy document, a per-source status structure, and a machine-readable completeness field.

## Assessment

**Status picture.** Of the 13 questions in this category, 3 have a decided position ([Q079](#q079), [Q083](#q083), [Q084](#q084)) and 10 are undecided. All 13 are partly implemented; none is fully implemented. By evidence, 5 are verified by tests ([Q078](#q078), [Q079](#q079), [Q080](#q080), [Q083](#q083), [Q084](#q084)), 7 by reading code, and 1 ([Q086](#q086)) is marked conflicting because documents and code disagree.

**What is sound.** Client-driven orchestration over bounded, independently explainable calls fits a read-only family over unreliable portals ([Q074](#q074)). Provenance travels with each answer, and the envelope is enforced by a test ([Q076](#q076), [Q079](#q079)). Truncation is claimed only when rows were dropped ([Q081](#q081)). The error taxonomy is small, documented and conservative about retry ([Q083](#q083)). The divisions tool shows the right conflict rule: name the hole, keep both figures ([Q085](#q085)).

**Material gaps and risks.**

- Silent omissions make "no caveat" unsafe to read as "complete". Deep `search` returns an empty success when every portal failed ([CR-005](code-review.md#cr-005); the earlier audit's finding TOOL-09 asked for a caveat naming a portal that timed out, and that caveat is still missing), and INS drops an indicator without a note ([CR-039](code-review.md#cr-039)). The Environment `fetch` shows 50 rows with no continuation signal ([CR-031](code-review.md#cr-031)). See [Q081](#q081), [Q085](#q085).
- Documents contradict the code on fallback. `README.md:235-238` and `docs/01-program/ARCHITECTURE.md:83-85` imply the server answers from a sibling portal; the code only suggests one ([Q086](#q086)).
- Paging is inconsistent: an offset past the end is refused in some tools and gives an empty page in others ([CR-110](code-review.md#cr-110)), and each page re-reads the portal ([Q080](#q080)).
- Provenance is lost for search hits and mislabelled for fresh cache hits stamped with call time ([CR-016](code-review.md#cr-016), [Q076](#q076), [Q082](#q082)).
- A deadline overrun looks like a portal outage, and failure messages are cut at 4,000 characters without a marker ([CR-131](code-review.md#cr-131), [Q083](#q083), [Q084](#q084)).
- The same dispatch, envelope and search code is copied across four server families ([TD-022](tech-debt-register.md#td-022)), so any contract change must be made four times.
- `README.md:663` says every tool returns the envelope while a later line states the exception ([CR-069](code-review.md#cr-069), [Q079](#q079)).

## Target direction (proposed)

All of the following is proposed and needs owner approval.

1. **Record the orchestration boundary.** Proposed default: client-driven calls, with small deterministic read-only composite tools admitted only when the sequence is common, per-source failure and provenance fit one envelope, and the result stays inside the size budget. Alternative: a general server-side plan executor, which would add state and new failure modes without evidenced demand. Tracked by [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112).
2. **Close the silent omissions first.** Report failed portals in deep search, make an all-portals-failed search an error, and name an absent INS indicator. This is the smallest change that makes the existing contract honest. Tracked by [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150).
3. **Define one completeness contract.** States for complete, partial with a machine-readable reason, truncated and reserved sampled or approximate; one vocabulary for totals and continuation; a shared per-source status block for combining tools. Under the compatibility policy a new output field or a new caveat tag is a minor version change, while removing or renaming a tag is a major one (`docs/01-program/COMPATIBILITY.md:149-165`). Tracked by [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120).
4. **Fix the paging signals now and decide on handles separately.** One past-the-end rule and a continuation signal on Environment `fetch`. Whether to add result handles, Resources or a continuation token tied to a snapshot is a trade-off between repeatable paging and server state. Tracked by [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120).
5. **Write the failure-semantics policy** in the compatibility document: retry only transient transport failures, serve complete stale cache with a caveat, return partial results only with named per-source status, and no automatic portal fallback unless an approved decision record accepts the provenance cost. Correct the README and architecture wording. Tracked by [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156).
6. **Provenance on cached and searched data.** Show cache age on fresh hits and give search hits provenance. Tracked by [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159).
7. **Smaller refinements.** Consider a `deadline_exceeded` kind ([#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120)) and machine-readable recovery fields with a truncation marker on error messages ([#155](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/155)).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
| --- | --- | --- | --- |
| Client-driven orchestration versus server-side composite tools, and admission criteria for composites or prompts | Product Owner | [Q074](#q074), [Q075](#q075), [Q077](#q077) | [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112), [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) |
| Whether large or reusable results need Resources or result handles, and whether paging needs a stable continuation token | Technical Lead | [Q076](#q076), [Q078](#q078), [Q080](#q080) | [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) |
| The completeness vocabulary and the shape of totals and continuation fields | Technical Lead | [Q081](#q081) | [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) |
| Whether search hits and every answer must show cache age, licence or last-modified (product question) | Product Owner | [Q082](#q082) | [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) |
| Whether combining tools must carry a per-source status block, and the all-sources-failed rule | Technical Lead | [Q085](#q085) | [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) |
| The failure-semantics policy, including whether automatic cross-portal fallback is ever approved | Technical Lead | [Q086](#q086) | [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) |

## Validation plan

**Tests that exist today.**

- `tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope`
- `tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`
- `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch`
- `tests/conformance/tests/instrumentation.rs::a_panicking_tool_is_answered_and_counted`
- `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found`
- `crates/tn-ckan-server/src/server.rs::list_portals_reports_downed_portals_as_partial_coverage`
- `crates/tn-ckan-server/src/server.rs::search_asks_every_portal_at_once_and_keeps_the_ones_that_answer`
- `crates/tn-ckan-server/src/server.rs::a_shortcut_over_a_down_portal_says_there_is_no_fallback`
- `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates`
- `crates/tn-mcp-common/src/error.rs::only_transport_flakiness_is_advertised_as_retryable`
- `crates/tn-cache/tests/cache.rs::a_stale_but_complete_value_is_served_when_a_refresh_fails` and `there_is_no_way_to_publish_a_partial_value`
- `crates/tn-tabular/src/mcp.rs::the_truncation_caveat_names_the_cap_that_was_applied`

**Tests that do not exist yet.** A test that a deep search with one portal scripted down names it, and errors when all are down; a test that a multi-indicator INS answer names an empty indicator; a conformance check that every tool able to omit data has a path to a machine-readable partial reason; a test that an offset past the end behaves identically on every paged tool and that Environment `fetch` signals more rows; a test that a cache-fresh answer exposes its age ([TD-004](tech-debt-register.md#td-004)); a per-tool table of partial versus fail behaviour; tests for any new error kind or field. If result handles are adopted, a test that a handle returns the original provenance and expires with a defined error.

**Reviews and sign-offs.** Product Owner approval of the orchestration decision record and the admission criteria; Technical Lead approval of the completeness contract and failure-semantics policy; schema golden diff reviewed under the semantic-versioning table in `docs/01-program/COMPATIBILITY.md`. Answer-size measurement of any new field belongs to category 12.

## Cross-references

- [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q015](02-capability-architecture-and-mcp-surface.md#q015): client support for Resources and prompts; category 2 owns the capability choice that the delivery decision depends on.
- [Q018](02-capability-architecture-and-mcp-surface.md#q018), [Q020](02-capability-architecture-and-mcp-surface.md#q020): the public contract and its versioning, which governs any new field or error kind here.
- [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052): detection and handling of conflicting records, and how attribution and caveats are communicated; category 5 owns data quality and provenance.
- [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056): provenance and freshness communication; category 5 owns cache age and the fresh-hit labelling.
- [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057): licence and reuse conditions per source; owned by category 5.
- [Q139](11-security-architecture.md#q139), [Q140](11-security-architecture.md#q140): handling of malformed messages without exposing internal information, and input validation before execution; category 11 owns the security view of failures.
- [Q225](12-performance-architecture.md#q225), [Q226](12-performance-architecture.md#q226), [Q228](12-performance-architecture.md#q228), [Q229](12-performance-architecture.md#q229): response size and context cost; category 12 owns measurement and any change to the 1 MiB budget.
- [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93): the open owner decision on the response budget and the open item on repeated page reads.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 13 | 3 | 10 | 0 | 0 |
| 7.1 Multi-step and cross-dataset workflows | 4 | 0 | 4 | 0 | 0 |
| 7.2 Result shape and retrieval model | 5 | 1 | 4 | 0 | 0 |
| 7.3 Errors and partial failures | 4 | 2 | 2 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 13 | 0 | 13 | 0 | 0 |
| 7.1 Multi-step and cross-dataset workflows | 4 | 0 | 4 | 0 | 0 |
| 7.2 Result shape and retrieval model | 5 | 0 | 5 | 0 | 0 |
| 7.3 Errors and partial failures | 4 | 0 | 4 | 0 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 13 | 5 | 7 | 0 | 0 | 1 | 0 |
| 7.1 Multi-step and cross-dataset workflows | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 7.2 Result shape and retrieval model | 5 | 3 | 2 | 0 | 0 | 0 | 0 |
| 7.3 Errors and partial failures | 4 | 2 | 1 | 0 | 0 | 1 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 13 | 1 | 0 | 12 | 0 |
| 7.1 Multi-step and cross-dataset workflows | 4 | 0 | 0 | 4 | 0 |
| 7.2 Result shape and retrieval model | 5 | 0 | 0 | 5 | 0 |
| 7.3 Errors and partial failures | 4 | 1 | 0 | 3 | 0 |

## Answer records

## 7.1 Multi-step and cross-dataset workflows

<a id="q074"></a>

### Q074 — When a request requires several datasets or transformations, should decomposition and orchestration happen inside the MCP or through successive calls initiated by the AI client?

| Field | Value |
|---|---|
| Subcategory | 7.1 Multi-step and cross-dataset workflows |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No repository document states whether decomposition belongs in the server or the client; the code behaves client-driven with a few fixed server-side compositions, which is a pattern and not a decision. Traced in code and by absence search; the choice itself is a product and technical trade-off for the owner.

**Current state (fact).**

Orchestration today is done by the AI client through successive calls. The golden tool surface lists 35 server/tool entries (29 distinct tool names across four server entries) (tests/conformance/golden/tool-surface.txt) that each answer one question from one source and return one bounded result; no tool accepts a plan, a list of steps or a cross-source request, and the only dispatch layer (`dispatch`) wraps one call with a 600 s deadline (`crates/tn-mcp-common/src/instrument.rs:139`). A small number of fixed compositions exist inside single tools: the deep-research `search` fans out to every portal concurrently and concatenates hits (`crates/tn-ckan-server/src/server.rs:1139-1202`), `list_climate_stations` issues one request per station and joins the vocabularies (`crates/tn-ckan-server/src/climate.rs:532-552`), and `get_administrative_divisions` joins four Interior datasets into one hierarchy (`crates/tn-html-crawl/src/divisions.rs:289-298`). No query planner, join engine or workflow engine exists (verified absence). Server instructions guide the model on sequence in prose only, for example `list_portals` first and the `access` sentence in `get_dataset_metadata` naming the next tool (`crates/tn-ckan-server/src/server.rs:24-44`). ARCHITECTURE.md lists four things the system is not and orchestration is not among them (`docs/01-program/ARCHITECTURE.md:79-93`).

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:139` — One 600 s deadline per tool call; the only server-side envelope around a call is dispatch, with no multi-step plan.
- code — `crates/tn-ckan-server/src/server.rs:1139-1202` — Deep-research search queries all portals concurrently and concatenates the hits: a fixed in-tool fan-out.
- code — `crates/tn-html-crawl/src/divisions.rs:289-298` — The administrative-divisions tool joins four source datasets into one hierarchy: the one real cross-dataset composition.
- code — `crates/tn-ckan-server/src/server.rs:24-44` — Instructions tell the model the sequence in prose (list_portals, then the access sentence per resource); no machine-readable workflow.
- doc — `docs/01-program/ARCHITECTURE.md:79-93` — Lists what the architecture is not (no microservices, no dynamic tool registration, domain logic independent of the SDK, no transport state); silent on orchestration.
- absence — `grep -rniE "query planner|query engine|datafusion|polars|sqlparser|workflow engine|orchestrat" crates servers --include=*.rs --include=Cargo.toml` — No planner, engine or orchestrator in code; any hit is a comment (the current-state verified-absences table records the same result for planner and engine terms).
- test — `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` — Passed in test_all.log: the advertised tools equal the committed golden list; none is a composite plan or workflow tool.

**Assessment.**

Inference: client-driven orchestration is the lowest-risk fit for a read-only family over flaky portals, because every call is bounded, cacheable and independently explainable, and no server-side state or partial-plan failure semantics are needed. Its costs are that the model carries the burden of sequencing, of remembering provenance between calls (Q076) and of combining results without a server-checked join; and the three existing compositions are ad hoc, each with its own partial-failure behaviour (Q085). Because the choice shapes tool granularity (category 2) and the public contract (tools are API under COMPATIBILITY.md), it should be recorded rather than left to accretion. Nothing here is a defect today.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record in an ADR that the default is client-driven orchestration with small, deterministic, read-only composite tools admitted only when (a) the same sequence is needed by most questions, (b) the composition can state per-source failure and provenance in one envelope, and (c) the result stays inside the 1 MiB budget. Alternatives: a general server-side plan executor (rejected for now: new state, new failure modes, no evidenced demand); pure single-source tools (loses the existing fan-out search). Dependency: Q077 candidate list and the Q081/Q085 completeness contract.

**Validation.** ADR merged with the admission criteria; a conformance test or review checklist item that any new composite tool names its per-source failure behaviour; Product Owner sign-off.

**Related questions.** [Q075](#q075), [Q076](#q076), [Q077](#q077), [Q085](#q085), [Q086](#q086), [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q020](02-capability-architecture-and-mcp-surface.md#q020)

**GitHub work.**

- [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q075"></a>

### Q075 — How will the MCP resolve dependencies, select relevant datasets, determine execution order, and combine intermediate results in a multi-step operation?

| Field | Value |
|---|---|
| Subcategory | 7.1 Multi-step and cross-dataset workflows |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines dependency resolution or ordering; the code resolves only a few local dependencies (portal ids, stable sort for paging) and has no cross-step resolver. Traced in code; the target is a design decision tied to Q074.

**Current state (fact).**

There is no general dependency resolver. What exists is local. Dataset selection is by the model: `search_tunisian_open_data` returns ranked hits with DataStore coverage, `get_dataset_metadata` gives each resource an `access` sentence naming the reading tool, and the instructions tell the model to check `datastore_active` (`crates/tn-ckan-server/src/server.rs:24-44`). Identifiers encode their portal and kind so a later `fetch` resolves the right object (`crates/tn-ckan-server/src/server.rs:1180-1196`; `DocumentId`). Execution order is the model's. Inside tools, the order is fixed: the INS observation tool validates the selection against the cube before the request, then adds attribution from cached dimension elements (`crates/tn-ins-client/src/server.rs:901-934`), and list-style tools sort into a total order so offset paging is repeatable (`crates/tn-mcp-common/src/envelope.rs:206-252`). Combination of intermediate results is done only in the divisions join, where a spine dataset decides which governorates exist and disagreements are listed rather than resolved (`crates/tn-html-crawl/src/divisions.rs:208-222`, test-verified by `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates`). Nothing else combines results across tools or sources.

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:24-44` — Selection guidance is prose for the model: coverage facts, the access sentence, translate-before-search.
- code — `crates/tn-ckan-server/src/server.rs:1180-1196` — Hit ids encode portal and kind with the CKAN UUID so a later fetch cannot resolve to the wrong portal.
- code — `crates/tn-ins-client/src/server.rs:901-934` — Fixed internal ordering for INS: selection validated, data requested, borders only on empty, attribution from cached dimensions.
- code — `crates/tn-mcp-common/src/envelope.rs:206-252` — page() and unsteady_listing: repeatable paging depends on a total sort order and a caveat when a call read less than a full read.
- code — `crates/tn-html-crawl/src/divisions.rs:208-222` — The one result-combining step: a spine decides existence and order, disagreements are enumerated not averaged.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: the join surfaces a known source disagreement instead of hiding it.
- absence — `grep -rniE "dependency graph|topolog|execution plan|DAG|resolve_dependenc" crates servers --include=*.rs` — No dependency or plan machinery in code (hits, if any, are unrelated comments).

**Assessment.**

Adequate for single-question lookups where the model sequences calls from tool descriptions, but nothing server-side checks that a model chose compatible datasets or combined them correctly. Inference: the risk is concentrated in cross-portal and cross-year joins that the model performs from rows it holds, with no keys, units or period alignment guaranteed (category 4 owns canonical meanings). Paging repeatability is only as good as the total order and the upstream staying stable between pages; the open item in #93 notes each page re-reads the portal.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not build a resolver until Q074 is decided. If composite tools are admitted, express selection and ordering as explicit documented steps in each tool (as the divisions tool does) and return the per-step status. Interim, document in server instructions the recommended call order for the five most common question types (see Q077).

**Validation.** After the Q074 ADR: for each composite tool, a test showing selection, order and combination rules and the per-step status in the answer.

**Related questions.** [Q074](#q074), [Q076](#q076), [Q077](#q077), [Q080](#q080), [Q085](#q085)

**GitHub work.**

- [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q076"></a>

### Q076 — How will intermediate results be represented and reused across steps without changing their meaning or losing their provenance?

| Field | Value |
|---|---|
| Subcategory | 7.1 Multi-step and cross-dataset workflows |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides how intermediate results are represented or referenced; each result carries its own provenance, but no handle or lineage chain exists. Code-traced; the design needs the owner (links to Q074, Q078).

**Current state (fact).**

An intermediate result is simply the previous tool's JSON, held by the client. Each answer is self-describing: `ResultEnvelope` carries `data`, `source` (portal, redacted URL, `retrieved_at`), `caveats` and a `warnings` copy (`crates/tn-mcp-common/src/envelope.rs:264-317`, `:302`). Meaning is preserved inside one answer by labelling: INS series carry per-indicator attribution and unit, with the indicator key echoed (`crates/tn-ins-client/src/server.rs:918-934`), the divisions tool tags each figure with the slug that stated it (`crates/tn-html-crawl/src/divisions.rs:130-139`), and a stale value is dated from the fetch (test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer`). There is no result id, no server-held snapshot, no way to pass a previous result into a later call, and no lineage field for derived values; the deep-research `search` hits carry only a url and id and no retrieval time (`crates/tn-mcp-common/src/discovery.rs:52-80`). Tools are stateless: remote mode runs without sessions (`docs/01-program/COMPATIBILITY.md:141-146`). The server also computes no derived values, so there is no derived-calculation lineage to lose.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:264-317` — Provenance and ResultEnvelope: portal, url, retrieved_at, caveats, warnings travel with the data.
- code — `crates/tn-ins-client/src/server.rs:918-934` — INS observations carry per-indicator name, attribution and unit keyed by the requested indicator id.
- code — `crates/tn-html-crawl/src/divisions.rs:130-139` — Each division figure names the source slug that stated it; disagreements keep both figures.
- code — `crates/tn-mcp-common/src/discovery.rs:52-80` — SearchHit/SearchHits have id, title, text, url only: no provenance time or caveat field.
- doc — `docs/01-program/COMPATIBILITY.md:141-146` — Stateless core: no hidden per-connection business state; sessions off in remote mode.
- test — `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` — Passed: a stale value keeps its fetch time and carries the stale caveat.
- absence — `grep -rniE "result_id|snapshot_id|result_handle|lineage|derived_from" crates servers --include=*.rs` — No result handle or lineage field exists in the code (current-state verified absences: no aggregation, no store).

**Assessment.**

Provenance travels with each answer, which is the strongest part of the design. Meaning can still be lost when the client copies rows into a new context: nothing ties a later statement to the originating `retrieved_at`/URL, search hits drop provenance entirely, and fresh cache hits are stamped with call time (review [CR-016](code-review.md#cr-016), category 5 owns it), so a reused intermediate can look newer than it is. Inference: this is acceptable while all calculation is done by the model, and becomes a gap the day any tool returns an aggregate or accepts a prior result as input.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep results self-contained and stateless; if reuse is needed, prefer a content-addressed read-only result handle whose payload embeds the original envelope (provenance unchanged) over server sessions. Decide together with Q078/Q080 whether handles are worth the state. Alternatives: instruct clients to quote `source` with every reused figure (zero code, already partially in INS instructions).

**Validation.** If handles are adopted: a conformance test that a referenced result returns the same provenance and caveats as the original and that an expired handle fails with a not_found error. If not: ADR records the stateless choice.

**Related questions.** [Q074](#q074), [Q078](#q078), [Q080](#q080), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q050](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q050), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)

**GitHub work.**

- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q077"></a>

### Q077 — Which common sequences of operations should be exposed as higher-level workflows rather than requiring clients to orchestrate many low-level tools?

| Field | Value |
|---|---|
| Subcategory | 7.1 Multi-step and cross-dataset workflows |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Which sequences deserve workflows is a product call with no recorded decision; some shortcut tools already collapse sequences, and no prompts exist. Verified by code and absence searches.

**Current state (fact).**

Several sequences are already collapsed into single tools: `find_transport_stops`, `find_cultural_sites`, `find_taxi_lines` and `find_agricultural_cooperatives` replace search, metadata, schema and row reads over pinned resources; `get_climate_observations` and `list_climate_stations` replace station discovery plus vocabulary reads; `get_administrative_divisions` replaces four dataset reads and a join; INS has `search_ins_indicators` then `get_ins_observations` (tests/conformance/golden/tool-surface.txt; `docs/01-program/COMPATIBILITY.md:459-465` records that `findneareststops` and `liststopsbyarea` were merged because two tools would have been one tool twice). The generic path remains five calls: `list_portals`, `search_tunisian_open_data`, `get_dataset_metadata`, `get_resource_schema`, then `query_tabular_dataset` or `read_tabular_resource` / `read_pdf_resource`. No MCP prompts are registered, so no reusable workflow template is offered (only `tools` is declared, `crates/tn-mcp-common/src/identity.rs:92-98`). The decision record for what was not built is COMPATIBILITY.md's table of the original spec tools and what became of them (`docs/01-program/COMPATIBILITY.md:406-497`).

**Evidence.**

- code — `tests/conformance/golden/tool-surface.txt` — The shipped tool list; shortcut tools and the generic five-step path are all visible.
- doc — `docs/01-program/COMPATIBILITY.md:459-465` — Records which spec tools were merged or shipped under another name and why (two tools would have been one tool twice).
- doc — `docs/01-program/COMPATIBILITY.md:406-420` — Introduces the ledger of every spec tool and what became of it: the closest thing to a recorded decision on which workflows to expose.
- code — `crates/tn-mcp-common/src/identity.rs:92-98` — Only the tools capability is declared; no prompts are offered.
- absence — `grep -rnE "enable_prompts|#\[prompt|prompt_router|ListPrompts" crates servers --include=*.rs` — No output: no MCP prompt is registered anywhere.

**Assessment.**

The existing shortcuts follow a consistent rule (pinned, evidence-backed resources only, per COMPATIBILITY.md) which is good restraint. Gaps are product judgments: whether common multi-step needs (compare an indicator across governorates, find the newest file in a theme, cite a dataset) deserve tools or prompts. No usage data exists in the repository to rank candidates (metrics are in-process counters per tool, no caller or sequence records), so any list now is inference.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: after the Q074 ADR, assemble a candidate list from the maintainer's own question set and the three INS/CKAN/Interior flows, and expose at most a few as either composite tools or MCP prompts, each with an evidence note. Alternatives: only improve server instructions with worked call sequences (cheapest). Needs real usage evidence; do not guess.

**Validation.** A dated candidate list with rationale and a decision per candidate; for each adopted one, a conformance test and an entry in the golden surface.

**Related questions.** [Q074](#q074), [Q075](#q075), [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q015](02-capability-architecture-and-mcp-surface.md#q015), [Q012](02-capability-architecture-and-mcp-surface.md#q012)

**GitHub work.**

- [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 7.2 Result shape and retrieval model

<a id="q078"></a>

### Q078 — When should a result be returned inline, exposed as a Resource, or represented by a reference to a separately retrievable result?

| Field | Value |
|---|---|
| Subcategory | 7.2 Result shape and retrieval model |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Inline-only delivery with a hard cap is implemented and tested, but no document decides when to use Resources or references (the per-call budget itself is an open owner item). Partial because Resources and references are absent.

**Current state (fact).**

Every result is inline in the tool response. Results are bounded by per-tool windows (for example 10 default and 50 maximum catalogue hits, 50 and 500 table rows, 10 and 50 PDF pages), by sanitiser budgets, and finally by a hard 1 MiB check in `dispatch` that refuses, rather than cuts, any oversize successful result and tells the caller to narrow the request (`crates/tn-mcp-common/src/instrument.rs:692-738`; test `a_result_over_the_response_budget_is_refused_at_dispatch`, passed). No tool returns a Resource, a resource link or a result reference: the only capability declared is `tools` (`crates/tn-mcp-common/src/identity.rs:92-98`) and unadvertised methods such as resources/list are answered method-not-found (test `an_unadvertised_method_is_not_found`, passed). Large content is reached by paging with `offset`/`next_offset` or `from_page`/`next_page` (Q080). The size limit is documented as an open owner decision: lowering the 1 MiB budget is #68 item 15, with the work tracked in #93 ('Per-call response budget').

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:692-738` — within_budget refuses any result over the response budget: refused, never cut, with a suggestion to narrow.
- test — `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch` — Passed in test_all.log: an oversize result is refused at dispatch with budget_exceeded.
- code — `crates/tn-mcp-common/src/identity.rs:92-98` — Capabilities builder enables tools only; no Resources capability.
- test — `tests/conformance/tests/client_simulation.rs::an_unadvertised_method_is_not_found` — Passed in test_all.log: resources/list, resources/templates/list and prompts/list are answered method-not-found on every server and protocol revision.
- absence — `grep -rnE "enable_resources|ListResources|resource_link|ResourceLink|read_resource" crates servers --include=*.rs` — One hit only: crates/tn-ckan-server/src/catalog.rs:1202, the unit test a_resource_link_reaches_the_model_as_ascii, which is about sanitising a URL string inside metadata, not an MCP resource or resource_link content block. No MCP Resource or resource_link is produced anywhere.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open items list: per-call response budget (MCP-12) set far above what clients show; a lower target waits on #68 item 15.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decisions list includes item 15, the lower response-size target.

**Assessment.**

Inline-only is simple and protocol-safe, and the refuse-not-cut rule avoids returning broken JSON. Weaknesses: the budget counts the payload twice (structured and text mirror) and is far above what many clients display (#93); the model cannot ask for 'the rest' of an oversize answer except by re-querying with narrower arguments; and large PDFs/workbooks must be re-parsed on every page unless cached. Resources would let content be fetched on demand, but would add client-support variance (Q014/Q015 own that choice).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep inline as the default for answers that fit a stated, lower per-tool budget; consider Resources/links only for whole-file content (full workbook, full PDF) if the owner wants it, deciding in the same ADR as handles (GD). Alternatives: keep inline + paging only and document that as the decision. Trade-off: Resources add state/lifetime and uneven client support.

**Validation.** ADR states inline/Resource/reference rules and the response-size target; per-tool test of the chosen budget; client compatibility note for Resources support.

**Related questions.** [Q079](#q079), [Q080](#q080), [Q081](#q081), [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q015](02-capability-architecture-and-mcp-surface.md#q015), [Q225](12-performance-architecture.md#q225), [Q229](12-performance-architecture.md#q229)

**GitHub work.**

- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q079"></a>

### Q079 — What response shape should be used for records, aggregates, summaries, metadata, warnings, provenance, and derived calculations?

| Field | Value |
|---|---|
| Subcategory | 7.2 Result shape and retrieval model |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The envelope shape and caveat vocabulary are stated as invariants in ARCHITECTURE.md and as contract in COMPATIBILITY.md, and enforced by a passing conformance test, so that part is decided. No document decides the shape of aggregates, summaries or derived calculations (none exist), and total/next fields are named differently per tool; implementation is partial for that reason.

**Current state (fact).**

Records, metadata, warnings and provenance share one envelope: `ResultEnvelope<T>` with `data`, `source` (portal, redacted URL, `retrieved_at`), `caveats` (six tags) and `warnings` sentences (`crates/tn-mcp-common/src/envelope.rs:23-78`, `:264-317`, `:302`). Every tool except the deep-research `search` and `fetch` must have `data` and `source` in its output schema, and a conformance test enforces it (`tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope`, `NOT_ENVELOPE_SHAPED = [search, fetch]` at line 250). `search`/`fetch` return the deep-research shapes, with provenance in `metadata` for `fetch` only (`crates/tn-mcp-common/src/discovery.rs:52-167`). The policy is written down: output schemas carry structure not prose, the caveat tag set is part of the contract, and an added caveat variant is a minor bump (`docs/01-program/COMPATIBILITY.md:55-93`, `:149-186`). Records are returned as tables rather than normalised records on purpose, because 309 distinct schemas make a normalised record unworkable (`docs/01-program/COMPATIBILITY.md:443`). Payload bodies differ per tool: row tools give `rows`, `returned`, `total_rows_parsed`, `next_offset` (`crates/tn-ckan-server/src/rows.rs:161-192`); catalogue search gives `total_matched` (`crates/tn-ckan-server/src/catalog.rs:215-223`); PDFs give `total_pages`/`next_page` (`rows.rs:547-566`); the Interior search gives `total_in_catalogue` and `matched` (`crates/tn-html-crawl/src/interieur_server.rs:243-254`). No tool returns an aggregate, summary statistic or derived indicator.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:264-317` — Provenance and the ResultEnvelope definition: data, source, caveats, warnings.
- test — `tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope` — Passed: every non-search/fetch tool declares data and source in its output schema.
- doc — `docs/01-program/COMPATIBILITY.md:55-93` — States output schemas are shapes, the caveat union is six tags, and what a client is told on every revision.
- doc — `docs/01-program/ARCHITECTURE.md:34` — Invariant table states one result envelope and one caveat vocabulary (ResultEnvelope and Caveat in tn-mcp-common) as an architectural invariant.
- doc — `docs/01-program/COMPATIBILITY.md:443` — Records the decision to return tables rather than records (309 schemas across 360 resources).
- code — `crates/tn-ckan-server/src/rows.rs:161-192` — Row tool body: rows, returned, total_rows_parsed, next_offset, header_confidence, source_url.
- code — `crates/tn-html-crawl/src/interieur_server.rs:243-254` — Interior search names its totals total_in_catalogue and matched; CKAN search names total_matched: three vocabularies.
- code — `crates/tn-mcp-common/src/discovery.rs:52-167` — Deep-research shapes: search hits have no provenance or caveat field; fetch carries metadata.
- absence — `grep -rniE "\b(group_by|groupby|aggregat|average|median|percentile)\b" crates servers --include=*.rs` — Hits only in crates/tn-http/tests/portal_characterisation.rs, a latency-measurement test harness (median/percentile of request timings); no shipped tool computes aggregates.
- doc — `README.md:660-665` — States every tool returns the same envelope; README.md:822-828 then states search/fetch do not, a wording inconsistency.

**Assessment.**

The envelope is a strong, enforced convention and the right place for warnings and provenance. Limits: derived calculations and aggregates have no shape because the product has none (a product-scope question owned elsewhere); `search`/`fetch` are a documented exception that loses provenance and caveats on `search`; the `warnings` field duplicates caveats as sentences, which costs context (category 12); and the total/next vocabulary is inconsistent, so a client cannot write one generic 'is there more?' rule. README.md:663 says every tool returns the same envelope while README.md:825 states the exception, a small documentation inconsistency (review [CR-069](code-review.md#cr-069)).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the envelope; add one documented, schema-enforced vocabulary for totals and continuation (for example `total`, `returned`, `next_offset`) used by all paged tools, and define now the shape for the first aggregate or derived value (value, unit, method, inputs' provenance) so it is ready before a tool needs it. Fix README.md:663 wording. Alternatives: leave per-tool names (cheaper, but clients must special-case).

**Validation.** A conformance test that every paged tool exposes the agreed total and continuation fields; schema golden diff reviewed under the semver table; README sentence aligned with the exception list.

**Related questions.** [Q018](02-capability-architecture-and-mcp-surface.md#q018), [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052), [Q078](#q078), [Q081](#q081), [Q226](12-performance-architecture.md#q226)

**GitHub work.**

- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q080"></a>

### Q080 — How should the MCP support pagination, continuation, resumable retrieval, and references to large or previously computed results?

| Field | Value |
|---|---|
| Subcategory | 7.2 Result shape and retrieval model |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Offset paging exists, is enforced across tools by a passing conformance test and per-tool tests, but no document states it as policy and there is no resumable retrieval, continuation token or result reference. Partial for that reason; the remaining design choice needs the owner.

**Current state (fact).**

Paging is offset-based and stateless. Each paged tool takes `limit`/`offset` (or `pages`/`from_page`) and answers `next_offset`/`next_page` only when more remains; `Window::new(default,max)` clamps limits (`crates/tn-mcp-common/src/window.rs:44-75`), `page()` drops the offset and truncates with a `truncated` caveat (`crates/tn-mcp-common/src/envelope.rs:231-240`) and `next_offset` is computed at `window.rs:183`. A conformance test checks that every tool with a cap exposes the arguments and output field that get past it, with one named exception (`search_ins_indicators`) (`tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`, passed); per-tool tests check no overlap or skip (`places::tests::a_long_listing_pages_through_without_overlap`, `climate::tests::climate_observations_page_through_once_each`, `observations::attribution_tests::paging_crosses_and_skips_whole_series`, all passed). Every page rebuilds the answer from the portal; a later page from a call that read less says so with `unsteady_listing` (`envelope.rs:252-262`), and nothing holds a snapshot (open item in #93). An offset past the end is refused where `page()`/`check_offset` is used (climate, places, taxi, agri, INS observations) but yields an empty page where tools skip rows directly: `query_tabular_dataset` passes the offset to DataStore (`crates/tn-ckan-server/src/rows.rs:209-264`), `read_tabular_resource` (`rows.rs:396-497`), the Interior search (`crates/tn-html-crawl/src/interieur_server.rs:821-851`) and `read_environment_inventory` (`crates/tn-html-crawl/src/environnement_server.rs:411-458`); the Environment `fetch` renders only the first window (default 50 rows) and drops `next_offset`; no truncation caveat is added for the row window, so nothing in the fetched document says more rows exist (`crates/tn-html-crawl/src/environnement_server.rs:546-583`). No cursor, token, resumable download or reference to a previous result exists (absence search).

**Evidence.**

- code — `crates/tn-mcp-common/src/window.rs:44-75` — Window clamps limit into 1..=max with a compile-time default check.
- code — `crates/tn-mcp-common/src/envelope.rs:231-262` — page() and unsteady_listing(): offset paging with a truncation caveat and a warning when a page was cut from a shorter listing.
- test — `tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap` — Passed: every capped tool has the arguments and output field to read past the cap.
- test — `crates/tn-ckan-server/src/places.rs::a_long_listing_pages_through_without_overlap` — Passed: following next_offset yields each item once on a stable portal.
- test — `crates/tn-ins-client/src/observations.rs::an_offset_past_the_end_is_refused` — Passed: INS observations refuse an offset past the end.
- code — `crates/tn-html-crawl/src/environnement_server.rs:546-583` — Environment fetch calls the read tool with default limit and renders the first page only, dropping next_offset.
- code — `crates/tn-ckan-server/src/rows.rs:396-497` — read_tabular_resource skips offset rows without check_offset: an offset past the end returns an empty page, not PastTheEnd.
- code — `crates/tn-html-crawl/src/environnement_server.rs:411-458` — read_environment_inventory skips/takes rows with no past-the-end check and no window-truncation caveat; next_offset is the only continuation signal.
- absence — `grep -rniE "cursor|continuation|resume|result_id" crates servers --include=*.rs` — Only unrelated hits: io/byte Cursor types, panic resume_unwind in tn-cache, the rmcp list cursor comment in surface.rs:75, and the word resume in agri.rs offset arithmetic; no continuation token or resumable retrieval exists.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item: each page re-reads the portal; proposal to cache the built listing for a few minutes keyed without offset and limit.

**Assessment.**

Offset paging is simple and works on a stable portal, with an honest warning when the listing shifted. Weak points: pages are not repeatable under portal change or when a resource fails between calls; each page repeats the whole upstream read (cost owned by category 12, tracked in #93); offset-past-the-end semantics differ (error versus empty page), and the Environment `fetch` has no continuation signal at all, so a deep-research client silently sees 50 rows. Resumable retrieval and references to previously computed results do not exist, which Q076/Q078 decide.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) fix the two inconsistencies now (single past-the-end rule; fetch continuation signal); (2) write the paging contract into COMPATIBILITY.md; (3) decide, with the Resources/handles ADR, whether to add an opaque continuation token bound to a short-lived snapshot (also solves #93's re-read). Alternatives: keep offset paging and document its repeatability limit. Trade-off: a snapshot adds memory and lifetime rules to a stateless server.

**Validation.** Tests: offset-past-the-end behaves identically on every paged tool; Environment fetch signals more data; if tokens are adopted, a test that a token returns the same page twice and expires with a defined error.

**Related questions.** [Q076](#q076), [Q078](#q078), [Q081](#q081), [Q229](12-performance-architecture.md#q229), [Q075](#q075)

**GitHub work.**

- [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q081"></a>

### Q081 — How will the system distinguish complete results, partial results, sampled results, truncated results, and approximate results?

| Field | Value |
|---|---|
| Subcategory | 7.2 Result shape and retrieval model |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Truncation and partial coverage are signalled with caveats, but no document defines the five states and there is no sampled or approximate state; several tools omit data without any signal. Traced in code; the vocabulary is a contract decision.

**Current state (fact).**

The only completeness vocabulary is the six caveats: `truncated` (returned and limit), `partial_coverage` (free-text detail), `stale` (age), `uncertain_header`, `plaintext_transport`, `portal_sourced_text` (`crates/tn-mcp-common/src/envelope.rs:23-78`). `truncated` is attached only when rows were actually dropped, and an exactly-full window claims nothing (`envelope.rs:185-194`; PDF page cap and row caps tested: `the_truncation_caveat_names_the_cap_that_was_applied`, `row_caps_truncate_and_say_so`). `partial_coverage` carries all other incompleteness, including events that are not coverage such as a clamped limit (`crates/tn-mcp-common/src/instrument.rs:578-585`) and the portal list degrading (`crates/tn-ckan-server/src/server.rs:650-742`, test `list_portals_reports_downed_portals_as_partial_coverage`). A complete result has no marker: absence of caveats is the only signal. There is no sampled or approximate state in code (a grep finds only unrelated hits; the only 'sampled' type is a compiled-in measurement of portal DataStore coverage, `crates/tn-ckan-server/src/profile.rs:117-130`). Counts help when present: `total_matched`, `total_rows_parsed`, `total_pages`. Known silent partials: deep `search` omits failed portals and truncates to 10 per portal with no total (`crates/tn-ckan-server/src/server.rs:1161-1202`), a multi-indicator INS answer omits an indicator with no data without a caveat (`crates/tn-ins-client/src/server.rs:901-934`), and Environment `fetch` returns only the first 50-row window without a truncation signal (`crates/tn-html-crawl/src/environnement_server.rs:546-583`).

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:23-78` — The full caveat vocabulary: no sampled, approximate or complete state.
- code — `crates/tn-mcp-common/src/envelope.rs:185-194` — truncate() adds a caveat only when something was dropped.
- test — `crates/tn-tabular/src/mcp.rs::the_truncation_caveat_names_the_cap_that_was_applied` — Passed: a truncated table or PDF names the cap that applied.
- test — `crates/tn-ckan-server/src/server.rs::list_portals_reports_downed_portals_as_partial_coverage` — Passed: unavailable portals are listed with a partial_coverage caveat.
- code — `crates/tn-ckan-server/src/server.rs:1161-1202` — Deep search keeps the portals that answered and returns an empty list without caveat if all fail; SearchHits has no caveat field.
- code — `crates/tn-ins-client/src/server.rs:901-934` — Empty-result diagnosis runs only when the whole series is empty; a missing indicator among several is silent.
- code — `crates/tn-mcp-common/src/instrument.rs:578-585` — A clamped limit is reported as partial_coverage, overloading the tag.
- absence — `grep -rniE "approximate|sampled|estimat" crates/tn-mcp-common/src crates/tn-ckan-server/src/server.rs crates/tn-ins-client/src/server.rs` — No sampled or approximate marker exists in the response vocabulary (hits are byte-size estimates and portal-coverage measurements).

**Assessment.**

Truncation is handled well and tested; honest windows prevent false truncation claims. The vocabulary is too small to tell the reader what kind of incompleteness applies: `partial_coverage` is a free-text catch-all (clients cannot branch on it), a complete answer is indistinguishable from an answer from a tool that never reports omissions, and the three silent cases above make 'no caveat' unsafe to read as 'complete'. Sampled/approximate are not produced today (INS and CKAN values are passed through as published), so those states are future needs; the stale-cache and fresh-cache labelling gap is category 5/12 territory (Q056).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define the states (complete, partial with reason code, truncated, plus reserved sampled/approximate) in COMPATIBILITY.md; give `partial_coverage` a machine-readable reason (for example source_failed, clamped, filtered, capped) and an explicit per-answer completeness field; close the three silent cases (see the omission gap). Trade-off: adding fields is a minor bump under the semver table; changing tags is breaking.

**Validation.** Schema golden shows the new field/reason; tests that each silent-case scenario now produces a caveat; a conformance check that every tool that can omit data has a path to a partial_coverage reason.

**Related questions.** [Q079](#q079), [Q080](#q080), [Q082](#q082), [Q085](#q085), [Q086](#q086), [Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q229](12-performance-architecture.md#q229)

**GitHub work.**

- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q082"></a>

### Q082 — How much context should be returned with a result to make it interpretable without forcing clients to retrieve excessive metadata or repeat queries?

| Field | Value |
|---|---|
| Subcategory | 7.2 Result shape and retrieval model |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Per-answer context (provenance, caveats, units, attribution) is implemented, but no document decides how much context is enough, and some answers lack context (search hits, cached-age). Code-traced; the balance is a product and context-cost trade-off.

**Current state (fact).**

Every enveloped answer carries portal, redacted source URL, `retrieved_at` and caveats; stale cache answers are dated from the fetch and carry the age (`crates/tn-mcp-common/src/envelope.rs:383-406`, test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer`). Content-specific context is added where measured necessary: INS indicators return unit, sources and methodology and a note explaining empty results (`crates/tn-ins-client/src/server.rs:912-934`), table reads state `header_confidence` and the sheets available (`crates/tn-ckan-server/src/rows.rs:161-192`), national-catalogue copies carry a harvest caveat naming the original publisher (`crates/tn-ckan-server/src/catalog.rs:990-1161`). Server instructions give the corpus facts once so they need not be repeated in results (`crates/tn-ckan-server/src/server.rs:24-44`; test `every_server_explains_its_corpus_before_the_first_call`). Gaps: deep-research `search` hits carry only id, title, snippet, url (`crates/tn-mcp-common/src/discovery.rs:52-80`); a fresh cache hit up to 12 to 24 hours old is stamped with the call time and no caveat marks its age (`crates/tn-mcp-common/src/envelope.rs:383-406`, `crates/tn-cache/src/entry.rs:46-51`; fresh lifetimes of 12 h for crawl indices and 24 h for parsed files and the INS catalogue in `crates/tn-cache/src/policy.rs:145-200`); no licence is returned in search results. Tool-list size is budgeted (55 KB for the bundled server, `docs/01-program/COMPATIBILITY.md:88-93`); the size of answers' context was not measured by this audit and no benchmark exists.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:383-406` — Stale answers are back-dated by cache age with a stale caveat; fresh hits (stale_age None) are treated as fetched now.
- code — `crates/tn-cache/src/entry.rs:46-51` — Fresh freshness variant returns no stale age, so a cached-but-fresh entry shows the call time.
- code — `crates/tn-cache/src/policy.rs:145-200` — Cache presets: parsed files 24 h fresh, INS catalogue 24 h, crawl index 12 h; within these windows a hit is Fresh and carries no age.
- test — `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` — Passed: stale values keep their fetch time.
- code — `crates/tn-ins-client/src/server.rs:912-934` — INS answers carry per-indicator attribution and unit with the figures.
- code — `crates/tn-ckan-server/src/catalog.rs:990-1161` — Harvest caveat names the original publisher host when a record is a harvested copy.
- code — `crates/tn-mcp-common/src/discovery.rs:52-80` — Deep-research search hits have no provenance time, licence or caveats.
- doc — `docs/01-program/COMPATIBILITY.md:88-93` — Output schemas are shapes; tool list size is held to a budget; context cost is managed at the schema level, not per answer.

**Assessment.**

The design gives a model the minimum it needs to cite and caveat an answer without a second call, and moves static facts into instructions. Weaknesses are specific: the `warnings` array repeats every caveat as a sentence (context cost, category 12), the fresh-cache stamping can make an old file look newly retrieved, and `search` hits cannot be cited with a date. Whether the licence or last-modified should be in every result is a product question that touches Q057 and Q056. No measurement of tokens per answer exists, so adequacy is judged by design, not data.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep provenance and caveats in every answer; surface cache age whenever data came from a cache entry (not only stale ones); give search hits a retrieved-at in `metadata` equivalent where the contract allows; and let category 12 measure answer size before trimming `warnings`. Alternatives: leave search hits bare and require `fetch` for provenance (documented). Trade-off: more fields cost context.

**Validation.** Tests: a cached-fresh answer exposes its age; search hits or the server instructions state that provenance comes from fetch; token-size measurement of representative answers recorded by category 12.

**Related questions.** [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q079](#q079), [Q226](12-performance-architecture.md#q226), [Q228](12-performance-architecture.md#q228), [Q081](#q081)

**GitHub work.**

- [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 7.3 Errors and partial failures

<a id="q083"></a>

### Q083 — What standardized error categories should cover invalid input, unsupported operations, unavailable datasets, stale data, source failures, computation failures, partial results, and internal errors?

| Field | Value |
|---|---|
| Subcategory | 7.3 Errors and partial failures |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The nine error kinds and their wire shape are stated as contract in COMPATIBILITY.md and as an invariant in ARCHITECTURE.md, and tested; implementation is partial because stale data, partial results, deadline overrun and computation failures have no category of their own.

**Current state (fact).**

Nine kinds exist: `unknown_tool` and `internal` (JSON-RPC protocol errors) and `invalid_arguments`, `portal_unavailable`, `not_found`, `unsupported_resource`, `host_not_allowed`, `budget_exceeded`, `upstream_rejected` (tool results with `isError: true`) (`crates/tn-mcp-common/src/error.rs:66-98`). Only `portal_unavailable` is retryable by default (`error.rs:115`, test `only_transport_flakiness_is_advertised_as_retryable`), plus one explicit override when no parsing slot is free (`error.rs:168-186`). The wire shape `{error, message, retryable, suggestion?}`, mirrored under `_meta` key `tn-gov-data/error` with no `structuredContent`, is documented as part of the contract, and a new tag is a minor bump (`docs/01-program/COMPATIBILITY.md:95-135`; test `a_tool_error_carries_no_structured_content`). Mapping: invalid input is `invalid_arguments` (tested: `a_negative_offset_is_refused_rather_than_clamped`, `rmcps_refusal_of_unreadable_arguments_arrives_in_the_family_shape`); unsupported operations and unreadable files `unsupported_resource` (`crates/tn-tabular/src/mcp.rs:44-62`); unavailable datasets `not_found`; source failures `portal_unavailable` or `upstream_rejected`, with a changed page shape marked non-retryable (`crates/tn-html-crawl/src/environnement_server.rs::a_shape_change_reaches_the_model_and_is_not_retryable`); size limits `budget_exceeded`. Not represented: stale data is a success with a `stale` caveat, partial results are successes with `partial_coverage`, and a tool deadline overrun is reported as `portal_unavailable` even when the tool and not the portal was slow (`crates/tn-mcp-common/src/instrument.rs:639-652`). No server-side computation exists, so no computation-failure category is needed today; a parser panic or timeout becomes `unsupported_resource` or `budget_exceeded` (`crates/tn-mcp-common/src/blocking.rs:100-150`).

**Evidence.**

- code — `crates/tn-mcp-common/src/error.rs:66-98` — The ToolErrorKind enum: nine kinds, two protocol and seven tool errors.
- code — `crates/tn-mcp-common/src/error.rs:240-281` — into_tool_response builds the payload and decides tool result versus JSON-RPC error.
- doc — `docs/01-program/COMPATIBILITY.md:95-135` — States the error payload, that tags are part of the contract, that invalid arguments are tool errors and that errors carry no structuredContent.
- doc — `docs/01-program/ARCHITECTURE.md:35` — Invariant table: one error taxonomy, ToolErrorKind in tn-mcp-common, nine kinds each with a retryability answer.
- test — `crates/tn-mcp-common/src/error.rs::only_transport_flakiness_is_advertised_as_retryable` — Passed: retryable defaults to portal_unavailable only.
- test — `tests/conformance/tests/instrumentation.rs::a_negative_offset_is_refused_rather_than_clamped` — Passed: invalid input becomes an invalid_arguments tool error.
- test — `crates/tn-http/src/mcp.rs::flaky_portals_become_readable_retryable_tool_errors` — Passed: transport and 5xx failures map to retryable portal_unavailable.
- code — `crates/tn-mcp-common/src/instrument.rs:639-652` — A call past the 600 s deadline is answered as portal_unavailable regardless of cause.
- code — `crates/tn-mcp-common/src/blocking.rs:100-150` — Parse slot starvation, parse timeout and parser panic map to budget_exceeded or unsupported_resource.

**Assessment.**

The taxonomy is small, stable, documented and well tested, and the retryable flag is conservative. Gaps in coverage relative to the question: no category separates 'the portal is slow' from 'this server hit its own deadline' (both look like an outage: `too_slow` blames a slow portal, instrument.rs:639-652), stale-but-served and partial answers are only visible as caveats on successes (a deliberate choice, but undocumented as a rule), and there is no distinct category for rate limiting by this server's own limiter (inference from code: deep search calls `went_unanswered` for any portal that exceeded the search budget, crates/tn-ckan-server/src/server.rs:1161-1172, and that budget includes time queued behind this process's own rate limiter, so a healthy but queued portal can be counted as silent). Adding kinds is a minor bump, so the extension cost is low.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the nine kinds; decide whether to add `deadline_exceeded` (retryable, not blamed on the portal) and to document that stale and partial outcomes are successes with caveats by rule (Q081/Q086). Do not add a computation-failure kind until a tool computes something. Trade-off: each new tag is a client-visible contract and needs the minor-bump process.

**Validation.** Taxonomy table in COMPATIBILITY.md lists each outcome (invalid, unsupported, unavailable, stale, source failure, computation, partial, internal) and its channel; a test per added kind.

**Related questions.** [Q084](#q084), [Q085](#q085), [Q086](#q086), [Q081](#q081), [Q018](02-capability-architecture-and-mcp-surface.md#q018), [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q088](08-mcp-protocol-client-interoperability-and-developer-experience.md#q088)

**GitHub work.**

- [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q084"></a>

### Q084 — What information should errors and warnings expose to help clients recover without revealing implementation details or sensitive information?

| Field | Value |
|---|---|
| Subcategory | 7.3 Errors and partial failures |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Documents state the error payload and that messages are cleaned and panics hidden, and tests prove it. Partial because recovery hints are free text only and some details (message truncation, rmcp wording) are not controlled.

**Current state (fact).**

An error exposes `error` (kind tag), `message`, `retryable` and an optional `suggestion` (`crates/tn-mcp-common/src/error.rs:240-281`). Messages and suggestions are passed through the sanitiser once for every failure and capped at 4,000 characters, so portal-quoted text cannot smuggle hidden characters (`error.rs:240-262`, documented at `docs/01-program/SECURITY-MODEL.md:25`; behavioural tests `tests/conformance/tests/sanitisation_behaviour.rs` run every tool against a hostile upstream). A panic message is logged and not sent: the caller is told the tool failed and that it is a server bug (`crates/tn-mcp-common/src/instrument.rs:662-679`; test `a_panicking_tool_is_answered_and_counted`). Remote-mode authentication failures are refused before the tool surface, a wrong token exactly like a missing one (tests `an_unauthenticated_request_never_reaches_the_tool_surface`, `a_wrong_token_is_refused_exactly_like_a_missing_one`). Recovery guidance is written per site as a `suggestion` sentence: for example 'try portal `data-gov-tn`, which harvests the same datasets' (`crates/tn-ckan-server/src/registry.rs:1025`), narrow the request when the 1 MiB budget is exceeded (`instrument.rs:725-738`), the candidate station names for an ambiguous name, and the accepted arguments for an undeclared one. A suggestion is omitted rather than invented when none applies (`error.rs` test `a_failure_without_a_suggestion_does_not_invent_one`). Portal hosts, attempt counts and some wording from rmcp's argument errors do appear in messages; these are not secrets. Limits: truncation at 4,000 characters has no marker (`Budget::sanitize_text` stops at `max_text_chars` and only returns a changed flag, which `into_tool_response` discards: `crates/tn-mcp-security/src/budget.rs:144-163`, `error.rs:246`), and the recoverable alternatives (which portal, retry delay) are only in prose, not fields.

**Evidence.**

- code — `crates/tn-mcp-common/src/error.rs:240-281` — Payload fields; message and suggestion cleaned once for every failure.
- doc — `docs/01-program/SECURITY-MODEL.md:25` — States every tool error message and suggestion is cleaned once in ToolFailure::into_tool_response and enforced by the behavioural test.
- code — `crates/tn-mcp-security/src/budget.rs:144-163` — sanitize_text cuts at max_text_chars (4,000 by default) and appends no marker; into_tool_response keeps only the text, so a capped error message is cut silently.
- doc — `docs/01-program/COMPATIBILITY.md:95-135` — States the error payload shape and that the remedy is carried with the error.
- code — `crates/tn-mcp-common/src/instrument.rs:662-679` — panicked(): the panic payload is logged, never returned; the caller gets a generic internal error.
- test — `tests/conformance/tests/instrumentation.rs::a_panicking_tool_is_answered_and_counted` — Passed: a panic is answered as an internal error and counted.
- test — `tests/conformance/tests/instrumentation.rs::a_failed_call_is_logged_with_its_kind_and_reason` — Passed: the reason stays in the server log with the kind.
- code — `crates/tn-ckan-server/src/registry.rs:1025-1038` — Suggestions name a reachable sibling portal only when one is reachable.
- test — `crates/tn-ckan-server/src/server.rs::a_shortcut_over_a_down_portal_says_there_is_no_fallback` — Passed: when no sibling exists the suggestion says so instead of inventing one.
- test — `crates/tn-mcp-remote/tests/edge.rs::a_wrong_token_is_refused_exactly_like_a_missing_one` — Passed: a wrong bearer token gets the same refusal as a missing one, so the edge does not reveal which check failed.

**Assessment.**

Information content is well judged for a model to recover (kind, retryability, a concrete next step) and there is a conscious split between what the caller reads and what is only logged. Risks: the free-text suggestion cannot be acted on by code (no alternative-portal or retry-after field), truncation at 4,000 characters is silent, and the deadline message states a portal is slow when it may not be. Sensitive-information exposure is low in this read-only, single-token design (no per-user data); category 11 owns the security view. Warnings follow the same rule through `ResultEnvelope::with_caveat` sanitisation.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the free-text suggestion and add optional machine-readable fields in `_meta` (alternative portals, retry hint in seconds when the portal sent `Retry-After`) and a truncation marker on capped messages. Alternatives: leave as is (already adequate for LLM clients). Trade-off: new fields are minor bumps and increase context slightly.

**Validation.** Tests that a down-portal error exposes the alternative portal ids in a field, that Retry-After propagates, and that a capped message ends with a visible marker.

**Related questions.** [Q083](#q083), [Q085](#q085), [Q086](#q086), [Q140](11-security-architecture.md#q140), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)

**GitHub work.**

- [#155](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/155) Tool errors carry machine-readable recovery fields and truncated error messages end with a marker — Engineering P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q085"></a>

### Q085 — When multiple sources contribute to one result, how will the MCP represent source-specific failures, conflicting values, and incomplete coverage?

| Field | Value |
|---|---|
| Subcategory | 7.3 Errors and partial failures |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines multi-source failure, conflict or coverage reporting. Individual tools report them in different ways, some not at all; verified by tracing each multi-source tool.

**Current state (fact).**

Only four tools combine several sources, and each handles it differently. `list_portals` never fails: unavailable or refused portals are listed with reasons and a `partial_coverage` caveat (`crates/tn-ckan-server/src/server.rs:650-742`, test `list_portals_reports_downed_portals_as_partial_coverage`). Deep `search` asks all portals at once with a per-portal budget, drops the ones that failed or timed out, logs at info level only, and returns an empty successful list if all fail; the result type has no caveat field (`server.rs:1139-1202`, `crates/tn-mcp-common/src/discovery.rs:76-80`; test `search_asks_every_portal_at_once_and_keeps_the_ones_that_answer`). `list_climate_stations` lists a station whose request failed with empty measurements and names it in a caveat, discarding the error cause (`crates/tn-ckan-server/src/climate.rs:532-552`). `get_administrative_divisions` is the only tool that keeps conflicting values: it carries the slug that stated each figure, lists every disagreement between the two delegation datasets rather than averaging, and names a source that did not answer (`crates/tn-html-crawl/src/divisions.rs:130-139`, `:208-222`; test `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates`); if a source that did answer changes shape the whole call fails (`divisions.rs:276-298`). The catalogue records harvested copies and names the original publisher (`crates/tn-ckan-server/src/catalog.rs:990-1161`). In `get_ins_observations` with several indicators, one that produced no series is absent without a caveat (`crates/tn-ins-client/src/server.rs:901-934`). No generic per-source status structure exists.

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:1139-1202` — Deep search: failed portals only logged, all-fail gives an empty success.
- code — `crates/tn-mcp-common/src/discovery.rs:76-80` — SearchHits has only a results array: no place to say a portal was missed.
- test — `crates/tn-ckan-server/src/server.rs::search_asks_every_portal_at_once_and_keeps_the_ones_that_answer` — Passed: search keeps the portals that answered.
- test — `crates/tn-ckan-server/src/server.rs::list_portals_reports_downed_portals_as_partial_coverage` — Passed: list_portals names down portals with a caveat.
- code — `crates/tn-ckan-server/src/climate.rs:532-552` — A station whose request failed is listed with empty measurements and named in a caveat.
- code — `crates/tn-html-crawl/src/divisions.rs:130-139` — Disagreement keeps each source slug with its figure.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: known conflicting counts are enumerated, not resolved.
- code — `crates/tn-ins-client/src/server.rs:901-934` — An indicator that returned nothing among several is silent.

**Assessment.**

The best examples (list_portals, divisions) follow the principle 'name the hole, keep both figures', but the pattern is hand-built per tool, and the deep-research `search` (the cross-portal entry point for clients limited to search/fetch) hides which portals failed. A model cannot tell 'no dataset exists' from 'one portal timed out'. Cross-source conflict handling exists for one dataset family only; the national catalogue and a sector portal can hold different versions of the same dataset (harvest caveat says so but does not compare). Inference: as soon as a third multi-source tool is added without a shared structure, the inconsistency grows.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a shared per-source status block (source, state answered/failed/timed_out/skipped, reason code) to the envelope for tools that combine sources, with `partial_coverage` carrying a pointer to it, and extend `SearchHits` or return a tool error when all sources fail. Keep the divisions 'both figures with provenance' rule as the model for conflicts. Alternatives: caveat sentences only (what exists). Depends on the completeness vocabulary (GB).

**Validation.** Tests: with one portal scripted down, search output names it; with all down it errors; a multi-indicator INS answer with one empty indicator names it; each combining tool exposes per-source status in its schema.

**Related questions.** [Q081](#q081), [Q083](#q083), [Q086](#q086), [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052), [Q074](#q074)

**GitHub work.**

- [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) Multi-indicator INS answers name every requested indicator that returned no series — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q086"></a>

### Q086 — Under what conditions should the MCP return partial results, retry, use a documented fallback, or fail the operation entirely?

| Field | Value |
|---|---|
| Subcategory | 7.3 Errors and partial failures |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CONFLICTING` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document states a single policy for partial, retry, fallback or fail; the only written rule is the cache one (docs/06-runbooks/cache-refresh.md:8-9: a stale but complete cache may be served, a partial cache never presented as complete), which covers one fallback and not the rest. Retries and stale-cache fallback are implemented and tested, but README and ARCHITECTURE promise answering from a sibling portal while the code only suggests one in an error message, so docs and code disagree.

**Current state (fact).**

Retry: the HTTP client retries transient failures (transport errors, 5xx, rate limiting) with exponential backoff and full jitter, five attempts by default over roughly eight seconds, and eight attempts with a 20 s ceiling for the one host with measured correlated bursts (registre.data.gov.tn, which the code comment says nothing in the workspace fetches); `Retry-After` is honoured up to 30 s; non-transient failures are not retried (`crates/tn-http/src/retry.rs:30-80`, `crates/tn-http/src/client.rs:446-452`, test `default_allows_four_retries_after_the_first_attempt`). The rate limiter applies to every attempt. POST requests (INS XML) go through the same loop. After retries fail the tool fails with `portal_unavailable` marked retryable, and the model decides whether to retry or change portal. Documented fallback: only the cache: a stale but complete value is served when a refresh fails, dated from the original fetch, with a `stale` caveat; partial values are never stored (`crates/tn-cache/src/cache.rs:21-34`, tests `a_stale_but_complete_value_is_served_when_a_refresh_fails` and `there_is_no_way_to_publish_a_partial_value`, passed). Partial results are returned only in the four tool-specific cases listed under Q085 plus `get_resource_schema`, which turns a failed `datastore_search` into an empty field list with a caveat (`crates/tn-ckan-server/src/server.rs:1013-1047`). Fail entirely: every other failure, plus the 600 s deadline and oversize results (refused, not cut). Cross-portal fallback is not automatic: a shortcut over a down portal returns an error whose suggestion names `data-gov-tn` or says there is no other portal (`crates/tn-ckan-server/src/registry.rs:1025-1038`, test `a_shortcut_over_a_down_portal_says_there_is_no_fallback`); yet `README.md:235-238` says the bundled server 'can often answer from a sibling', `README.md:811` says `search_tunisian_open_data` knows 'portal fallback', and `docs/01-program/ARCHITECTURE.md:83-85` says one process 'is what lets it answer from a sibling'.

**Evidence.**

- code — `crates/tn-http/src/retry.rs:30-80` — Default policy: five attempts, 250 ms to 8 s backoff, 30 s Retry-After cap; registre host gets eight attempts with a 20 s ceiling.
- code — `crates/tn-http/src/client.rs:395-460` — Retry loop: transient errors only, rate limit before every attempt, observer told of each retry.
- test — `crates/tn-http/src/retry.rs::default_allows_four_retries_after_the_first_attempt` — Passed: the default allows four retries after the first attempt.
- test — `crates/tn-cache/tests/cache.rs::a_stale_but_complete_value_is_served_when_a_refresh_fails` — Passed: stale-on-failure fallback is served.
- test — `crates/tn-cache/tests/cache.rs::there_is_no_way_to_publish_a_partial_value` — Passed: the cache API cannot store a partial value.
- doc — `docs/06-runbooks/cache-refresh.md:8-9` — States the cache rule: a stale but complete cache may be served during refresh; a partial cache must never be presented as complete. The only written fallback rule.
- code — `crates/tn-ckan-server/src/registry.rs:1025-1038` — Cross-portal fallback is a suggestion in an error message only.
- test — `crates/tn-ckan-server/src/server.rs::a_shortcut_over_a_down_portal_says_there_is_no_fallback` — Passed: with no sibling the error says so; no automatic fallback happens.
- doc — `README.md:235-238` — Claims the bundled server can often answer from a sibling when a portal is down.
- doc — `README.md:809-812` — Says search_tunisian_open_data knows portal fallback; no fallback logic exists in the CKAN server code.
- doc — `docs/01-program/ARCHITECTURE.md:83-85` — Says one process is what lets it answer from a sibling when one portal is down.
- code — `crates/tn-ckan-server/src/server.rs:1013-1047` — get_resource_schema degrades a failed datastore_search to an empty schema with a caveat.
- absence — `grep -rniE "fallback|sibling" crates/tn-ckan-server/src/*.rs` — Hits are column-name fallbacks (columns.rs, places.rs), comments and test names; no code substitutes another portal when one is down. Cross-portal recovery exists only as the suggestion text in registry.rs:1020-1040.

**Assessment.**

Retries are measured-based and bounded, and the cache fallback is well designed (complete values only, dated honestly). What is missing is the explicit rule that ties them together: when is a partial answer acceptable (list_portals yes, search silently yes, get_administrative_divisions only if one of four fails and the shape holds, but a changed shape in an answering source fails everything), and which failures the server should recover from versus hand to the model. Docs overstate fallback: the model, not the server, switches portals, so a reader may expect behaviour that does not exist (a grep for fallback/sibling in crates/tn-ckan-server/src finds no automatic portal substitution). Another risk: retry waits of several sequential upstream requests inside one call count against the 600 s deadline and the client's own timeout (progress notifications partly address this).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write a failure-semantics policy in COMPATIBILITY.md: retry only transient transport failures inside the HTTP client; serve complete stale cache with a caveat; return partial results only when per-source status is named (see Q085) and at least one source answered; otherwise fail with a retryable or non-retryable tool error; no automatic cross-portal fallback unless an ADR approves it (it would blur provenance and conflict with the 'one portal, named' rule). Correct README and ARCHITECTURE wording to 'the model is told which sibling to try'. Trade-off: automatic fallback improves answer rate but must surface the substituted source.

**Validation.** Policy section merged and linked from tool docs; doc statements reconciled with `a_shortcut_over_a_down_portal_says_there_is_no_fallback`; per-tool test table of partial/fail behaviour.

**Related questions.** [Q081](#q081), [Q083](#q083), [Q084](#q084), [Q085](#q085), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q029](03-source-integration-and-data-acquisition.md#q029), [Q028](03-source-integration-and-data-acquisition.md#q028)

**GitHub work.**

- [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q074](#q074), [Q075](#q075), [Q077](#q077) |
| [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results | Decision | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q076](#q076), [Q078](#q078), [Q079](#q079), [Q080](#q080), [Q081](#q081), [Q083](#q083) |
| [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q080](#q080) |
| [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q081](#q081), [Q086](#q086) |
| [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q081](#q081), [Q086](#q086) |
| [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q082](#q082) |
| [#155](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/155) Tool errors carry machine-readable recovery fields and truncated error messages end with a marker | Engineering | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q084](#q084) |
| [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) Multi-indicator INS answers name every requested indicator that returned no series | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q085](#q085) |
| [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected | Documentation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q086](#q086) |
| [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested | Engineering | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q086](#q086) |
