# 12. Performance architecture

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q175 to … (Q175, Q176, Q177, Q178, Q179, Q180, Q181, Q182, Q183, Q184, Q185, Q186, Q187, Q188, Q189, Q190, Q191, Q192, Q193, Q194, Q195, Q196, Q197, Q198, Q199, Q200, Q201, Q202, Q203, Q204, Q205, Q206, Q207, Q208, Q209, Q210, Q211, Q212, Q213, Q214, Q215, Q216, Q217, Q218, Q219, Q220, Q221, Q222, Q223, Q224, Q225, Q226, Q227, Q228, Q229, Q230, Q231, Q232, Q233, Q234, Q235, Q236, Q237, Q238, Q252): 65 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how fast, how heavy and how repeatable the servers are when they answer a tool call: the workload the tools are expected to carry, the latency and size of a call, the work done per call (parsing, filtering, fan-out), caching and its freshness rules, behaviour under load, the shape and size of results as they cost model context, and the measurement and benchmark machinery that would prove any of this. It records what exists, what is only bounded by a limit, and what has never been measured. The servers hold no database and ingest nothing ahead of a request, so most "storage" and "query engine" questions in this range are answered by the absence of such a layer.

The category answers these question ranges: [Q175](#q175) to [Q186](#q186) (workloads, latency targets, transport cost), [Q187](#q187) to [Q198](#q198) (call count, data layout, access structures), [Q199](#q199) to [Q211](#q211) (execution, pushdown, snapshots), [Q212](#q212) to [Q224](#q224) (caching, precomputation, scheduling, overload), [Q225](#q225) to [Q238](#q238) (result shape, measurement, regression testing) and [Q252](#q252) (a Tunisian benchmark corpus).

What it leaves to its neighbours:

- Abuse prevention, authentication and per-client limits belong to category 11. Here the rate limiter is described only for its effect on latency.
- Query semantics (which filters, joins and aggregates a tool may offer) belong to category 6. Here only the cost of what is offered is assessed.
- The shape, provenance and caveats of a result belong to category 7. Here only their size and duplication are assessed.
- Hosting, deployment topology and capacity sizing are out of scope. Where a requirement depends on them, it is stated as an application-level requirement only.

## Current-state architecture

Fact only. Every figure below is a limit or a constant in code, not a measured result.

**Call path.** Each tool call goes through `dispatch_paced` (`crates/tn-mcp-common/src/instrument.rs:188-275`), which checks its arguments and then races the call against the client's cancellation and a 600 s tool deadline (`TOOL_DEADLINE`, `crates/tn-mcp-common/src/instrument.rs:139`). An oversize result is refused, not cut, once its serialised size passes 1 MiB (`crates/tn-mcp-common/src/instrument.rs:688-738`; [Q179](#q179), [Q229](#q229)). A call carrying a progress token receives a heartbeat every five seconds (`crates/tn-mcp-common/src/progress.rs:42-46`; test `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs`; [Q186](#q186)).

**Outbound work.** Portal requests go through `tn-http` with a per-host token bucket (5 requests per second, burst 10 by default, 2 and 3 for INS), five attempts of jittered backoff, a 10 s connect timeout and a 60 s request timeout (180 s for INS) ([Q206](#q206), [Q210](#q210)). There is no total time bound over the retries ([Q178](#q178); review finding [CR-036](code-review.md#cr-036)).

**Parsing.** Spreadsheet and PDF parsing runs on the blocking pool behind two process-wide slots, with a 30 s wait and a 30 s run limit (`crates/tn-mcp-common/src/blocking.rs:47-53`; tests `a_slow_parse_is_abandoned_at_the_deadline` and `an_abandoned_parse_keeps_its_slot_until_it_stops`; [Q221](#q221)).

**Caching.** Six caches go through `tn-cache` with a fresh period, a stale grace period and entry and byte bounds: parsed CKAN files, the INS catalogue, INS dimension elements, Interior crawl pages and listing, and Environment workbooks (policy presets at `crates/tn-cache/src/policy.rs:140-183`; the call sites are listed in [Q212](#q212); [Q213](#q213)). One refresh per key runs at a time (test `concurrent_misses_collapse_into_one_upstream_refresh` in `crates/tn-cache/tests/cache.rs`; [Q216](#q216)). CKAN metadata, DataStore rows, INS observations and PDFs are not cached ([Q180](#q180), [Q206](#q206)). Invalidation exists as `Cache::invalidate` (`crates/tn-cache/src/cache.rs:272`) but nothing outside the cache's own tests calls it ([Q215](#q215)).

**Fan-out.** The deep `search` asks every portal at once, 20 s each (`SEARCH_BUDGET`, `crates/tn-ckan-server/src/server.rs:1469-1477`; [Q209](#q209)). Climate, agriculture and taxi tools issue one request per station or resource with `join_all`, without a cache ([Q190](#q190)).

**Measurement.** In-process counters and a latency histogram with bounds from 10 ms to 30 s per tool (`crates/tn-observability/src/metrics.rs:31`; [Q231](#q231), [Q233](#q233)). One tracing span per call, no per-stage spans ([Q232](#q232)).

**Transport.** Remote mode is stateless with plain JSON responses (`crates/tn-mcp-remote/src/serve.rs:185-210`); `tools/list` is static and marked cacheable for five minutes (`crates/tn-mcp-common/src/surface.rs:53-60`; [Q182](#q182) to [Q184](#q184)).

**What does not exist.** No benchmark target, load tool, regression baseline, query engine, local store, ingestion step, index or per-class scheduling exists. This was checked by searches recorded in [Q187](#q187), [Q193](#q193), [Q199](#q199), [Q211](#q211), [Q235](#q235) and [Q252](#q252). Load testing is a documented decision (`docs/01-program/TESTING-STRATEGY.md:14-24`; [Q236](#q236)).

## Assessment

**Status picture.** Of the 65 questions in this category, 12 have a decided position in the documents and 53 are undecided. One question is implemented, 42 are partly implemented, 19 are not implemented and 3 do not apply because no query planner exists. By evidence, 9 are verified by tests, 53 by reading code, 2 lack sufficient evidence ([Q177](#q177), [Q218](#q218)) and 1 is conflicting ([Q215](#q215)).

**Adequacy.** The design is conservative and bounded: windows, a hard response ceiling, two parse slots, per-host pacing and a cache with honest staleness labels. It protects the portals more than it minimises latency ([Q206](#q206), [Q238](#q238)). No latency target, workload definition or token budget exists, so adequacy cannot be judged ([Q175](#q175), [Q178](#q178), [Q226](#q226)).

**Verified weaknesses.**

- Worst-case latency exceeds both client timeouts and, for INS, the 600 s deadline ([Q178](#q178), [Q210](#q210); [CR-036](code-review.md#cr-036)).
- An uncached `resource_show` precedes every file read, so a cache hit still costs an upstream call and an outage defeats the cache ([Q190](#q190), [Q208](#q208), [Q214](#q214); [CR-023](code-review.md#cr-023)).
- A stale value is served only after the refresh has failed, so a degraded portal makes each post-expiry read wait the full retry window ([Q215](#q215), [Q224](#q224); [CR-014](code-review.md#cr-014)).
- Expensive failures are not remembered and downloaded bytes are held before a parse slot is granted ([Q221](#q221); [CR-015](code-review.md#cr-015), [CR-024](code-review.md#cr-024)).
- Fan-out tools multiply upstream load for identical concurrent calls ([Q216](#q216); [CR-018](code-review.md#cr-018)).
- The deep search names omitted portals only in a log ([Q209](#q209)).
- Climate date windows are cut from the latest 2,000 rows ([Q195](#q195)).

**Contradictions.** The cache policy and runbook promise refresh triggers the code does not wire ([Q215](#q215)). `docs/01-program/TESTING-STRATEGY.md` cites per-client rate caps while the edge limiter is one global bucket ([Q181](#q181), [Q224](#q224); [CR-154](code-review.md#cr-154)).

**Debt.** No benchmarks or performance objectives exist ([TD-020](tech-debt-register.md#td-020), [TD-019](tech-debt-register.md#td-019)); the PDF path caches nothing ([TD-050](tech-debt-register.md#td-050)).

## Target direction (proposed)

All of the following is proposed and awaits owner approval.

**1. Decide before measuring.** The Product Owner would decide the workload classes, per-class objectives and a per-call deadline that clients can rely on ([#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143)). Alternative: measure first and derive objectives afterwards. Trade-off: measuring first avoids invented numbers but leaves nothing to judge results against. The answer records propose recording the classes first, which the owner may accept or reverse.

**2. Build the measurement base.** A repeatable in-process harness on recorded fixtures (latency, response bytes, upstream request counts) ([#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147), [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147)), a benchmark crate for parse, sanitise, serialise and dispatch ([#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148)), size and time regression guards in CI ([#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177)), and per-stage spans with a percentile-capable metric set ([#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170)). Alternative: live-portal profiling; not proposed here because the project's rules forbid loading the portals and the audit environment cannot reach them.

**3. Bound worst-case time.** An overall retry budget derived from the deadline decision, and a bounded refresh deadline so a stale complete value is served while the refresh continues ([#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149), [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151)).

**4. Remove repeated upstream reads.** Cache resource metadata and built listings, key the parsed-file cache on file version, coalesce fan-out calls, and remember expensive terminal failures ([#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157), [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153), [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160), [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167)). Trade-off: more cached state against the project's freshness-first rules, which the freshness decision ([#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136)) must settle.

**5. Admission control.** A cap on in-flight calls and on bytes held before a parse slot ([#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161)).

**6. Honest results.** Report omitted portals and fail when none answered ([#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150)); make continuation signals consistent ([#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154)); decide the token budget per tool ([#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121)).

**7. Scope decisions kept separate.** Local snapshots, a local query engine and aggregate tools change product scope and raise licence questions; they are decisions for people ([#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111)).

**8. Documentation.** Correct the rate-limit claim and the cache refresh promises ([#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186), [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187)).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
|---|---|---|---|
| Workload classes and per-class performance objectives | Product Owner | [Q175](#q175), [Q177](#q177), [Q178](#q178), [Q238](#q238) | [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143), [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) |
| Per-call deadline clients can rely on; retry, fan-out and partial-result budgets | Technical Lead | [Q206](#q206), [Q209](#q209), [Q210](#q210) | [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) |
| Whether calls are classed (interactive, bulk, background) and what each class is guaranteed | Product Owner | [Q219](#q219), [Q220](#q220), [Q222](#q222) | [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) |
| Acceptable staleness per information type (a per-source cache table is decided in the documents; no per-need staleness requirement is) | Product Owner | [Q213](#q213) | [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) |
| Cache refresh triggers: wire the documented ones or correct the documents (decided in the documents; the code conflicts with them) | Technical Lead | [Q215](#q215) | [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) |
| Whether local snapshots or an ingestion store are in scope | Product Owner | [Q198](#q198), [Q211](#q211) | [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) |
| Whether a local query engine or analytical layer is in scope | Product Owner | [Q199](#q199), [Q201](#q201), [Q205](#q205) | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) |
| Whether summary or aggregate tools are offered | Product Owner | [Q230](#q230) | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) |
| Result-delivery patterns and per-tool token budget | Product Owner | [Q225](#q225), [Q226](#q226), [Q228](#q228) | [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121), [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) |
| Multi-entity retrieval and server-side orchestration policy | Product Owner, Technical Lead | [Q188](#q188), [Q189](#q189) | [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) |
| Tool-catalogue growth policy | Technical Lead | [Q184](#q184) | [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) |
| Whether to amend the existing "no load testing" decision for application-level stress tests | Technical Lead | [Q236](#q236) | [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145) |
| Representative agent workflows for judging interaction cost | Product Owner | [Q187](#q187), [Q237](#q237) | [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) |
| Benchmark corpus selection and its licence status | Data Steward | [Q234](#q234), [Q252](#q252) | [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) |

## Validation plan

**Tests that exist today.**

- `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` (discovery within 5 s with portals unreachable).
- `tests/conformance/tests/instrumentation.rs::a_call_the_client_cancels_is_dropped`, `a_long_call_reports_progress_before_its_result` and `a_successful_call_is_counted_and_timed`.
- `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget` (tool list size cap).
- `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` (single flight).
- `crates/tn-mcp-common/src/blocking.rs::a_slow_parse_is_abandoned_at_the_deadline` and `an_abandoned_parse_keeps_its_slot_until_it_stops`.
- `crates/tn-ckan-server/src/server.rs::search_asks_every_portal_at_once_and_keeps_the_ones_that_answer`.

These prove behaviour and limits. None measures speed, size trends or load.

**Tests and measurements that do not exist yet.** A benchmark target, a per-tool response-size baseline, a retry-budget test with a blackholed portal, an end-to-end test that cached answers carry their true age ([TD-004](tech-debt-register.md#td-004)), a test that a stale value is served within a bounded time when refresh stalls, a concurrency test for fan-out tools, and an opt-in model-driven evaluation over README questions in Arabic, French and English (the issue [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) plans it). All must run offline on recorded fixtures; live portals must not be loaded.

**Reviews and sign-offs.** Product Owner approval of workload classes and objectives before any threshold is enforced; Data Steward and Legal Counsel review of fixture redistribution before a benchmark corpus is published; Technical Lead approval of any change to the load-testing decision.

## Cross-references

- [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056): how freshness, update cadence and covered period are communicated; this category sets the cache ages that feed it.
- [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249): source usage and legal restrictions when data is combined or stored; decide whether snapshots, derived data or stored fixtures are permitted.
- [Q060](06-data-representation-query-model-and-analytical-execution.md#q060): data representations per workload; this category only assesses the cost of the current in-memory form.
- [Q062](06-data-representation-query-model-and-analytical-execution.md#q062), [Q065](06-data-representation-query-model-and-analytical-execution.md#q065): partitioning and the supported query operations; this category assesses the cost of what is offered.
- [Q079](07-workflow-orchestration-results-and-failure-semantics.md#q079), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081), [Q083](07-workflow-orchestration-results-and-failure-semantics.md#q083), [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086): response shape, complete versus partial results, error categories and the partial-or-fail rule; this category covers only size and time bounds.
- [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q126](11-security-architecture.md#q126): quotas, rate allowances and least privilege; abuse and entitlement limits belong to category 11, while this category covers their latency effect.
- [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57): OAuth and per-client identity; per-client limits and cache safety when identity arrives.
- [#79](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/79), [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83): open epics for benchmarks and the evaluation harness.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 65 | 12 | 53 | 0 | 0 |
| 12.1 Workload characteristics and performance objectives | 6 | 0 | 6 | 0 | 0 |
| 12.2 Protocol and request-processing efficiency | 6 | 4 | 2 | 0 | 0 |
| 12.3 Invocation topology and interaction efficiency | 6 | 1 | 5 | 0 | 0 |
| 12.4 Data layout and retrieval efficiency | 6 | 1 | 5 | 0 | 0 |
| 12.5 Query planning and computational performance | 7 | 1 | 6 | 0 | 0 |
| 12.6 External-source latency and freshness trade-offs | 6 | 0 | 6 | 0 | 0 |
| 12.7 Caching, materialization, and computation reuse | 7 | 3 | 4 | 0 | 0 |
| 12.8 Concurrent execution and workload scheduling | 6 | 1 | 5 | 0 | 0 |
| 12.9 Response delivery and AI-context efficiency | 6 | 0 | 6 | 0 | 0 |
| 12.10 Performance observability, benchmarking, and testing | 8 | 1 | 7 | 0 | 0 |
| Tunisia-specific supplement | 1 | 0 | 1 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 65 | 1 | 42 | 19 | 3 |
| 12.1 Workload characteristics and performance objectives | 6 | 0 | 4 | 2 | 0 |
| 12.2 Protocol and request-processing efficiency | 6 | 1 | 4 | 1 | 0 |
| 12.3 Invocation topology and interaction efficiency | 6 | 0 | 5 | 1 | 0 |
| 12.4 Data layout and retrieval efficiency | 6 | 0 | 3 | 3 | 0 |
| 12.5 Query planning and computational performance | 7 | 0 | 3 | 1 | 3 |
| 12.6 External-source latency and freshness trade-offs | 6 | 0 | 5 | 1 | 0 |
| 12.7 Caching, materialization, and computation reuse | 7 | 0 | 5 | 2 | 0 |
| 12.8 Concurrent execution and workload scheduling | 6 | 0 | 4 | 2 | 0 |
| 12.9 Response delivery and AI-context efficiency | 6 | 0 | 5 | 1 | 0 |
| 12.10 Performance observability, benchmarking, and testing | 8 | 0 | 4 | 4 | 0 |
| Tunisia-specific supplement | 1 | 0 | 0 | 1 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 65 | 9 | 53 | 0 | 2 | 1 | 0 |
| 12.1 Workload characteristics and performance objectives | 6 | 0 | 5 | 0 | 1 | 0 | 0 |
| 12.2 Protocol and request-processing efficiency | 6 | 3 | 3 | 0 | 0 | 0 | 0 |
| 12.3 Invocation topology and interaction efficiency | 6 | 0 | 6 | 0 | 0 | 0 | 0 |
| 12.4 Data layout and retrieval efficiency | 6 | 0 | 6 | 0 | 0 | 0 | 0 |
| 12.5 Query planning and computational performance | 7 | 0 | 7 | 0 | 0 | 0 | 0 |
| 12.6 External-source latency and freshness trade-offs | 6 | 3 | 3 | 0 | 0 | 0 | 0 |
| 12.7 Caching, materialization, and computation reuse | 7 | 1 | 4 | 0 | 1 | 1 | 0 |
| 12.8 Concurrent execution and workload scheduling | 6 | 2 | 4 | 0 | 0 | 0 | 0 |
| 12.9 Response delivery and AI-context efficiency | 6 | 0 | 6 | 0 | 0 | 0 | 0 |
| 12.10 Performance observability, benchmarking, and testing | 8 | 0 | 8 | 0 | 0 | 0 | 0 |
| Tunisia-specific supplement | 1 | 0 | 1 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 65 | 31 | 1 | 33 | 0 |
| 12.1 Workload characteristics and performance objectives | 6 | 1 | 0 | 5 | 0 |
| 12.2 Protocol and request-processing efficiency | 6 | 5 | 0 | 1 | 0 |
| 12.3 Invocation topology and interaction efficiency | 6 | 3 | 0 | 3 | 0 |
| 12.4 Data layout and retrieval efficiency | 6 | 5 | 0 | 1 | 0 |
| 12.5 Query planning and computational performance | 7 | 2 | 0 | 5 | 0 |
| 12.6 External-source latency and freshness trade-offs | 6 | 3 | 1 | 2 | 0 |
| 12.7 Caching, materialization, and computation reuse | 7 | 5 | 0 | 2 | 0 |
| 12.8 Concurrent execution and workload scheduling | 6 | 2 | 0 | 4 | 0 |
| 12.9 Response delivery and AI-context efficiency | 6 | 3 | 0 | 3 | 0 |
| 12.10 Performance observability, benchmarking, and testing | 8 | 2 | 0 | 6 | 0 |
| Tunisia-specific supplement | 1 | 0 | 0 | 1 | 0 |

## Answer records

## 12.1 Workload characteristics and performance objectives

<a id="q175"></a>

### Q175 — What workload classes must the MCP support, including entity lookups, dataset exploration, record retrieval, aggregation, statistical analysis, cross-dataset joins, geographic queries, and multi-step analytical workflows?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document states the workload classes the product must support (undecided). Entity lookups, catalogue search, row retrieval and file reads exist; aggregation, joins and statistics are deliberately absent, hence PARTIAL; verified by reading the tool surface and the client code.

**Current state (fact).**

The README lists the question types the tools answer (`README.md:173-195`): catalogue search, dataset/resource metadata, resource schema, equality-filtered row queries, XLSX/CSV and PDF reads, geographic proximity lookups for cultural sites and transport stops, station and observation reads, taxi lines, INS cube/indicator/observation reads. The CKAN server exposes 20 tools (`crates/tn-ckan-server/src/server.rs:354-1206`). Row queries support exact-match filters and full text only; the code states that comparisons, joins and aggregation were left out on purpose because CKAN's SQL endpoint would be an injection surface (`crates/tn-ckan-server/src/rows.rs:55-62`, `crates/tn-ckan-client/src/client.rs:346-353`). Nothing ingests data ahead of a request, so there is no local analytical store. Multi-step analytical workflows are left to the calling model; the server holds no workflow state. A proportional or required-class list is not written anywhere.

**Evidence.**

- doc — `README.md:173-195` — The table of question types and the tool for each.
- code — `crates/tn-ckan-server/src/rows.rs:55-62` — Filters are equality and full text only; SQL endpoint declined by design.
- code — `crates/tn-ckan-client/src/client.rs:346-353` — Joins and aggregation would need datastore_search_sql, deliberately absent.
- absence — `grep -rnE "datastore_search_sql" --include=*.rs crates` — Hits are only comments explaining the deliberate absence; no method issues SQL.
- doc — `docs/01-program/TESTING-STRATEGY.md:10-22` — States that load is not tested 'on purpose' because there is no deployment to size against; bounds are enforced rather than measured.

**Assessment.**

Fact: the supported classes are implied by the tool list, not required by any document. Inference: analytical classes (aggregation, statistics, cross-dataset joins) are a gap against the brief's list, accepted in code comments for security reasons but never recorded as a product decision; geographic queries are proximity lookups over portal coordinates only. This matters for performance because the missing classes would be the CPU- and scan-heavy ones, so today's workload is dominated by upstream fetches and file parsing.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: the Product Owner records a short list of supported workload classes (lookup, catalogue search, row page, file read, fan-out discovery, INS observation read) and explicitly lists unsupported ones (aggregation, join, statistics) with the reason. Alternatives: add a bounded server-side aggregation tool (needs a security design); keep analysis in the caller. Trade-off: scope clarity versus feature breadth.

**Validation.** A document names each class as supported or out of scope, and a conformance test or review checks the tool list against it.

**Related questions.** [Q176](#q176), [Q177](#q177), [Q178](#q178), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q176"></a>

### Q176 — What are the expected characteristics of each workload in terms of input complexity, records accessed, data scanned, computation, and response size?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document characterises workloads (undecided). Bounds per call are enforced in code (partial); verified by reading the budgets and windows, with no measured volumes.

**Current state (fact).**

Per-call input and output bounds exist as limits, not as measured expectations. Windows: catalogue search 10 default and 50 maximum (`crates/tn-ckan-server/src/catalog.rs:60`), table rows 50 and 500 (`crates/tn-ckan-server/src/rows.rs:45`), PDF pages 10 and 50 (`crates/tn-ckan-server/src/rows.rs:593`), places 50 and 200 (`crates/tn-ckan-server/src/places.rs:114`). A hard 1 MiB response ceiling refuses an oversize result instead of cutting it (`crates/tn-mcp-common/src/instrument.rs:688-738`). Files are bounded at 32 MiB download, parser limits of 64 MiB input, 100,000 rows, 512 columns, 5,000,000 cells (`crates/tn-tabular/src/limits.rs:51-74`). Fan-out tools issue one request per station or table (`crates/tn-ckan-server/src/climate.rs:530-539`). Records scanned per query are decided by the portal for DataStore queries; the server does not scan datasets itself because nothing is stored locally. Computation: file parsing on a two-slot blocking pool (`crates/tn-mcp-common/src/blocking.rs:40-56`). Measured typical input complexity, records accessed or response sizes: not established; the only recorded sizes are fixture figures (for example 67 KB and 2.3 MB INS dictionaries in `docs/01-program/ARCHITECTURE.md:66`).

**Evidence.**

- code — `crates/tn-ckan-server/src/rows.rs:45` — Row window: 50 default, 500 maximum.
- code — `crates/tn-ckan-server/src/catalog.rs:60` — Catalogue search window: 10 default, 50 maximum.
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — 1 MiB response ceiling; oversize refused.
- code — `crates/tn-tabular/src/limits.rs:51-74` — Parser ingestion limits.
- code — `crates/tn-mcp-common/src/blocking.rs:40-56` — Two parse slots and 30 s deadline.
- code — `crates/tn-ckan-server/src/climate.rs:530-539` — Fan-out: one request per station via join_all.
- doc — `docs/01-program/ARCHITECTURE.md:66` — Dated sizes of INS catalogue and dictionary from a slow portal.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 hits, none a benchmark (IP-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, load test or latency budget is present.

**Assessment.**

Fact: ceilings exist for every dimension asked about, but no expected characteristics are documented or measured. Inference: the worst cases are a 32 MiB file read (download, then a parse on two slots, bytes held while waiting; review finding [CR-024](code-review.md#cr-024) confirmed) and fan-out discovery tools; lookups are bounded by window sizes.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: after the classes of Q175 are agreed, add a table per class with input bounds, rows/bytes touched and typical response size, taken from the harness proposed under Q181 rather than estimated.

**Validation.** Per-class table generated from the measurement harness over fixtures and checked against the enforced limits.

**Related questions.** [Q175](#q175), [Q177](#q177), [Q179](#q179), [Q181](#q181)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q177"></a>

### Q177 — What proportions of lightweight, medium, and computationally expensive operations are expected under realistic usage?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `INSUFFICIENT` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No expected operation mix is stated and no usage data is collected, so it cannot be established; nothing exists to implement (not implemented). Insufficient evidence; resolving needs the product owner's usage assumptions.

**Current state (fact).**

No repository document gives proportions of lightweight, medium or expensive operations. Telemetry is in-process only: per-tool call counts and latency buckets (10, 50, 250, 1,000, 5,000, 30,000 ms) with no caller identity and no persistence (`crates/tn-observability/src/metrics.rs:31-137`, `docs/04-ops-reference/OBSERVABILITY.md:80-116`), so real usage cannot be reconstructed from past runs. The servers are unpublished (first release not yet executed, #55), so no field usage exists. The classification of a call as light or heavy can be inferred from code (cache hit and window reads are light; cold file read and fan-out are heavy) but proportions are not established.

**Evidence.**

- code — `crates/tn-observability/src/metrics.rs:31-137` — In-process per-tool counters and latency buckets, nothing persisted.
- doc — `docs/04-ops-reference/OBSERVABILITY.md:80-116` — Describes the process-wide metrics and bucket boundaries.
- issue — [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55) — First release has not executed, so there is no published usage.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 hits, none a benchmark (IP-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, load test or latency budget is present.

**Assessment.**

Not established. Any proportion offered would be invented. The audit environment cannot reach the portals so no representative session could be run.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: state a usage hypothesis as an explicit assumption (for example a typical assistant session as a short search-then-read sequence) and revisit it once an opt-in evaluation harness (#83) records tool sequences; do not publish numbers until measured.

**Validation.** Usage hypothesis document, then compare with opt-in evaluation-harness traces.

**Related questions.** [Q175](#q175), [Q176](#q176), [Q178](#q178)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q178"></a>

### Q178 — What latency targets should apply to each operation class, and should targets differ for lookups, analytical queries, and multi-dataset operations?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No latency targets are written anywhere (undecided, not implemented); verified by absence searches.

**Current state (fact).**

There are timeouts, not targets: outbound connect 10 s and request 60 s (INS 180 s), tool deadline 600 s (`crates/tn-mcp-common/src/instrument.rs:139`), `search` budget 20 s and `list_portals` wait 3 s (`crates/tn-ckan-server/src/server.rs:1469-1477`). A first-response test demands `tools/list` within 5 s while every portal is blackholed (`servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe`, passed in the baseline run). The only latency numbers in the repository describe portals, not this system: baseline p50/p95 of 178/336 ms (agridata) and 173/180 ms (transport) on 2026-08-15 (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:519-535`, `fixtures/portals/characterisation-2026-08-15.json:15-24`). `docs/MCP-Server-Engineering-Handbook.md:245-262` offers a generic performance checklist without numbers. No per-class target, SLO or budget exists; the per-call deadline a client can rely on is an open owner decision (#68 item 15).

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:139` — 600 s tool deadline; a backstop, not a target.
- code — `crates/tn-ckan-server/src/server.rs:1469-1477` — 3 s list_portals wait and 20 s search budget.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` — The real binary answers tools/list within 5 s while portals never answer.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:519-535` — Portal latency characterisation, not system latency.
- doc — `docs/01-program/TESTING-STRATEGY.md:10-22` — States that load is not tested 'on purpose' because there is no deployment to size against; bounds are enforced rather than measured.
- absence — `grep -rniE "latency (target|budget|objective)|\bSLO\b|p95" docs Claude.md CONTRIBUTING.md README.md --include=*.md | grep -v docs/09-archive` — Two hits, both in docs/04-ops-reference/KNOWN-LIMITATIONS.md (lines 523 and 542) describing measured portal latency; no latency target, budget or SLO for this system.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decisions issue, item 15 'Deadlines and budgets' is still unticked: what per-call deadline a client should be able to rely on (e.g. 60 s) and what per-call response size results should target.

**Assessment.**

Fact: no target exists. Inference: because worst-case latency is not bounded by retries ([CR-036](code-review.md#cr-036): up to about 5 minutes per CKAN request and 15 minutes for INS in arithmetic from constants, versus a 600 s deadline), a target cannot be met under degradation today. Differentiating lookups from analytical and multi-dataset operations is a product decision; stated client timeouts (about 60 s default in some SDKs, see `docs/01-program/COMPATIBILITY.md:225-243`) are a constraint to design against.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (unapproved): set separate targets for cache-hit or small lookups, cold catalogue calls, cold file reads and fan-out tools, each stated for warm and cold, plus a maximum worst-case bound under degradation that sits below common client timeouts or relies on progress notifications. Owner approves numbers only after measurements exist.

**Validation.** Targets written, then asserted in the harness; degraded-portal test shows worst case within the bound.

**Related questions.** [Q175](#q175), [Q179](#q179), [Q180](#q180), [Q177](#q177)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149) Retries of one upstream request share an overall time budget shorter than the tool deadline — Bug P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q179"></a>

### Q179 — How should the end-to-end latency budget be divided among request processing, query planning, data retrieval, computation, transformation, serialization, and response delivery?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No latency budget division is documented (undecided). Several stages are structurally bounded (partial); verified by tracing the call path; no per-stage measurement exists.

**Current state (fact).**

The call path is: remote edge checks and rate limit, rmcp parse, `dispatch` argument checks, handler, outbound HTTP with retry and per-host rate limiting, parse on the blocking pool, sanitising, envelope build, a response-size check by serialisation, then rmcp serialisation and write (`crates/tn-mcp-common/src/instrument.rs:196-215`, `:688-738`; `crates/tn-mcp-remote/src/serve.rs:455-482`). There is no query planner: handlers translate arguments to CKAN or INS requests directly. Stage time budgets exist only for outbound waits and parse (30 s slot wait, 30 s run, `crates/tn-mcp-common/src/blocking.rs:40-56`). Metrics record total per-tool time in buckets, not per stage (`crates/tn-observability/src/metrics.rs:31-137`). Review finding [CR-115](code-review.md#cr-115) (CONFIRMED) notes JSON bodies up to 32 MiB are deserialised on the async worker (`crates/tn-http/src/client.rs:304-311`). Division of a budget among stages: not established.

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:196-215` — Argument checks before the handler runs.
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — Post-handler response-size check.
- code — `crates/tn-mcp-common/src/blocking.rs:40-56` — The only stage budgets: parse slot wait and run.
- code — `crates/tn-http/src/client.rs:304-311` — JSON decode inline on the async worker.
- code — `crates/tn-observability/src/metrics.rs:31-137` — Metrics per tool total, not per stage.
- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — Remote edge stages before rmcp: authentication, global rate-limit check, timed body, then the MCP service.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:519-535` — Portal latency characterisation (upstream, not this system).

**Assessment.**

Inference: for portal-backed calls the upstream round trip and retry waits dominate by construction (the code does no local planning or computation beyond parsing), but this has not been measured; sequential portal baselines were 178/336 ms (agridata) and 173/180 ms (transport) p50/p95 on 2026-08-15 (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:519-535`), and the national catalogue showed a stall at concurrency 24 with p50 15,189 ms on 2026-08-15, recorded as an open observation (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:553-557`).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add per-stage timing to the existing tracing spans (edge, argument checks, upstream wait, parse, serialisation) and derive the budget from measured data; fix [CR-023](code-review.md#cr-023)/F03 first since they move upstream-wait. Owner: Technical Lead for the instrumentation; Product Owner for the targets.

**Validation.** A trace or metric per stage on fixtures; a budget table checked by the harness.

**Related questions.** [Q178](#q178), [Q185](#q185), [Q176](#q176)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q180"></a>

### Q180 — How should performance objectives differ for cold requests, repeated requests, warm sessions, and first-time access to a dataset?

| Field | Value |
|---|---|
| Subcategory | 12.1 Workload characteristics and performance objectives |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No objectives for cold, repeated, warm or first-time access are stated (undecided). Mechanisms that make repeated access cheaper exist for some paths only (partial); verified by tracing the cache code.

**Current state (fact).**

Differences between access types come from caches, not objectives. Parsed spreadsheets, INS catalogue and dimension elements, Interior listing and pages, and Environment workbooks are cached with freshness plus stale grace (for example 24 h plus 24 h and 64 entries or 256 MiB for CKAN files, `crates/tn-cache/src/policy.rs:146-183`, `crates/tn-ckan-server/src/rows.rs:1097-1110`); concurrent callers of one key share one fetch. Not cached: CKAN metadata, DataStore rows, PDFs, INS observations, fan-out discovery results (current-state description; `crates/tn-ckan-server/src/climate.rs:530-539`). A repeated file read still starts with an uncached `resource_show` before the cache is consulted (`crates/tn-ckan-server/src/rows.rs:398`, `:462-470`; review finding [CR-023](code-review.md#cr-023), CONFIRMED). A stale value is served only after the refresh has failed, so a degraded portal makes every post-TTL read wait the full retry window (`crates/tn-cache/src/cache.rs:540-650`; [CR-014](code-review.md#cr-014), CONFIRMED). First-time access to a dataset has no warm-up: nothing is ingested ahead of a request; the only start-up work is a capability probe per portal, and the server answers `tools/list` before any portal answers (`servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe`). Warm sessions: HTTP mode is stateless, so there is no session warmth; the caches are process-wide. Cold versus warm timing: not measured.

**Evidence.**

- code — `crates/tn-cache/src/policy.rs:146-183` — Freshness and grace policies per cache.
- code — `crates/tn-ckan-server/src/rows.rs:398` — resource_show awaited before the cache lookup.
- code — `crates/tn-ckan-server/src/rows.rs:462-470` — Cache get_or_refresh with download plus parse inside the refresh.
- code — `crates/tn-cache/src/cache.rs:540-650` — Stale is served only after refresh failure.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` — Start-up does not block on portals.
- code — `crates/tn-ckan-server/src/rows.rs:1097-1110` — Parsed-file cache: parsed_files policy, 64 entries, 256 MiB byte budget.
- test — `tests/conformance/tests/cache_freshness.rs::every_cache_site_surfaces_staleness` — Source-level check that every cache site reports the age of what it serves (passed in baseline run); it does not time cold versus warm calls.

**Assessment.**

Fact: warm and cold paths differ structurally but there is no objective, and a 'repeated request' for a file still costs one upstream call, so it is not a pure warm path. Cold file reads can reach minutes (download up to 32 MiB, retried, then parse). Inference: objectives that distinguish cold from warm only make sense after the two defects above are addressed.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define cold and warm objectives per class (see Q178); fix the metadata-before-cache ordering and add a fresh-while-stale policy (serve stale within grace and refresh in the background) as options for the Technical Lead; trade-off is staleness versus latency, which affects the freshness promise to users (Data Steward input).

**Validation.** Harness runs the same call cold then warm and reports both; a test shows a warm repeat makes no upstream call when the cache is fresh.

**Related questions.** [Q178](#q178), [Q182](#q182), [Q079](07-workflow-orchestration-results-and-failure-semantics.md#q079)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#280](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/280) Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## 12.2 Protocol and request-processing efficiency

<a id="q181"></a>

### Q181 — What latency, throughput, connection-reuse, and resource-overhead differences are observed across the MCP transports and connection patterns selected for support, using representative client workloads?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `DECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The supported transports (stdio and Streamable HTTP, no HTTP+SSE) and the choice not to load-test are documented decisions (decided); no transport measurement exists (not implemented); absence verified by search.

**Current state (fact).**

Two transports are supported: standard input and output, and Streamable HTTP in stateless mode with plain JSON responses; the older HTTP+SSE transport is a closed decision not to implement (`crates/tn-mcp-remote/src/serve.rs:185-210`, `docs/01-program/TRANSPORTS.md:33-37`). No document or test reports latency, throughput, connection reuse or resource overhead for either. `docs/01-program/TESTING-STRATEGY.md:10-22` states load is not tested on purpose. Tests prove function over HTTP (`tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http`, `::an_initializing_client_still_calls_over_http`, both passed in the baseline run) and the edge's limits (`crates/tn-mcp-remote/tests/edge.rs`), not speed. Remote edge limits: one global token bucket (default 10 rps, burst 20), 512 connections, 4 MiB body (`crates/tn-mcp-remote/src/serve.rs:215-226`, `crates/tn-mcp-remote/src/config.rs:210`). Outbound connection reuse is whatever reqwest does by default; no pool or HTTP/2 setting is made (grep in `crates/tn-http/src` finds only the client builders at `client.rs:948` and `tls.rs:540`). Observed differences: none.

**Evidence.**

- doc — `docs/01-program/TRANSPORTS.md:33-37` — Closed decision: Streamable HTTP is the only remote transport; HTTP+SSE will not be implemented.
- test — `tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http` — Function over HTTP for a 2026-07-28 client.
- test — `tests/conformance/tests/remote_lifecycle.rs::an_initializing_client_still_calls_over_http` — Function over HTTP for an initializing client.
- code — `crates/tn-mcp-remote/src/serve.rs:185-210` — Stateless Streamable HTTP configuration.
- code — `crates/tn-mcp-remote/src/config.rs:210` — 512-connection cap.
- absence — `grep -n "pool_\|http2\|tcp_keepalive" crates/tn-http/src/*.rs` — No pool or keepalive tuning; defaults only.
- doc — `docs/01-program/TESTING-STRATEGY.md:10-22` — States that load is not tested 'on purpose' because there is no deployment to size against; bounds are enforced rather than measured.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 hits, none a benchmark (IP-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, load test or latency budget is present.
- code — `crates/tn-mcp-remote/src/serve.rs:215-226` — One RateLimiter::direct per listener (global bucket), not per client.

**Assessment.**

The only transport measurements in the repository are of upstream portals. Review finding [CR-154](code-review.md#cr-154) (CONFIRMED): TESTING-STRATEGY justifies not load-testing by citing 'per-client RPS and burst caps in remote mode', but the edge limiter is one global bucket per listener, so that sentence is wrong (`crates/tn-mcp-remote/src/serve.rs:222-225`, `:467`). Inference: stdio avoids HTTP overhead and the edge; HTTP adds auth, rate limit and JSON framing, but the size of that is unknown. Infrastructure sizing is out of scope; only the application-level overhead is in question here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: build the harness described in the gap (stdio and HTTP, same fixtures, representative call sequences) and report latency, throughput, memory and connection counts; correct the TESTING-STRATEGY wording. Keep the 'no load test without a deployment target' decision for throughput claims, but allow relative comparisons.

**Validation.** Harness output for both transports on one commit; TESTING-STRATEGY text matches the code.

**Related questions.** [Q182](#q182), [Q183](#q183), [Q185](#q185), [Q186](#q186), [Q062](06-data-representation-query-model-and-analytical-execution.md#q062)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q182"></a>

### Q182 — Should request processing be stateless or session-aware, and what processing costs or efficiencies arise from maintaining session context?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Stateless processing is stated as a rule in the transport and compatibility documents (decided) and sessions are switched off in code (implemented); calls over HTTP pass in the conformance suite (test verified for behaviour, not for cost).

**Current state (fact).**

Over HTTP, sessions are off: `legacy_session_mode = false` and plain JSON responses (`crates/tn-mcp-remote/src/serve.rs:185-210`). `docs/01-program/TRANSPORTS.md:78-92` lists 'No transport-bound state' as a surviving principle and `docs/01-program/COMPATIBILITY.md:41-44` states the 2026-07-28 revision is stateless with no `initialize`. With sessions off (inference from the configuration), a stateless server cannot tie `notifications/cancelled` to a call, so such a notification is answered 202 and ignored, and cancellation relies on closing the connection (`docs/01-program/COMPATIBILITY.md:244-250`). `StreamableHttpService` is still given a `LocalSessionManager` object (`serve.rs:206`), which holds no sessions with legacy mode off (inference from the configuration, not exercised). Server state that persists across requests is process-wide: caches, registry health, metrics. Costs of session context were not measured; none is maintained.

**Evidence.**

- code — `crates/tn-mcp-remote/src/serve.rs:185-210` — Sessions off, JSON responses.
- doc — `docs/01-program/TRANSPORTS.md:78-92` — Principle: no transport-bound state.
- doc — `docs/01-program/COMPATIBILITY.md:41-44` — 2026-07-28 is stateless; older clients initialize.
- test — `tests/conformance/tests/remote_lifecycle.rs::a_modern_client_discovers_and_calls_over_http` — Stateless discover-and-call works over HTTP.
- test — `tests/conformance/tests/remote_lifecycle.rs::an_initializing_client_still_calls_over_http` — Older clients still work.
- doc — `docs/01-program/COMPATIBILITY.md:244-250` — Cancellation consequence of statelessness.

**Assessment.**

Trade-off visible in the repository: stateless operation costs a repeated capability exchange for clients that initialize on every connection (mitigated for modern clients by `server/discover` caching hints, see Q183) and loses cancel-by-notification and server-to-client notifications over HTTP; it gains any-instance routing and no per-session memory. The size of either effect is unmeasured. Multi-step analytical workflows carry no server context, so the model re-sends parameters each call.

**Target recommendation (proposal, not an approved decision).**

No change proposed because the decision is documented, consistent across code and docs, and tests pass. Revisit only if a feature needs server-side session state (for example long-running tasks, see Q186); the cost comparison belongs to the harness of Q181.

**Validation.** Remote lifecycle conformance tests stay green; a harness comparison would quantify the cost.

**Related questions.** [Q181](#q181), [Q183](#q183), [Q186](#q186), [Q065](06-data-representation-query-model-and-analytical-execution.md#q065)

**GitHub work.**

No issue: The decision is documented and implemented and tested; a quantitative session-versus-stateless cost comparison is covered by the harness gap under Q181, not a separate defect.

---

<a id="q183"></a>

### Q183 — What repeated initialization, capability-negotiation, discovery, or schema-exchange work occurs in real client workflows, and how much latency and payload overhead does it add?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Cache hints on discovery are set as a documented rule (decided); they reach only 2026-07-28 clients and no overhead was measured (partial); verified by code and passing tests, overhead not established.

**Current state (fact).**

Discovery payloads are `tools/list` and `server/discover`, both compiled-in and identical for every caller, marked `ttlMs: 300000` and `cacheScope: public` (`crates/tn-mcp-common/src/surface.rs:53-88`; `docs/01-program/COMPATIBILITY.md:55-70`; tests `a_modern_client_is_told_the_surface_is_cacheable` and `surface::tests::a_tool_list_is_complete_and_public_for_five_minutes`, both passed). Clients on revisions before 2026-07-28 receive neither field, so such clients may repeat the handshake and list on each connection; whether real clients do so was not observed. A stateless HTTP server answers each `initialize` or `discover` independently. Payload size is bounded by a test: tools/list may not exceed 61,000 bytes for `tn-opendata-mcp`, 15,000 for INS, 7,000 for Environment, 13,000 for Interior; a comment records the bundled server at 60,313 bytes on 2026-12-11 (`tests/conformance/tests/protocol.rs:570-603`, test `every_tool_list_fits_its_budget` passed). Latency of the exchange: not measured. Real client workflows: not observed (no client traces in the repository).

**Evidence.**

- code — `crates/tn-mcp-common/src/surface.rs:53-88` — tool_list and discovery carry ttl 300000 and public scope.
- test — `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget` — Tool list size is capped per server.
- code — `tests/conformance/tests/protocol.rs:570-586` — The byte budgets and the recorded 60,313-byte size.
- test — `tests/conformance/tests/client_simulation.rs::a_modern_client_is_told_the_surface_is_cacheable` — Cache hints present at 2026-07-28 and absent before.
- doc — `docs/01-program/COMPATIBILITY.md:55-70` — Rationale for five minutes.
- absence — `grep -rniE "latency|elapsed|Instant" tests/conformance/tests/client_simulation.rs tests/conformance/tests/protocol.rs` — No timing of the handshake or list; only size is checked.

**Assessment.**

The largest repeat payload is the bundled server's tool list (about 60 KB compact JSON, per the test comment), which a client that forwards definitions to a model pays for in tokens as well as bytes; the INS, Environment and Interior lists are 15 KB or less by budget. Review the ordering: lists are sorted so client caches stay valid (`protocol.rs` sorted-list test near line 323). The headroom of the bundled server under its budget is small (about 700 bytes if the comment still holds; not re-measured).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: measure handshake time and bytes per revision in the harness (Q181); decide whether to ship smaller default surfaces (the single-portal binaries already exist) rather than raising the budget for the bundle.

**Validation.** Harness prints handshake and list latency and bytes for each protocol revision; budget test stays.

**Related questions.** [Q181](#q181), [Q182](#q182), [Q184](#q184), [Q185](#q185)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q184"></a>

### Q184 — How should static, dynamic, and context-dependent capability discovery be balanced to reduce discovery overhead as the catalog grows?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** How to balance static, dynamic and contextual discovery as the catalogue grows is not decided; only static discovery with a size budget exists (partial); the budget and cache hints are test verified.

**Current state (fact).**

Discovery is entirely static: tools are compiled in, `tools/list` is one complete page with no cursor, and no server declares `listChanged` (`crates/tn-mcp-common/src/surface.rs:53-88`, `crates/tn-mcp-common/src/identity.rs:96`). There is no dynamic or per-caller discovery (no tool differs by caller, current-state description) and no search-based tool loading. Growth is controlled by a per-server size cap on the list (`tests/conformance/tests/protocol.rs:570-603`, test `every_tool_list_fits_its_budget`) and by splitting into eight servers so a client can connect only to the portals it needs (`servers/` directory). The data side has its own discovery mechanisms (a `list_portals` tool, `search`, theme and organisation listings), which are tool calls rather than capability discovery. The bundled `tn-opendata-mcp` is the largest at 20 tools and sits close to its cap.

**Evidence.**

- code — `crates/tn-mcp-common/src/surface.rs:53-88` — Single complete page, cached for five minutes.
- code — `crates/tn-mcp-common/src/identity.rs:96` — Only the tools capability is declared, no listChanged.
- test — `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget` — Size cap per server.
- code — `crates/tn-ckan-server/src/server.rs:354-1206` — 20 tools on the bundled server.
- doc — `docs/MCP-Server-Engineering-Handbook.md:245-262` — Handbook advises limiting tools per surface and deferred loading; not a project decision.

**Assessment.**

The handbook text is advice, not a decision of this project. With a static list and a test cap, growth forces a visible decision at the cap; there is no policy for what to do then (split a server, paginate, defer, or add tool search). Pagination is permitted by the protocol but not used.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record a growth policy: keep static lists per focused server, split before raising a cap, and treat tool-search or deferred loading as an option only if a client population needing it is evidenced. Owner decides trade-off between one bundled server and focused binaries.

**Validation.** A written policy plus the existing budget test referencing it.

**Related questions.** [Q183](#q183), [Q175](#q175), [Q181](#q181)

**GitHub work.**

- [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q185"></a>

### Q185 — What overhead is introduced by JSON-RPC parsing, schema validation, parameter normalization, serialization, and deserialization, and which stages merit optimization?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No stage-level overhead is measured or targeted (undecided); the stages exist and one is bounded (partial); verified by code reading, not by timing.

**Current state (fact).**

Stages: JSON-RPC framing and parsing are done by rmcp (a dependency; not modified by this project); `dispatch` then checks argument names against the tool's schema, clamps counts and refuses out-of-range numbers (`crates/tn-mcp-common/src/instrument.rs:196-215`, `:486-551`); handlers deserialise portal JSON (`crates/tn-http/src/client.rs:304-311`); results are sanitised and wrapped in an envelope; the response is serialised once by `serialized_len` through a counting sink that stops at the 1 MiB ceiling, then serialised again by rmcp for the wire (`crates/tn-mcp-common/src/instrument.rs:688-738`, `:756-790`), and the structured content is mirrored as text, so a result is held in more than one form. None of these stages is timed or benchmarked (no benches; CODE-28 in `docs/07-reference/AUDIT-2026-11-27.md:1772` records this and an unnecessary input copy in `crates/tn-tabular/src/parse.rs`, review finding [CR-024](code-review.md#cr-024)). A JSON body up to 32 MiB is decoded on the async worker ([CR-115](code-review.md#cr-115), CONFIRMED, with the stall stated as inference by the reviewer). Which stages merit optimisation: not established.

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:196-215` — Argument policing before the call.
- code — `crates/tn-mcp-common/src/instrument.rs:756-790` — Counting serialisation used for the size check.
- code — `crates/tn-http/src/client.rs:304-311` — Inline serde_json::from_slice on the async worker.
- doc — `docs/07-reference/AUDIT-2026-11-27.md:1772` — CODE-28: no benchmarks, input copy.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 hits, none a benchmark (IP-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, load test or latency budget is present.
- test — `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch` — The response-size stage refuses an oversize result (passed); correctness, not cost.
- code — `crates/tn-mcp-common/src/instrument.rs:588-590` — structured_content is re-serialised into a text content block, so each result is carried twice.

**Assessment.**

Inference: for small results these stages are negligible next to an upstream round trip; for results near 1 MiB and for large file parses the double serialisation, text mirror and parse copy matter. Neither claim is measured. Priority candidates by reasoning: parse-copy and inline decode of large bodies.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: benchmark the five stages on fixture sizes (small, 100 KB, near 1 MiB) as part of the harness and only then optimise; CODE-28 already proposes benches for tn_tabular::parse and the sanitiser.

**Validation.** Criterion or divan benches for parse, sanitise and serialise report throughput; flamegraph on a 1 MiB result.

**Related questions.** [Q179](#q179), [Q181](#q181), [Q183](#q183)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q186"></a>

### Q186 — For operations whose response behavior is defined by the MCP interaction design, what latency, memory, payload, and client-perceived responsiveness effects result from progressive responses, streaming, progress notifications, and long-running task patterns?

| Field | Value |
|---|---|
| Subcategory | 12.2 Protocol and request-processing efficiency |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Progress notifications and cancellation are documented as the long-call design (decided) and work in tests (test verified); streaming of partial results and the task pattern are not implemented (partial); effects on latency, memory and payload were not measured.

**Current state (fact).**

A call with `_meta.progressToken` receives `notifications/progress` every 5 s with a phase message, none if it answers sooner (`crates/tn-mcp-common/src/progress.rs:42-46`, `docs/01-program/COMPATIBILITY.md:225-243`; test `a_long_call_reports_progress_before_its_result`, passed). Over HTTP, responses are plain JSON, with rmcp falling back to an event stream when a notification precedes the result (comment at `crates/tn-mcp-remote/src/serve.rs:185-210`; behaviour of that fallback not exercised by this audit). Results are never streamed in parts: a tool returns one complete result of up to 1 MiB or is refused (`crates/tn-mcp-common/src/instrument.rs:688-738`); paging is by `limit`/`offset`. The task (`CallToolResponse::Task`) and input-required variants are not used by any server (`instrument.rs:701`). A call runs up to a 600 s deadline (`instrument.rs:139`). The progress write is awaited inside the select arm, so while it is written the call, deadline and cancellation are not polled (`instrument.rs:262-275`). Latency, memory and payload effects: progress adds about 120 small messages over a 10-minute call by the code's own comment; client-perceived responsiveness was not measured, only that clients which reset timeouts on progress can wait (`COMPATIBILITY.md:238-243`, documented, not observed).

**Evidence.**

- test — `tests/conformance/tests/instrumentation.rs::a_long_call_reports_progress_before_its_result` — At least three progress notifications for a 1.5 s call, same token, in order.
- code — `crates/tn-mcp-common/src/progress.rs:42-46` — Five second heartbeat constant.
- doc — `docs/01-program/COMPATIBILITY.md:225-243` — Progress, cancellation and deadline design for long calls.
- code — `crates/tn-mcp-common/src/instrument.rs:262-275` — Progress write awaited in the select arm.
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — Whole result or refusal; no partial streaming.
- absence — `grep -rniE "CallToolResponse::Task|InputRequired" --include=*.rs crates servers` — Two hits, both comments: instrument.rs:701 (no server returns InputRequired or Task) and lib.rs:12 (module doc). No code constructs either variant.
- test — `tests/conformance/tests/instrumentation.rs::a_call_the_client_cancels_is_dropped` — Cancellation drops the call (passed).
- test — `tests/conformance/tests/instrumentation.rs::a_call_past_its_deadline_is_answered_and_stopped` — Deadline answers and stops a long call (passed).

**Assessment.**

The design mitigates client timeouts, which a doc entry says caused calls to fail before 2026-12-08 for the TypeScript SDK's 60 s default. The remaining client-perceived cost is that a long file read returns nothing until it ends; a task or partial-result pattern would help but needs session or storage state that the stateless design forgoes. The unpolled progress write is a minor liveness risk (inference: a stuck writer would delay deadline handling).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep progress heartbeats; measure client-perceived time on a slow-file fixture; consider rejecting oversize file reads earlier or adding paging over parse results before adopting tasks; revisit tasks only with evidence from client support.

**Validation.** Test shows deadline honoured with a stalled progress writer; harness records time-to-first-notification and total.

**Related questions.** [Q182](#q182), [Q181](#q181), [Q178](#q178)

**GitHub work.**

- [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180) A client that stops reading progress notifications cannot hold a tool call past its deadline — Engineering P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## 12.3 Invocation topology and interaction efficiency

<a id="q187"></a>

### Q187 — Across representative agent workflows, how many MCP round trips and repeated calls are caused by the current tool decomposition, and where does measurement show avoidable interaction overhead?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document sets interaction-efficiency targets and nothing measures them, so decision is UNDECIDED and measurement is NOT_IMPLEMENTED; the call paths were traced in code and the absence was searched, hence CODE_VERIFIED; a fixture-based harness can resolve it.

**Current state (fact).**

**No measurement of MCP round trips or repeated calls exists.** There is no benchmark or load test in the repository and no performance budget (absence grep below); TESTING-STRATEGY.md records that load testing is deliberately absent ([docs/01-program/TESTING-STRATEGY.md:14-24]). What can be stated is the call structure read from the code (an enumeration, not a measurement).

- The server exposes 20 tools (bundle) of one-entity granularity: `search_tunisian_open_data` returns dataset summaries without resource ids (`crates/tn-ckan-server/src/catalog.rs:510-545`); `get_dataset_metadata` returns resources with id, `datastore_active` and an `access` hint (`catalog.rs:747-770`).
- By code path, reading rows from a DataStore resource is: search, get_dataset_metadata, optionally get_resource_schema, then query_tabular_dataset; the latter two each begin with their own uncached `resource_show` (`rows.rs:211`, `server.rs:995`). For a file resource, query_tabular_dataset returns a not-queryable answer naming read_tabular_resource, which repeats `resource_show` (`rows.rs:398`) before consulting its cache.
- Climate: `list_climate_stations` issues one package_search plus one read per station; `get_climate_observations` repeats the station index search on every call (`climate.rs:525-560`, `:650-740`).
- Paging a `find_*` listing repeats the whole upstream read per page (issue #93).

Per-tool call counts and latencies exist only as in-process counters (`tn-observability` metrics), not tied to workflows.

**Evidence.**

- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.
- doc — `docs/01-program/TESTING-STRATEGY.md:14-24` — States load testing is deliberately absent because 'there is no deployment to size against'; bounds are enforced rather than measured. It decides on load tests only; nothing in it addresses interaction counts, latency or data-layout benchmarks.
- code — `crates/tn-ckan-server/src/catalog.rs:510-545` — Search summaries carry formats, resource_count and datastore_resource_count but no resource ids.
- code — `crates/tn-ckan-server/src/catalog.rs:747-770` — ResourceSummary (from get_dataset_metadata / get_resource_schema) carries id, format, datastore_active, size, url and an 'access' hint naming the next tool.
- code — `crates/tn-ckan-server/src/rows.rs:204-300` — query_rows: resource_show (line 211) then, only if datastore_active, one datastore_search with filters, fields, text, sort, offset and limit passed to the portal; nothing cached.
- code — `crates/tn-ckan-server/src/rows.rs:386-470` — read_tabular: resource_show (398) before the cache lookup (462); cache key tabular-{resource_id}[-sheet-hash] (424-431); get_or_refresh downloads and parses on a miss.
- code — `crates/tn-ckan-server/src/climate.rs:650-740` — get_climate_observations: station_index (package_search of 100 rows) on every call, then an optional vocabulary read, then one datastore_query of 2,000 rows sorted by date descending.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item 'Each page re-reads the portal (review SEC-07, API-05)': following next_offset through a find_* listing or next_page through a PDF repeats the whole upstream read; proposed next step is a few-minute listing cache in tn_cache keyed without offset and limit.

**Assessment.**

Inference: the decomposition costs at least three tool calls to get from a query to rows and duplicates `resource_show` across tools, but how much of that is avoidable overhead versus useful grounding for the model cannot be stated without measurement; no numbers are claimed. The prior audit and review [CR-023](code-review.md#cr-023) identify the duplicated metadata read. Sequential model-driven steps also each pay the per-host token bucket (5 rps default). Representative workflows are not defined anywhere in the repository.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define 5 to 8 representative agent workflows with the Product Owner (for example: find a dataset and read 50 rows; compare an INS indicator across regions; find transport stops near a point; read a PDF), record them as scripted fixtures, and measure tool calls, upstream requests and bytes per workflow with the harness in the gap. Decide targets only after the baseline exists. Alternative: rely on live characterisation only (rejected as non-deterministic and unreachable in CI).

**Validation.** Run the harness against the counting fake portal and publish per-workflow tool-call and upstream-request counts; review them with the Product Owner; re-run after any tool-surface change.

**Related questions.** [Q188](#q188), [Q189](#q189), [Q190](#q190), [Q192](#q192), [Q193](#q193), [Q198](#q198), [Q175](#q175), [Q176](#q176)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q188"></a>

### Q188 — Which operations should support batching so clients can retrieve multiple entities, records, or indicators in one invocation?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Batching exists only for INS indicators and no document decides which operations should batch (UNDECIDED, PARTIAL); the argument types were read and the absence of other multi-id arguments searched (CODE_VERIFIED); the choice needs an owner.

**Current state (fact).**

**One tool accepts several entities in one call.** `get_ins_observations` takes `indicators: Vec<String>` and sends all keys in one selection to INS (`crates/tn-ins-client/src/server.rs:206-216`, `:742-760`); an empty list is refused because it would request the whole cube (`:742-752`). Every other retrieval tool takes one identifier: `get_dataset_metadata` one dataset, `get_resource_schema`, `query_tabular_dataset` and `read_tabular_resource` one resource id, `fetch` one document id, `get_climate_observations` one station (`crates/tn-ckan-server/src/server.rs:875-1049`, `climate.rs:650-700`). A search for a batch-style API in non-test code finds nothing (absence grep). Some tools batch internally rather than by argument: the deep `search` asks all portals at once (`server.rs:1130-1175`), `list_climate_stations` reads every station and the `find_*` tools read every pinned resource. Output paging is by `limit`/`offset` windows, not by entity lists.

**Evidence.**

- code — `crates/tn-ins-client/src/server.rs:206-216` — get_ins_observations takes `indicators: Vec<String>`: several indicators in one call.
- code — `crates/tn-ckan-server/src/server.rs:875-900` — get_dataset_metadata takes one dataset slug or UUID (DatasetArgs).
- code — `crates/tn-ckan-server/src/rows.rs:60-100` — Row and file tools take one resource_id.
- code — `crates/tn-ckan-server/src/server.rs:1130-1175` — Deep search asks every registered portal concurrently via each_within (join_all with a per-portal 20 s budget; SEARCH_BUDGET at 1477, each_within at 1499-1520) and concatenates hits.
- code — `crates/tn-ckan-server/src/climate.rs:525-560` — list_climate_stations: one package_search plus one vocabulary datastore_search per matched station via join_all, uncached.
- absence — `grep -rniE 'batch' --include=*.rs crates servers | grep -viE 'test|//'` — 1 line only, a test name in tn-ins-client (an_indicator_with_no_attribution_fails_the_whole_batch); no batch-oriented argument or tool exists outside INS indicators.
- doc — `docs/01-program/TESTING-STRATEGY.md:14-24` — States load testing is deliberately absent because 'there is no deployment to size against'; bounds are enforced rather than measured. It decides on load tests only; nothing in it addresses interaction counts, latency or data-layout benchmarks.
- absence — `grep -rnE "pub [a-z_]+: (Option<)?Vec<String>" --include=*.rs crates servers | grep -v tests/` — Broader check for any list-valued field: the only list-valued tool arguments are INS `indicators` (tn-ins-client/src/server.rs:214) and the DataStore `fields` column selector (rows.rs:69); every other hit is an output struct. No multi-entity argument exists elsewhere.

**Assessment.**

Inference: the operations where several entities are naturally requested together are (a) resource schemas or metadata for all resources of one dataset, (b) several datasets from a search hit list, (c) observations for several climate stations, (d) INS indicators across several cubes (the tool is single-cube; `cube` is one string). Constraints: the shared per-host token bucket (5 rps default, INS 2 rps) bounds any server-side fan-out, the 1 MiB response limit and sanitiser row budget bound the output, and the MCP tool surface is golden-tested so any change is deliberate. A batch also changes partial-failure semantics (which items failed) that the envelope would need to carry.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: after the baseline from Q187 exists, shortlist batch candidates by measured call counts; likely first candidates are multi-resource schema/metadata for one dataset and multi-station climate observations, with a per-call cap, per-item success/failure in the envelope and the existing windows. Keep single-id tools as they are for simple calls. Alternative: leave decomposition as is and improve next-step hints (Q192). Trade-off: bigger responses against fewer round trips.

**Validation.** Decision record plus conformance tests: a batch request returns per-item results, partial failure is reported per item, and caps and the 1 MiB budget hold; measured call counts for the target workflows drop.

**Related questions.** [Q187](#q187), [Q189](#q189), [Q190](#q190), [Q192](#q192)

**GitHub work.**

- [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q189"></a>

### Q189 — For multi-dataset requests, when is internal server-side orchestration more efficient than a sequence of client-initiated tool calls?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Server-side orchestration exists in some tools but no document sets a rule for when to use it (UNDECIDED, PARTIAL); the paths were traced (CODE_VERIFIED, with one test of the fan-out); weighing efficiency against rate limits and budgets is an owner choice.

**Current state (fact).**

**Server-side orchestration exists case by case, with no stated rule.** The deep `search` fans out to every registered portal concurrently, each under a 20 s budget, and returns the portals that answered (`crates/tn-ckan-server/src/server.rs:1130-1175`, `:1467-1500`; test `search_asks_every_portal_at_once_and_keeps_the_ones_that_answer` passed). `list_climate_stations` issues one vocabulary read per station concurrently (`climate.rs:525-560`), agri schema inspection and `find_taxi_lines` do the same (`agri.rs:420-435`, `taxi.rs:255-270`), and `find_*` tools page sequentially through each pinned resource, up to 20 requests per resource (`places.rs:72-106`, `:476-585`). The comments state the aim: the climate vocabulary read exists so that a caller 'has not paid for a round trip' (`climate.rs:531-537`). These fan-outs go through the single per-host token bucket, which only delays requests (5 rps by default; some hosts have measured per-host profiles, e.g. 10 rps for catalog.data.gov.tn); they are uncached and outside single-flight (review [CR-018](code-review.md#cr-018), confirmed). Cross-source composition (a CKAN dataset with an INS indicator) is not orchestrated anywhere, and there is no query engine (absence in the architecture synthesis).

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:1130-1175` — Deep search asks every registered portal concurrently via each_within (join_all with a per-portal 20 s budget; SEARCH_BUDGET at 1477, each_within at 1499-1520) and concatenates hits.
- test — `crates/tn-ckan-server/src/server.rs::search_asks_every_portal_at_once_and_keeps_the_ones_that_answer` — Passed in test_all.log; shows the deep search fan-out and partial-answer behaviour.
- code — `crates/tn-ckan-server/src/climate.rs:525-560` — list_climate_stations: one package_search plus one vocabulary datastore_search per matched station via join_all, uncached.
- code — `crates/tn-ckan-server/src/agri.rs:420-435` — Agri schema inspection: one limit=0 datastore_query per candidate (window of INSPECT_LIMIT) via join_all.
- code — `crates/tn-ckan-server/src/taxi.rs:255-270` — find_taxi_lines: one datastore_query per matching line resource via join_all.
- code — `crates/tn-ckan-server/src/places.rs:72-106` — ROWS_PER_PAGE 1,000 and MAX_ROWS_PER_RESOURCE 20,000: at most 20 requests per resource per call; comment cites a resource of 8,148 rows.
- code — `crates/tn-http/src/client.rs:110-165` — PortalClientConfig default is 5 rps with burst 10 (110-115); one token bucket per host shared by every client for that host (135-165), so server-side fan-out is rate-delayed. Per-host RateProfile values in tn-http/src/rate.rs can differ (catalog.data.gov.tn is profiled at 10 rps, burst 20).
- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no composition or planning layer exists.

**Assessment.**

Inference: server-side orchestration saves model-visible round trips when the sub-requests are independent, small, bounded in number and likely to be needed together (station vocabularies, pinned-resource pages); it adds latency to a single call, holds the per-host bucket for other callers and can exceed client timeouts (review [CR-036](code-review.md#cr-036): worst-case latency is far above a client timeout). Client-initiated calls are better when the model may stop early, when results are large, or when items fail independently. The repository applies orchestration where the original author judged it so, without a criterion, and lacks single-flight and a cap on identical concurrent fan-outs.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write a short rule: orchestrate server-side only when (1) the number of upstream requests has a fixed small ceiling, (2) the results are needed in almost every follow-up, (3) the combined output fits the response window, (4) partial failure is reportable per item. Add single-flight or a short cache for fan-out tools (see Q190/Q191). Alternative: expose finer tools and let the model compose (more round trips, simpler server). Decide after Q187 measurements.

**Validation.** Decision record; conformance test for each orchestrating tool that asserts its upstream request ceiling with a counting fake portal and per-item partial-failure reporting.

**Related questions.** [Q187](#q187), [Q188](#q188), [Q190](#q190), [Q191](#q191), [Q175](#q175)

**GitHub work.**

- [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113) Decide which operations accept several identifiers per call and the per-call caps that apply — Decision P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q190"></a>

### Q190 — How will N+1 query patterns be avoided when an initial retrieval triggers many follow-up calls for related entities or records?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision on N+1 avoidance is recorded (UNDECIDED); some fan-outs are concurrent but none is cached or deduplicated, and listing pages re-read (PARTIAL); traced in code (CODE_VERIFIED); fixable and testable in code.

**Current state (fact).**

**Follow-up reads are issued as concurrent or sequential per-entity requests, uncached.** Patterns found:

- `list_climate_stations`: one `package_search` then one `datastore_search` per station (17 on agridata) with `join_all` (`crates/tn-ckan-server/src/climate.rs:525-560`).
- `get_climate_observations`: repeats the 100-row station search on every call, then one datastore read (`climate.rs:650-740`).
- Agri schema inspection and taxi lines: one request per candidate resource, concurrent (`agri.rs:420-435`, `taxi.rs:255-270`).
- `find_*` places: for each pinned resource, up to 20 sequential pages of 1,000 rows per call (`places.rs:72-106`, `:476-585`); each `next_offset` call repeats it (issue #93).
- Interior crawl: the listing index is built page by page once (up to 60 pages per locale) then cached (`interieur_server.rs:636-698`).

The fan-outs are not under cache single-flight, which covers the 7 `get_or_refresh` sites only (review [CR-018](code-review.md#cr-018)); the per-host bucket only delays them. Where batching is possible upstream it is used: DataStore queries pass filters and `fields` to the portal (`rows.rs:236-280`) and INS takes several indicators per request.

**Evidence.**

- code — `crates/tn-ckan-server/src/climate.rs:525-560` — list_climate_stations: one package_search plus one vocabulary datastore_search per matched station via join_all, uncached.
- code — `crates/tn-ckan-server/src/climate.rs:650-740` — get_climate_observations: station_index (package_search of 100 rows) on every call, then an optional vocabulary read, then one datastore_query of 2,000 rows sorted by date descending.
- code — `crates/tn-ckan-server/src/agri.rs:420-435` — Agri schema inspection: one limit=0 datastore_query per candidate (window of INSPECT_LIMIT) via join_all.
- code — `crates/tn-ckan-server/src/taxi.rs:255-270` — find_taxi_lines: one datastore_query per matching line resource via join_all.
- code — `crates/tn-ckan-server/src/places.rs:476-585` — find_* tools: for every pinned resource, page through datastore_search at 1,000 rows up to a 20,000-row ceiling, filter by name and distance in Rust, then window the merged list.
- code — `crates/tn-ckan-server/src/places.rs:72-106` — ROWS_PER_PAGE 1,000 and MAX_ROWS_PER_RESOURCE 20,000: at most 20 requests per resource per call; comment cites a resource of 8,148 rows.
- code — `crates/tn-html-crawl/src/interieur_server.rs:636-698` — Interior listing index crawled page by page the first time any search needs it (bounded at 60 pages per locale), then cached 12 h + 12 h per locale.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item 'Each page re-reads the portal (review SEC-07, API-05)': following next_offset through a find_* listing or next_page through a PDF repeats the whole upstream read; proposed next step is a few-minute listing cache in tn_cache keyed without offset and limit.
- code — `crates/tn-cache/src/cache.rs:540-624` — get_or_refresh: fresh hit returned; stale entry falls through to a refresh and is served only when the refresh fails; per-key single-flight with a detached refresh task.

**Assessment.**

The N is bounded by constants or by fixed upstream lists (station search capped at 100 packages, 17 stations observed per code comment; 25 agri inspections via INSPECT_LIMIT; the line resources of one taxi dataset, about twenty per the code comment and one when a governorate is named; 20 pages per resource via MAX_ROWS_PER_RESOURCE), so the pattern is bounded N+1 rather than unbounded; identical concurrent calls multiply the load because nothing deduplicates them (review [CR-018](code-review.md#cr-018)). Per-page re-reads in `find_*` are the most direct N+1-over-pages case. Inference: the fixed upstream tables (24 governorates, pinned resource ids) mean several of these results change rarely and are good candidates for a short cache.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) cache built listings and station indexes briefly in `tn_cache` with single-flight, keyed without offset and limit (as #93 proposes); (2) cache or reuse the station index between `list_climate_stations` and `get_climate_observations`; (3) add a counting-fake-portal test per fan-out tool asserting its request ceiling and that an identical second call issues none or fewer. Trade-off: a short staleness window against fewer portal reads; the cache policy document must be amended since it says CKAN metadata is never cached.

**Validation.** Counting-portal tests: paging a find_* listing issues one upstream read set; a second list_climate_stations within the TTL issues no per-station reads; concurrent identical calls collapse to one set.

**Related questions.** [Q187](#q187), [Q189](#q189), [Q191](#q191), [Q198](#q198)

**GitHub work.**

- [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q191"></a>

### Q191 — How can intermediate results be retained and reused across calls without repeatedly transferring or recomputing the same information?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Statelessness and the cache-policy table are written as policy in docs/05-architecture/state-and-cache-policy.md (DECIDED; the CKAN-metadata row records absence rather than a prohibition) but only parsed files, INS catalogue/dimensions and crawl indices are retained (PARTIAL); traced in code with one passed cache test (CODE_VERIFIED); the open listing-cache question is code work, not an owner decision.

**Current state (fact).**

**Retention is limited to a documented set of caches; there is no per-conversation state.** The servers are stateless: a call must be answerable on its own, and no continuity handle is used ([docs/05-architecture/state-and-cache-policy.md:14-24]). Retained: parsed spreadsheets by resource id (24 h + 24 h, 64 entries, 256 MiB), INS catalogue and dimension elements, Interior crawl index and raw dataset pages, Environment workbooks (`crates/tn-cache/src/policy.rs`, call sites in `rows.rs:424-431`, `server.rs:1250-1270`, `interieur_server.rs:636-698`). Cache entries are `Arc`, shared without copying, with per-key single-flight and stale-on-failure serving (`crates/tn-cache/src/cache.rs:540-624`; test `concurrent_misses_collapse_into_one_upstream_refresh` passed). Documented as not cached: INS observations (a requirement: downtime must fail clearly) and CKAN catalogue metadata and DataStore rows (the policy row reads 'Not implemented ... A cached listing would survive an outage, but none is built', so this is a recorded current state rather than a prohibition) ([docs/05-architecture/state-and-cache-policy.md:100-110], `:207-213`). Not retained and not addressed by the policy: built `find_*` listings, PDF text (pages re-read per page), station indexes, `resource_show`, and a failed expensive refresh is not remembered (review [CR-015](code-review.md#cr-015)). A cache hit on a file still costs one `resource_show` because the metadata call precedes the lookup (`rows.rs:398` before `:462`).

**Evidence.**

- doc — `docs/05-architecture/state-and-cache-policy.md:14-24` — Servers are stateless: 'A tool call must be answerable on its own'; anything a follow-up needs must be in the arguments, not a session. Continuity handles (requestState) are unused.
- doc — `docs/05-architecture/state-and-cache-policy.md:100-110` — Cache-policy table: parsed tabular files 24 h + 24 h; INS observations 'never' cached; CKAN catalogue metadata and DataStore rows 'never' cached ('every discovery call and row query goes to the portal').
- doc — `docs/05-architecture/state-and-cache-policy.md:207-213` — 'What is not cached': INS observations; CKAN catalogue metadata and DataStore rows (every search_tunisian_open_data, get_dataset_metadata and query_tabular_dataset call reaches the portal); anything partial.
- code — `crates/tn-cache/src/cache.rs:540-624` — get_or_refresh: fresh hit returned; stale entry falls through to a refresh and is served only when the refresh fails; per-key single-flight with a detached refresh task.
- test — `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` — Passed in test_all.log; concurrent misses on one key cause one upstream refresh (single-flight).
- code — `crates/tn-ckan-server/src/rows.rs:386-470` — read_tabular: resource_show (398) before the cache lookup (462); cache key tabular-{resource_id}[-sheet-hash] (424-431); get_or_refresh downloads and parses on a miss.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item 'Each page re-reads the portal (review SEC-07, API-05)': following next_offset through a find_* listing or next_page through a PDF repeats the whole upstream read; proposed next step is a few-minute listing cache in tn_cache keyed without offset and limit.
- code — `crates/tn-cache/src/policy.rs:146-183` — Preset TTLs and grace periods for parsed files (24 h + 24 h) and the INS catalogue (24 h + 12 h).

**Assessment.**

The design is coherent: complete values only, age always visible, bounded entries and bytes. Gaps: the metadata call in front of the file cache defeats offline hits, the key ignores portal and URL (cache key `tabular-{resource_id}`), nothing keyed to a conversation exists by design, and cache hits carry a call-time `retrieved_at` (code-verified in the architecture synthesis). Whether retaining CKAN metadata briefly is acceptable conflicts with the written 'never' row only for metadata; listings built from rows are not named in the policy. Caches are per process, so a shared remote deployment retains per process, not per conversation.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep statelessness; extend the policy table with an explicit row for built listings (short TTL, keyed without paging arguments) and for resource metadata (or move the freshness check behind the cache using last-modified), and remember expensive failures briefly (negative cache). Alternatives: explicit opaque handles via requestState (unused, adds integrity concerns documented in the policy); leave as is and accept re-reads.

**Validation.** Counting-portal tests for listing and PDF paging; a test that a second file read inside the TTL issues no metadata call or follows the documented freshness rule; policy table matches `presets` (existing documentation test).

**Related questions.** [Q190](#q190), [Q198](#q198), [Q187](#q187), [Q192](#q192)

**GitHub work.**

- [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q192"></a>

### Q192 — How should tool outputs provide enough information for the next step in an AI workflow while minimizing avoidable follow-up calls?

| Field | Value |
|---|---|
| Subcategory | 12.3 Invocation topology and interaction efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Next-step hints and counts exist in some outputs without a written output-content standard (UNDECIDED, PARTIAL); read in code (CODE_VERIFIED); the trade-off between size and follow-up calls is a product choice.

**Current state (fact).**

**Several outputs already carry next-step information.** `get_dataset_metadata` resources include id, `datastore_active`, size, URL and an `access` field naming which tool to use next (`crates/tn-ckan-server/src/catalog.rs:747-770`). A non-queryable DataStore query succeeds with a `next_step` naming `read_tabular_resource` and the download URL (`rows.rs:1-12` module doc, `:300-330`). Row and listing results give `next_offset`, totals (`total_rows_parsed`, `matched`) and caveats for partial coverage (`rows.rs:200-280`, `places.rs:596-660`). INS observation results report stratifying dimensions that were left unconstrained and the filters to pass (`tn-ins-client/src/server.rs:880-1000`). Gaps seen in code: search summaries show `datastore_resource_count` but no resource ids, so a second call is needed before any row read (`catalog.rs:510-545`); the deep `search` hits have no totals, offset or per-portal attribution beyond the id (`server.rs:1130-1202`); `get_resource_schema` reads schema through a one-row query and returns no row sample. Outputs are bounded by tool windows and the default output budget of 1 MiB, 1,000 rows and 4,000-character text (`crates/tn-mcp-security/src/budget.rs:28-34`). No test or document states a rule for how much a response should carry.

**Evidence.**

- code — `crates/tn-ckan-server/src/catalog.rs:510-545` — Search summaries carry formats, resource_count and datastore_resource_count but no resource ids.
- code — `crates/tn-ckan-server/src/catalog.rs:747-770` — ResourceSummary (from get_dataset_metadata / get_resource_schema) carries id, format, datastore_active, size, url and an 'access' hint naming the next tool.
- code — `crates/tn-ckan-server/src/rows.rs:1-14` — Module doc: a resource without a DataStore returns a successful structured answer with the download URL and names read_tabular_resource, 'a next step rather than a diagnosis'.
- code — `crates/tn-ckan-server/src/rows.rs:476-495` — Row window and next_offset computed from the parsed table; only the window is converted and sanitised.
- code — `crates/tn-ckan-server/src/server.rs:1130-1175` — Deep search asks every registered portal concurrently via each_within (join_all with a per-portal 20 s budget; SEARCH_BUDGET at 1477, each_within at 1499-1520) and concatenates hits.
- code — `crates/tn-ins-client/src/server.rs:800-880` — One data call per observation request, preceded by data_borders when only one year bound is given (806-815) and followed by data_borders when the result is empty (905-912); catalogue and dimension reads come from cache.
- code — `crates/tn-mcp-security/src/budget.rs:24-34` — Default output budget: 1 MiB response, 1,000 rows and 4,000 text characters; the comment explains a megabyte of JSON displaces the conversation, i.e. the size side of the trade-off.
- test — `crates/tn-ckan-server/src/rows.rs::a_non_queryable_resource_is_a_success_carrying_a_next_step` — Passed in test_all.log (rows::tests): a non-DataStore resource yields a successful result whose next_step names read_tabular_resource.

**Assessment.**

Next-step hints exist where the authors hit a dead end; no systematic criterion drives them. Larger outputs raise the model's context cost and the sanitiser budget limits them, so the trade-off is real and unmeasured. Inference: adding resource ids and the access hint to search summaries, or a small row sample to schema results, would remove one call in common workflows but enlarges every response; the measured effect on agent behaviour is not testable offline.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write an output-content standard (each tool names its likely next tool and the exact arguments carried over; counts and totals present wherever a window is applied) and evaluate two candidate changes against the baseline from Q187: resource ids in search summaries and a short sample in schema output. Trade-off: response size against round trips; keep within the 1 MiB budget.

**Validation.** Tool-surface golden tests updated for any new field; baseline workflow call counts before and after; review of the standard against every tool.

**Related questions.** [Q187](#q187), [Q188](#q188), [Q191](#q191), [Q175](#q175)

**GitHub work.**

- [#204](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/204) Evaluate resource ids in search summaries and sample rows in schema output against call counts — Investigation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## 12.4 Data layout and retrieval efficiency

<a id="q193"></a>

### Q193 — How do the physical data representations selected for the relevant workloads perform under representative benchmarks for scan volume, lookup latency, aggregation speed, memory use, and storage-to-compute overhead?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No benchmark exists and no decision on data layout beyond statelessness is recorded (UNDECIDED, NOT_IMPLEMENTED for the measurement); the representations were read and the absences searched (CODE_VERIFIED); measurable offline.

**Current state (fact).**

**There is no persistent physical data layout and no benchmark.** No database, search engine or index dependency exists (absence grep), nothing is ingested ahead of a request, and the only on-disk data is the optional INS catalogue cache and the drift baseline file. The in-memory representations are: parsed spreadsheets as row-major `Vec<Vec<Cell>>` with owned text cells and a column list (`crates/tn-tabular/src/table.rs:122-146`), weighed by `approximate_bytes` for the byte-bounded cache (`:181-205`); INS dimension elements as a tree walked linearly (`elements.rs:245-307`); the Interior index and raw pages as HTML strings; CKAN data as deserialised JSON models per call. The row-major table is windowed by `skip/take` (`rows.rs:476-495`), so lookups by value are not supported on parsed files at all (ReadArgs has only limit, offset and sheet, `rows.rs:84-101`). No scan-volume, lookup-latency, aggregation, memory or storage-to-compute measurement exists.

**Evidence.**

- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel' --include=Cargo.toml --include=*.rs crates servers Cargo.toml` — 2 lines, both the word 'misled' in comments: no database, index or search engine dependency exists.
- doc — `docs/05-architecture/repo-architecture.md:168-176` — 'Stateless by default: CKAN discovery and row queries hold nothing between calls'; the only stateful pieces listed are the INS catalogue, parsed spreadsheets and committed resource maps.
- code — `crates/tn-tabular/src/table.rs:122-146` — TabularTable stores rows as Vec<Vec<Cell>> (row-major, text cells owned strings) plus column definitions; no column index.
- code — `crates/tn-tabular/src/table.rs:181-205` — approximate_bytes weighs a table by cell capacity for the byte-bounded cache; documented as 'not for a hot path'.
- code — `crates/tn-ckan-server/src/rows.rs:84-101` — ReadArgs has only portal, resource_id, limit, offset and sheet: no column filter or lookup on parsed files.
- code — `crates/tn-ins-client/src/elements.rs:259-307` — Indicator search walks every element of the dimension tree and folds the name and full name of each element on every query; ranks by exact/prefix/contains; no precomputed index.
- code — `crates/tn-http/src/client.rs:610-650` — read_capped streams the body into memory up to the response cap.

**Assessment.**

Inference: for the workloads implemented (one parsed file at a time, windows of at most 500 rows, files capped at 100,000 rows and 32 MiB downloads) a row-major in-memory table is simple and adequate, but this is not measured. Memory is bounded by the cache budgets (256 MiB parsed files; 128 MiB INS elements), though downloaded bytes are held before a parse permit is granted (review [CR-024](code-review.md#cr-024)). Whether a columnar layout, a local store or pre-parsed files would help depends on workloads that do not exist yet (aggregations, joins); the product deliberately returns rows, not computed aggregates.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not change the layout now. Add the offline harness (gap) with memory and parse-time measurements on the recorded large fixtures, then decide whether any workload justifies a different representation. Alternative: introduce a local analytical store (rejected for now: it adds ingestion, freshness and licensing obligations not decided anywhere).

**Validation.** Harness output for scan volume (rows read), lookup and parse times and resident bytes on the largest fixtures; compared against cache budgets.

**Related questions.** [Q194](#q194), [Q195](#q195), [Q196](#q196), [Q197](#q197), [Q198](#q198), [Q187](#q187)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q194"></a>

### Q194 — Which measured query patterns are underperforming because of missing, ineffective, or excessive indexes, and what benchmark evidence supports each proposed index change?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No index exists and no measurement of any query pattern exists, so there is no evidence either way about index-related underperformance: index benchmarking is NOT_IMPLEMENTED (not NOT_APPLICABLE: the in-process linear scans in INS element search and find_* are the places a missing index would show). No document decides whether local lookup structures are in scope (UNDECIDED; tied to the ingestion decision under Q198). Absences searched in code (CODE_VERIFIED); measurable offline with a fixture harness (CODE_VERIFIABLE).

**Current state (fact).**

**No index exists in this system, so no query pattern underperforms because of an index.** There is no database, search engine or index dependency (absence grep). Filtering is either pushed to the portal (CKAN `datastore_search` filters, full-text `q`, sort; Solr `package_search`) or done in Rust over rows already read: name match and distance in `find_*` (`places.rs:540-560`), station name matching (`climate.rs:662-668`), element walks in INS search (`elements.rs:259-307`). Portal-side indexes belong to the portals and are outside this repository; their behaviour is unmeasured here. No benchmark evidence exists for any index change (absence).

**Evidence.**

- absence — `grep -rniE 'sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel' --include=Cargo.toml --include=*.rs crates servers Cargo.toml` — 2 lines, both the word 'misled' in comments: no database, index or search engine dependency exists.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.
- code — `crates/tn-ckan-server/src/rows.rs:204-300` — query_rows: resource_show (line 211) then, only if datastore_active, one datastore_search with filters, fields, text, sort, offset and limit passed to the portal; nothing cached.
- code — `crates/tn-ckan-server/src/places.rs:540-560` — Name and distance filters are applied to each row in Rust after the page was fetched.
- code — `crates/tn-ins-client/src/elements.rs:259-307` — Indicator search walks every element of the dimension tree and folds the name and full name of each element on every query; ranks by exact/prefix/contains; no precomputed index.

**Assessment.**

The question presupposes a physical store; none exists. The nearest equivalents are linear scans in INS element search and by_key (7,361 indicators in the main cube per code comments) and per-row filtering in `find_*`; whether they matter is unmeasured, so no change is justified by evidence.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: make no index change now, because no measurement justifies one. Once the offline harness exists, measure the linear scans (INS search and by_key, find_* per-row filtering) on the largest recorded fixtures; only if one dominates, the cheapest option is an in-memory map built when the cache entry is created. Any persistent index depends on the Q198 ingestion decision.

**Validation.** The harness reports per-call scan cost for INS search/by_key and find_*; an index change is accepted only with a before/after measurement from it.

**Related questions.** [Q193](#q193), [Q195](#q195), [Q196](#q196), [Q197](#q197), [Q198](#q198)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q195"></a>

### Q195 — How do current partitioning and clustering choices affect scanned data volume and query latency for common time-based, geographic, institutional, and administrative filters?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The refusal of SQL, which fixes where range filters run, is written as a rule (DECIDED); filters are pushed down only for exact matches (PARTIAL); verified in code and caveat text (CODE_VERIFIED).

**Current state (fact).**

**No partitioning or clustering is owned by this system; scanned volume is set by what the portal returns and what the tool reads.** Exact-match column filters, field selection, full-text `q` and sort go to the CKAN DataStore (`rows.rs:236-280`). The decision not to use `datastore_search_sql` means range and comparison filters are not pushed down ([docs/01-program/COMPATIBILITY.md:387-391]; [docs/02-server-specs/MCP-01-data-gov-tn.md:116-118]). Consequences in code: climate `from`/`to` are applied by `within()` to the 2,000 most recent rows already read, and the response says older rows are unreachable by date (`climate.rs:871-900`); dates are compared as text (`climate.rs:575-600`); geographic and name filters in `find_*` read each pinned resource whole, up to 20,000 rows, then filter in Rust (`places.rs:476-585`); administrative filters resolve names through the 24-entry table (`governorates.rs:144-149`) and the Interior divisions join runs per call over cached pages (`divisions.rs:288-515`). Parsed-file reads hold the whole file and window by offset (`rows.rs:476-495`). No scan-volume or latency measurement exists.

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:387-391` — datastore_search_sql is never called (arbitrary model-written SQL is an injection surface); the decision does not depend on the endpoint's health.
- doc — `docs/02-server-specs/MCP-01-data-gov-tn.md:116-118` — datastore_search_sql is refused; row access is via datastore_search filters only.
- code — `crates/tn-ckan-server/src/rows.rs:204-300` — query_rows: resource_show (line 211) then, only if datastore_active, one datastore_search with filters, fields, text, sort, offset and limit passed to the portal; nothing cached.
- code — `crates/tn-ckan-server/src/climate.rs:871-900` — The date bounds from/to are applied by within() to the 2,000 rows already fetched; the caveat states the portal DataStore has no range comparison.
- code — `crates/tn-ckan-server/src/climate.rs:575-600` — Date bounds are compared as text in the portal's YYYY-MM-DD HH:MM:SS shape.
- code — `crates/tn-ckan-server/src/places.rs:72-106` — ROWS_PER_PAGE 1,000 and MAX_ROWS_PER_RESOURCE 20,000: at most 20 requests per resource per call; comment cites a resource of 8,148 rows.
- code — `crates/tn-mcp-common/src/governorates.rs:144-149` — same_place resolves two names to governorates in the compiled-in 24-entry table, else falls back to folded substring.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.

**Assessment.**

The refusal of SQL is a security decision that has a direct performance cost for time filters: a one-year window over a station is cut from the latest 2,000 rows and may be empty without telling the model how far back to go except through the caveat. Portal-side partitioning is unknown. For `find_*` scan volume is bounded (20,000 rows) and the largest resource noted in a code comment is 8,148 rows, but each page repeats the scan (#93). Inference only: no latency impact is stated.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the SQL refusal. For time filters, evaluate (with the Data Steward and Security Owner) an alternative such as paging backwards by offset until the window is reached, bounded by a request ceiling, instead of reading a fixed 2,000 rows; for geographic filters, cache the parsed pinned resources (Q190/Q191). Alternative: allow a validated, fixed-template SQL path (rejected by the existing decision; reopening it is a Security Owner matter).

**Validation.** Counting-portal tests: a date window older than the latest 2,000 rows either returns rows within a documented request ceiling or says precisely how far it could read; harness reports rows scanned per filter type.

**Related questions.** [Q193](#q193), [Q194](#q194), [Q190](#q190), [Q191](#q191), [Q197](#q197)

**GitHub work.**

- [#188](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/188) Climate date windows older than the latest 2,000 rows return rows or state the oldest date read — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q196"></a>

### Q196 — What join performance do the current physical representations of entity identifiers and relationship mappings achieve, and where do benchmarks show avoidable lookup or join costs?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Identifier mappings and one join do exist (compiled governorate table, name-based Interior division assembly, INS by_key linear lookup), so the question is not inapplicable; what is absent is any measurement of their cost (NOT_IMPLEMENTED for join/lookup benchmarking). No document sets a lookup-performance target or decides on lookup structures (UNDECIDED). Traced in code and absences searched (CODE_VERIFIED); measurable offline (CODE_VERIFIABLE). Cross-source linkage itself is a data-model question outside this chunk.

**Current state (fact).**

**No relational joins are performed on stored identifiers.** There is no query engine and no store (absence greps); the architecture synthesis records the aggregation/join search as only comments. The one join is the Interior division assembly, which matches governorate, delegation and imada datasets by name across cached pages per call (`crates/tn-html-crawl/src/divisions.rs:288-515`). Identifier mappings are compiled-in tables: 24 governorates with French, Arabic and catalogue spellings resolved by folded comparison (`governorates.rs:144-149`), portal-prefixed document ids parsed per call (`crates/tn-mcp-common/src/id.rs:81-235`), and pinned resource maps in TOML (`crates/tn-ckan-server/resources`). Cross-source linkage (CKAN to INS to Interior) is absent (absence grep: record linkage, entity resolution). INS `by_key` is a linear tree walk per requested indicator (`elements.rs:245-251`). No join benchmark exists.

**Evidence.**

- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — The only join in the code: Interior division datasets assembled by governorate name, per call, from cached pages.
- code — `crates/tn-mcp-common/src/governorates.rs:144-149` — same_place resolves two names to governorates in the compiled-in 24-entry table, else falls back to folded substring.
- code — `crates/tn-ins-client/src/elements.rs:245-251` — by_key is a linear walk over the whole tree; get_ins_observations calls it once per requested indicator key (server.rs:918-934).
- absence — `grep -rniE 'record linkage|entity resolution|levenshtein|jaro|strsim|edit distance' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no entity resolution or linkage code exists.
- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no join-capable engine.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.

**Assessment.**

A join cost question arises only when identifiers from different sources must be linked; the system does not do that, and identifier lookups are over tables of tens to a few thousand entries, so cost is likely small, but that is inference, not measurement. The linear `by_key` is the only lookup whose cost grows with a large collection (thousands of INS elements), per requested key.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: include the existing lookups (INS by_key per requested indicator, the Interior division assembly, same_place resolution) in the offline harness and measure them on recorded fixtures before changing representation. If cross-source linkage is later adopted (a Data Steward decision under the data-model questions), design identifier keys and a lookup structure then and benchmark them with the same harness.

**Validation.** The harness reports cost per INS by_key lookup and per division assembly on recorded fixtures; any representation change is accepted only with a before/after measurement.

**Related questions.** [Q193](#q193), [Q194](#q194), [Q197](#q197), [Q198](#q198)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q197"></a>

### Q197 — How do the current specialized access structures perform for full-text search, geospatial operations, administrative hierarchies, and time-series analysis, and where do benchmarks justify a change?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision on specialised access structures is recorded (UNDECIDED); each capability exists in plain in-process form without any dedicated structure and none is benchmarked (PARTIAL); traced in code (CODE_VERIFIED).

**Current state (fact).**

**There are no specialised access structures; each capability is a linear scan or delegated.**

- Full-text: catalogue search is delegated to the portal's Solr via `package_search` with accent-spelling expansion (`catalog.rs:244-300`); INS indicator search folds and scans every element name on each query (`elements.rs:259-307`; `fold` allocates per element, `text.rs:136-160`).
- Geospatial: per-row coordinate parsing and haversine distance in a loop, no spatial index (`places.rs:228-320`, `:540-560`).
- Administrative hierarchies: a 24-entry compiled table and a per-call name join of Interior datasets (`governorates.rs:144-149`, `divisions.rs:288-515`).
- Time series: INS observations and climate rows are fetched as windows and held as vectors; date bounds are text comparisons (`climate.rs:575-600`).
No benchmark covers any of them (absence).

**Evidence.**

- code — `crates/tn-ins-client/src/elements.rs:259-307` — Indicator search walks every element of the dimension tree and folds the name and full name of each element on every query; ranks by exact/prefix/contains; no precomputed index.
- code — `crates/tn-mcp-common/src/text.rs:136-160` — fold allocates a new String and maps accents per character; used for every name comparison at call time.
- code — `crates/tn-ckan-server/src/places.rs:228-240` — distance_km is haversine on a spherical Earth, computed per row in a loop; no spatial index.
- code — `crates/tn-ckan-server/src/places.rs:248-320` — Coordinates are parsed per row on every call from decimal numbers, decimal strings or degrees-minutes-seconds text.
- code — `crates/tn-mcp-common/src/governorates.rs:144-149` — same_place resolves two names to governorates in the compiled-in 24-entry table, else falls back to folded substring.
- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — The only join in the code: Interior division datasets assembled by governorate name, per call, from cached pages.
- code — `crates/tn-ckan-server/src/climate.rs:575-600` — Date bounds are compared as text in the portal's YYYY-MM-DD HH:MM:SS shape.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel' --include=Cargo.toml --include=*.rs crates servers Cargo.toml` — 2 lines, both the word 'misled' in comments: no database, index or search engine dependency exists.

**Assessment.**

Inference: sizes involved are small (7,361 INS indicators, tens of thousands of place rows at most) so linear scans are probably cheap compared with network time, but the INS search runs `fold` (an allocation) twice per element per query on the full tree and `by_key` is linear per key; no measurement supports or refutes a change, so none is justified yet. Quality of ranking is a separate question (Q-search quality is outside this chunk).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: measure first (Q193 harness: INS search over the largest recorded dimension fixture, `find_*` over the largest pinned resource). If INS search is material, precompute folded names and a key map when the dimension is cached (cheap, no new dependency). A geospatial index or search engine is not justified at these sizes without evidence.

**Validation.** Micro-measurements on the recorded fixtures before and after a precomputed folded-name/key map; results table attached to the change.

**Related questions.** [Q193](#q193), [Q194](#q194), [Q196](#q196), [Q198](#q198), [Q195](#q195)

**GitHub work.**

- [#198](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/198) Measure INS indicator search and key lookup time on the largest dimension and decide on an index — Investigation P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q198"></a>

### Q198 — What query-time parsing, normalization, conversion, or enrichment work is repeatedly incurred, and what measured performance improvement would result from moving suitable work into ingestion?

| Field | Value |
|---|---|
| Subcategory | 12.4 Data layout and retrieval efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No decision on ingestion is recorded and none exists (UNDECIDED); work done once per cache fill is amortised, work per call is repeated (PARTIAL); traced in code (CODE_VERIFIED); moving work to ingestion needs an owner decision on storing portal data, so HUMAN_DECISION_REQUIRED.

**Current state (fact).**

**No ingestion exists, so all normalisation happens at call time or once per cache fill.** Nothing is crawled or synchronised ahead of a request (absence of schedulers and stores, `grep -rniE 'cron|scheduler|tokio_cron|background (sync|ingest)|periodic(ally)? (sync|refresh)'`: only the word 'acronym'). Work amortised through caches: spreadsheet parsing and column-type inference run inside the cache refresh on the blocking pool (`rows.rs:455-470`; `table.rs:217-272`), INS catalogue and dimension elements parse once per TTL, Interior listing index parse once per TTL. Work repeated on every call: `resource_show` and the CKAN JSON deserialisation (`rows.rs:398`, `client.rs` JSON path, review [CR-115](code-review.md#cr-115) for bodies up to 32 MiB), conversion and sanitising of the returned window only (`rows.rs:476-495`), per-row coordinate parsing including degrees-minutes-seconds text and name folding in `find_*` over up to 20,000 rows (`places.rs:248-320`, `:540-560`) with each page repeating it (#93), INS name folding per element per query (`elements.rs:259-307`), the climate station index search (`climate.rs:399-440`) and text-based date handling. A failed expensive file is re-downloaded and re-parsed on each call (review [CR-015](code-review.md#cr-015)). No measurement of any of these exists.

**Evidence.**

- absence — `grep -rniE 'cron|scheduler|tokio_cron|background (sync|ingest)|periodic(ally)? (sync|refresh)' --include=*.rs crates servers` — 2 lines, both the substring 'cron' inside 'acronym' in environnement_server.rs; no scheduled ingestion exists.
- code — `crates/tn-ckan-server/src/rows.rs:455-470` — Parse runs inside off_the_workers (2 permits) within the cache refresh closure; the parsed table is then shared as Arc.
- code — `crates/tn-ckan-server/src/places.rs:248-320` — Coordinates are parsed per row on every call from decimal numbers, decimal strings or degrees-minutes-seconds text.
- code — `crates/tn-ckan-server/src/places.rs:476-585` — find_* tools: for every pinned resource, page through datastore_search at 1,000 rows up to a 20,000-row ceiling, filter by name and distance in Rust, then window the merged list.
- code — `crates/tn-ins-client/src/elements.rs:259-307` — Indicator search walks every element of the dimension tree and folds the name and full name of each element on every query; ranks by exact/prefix/contains; no precomputed index.
- code — `crates/tn-ckan-server/src/climate.rs:399-440` — station_index runs a package_search of 100 rows and rebuilds the station list on every observation call.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item 'Each page re-reads the portal (review SEC-07, API-05)': following next_offset through a find_* listing or next_page through a PDF repeats the whole upstream read; proposed next step is a few-minute listing cache in tn_cache keyed without offset and limit.
- doc — `docs/05-architecture/state-and-cache-policy.md:14-24` — Servers are stateless: 'A tool call must be answerable on its own'; anything a follow-up needs must be in the arguments, not a session. Continuity handles (requestState) are unused.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — 5 matching lines, none a benchmark (address-range comments and the phrase 'exit criterion'); no benches directory exists. No benchmark, latency measurement or performance budget exists for this system.

**Assessment.**

Inference: the largest repeated costs are network reads, not CPU (the per-host bucket is 5 rps), so moving parsing into an ingestion step would save little CPU but would add stored copies of portal data, freshness rules and licence questions that the project has not decided. Cheaper alternatives inside the current design are caching the already-parsed pinned resources (parsed place records instead of raw rows) and precomputing folded names when a cache entry is created. Performance improvement from either is unmeasured and no figure is claimed here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: first measure per-call CPU on recorded fixtures (parse, sanitise, coordinate parsing, fold) with the Q193 harness. If the per-call share is material, normalise once per cache fill (cache the parsed `Place` list rather than raw rows; precomputed folded names) rather than building an ingestion pipeline. An ingestion pipeline with a local store is an option for the Product Owner and Data Steward only if offline operation or cross-source queries become requirements, since it brings stewardship and licensing obligations (see the licence questions [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059)).

**Validation.** Harness measurements before and after caching normalised values; a recorded decision on whether ingestion is in scope.

**Related questions.** [Q190](#q190), [Q191](#q191), [Q193](#q193), [Q197](#q197), [Q187](#q187)

**GitHub work.**

- [#199](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/199) Selectors, parsed coordinates and folded names are prepared once, not on every call and page — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 12.5 Query planning and computational performance

<a id="q199"></a>

### Q199 — How do candidate query engines and execution models compare on representative workload benchmarks for latency, throughput, concurrency, memory use, and operational complexity before an engine-architecture decision is made?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No query engine exists and no document decides whether one should, so the decision is UNDECIDED; the comparative workload benchmark the question asks about does not exist (NOT_IMPLEMENTED: there is no benchmark suite of any kind, and no candidate engine has been evaluated), verified by absence searches; resolving it needs an owner choice about product scope, not code inspection.

**Current state (fact).**

There is no query engine, planner or execution model in the system to benchmark, and no candidate engine is declared. A search of Rust sources and manifests for query planner, query engine, DataFusion, Polars or SQL parsers returns 0 lines. Queries are forwarded to the source: CKAN `datastore_search` with exact-match filters, full-text `q`, `fields`, `sort` and `distinct` (`crates/tn-ckan-client/src/client.rs:346-360`, `:524-553`); the SQL endpoint is deliberately excluded (`docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43`); INS selections are computed by the portal (`crates/tn-ins-client/src/server.rs:712-1080`). The only local computation over data is windowing, sorting and filtering of rows just fetched in a few typed tools. No benchmark suite exists (no `benches` directory; no benchmark or criterion use). The one measurement artefact is a manual live concurrency-ladder of portal tolerance, which measures portals and not an engine (`crates/tn-http/tests/portal_characterisation.rs`).

**Evidence.**

- absence — `grep -rniE "query planner|query engine|datafusion|polars|sql parser|sqlparser" --include=*.rs --include=Cargo.toml crates servers` — 0 lines: no engine or planner in code or dependencies.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github; ls -d benches crates/*/benches` — Only unrelated comment hits (address-range 'benchmarking', 'exit criterion'); no benches directory exists.
- doc — `docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43` — States datastore_search_sql is excluded because arbitrary SQL from a model is an injection surface; do not implement it.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — DatastoreQuery exposes only exact-match filters, q, fields, sort, distinct, limit, offset; comparisons and aggregation are not expressible.
- code — `crates/tn-http/tests/portal_characterisation.rs` — Manual live ladder measuring portal tolerance, not an engine; not run in this audit.

**Assessment.**

The question presupposes a decision to build or adopt an engine that has not been taken. The current design (forward to the portal, no joins, no aggregates) makes engine benchmarking premature. Inference: introducing a local engine would be a product-scope change (cross-dataset joins, aggregation) that interacts with licensing, caching and the stateless design, so it should be decided first and benchmarked second. The honest fact today is that no workload benchmark of any kind exists.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record an owner decision on whether cross-dataset computation is in scope. If out of scope, close the engine questions with that rationale. If in scope, define 5-10 representative workloads from real Tunisian datasets (see Q234, Q252), then benchmark at least one embedded columnar option and the current forward-to-portal path on latency, memory, concurrency and operational complexity before choosing. Alternatives: keep forwarding only and add more typed tools. Trade-off: an engine adds dependencies and memory risk to a deliberately small, audited binary.

**Validation.** A recorded decision; if in scope, a benchmark report over named workloads with latency percentiles, peak memory and concurrency results reproducible by a documented command.

**Related questions.** [Q200](#q200), [Q201](#q201), [Q202](#q202), [Q204](#q204), [Q234](#q234), [Q252](#q252), [Q193](#q193)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q200"></a>

### Q200 — How accurately do current query plans respond to dataset size, column cardinality, filter selectivity, data distribution, and relationship characteristics, and what measured regressions or gains result?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_APPLICABLE` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** There are no query plans, so plan accuracy cannot be measured (NOT_APPLICABLE); whether a planner should exist is undecided (see Q199); absence of planner and of any measurement is code-verified.

**Current state (fact).**

The system builds no query plans. Each tool translates its arguments into a fixed request shape: CKAN `package_search` (`crates/tn-ckan-client/src/client.rs:249-256`), `datastore_query` (`:360-403`) or an INS selection validated against cube dimensions (`crates/tn-ins-client/src/server.rs:712-1080`). The source portal, not this system, chooses how to execute them. The code does not look at dataset size, column cardinality, selectivity or distribution to choose between execution paths, with one narrow exception: a column name containing a comma makes the client fetch whole rows and project locally because CKAN's `fields` parameter cannot express it (`crates/tn-ckan-client/src/client.rs:372-403`). No measurement of regressions or gains exists, since there is no benchmark suite and no baseline.

**Evidence.**

- absence — `grep -rniE "query planner|query engine|datafusion|polars|sql parser|sqlparser" --include=*.rs --include=Cargo.toml crates servers` — 0 lines: no planner.
- code — `crates/tn-ckan-client/src/client.rs:360-403` — datastore_query chooses between portal-side projection and local projection only on whether a column name contains a comma; no statistics are consulted.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — The query structure is fixed; there is nothing to plan.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github` — No benchmark; no regression or gain measurements exist.

**Assessment.**

Plan accuracy is not a meaningful property today. The only data-dependent behaviours are page-size windowing and per-tool row caps, which are constants. Risk: adaptive behaviour that the sources do (CKAN/Postgres planning) is invisible to this system and unmeasured; slow portals are handled by timeouts, not planning.

**Target recommendation (proposal, not an approved decision).**

No change proposed to plan accuracy until Q199 decides whether a local planner exists. If one is introduced, require per-plan statistics (row counts from CKAN `total`, INS cube sizes) and a regression benchmark as an entry condition.

**Validation.** If a planner is ever added: benchmark suite with datasets of varied size and selectivity, tracked over releases.

**Related questions.** [Q199](#q199), [Q201](#q201), [Q204](#q204), [Q193](#q193), [Q194](#q194)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q201"></a>

### Q201 — What is the measured performance impact of current join ordering, join algorithms, predicate placement, aggregation strategies, and execution paths for representative multi-dataset queries?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_APPLICABLE` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Generic multi-dataset joins, aggregation and predicate placement do not exist to be measured (NOT_APPLICABLE); whether they should is undecided; absence verified by search.

**Current state (fact).**

No join ordering, join algorithms or aggregation strategies exist. A search for joins across datasets, group_by or aggregate finds only comments. The single join in the system is hard-coded: `get_administrative_divisions` joins governorates, delegations and imadas from four fixed Interior datasets by folded governorate name in memory, reporting disagreements and missing sources (`crates/tn-html-crawl/src/divisions.rs:288-515`). Its performance has not been measured. Predicate placement is exclusively source-side for CKAN (filters/q/fields sent to the portal) and INS (selection computed by the portal); local filtering occurs only on rows already fetched in a few typed tools (climate observations, places, taxi lines). Tools return rows or table descriptions, never computed aggregates.

**Evidence.**

- absence — `grep -rniE "join(s|ed)? (across|between) datasets|group_by|groupby|aggregat" --include=*.rs crates servers` — Only comments; no aggregation or cross-dataset join code.
- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — The only join: governorate spine plus delegation and imada counts joined by folded name, in memory.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — Predicates are exact-match filters sent to CKAN; comparisons are not supported.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github` — No performance measurement of the division join or any other path.

**Assessment.**

There is nothing to measure for join ordering or algorithms. The division join is small (24 governorates) and its cost is dominated by four fetches, not by the join (inference; unmeasured). Multi-dataset analytical queries are simply not offered; clients must join rows themselves.

**Target recommendation (proposal, not an approved decision).**

No change proposed now. If cross-dataset queries are put in scope (Q199 decision), define representative multi-dataset queries first (for example INS indicator by governorate joined with the Interior governorate table) and measure them before choosing join strategy.

**Validation.** Benchmark of the chosen representative multi-dataset queries once defined; until then, no validation possible.

**Related questions.** [Q199](#q199), [Q200](#q200), [Q202](#q202), [Q196](#q196), [Q205](#q205)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q202"></a>

### Q202 — For operations eligible for pushdown under the query architecture, what performance gains and correctness trade-offs are demonstrated by source-side or engine-side execution versus post-retrieval processing?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The pushdown boundary is stated as a rule (no datastore_search_sql; filter API only), so DECIDED; pushdown exists for CKAN and INS but only exact-match, so PARTIAL; behaviour traced in code, with no measured gains, so CODE_VERIFIED.

**Current state (fact).**

Pushdown to the source is the default execution path. CKAN `datastore_query` sends exact-match filters, full-text `q`, `fields` projection, `sort`, `distinct`, `limit` and `offset` to the portal (`crates/tn-ckan-client/src/client.rs:524-553`); the doc comment records that `distinct` turns a 30,768-row scan into a 12-row request on one agridata station (an anecdote in a comment, not a benchmark). `package_search` carries query, filters and paging (`:249-256`). INS selections are validated locally and computed by the portal (`crates/tn-ins-client/src/server.rs:712-1080`). Correctness trade-offs are visible: comparisons and aggregation are not expressible; a column name with a comma defeats CKAN `fields`, so whole rows are fetched and projected locally (`crates/tn-ckan-client/src/client.rs:372-403`); the SQL endpoint that would allow richer pushdown is excluded by rule (`docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43`). Spreadsheet files (not DataStore) are downloaded whole, parsed locally and windowed in memory (`crates/tn-ckan-server/src/rows.rs:387-470`). No measured comparison of source-side versus post-retrieval execution exists.

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:524-553` — DatastoreQuery fields: filters, q, fields, sort, distinct, limit, offset all sent to CKAN.
- code — `crates/tn-ckan-client/src/client.rs:372-403` — Fallback: comma-containing column names are projected locally on whole rows, a correctness-driven loss of pushdown.
- doc — `docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43` — Rule: datastore_search_sql is excluded; do not implement it or a guard.
- code — `crates/tn-ckan-server/src/rows.rs:387-470` — File-based resources are downloaded, parsed and windowed locally; no source-side filtering is possible for them.
- code — `crates/tn-ins-client/src/server.rs:712-1080` — INS selection built and validated locally, computation performed by the portal.

**Assessment.**

Pushdown is used wherever the source API allows it, and the exclusion of SQL is an explicit security-over-capability trade-off. Limits: range predicates, aggregation and joins cannot be pushed; file resources cannot be filtered before download. Whether pushdown gains are material in practice is unmeasured; the distinct example is a single code comment. Edge case: local projection loads whole rows and could be costly for wide tables (inference).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the filter-API boundary. Add a benchmark (offline against a fake portal, plus an occasional live characterisation) comparing portal-side filtering with whole-file download-and-filter for the same questions on representative resources, and record the break-even sizes. Alternative: reconsider SQL only behind an owner security decision, which the current rule forbids.

**Validation.** Reported measurements of bytes transferred and latency for pushed-down versus local execution on named resources, and a test that pushed-down and local results agree.

**Related questions.** [Q203](#q203), [Q207](#q207), [Q199](#q199), [Q193](#q193)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q203"></a>

### Q203 — Which vectorization, column-pruning, predicate-pushdown, parallel-execution, or other engine optimizations produce measurable improvements for the repository's representative workloads?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides which optimisations to pursue (UNDECIDED); column pruning, predicate pushdown and some parallelism exist while vectorisation does not (PARTIAL); mechanisms traced in code but none has a measured improvement (CODE_VERIFIED, not TEST_VERIFIED).

**Current state (fact).**

Present: column pruning and predicate pushdown to CKAN (`crates/tn-ckan-client/src/client.rs:524-553`); parallel fan-out across portals in the deep `search` (`crates/tn-ckan-server/src/server.rs:1499-1523`) and in climate/agriculture/taxi discovery (`crates/tn-ckan-server/src/climate.rs:538`, `agri.rs:427`, `taxi.rs:261`); CPU-bound parsing moved to the blocking pool with two permits (`crates/tn-mcp-common/src/blocking.rs:47-53`); shared parsed tables via Arc rather than copying (`docs/05-architecture/state-and-cache-policy.md`, CODE-15); single-flight cache refresh. Absent: vectorised or columnar execution, SIMD, and any local index. No benchmark exists, so no optimisation has a recorded improvement (a search for benchmark/criterion finds none). The parallel fan-out is bounded only by the per-host token bucket, with no concurrency cap and no single-flight (confirmed review finding [CR-018](code-review.md#cr-018)).

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:1499-1523` — each_within runs jobs concurrently with join_all under a per-job timeout.
- code — `crates/tn-ckan-server/src/climate.rs:525-545` — One request per station via join_all, bounded only by the host rate limiter.
- code — `crates/tn-mcp-common/src/blocking.rs:47-53` — Parse slot and run limits; parsing off the async workers with two permits.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — Column projection and predicate pushdown to CKAN.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github` — No benchmark: no optimisation has a measured effect.

**Assessment.**

The mechanisms are sensible and cheap, but whether they matter is unknown. Dominant costs are probably network latency and the 5-10 rps host limits rather than CPU (inference, unmeasured), which would make vectorisation low value. The two-permit parse limit is a throughput ceiling and a memory risk when bytes are held while waiting for a permit (review [CR-024](code-review.md#cr-024), confirmed).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: measure first. Profile representative tool calls (large XLSX parse, INS GetData, climate fan-out) and attribute time to network, parse and serialisation before adding any optimisation; adopt vectorisation only if parse CPU dominates. Trade-off: new dependencies versus modest gains.

**Validation.** Profiling report attributing time per phase for named workloads, and before/after benchmark numbers for each optimisation adopted.

**Related questions.** [Q202](#q202), [Q205](#q205), [Q208](#q208), [Q219](#q219), [Q233](#q233)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q204"></a>

### Q204 — Should frequently executed query structures use reusable or prepared plans, and when should plans adapt to changing data distributions?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_APPLICABLE` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Plans do not exist, so reusable plans are NOT_APPLICABLE for implementation; the question is a design choice that depends on Q199 and is undecided; the absence of a planner is verified.

**Current state (fact).**

No query plans, prepared statements or plan cache exist; there is no planner (search for query planner/engine returns 0 lines). The nearest analogues are fixed request builders and the caches of parsed results: a parsed-spreadsheet cache (24 h plus 24 h grace, 256 MiB; 64 entries at the national-catalogue site, `crates/tn-ckan-server/src/rows.rs:1107-1111`) and INS catalogue and dimension caches (`crates/tn-cache/src/policy.rs:146-183`; table in `docs/05-architecture/state-and-cache-policy.md:105-118`). These cache data, not plans, and do not adapt to changing distributions; freshness is purely time-based. No cache invalidates on source change and no code outside tn-cache tests calls `invalidate` (search for `.invalidate(` outside tests and tn-cache returns 0 lines).

**Evidence.**

- absence — `grep -rniE "query planner|query engine|datafusion|polars|sql parser|sqlparser" --include=*.rs --include=Cargo.toml crates servers` — 0 lines: no planner or plan cache.
- doc — `docs/05-architecture/state-and-cache-policy.md:100-118` — Cache TTL and grace table: time-based expiry only, no distribution-aware behaviour.
- absence — `grep -rn "\.invalidate(" crates servers --include=*.rs | grep -v "tests\|tn-cache"` — 0 lines: nothing outside tn-cache invalidates entries.
- code — `crates/tn-ckan-server/src/rows.rs:1107-1111` — parsed_files cache: parsed_files preset with 64 entries and a 256 MiB byte budget; data cache, not a plan cache.

**Assessment.**

Whether to reuse plans depends entirely on whether an engine exists. If the system stays a forwarder, request construction is trivial and plan reuse brings nothing; the relevant adaptivity question is cache freshness (Q213-Q215), which is a separate topic.

**Target recommendation (proposal, not an approved decision).**

No change proposed because no planner exists; revisit only if the engine-scope decision (Q199) brings one in. If so, prefer parameterised plan caching keyed by query shape with invalidation on source-structure drift (the drift signal already exists).

**Validation.** If a planner is built: a benchmark showing plan-cache hit rates and latency gain, and a test that a schema change invalidates cached plans.

**Related questions.** [Q199](#q199), [Q200](#q200), [Q212](#q212), [Q213](#q213), [Q215](#q215)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q205"></a>

### Q205 — How should expensive statistical calculations, complex transformations, geographic analysis, and multi-stage aggregations be executed efficiently?

| Field | Value |
|---|---|
| Subcategory | 12.5 Query planning and computational performance |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No statistics or multi-stage aggregations are computed locally and no document decides whether they should be (UNDECIDED); a light geographic computation does exist (haversine radius filter over fetched rows in find_places) and the four-source division join is an in-memory multi-source assembly, both linear and unindexed, so implementation is PARTIAL rather than NOT_APPLICABLE; traced in code, the distance formula has a passing unit test but no performance measurement exists (CODE_VERIFIED).

**Current state (fact).**

No expensive statistical, geographic or aggregation computation is performed. Tools return rows, table descriptions and provenance, never computed aggregates (search for aggregate/group_by finds only comments). Geographic computation is limited to a radius search in `find_places`: a haversine great-circle distance (`crates/tn-ckan-server/src/places.rs:223-235`) computed row by row over the DataStore page just fetched, filtering by `within_km` (default 25 km) and sorting by distance (`crates/tn-ckan-server/src/places.rs:552-560`). It is a linear scan with no geospatial index or spatial join, and its cost has not been measured. The computation that does occur is CPU-bound parsing, which runs on the blocking pool with two process-wide permits, a 30 s slot wait and a 30 s run limit; an overrunning parse keeps its thread and slot until it ends, which the repository admits as a known limitation (`crates/tn-mcp-common/src/blocking.rs:47-53`, `:130-134`; `docs/04-ops-reference/KNOWN-LIMITATIONS.md:243-247`). INS statistical computation is performed by the portal.

**Evidence.**

- absence — `grep -rniE "join(s|ed)? (across|between) datasets|group_by|groupby|aggregat" --include=*.rs crates servers` — Only comments; no computed aggregates.
- code — `crates/tn-mcp-common/src/blocking.rs:47-53` — The only heavy local compute path: parsing with 2 permits and 30 s limits.
- code — `crates/tn-mcp-common/src/blocking.rs:130-134` — Abandoned parse keeps its slot until it finishes.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:243-247` — Admits the parse that overruns keeps its thread.
- code — `crates/tn-ckan-server/src/places.rs:223-235` — distance_km: haversine great-circle distance on a spherical Earth.
- code — `crates/tn-ckan-server/src/places.rs:552-560` — Radius filter applied row by row to fetched rows; distance rounded and attached; no index.
- test — `crates/tn-ckan-server/src/places.rs::the_distance_between_tunis_and_sousse_is_about_right` — Passed in test_all.log: distance formula correctness only, not performance.

**Assessment.**

Efficient execution of heavy analytics is a future-capability question. The present tools push heavy work to portals (INS) or leave analysis to the calling model. The existing geographic work (a radius filter over one fetched page) is bounded by the size of one fetched page (inference), but it is a linear scan on the async worker with no index and has not been measured. If statistics or heavier geographic analysis are added, the current two-permit pool and in-process parsing would be inadequate isolation for CPU-heavy work (inference), and nothing here has been measured.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not add local analytics until the product decision (Q199 scope) is made. If added, run them as bounded tasks on the blocking pool with deadlines and result-size caps, cache derived results by input identity, and prefer source-side computation (INS) where available. Benchmark before and after.

**Validation.** A named analytic workload with latency and memory benchmark under the existing deadline and permit limits.

**Related questions.** [Q199](#q199), [Q203](#q203), [Q201](#q201), [Q219](#q219), [Q197](#q197)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 12.6 External-source latency and freshness trade-offs

<a id="q206"></a>

### Q206 — How can the MCP minimize latency when querying external government APIs, portals, and data providers?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document states a latency objective or an overall approach (UNDECIDED); several latency mechanisms exist but key gaps remain (PARTIAL); the cache, retry and deadline mechanisms have named passing tests (TEST_VERIFIED for those mechanisms, not for any latency figure).

**Current state (fact).**

Latency-reducing mechanisms in place: (1) a per-host token-bucket limiter shared by all clients of a host, 5 rps burst 10 by default, 10/20 for the national catalogue, 2/3 for INS (`crates/tn-http/src/client.rs:128-165`, `crates/tn-http/src/rate.rs:189-349`); (2) retries with jittered exponential backoff, five attempts, 250 ms to 8 s, retry-after honoured up to 30 s, only for transport, 5xx and 429 (`crates/tn-http/src/retry.rs:36-52`, `crates/tn-http/src/client.rs:426-475`); (3) timeouts: connect 10 s, request 60 s (INS 180 s) (`crates/tn-http/src/client.rs:108-125`, `crates/tn-http/src/rate.rs:241-251`); (4) bounded caches for parsed files, INS catalogue and crawl indices with single-flight refresh and stale-on-failure (`crates/tn-cache/src/cache.rs:540-624`); (5) server answers `tools/list` before any portal answers, with portal checks in the background (`servers/tn-opendata-mcp/tests/first_response.rs`); (6) concurrent deep search under a 20 s budget (`crates/tn-ckan-server/src/server.rs:1477`). Not present: caching of CKAN metadata or DataStore rows (a policy statement, `docs/05-architecture/state-and-cache-policy.md:108-109`), caching of INS observations (decided: downtime must fail clearly), conditional requests, any latency measurement or objective. Confirmed review findings: an uncached `resource_show` precedes every file read ([CR-023](code-review.md#cr-023)), there is no overall retry time bound ([CR-036](code-review.md#cr-036)) and stale values are served only after the full retry window fails ([CR-014](code-review.md#cr-014)).

**Evidence.**

- code — `crates/tn-http/src/client.rs:426-475` — Retry loop: rate limit before every attempt, backoff with sleep, no overall elapsed bound.
- code — `crates/tn-http/src/retry.rs:36-52` — Default policy: 5 attempts, 250 ms initial, 8 s max, 30 s retry-after cap.
- code — `crates/tn-http/src/client.rs:108-125` — Default connect 10 s and request 60 s timeouts.
- code — `crates/tn-http/src/rate.rs:241-251` — INS host: 2 rps, burst 3, 180 s timeout, with a recorded reason.
- test — `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` — Passed in test_all.log: concurrent callers trigger one upstream fetch.
- test — `crates/tn-cache/tests/cache.rs::a_stale_but_complete_value_is_served_when_a_refresh_fails` — Passed: stale value served with a label when refresh fails.
- test — `crates/tn-http/tests/firewall_block.rs::an_ordinary_server_error_is_still_retried` — Passed: a 500 is retried.
- test — `crates/tn-ckan-server/src/server.rs::one_hanging_portal_costs_search_its_budget_not_more` — Passed: a hanging portal costs the deep search its budget and no more.
- doc — `docs/05-architecture/state-and-cache-policy.md:105-109` — Policy table: parsed files cached 24 h; INS observations and CKAN metadata never cached.
- absence — `grep -rniE "benchmark|criterion|load test" --include=*.rs --include=Cargo.toml --include=*.yml crates servers tests/conformance fuzz .github` — No latency measurement of this system exists.

**Assessment.**

The design is conservative and protects portals more than it minimises latency: low per-host rates, serial retries and no metadata cache. The largest avoidable costs are the uncached resource_show on every file read, whole-file downloads for DataStore-less resources, PDFs re-downloaded on every call, and every page of a listing re-reading the portal (open in #93). Worst-case latency can exceed any client timeout: five attempts of 180 s against INS exceed the 600 s tool deadline (arithmetic from constants, confirmed in review [CR-036](code-review.md#cr-036)). No latency target exists to judge any of this against (see Q178).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL, in order: (1) decide the client-visible deadline (#68 item 15) and derive a per-call retry time budget; (2) cache or coalesce `resource_show` and let a fresh cache hit avoid it; (3) hold built listings and PDF text across pages (#93); (4) measure before further work. Alternatives: relax per-host rates where the characterisation fixtures show headroom, which needs owner acceptance of portal-load risk. Trade-off: every cache adds a staleness surface that must be labelled.

**Validation.** Offline benchmark with a fake portal injecting latency and failures: p50/p95 per tool and a test that no call exceeds the decided deadline; before/after comparison for each change.

**Related questions.** [Q178](#q178), [Q179](#q179), [Q207](#q207), [Q208](#q208), [Q209](#q209), [Q210](#q210), [Q211](#q211), [Q213](#q213), [Q233](#q233)

**GitHub work.**

- [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149) Retries of one upstream request share an overall time budget shorter than the tool deadline — Bug P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#280](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/280) Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q207"></a>

### Q207 — Which retrieval operations can use source-side filtering, pagination, bulk endpoints, incremental retrieval, or conditional requests to reduce transfer and processing time?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides which retrievals should use incremental or conditional techniques (UNDECIDED); source-side filtering and pagination exist but conditional, bulk and incremental retrieval do not (PARTIAL); verified by code reading and an absence search; whether sources honour validators needs the live portals (EXTERNALLY_VERIFIABLE).

**Current state (fact).**

Source-side filtering and pagination are used: CKAN `package_search` and `datastore_search` take query, filters, fields, sort, limit and offset (`crates/tn-ckan-client/src/client.rs:249-256`, `:524-553`), and the deep search returns the default catalogue window per portal. INS filters by selection and the portal computes (`crates/tn-ins-client/src/server.rs:712-1080`). Crawled Interior listings follow the paginator up to a cap (`crates/tn-html-crawl/src/interieur_server.rs:636-698`). A bulk endpoint exists in the client, `dcat_page` for `/dcat.json` at 100 datasets per page (`crates/tn-ckan-client/src/client.rs:497-520`), but no tool calls it (only a crate doc and live tests reference it). Conditional requests are absent: a search for If-None-Match, ETag, If-Modified-Since in Rust sources finds 0 lines. Incremental retrieval is absent: there is no stored watermark, snapshot or sync. A live test records that all seven Environment workbooks report one identical `Last-Modified` (a deploy stamp), so validators on that host would not indicate real change (`crates/tn-html-crawl/tests/environnement_live.rs:48-62`, a live-only test not run here).

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:524-553` — Filters, q, fields, sort, distinct, limit and offset pushed to CKAN.
- code — `crates/tn-ckan-client/src/client.rs:497-520` — dcat_page bulk endpoint is implemented in the client.
- absence — `grep -rn "dcat_page" crates servers --include=*.rs | grep -v tests` — Only the definition, a doc comment and a crate doc example: no tool uses the bulk endpoint.
- absence — `grep -rniE "if-none-match|etag|if-modified-since|conditional request" --include=*.rs --include=Cargo.toml crates servers` — 0 lines: no conditional requests.
- code — `crates/tn-html-crawl/tests/environnement_live.rs:48-62` — Recorded 2026-08-17 measurement: all seven workbooks share one Last-Modified, so it is a deploy stamp, not a revision date.
- code — `crates/tn-html-crawl/src/interieur_server.rs:636-698` — Interior listing crawled page by page with a page cap; no conditional fetch.

**Assessment.**

Filtering and paging are well used where the API supports them. Gaps: file resources are downloaded whole with no HEAD, range or validator checks, so a cache refresh at 24 h re-downloads an unchanged workbook; bulk DCAT export could replace many paged catalogue searches for catalogue-wide operations but is unused; INS GetData responses reach 29 MB (comment in rate.rs). Whether the portals send usable ETag or Last-Modified on large files is unknown from this container (the .tn hosts are unreachable here), and the one recorded observation suggests it is unreliable on at least one host. Conditional requests may therefore give little benefit; this is inference needing live measurement.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) run a one-off live survey of validators (ETag, Last-Modified, Content-Length, range support) per file-serving host, a read-only Investigation; (b) if reliable, send If-None-Match/If-Modified-Since on cache refresh so a revalidation costs one small request; (c) decide whether the DCAT bulk endpoint should back catalogue-wide listings where available (not on transport). Trade-off: more code paths per portal and a risk of trusting wrong validators, which the Environment finding shows is real.

**Validation.** Survey results recorded as dated fixtures; a test with a fake portal that returns 304 shows a refresh avoiding the body download.

**Related questions.** [Q202](#q202), [Q206](#q206), [Q208](#q208), [Q215](#q215), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056)

**GitHub work.**

- [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence — Investigation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q208"></a>

### Q208 — How should external connections and request patterns reduce repeated connection setup, redundant retrieval, and avoidable overhead?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Cache policy rules exist for some surfaces but no rule on connection reuse or redundant retrieval overall (UNDECIDED); connection reuse and single-flight exist while several redundant retrievals remain (PARTIAL); single-flight and cache behaviour are covered by passing named tests (TEST_VERIFIED).

**Current state (fact).**

Connection reuse: one `reqwest::Client` is built per `PortalClient` (`crates/tn-http/src/tls.rs:540-556`) and file downloads keep one shared client per host in a map built after the allowlist check (`crates/tn-ckan-server/src/rows.rs:905-941`). No pool, keep-alive or HTTP/2 tuning is set (search for pool_idle_timeout, pool_max_idle, http2_, tcp_keepalive in non-test source finds nothing), so connection reuse relies on reqwest defaults; whether connections are actually reused against the portals is not measured. The rate limiter is process-wide per host and shared by all clients (`crates/tn-http/src/client.rs:128-165`). Redundant retrieval avoided: per-key single-flight refresh so concurrent callers share one fetch and one failure (`crates/tn-cache/src/cache.rs:540-624`), parsed values shared by Arc. Redundant retrieval remaining: `resource_show` before every file read (`crates/tn-ckan-server/src/rows.rs:398`), PDFs re-downloaded every call (`:710-794`), listing pages and PDF pages re-read per page (open item in #93), fan-out tools issue N uncached requests with no single-flight (review [CR-018](code-review.md#cr-018)), and oversize or too-slow files are re-downloaded each call ([CR-015](code-review.md#cr-015)).

**Evidence.**

- code — `crates/tn-http/src/tls.rs:540-556` — One reqwest client per PortalClient with timeouts, redirect policy and DNS resolver; no pool tuning.
- code — `crates/tn-ckan-server/src/rows.rs:905-941` — Per-host download clients cached in a map after the allowlist check.
- code — `crates/tn-cache/src/cache.rs:540-624` — get_or_refresh: per-key single-flight, detached refresh, stale fallback.
- test — `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` — Passed: a herd of concurrent misses yields one upstream refresh.
- test — `crates/tn-cache/tests/cache.rs::concurrent_failures_collapse_into_one_upstream_attempt` — Passed: concurrent failures are shared rather than multiplied.
- code — `crates/tn-ckan-server/src/rows.rs:396-400` — resource_show is awaited before the cache is consulted.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open items record that each page of a find_* listing or PDF re-reads the portal and nothing holds a snapshot.
- doc — `docs/05-architecture/state-and-cache-policy.md:105-109` — Policy: INS observations and CKAN metadata/rows are never cached (INS by requirement: downtime must fail clearly).
- absence — `grep -rnE "pool_idle_timeout|pool_max_idle|http2_|tcp_keepalive" crates servers --include=*.rs | grep -v /tests/` — 0 lines: no connection-pool, keep-alive or HTTP/2 tuning; reqwest defaults apply.

**Assessment.**

Single-flight and bounded caches reduce duplicate downloads of the same file, and per-host clients allow connection reuse in principle. The INS no-cache rule is a deliberate freshness-over-latency decision, so avoiding redundant INS retrieval is limited to catalogue and dimension caches. For CKAN metadata the policy states 'not implemented' rather than deciding against it (the former preset was deleted per #68 item 22), so it is an open design space. Redundant work remains in the metadata-before-cache ordering and paging re-reads. Connection-level behaviour is not observed by any test.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep per-key single-flight; add a short cache for resource records and built listings (see gaps); extend single-flight to fan-out lookups (station vocabularies); record in the cache policy document whether reqwest defaults for pooling and keep-alive are intended, and log connection reuse counts for evidence. Keep INS observations uncached unless the owner revises the downtime rule.

**Validation.** Test with a counting fake portal: N identical concurrent fan-out calls produce one upstream set; a three-page listing produces one read; a test or metric showing connection reuse across sequential calls to one host.

**Related questions.** [Q206](#q206), [Q207](#q207), [Q212](#q212), [Q213](#q213), [Q219](#q219), [Q214](#q214)

**GitHub work.**

- [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160) Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#280](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/280) Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q209"></a>

### Q209 — How should the MCP manage sources with different response times when one operation depends on several providers?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document sets a rule for multi-provider operations (UNDECIDED); only the deep search and the division assembly handle several sources, with budgets and reporting incomplete (PARTIAL); the search budget behaviour is covered by passing named tests (TEST_VERIFIED).

**Current state (fact).**

Only two operations depend on several providers. (1) The deep `search` queries every configured portal concurrently, each job wrapped in a 20 s timeout, keeps the answers that arrive, logs the portals that failed or timed out and marks a portal that never answers as unavailable (`crates/tn-ckan-server/src/server.rs:1155-1180`, `:1477`, `:1499-1523`). The omitted portals are named only in the log: the response contract has no field for them, and if all fail the result is an empty list rather than an error. Results are concatenated portal by portal with no cross-portal ranking. (2) `get_administrative_divisions` fetches four fixed Interior datasets, joins them and reports disagreements and unavailable sources in the result (`crates/tn-html-crawl/src/divisions.rs:288-515`, `crates/tn-html-crawl/src/interieur_server.rs:926-985`). Elsewhere, per-portal health state and a jittered recheck stop a dead portal from being hit on every call (`crates/tn-ckan-server/src/registry.rs:74-118`). No automatic fallback between portals exists; documents that say 'fall back' are not matched by code, which only suggests another portal in the error (`crates/tn-ckan-server/src/registry.rs:1017-1040`). Slow-source handling in fan-out tools such as the climate station listing is just the host rate limiter, with no per-item deadline.

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:1499-1523` — each_within: concurrent jobs, each under a timeout, split into answered and missed.
- code — `crates/tn-ckan-server/src/server.rs:1155-1180` — Missed portals are logged and marked unanswered; the contract has no field to tell the caller.
- test — `crates/tn-ckan-server/src/server.rs::one_hanging_portal_costs_search_its_budget_not_more` — Passed in test_all.log: a hanging portal delays search by the budget only and others' answers are kept.
- test — `crates/tn-ckan-server/src/server.rs::search_asks_every_portal_at_once_and_keeps_the_ones_that_answer` — Passed: concurrent query, partial answers kept.
- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — Division assembly reports disagreements and unavailable sources in the result.
- code — `crates/tn-ckan-server/src/registry.rs:1017-1040` — Failure suggests another portal; no automatic fallback.
- code — `crates/tn-ckan-server/src/climate.rs:525-545` — Fan-out per station without per-item deadline beyond the shared limiter.

**Assessment.**

The deep search follows a sound 'don't wait for the slowest' pattern, bounded at 20 s, which is also its upper latency bound. Weaknesses: omitted portals are invisible to the caller, so a partial result is indistinguishable from a complete one (a data-correctness risk for a model), and an all-fail case returns empty instead of an error. The 20 s budget is a constant with no documented derivation from a client deadline. Other multi-request tools lack comparable budgets.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define one rule for multi-source operations: every fan-out has a per-source budget derived from the client deadline, results state which sources answered and which did not (a caveat or field), and all-sources-failed is an error. Alternatives: keep results unchanged and expose the omission in a caveat only. Trade-off: contract change needs the protocol/result-shape owner to approve (see Q081, Q086).

**Validation.** Tests with fake portals where one hangs, one fails and one answers: the response names the omitted portals; with all failing the call returns an error; total time is within the derived budget.

**Related questions.** [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081), [Q210](#q210), [Q206](#q206), [Q219](#q219), [Q083](07-workflow-orchestration-results-and-failure-semantics.md#q083)

**GitHub work.**

- [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q210"></a>

### Q210 — What deadlines should apply to external retrieval, and when should the MCP return partial results rather than wait for the slowest source?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The owner decision on the client-visible deadline is recorded as open (#68 item 15), so UNDECIDED; deadlines exist at several layers but are not derived from one another (PARTIAL); traced in code (CODE_VERIFIED); the number is an owner choice (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

Deadlines in code: outbound connect 10 s, request 60 s, INS 180 s (`crates/tn-http/src/client.rs:108-125`, `crates/tn-http/src/rate.rs:241-251`); tool call 600 s (`crates/tn-mcp-common/src/instrument.rs:139`); parse slot wait 30 s and parse run 30 s (`crates/tn-mcp-common/src/blocking.rs:47-53`); deep search 20 s per portal (`crates/tn-ckan-server/src/server.rs:1477`); `list_portals` 3 s; portal registry first check 10 s, recheck 3 s (`crates/tn-ckan-server/src/registry.rs:74-118`). Retry has an attempt count but no elapsed-time bound (`crates/tn-http/src/client.rs:426-475`). Partial results exist only in the deep search and the division assembly (see Q209); a stale cached value is the only other degraded answer, returned only after the refresh has failed, labelled with a stale caveat (`crates/tn-cache/src/cache.rs:622-640`, `docs/05-architecture/state-and-cache-policy.md:74-93`). The owner decision 'What per-call deadline should a client be able to rely on (e.g. 60 s)?' is open as item 15 of #68, and the prior audit's open question links CODE-07 and tn-http retry budgets to it. Arithmetic from the constants: five attempts of 180 s plus backoff exceed the 600 s tool deadline for INS, and a degraded portal makes every post-TTL cached read wait out the retry window before the stale value is served (confirmed review findings [CR-036](code-review.md#cr-036), [CR-014](code-review.md#cr-014)).

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:139` — TOOL_DEADLINE is 600 s.
- code — `crates/tn-http/src/client.rs:108-125` — Outbound connect 10 s and request 60 s.
- code — `crates/tn-http/src/rate.rs:241-251` — INS request timeout 180 s.
- code — `crates/tn-http/src/client.rs:426-475` — Retry loop with no overall time bound.
- code — `crates/tn-ckan-server/src/server.rs:1477` — Deep search budget 20 s per portal.
- code — `crates/tn-cache/src/cache.rs:540-640` — Stale value only after refresh task ends in error; no timeout around the refresh await.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decision item 15 (Deadlines and budgets) is open: what per-call deadline a client can rely on.
- doc — `docs/05-architecture/state-and-cache-policy.md:74-93` — Rule: stale complete may be served, partial never presented as complete; stale grace measured after TTL.

**Assessment.**

Deadlines exist but are independent constants: a client with a typical 60 s timeout would see the server still working for many minutes (INS worst case beyond 600 s), which the client experiences as a failure while the server keeps using portal capacity. The 'partial rather than wait' rule is applied in one tool only. The rule that a partial result is never presented as complete is documented for caches and not for fan-out. The right numbers are an owner decision informed by client behaviour and MCP guidance, not something code can settle.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide a client-visible budget per operation class (for example lookup, listing, file read, INS observation), derive tn-http retry time budgets and fan-out budgets from it, and adopt the rule 'return what answered within the budget, labelled partial, and a cached stale value as soon as the budget is spent'. Alternatives: keep one global deadline and rely on progress notifications for long calls. Trade-off: shorter budgets fail slow INS calls that currently succeed.

**Validation.** Decision recorded in #68 item 15 and a document; tests with a fake portal delaying beyond budget showing partial or stale labelled results within the budget.

**Related questions.** [Q178](#q178), [Q179](#q179), [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q209](#q209), [Q206](#q206), [Q229](#q229)

**GitHub work.**

- [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149) Retries of one upstream request share an overall time budget shorter than the tool deadline — Bug P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested — Engineering P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q211"></a>

### Q211 — What latency and query-availability improvements result from using local snapshots at different freshness levels, and how should those measured trade-offs be evaluated against each dataset's freshness requirements?

| Field | Value |
|---|---|
| Subcategory | 12.6 External-source latency and freshness trade-offs |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides whether snapshots should exist (UNDECIDED); no local snapshot store exists (NOT_IMPLEMENTED), verified by absence searches; the choice involves freshness, licensing and availability trade-offs for owners (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

No local snapshot of portal data exists. Nothing is ingested ahead of a request: searches for a local database or index (sqlite, postgres, duckdb, tantivy and similar) and for scheduled synchronisation return only two unrelated substring hits each ('misled', 'acronym'). What persists: in-memory caches, an optional JSON-file-per-key INS catalogue cache when `TN_INS_CACHE_DIR` is set (`crates/tn-cache/src/disk.rs`), and a capability-drift baseline file. Caches serve as the nearest equivalent: parsed spreadsheets 24 h plus 24 h grace; INS catalogue 24 h plus 12 h; Interior index 12 h plus 12 h (`docs/05-architecture/state-and-cache-policy.md:105-109`). The policy says INS observations are never cached because 'downtime should fail clearly and not serve stale observation data silently' (`docs/02-server-specs/MCP-03-ins-dataportal-3.md:142`, `docs/05-architecture/state-and-cache-policy.md:108`). The requirement that an answer's freshness be visible exists as a stale caveat on cache hits past TTL; a fresh cached hit carries no age caveat and `retrieved_at` shows call time. No measurement of latency or availability with or without snapshots exists, and no per-dataset freshness requirements are recorded (the transport portal has not answered since 2026-10-12 per #93 and open issue #66, an availability fact that snapshots would affect).

**Evidence.**

- absence — `grep -rniE "sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel" --include=*.rs --include=Cargo.toml crates servers` — 2 lines, both the word 'misled' in comments: no local store.
- absence — `grep -rniE "cron|scheduler|tokio_cron|background (sync|ingest)|periodic(ally)? (sync|refresh)" --include=*.rs --include=Cargo.toml crates servers` — 2 lines, the substring 'cron' inside 'acronym': no scheduled ingestion.
- doc — `docs/05-architecture/state-and-cache-policy.md:105-109` — Cache TTL table; INS observations and CKAN metadata never cached.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:142` — Portal downtime should fail clearly and not serve stale observation data silently.
- code — `crates/tn-cache/src/cache.rs:303-337` — Disk cache behaviour: expired files skipped at open, not deleted; entries bounded.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open items note the transport portal has not answered since 2026-10-12, so its pinned map is stale.
- issue — [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66) — Open portal-drift issue: catalogue-data.transport.tn has not answered since 2026-10-12.

**Assessment.**

Snapshots would improve availability and latency for slow or intermittently failing portals (the registry host answers 502 in bursts, per code comments, and the transport portal has been silent), but they conflict with the current 'fail clearly' rule for INS, add storage and refresh machinery, and raise redistribution and licensing questions for each source (see Q058, Q249; Legal Counsel). Without measurements, the benefit cannot be quantified; any figure would be invented. The existing 24 h parsed-file cache is a snapshot in practice for spreadsheets, in memory only.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: per dataset class, record required freshness (for example INS indicators, administrative divisions, transport stops, climate observations) and choose: live only, TTL cache with stale label, or snapshot with a refresh cadence. Evaluate by measuring availability and p95 latency with and without a TTL cache on the existing parsed-file path first, since that needs no new store. Treat any persistent copy as gated on Legal Counsel's review of the source licences. Alternatives: keep live-only and surface staleness more clearly. Trade-off: a snapshot answer can be wrong in ways the owner currently refuses for INS.

**Validation.** Per-dataset freshness table signed off by the Data Steward; a measured comparison (availability and latency percentiles under injected portal outages) between live, TTL-cache and snapshot modes on at least two datasets.

**Related questions.** [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q212](#q212), [Q213](#q213), [Q215](#q215), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q206](#q206)

**GitHub work.**

- [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 12.7 Caching, materialization, and computation reuse

<a id="q212"></a>

### Q212 — Which processing layers should support caching: source responses, parsed records, normalized data, metadata, query plans, intermediate computations, aggregations, or complete results?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Decision: the layer set is stated as policy in state-and-cache-policy.md (sections 4 and 8) and #68 item 22 records the owner's settlement. Implementation is PARTIAL: only parsed tables, discovery indices and INS catalogue/dimensions are cached; other layers are absent by decision or untouched. Evidence is code inspection plus absence searches.

**Current state (fact).**

Six caches exist, all through tn-cache with TTL plus stale grace and entry/byte bounds: parsed CKAN spreadsheets, INS catalogue, INS dimension elements, Interior listing index and raw dataset pages, Environment workbook list and parsed workbooks (call sites: crates/tn-ckan-server/src/rows.rs:462, crates/tn-ins-client/src/server.rs:1242 and :1264, crates/tn-html-crawl/src/interieur_server.rs:652 and :737, crates/tn-html-crawl/src/environnement_server.rs:371 and :605). So the cached layers are parsed records (tables), metadata for INS and crawl listings, and raw HTML pages. Documented as deliberately uncached: CKAN catalogue metadata and DataStore rows (every call reaches the portal) and INS observations (MCP-03 requires downtime to fail clearly). Not present at all: a query-plan layer, an aggregation or intermediate-computation cache, or a complete-result cache; no local database or materialisation exists. The CKAN client crate has no cache, and the fan-out tools (climate, agri, taxi) call the portal uncached.

**Evidence.**

- doc — `docs/05-architecture/state-and-cache-policy.md:89-117` — Table of TTLs: parsed tabular files 24h/24h, INS catalogue 24h/12h, crawl indices 12h/12h; INS observations 'never'; CKAN metadata and DataStore rows 'never'.
- doc — `docs/05-architecture/state-and-cache-policy.md:207-218` — Section 8 lists what is not cached: INS observations, CKAN metadata and DataStore rows, anything partial, resource maps.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 22 (checked): CKAN metadata caching settled in code on 2026-12-11 by deleting the unused presets; nothing is cached for CKAN metadata.
- code — `crates/tn-ckan-server/src/rows.rs:462-470` — Parsed-file cache via get_or_refresh around download plus parse.
- code — `crates/tn-ins-client/src/server.rs:1242-1270` — INS catalogue and dimension-element caches.
- code — `crates/tn-ckan-server/src/climate.rs:536-539` — Fan-out call with no cache around it.
- absence — `grep -rniE 'sqlite|duckdb|materiali[sz]|precomput|pre-comput' crates servers --include=*.rs --include=Cargo.toml` — No output: no local database, materialisation or precomputation code exists.

**Assessment.**

Inference: caching parsed files is the right first layer because parsing, not downloading, is the measured expensive step (documented parse times of seconds). The documented decision to leave CKAN metadata and rows uncached means a portal outage fails discovery calls and the cache's value is limited to file reads; that was a conscious trade (freshness over availability) but is only partly achieved because file reads still start with an uncached resource_show. No measurement exists to say which further layers (aggregations, complete results) would pay off.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the layer set, add a short layer-by-layer rationale to the cache policy (what each layer is for and why others are excluded) and cache the slow-changing derived fan-out results (climate station vocabularies, agri schemas) as the next layer. Alternative considered: cache CKAN package_search; deferred because the owner chose live metadata. Trade-off: availability during outages versus freshness.

**Validation.** Review of the policy document against the table of caches; a test per cached layer already exists in crates/tn-cache; add a counted-fake-portal test for any new layer.

**Related questions.** [Q213](#q213), [Q216](#q216), [Q217](#q217), [Q206](#q206), [Q214](#q214), [Q215](#q215)

**GitHub work.**

- [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160) Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q213"></a>

### Q213 — What caching strategy is appropriate for each information type based on access frequency, computational cost, change frequency, and freshness requirements?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Decided: the TTL/grace table per information type is stated in the cache policy document. Partial: those strategies are implemented in policy.rs presets, but the table is per source rather than derived from measured access frequency, cost or change rate, and no freshness requirement is documented per user need. Resolving needs an owner view of acceptable staleness.

**Current state (fact).**

Per information type: parsed tabular files 24 h fresh plus 24 h stale grace; INS catalogue 24 h plus 12 h; crawl indices 12 h plus 12 h; INS observations and CKAN metadata/rows never cached (crates/tn-cache/src/policy.rs:146-199; docs table at docs/05-architecture/state-and-cache-policy.md:89-117). The doc gives one-line reasons ('Parsing is the expensive step', 'Metadata only', 'The host is flaky'), and the INS observation exclusion traces to the MCP-03 spec rule that downtime must fail clearly. Eviction is by entry count and byte budget (64 entries/256 MiB for CKAN tables). Strategy is uniform: TTL plus stale-on-failure, no conditional requests (no ETag or If-Modified-Since use anywhere in crates), no access-frequency-based policy. No access frequency, cost or change-rate data is recorded in the repository: no benchmark exists and cache hit/miss counters are in-process only.

**Evidence.**

- code — `crates/tn-cache/src/policy.rs:146-199` — Presets for parsed tabular files, INS catalogue, crawl indices with the TTL and grace values.
- doc — `docs/05-architecture/state-and-cache-policy.md:89-117` — TTL table with reasons per surface.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:138-143` — Spec states portal downtime should fail clearly and not serve stale observation data silently.
- absence — `grep -rniE 'etag|if-none-match|if-modified-since' crates servers --include=*.rs` — No output: no conditional-request revalidation anywhere.
- absence — `grep -rniE 'benchmark|criterion|load test' --include=*.rs --include=Cargo.toml crates servers fuzz` — Matches only unrelated comments (tn-http resolve.rs 'benchmarking' address range; 'exit criterion' comments); no benchmark harness, no criterion dependency, no benches/ directory: no measured cost or frequency to derive TTLs from.

**Assessment.**

The values are reasonable defaults and the stale-grace rule is explicit, but they are not evidence-derived (inference). Uniform 24 h for parsed files ignores that portal files may change daily; conditional revalidation would let a long TTL be safe. Whether a user wants a statistic up to 48 h old (24 h plus grace) is a product freshness question not recorded.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: have the owner record a freshness requirement per information class (for example, 'official statistics: up to X days acceptable with a visible age'); then prefer revalidation using the file's last-modified from resource_show over a fixed TTL. Alternative: keep fixed TTLs and show age to the caller (already done via retrieved_at/stale caveat).

**Validation.** Owner sign-off on a freshness table; a test that a changed resource last-modified causes a refetch; compare hit rate counters after a trial run.

**Related questions.** [Q212](#q212), [Q214](#q214), [Q215](#q215), [Q218](#q218)

**GitHub work.**

- [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) Decide the acceptable staleness of each information type so cache windows can be aligned to it — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q214"></a>

### Q214 — How should cache keys be constructed to recognize equivalent queries while preserving distinctions in parameters, permissions, tenant context, and data versions?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Section 7 of the cache policy decides key safety (printable ASCII, no traversal), not key content, so equivalence/version content is undecided. Implementation is partial: keys are validated and distinguish sheet, but omit portal, URL and version; tenant and permission context do not exist in the product. Code-inspected.

**Current state (fact).**

Keys are built as strings and validated into SafeKey (crates/tn-mcp-security validate::cache_key; policy doc section 7). The parsed-table key is tabular-{resource_id} or tabular-{resource_id}-sheet-{hash of sheet name} (crates/tn-ckan-server/src/rows.rs:424-431); it includes no portal, no file URL, no last-modified and no limits/format, though the resource id is a CKAN UUID. INS keys are ins-catalogue and ins-dim-{cube}-{dimension}; crawl keys carry locale and slug (interieur-fr-{slug}). Equivalence is exact-string only: no normalisation of equivalent arguments is needed because only fetched sources, not query arguments, are cached. There is no tenant, permission or per-user data: the family reads public data and holds no credentials (policy section 8), and the remote edge uses a shared token with no per-user identity, so tenant context in keys is not applicable today. Data version is not in any key.

**Evidence.**

- code — `crates/tn-ckan-server/src/rows.rs:424-431` — Parsed-file key: resource id plus hashed sheet name; no portal, URL or modified date.
- doc — `docs/05-architecture/state-and-cache-policy.md:184-205` — Keys validated as printable ASCII safe file names; says nothing on key content or versioning.
- doc — `docs/05-architecture/state-and-cache-policy.md:207-218` — Secrets and credentials are not cached; the family holds no credentials.
- code — `crates/tn-html-crawl/src/interieur_server.rs:731` — Interior key includes locale and slug.

**Assessment.**

Risk (code-verified, impact inferred): a resource re-pointed to a new file keeps the same key, so the prior parse is served as fresh until TTL. The UUID makes cross-portal collision unlikely but the key does not prove which portal supplied it. When per-user identity arrives (#57), cache entries remain safe only while data stays public; any permission-scoped data would need keys including the principal.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: include a version component (resource last_modified or URL hash) in the parsed-file key, and state in the policy that keys never include principal because data is public, with a rule to reconsider when OAuth (#57) introduces permission-scoped sources. Trade-off: more cache churn when metadata_modified changes spuriously.

**Validation.** Test that changing the resource URL or last_modified yields a miss; policy doc review.

**Related questions.** [Q213](#q213), [Q215](#q215), [Q216](#q216)

**GitHub work.**

- [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q215"></a>

### Q215 — How should cache invalidation, refresh, expiration, and synchronization respond to source updates, corrections, and changes in derived indicators?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CONFLICTING` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Decided in documents: refresh triggers are TTL, an operator command and drift signals. Partial: only TTL expiry and failed-refresh fallback are implemented; code and docs disagree on the other triggers, hence CONFLICTING evidence.

**Current state (fact).**

Implemented: time-based expiry with a stale-grace window; a failed refresh serves the last complete value (crates/tn-cache/src/cache.rs:540-640); drift signals are emitted for capability drift and scraper selector mismatch (crates/tn-ckan-server/src/runtime.rs:143-202, crates/tn-html-crawl/src/environnement_server.rs:618-639) but do not invalidate any cache. Cache::invalidate exists (cache.rs:272) with no caller outside tn-cache tests. The policy doc section 9 and the runbook (docs/06-runbooks/cache-refresh.md:75-82) list 'operator command' and drift signal as refresh triggers; the code has no operator command and no link from a drift signal to a refresh. The only way to force refresh is process restart for memory caches (inference) or deleting the TN_INS_CACHE_DIR files. No synchronisation with source updates exists: no conditional requests, no polling, and key does not carry version. Derived-indicator changes are not applicable as no derived indicators are stored. A stale value is returned only after the refresh fails.

**Evidence.**

- doc — `docs/05-architecture/state-and-cache-policy.md:220-227` — Section 9 states TTL expiry, operator command or drift signal as refresh triggers.
- doc — `docs/06-runbooks/cache-refresh.md:75-82` — Runbook lists the same triggers.
- code — `crates/tn-cache/src/cache.rs:272-279` — invalidate exists.
- absence — `grep -rn 'invalidate(' crates servers --include=*.rs | grep -v 'crates/tn-cache'` — No output: no production caller of invalidate; no operator command.
- code — `crates/tn-cache/src/cache.rs:540-640` — TTL plus fall_back on failed refresh is the only refresh path.
- code — `crates/tn-html-crawl/src/environnement_server.rs:618-639` — Selector mismatch emits a drift signal only.

**Assessment.**

Contradiction: the doc promises triggers the code does not wire. Corrections at the source stay invisible until TTL (up to 24 h, then 24 h more on failure). Impact is bounded by short-lived server processes (inference) but remote mode is long-running.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: either wire drift signals and an authenticated operator action to invalidate, or reword section 9 and the runbook to TTL-only plus restart. Add last-modified revalidation per Q213. Option choice belongs to the Technical Lead.

**Validation.** A test where a drift signal or operator call removes the entry and the next call refetches; or doc-check passing after rewording.

**Related questions.** [Q213](#q213), [Q214](#q214), [Q216](#q216), [Q224](#q224)

**GitHub work.**

- [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule — Documentation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#286](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/286) Disk cache removes expired entry files and treats a clock at or before the epoch as an error — Bug P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q216"></a>

### Q216 — How can concurrent identical requests share an in-progress computation rather than independently performing the same work?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Undecided: no repository document states single-flight as a rule (grep of docs for single-flight/thundering herd/concurrent finds nothing in the cache policy or program docs); the behaviour exists because the prior audit's CODE-06 defect was fixed, and code comments are not a decision. Partial: single-flight covers only the seven get_or_refresh sites; fan-out tools and uncached CKAN calls have none. The mechanism is demonstrated by tests that passed in test_all.log.

**Current state (fact).**

tn-cache serialises refreshes per key with a gate; one caller's refresh runs in a detached tokio task that fills the cache, and queued callers are answered from it or share its failure (crates/tn-cache/src/cache.rs:540-640). Test-verified: concurrent_misses_collapse_into_one_upstream_refresh (8 callers, one upstream call), a_waiter_behind_an_abandoned_refresh_is_answered_by_it, concurrent_failures_collapse_into_one_upstream_attempt (all passed in the baseline run). Seven get_or_refresh call sites use it. Not covered: CKAN package_search, datastore_search, resource_show (no cache crate in tn-ckan-client), list_climate_stations (one request per station through join_all, climate.rs:538), agri schema inspection (agri.rs:427), taxi lines (taxi.rs:261), PDF reads, and INS observations. Distinct keys have distinct gates, so ten different large files are parsed concurrently up to the two parse slots.

**Evidence.**

- test — `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` — Eight concurrent misses cause one upstream refresh; passed in logs/test_all.log.
- test — `crates/tn-cache/tests/cache.rs::a_waiter_behind_an_abandoned_refresh_is_answered_by_it` — Refresh survives its first caller being aborted; passed.
- test — `crates/tn-cache/tests/cache.rs::concurrent_failures_collapse_into_one_upstream_attempt` — A failure is shared across callers waiting at the time; passed.
- code — `crates/tn-cache/src/cache.rs:565-612` — Gate lock, post-wait recheck, detached spawn.
- code — `crates/tn-ckan-server/src/climate.rs:536-539` — join_all fan-out with no single-flight or cache.
- absence — `grep -rn 'get_or_refresh' crates servers --include=*.rs | grep -v 'tests\|tn-cache'` — Call sites only in rows.rs, interieur_server.rs, environnement_server.rs and ins-client server.rs; none in climate.rs, agri.rs, taxi.rs or tn-ckan-client.
- absence — `grep -rniE "single.flight|thundering herd|one upstream refresh|collapse" docs Claude.md CONTRIBUTING.md --include=*.md | grep -v "07-reference/AUDIT\|CHANGELOG"` — Only an unrelated KNOWN-LIMITATIONS.md line about HttpError; no document states request coalescing or single-flight as a rule.

**Assessment.**

Single-flight is well built for what it covers. Gaps: uncached CKAN reads and fan-outs let identical concurrent requests multiply upstream load through the shared per-host bucket (5 rps, burst 10 for default hosts), and a failure is shared only with callers waiting during that flight (the next caller starts afresh).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record in docs/05-architecture/state-and-cache-policy.md that every upstream read reached by concurrent identical calls goes through a per-key single-flight; route the derived fan-out results through get_or_refresh (short TTL) and consider a request-coalescing layer in tn-http for identical GETs in flight. Alternative: leave coalescing to the cache only. Trade-off: coalescing identical in-flight GETs needs care with per-call cancellation.

**Validation.** Counting fake-portal test with concurrent identical fan-out calls asserting one request set.

**Related questions.** [Q212](#q212), [Q215](#q215), [Q221](#q221), [Q223](#q223)

**GitHub work.**

- [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160) Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule — Documentation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q217"></a>

### Q217 — Which frequently requested metrics, joins, aggregations, and analytical results should be precomputed or materialized instead of calculated on demand?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides which metrics, joins or aggregations to materialise; none are materialised. Choosing what to precompute is a product and stewardship call, though the cost side is code-verifiable.

**Current state (fact).**

No precomputation or materialisation exists: nothing is ingested ahead of a request, there is no local store, and all aggregation (windowing, filtering, joins such as the administrative division assembly from crawled data) is done on demand per call. Only the parsed table of a source file and discovery indices are held, as cache entries with TTL, not as a derived or scheduled product. The only background work is a capability check per CKAN portal at startup and a recheck timer for portals found down. The product has no analytics layer that computes metrics across datasets (no joins of INS series with other sources were found).

**Evidence.**

- absence — `grep -rniE 'sqlite|duckdb|materiali[sz]|precomput|pre-comput' crates servers --include=*.rs --include=Cargo.toml` — No output: no materialisation or precomputation code.
- code — `crates/tn-ckan-server/src/registry.rs:732-738` — Background work at startup is a capability check per portal (spawned) plus, when enabled, a recheck timer for portals that are down; neither computes or stores derived data.
- doc — `docs/05-architecture/state-and-cache-policy.md:14-32` — Servers stateless: a tool call must be answerable on its own; continuity only through explicit handles.
- absence — `grep -rniE 'schedule|cron|interval\(' crates/tn-cache/src crates/tn-ckan-server/src crates/tn-ins-client/src --include=*.rs` — No output: no scheduled refresh or precompute job in these crates (the only timers elsewhere are the portal recheck, progress ticks and HTTP keep-alive).

**Assessment.**

The stateless-core design favours on-demand computation, and the product mostly relays rows, so little derived data is requested. Which cross-source metrics users repeatedly ask for is not established (no usage data; metrics are in-process counters). Not established: whether any derived indicator is expensive enough to precompute.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not precompute until usage evidence exists. Record candidates (INS series joins with the governorate table, climate station summaries) in a backlog with the owner; decide by the thresholds in Q218. Alternative: a build-time curated extract, which brings licensing and freshness obligations for the Data Steward.

**Validation.** Owner review of a candidate list with measured request counts and costs.

**Related questions.** [Q218](#q218), [Q212](#q212), [Q213](#q213)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q218"></a>

### Q218 — At what query frequency, computation cost, and data-update rate does precomputation become more efficient than real-time execution?

| Field | Value |
|---|---|
| Subcategory | 12.7 Caching, materialization, and computation reuse |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `INSUFFICIENT` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No threshold is stated anywhere; no measurements exist to derive one. Implementation of any cost model is absent. Evidence cannot establish the break-even point. Resolvable by measurement in code.

**Current state (fact).**

No cost model or break-even analysis exists. The repository has no benchmark or load test (documented as a decision in docs/01-program/TESTING-STRATEGY.md:14-24: no deployment to size against). Individual measurements appear only in code comments (blocking.rs notes a 3.04 s sparse workbook parse and a 3.49 s 1.5 MB PDF parse in a release build, crates/tn-mcp-common/src/blocking.rs:5-9; metrics.rs notes a cached answer under 10 ms, a healthy package_search around 250 ms and a 40 s INS dictionary download, crates/tn-observability/src/metrics.rs:24-31), and in-process metrics count tool latency buckets and cache hits and misses (crates/tn-observability/src/metrics.rs:31-137) without persistence. Query frequency and update rates of sources are not recorded. The documented break-even can only be stated generically: precompute pays when calls per refresh interval times on-demand cost exceeds precompute cost, which needs the three missing inputs.

**Evidence.**

- doc — `docs/01-program/TESTING-STRATEGY.md:14-24` — Load testing deliberately absent; no figures.
- code — `crates/tn-mcp-common/src/blocking.rs:5-9` — Code comment records two one-off parse timings: 3.04 s sparse workbook, 3.49 s 1.5 MB PDF (release build).
- code — `crates/tn-observability/src/metrics.rs:24-31` — Comment records anecdotal observations used to pick latency buckets: cached answer under 10 ms, healthy package_search in the 250 ms bucket, INS dictionary 40 s for 2.3 MB. Not a benchmark.
- code — `crates/tn-observability/src/metrics.rs:31-137` — In-process per-tool latency buckets and cache hit/miss counters; not persisted.
- absence — `grep -rniE 'benchmark|criterion' --include=*.rs --include=Cargo.toml crates servers fuzz` — Matches only unrelated comments (resolve.rs 'benchmarking' address range, 'exit criterion'); no benchmark harness or criterion dependency exists.

**Assessment.**

Not established: any data to place the threshold. The two-slot parse limit and per-host 5 rps bucket suggest on-demand parsing of the same file repeatedly is already what the parsed cache removes, so most reuse value is captured. Inference, not measured.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: before any precompute, run the measurement gap below and set the rule as: precompute only when expected calls per freshness interval times measured cost exceeds the refresh cost and the owner accepts the staleness. No numbers are proposed here because none exist.

**Validation.** A committed measurement run and a short table of cost, frequency and update rate per candidate.

**Related questions.** [Q217](#q217), [Q213](#q213), [Q212](#q212)

**GitHub work.**

- [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## 12.8 Concurrent execution and workload scheduling

<a id="q219"></a>

### Q219 — How should simultaneous requests be scheduled when they have different computational costs, execution durations, and latency requirements?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides scheduling by cost or latency class; code has no scheduler: concurrent calls run unprioritised on tokio, with only a global parse semaphore and per-host rate buckets. The latency targets are an owner matter.

**Current state (fact).**

Every tool call runs as its own async task under the same 600 s deadline raced against the client's cancellation (crates/tn-mcp-common/src/instrument.rs:139, :254-286). There is no queue, priority or cost estimate per tool. Shared resources impose implicit scheduling: the per-host token bucket (default 5 rps, burst 10, INS 2 rps) serves waiters on first come basis; parse work waits up to 30 s for one of two process-wide slots (crates/tn-mcp-common/src/blocking.rs:47-53, :116). Long calls report progress every five seconds when a progress token is present. Fan-out in search is bounded by a 20 s per-portal budget (crates/tn-ckan-server/src/server.rs:1477). No latency requirement per tool is documented, and there are no measurements.

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:254-286` — Single dispatch path for all tools: deadline, cancellation, panic guard; no class or priority.
- code — `crates/tn-mcp-common/src/blocking.rs:47-53` — Two process-wide parse slots, 30 s wait and 30 s run, regardless of caller.
- code — `crates/tn-http/src/client.rs:428-434` — Per-host token bucket every attempt waits on, no priority.
- absence — `grep -rniE 'priority|workload|admission|head-of-line' crates servers docs --include=*.rs --include=*.md` — Only unrelated matches (rate evidence priority wording, testing-strategy prose); no scheduler or classes.
- code — `crates/tn-ckan-server/src/server.rs:1477-1478` — SEARCH_BUDGET 20 s per portal bounds the fan-out.

**Assessment.**

A cheap lookup can queue behind an expensive fan-out on the same host bucket (X2 review scenario: ten concurrent list_climate_stations calls delay a search past its 20 s budget; arithmetic from code values, not run live). The simple model is defensible for a small public-data server, but the latency target is not stated.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: after the owner states per-class latency targets (Q220), give cheap lookups reserved bucket headroom or a separate limiter for bulk work; otherwise keep unprioritised and document it. Alternatives: client-side hints via annotations on tools.

**Validation.** Loopback test with a counting fake portal: a cheap lookup completes within its target while expensive fan-outs saturate the host bucket.

**Related questions.** [Q220](#q220), [Q221](#q221), [Q222](#q222), [Q224](#q224)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q220"></a>

### Q220 — Should workloads be separated into classes such as interactive lookups, analytical queries, bulk retrieval, and background computation?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No decision record defines workload classes; the code has one path for all tools. Whether classes are needed depends on intended audience and deployment, an owner decision.

**Current state (fact).**

No classification exists. The tool surface mixes interactive lookups (search, metadata), bulk-ish reads (read_tabular with limit up to 500 rows, PDF pages) and discovery fan-outs, all dispatched identically (crates/tn-mcp-common/src/instrument.rs:254-286). Response windows act as de facto class limits: 10 default and 50 maximum catalogue results, 50 and 500 table rows, 10 and 50 PDF pages, 1 MiB hard cap. There is no background computation class because nothing runs outside a call except health checks. A bulk retrieval class does not exist: the 1 MiB cap refuses oversized results rather than streaming them.

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — One 1 MiB response check for every tool; oversize refused, never cut.
- code — `crates/tn-mcp-common/src/instrument.rs:254-286` — Uniform dispatch.
- absence — `grep -rniE 'workload|class(es)? of (call|tool)|bulk' docs/01-program docs/05-architecture --include=*.md` — No workload-class decision in architecture documents (no matching rule).

**Assessment.**

Inference: for a read-only relay with windowed results, a single class with per-call budgets may be adequate for stdio use; remote multi-client use is where classes matter and #57/#67 treat that as future work.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide explicitly 'single class' for now (record why), and define classes only if remote multi-tenant use is pursued. Alternative: two classes, interactive (search, metadata, small windows) and heavy (file parse, fan-out), with separate capacity.

**Validation.** Decision record; if classes are chosen, a test per class on its limit.

**Related questions.** [Q219](#q219), [Q221](#q221), [Q222](#q222)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q221"></a>

### Q221 — How should queues, concurrency limits, and admission policies prevent expensive operations from causing head-of-line blocking?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision states an admission policy beyond the mechanisms that exist. Partial: the parse semaphore, edge rate limit, connection cap and deadlines exist, but there is no queue discipline or in-flight call cap. Parse-slot behaviour is test-verified.

**Current state (fact).**

Mechanisms: two process-wide parse permits with 30 s to obtain and 30 s to run; a parse that outlives its deadline keeps its slot until it stops, so abandoned parses cannot pile up beyond the slots (crates/tn-mcp-common/src/blocking.rs:47-53, :116-146; tests a_slow_parse_is_abandoned_at_the_deadline and an_abandoned_parse_keeps_its_slot_until_it_stops passed). Remote edge: one global governor limiter (default 10 rps, burst 20, crates/tn-mcp-remote/src/config.rs:246-254) returning 429, and a 512-connection semaphore that closes excess connections at accept (serve.rs:305-330). Per host outbound token buckets. No cap on concurrent tool calls, no queue, no per-tool concurrency limit. A zombie parse can hold both slots, making every parse for any portal wait and fail with retryable budget_exceeded (review finding [CR-015](code-review.md#cr-015), code-checked in blocking.rs). Head-of-line blocking exists at the host bucket (waiters queue with no limit other than the 600 s deadline) and the per-key gate (all callers wait on one refresh without deadline). Failures are not remembered, so each retry re-downloads and re-parses an expensive failing file (cache.rs:566-600).

**Evidence.**

- code — `crates/tn-mcp-common/src/blocking.rs:105-146` — Slot wait deadline and permit moved into the blocking task.
- test — `crates/tn-mcp-common/src/blocking.rs::an_abandoned_parse_keeps_its_slot_until_it_stops` — Abandoned parse holds its slot; passed in logs/test_all.log.
- code — `crates/tn-mcp-remote/src/serve.rs:222-225` — One global rate limiter for the whole listener.
- code — `crates/tn-mcp-remote/src/serve.rs:305-330` — 512-connection semaphore, excess closed.
- code — `crates/tn-http/src/client.rs:428-434` — Every attempt waits on host bucket with no queue bound.
- code — `crates/tn-cache/src/cache.rs:566-600` — Failure shared only within one flight; no negative cache.
- code — `crates/tn-mcp-remote/src/config.rs:246-254` — DEFAULT_RPS 10 and DEFAULT_BURST 20 for the global edge limiter.

**Assessment.**

Bounded memory and CPU for parse work are good; the gaps are queue depth (unbounded waiters on host bucket) and the chance that a pathological file starves parsing for all portals. A single global edge bucket means one client can exhaust it for others (also documented as drift in TESTING-STRATEGY). The bundled server shares the two slots across portals.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a cap on in-flight tool calls with a fast retryable refusal, negative-cache terminal failures, and bound waiters on host buckets by a short wait budget. Parser containment in a child process is an owner decision (#68 item 13).

**Validation.** Tests: excess calls refused with retryable error; a pathological file does not repeatedly occupy slots; waiters beyond bucket budget fail fast.

**Related questions.** [Q219](#q219), [Q222](#q222), [Q224](#q224), [Q216](#q216), [Q223](#q223)

**GitHub work.**

- [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167) Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#323](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/323) Offline concurrency, soak and multi-token tests exercise the servers under parallel callers — Validation P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q222"></a>

### Q222 — How should execution capacity be allocated between interactive and long-running workloads to preserve responsiveness under load?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision allocates capacity between interactive and long-running work. Implementation is PARTIAL rather than absent: parsing, the main long-running CPU work, is moved off the async workers and capped at two process-wide slots, which reserves the async workers for cheap calls and heartbeats; but the host buckets, memory for downloads and the runtime are shared with no reservation. Allocation is a product and technical trade-off; infrastructure sizing is out of scope.

**Current state (fact).**

Capacity is not partitioned. All tools share the tokio multi-thread runtime (crates/tn-ckan-server/src/runtime.rs:116-124), the default blocking pool, the two parse permits and the per-host buckets. The only isolation is that parsing runs off the async workers, so heartbeats and cheap calls keep running during a parse (blocking.rs module comment). Long calls signal liveness through progress notifications every five seconds (crates/tn-mcp-common/src/progress.rs:42-46). JSON responses up to the 32 MiB default body limit are deserialised inside the async get_json on a runtime worker (crates/tn-http/src/client.rs:32, :304-306), an unmeasured stall risk. Downloaded bytes are held in memory before a parse slot is granted, so memory use by queued parses is not bounded by the slots (rows.rs:462-470 and blocking.rs:116 show the download precedes slot acquisition).

**Evidence.**

- code — `crates/tn-ckan-server/src/runtime.rs:116-124` — Single default multi-thread runtime; no per-class pools.
- code — `crates/tn-mcp-common/src/blocking.rs:5-12` — Parsers moved off async workers because one held a worker for seconds.
- code — `crates/tn-ckan-server/src/rows.rs:462-470` — Download occurs before off_the_workers takes a parse slot.
- code — `crates/tn-mcp-common/src/progress.rs:42-46` — Progress heartbeat for long calls.
- code — `crates/tn-http/src/client.rs:304-306` — get_json deserialises the whole body with serde_json::from_slice inside the async call, on a runtime worker; the default body cap is 32 MiB (client.rs:32).

**Assessment.**

Interactive responsiveness under a parse burst is protected on the CPU side by moving parses to the blocking pool and capping them at two. Responsiveness under load on the host bucket and memory is not protected. Not measured.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: once classes are decided, reserve a share of the host bucket for interactive calls and cap bytes in flight for heavy calls. Capacity numbers should come from measurement, and host sizing stays out of scope.

**Validation.** Load-shaped loopback test: interactive latency stays within target while heavy calls run at their cap.

**Related questions.** [Q219](#q219), [Q220](#q220), [Q221](#q221), [Q224](#q224)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q223"></a>

### Q223 — How will cancellation propagate from an abandoned MCP request to underlying queries, parallel operations, and external retrieval processes?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Decided: docs/01-program/COMPATIBILITY.md:240-251 states that notifications/cancelled (or a closed connection) stops the call by dropping its future, with a stated exception that a shared cache refresh runs to its end, and SECURITY-MODEL.md:31 states every call is stopped when its client cancels it. Partial: the call future and its in-flight HTTP work are dropped, but the detached cache refresh (by documented design) and a running blocking parse continue, and there is no overall retry budget. Dispatch cancellation is test-verified.

**Current state (fact).**

On cancellation (client notification or connection close) dispatch selects the cancellation token first and drops the call future (crates/tn-mcp-common/src/instrument.rs:254-286); counted as cancelled, not as an error. Test: a_call_the_client_cancels_is_dropped (tests/conformance/tests/instrumentation.rs, passed) shows the handler's future is dropped within seconds. Dropping the future drops pending HTTP requests and rate-limiter waits and the search fan-out's join_all (inference from Rust drop semantics; test covers the handler drop only). Not propagated: (a) cache refresh runs in a detached tokio task that continues after all callers cancel and holds the key gate through its retries (cache.rs:587-612; test a_waiter_behind_an_abandoned_refresh_is_answered_by_it shows it continues deliberately); (b) a blocking parse cannot be killed and holds its slot until it ends (blocking.rs); (c) the progress notification write is awaited inside the select arm so cancellation is not polled during it (instrument.rs:269-273). tn-http has no total retry budget: five attempts of up to 60 s (INS 180 s) each. The detach is a deliberate choice so waiters are not restarted.

**Evidence.**

- doc — `docs/01-program/COMPATIBILITY.md:240-251` — States cancellation drops the call's future and what it waits on, except a shared cache refresh, which runs to its end bounded by HTTP timeouts and retries; remote mode cancels on connection close.
- doc — `docs/01-program/SECURITY-MODEL.md:31` — Repeated-call DoS row: 'every call stopped when its client cancels it, or after ten minutes'.
- code — `crates/tn-mcp-common/src/instrument.rs:254-286` — biased select with cancellation first; call dropped.
- test — `tests/conformance/tests/instrumentation.rs::a_call_the_client_cancels_is_dropped` — Cancelled call dropped within five seconds and counted as cancelled; passed.
- code — `crates/tn-cache/src/cache.rs:587-612` — Refresh in detached tokio::spawn keeps running after callers go.
- test — `crates/tn-cache/tests/cache.rs::a_waiter_behind_an_abandoned_refresh_is_answered_by_it` — Abandoned first caller; refresh completes for the waiter; passed.
- code — `crates/tn-mcp-common/src/blocking.rs:15-27` — A thread cannot be killed; abandoned parse holds its slot.
- code — `crates/tn-http/src/client.rs:417-434` — Retry loop of up to five attempts with no overall deadline.
- code — `crates/tn-http/src/retry.rs:38-45` — Default RetryPolicy max_attempts 5; per-attempt timeout comes from rate.rs (180 s for dataportal.ins.tn at rate.rs:241-244).

**Assessment.**

Cancellation reaches the request level but not the shared work, by design for single-flight. Costs: a stalling portal keeps work running to completion after the client has gone (INS worst case exceeds the 600 s tool deadline, from constants, not run live); parse CPU cannot be reclaimed without a separate process (#68 item 13, open). A refresh with no waiters left continues pointlessly.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: let the refresh task stop when its last waiter leaves and no value is wanted (reference count on waiters), add a total retry deadline in tn-http, and decide parser isolation (#68 item 13). Alternative: keep detached refresh for stale-fallback value.

**Validation.** Tests: refresh aborted when waiters reach zero; retry loop obeys a total deadline; abandoned parse behaviour documented.

**Related questions.** [Q221](#q221), [Q216](#q216), [Q224](#q224)

**GitHub work.**

- [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q224"></a>

### Q224 — What backpressure and graceful-degradation behavior should apply when request arrival rates exceed processing capacity?

| Field | Value |
|---|---|
| Subcategory | 12.8 Concurrent execution and workload scheduling |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides overload behaviour (what to shed, in-flight caps) beyond the existing limits; SECURITY-MODEL.md:31 accepts that remote-mode limits bound the rate, not the total cost, and TESTING-STRATEGY.md:17-21 records that load is deliberately not tested. Code has rate limiting and connection refusal but little cost-aware degradation. What to shed first is an owner trade-off.

**Current state (fact).**

At the remote edge, requests over the global limiter get HTTP 429 with a retry hint and connections over 512 are closed at accept (crates/tn-mcp-remote/src/serve.rs:305-330, :467, :512-520; test in serve.rs asserts 429). Parse slot exhaustion returns a retryable budget_exceeded with a suggestion after 30 s (blocking.rs:116-130). Upstream failure degrades to the last complete cached value labelled stale, only after the refresh fails (cache.rs:626-650), and search answers from portals that responded within 20 s while naming those that did not (server.rs:1161, test one_hanging_portal_costs_search_its_budget_not_more passed). Missing: a cap on in-flight calls, shedding of heavy work first, load-aware refusal, and stale-while-revalidate so degraded portals do not delay cached answers. The edge limiter counts requests, not tool calls, and is global rather than per client, although docs/01-program/TESTING-STRATEGY.md:20 claims per-client caps (code at serve.rs:222-225 builds one direct limiter, and docs/01-program/SECURITY-MODEL.md:31 itself says the edge caps are 'global rather than per client', so the two documents disagree). A request count limit does not bound ten-minute calls.

**Evidence.**

- code — `crates/tn-mcp-remote/src/serve.rs:512-520` — 429 response with retry timing.
- code — `crates/tn-mcp-remote/src/serve.rs:305-330` — Connection limit closes new connections.
- test — `crates/tn-ckan-server/src/server.rs::one_hanging_portal_costs_search_its_budget_not_more` — A silent portal costs search its budget; the others' answers are kept; passed.
- code — `crates/tn-cache/src/cache.rs:626-650` — Stale fallback only after refresh failure.
- doc — `docs/01-program/TESTING-STRATEGY.md:17-21` — Claims per-client RPS and burst caps; the code has one global limiter.
- code — `crates/tn-mcp-remote/src/serve.rs:467` — limiter.check() once per HTTP request.
- doc — `docs/01-program/SECURITY-MODEL.md:31` — States the remote edge caps are global rather than per client, and that remote mode's limits bound the rate, not the total cost (accepted residual risk); contradicts TESTING-STRATEGY's 'per-client' wording.

**Assessment.**

The system degrades honestly (retryable errors, labelled stale data, partial search with caveats) but cannot shed load by cost and lets one client drain the shared bucket. Documentation overstates per-client protection. Stale-serving after an immediate refresh failure is slow when the portal times out (five attempts, up to minutes).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add an in-flight call cap with fast 'busy, retry later' errors, bounded stale-while-revalidate, a keyed limiter once identity exists (#57), and correct the docs now. Trade-off: serving stale earlier versus freshness policy (Q213).

**Validation.** Overload test at the edge: excess in-flight calls get fast retryable refusals; per-client fairness test once keyed; doc-check passes.

**Related questions.** [Q221](#q221), [Q222](#q222), [Q223](#q223), [Q215](#q215)

**GitHub work.**

- [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#249](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/249) Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal — Bug P2 — milestone [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4)
- [#323](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/323) Offline concurrency, soak and multi-token tests exercise the servers under parallel callers — Validation P3 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## 12.9 Response delivery and AI-context efficiency

<a id="q225"></a>

### Q225 — For the result-delivery patterns defined in the workflow architecture, how do inline content, Resource references, and follow-up retrieval compare in end-to-end latency, payload size, client round trips, and context consumption?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No workflow-architecture document defining inline/Resource/follow-up patterns exists, so nothing is decided; only the inline pattern plus paging (follow-up retrieval by offset, and search/fetch) exists; verified by code search and no measurement exists.

**Current state (fact).**

The question presumes result-delivery patterns 'defined in the workflow architecture'. No document with that name or those three patterns was found in docs (grep for 'workflow architecture', 'result delivery', 'follow-up retrieval', 'inline content' matched nothing relevant). What exists in code: (1) **inline** delivery, where every structured tool returns the full envelope in the tool result, bounded by per-tool windows and a hard 1 MiB refusal (`instrument.rs:688-738`); (2) **follow-up retrieval** by paging, `limit`/`offset` with `next_offset` (`window.rs:183`), and the two-step `search`/`fetch` pair that returns snippets then a document (`discovery.rs:52-70`); (3) **MCP Resource references**: none, the code never registers resources or emits resource links. Latency, payload size, round trips and context consumption of the three patterns have never been compared; no measurement of any kind exists.

**Evidence.**

- absence — `grep -rniE "list_resources|read_resource|enable_resources|resource_link|ResourceLink|resources/list" crates servers --include=*.rs` — Only a match in a test about a CKAN resource URL (catalog.rs:1202); no MCP Resources capability, resource template or resource_link content is implemented.
- absence — `grep -rniE "workflow architecture|result.delivery|follow-up retrieval|inline content" docs --include=*.md` — No document defines result-delivery patterns (no matches outside the audit working copy).
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — `within_budget` refuses (never cuts) any result whose serialised size, including the text mirror, exceeds the budget, with a BudgetExceeded error suggesting a narrower request.
- test — `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch` — Passed in test_all.log: an over-budget result is refused at dispatch.
- code — `crates/tn-mcp-common/src/window.rs:183` — next_offset(offset, returned, total) supplies the continuation value for follow-up paging.
- code — `crates/tn-mcp-common/src/discovery.rs:52-70` — SearchHit carries id, title, snippet text and url; fetch returns the document, a two-step retrieval.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.

**Assessment.**

Inference: without a stated pattern catalogue the comparison cannot be made. Inline plus paging is the only working pattern; a Resource pattern would only help clients that support resource reads, which varies by client (see Q237). Any latency/round-trip comparison requires the harness that does not exist (Q234, Q237).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) decide which delivery patterns the product supports (inline, paged follow-up, search/fetch, optionally MCP Resources) and record them in ARCHITECTURE.md; (2) for each, measure bytes, tokens, round trips and wall-clock on 5-10 representative tasks using the Q234 corpus and the #83 harness before deciding whether to add Resources. Alternative: keep inline plus paging only and close the Resource question with that rationale; trade-off is clients cannot hold large results out of context.

**Validation.** Written decision record plus a measurement table (bytes, estimated tokens, round trips, latency) for each supported pattern on the same tasks.

**Related questions.** [Q226](#q226), [Q228](#q228), [Q229](#q229), [Q230](#q230), [Q237](#q237), [Q234](#q234)

**GitHub work.**

- [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q226"></a>

### Q226 — How should response construction minimize redundant metadata, excessive nesting, unnecessary fields, and repeated information?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Some minimisation is built (empty caveats omitted, text caps, windows) but the envelope deliberately duplicates caveats and the structured content is mirrored as text; no authoritative policy on redundancy exists.

**Current state (fact).**

The envelope carries `data`, `source` (portal, redacted URL, retrieved_at), `caveats` and a `warnings` copy of the caveats as sentences; empty caveat/warning lists are skipped on serialisation (`envelope.rs:292-320`). The doc comment states the duplication is 'on purpose' so a model reads the caveat. rmcp mirrors the same JSON into text content, so a successful structured result is counted and sent twice; `dispatch` measures the serialised size over the whole result including the mirror (`instrument.rs:688-738`). Minimising mechanisms: per-tool windows and defaults, a `fields` projection and `distinct` option for DataStore queries (`client.rs:524-553`), text capped at 4,000 characters and a preview preset (`budget.rs:8-48`). Provenance (source object) repeats on every call. No measurement of the redundant fraction exists and no field-level policy is written down.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:292-320` — ResultEnvelope serialises data, source, caveats and a `warnings` copy of the caveats as sentences ('redundant on purpose'); rmcp mirrors the same JSON into text content, so the payload is carried twice (structured_content + text).
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — `within_budget` refuses (never cuts) any result whose serialised size, including the text mirror, exceeds the budget, with a BudgetExceeded error suggesting a narrower request.
- code — `crates/tn-mcp-security/src/budget.rs:8-48` — Budget defaults: 1 MiB response, 1,000 rows, 4,000 chars per text; a preview preset of 128 KiB / 50 rows / 1,000 chars. The comment ties 1 MiB to roughly a quarter of a million tokens (an estimate in a comment, not a measurement).
- code — `crates/tn-ckan-client/src/client.rs:524-553` — DatastoreQuery supports fields projection and distinct, enabling narrower requests.
- test — `crates/tn-mcp-common/src/window.rs::a_request_beyond_the_ceiling_is_capped_rather_than_refused` — Passed: limit above the ceiling is capped, bounding rows per response.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- command — `sed -n 4366,4374p ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/rmcp-3.12.1/src/model.rs` — rmcp 3.12.1 CallToolResult::structured(value) sets content to vec![ContentBlock::text(value.to_string())] and structured_content to Some(value): the same JSON is carried twice in every structured result.

**Assessment.**

Fact: caveats appear twice and the whole envelope appears twice (structured + text) per successful call. Inference: for large row responses the doubling dominates context cost, though the 1 MiB check at least counts it. Removing duplication would trade model-readability of caveats and client compatibility (some clients read only text, some only structuredContent) against tokens; that trade-off is untested.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: measure per-tool serialised size split into data, source, caveats, warnings and mirror; then decide (owner) whether to drop `warnings` when caveats are empty/short, shorten provenance for repeated calls, or return compact text in `content` with the full object only in structuredContent. Test against the clients in Q237. Trade-off: client compatibility versus tokens.

**Validation.** Size breakdown per tool from recorded fixtures before and after, plus a client-compatibility test that caveats remain visible.

**Related questions.** [Q225](#q225), [Q227](#q227), [Q228](#q228), [Q230](#q230)

**GitHub work.**

- [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q227"></a>

### Q227 — How do the serialization and encoding formats already supported compare in serialization time, deserialization time, payload size, memory overhead, and compatibility under representative MCP-client workloads?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Exactly one output encoding exists (JSON), so no comparison of formats exists or can be run today, and no serialisation/size/memory measurement of the one format exists; no decision on alternatives is recorded; absence verified by search.

**Current state (fact).**

Tool results are JSON only: `structured_content` plus a JSON text mirror (rmcp), serialised with serde_json (`envelope.rs:292-320`; size measured with `serde_json::to_writer` into a counting sink, `instrument.rs:756-786`). No alternative encoding (compact tabular text, CSV rendering, MessagePack/CBOR) is offered to clients. The HTTP clients are built without gzip/brotli features (`reqwest` feature list: rustls, charset, http2, json, stream) and the remote edge has no compression layer, so neither upstream nor client-facing transfer is compressed at the application level (grep below). Serialisation time, deserialisation time, memory overhead and payload size have never been measured. Memory for the size check is bounded by design (counting sink, no second copy).

**Evidence.**

- code — `crates/tn-mcp-common/src/instrument.rs:756-786` — serialized_len counts bytes with serde_json into a sink that stops at the ceiling; shows JSON is the only measured encoding.
- code — `crates/tn-mcp-common/src/envelope.rs:292-320` — ResultEnvelope serialises data, source, caveats and a `warnings` copy of the caveats as sentences ('redundant on purpose'); rmcp mirrors the same JSON into text content, so the payload is carried twice (structured_content + text).
- code — `Cargo.toml:67-73` — reqwest built with rustls, charset, http2, json, stream; no gzip/brotli/deflate feature.
- absence — `grep -rniE "gzip|brotli|accept-encoding|CompressionLayer|Content-Encoding" crates/tn-http/src crates/tn-mcp-remote/src --include=*.rs` — No matches: no compression handling in the HTTP client or the remote edge.
- absence — `grep -rniE "toon|msgpack|cbor|rmp_serde|bincode" crates servers --include=*.rs --include=Cargo.toml` — No matches: no alternative serialisation format (TOON, MessagePack, CBOR, bincode) is present.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.

**Assessment.**

The comparison asked for is moot with one format. Inference: the encoding that matters for AI context is the text the model reads (tokens), not wire speed, and MCP clients mostly expect JSON; wire compression is a transport concern outside this repo's scope except as an application requirement. Compact text renderings of tabular rows could reduce tokens but risk client incompatibility and loss of schema.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep JSON as the interoperable format; add a benchmark of serialise/deserialise time, bytes and estimated tokens for the current envelope versus one or two compact row renderings on the Q234 corpus; adopt an alternative only for the text mirror if it shows material token savings and passes the client matrix (Q237). Alternatives: do nothing (no evidence of need).

**Validation.** Offline bench results (time, bytes, token estimate) per encoding on recorded fixtures and a client round-trip test.

**Related questions.** [Q225](#q225), [Q226](#q226), [Q228](#q228), [Q234](#q234), [Q237](#q237)

**GitHub work.**

- [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q228"></a>

### Q228 — What performance and context-consumption effects result from different response-detail and granularity policies across representative query complexities and downstream AI clients?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Fixed per-tool limits and a preview preset exist, but no caller-selectable detail levels or policy, and no measurements; the product decision on granularity is not recorded.

**Current state (fact).**

Granularity today is set per tool by `Window::new(default, max)` (for example catalogue search 10 default / 50 max, table rows 50 / 500, PDF pages 10 / 50), by the caller's `limit`/`offset` and, for DataStore, a `fields` projection (`window.rs`; `client.rs:524-553`). `Budget::preview()` defines a tighter preset (128 KiB, 50 rows, 1,000 chars) (`budget.rs:30-48`); it is used for the sanitiser's per-text cap in search/listing paths (for example catalogue search, `catalog.rs:604-607`, and the interior, environment and INS servers), while the dispatch-level byte check always applies `Budget::default()` (1 MiB) (`instrument.rs:281`). There is no 'summary/detail' parameter and no response-detail level. The effect of any setting on latency, tokens or answer quality across query complexities or clients has not been measured; the code comment equating 1 MiB with about 250k tokens is an estimate.

**Evidence.**

- code — `crates/tn-mcp-security/src/budget.rs:8-48` — Budget defaults: 1 MiB response, 1,000 rows, 4,000 chars per text; a preview preset of 128 KiB / 50 rows / 1,000 chars. The comment ties 1 MiB to roughly a quarter of a million tokens (an estimate in a comment, not a measurement).
- code — `crates/tn-mcp-common/src/window.rs:183` — Window/next_offset mechanics for per-tool page sizes.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — fields projection and distinct as caller-controlled granularity.
- test — `crates/tn-mcp-common/src/window.rs::a_request_beyond_the_ceiling_is_capped_rather_than_refused` — Passed: ceiling caps requested size.
- issue — [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) — M21 evaluation epic (not started): exit criteria include an opt-in eval harness over README questions plus FR/AR/EN variants, token cost per tool response and latency per tool asserted against stated budgets.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- code — `crates/tn-ckan-server/src/catalog.rs:604-607` — Catalogue search uses Budget::preview() for its sanitiser so result lists carry shorter text (titles rather than whole descriptions).
- code — `crates/tn-mcp-common/src/instrument.rs:281` — Dispatch applies within_budget with Budget::default() for every tool, so the response byte ceiling is 1 MiB regardless of tool.

**Assessment.**

Inference: defaults were chosen by judgement (the Window defaults) not by measurement, so whether 50 rows or 10 hits is the right default for a given client is unknown. Larger windows trade context for fewer round trips; the trade-off is not quantified.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define 3-5 representative query complexities (lookup, filtered rows, wide sheet, PDF text, multi-portal search), measure bytes/tokens/latency at 2-3 window sizes per tool, and record default windows with rationale; consider an explicit `detail` parameter only if measurements show benefit. Owner decision on default granularity.

**Validation.** Measurement table per tool and window; evaluation results from the #83 harness on answer correctness at each setting.

**Related questions.** [Q225](#q225), [Q226](#q226), [Q229](#q229), [Q230](#q230), [Q237](#q237)

**GitHub work.**

- [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q229"></a>

### Q229 — How should partial results, resumable retrieval, truncation, and continuation work when a query produces more information than can reasonably be delivered in one response?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Offset paging, truncated caveats and refusal of oversize results exist; there is no resumable/stateful continuation and some tools drop the continuation signal; no policy decision is recorded.

**Current state (fact).**

Continuation is stateless offset paging: `next_offset` is present only when more remains (`window.rs:183`); `truncate` adds a `Truncated{returned,limit}` caveat only when rows were dropped (`envelope.rs:185-194`). An over-1 MiB result is refused, not cut, with a suggestion to narrow (`instrument.rs:688-738`; test passes). Gaps: offset beyond end is an error in page-based tools but an empty page in `query_tabular_dataset` (offset passed to DataStore), `read_tabular_resource` and the environment read tool; the Environment `fetch` renders only the first page and drops `next_offset`, so it gives no signal that more rows remain (`environnement_server.rs:546-583`). Offsets are positional, so a changed upstream dataset between pages can shift rows; no cursor, snapshot or etag is carried. The code does not implement tasks/InputRequired continuation (comment states no server returns them).

**Evidence.**

- code — `crates/tn-mcp-common/src/window.rs:183` — next_offset returns Some only when more remains.
- code — `crates/tn-mcp-common/src/envelope.rs:185-194` — truncate() returns a Truncated caveat only when rows were dropped.
- code — `crates/tn-mcp-common/src/instrument.rs:688-738` — `within_budget` refuses (never cuts) any result whose serialised size, including the text mirror, exceeds the budget, with a BudgetExceeded error suggesting a narrower request.
- test — `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch` — Passed in test_all.log: an over-budget result is refused at dispatch.
- code — `crates/tn-html-crawl/src/environnement_server.rs:546-583` — Environment fetch calls the read tool with limit/offset None (default window of 50 rows) and renders only data.rows into text; total_rows and next_offset are dropped, and the read tool adds no Truncated caveat for paging, so a longer inventory is silently cut.
- test — `crates/tn-mcp-common/src/window.rs::a_request_beyond_the_ceiling_is_capped_rather_than_refused` — Passed: limit capping.
- code — `crates/tn-mcp-common/src/instrument.rs:696-706` — Comment: InputRequired and Task responses are not returned by any server in the family.
- code — `crates/tn-ckan-server/src/rows.rs:484-497` — read_tabular_resource windows parsed rows with skip(offset).take(limit) and no check_offset call, so an offset past the end yields an empty page rather than the PastTheEnd refusal.
- code — `crates/tn-mcp-common/src/window.rs:188-215` — PastTheEnd: the shared rule says an offset past the end is refused, not answered with an empty page; only some tools call check_offset (INS observations, agri, envelope::page).
- code — `crates/tn-html-crawl/src/environnement_server.rs:410-424` — read_environment_inventory also windows with skip/take and no check_offset (empty page past the end).

**Assessment.**

Inference: for the portals here (stateless CKAN/DataStore, parsed files cached 24 h) offset paging is adequate and honest; resumable retrieval across upstream changes is not provided and may not be needed. The dropped `next_offset` in Environment `fetch` is a concrete defect that silently hides remaining rows from a client.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record the continuation policy (stateless offset paging, caveat on every truncation, refuse rather than cut); fix `fetch` to surface `next_offset` or a truncated caveat; unify offset-past-end behaviour; consider carrying the cache timestamp/ETag with each page so a client can detect a mid-paging change. MCP tasks/cursors deferred until a need is shown.

**Validation.** Conformance test over every paged tool: results truncated => caveat and next_offset present; fetch result includes continuation signal; offset past end behaves uniformly.

**Related questions.** [Q225](#q225), [Q228](#q228), [Q230](#q230)

**GitHub work.**

- [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q230"></a>

### Q230 — How should summaries, aggregates, and references allow downstream agents to reason effectively without repeatedly retrieving all underlying records?

| Field | Value |
|---|---|
| Subcategory | 12.9 Response delivery and AI-context efficiency |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** A few summary-like aids exist (search snippets, schema, distinct values, totals), but there are no aggregates and no result handles; whether aggregation is in scope is undecided.

**Current state (fact).**

Reasoning aids available without full retrieval: search hits with snippets then `fetch` (`discovery.rs:52-70`); `get_resource_schema` for column lists; DataStore `distinct` (a 30,768-row station reduced to 12 rows per its doc comment) and `fields` projection (`client.rs:524-553`); totals/next_offset in paged results. Not available: comparisons, grouping, sums or any aggregate: the DataStore query surface is exact match, full text, fields, sort, distinct, limit, offset, and `datastore_search_sql` is deliberately not offered (`ENDPOINT-REFERENCE.md:41-43`). References to prior results are not available: no resource handles, no result cache keyed for the model, so a repeated question re-fetches rows (parsed files are cached server-side for 24 h, which reduces upstream cost, not context cost).

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:524-553` — Query surface lacks comparisons/aggregation; distinct reduces a scan to a small request.
- doc — `docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43` — datastore_search_sql excluded because arbitrary SQL from a model is an injection surface.
- code — `crates/tn-mcp-common/src/discovery.rs:52-70` — search returns snippets; fetch returns the document.
- absence — `grep -rniE "aggregate|group_by|groupby|sum_by|summari[sz]e" crates/tn-ckan-server/src crates/tn-tabular/src --include=*.rs` — Matches are comments and a resource-summary helper (catalog::summarise_resource), not a model-facing aggregate tool.
- code — `crates/tn-cache/src/policy.rs:146-172` — Parsed table cache policy (24 h plus 24 h stale grace) reduces upstream refetch, not model context.

**Assessment.**

Inference: agents analysing a 30k-row table must page rows into context; there is no server-side summary (count, min/max, group) to avoid that. Adding aggregates is a product-scope change (security of query surface, licensing of derived data, determinism) and so needs an owner decision, not just engineering.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide whether to offer a bounded, safe summary tool (row count, distinct counts, min/max per column, top-N values) over already-parsed tables; keep SQL excluded. Alternative: leave aggregation to the client and document it. Pair with Q228 measurements to quantify token savings.

**Validation.** Tokens-per-task comparison with and without the summary tool on the Q234 corpus; security review of the new query surface.

**Related questions.** [Q226](#q226), [Q228](#q228), [Q229](#q229), [Q225](#q225)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 12.10 Performance observability, benchmarking, and testing

<a id="q231"></a>

### Q231 — Which performance indicators should be measured for each tool, query plan, dataset, processing stage, and end-to-end workflow?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Per-tool counts and a latency histogram exist; per-dataset, per-stage, per-workflow indicators do not, and no indicator set is decided.

**Current state (fact).**

Measured per tool: `ok`, `tool_errors`, `protocol_errors`, `cancelled`, `total_micros`, `max_micros` and a latency histogram with bounds 10/50/250/1000/5000/30000/+Inf ms; process-wide: upstream retries and failures, cache hits/misses/stale/incomplete, drift signals, uptime (`OBSERVABILITY.md:76-126`; `metrics.rs:25-31`). Test: `a_successful_call_is_counted_and_timed` passes. Not measured: response bytes, estimated tokens, rows returned, per-dataset or per-portal latency, per-stage time (fetch/parse/sanitise/serialise), concurrency in flight, parse-slot wait, workflow-level (multi-call) timing. Metrics are logged once at shutdown and shown in remote `/readyz`; no exporter.

**Evidence.**

- doc — `docs/04-ops-reference/OBSERVABILITY.md:76-126` — Metrics are in-process counters and a seven-bucket latency histogram, logged once at shutdown and surfaced in remote /readyz; no metrics crate and no Prometheus exporter.
- code — `crates/tn-observability/src/metrics.rs:25-31` — Fixed latency bucket bounds 10/50/250/1000/5000/30000/+Inf ms, chosen from observed portal behaviour; no percentile computation, no payload-size or concurrency series.
- test — `tests/conformance/tests/instrumentation.rs::a_successful_call_is_counted_and_timed` — Passed in test_all.log: a successful call is counted and its latency recorded.
- test — `crates/tn-observability/src/metrics.rs::latency_lands_in_the_bucket_that_distinguishes_fine_from_dying` — Passed: bucket assignment for the seven fixed bucket bounds.
- absence — `grep -rniE "response_bytes|payload_size|tokens|in_flight|inflight" crates/tn-observability/src --include=*.rs` — No size, token or concurrency metric exists in the observability crate.
- code — `crates/tn-observability/src/correlation.rs:62-69` — The only span is `tool_call{server,tool,call_id}`; no child spans per stage.

**Assessment.**

Adequate for a first view of error and latency distribution per tool; insufficient to answer the question as posed. Histogram buckets are coarse (five values below 30 s) so P95/P99 can only be bounded to a bucket. Metrics being process-local and shutdown-logged limits stdio usefulness.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide an indicator set per layer: per tool (latency, bytes, rows, error kind), per portal/dataset (upstream latency, retry count, cache outcome), per stage (fetch, parse, sanitise, serialise), per workflow (calls and total tokens, via the eval harness). Keep cardinality bounded (dataset id as a log field, not a metric label).

**Validation.** A documented indicator table and tests asserting each indicator is fed (as already done for upstream and cache counters).

**Related questions.** [Q232](#q232), [Q233](#q233), [Q235](#q235), [Q237](#q237)

**GitHub work.**

- [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170) Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q232"></a>

### Q232 — How will tracing distinguish time spent in MCP processing, query execution, source retrieval, transformation, response generation, and client-side consumption?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** A correlated per-call span exists, but no stage spans or distributed trace context; client-side consumption is outside the server; no decision recorded.

**Current state (fact).**

Each call is wrapped in `tool_call{server,tool,call_id}` and upstream requests log inside it (`correlation.rs:62-69`; `instrument.rs:221-238`). The span is a tracing span to stderr (JSON when not a terminal); there is no OpenTelemetry layer, no W3C trace context propagation from the HTTP edge, and no child spans for query execution, source retrieval, transformation or response generation (grep below). Total call time is recorded; the split between MCP processing, upstream fetch, parse and serialisation is not. Client-side consumption time is not observable by a server and no client-reported timing exists.

**Evidence.**

- code — `crates/tn-observability/src/correlation.rs:62-69` — The only span is `tool_call{server,tool,call_id}`; no child spans per stage.
- code — `crates/tn-mcp-common/src/instrument.rs:221-238` — Dispatch creates the tool_call span and instruments the router call with it.
- absence — `grep -rniE "opentelemetry|otel|traceparent|tracing-opentelemetry" crates servers Cargo.toml --include=*.rs --include=*.toml` — No matches: no OpenTelemetry integration or trace-context propagation.
- absence — `grep -rnE "info_span!|debug_span!|#\[instrument" crates --include=*.rs` — Two matches only: the tool_call span (correlation.rs:63) and an rmcp serve_inner span (logging.rs:241); no per-stage spans in tn-http, tn-tabular or tn-ckan-server. (The span is attached in dispatch with `.instrument(span)` at instrument.rs:238, which this pattern does not match.)
- doc — `docs/04-ops-reference/OBSERVABILITY.md:76-126` — Metrics are in-process counters and a seven-bucket latency histogram, logged once at shutdown and surfaced in remote /readyz; no metrics crate and no Prometheus exporter.

**Assessment.**

Inference: with only one span, the stage question cannot be answered; Instant timings exist only in tests. The correlation id lets logs be joined per call, which is the foundation for stage attribution. Distributed tracing across a remote client is out of reach without trace-context handling at the edge.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add child spans (validate, upstream_fetch with retry attempt, parse, sanitise, serialise, size_check) with durations in the log; optionally accept a W3C traceparent in remote mode. Keep exporter choice (OpenTelemetry or log-based) as an owner decision and out of the stdio default. Client-side consumption can only be measured by an evaluation harness (#83), not by the server.

**Validation.** A test asserting a recorded-fixture call emits the stage spans with non-zero durations in the captured log.

**Related questions.** [Q231](#q231), [Q233](#q233), [Q237](#q237)

**GitHub work.**

- [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170) Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q233"></a>

### Q233 — How will latency be reported at P50, P95, and P99, alongside throughput, concurrency, payload size, query duration, and processing cost?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Latency is bucketed, but P50/P95/P99, throughput, concurrency, payload size and cost are not reported; reporting method is undecided.

**Current state (fact).**

Per-tool latency is recorded as counts in fixed buckets plus total and max micros (`metrics.rs:25-31`); the snapshot is logged at shutdown and summarised in remote `/readyz` (`OBSERVABILITY.md:76-126`). Percentiles can only be estimated to a bucket boundary; none are computed or published. Throughput and concurrency are not recorded (remote edge limits requests and connections but exports no series). Payload size and 'processing cost' are not recorded. The only percentile arithmetic in the repository is in a manual live harness that measures portal tolerance (`portal_characterisation.rs:172-265`); that harness explicitly refuses to call a maximum a p95 on small samples.

**Evidence.**

- code — `crates/tn-observability/src/metrics.rs:25-31` — Fixed latency bucket bounds 10/50/250/1000/5000/30000/+Inf ms, chosen from observed portal behaviour; no percentile computation, no payload-size or concurrency series.
- test — `crates/tn-observability/src/metrics.rs::latency_lands_in_the_bucket_that_distinguishes_fine_from_dying` — Passed: bucket assignment for the seven fixed bucket bounds.
- doc — `docs/04-ops-reference/OBSERVABILITY.md:76-126` — Metrics are in-process counters and a seven-bucket latency histogram, logged once at shutdown and surfaced in remote /readyz; no metrics crate and no Prometheus exporter.
- code — `crates/tn-http/tests/portal_characterisation.rs:172-265` — Manual, live-only harness with a concurrency ladder and p50/p95 nearest-rank percentiles measuring portal tolerance (not this server's own performance); not run in this audit (live portals unreachable and live tests forbidden).
- code — `crates/tn-observability/src/metrics.rs:95-102` — Documents that only a mean is kept, not a percentile, because the buckets are meant to answer the percentile question.
- absence — `grep -rniE "p50|p95|p99|percentile|quantile" crates/tn-observability crates/tn-mcp-common crates/tn-mcp-remote --include=*.rs` — Only a doc comment (metrics.rs:97-99) stating latency is a mean not a percentile because true p99 needs per-sample memory; no percentile computation.
- absence — `grep -rniE "opentelemetry|prometheus|metrics_exporter" crates servers Cargo.toml --include=*.rs --include=*.toml` — One match only, a module doc comment (crates/tn-observability/src/metrics.rs:5) explaining why the metrics + metrics-exporter-prometheus pair is not used; no exporter or metrics backend in code or manifests.

**Assessment.**

Fact: the data to estimate coarse percentiles exists per process but is lost unless logs are kept. Inference: because no objective exists (Q238) and no deployment is defined, choosing percentile targets now would produce numbers without a target, which TESTING-STRATEGY explicitly warns against; the measurement method can still be settled.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide the reporting method (log-derived histograms, an exporter in remote mode, or benchmark-run reports) and add size and in-flight series; define which percentiles are reported for benchmark runs versus production-like runs. Do not publish latency numbers without the workload and environment they came from.

**Validation.** A benchmark run produces a report with P50/P95/P99, throughput, concurrency and payload size for each tool and states workload and environment.

**Related questions.** [Q231](#q231), [Q232](#q232), [Q234](#q234), [Q236](#q236), [Q238](#q238)

**GitHub work.**

- [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170) Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q234"></a>

### Q234 — What representative benchmark datasets and query suites will test different data volumes, distributions, selectivities, and analytical complexities?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No benchmark dataset or query suite exists (verified by search); selection requires a data steward decision.

**Current state (fact).**

There are no benchmark datasets and no benchmark query suites. The repository has recorded fixtures for parsers and conformance tests (for example crates/tn-html-crawl/fixtures, spreadsheet and CSV samples, conformance golden files in tests/conformance/golden) chosen for functional coverage, not for volume, distribution or selectivity. Surveys and live suites record what portals contain but, per TESTING-STRATEGY, do not exercise tools. Prior audit finding CODE-28 notes the absence of benches; issue #79 lists benches for parse and sanitise as an unstarted exit criterion. The only volume figures in the code are observations in comments (for example a 30,768-row agridata station, a 2.3 MB INS dictionary taking 40 s).

**Evidence.**

- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- doc — `docs/07-reference/AUDIT-2026-11-27.md:1772-1779` — Prior audit finding CODE-28 records 'no benchmarks' (no benches/ dir, no criterion/divan) as P3, performance regressions in parsing/sanitising invisible; the absence persists at the audit commit.
- issue — [#79](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/79) — M17 test foundation epic (not started): exit criteria include 'Benches exist for parse and sanitise'.
- doc — `docs/01-program/TESTING-STRATEGY.md:5-26` — States load testing is 'deliberately absent' as a decision because there is no deployment to size against; bounds are enforced (rate limits, row and byte budgets) rather than measured.
- code — `crates/tn-ckan-client/src/client.rs:524-553` — Comment cites a 30,768-row agridata station as an observed example of volume; not a benchmark dataset.
- code — `crates/tn-observability/src/metrics.rs:25-31` — Comment cites the 2.3 MB INS dictionary taking 40 s as an observation.

**Assessment.**

Inference: the data volumes are driven by external portals the project does not control, so benchmarks should rely on frozen recorded fixtures (deterministic, offline, licence-checked) plus an optional live profile. Licensing of redistributing portal data as fixtures needs the Data Steward (see the licence questions [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059)).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: build a frozen corpus spanning small/medium/large tables (hundreds, tens of thousands, hundreds of thousands of rows where a source offers them), wide sheets, PDF, and filter selectivity from exact id to broad text; add a query suite with expected cost class. Keep fixtures under a licence review. See Q252 for the Tunisia-specific selection.

**Validation.** Corpus manifest committed with sizes, licence status and retrieval dates; the bench runner executes the suite offline.

**Related questions.** [Q252](#q252), [Q235](#q235), [Q236](#q236), [Q233](#q233)

**GitHub work.**

- [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q235"></a>

### Q235 — How will performance regression testing detect changes caused by tool, schema, dataset, query-plan, and processing-logic updates?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No performance regression test or gate exists; golden-surface tests detect tool and schema changes but not speed or size; verified by search.

**Current state (fact).**

There is no performance regression testing: no benchmark target, no baseline file, no CI step comparing time or size (grep in the benchmark absence item over crates, servers, tests/conformance, fuzz, `.github` and Cargo.toml). Related functional guards exist: golden tool-surface files in tests/conformance/golden catch tool and schema changes, and the 1 MiB budget test catches an over-large response (`instrumentation.rs`); drift workflow (`.github/workflows/portal-drift.yml`) detects portal changes, not performance. Dataset, query-plan and processing-logic changes have no latency or size comparison. TESTING-STRATEGY records load/perf testing as deliberately absent.

**Evidence.**

- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- doc — `docs/01-program/TESTING-STRATEGY.md:5-26` — States load testing is 'deliberately absent' as a decision because there is no deployment to size against; bounds are enforced (rate limits, row and byte budgets) rather than measured.
- test — `tests/conformance/tests/instrumentation.rs::a_result_over_the_response_budget_is_refused_at_dispatch` — Passed in test_all.log: an over-budget result is refused at dispatch.
- code — `tests/conformance/tests/instrumentation.rs:283-322` — The over-budget test is the only size-related regression guard.
- code — `.github/workflows/portal-drift.yml:1-30` — Drift workflow targets portal changes and live suites, not performance baselines.
- issue — [#79](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/79) — M17 test foundation epic (not started): exit criteria include 'Benches exist for parse and sanitise'.

**Assessment.**

A response-size regression per tool is the cheapest, most deterministic guard (bytes and estimated tokens on recorded fixtures) and does not need infrastructure; CPU-time regression on shared CI runners is noisy and needs an instruction-count or relative approach. Inference only.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: start with deterministic size-regression tests (bytes per tool on fixtures with committed ceilings) in the normal test run; add parse/sanitise benches with an informational CI comparison (non-blocking until variance is understood); record baselines with commit and toolchain.

**Validation.** Deliberately inflate a response or slow a parser in a branch and show the guard fails; show it passes on main.

**Related questions.** [Q233](#q233), [Q234](#q234), [Q236](#q236), [Q231](#q231)

**GitHub work.**

- [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177) CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q236"></a>

### Q236 — How will stress, spike, endurance, and capacity tests establish the performance limits of individual MCP capabilities?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `DECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** TESTING-STRATEGY records the decision not to load test; the tests themselves do not exist; verified by search. Whether that decision should stand is for the owner.

**Current state (fact).**

Stress, spike, endurance and capacity tests do not exist. The decision is documented: 'Load is not tested at all, and that is a decision rather than an omission' because no deployment exists to size against; bounds are enforced instead (per-portal rate limiting, row and byte budgets, per-client RPS in remote mode) (`TESTING-STRATEGY.md:5-26`). The remote edge uses a governor direct (single, non-keyed) rate limiter (serve.rs imports DefaultDirectRateLimiter), so the document's 'per-client' wording is at odds with a shared bucket (inference from the type; not exercised by a test here). The nearest thing to a limit finding is the manual live ladder against portals (`portal_characterisation.rs`), which finds portal knees (one portal at concurrency 16), not this server's limits; it is not run in CI. Known concurrency-relevant mechanisms: a two-slot parse semaphore, cache budgets (64 entries / 256 MiB), 600 s tool deadline. Whether the ten-minute deadline exceeds the timeouts of real MCP clients is not established here.

**Evidence.**

- doc — `docs/01-program/TESTING-STRATEGY.md:5-26` — States load testing is 'deliberately absent' as a decision because there is no deployment to size against; bounds are enforced (rate limits, row and byte budgets) rather than measured.
- code — `crates/tn-http/tests/portal_characterisation.rs:172-265` — Manual, live-only harness with a concurrency ladder and p50/p95 nearest-rank percentiles measuring portal tolerance (not this server's own performance); not run in this audit (live portals unreachable and live tests forbidden).
- code — `crates/tn-http/src/rate.rs:250-260` — Comment records two live runs disagreeing on where one portal's latency knee is (p95 2,603 ms at concurrency 16 against a 656 ms baseline); the numbers are portal observations recorded in a comment, not reproducible benchmark output.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- code — `crates/tn-mcp-common/src/instrument.rs:139` — TOOL_DEADLINE of ten minutes bounds a call.
- code — `crates/tn-mcp-remote/src/serve.rs:305` — Connection cap via a semaphore sized by config.max_connections.
- code — `crates/tn-mcp-remote/src/serve.rs:222-225` — The remote edge builds one RateLimiter::direct (not keyed) from requests_per_second and burst, i.e. a single shared bucket rather than per-client limits.

**Assessment.**

The decision is reasoned but conflates capacity sizing (infrastructure, out of scope) with application limit discovery: knowing where a single process degrades (memory under concurrent 32 MiB downloads and parses, cache growth, deadline behaviour, upstream rate-limit interplay) is an application property that can be measured without a deployment target. Endurance is relevant to cache growth and stale handling. Inference only; no test has demonstrated a limit. Fact (cross-category): TESTING-STRATEGY says remote mode enforces per-client RPS and burst caps, but serve.rs:222-225 builds one non-keyed governor limiter, a single shared bucket; that documentation/implementation mismatch is owned and tracked by the security and commercial answers (Q126, Q111) and is not duplicated as a gap here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: revisit the decision at application level: a local, offline-fixture stress profile (mock portal) measuring memory, queueing and error behaviour for parse, rows and search at stepped concurrency, plus a soak run for cache growth. Do not publish throughput promises. Requires an owner call to amend the TESTING-STRATEGY decision.

**Validation.** A stress run against a mock portal reports per-capability breaking concurrency, peak memory and error mix, with workload and environment stated.

**Related questions.** [Q233](#q233), [Q235](#q235), [Q238](#q238), [Q234](#q234), [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q126](11-security-architecture.md#q126)

**GitHub work.**

- [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145) Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q237"></a>

### Q237 — How will performance be evaluated across MCP clients and LLM usage patterns, including repeated tool calls and multi-step agent workflows?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No evaluation across clients or LLM usage exists (tracked by #83, not started); no decision on client matrix or workflows.

**Current state (fact).**

Nothing evaluates performance across MCP clients or multi-step agent workflows. The conformance suite drives the servers with an rmcp test client over the protocol, not real clients or models (`tests/conformance`). Issue #83 (not started) plans an opt-in eval harness over README questions with FR/AR/EN variants, recording tool-selection and answer correctness and token cost and latency per tool against stated budgets. Repeated tool calls are visible only as per-tool counters; no call-sequence or per-session accounting exists, and metrics are not tied to a caller by design. Server-side, repeated identical calls rely on caches for parsed files and metadata; the review found some paths (resource_show before cache) always call upstream.

**Evidence.**

- issue — [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) — M21 evaluation epic (not started): exit criteria include an opt-in eval harness over README questions plus FR/AR/EN variants, token cost per tool response and latency per tool asserted against stated budgets.
- absence — `grep -rniE "tool_selection|evals|eval_harness|llm_judge|model_eval" crates servers tests/conformance --include=*.rs --include=*.toml` — No evaluation harness or feature exists in code.
- code — `crates/tn-observability/src/correlation.rs:46-50` — Call ids are pid and sequence, per call; no session or workflow identifier links calls.
- code — `crates/tn-ckan-server/src/rows.rs:395-420` — read path awaits client.resource_show(resource_id) (line 398) before the parsed-file cache is consulted, so a repeated read of a cached table still costs one upstream metadata call.
- doc — `docs/01-program/TESTING-STRATEGY.md:5-26` — States load testing is 'deliberately absent' as a decision because there is no deployment to size against; bounds are enforced (rate limits, row and byte budgets) rather than measured.
- code — `crates/tn-mcp-common/src/instrument.rs:139` — TOOL_DEADLINE is 600 s.

**Assessment.**

Inference: client differences (structuredContent versus text, resource support, timeouts, progress handling) dominate how responses cost context and how repeated calls behave, and are unmeasured. The ten-minute tool deadline (instrument.rs:139) may exceed some clients' own timeouts, in which case slow upstream paths would be abandoned before the server answers; client timeouts were not established in this audit. The resource_show-before-cache cost on repeated reads is tracked as a gap under Q180 (caching) and not duplicated here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: build the #83 harness with a small client/model matrix, define 8-12 multi-step tasks from the Tunisia corpus (Q252), and record per task: tool calls, tool-result tokens, wall-clock, correctness, per client. Add a session/workflow identifier to logs only if privacy review (Security Owner) accepts it.

**Validation.** Dated results table per client/model and commit from the #83 harness.

**Related questions.** [Q225](#q225), [Q228](#q228), [Q233](#q233), [Q252](#q252), [Q180](#q180)

**GitHub work.**

- [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q238"></a>

### Q238 — What performance degradation is acceptable under abnormal workloads, and which operation classes should retain priority when all objectives cannot be met?

| Field | Value |
|---|---|
| Subcategory | 12.10 Performance observability, benchmarking, and testing |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Protective limits exist (rate limit, deadline, budgets, connection cap), but no acceptable-degradation policy or operation-class priority is decided or implemented.

**Current state (fact).**

Behaviour under abnormal load is limited to fixed protections: per-portal rate limiting and retry budgets in tn-http (`rate.rs`), a connection semaphore and edge request limits in remote mode (`serve.rs:305`), a ten-minute tool deadline (`instrument.rs:139`), a 1 MiB result refusal and a two-slot parse semaphore. When a refresh fails the cache serves a stale value with a `stale` caveat; a failing portal degrades to Unavailable rather than blocking startup (`TESTING-STRATEGY.md:13-16`). There is no priority between operation classes (catalogue search, row reads, file/PDF parse, health checks all share the same limits and queues), no load shedding policy, and no stated acceptable degradation (latency, error rate or staleness). Traced in tn-cache: a stale entry is served only after its refresh has failed (cache.rs:540-575, 624-642), so with a degraded portal every post-TTL read first waits for the refresh, including the HTTP client's retries, before the stale value is returned.

**Evidence.**

- code — `crates/tn-http/src/rate.rs:250-260` — Per-portal pacing chosen from measured portal behaviour.
- code — `crates/tn-mcp-remote/src/serve.rs:305` — Connection cap semaphore; no priority classes.
- code — `crates/tn-mcp-common/src/blocking.rs:47-55` — PARSE_SLOTS = 2 permits shared by all parse work.
- code — `crates/tn-mcp-common/src/instrument.rs:139` — TOOL_DEADLINE ten minutes.
- doc — `docs/01-program/TESTING-STRATEGY.md:5-26` — States load testing is 'deliberately absent' as a decision because there is no deployment to size against; bounds are enforced (rate limits, row and byte budgets) rather than measured.
- absence — `grep -rniE "priority|load.shed|shed_load|qos" crates/tn-mcp-remote/src crates/tn-mcp-common/src crates/tn-ckan-server/src --include=*.rs` — No matches: no operation-class priority or load-shedding logic in the remote, common or CKAN server crates.
- code — `crates/tn-cache/src/cache.rs:540-575` — get_or_refresh returns a hit only when it is not stale; a stale entry triggers a refresh (serialised per key) that the caller waits on.
- code — `crates/tn-cache/src/cache.rs:624-642` — fall_back: after a failed refresh the last complete value inside its grace period is served (counted as stale_served, logged), otherwise the error is returned.
- test — `crates/tn-cache/tests/cache.rs::a_stale_but_complete_value_is_served_when_a_refresh_fails` — Passed in test_all.log: a stale but complete value is served when the refresh fails.

**Assessment.**

Inference: because every tool class shares one path, an expensive file parse can crowd out cheap catalogue searches only through the two parse slots and upstream pacing; there is no guarantee for cheap operations. Staleness is a signalled degradation (caveat) which is a good model; latency and error budgets are unspecified. Infrastructure-level overload handling is out of scope here. The fact that a post-TTL read waits on the full refresh (including retries) before stale data is served is a latency-under-degradation risk; its engineering fix is tracked as a gap under Q215/Q224 and is not duplicated here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: owner to rank operation classes (for example 1 health/discovery, 2 catalogue search and metadata, 3 DataStore rows, 4 file and PDF parse), set acceptable degradation per class (staleness window, maximum latency before refusal, error rate), and implement per-class concurrency limits so heavy classes cannot starve light ones. Alternative: accept the current flat model and document it.

**Validation.** Stress test (Q236) showing cheap operations keep their latency while heavy ones are saturated.

**Related questions.** [Q233](#q233), [Q236](#q236), [Q231](#q231), [Q215](#q215), [Q224](#q224)

**GitHub work.**

- [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## Tunisia-specific supplement

<a id="q252"></a>

### Q252 — How will representative Tunisian datasets and workflows be selected to benchmark data correctness, freshness, multilingual search relevance, query behavior, geographic operations, and end-to-end performance across Arabic, French, and relevant administrative geographies?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No Tunisian benchmark corpus or selection method exists (verified by search); selection involves data stewardship and an authoritative geography reference.

**Current state (fact).**

No benchmark selects representative Tunisian datasets or workflows. What exists as building blocks: governorate matching across French, Arabic and transliterations with tests (`a_name_matches_across_scripts_spellings_and_articles`, `every_name_finds_its_own_governorate_and_no_other`, both passed) in `governorates.rs`; an accent/Arabic folding function (`fold`) with an idempotence test; HTML-crawl fixtures for the interior ministry's divisions; freshness signalling (`retrieved_at`, `stale` caveat) and a drift workflow; and tests of climate, agriculture and transport tools on recorded data. No correctness oracle exists for data values, no relevance judgments for multilingual search, no geographic operation benchmark (the code has no spatial queries beyond name matching), and no freshness measurement against portal update times. The research evidence shows known variation in the geography: the INS national classification lists 24 governorates, 264 delegations and 2,083 sectors at 2012-12-31 while a portal dataset reports 274 delegations, so correctness oracles must name a vintage.

**Evidence.**

- test — `crates/tn-mcp-common/src/governorates.rs::a_name_matches_across_scripts_spellings_and_articles` — Passed in test_all.log: governorate names match across Arabic, French and transliterations.
- test — `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` — Passed: no cross-matching between governorates.
- test — `crates/tn-mcp-common/src/text.rs::folding_is_idempotent` — Passed: folding is idempotent (text normalisation for matching).
- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Table stores French, Arabic, aliases and portal spellings only; no INS code, validity date or vintage.
- absence — `grep -rniE "criterion|divan|#\[bench\]|\[\[bench\]\]|k6 |loadtest|load.test|stress test|soak|hyperfine" crates servers tests/conformance fuzz .github Cargo.toml --include=*.rs --include=*.toml --include=*.yml` — Only incidental matches (the words appear in unrelated identifiers/prose); no benchmark crate, [[bench]] target, `benches/` directory, load tool or workflow step exists. The repo has no criterion or divan dependency.
- absence — `grep -rniE "relevance|ndcg|recall@|precision@|mrr|judg(e)?ments" crates tests/conformance --include=*.rs` — One incidental match (a comment in agri.rs:412 about catalogue ordering by relevance); no search-relevance evaluation or judged query set exists.
- issue — [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83) — M21 evaluation epic (not started): exit criteria include an opt-in eval harness over README questions plus FR/AR/EN variants, token cost per tool response and latency per tool asserted against stated budgets.
- external — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — INS publication of the national classification of administrative units states 24 governorates, 264 delegations and 2,083 sectors at 31 December 2012 (read from the PDF for this audit).
- code — `crates/tn-html-crawl/src/divisions.rs:15-26` — Module doc records (measured 2026-08-17) that the two interior-ministry delegation datasets disagree: one sums to 264, the other to 274, across eight governorates.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed in test_all.log: pins the 264 vs 274 disagreement against recorded fixtures.

**Assessment.**

Inference: a credible Tunisian benchmark needs (a) frozen recorded fixtures per source family with licence status, (b) a judged AR/FR/EN query set including diacritic and transliteration variants (known gaps from probing: decomposed accents, NBSP, Tunisian gaf not matched), (c) administrative-geography cases versioned by vintage (INS 2012 versus later portal figures), (d) freshness cases using the stale and drift signals, and (e) end-to-end timing tasks. Selection of 'representative' datasets is a stewardship judgement, not a code fact.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Data Steward and Product Owner choose 10-20 datasets across the four CKAN portals, INS and the interior and environment sources by usage and risk; build 60-100 judged queries in AR/FR/EN with expected tool and answer; add geography cases keyed to a named INS vintage; add freshness cases against recorded portal modification dates; run via the #83 harness and the Q234 bench runner. Respect licence review before committing any fixture.

**Validation.** Committed corpus manifest and judged query file; a run reporting per-language match rate, answer correctness, staleness handling and timing, reproducible offline.

**External sources.**

- Classification Nationale des Unites Administratives, Code geographique tunisien (2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q234](#q234), [Q237](#q237), [Q231](#q231)

**GitHub work.**

- [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task — Validation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#143](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q175](#q175), [Q176](#q176), [Q177](#q177), [Q178](#q178), [Q179](#q179), [Q180](#q180), [Q187](#q187), [Q219](#q219), [Q220](#q220), [Q222](#q222), [Q238](#q238) |
| [#147](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/147) Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q176](#q176), [Q179](#q179), [Q181](#q181), [Q183](#q183), [Q185](#q185), [Q187](#q187), [Q193](#q193), [Q194](#q194), [Q196](#q196), [Q199](#q199), [Q202](#q202), [Q203](#q203), [Q218](#q218) |
| [#149](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/149) Retries of one upstream request share an overall time budget shorter than the tool deadline | Bug | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q178](#q178), [Q206](#q206), [Q210](#q210) |
| [#278](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/278) HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested | Engineering | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q178](#q178), [Q206](#q206), [Q210](#q210) |
| [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q180](#q180), [Q206](#q206), [Q208](#q208), [Q214](#q214) |
| [#280](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/280) Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered | Engineering | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q180](#q180), [Q206](#q206), [Q208](#q208) |
| [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q181](#q181), [Q224](#q224) |
| [#139](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q184](#q184) |
| [#180](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/180) A client that stops reading progress notifications cannot hold a tool call past its deadline | Engineering | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q186](#q186) |
| [#112](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/112) Decide the orchestration boundary between client-driven tool calls and server-side composite tools | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q188](#q188) |
| [#113](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/113) Decide which operations accept several identifiers per call and the per-call caps that apply | Decision | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q189](#q189) |
| [#157](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/157) Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q190](#q190), [Q191](#q191), [Q206](#q206), [Q208](#q208) |
| [#204](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/204) Evaluate resource ids in search summaries and sample rows in schema output against call counts | Investigation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q192](#q192) |
| [#188](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/188) Climate date windows older than the latest 2,000 rows return rows or state the oldest date read | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q195](#q195) |
| [#198](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/198) Measure INS indicator search and key lookup time on the largest dimension and decide on an index | Investigation | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q197](#q197) |
| [#199](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/199) Selectors, parsed coordinates and folded names are prepared once, not on every call and page | Engineering | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q198](#q198) |
| [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q198](#q198), [Q211](#q211) |
| [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q199](#q199), [Q200](#q200), [Q201](#q201), [Q204](#q204), [Q205](#q205), [Q217](#q217), [Q230](#q230) |
| [#144](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/144) Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q206](#q206), [Q209](#q209), [Q210](#q210) |
| [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence | Investigation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q207](#q207) |
| [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q207](#q207) |
| [#160](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/160) Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q208](#q208), [Q212](#q212), [Q216](#q216) |
| [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q209](#q209) |
| [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q209](#q209) |
| [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136) Decide the acceptable staleness of each information type so cache windows can be aligned to it | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q213](#q213) |
| [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187) state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule | Documentation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q215](#q215), [Q216](#q216) |
| [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151) Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q215](#q215), [Q223](#q223), [Q224](#q224) |
| [#286](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/286) Disk cache removes expired entry files and treats a clock at or before the epoch as an error | Bug | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q215](#q215) |
| [#161](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/161) Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q221](#q221), [Q222](#q222), [Q224](#q224) |
| [#167](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/167) Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q221](#q221) |
| [#323](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/323) Offline concurrency, soak and multi-token tests exercise the servers under parallel callers | Validation | P3 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q221](#q221), [Q224](#q224) |
| [#249](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/249) Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal | Bug | P2 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) | [Q224](#q224) |
| [#121](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/121) Decide the supported result-delivery patterns and a per-tool response-size budget | Decision | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q225](#q225), [Q226](#q226), [Q228](#q228) |
| [#148](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/148) Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q225](#q225), [Q227](#q227), [Q233](#q233), [Q235](#q235) |
| [#176](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/176) Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task | Validation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q228](#q228), [Q237](#q237), [Q252](#q252) |
| [#154](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/154) Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q229](#q229) |
| [#170](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/170) Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q231](#q231), [Q232](#q232), [Q233](#q233) |
| [#171](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/171) Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q234](#q234), [Q252](#q252) |
| [#177](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/177) CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests | Validation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q235](#q235) |
| [#145](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/145) Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q236](#q236) |
