# ADR-0006: Result paging, continuation, completeness and failure semantics

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | [Q019](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q019), [Q020](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q020), [Q076](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q076), [Q078](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q078), [Q079](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q079), [Q080](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q080), [Q081](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q081), [Q083](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q083), [Q084](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q084), [Q085](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q085), [Q086](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q225](../audit-2026-12/12-performance-architecture.md#q225), [Q226](../audit-2026-12/12-performance-architecture.md#q226), [Q228](../audit-2026-12/12-performance-architecture.md#q228), [Q229](../audit-2026-12/12-performance-architecture.md#q229) |
| Decision issue | [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results |

## Context and problem

Results are inline and stateless. Every structured result uses the shared envelope, and a conformance test enforces it for every tool except the generic `search` and `fetch` pair (`tests/conformance/tests/protocol.rs::every_result_is_wrapped_in_the_family_envelope`; [Q079](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q079)). There is no result identifier, snapshot, continuation token or MCP Resource. Paging is by offset, with `next_offset` or `next_page` returned only when more remains (`crates/tn-mcp-common/src/window.rs:183-186`; limits are clamped by `crates/tn-mcp-common/src/window.rs:44-75`), and a passing conformance test proves every capped tool can be read past its cap (`tests/conformance/tests/paging.rs::every_capped_tool_can_read_past_its_cap`). Each page re-reads the portal ([Q080](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q080)). An oversize result is refused at 1 MiB rather than cut (`crates/tn-mcp-common/src/instrument.rs:688-738`).

Completeness is expressed by caveat tags, among them `truncated` and the free-text `partial_coverage` (`crates/tn-mcp-common/src/envelope.rs:16-79`). A complete answer carries no marker ([Q081](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q081)). Failures use a small set of error kinds, of which only `portal_unavailable` is retryable by default (`crates/tn-mcp-common/src/error.rs:66-98`, `crates/tn-mcp-common/src/error.rs:115-117`), and a deadline overrun is reported as `portal_unavailable` (`crates/tn-mcp-common/src/instrument.rs:639-652`; [Q083](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q083)). The HTTP client retries transient failures; the only fallback is the cache, which serves a complete stale value with a caveat and never stores a partial one (`crates/tn-cache/src/cache.rs:21-34`). There is no automatic switch between portals: an error only suggests another (`crates/tn-ckan-server/src/registry.rs:1025-1038`; [Q086](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q086)).

The four tools that combine sources each behave differently ([Q085](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q085)):

- `list_portals` lists unavailable portals with a `partial_coverage` caveat and never fails.
- The deep-research `search` queries all portals at once, drops those that failed, and returns an empty successful list if all fail ([CR-005](../audit-2026-12/code-review.md#cr-005)).
- `get_administrative_divisions` keeps both figures where datasets disagree, and fails if a source changes shape.
- A multi-indicator statistics answer omits an indicator with no series without a caveat ([CR-039](../audit-2026-12/code-review.md#cr-039)).

Paging is also inconsistent: an offset past the end is refused by some tools and gives an empty page in others ([CR-110](../audit-2026-12/code-review.md#cr-110)), and the Environment `fetch` returns 50 rows with no continuation signal ([CR-031](../audit-2026-12/code-review.md#cr-031)). Documents say the bundle can answer from a sibling portal (`README.md:235-238`, `docs/01-program/ARCHITECTURE.md:83-85`), while the code only suggests one ([CR-068](../audit-2026-12/code-review.md#cr-068)).

The problem: "no caveat" cannot be read as "complete", and no written contract says when the server returns partial results, fails, retries or falls back ([R-02](../audit-2026-12/architecture-risk-register.md#r-02)).

## Decision drivers

- An AI client must never present an omission as a complete answer.
- Repeatable paging without new server state where possible.
- One vocabulary for totals, continuation and completeness across server families.
- Context cost: results are read by models with limited context; item 15 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) asks what per-call response size results should target.

## Constraints and requirements

- Under `docs/01-program/COMPATIBILITY.md:149-185`, new output fields and caveat tags are minor changes; removing or renaming a tag is major.
- The envelope, dispatch and search code is copied across four server families ([TD-022](../audit-2026-12/tech-debt-register.md#td-022)); a contract change must land in all of them and be tested per family.
- The deadline a client can rely on is decided in [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md); this record uses it but does not set it.
- MCP Resources do not exist; adding them is a feature decision in [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).

## Options considered

**Completeness contract ([Q079](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q079), [Q081](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q081)).**

- Option C1: one completeness vocabulary: complete, partial with a machine-readable reason, truncated, and reserved values for sampled and approximate; one shape for totals and continuation; a shared per-source status block for any tool that combines sources. Proposed in the records.
- Option C2: keep caveats only and add the missing ones. Cheaper; leaves "complete" unmarked.

**Partial-failure rule ([Q085](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q085), [Q086](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q086)).**

- Option F1: retry only transient transport failures; serve a complete stale cached value with a caveat; return a partial result only with a named per-source status; fail when no source answered; no automatic portal fallback unless a decision record accepts its provenance cost. Proposed.
- Option F2: automatic fallback to the national catalogue's harvested copy. Gains availability; risks presenting a harvested copy as the sector portal's answer. Not proposed without an approved record.

**Continuation ([Q076](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q076), [Q078](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q078), [Q080](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q080)).**

- Option P1: keep stateless offset paging, fix its two inconsistencies, and document the shift risk on changing sources. Proposed now.
- Option P2: continuation tokens tied to a server-held snapshot, or result handles exposed as MCP Resources. Gains repeatable paging; adds server state, expiry and the state-handle hijacking concerns listed in the MCP security best-practices guidance (<https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices>). Left for a joint decision with [ADR-0010](ADR-0010-caching-persistence-and-history.md) and [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).

**Error taxonomy ([Q083](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q083), [Q084](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q084)).**

- Add a distinct deadline kind and machine-readable recovery fields, or keep today's kinds. The records propose a `deadline_exceeded` kind and a truncation marker on cut error messages.

**Response size and delivery ([Q225](../audit-2026-12/12-performance-architecture.md#q225), [Q226](../audit-2026-12/12-performance-architecture.md#q226), [Q228](../audit-2026-12/12-performance-architecture.md#q228)).**

- Option S1: per-tool token budgets from measured sizes, with the duplicated `warnings` kept until a client test shows it can be slimmed. Proposed.
- Option S2: slim the envelope now. Not proposed before measurement: the duplication is deliberate so models read caveats.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Technical Lead, with the Product Owner deciding the delivery patterns and budgets:

1. Adopt option C1 as the completeness contract and option F1 as the failure-semantics policy, written into `docs/01-program/COMPATIBILITY.md` ([#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156)). Close the silent omissions first: report failed portals in deep search, make an all-portals-failed search an error, and name an absent statistics indicator ([#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150)).
2. Keep stateless offset paging (option P1) and fix the paging signals now ([#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154), [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154)); decide on result handles, Resources or snapshot-backed continuation tokens jointly with the feature decision in [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) ([#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120)).
3. Decide whether the error taxonomy gains kinds for deadline overrun, stale data and partial results ([#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120)), and add machine-readable recovery fields ([#155](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/155)).
4. The Product Owner decides the supported result-delivery patterns and a per-tool token budget, after measurement of sizes by envelope part ([#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121)).
5. Correct the README and architecture wording on portal fallback ([#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156)).

Rationale: the cache already embodies the right rule (complete-or-nothing, stale with a caveat), and the divisions tool shows the right conflict rule (name the hole, keep both figures). This record generalises those two existing behaviours rather than inventing new ones.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Completeness: Option C1, in its smallest form.** Every structured result carries a `completeness` field with one of `complete`, `partial` or `truncated`. The envelope code sets it from the caveats, so a tool cannot forget it: `partial` when a source or part of a source was missed (reasons `source_failed`, `source_timed_out`, `source_absent`, `filtered`, `window_not_reached`), `truncated` when the only gap is rows dropped by a cap or a clamped limit (reasons `capped`, `clamped`), `complete` otherwise. If both gaps exist the state is `partial` and the reasons list both. `sampled` and `approximate` are reserved names. No tool produces them today and no tool may invent another state.
2. **Reason codes.** The `partial_coverage` caveat gains a machine-readable `reason`: `source_failed`, `source_timed_out`, `source_absent`, `filtered`, `clamped`, `capped`, `window_not_reached`. The free-text `detail` stays. A `reason` is a single code per caveat; a result may carry several caveats. Both changes are additive, so minor under `docs/01-program/COMPATIBILITY.md`.
3. **Totals and continuation.** No existing field is renamed. `next_offset` (offset paging) and `next_page` (page paging) are the only continuation fields, present only when more remains. A new tool names its total `total_matched`. The per-tool names that exist today are listed in the contract reference (#215).
4. **Source status block: part of C1.** A tool that combines sources returns `source_status`, a list of `{source, status, reason?}` with status `answered`, `no_data`, `failed`, `timed_out` or `refused`. It applies to the generic `search`, `list_portals`, `get_administrative_divisions` and multi-indicator INS answers (`get_ins_observations`). An all-failed `search` becomes an error instead of an empty list; that is a behaviour change and goes in the changelog.
5. **Failure rule: Option F1.** The HTTP client retries transient transport failures only. A complete stale cached value is served with a `stale` caveat; a partial value is never cached. A partial answer is allowed only with `source_status` naming each missed source. When no source answered, the call fails with a retryable `portal_unavailable` naming each source; if every source refused the same argument, that argument error is returned. There is no automatic fallback to another portal: F2 is rejected. An error may suggest a sibling portal; the caller makes the call.
6. **Channel rule.** Stale and partial outcomes are successes carrying caveats. Failures are tool errors. A server-side computation failure has no kind because no tool computes anything.
7. **Continuation: Option P1.** Stateless offset paging stays. No result handles, Resources or continuation tokens in v1; Option P2 is not adopted. The paging rule: an offset at or past the end is refused with `invalid_arguments` through `check_offset` when the total is known (`crates/tn-mcp-common/src/window.rs:234`); when a source gives no total, the page is empty and carries no `next_offset`. The Environment `fetch` adds a `truncated` caveat when the workbook has more rows than it rendered, and names `read_environment_inventory` and the offset that reads the rest (it renders only the first window today: `crates/tn-html-crawl/src/environnement_server.rs:546-583`). `read_tabular_resource` applies the same past-the-end rule (`crates/tn-ckan-server/src/rows.rs:484-497` skips rows without it today). The shift risk between pages is documented.
8. **Error kinds.** Add `deadline_exceeded`, retryable false, not blamed on a portal, with advice to ask for less. No kind for rate-limit queueing: queueing in this process is not counted as a portal failure. Add optional `_meta` fields `alternative_portals` and `retry_after_seconds`, and end a message cut at the character budget with a visible marker.
9. **Delivery and size (#121 part).** Supported patterns: inline result, offset follow-up, and the generic `search` and `fetch` pair. No Resources. The duplicated `warnings` and the text mirror stay (Option S1) until a client test shows caveats survive without them. The 1 MiB refusal stays the only enforced bound.

**What stays open**

- Per-tool byte and token budgets. No response size was ever measured, and this record sets no figure. #121 stays open for them; the measurement is the new issue named there.
- Whether older clients accept an unknown error kind. This is untested; the new kind is released as a minor change and the test is part of its issue.
- Whether the extra fields change how deep-research clients read `search`; the `results` array is unchanged.

Status: ACCEPTED IN PART. Completeness, failure rule, paging and error kinds are decided; the per-tool response-size budgets stay open because no response size has ever been measured.

## Consequences and trade-offs

Positive:

- "Complete" becomes a positive statement a client can check.
- Combining tools report failures in one shape.
- Deadline overruns stop looking like portal outages.

Negative:

- An all-failed search becomes an error, which changes behaviour for clients that relied on an empty list (a behaviour change to classify under [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).
- Added status blocks increase response size.
- Stateless paging remains exposed to shifts when the source changes between pages; this is disclosed, not prevented.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (envelope, window, error, dispatch), `crates/tn-ckan-server` (`list_portals`, deep search, registry), `crates/tn-ins-client` (multi-indicator answers), `crates/tn-html-crawl` (divisions, Environment `fetch`, Interior paging).
- Contracts: caveat vocabulary, error kinds, paging fields, the search and fetch result shape.
- Data domains: all sources.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: snapshot-backed handles, if ever adopted, must not be treated as authentication and must be bound to the caller; that is why they are deferred.
- Compatibility: new fields and tags are minor; a changed failure behaviour for an existing call is a semantic change and needs the classification proposed in [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).
- Performance: retry and fan-out budgets derive from the deadline decision in [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
- Tunisia-specific: several portals were unreachable from the audit network, and the transport portal is tracked as unreachable in [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66); partial results are a normal condition for this product, not an edge case.

## Validation

- Tests with one and with all portals failing prove deep search reports the failures and errors when none answered.
- A conformance test proves every combining tool returns the per-source status block.
- A conformance test proves every tool returns a continuation signal when more data exists and applies one past-the-end rule.
- Measured response sizes per tool are recorded before budgets are set.

## Review this decision when

- A client needs repeatable paging over a source that changes between pages.
- MCP Resources or result handles are approved in [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).
- A source becomes reliable enough, or unreliable enough, that the no-automatic-fallback rule is challenged.
- Measured sizes show a tool regularly near the 1 MiB ceiling.

## Related work

- Gaps: [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#155](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/155), [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152), [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156), [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150), [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154), [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156).
- Risks: [R-02](../audit-2026-12/architecture-risk-register.md#r-02), [R-13](../audit-2026-12/architecture-risk-register.md#r-13).
- Code review and debt: [CR-005](../audit-2026-12/code-review.md#cr-005), [CR-039](../audit-2026-12/code-review.md#cr-039), [CR-031](../audit-2026-12/code-review.md#cr-031), [CR-110](../audit-2026-12/code-review.md#cr-110), [CR-068](../audit-2026-12/code-review.md#cr-068), [TD-022](../audit-2026-12/tech-debt-register.md#td-022).
- Existing issues: [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
