# ADR-0012: Performance objectives and benchmarking

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | From the December 2026 architecture audit (removed; see Removed documents in `docs/00-index/DOCS-INDEX.md`), whose question, risk (R-), code-review (CR-) and debt (TD-) ids this record cites as text: Q175, Q176, Q177, Q178, Q179, Q180, Q187, Q206, Q209, Q210, Q219, Q220, Q222, Q234, Q236, Q237, Q238, Q252 |
| Decision issue | [#143](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows |

![Every call ends within 600 seconds with a result or an error. Waiting for and parsing a file takes at most 60. That leaves 270 for each of the two requests a call may make, retries included. When several sources are asked at once, each has 20 seconds, and one that is late is named in the answer.](../../assets/diagrams/adr-0012-ten-minutes.svg)

## Context and problem

Every figure in this section is a limit or a constant in code, not a measured result. Each tool call goes through one dispatch function that checks arguments and races the call against the client's cancellation and a 600-second tool deadline. An oversize result is refused once its serialised size passes 1 MiB. Portal requests go through per-host token buckets (5 requests per second with a burst of 10 by default, higher for the national catalogue and lower for the statistics portal), up to five attempts with jittered backoff, a 10-second connect timeout and a 60-second request timeout (180 seconds for the statistics portal); there is no total time bound over the retries (Q206, Q210; CR-036). Spreadsheet and PDF parsing runs behind two process-wide slots with 30-second limits. The deep `search` asks every portal at once with a 20-second budget each. Per-tool latency histograms with buckets from 10 ms to 30 s are kept in memory.

No benchmark target, load tool, regression baseline, workload definition or token budget exists; searches recorded in the answers for Q187, Q235 and Q252 found none. Load testing is excluded by a documented decision: "Load is not tested at all, and that is a decision rather than an omission", because there is no deployment to size against (`docs/01-program/TESTING-STRATEGY.md:17-21`; Q236). That paragraph also cites per-client rate caps in remote mode that the code does not have ([ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md)). Item 15 of [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68) asks what per-call deadline a client should be able to rely on and what response size results should target; it is unticked. Epic [#83](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/83) plans an evaluation harness that has not started.

Verified weaknesses: worst-case latency exceeds typical client timeouts and, for the statistics portal, the 600-second deadline; an uncached metadata request precedes every file read (CR-023); a stale value is served only after a refresh fails, so a degraded portal makes each post-expiry read wait the full retry window (CR-014); fan-out tools multiply upstream load for identical concurrent calls (CR-018).

The problem: without decided workload classes and objectives, measurements have nothing to be judged against, and without measurements the objectives would be invented numbers (R-13).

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

**Order of work**

| Option | Gains | Costs | Taken |
|---|---|---|---|
| O1. Decide workload classes and per-class objectives first, then measure | Measurements have targets | First objectives are judgements, labelled as assumptions until measured | **yes** |
| O2. Measure first, derive objectives afterwards | Avoids invented numbers | Nothing to judge results against at first | no |

**Deadline**

| Option | Taken |
|---|---|
| D1. One per-call deadline clients can rely on, with retry, fan-out and partial-result budgets derived from it, and labelled partial or stale results when the budget is spent | **yes** |
| D2. Independent timeouts per layer (current). Simple; worst case is unbounded in practice | no |

**Application-level stress tests**

| Option | Taken |
|---|---|
| S1. Amend the "no load testing" decision to allow offline stress and soak tests against mock portals, publishing limits but no throughput promises | **yes** |
| S2. Keep the decision as written. Leaves application-level limits unknown | no |

| Other point | Choices |
|---|---|
| Operation classes | Classify calls (for example interactive lookup, bulk read, background) with per-class guarantees and priority under overload; or state that no class has priority |
| Benchmark corpus | A licence-checked, vintage-named Arabic, French and English corpus with a judged query set, run offline; or functional fixtures only |

Why: the code bounds work carefully already. What was missing was a target, and evidence that it is met.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Order of work: Option O1.** Classes and provisional objectives are written first, then measured. Every objective is marked unmeasured until a harness run exists. Where this record gives a number, it is a limit the code already enforces or a figure derived from one, not a measurement.
2. **Workload classes.** Five: lookup (metadata, listings, single-portal search, cube listing and description), row read (filtered rows from one resource), file read (a download followed by a parse in one of the two parse slots), INS observation read (one statistics-portal query, 2 requests per second, 180-second attempts), and fan-out (the deep `search` and the tools that ask several resources or portals at once). The class table lives in `docs/01-program/PERFORMANCE-OBJECTIVES.md`. *Amended on 2026-12-21: that file was never written. The classes are the five named here, and the measured figures and the budgets that tests hold are in [`docs/04-ops-reference/PERFORMANCE.md`](../../04-ops-reference/PERFORMANCE.md).*
3. **Overload: no class has priority.** The servers add no queue, scheduler or reserved share. Portals are protected first, by the per-host token buckets, which no class bypasses. A call that cannot be served in time fails with a readable, retryable error instead of waiting without bound. Admission control (#161) will cap in-flight calls and bytes held for a parse slot; it caps, it does not rank.
4. **Deadline: Option D1.** The per-call deadline a client can rely on is 600 seconds, the value `TOOL_DEADLINE` already enforces (`crates/tn-mcp-common/src/instrument.rs:139`). Every call ends within it with a result or a tool error. A client that sends a progress token is told every 5 seconds that the call still runs. This closes item 15 of #68.
5. **Budgets derived from the deadline.** One upstream request, retries included, gets at most 270 seconds: (600 minus the 60 seconds a parse may wait and run) divided by the two requests a call may make. A fan-out leg keeps its 20-second budget and the legs run in parallel. When a stale cached value exists and its refresh has not finished in 20 seconds, the stale value is returned, labelled with its age.
6. **Partial results.** A fan-out returns what answered in time and names each omitted source and the reason in the result itself, not only in the log. Waiting for every source until the deadline is rejected.
7. **Stress and soak tests: Option S1.** Allowed, offline only, against recorded fixtures or a loopback mock portal. Never against a live portal. Any published result states environment and workload and makes no throughput promise. See #145.
8. **Representative workflows.** Four are named, each with a call-count budget: discovery to rows (4 calls), INS indicator comparison (4), geographic lookup (2) and PDF reading (3). The budgets are design targets, not measurements.
9. **Benchmark corpus.** Fixtures first. The Arabic, French and English query set (#171) is built only from data whose terms allow the use, as recorded under ADR-0004.

What stays open:

- Real client timeouts. Only one default is on record (the TypeScript SDK's sixty-second default, `docs/01-program/COMPATIBILITY.md:225-243`). Clients that neither send a progress token nor raise their timeout will give up before 600 seconds. Documented, not fixed.
- Typical latency per class, cold and warm. Set after the first harness run (#147). *Amended on 2026-12-21: the harness has run since. The latencies it measured, per tool, cold and from the cache, are in [PERFORMANCE.md](../../04-ops-reference/PERFORMANCE.md#a-tool-call-cold-and-from-the-cache).*
- Whether 270 seconds per request is right for the statistics portal. It costs only a second attempt after a failed first one, and the measurement in #241 will show how often that matters.
- Worst-case CPU and memory of the heaviest call per tool (#241).
- Per-client rate caps in remote mode are not part of this record; the edge has one shared limiter (ADR-0007).

Status: ACCEPTED IN PART. Classes, deadline, derived budgets, overload rule and stress-test policy are decided; typical latency per class stays open until the first offline harness run (#147) produces measurements.

## Consequences and trade-offs

| Gained | Given up |
|---|---|
| Clients get a reliable deadline and can plan around it. | A shorter overall deadline will turn some slow successes into labelled partial or failed results. |
| Regressions in response size and latency are caught in CI. | A benchmark corpus and harness are maintained assets. |
| Performance claims in documents become traceable to runs. | Provisional objectives may need to change after the first measurements. |

## Affected components, contracts, questions and data domains

| What | Which |
|---|---|
| Components | `crates/tn-mcp-common` (dispatch, deadline, blocking pool), `crates/tn-http` (retry and rate), `crates/tn-ckan-server` (deep search, fan-out tools), `crates/tn-cache` (refresh behaviour), `crates/tn-observability` (metrics and spans). |
| Contracts | Documented deadline and response-size budget; error kinds for deadline overrun ([ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md)). |
| Data domains | Benchmark fixtures for every source. |

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

| Concern | Effect |
|---|---|
| Performance | This record's subject; no figures are claimed. |
| Security | Admission control (caps on in-flight calls and on bytes held before a parse slot) reduces resource exhaustion by hostile files ([ADR-0009](ADR-0009-handling-untrusted-portal-content.md)). |
| Compatibility | A shorter deadline is a behaviour change to classify under [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md). |
| Tunisia-specific | Portal response times and availability vary widely and some portals are reachable only from some networks; objectives must be stated per operation class, not as end-to-end guarantees that depend on portals the project does not control. |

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

| Kind | Links |
|---|---|
| Gaps | [#143](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/143), [#144](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/144), [#145](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/145), [#171](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/171), [#147](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/147), [#148](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/148), [#177](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/177), [#170](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/170). |
| Risks | R-13, R-02. |
| Code review and debt | CR-023, CR-036, CR-014, CR-018, TD-020, TD-019. |
| Existing issues | [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68), [#83](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/83). |
| Related records | [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md). |
