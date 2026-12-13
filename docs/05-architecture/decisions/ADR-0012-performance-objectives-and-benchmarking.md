# ADR-0012: Performance objectives and benchmarking

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Product Owner |
| Questions | [Q175](../audit-2026-12/12-performance-architecture.md#q175), [Q176](../audit-2026-12/12-performance-architecture.md#q176), [Q177](../audit-2026-12/12-performance-architecture.md#q177), [Q178](../audit-2026-12/12-performance-architecture.md#q178), [Q179](../audit-2026-12/12-performance-architecture.md#q179), [Q180](../audit-2026-12/12-performance-architecture.md#q180), [Q187](../audit-2026-12/12-performance-architecture.md#q187), [Q206](../audit-2026-12/12-performance-architecture.md#q206), [Q209](../audit-2026-12/12-performance-architecture.md#q209), [Q210](../audit-2026-12/12-performance-architecture.md#q210), [Q219](../audit-2026-12/12-performance-architecture.md#q219), [Q220](../audit-2026-12/12-performance-architecture.md#q220), [Q222](../audit-2026-12/12-performance-architecture.md#q222), [Q234](../audit-2026-12/12-performance-architecture.md#q234), [Q236](../audit-2026-12/12-performance-architecture.md#q236), [Q237](../audit-2026-12/12-performance-architecture.md#q237), [Q238](../audit-2026-12/12-performance-architecture.md#q238), [Q252](../audit-2026-12/12-performance-architecture.md#q252) |
| Decision issue | (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows) |

## Context and problem

Every figure in this section is a limit or a constant in code, not a measured result. Each tool call goes through one dispatch function (`crates/tn-mcp-common/src/instrument.rs:126`) that checks arguments and races the call against the client's cancellation and a 600-second tool deadline (`crates/tn-mcp-common/src/instrument.rs:139`). An oversize result is refused once its serialised size passes 1 MiB (`crates/tn-mcp-common/src/instrument.rs:688-738`). Portal requests go through per-host token buckets (5 requests per second with a burst of 10 by default, higher for the national catalogue and lower for the statistics portal), up to five attempts with jittered backoff, a 10-second connect timeout and a 60-second request timeout (180 seconds for the statistics portal) (`crates/tn-http/src/client.rs:114-117`, `crates/tn-http/src/rate.rs:189-191`, `crates/tn-http/src/rate.rs:241-244`, `crates/tn-http/src/retry.rs:42`); there is no total time bound over the retries ([Q206](../audit-2026-12/12-performance-architecture.md#q206), [Q210](../audit-2026-12/12-performance-architecture.md#q210); [CR-036](../audit-2026-12/code-review.md#cr-036)). Spreadsheet and PDF parsing runs behind two process-wide slots with 30-second limits (`crates/tn-mcp-common/src/blocking.rs:47-53`). The deep `search` asks every portal at once with a 20-second budget each (`crates/tn-ckan-server/src/server.rs:1469-1477`). Per-tool latency histograms with buckets from 10 ms to 30 s are kept in memory (`crates/tn-observability/src/metrics.rs:31`).

No benchmark target, load tool, regression baseline, workload definition or token budget exists; searches recorded in the answers for [Q187](../audit-2026-12/12-performance-architecture.md#q187), [Q235](../audit-2026-12/12-performance-architecture.md#q235) and [Q252](../audit-2026-12/12-performance-architecture.md#q252) found none. Load testing is excluded by a documented decision: "Load is not tested at all, and that is a decision rather than an omission", because there is no deployment to size against (`docs/01-program/TESTING-STRATEGY.md:17-21`; [Q236](../audit-2026-12/12-performance-architecture.md#q236)). That paragraph also cites per-client rate caps in remote mode that the code does not have ([ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md)). Item 15 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) asks what per-call deadline a client should be able to rely on and what response size results should target; it is unticked. Epic [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) plans an evaluation harness that has not started.

Verified weaknesses: worst-case latency exceeds typical client timeouts and, for the statistics portal, the 600-second deadline ([Q178](../audit-2026-12/12-performance-architecture.md#q178), [Q210](../audit-2026-12/12-performance-architecture.md#q210)); an uncached metadata request precedes every file read ([CR-023](../audit-2026-12/code-review.md#cr-023)); a stale value is served only after a refresh fails, so a degraded portal makes each post-expiry read wait the full retry window ([CR-014](../audit-2026-12/code-review.md#cr-014)); fan-out tools multiply upstream load for identical concurrent calls ([CR-018](../audit-2026-12/code-review.md#cr-018)).

The problem: without decided workload classes and objectives, measurements have nothing to be judged against, and without measurements the objectives would be invented numbers ([R-13](../audit-2026-12/architecture-risk-register.md#r-13)).

## Decision drivers

- Protect rate-sensitive portals first; the design already favours this over latency.
- Give clients a deadline they can rely on, so they can plan retries and present partial results.
- Never publish a throughput or latency figure that was not measured.
- Measure offline on recorded fixtures; the project's rules forbid loading the portals, and they were unreachable from the audit network.

## Constraints and requirements

- Infrastructure sizing and capacity planning are out of scope; objectives here are per call and per operation class, at application level.
- Benchmark corpora must be built from data whose licence permits the use ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Any change to the "no load testing" decision must keep its reasoning: no figure without a target.

## Options considered

**Order of work.**

- Option O1: decide workload classes and per-class objectives first, then measure. The answer records propose this. Gains: measurements have targets. Costs: first objectives are judgements, labelled as assumptions until measured.
- Option O2: measure first, derive objectives afterwards. Gains: avoids invented numbers. Costs: nothing to judge results against at first.
- The Product Owner chooses; the records lean to O1 with objectives explicitly marked as provisional.

**Deadline ([Q206](../audit-2026-12/12-performance-architecture.md#q206), [Q209](../audit-2026-12/12-performance-architecture.md#q209), [Q210](../audit-2026-12/12-performance-architecture.md#q210)).**

- Option D1: one per-call deadline clients can rely on, with retry, fan-out and partial-result budgets derived from it, and labelled partial or stale results when the budget is spent. Proposed.
- Option D2: independent timeouts per layer (current). Simple; worst case is unbounded in practice.

**Operation classes ([Q219](../audit-2026-12/12-performance-architecture.md#q219), [Q220](../audit-2026-12/12-performance-architecture.md#q220), [Q222](../audit-2026-12/12-performance-architecture.md#q222), [Q238](../audit-2026-12/12-performance-architecture.md#q238)).**

- Classify calls (for example interactive lookup, bulk read, background) with per-class guarantees and priority under overload; or state that no class has priority. The Product Owner decides.

**Application-level stress tests ([Q236](../audit-2026-12/12-performance-architecture.md#q236)).**

- Option S1: amend the "no load testing" decision to allow offline stress and soak tests against mock portals, publishing limits but no throughput promises. Proposed in the records.
- Option S2: keep the decision as written. Leaves application-level limits unknown.

**Benchmark corpus ([Q234](../audit-2026-12/12-performance-architecture.md#q234), [Q252](../audit-2026-12/12-performance-architecture.md#q252)).**

- A licence-checked, vintage-named Arabic, French and English corpus with a judged query set, run offline; or functional fixtures only.

## Proposed decision and rationale

Proposed for the Product Owner, with the Technical Lead and Data Steward deciding their parts:

1. The Product Owner decides the workload classes and per-class performance objectives, labelled as provisional until measured, and the acceptable degradation and priority under overload ((issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows)).
2. The Technical Lead decides the per-call deadline clients can rely on (closing item 15 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) and derives retry, fan-out and partial-result budgets from it ((issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies)).
3. The Product Owner decides whether calls are classed and what each class is guaranteed ((issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows)), and defines the representative agent workflows used to judge interaction overhead ((issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows)).
4. The Technical Lead decides whether to amend the "no load testing" decision to allow offline application-level stress and soak tests (option S1) ((issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests)).
5. The Data Steward selects a licence-checked Tunisian benchmark corpus and query suite ((issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers)).
6. Build the measurement base after those decisions: an offline harness on recorded fixtures, a benchmark crate, size and time regression guards, and per-stage spans ((issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks), (issue pending: CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests), (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles)).

Rationale: the code already bounds work conservatively; what is missing is the target and the evidence. Deciding classes and the deadline first gives measurement a purpose while keeping every published number tied to a run.

## Consequences and trade-offs

Positive:

- Clients get a reliable deadline and can plan around it.
- Regressions in response size and latency are caught in CI.
- Performance claims in documents become traceable to runs.

Negative:

- A shorter overall deadline will turn some slow successes into labelled partial or failed results.
- A benchmark corpus and harness are maintained assets.
- Provisional objectives may need to change after the first measurements.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (dispatch, deadline, blocking pool), `crates/tn-http` (retry and rate), `crates/tn-ckan-server` (deep search, fan-out tools), `crates/tn-cache` (refresh behaviour), `crates/tn-observability` (metrics and spans).
- Contracts: documented deadline and response-size budget; error kinds for deadline overrun ([ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md)).
- Data domains: benchmark fixtures for every source.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Performance: this record's subject; no figures are claimed.
- Security: admission control (caps on in-flight calls and on bytes held before a parse slot) reduces resource exhaustion by hostile files ([ADR-0009](ADR-0009-handling-untrusted-portal-content.md)).
- Compatibility: a shorter deadline is a behaviour change to classify under [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).
- Tunisia-specific: portal response times and availability vary widely and some portals are reachable only from some networks; objectives must be stated per operation class, not as end-to-end guarantees that depend on portals the project does not control.

## Validation

- Workload classes, objectives and the deadline are recorded with owner and date.
- The offline harness reports latency, response bytes and upstream request counts per tool on recorded fixtures, and its baseline is committed.
- CI fails when a tool's response size or measured time regresses beyond a recorded threshold.
- A test proves a call with a degraded portal returns within the deadline with a labelled partial or stale result.

## Review this decision when

- The first release is published and real usage data exists.
- A client changes its tool-call timeout.
- A measured objective is missed repeatedly.
- The analytical scope in [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) or the caching decisions in [ADR-0010](ADR-0010-caching-persistence-and-history.md) change.

## Related work

- Gaps: (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks), (issue pending: CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests), (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles).
- Risks: [R-13](../audit-2026-12/architecture-risk-register.md#r-13), [R-02](../audit-2026-12/architecture-risk-register.md#r-02).
- Code review and debt: [CR-023](../audit-2026-12/code-review.md#cr-023), [CR-036](../audit-2026-12/code-review.md#cr-036), [CR-014](../audit-2026-12/code-review.md#cr-014), [CR-018](../audit-2026-12/code-review.md#cr-018), [TD-020](../audit-2026-12/tech-debt-register.md#td-020), [TD-019](../audit-2026-12/tech-debt-register.md#td-019).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83).
- Related records: [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md).
