# ADR-0005: Query and analytical execution model

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Product Owner |
| Questions | [Q051](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q051), [Q060](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q060), [Q061](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q061), [Q064](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q064), [Q065](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q065), [Q067](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q067), [Q069](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q069), [Q070](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q070), [Q071](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q071), [Q072](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q072), [Q074](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q075](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q075), [Q077](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q077), [Q188](../audit-2026-12/12-performance-architecture.md#q188), [Q189](../audit-2026-12/12-performance-architecture.md#q189), [Q199](../audit-2026-12/12-performance-architecture.md#q199), [Q200](../audit-2026-12/12-performance-architecture.md#q200), [Q201](../audit-2026-12/12-performance-architecture.md#q201), [Q204](../audit-2026-12/12-performance-architecture.md#q204), [Q205](../audit-2026-12/12-performance-architecture.md#q205), [Q217](../audit-2026-12/12-performance-architecture.md#q217), [Q230](../audit-2026-12/12-performance-architecture.md#q230) |
| Decision issue | (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine) |

## Context and problem

The workspace has no persistent data store, query language, query planner or query engine; no manifest declares a database, search index, embedded store, geospatial or columnar dependency (absence searches recorded in the answers for [Q060](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q060) and [Q069](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q069)). Each tool takes typed arguments and runs a fixed procedure. Queries are passed through to the source where it can filter:

- CKAN reads push exact-match filters, full text, projection, sort, limit and offset to the portal (`crates/tn-ckan-client/src/client.rs:524-546`).
- Statistics reads push indicator, region, dimension and period range to the statistics institute's portal (`crates/tn-ins-client/src/observations.rs:496-530`).
- Spreadsheet-backed tools offer only `limit`, `offset` and `sheet`; limits are clamped by a shared window type (`crates/tn-mcp-common/src/window.rs:44-75`).

Local computation is narrow: governorate name matching, date windows over climate rows, and one haversine distance (`crates/tn-ckan-server/src/places.rs:222-236`). Writes and calls to the CKAN SQL endpoint are excluded by documented rule and by a conformance test (`tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql`), so range comparisons, grouping, aggregation, joins and statistics are not offered ([Q065](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q065), [Q067](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q067)). The missing range comparison already shows: climate reads fetch the newest 2,000 rows of a station and apply date bounds locally, so a date window cannot reach older rows; the answer discloses this by caveat (`crates/tn-ckan-server/src/climate.rs:876-904`; [Q071](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q071)).

Orchestration is done by the AI client through successive calls. No tool accepts a plan or a cross-source request; the only server-side wrapper around a call is the `dispatch` function (`crates/tn-mcp-common/src/instrument.rs:126`) with its 600-second deadline (`crates/tn-mcp-common/src/instrument.rs:139`), and sequence is guided by prose in the server instructions (`crates/tn-ckan-server/src/server.rs:24-44`; [Q074](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q075](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q075)). Four tools combine sources, each in its own way ([ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md)).

Thirteen of the fourteen records on query semantics, and every record on orchestration and local engines, are undecided. The open choice is the same one in all of them, and it is also item 21 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (whether the refusal of the SQL endpoint covers SQL the server would compile from schema-checked predicates) and the predicate work in [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).

## Decision drivers

- Correct answers to questions users actually ask, including date ranges and simple totals.
- The project's injection-averse, read-only stance and its refusal of model-written SQL.
- No new state without a reason: a store brings freshness, retention, licence and invalidation obligations ([ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Clear contracts: today the word `filters` means column equality on CKAN reads and element-key equality on statistics reads, and nothing tells a client which operators each tool supports ([Q064](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q064)).

## Constraints and requirements

- No model-written query text reaches a portal.
- Scan cost has never been measured, so any claim that local scans are cheap or expensive is an inference ([Q061](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q061)); performance claims wait for [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
- Hosting and infrastructure are out of scope; any engine considered here is in-process and rebuildable.

## Options considered

**Option A: retrieval gateway only (current behaviour, written down).** Tools pass filters to sources and return bounded windows; analysis is the client's job.

- Gains: no new state or dependency; matches the code; small attack surface.
- Costs: date ranges and totals stay unavailable where the source cannot compute them; incomplete windows must keep being caveated.
- Proposed as the default until the owner decides otherwise.

**Option B: structured, schema-checked predicates.** Add range and simple aggregate predicates expressed as typed arguments, validated against the resource schema, and compiled by the server into the portal's own query form (including, if the owner allows, the SQL endpoint).

- Gains: answers date-range and total questions at the source with bounded results.
- Costs: compiled SQL is a new injection-sensitive path; needs the owner's answer to item 21 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) and a guard that replaces the current test.
- Candidate for the owner; the records treat it as the smallest step beyond Option A.

**Option C: embedded local engine on derived, rebuildable data.** Load fetched windows into an in-process analytical engine for grouping and joins.

- Gains: cross-dataset joins and statistics inside one call.
- Costs: large dependency surface, ingestion limits, cache invalidation (nothing invalidates today), methodology governance for derived indicators ([Q051](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q051)).
- Not proposed without demand; the records suggest a prototype against three representative questions compared with delegation if the owner wants analytics.

**Option D: delegate analytics to a downstream tool.** The product stays a gateway and documents how results feed another analytical tool.

- Gains: no engine to maintain.
- Costs: users need a second tool; provenance must survive the hand-off.

**Orchestration ([Q074](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q075](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q075), [Q077](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q077), [Q188](../audit-2026-12/12-performance-architecture.md#q188), [Q189](../audit-2026-12/12-performance-architecture.md#q189)).**

- Option O1: client-driven calls, admitting small deterministic read-only composite tools only when the sequence is common, per-source failure and provenance fit one envelope, and the result stays within the size budget. Proposed in the records.
- Option O2: a general server-side plan executor. Not proposed: new state and failure modes without evidenced demand.
- Option O3: MCP prompts as workflow guides. Depends on the feature decision in [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).

## Proposed decision and rationale

Proposed for the Product Owner to approve or replace:

1. Record Option A as the current analytical scope: no store, index, planner or engine is added until the owner approves a broader scope ((issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine)).
2. Put Option B to the owner as the next candidate, together with item 21 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68): decide whether structured range and simple aggregate predicates are in scope and whether server-compiled SQL from schema-checked predicates is acceptable ((issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine)).
3. Decide whether summary or aggregate tools are offered, and which derived metrics or joins, if any, warrant precomputation ((issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine)); decide whether derived indicators are in scope and how methodologies would be versioned ((issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine)).
4. Record Option O1 as the orchestration boundary, with written admission criteria for composite tools, and a multi-entity retrieval policy ((issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply)).
5. Whatever the scope decision, publish a per-tool query-capability matrix (operators supported, pushed down or local, bounds) checked against the published schemas ((issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap), (issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap), (issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap)).

Rationale: the code embodies Option A and Option O1 consistently, and both fit a read-only family over unreliable portals. Writing them down costs little and makes the next step, Option B, a deliberate choice with its own guard rather than a drift.

## Consequences and trade-offs

Positive:

- Clients learn which operators each tool supports.
- The SQL refusal becomes a stated scope rule with an owner, not only a test.
- Composite tools get an admission test.

Negative:

- Under Option A, date-range and total questions keep needing multiple calls or remain partially answerable.
- Option B, if approved, creates a new injection-sensitive code path and a contract for predicate semantics that must be versioned ([ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).
- Option C, if approved later, changes the stateless design and pulls in caching and rights decisions.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-ckan-client` (DataStore queries), `crates/tn-ckan-server` (climate, places, rows), `crates/tn-ins-client` (observations), `crates/tn-tabular`, `crates/tn-mcp-common` (window, dispatch).
- Contracts: tool input schemas; the read-only and SQL conformance tests in `tests/conformance/tests/read_only.rs`.
- Data domains: tabular rows, climate observations, statistics series.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: Option B must keep model text out of any compiled query; a replacement guard would assert that only schema-validated column names and typed literals reach the SQL builder.
- Privacy: aggregation can reduce or increase re-identification risk; any aggregate tool needs the posture in [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
- Compatibility: new predicate arguments are minor changes; changing the meaning of `filters` is a semantic change that [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) proposes to treat as major.
- Performance: no figures exist; [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md) governs measurement.

## Validation

- The query-capability matrix exists and a conformance test checks it against tool schemas.
- If Option B is approved: fixture-based tests prove range and aggregate results equal a reference computation, and a guard proves no free text reaches the compiled query.
- If a composite tool is admitted: its per-source status and provenance are tested with one source failing.

## Review this decision when

- Users repeatedly ask range or total questions that the gateway cannot answer in one bounded call.
- A source starts offering server-side aggregation or a stable bulk export.
- The owner answers item 21 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Measured scan or response costs from [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md) show the gateway approach failing a stated objective.

## Related work

- Gaps: (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap), (issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap), (issue pending: Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap).
- Risks: [R-15](../audit-2026-12/architecture-risk-register.md#r-15), [R-13](../audit-2026-12/architecture-risk-register.md#r-13).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
