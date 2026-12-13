# ADR-0012: Performance objectives and benchmarking

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | [Q175](../audit-2026-12/12-performance-architecture.md#q175), [Q176](../audit-2026-12/12-performance-architecture.md#q176), [Q177](../audit-2026-12/12-performance-architecture.md#q177), [Q178](../audit-2026-12/12-performance-architecture.md#q178), [Q179](../audit-2026-12/12-performance-architecture.md#q179), [Q180](../audit-2026-12/12-performance-architecture.md#q180), [Q187](../audit-2026-12/12-performance-architecture.md#q187), [Q206](../audit-2026-12/12-performance-architecture.md#q206), [Q209](../audit-2026-12/12-performance-architecture.md#q209), [Q210](../audit-2026-12/12-performance-architecture.md#q210), [Q219](../audit-2026-12/12-performance-architecture.md#q219), [Q220](../audit-2026-12/12-performance-architecture.md#q220), [Q222](../audit-2026-12/12-performance-architecture.md#q222), [Q234](../audit-2026-12/12-performance-architecture.md#q234), [Q236](../audit-2026-12/12-performance-architecture.md#q236), [Q237](../audit-2026-12/12-performance-architecture.md#q237), [Q238](../audit-2026-12/12-performance-architecture.md#q238), [Q252](../audit-2026-12/12-performance-architecture.md#q252) |
| Decision issue | [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows |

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

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Product Owner, with the Technical Lead and Data Steward deciding their parts:

1. The Product Owner decides the workload classes and per-class performance objectives, labelled as provisional until measured, and the acceptable degradation and priority under overload ([#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143)).
2. The Technical Lead decides the per-call deadline clients can rely on (closing item 15 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) and derives retry, fan-out and partial-result budgets from it ([#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144)).
3. The Product Owner decides whether calls are classed and what each class is guaranteed ([#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143)), and defines the representative agent workflows used to judge interaction overhead ([#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143)).
4. The Technical Lead decides whether to amend the "no load testing" decision to allow offline application-level stress and soak tests (option S1) ([#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145)).
5. The Data Steward selects a licence-checked Tunisian benchmark corpus and query suite ([#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171)).
6. Build the measurement base after those decisions: an offline harness on recorded fixtures, a benchmark crate, size and time regression guards, and per-stage spans ([#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148), [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177), [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170)).

Rationale: the code already bounds work conservatively; what is missing is the target and the evidence. Deciding classes and the deadline first gives measurement a purpose while keeping every published number tied to a run.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Order of work: Option O1.** Classes and provisional objectives are written first, then measured. Every objective is marked unmeasured until a harness run exists. Where this record gives a number, it is a limit the code already enforces or a figure derived from one, not a measurement.
2. **Workload classes.** Five: lookup (metadata, listings, single-portal search, cube listing and description), row read (filtered rows from one resource), file read (a download followed by a parse in one of the two parse slots), INS observation read (one statistics-portal query, 2 requests per second, 180-second attempts), and fan-out (the deep `search` and the tools that ask several resources or portals at once). The class table lives in `docs/01-program/PERFORMANCE-OBJECTIVES.md`.
3. **Overload: no class has priority.** The servers add no queue, scheduler or reserved share. Portals are protected first, by the per-host token buckets, which no class bypasses. A call that cannot be served in time fails with a readable, retryable error instead of waiting without bound. Admission control (#161) will cap in-flight calls and bytes held for a parse slot; it caps, it does not rank.
4. **Deadline: Option D1.** The per-call deadline a client can rely on is 600 seconds, the value `TOOL_DEADLINE` already enforces (`crates/tn-mcp-common/src/instrument.rs:139`). Every call ends within it with a result or a tool error. A client that sends a progress token is told every 5 seconds that the call still runs. This closes item 15 of #68.
5. **Budgets derived from the deadline.** One upstream request, retries included, gets at most 270 seconds: (600 minus the 60 seconds a parse may wait and run) divided by the two requests a call may make. A fan-out leg keeps its 20-second budget and the legs run in parallel. When a stale cached value exists and its refresh has not finished in 20 seconds, the stale value is returned, labelled with its age.
6. **Partial results.** A fan-out returns what answered in time and names each omitted source and the reason in the result itself, not only in the log. Waiting for every source until the deadline is rejected.
7. **Stress and soak tests: Option S1.** Allowed, offline only, against recorded fixtures or a loopback mock portal. Never against a live portal. Any published result states environment and workload and makes no throughput promise. See #145.
8. **Representative workflows.** Four are named, each with a call-count budget: discovery to rows (4 calls), INS indicator comparison (4), geographic lookup (2) and PDF reading (3). The budgets are design targets, not measurements.
9. **Benchmark corpus.** Fixtures first. The Arabic, French and English query set (#171) is built only from data whose terms allow the use, as recorded under ADR-0004.

What stays open:

- Real client timeouts. Only one default is on record (the TypeScript SDK's sixty-second default, `docs/01-program/COMPATIBILITY.md:225-243`). Clients that neither send a progress token nor raise their timeout will give up before 600 seconds. Documented, not fixed.
- Typical latency per class, cold and warm. Set after the first harness run (#147).
- Whether 270 seconds per request is right for the statistics portal. It costs only a second attempt after a failed first one, and the measurement in #241 will show how often that matters.
- Worst-case CPU and memory of the heaviest call per tool (#241).
- Per-client rate caps in remote mode are not part of this record; the edge has one shared limiter (ADR-0007).

Status: ACCEPTED IN PART. Classes, deadline, derived budgets, overload rule and stress-test policy are decided; typical latency per class stays open until the first offline harness run (#147) produces measurements.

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

- Gaps: [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148), [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177), [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170).
- Risks: [R-13](../audit-2026-12/architecture-risk-register.md#r-13), [R-02](../audit-2026-12/architecture-risk-register.md#r-02).
- Code review and debt: [CR-023](../audit-2026-12/code-review.md#cr-023), [CR-036](../audit-2026-12/code-review.md#cr-036), [CR-014](../audit-2026-12/code-review.md#cr-014), [CR-018](../audit-2026-12/code-review.md#cr-018), [TD-020](../audit-2026-12/tech-debt-register.md#td-020), [TD-019](../audit-2026-12/tech-debt-register.md#td-019).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83).
- Related records: [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md).
