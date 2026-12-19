# 6. Data representation, query model, and analytical execution

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q060 to Q073: 14 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how data is represented while the servers handle it, which query operations a client can express, and what analytical computation happens between the portal and the answer. The servers in this repository are read-through gateways to Tunisian government portals. They hold no dataset at rest, so most of this category's questions ask whether a store, an index, a query engine or a planner should exist, and the records show that none does today.

The category answers the question range [Q060](#q060) to [Q073](#q073) (fourteen questions). It leaves these subjects to its neighbours:

- Query performance, scan cost and memory under load belong to category 12 (performance architecture).
- Query security, such as injection surfaces and the read-only guarantee, belongs to category 11 (security architecture).
- Result paging, completeness markers and continuation belong to category 7 (workflow orchestration, results and failure semantics).
- The canonical cross-source data model belongs to category 4, and provenance, temporal meaning and freshness belong to category 5. This category only states what the query layer does with names, units and dates today.

## Current-state architecture

Fact only. The workspace has no persistent data store: no manifest declares a database, search index, embedded store, geospatial or columnar dependency, and no source file mentions a query planner, query engine or SQL parser (absence greps recorded in [Q060](#q060) and [Q069](#q069)). Three transient representations exist.

- DataStore rows from CKAN portals (the open-data platform behind most sources) are passed through as JSON maps with the portal's own columns and types, sanitised per cell and never cached (`crates/tn-ckan-server/src/rows.rs:202-300`, `docs/05-architecture/state-and-cache-policy.md:109`).
- Spreadsheets are parsed into a row-oriented `TabularTable` of `Cell` values (null, integer, float, boolean, text) with a column type inferred from the data (`crates/tn-tabular/src/table.rs:11-90`), and kept in a bounded in-memory cache with a 24 hour preset (`crates/tn-cache/src/policy.rs:146-156`).
- Statistics from the national statistics institute are series of period and optional number points (`crates/tn-ins-client/src/observations.rs:1040-1049`).

There is no query language. Each tool takes typed arguments and runs a fixed procedure ([Q064](#q064), [Q069](#q069)). CKAN reads push exact-match filters, full text, projection, sort, limit and offset to the portal (`crates/tn-ckan-client/src/client.rs:524-546`). Statistics reads push indicator, region, dimension and period range to the portal (`crates/tn-ins-client/src/observations.rs:496-530`). Spreadsheet-backed tools offer only `limit`, `offset` and `sheet`. Limits are clamped by a shared window type (`crates/tn-mcp-common/src/window.rs:59-76`).

Local computation is narrow: folded-name matching against a 24-entry governorate table (`crates/tn-mcp-common/src/governorates.rs:64-149`), date windows over climate rows (`crates/tn-ckan-server/src/climate.rs:371-392`), and one geospatial operation, a spherical haversine distance with Earth radius 6371 km (`crates/tn-ckan-server/src/places.rs:225-235`). Climate reads fetch only the newest 2,000 rows of a station and apply `from` and `to` locally, so a date window cannot reach older rows; only the `measurement` filter, which is sent to the portal, narrows the read enough to reach them (`crates/tn-ckan-server/src/climate.rs:709`, `crates/tn-ckan-server/src/climate.rs:876-904`).

Not done anywhere, by documented rule: writes (`CONTRIBUTING.md:28-30`) and calls to the portal's SQL endpoint, which a conformance test keeps out of the code (`tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql`). Range comparisons, grouping, aggregation, joins and statistics are therefore not offered ([Q065](#q065), [Q067](#q067)). Units, dates and column names are returned as the source wrote them; no date library is a dependency of the query paths ([Q063](#q063), [Q066](#q066)). The only cross-dataset assembly is the Interior administrative-division join, which reports source disagreements instead of resolving them (`crates/tn-html-crawl/src/divisions.rs:288-515`).

## Assessment

Status picture, counted from the fourteen records: thirteen questions have an UNDECIDED decision status and one ([Q062](#q062), partitioning) is not applicable because nothing is stored. Implementation is partial for seven questions ([Q060](#q060), [Q063](#q063), [Q064](#q064), [Q065](#q065), [Q067](#q067), [Q068](#q068), [Q071](#q071)), not implemented for six ([Q061](#q061), [Q066](#q066), [Q069](#q069), [Q070](#q070), [Q072](#q072), [Q073](#q073)) and not applicable for one. All fourteen are code-verified. Tests exist for individual behaviours (haversine, comma decimals, governorate matching, the SQL refusal) but none covers a documented query contract, because none is written.

Adequacy (inference): for the present workload, fetching a bounded attributed window on demand, transient row maps are adequate and a local engine would add state the project has avoided on purpose. The material problem is that the boundary is unwritten. Nothing tells a client which tool supports which operator, so the word `filters` means column equality on CKAN reads and element-key equality on statistics reads ([Q064](#q064), [Q065](#q065)).

Edge cases and contradictions:

- The missing range comparison already produces incomplete answers: climate date windows cannot reach rows older than the fetched window, disclosed by caveat ([Q062](#q062), [Q071](#q071)).
- A documentation comment on `DatastoreQuery` still says the SQL endpoint returns HTTP 500, while another comment in the same file and the compatibility document record that it works and that the refusal does not depend on that (`crates/tn-ckan-client/src/client.rs:346-355`, `crates/tn-ckan-client/src/client.rs:522-529`, `docs/01-program/COMPATIBILITY.md:387-391`) ([Q071](#q071)).
- Numeric coercion replaces every comma with a dot, so a thousands-separated text value is misread; a column can be typed float while its cells stay text ([Q068](#q068), [CR-053](code-review.md#cr-053)). A semicolon-delimited CSV with decimal commas is returned garbled with high header confidence ([CR-009](code-review.md#cr-009)), and integer-valued workbook numbers surface as floats ([CR-149](code-review.md#cr-149)).
- Merged cells, year-label headers and oversize cells lose or hide data ([CR-008](code-review.md#cr-008), [CR-050](code-review.md#cr-050), [CR-048](code-review.md#cr-048)).
- Governorates have no stable code ([TD-096](tech-debt-register.md#td-096)), and a review finding, rated plausible rather than confirmed, reports that the division join checks only a lower bound on rows, so an extra row such as a total would be accepted as a 25th governorate ([CR-030](code-review.md#cr-030)).
- Nulls are represented three ways across families, and no precision or rounding rule exists beyond the two-decimal distance ([Q068](#q068), [Q073](#q073)).

Scan cost has never been measured in the repository, so "linear scans are fine" is an inference ([Q061](#q061)).

## Target direction (proposed)

All of the following is proposed and awaits an accountable owner.

1. Settle scope before design. Nine records converge on one open choice: whether the product stays a retrieval gateway, adds structured range or aggregate predicates, adds a local engine, or delegates analytics elsewhere ([#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111)). It is the same question as owner item 21 in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) and the predicate work in [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82). Until it is made, proposed direction is to add no store, index, planner or engine.
2. Write down what exists. Publish a per-tool query-capability matrix listing supported operators, what is pushed to the portal versus done locally, bounds, and consistency across adapters ([#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216), [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216), [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216)), ideally checked against published tool schemas by a conformance test.
3. Write a data-semantics contract covering types, null forms, comma and thousands handling, precision and rounding, units and dates, and the split between parse-time, call-time and never-done transformations ([#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234)). The proposal is to reject ambiguous numbers such as `1,234` rather than guess.
4. Decide cross-dataset semantics: a shared geography key, entity vocabulary, units and time basis ([#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123)). Alternatives are a federation layer (more power, more risk of confident wrong merges) or model-side joins with better metadata (today's behaviour).
5. Correct the stale `DatastoreQuery` comment ([#218](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/218)).

If the Product Owner decides to add analytics, the proposal is to prototype one embedded engine on derived, rebuildable data against three representative questions and compare it with delegation to a downstream analytical tool. Trade-off: more capability against a larger dependency surface, ingestion limits, cache invalidation (no server call invalidates today) and the project's injection-averse, read-only stance. No infrastructure is proposed.

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
|---|---|---|---|
| Analytical scope: structured range or aggregate predicates, any local engine or store, and what is delegated | Product Owner | [Q060](#q060), [Q061](#q061), [Q064](#q064), [Q065](#q065), [Q067](#q067), [Q069](#q069), [Q070](#q070), [Q071](#q071), [Q072](#q072) | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) |
| Cross-dataset semantics: shared geography key, entity vocabulary, units, time basis (the source of the geography key is also an open item in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) | Data Steward | [Q066](#q066) | [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) |
| Content of the data-semantics contract: numeric coercion, nulls, precision, units and dates (the records ask the Technical Lead to write it; the Data Steward reviews the unit and schema authority) | Technical Lead | [Q063](#q063), [Q068](#q068), [Q073](#q073) | [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) |

## Validation plan

Tests that exist today and support current-state claims:

- `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` keeps the SQL endpoint out of the code.
- `crates/tn-ckan-client/src/client.rs::distinct_rides_along_with_a_projection` and `crates/tn-ckan-client/src/client.rs::a_filter_value_containing_a_quote_stays_valid_json` cover pushdown.
- `crates/tn-ckan-server/src/climate.rs::a_comma_decimal_is_read_as_a_number` and `crates/tn-tabular/src/table.rs::column_types_are_inferred_from_data_not_declarations` cover coercion and typing.
- `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` covers name resolution.
- `crates/tn-ckan-server/src/places.rs::the_distance_between_tunis_and_sousse_is_about_right` and `crates/tn-ins-client/src/observations.rs::monthly_values_are_ordered_by_date` cover distance and series order.

Does not exist yet, and would be needed: a conformance test that compares the capability matrix with published tool schemas; tests for thousands separators, ambiguous decimals and null forms; a test that every tool naming a place returns one governorate code (only if the key decision is taken); any measurement of scan cost on the largest pinned resource; and, only if the Product Owner decides to add analytics, a prototype report with dependency and memory deltas under the ingestion caps. Reviews needed: Product Owner sign-off on the scope table, Data Steward review of the data-semantics contract, and Security Owner review before any compiled predicate reaches a portal.

## Cross-references

- [Q020](02-capability-architecture-and-mcp-surface.md#q020): shared conventions for naming, filtering, pagination and sorting across tools (category 2 owns the convention; this category owns what each query operator does).
- [Q023](03-source-integration-and-data-acquisition.md#q023), [Q025](03-source-integration-and-data-acquisition.md#q025): on-demand versus local representation and the ingestion lifecycle (category 3 owns source acquisition).
- [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033) to [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043): canonical data model and semantic interoperability (category 4); [Q066](#q066) stops at the query layer's use of names.
- [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056): caveats, freshness and covered period (category 5 owns provenance and temporal meaning).
- [Q074](07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q075](07-workflow-orchestration-results-and-failure-semantics.md#q075): orchestration of multi-dataset requests (category 7).
- [Q079](07-workflow-orchestration-results-and-failure-semantics.md#q079), [Q080](07-workflow-orchestration-results-and-failure-semantics.md#q080), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081): response shape, pagination and completeness markers (category 7).
- Category 11 owns injection and read-only enforcement; category 12 owns scan cost, memory under parse load and latency, including [CR-007](code-review.md#cr-007) and [CR-024](code-review.md#cr-024).

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 14 | 0 | 13 | 0 | 1 |
| 6.1 Data representation and access structures | 4 | 0 | 3 | 0 | 1 |
| 6.2 Query language and supported operations | 5 | 0 | 5 | 0 | 0 |
| 6.3 Query planning and computation | 5 | 0 | 5 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 14 | 0 | 7 | 6 | 1 |
| 6.1 Data representation and access structures | 4 | 0 | 2 | 1 | 1 |
| 6.2 Query language and supported operations | 5 | 0 | 4 | 1 | 0 |
| 6.3 Query planning and computation | 5 | 0 | 1 | 4 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 14 | 0 | 14 | 0 | 0 | 0 | 0 |
| 6.1 Data representation and access structures | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 6.2 Query language and supported operations | 5 | 0 | 5 | 0 | 0 | 0 | 0 |
| 6.3 Query planning and computation | 5 | 0 | 5 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 14 | 0 | 0 | 14 | 0 |
| 6.1 Data representation and access structures | 4 | 0 | 0 | 4 | 0 |
| 6.2 Query language and supported operations | 5 | 0 | 0 | 5 | 0 |
| 6.3 Query planning and computation | 5 | 0 | 0 | 5 | 0 |

## Answer records

## 6.1 Data representation and access structures

<a id="q060"></a>

### Q060 — Which data representations are appropriate for each workload, such as row-oriented, columnar, document, graph, search-oriented, geospatial, or time-series structures?

| Field | Value |
|---|---|
| Subcategory | 6.1 Data representation and access structures |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document states a representation policy per workload, so the decision is undecided; two transient representations exist (JSON row maps, typed in-memory table) but no columnar, graph, search, geospatial or time-series structure, so implementation is partial; absence verified by search.

**Current state (fact).**

The workspace holds no persistent data store. Three transient representations exist. (1) CKAN DataStore rows are passed through as JSON maps with the portal's own column list and types, sanitised cell by cell and never cached (`crates/tn-ckan-server/src/rows.rs:202-300`, `docs/05-architecture/state-and-cache-policy.md:109`). (2) Spreadsheets are parsed into a row-oriented `TabularTable` of `Cell` values (Null, Integer, Float, Boolean, Text) with an inferred `ColumnType`, held in a bounded in-memory cache keyed by resource id and sheet (`crates/tn-tabular/src/table.rs:11-90`). (3) INS observations are series of (period, f64) points with coordinates keyed by dimension id (`crates/tn-ins-client/src/observations.rs:1040-1049`). Geographic data exists only as latitude/longitude pairs in a place struct filtered by a haversine radius (`crates/tn-ckan-server/src/places.rs:225-235`). No database, search index, geospatial or columnar dependency is declared in any manifest.

**Evidence.**

- code — `crates/tn-tabular/src/table.rs:11-90` — Row-oriented table: Cell enum and per-column inferred type.
- code — `crates/tn-ckan-server/src/rows.rs:202-300` — DataStore rows returned as column/row maps as the portal sent them, with CKAN's declared types.
- code — `crates/tn-ins-client/src/observations.rs:1040-1049` — INS series represented as (period, value) points.
- code — `crates/tn-ckan-server/src/places.rs:225-235` — Haversine on a spherical Earth, radius 6371 km: the only geospatial computation in the workspace.
- doc — `docs/05-architecture/state-and-cache-policy.md:109` — CKAN catalogue metadata and DataStore rows are never cached: every row query goes to the portal.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|tantivy|rocksdb|redb|sled|lmdb|diesel|postgres' --include=Cargo.toml crates servers Cargo.toml` — 0 matches in any manifest: no local database, search index or embedded store dependency.
- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser|duckdb' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no planner, engine or SQL parser exists in the workspace.

**Assessment.**

Inference: for the present workload (answer one question by fetching a bounded window on demand) transient row maps are adequate and a columnar or search representation would add state the project has avoided on purpose (read-only, nothing persisted but a drift baseline and an optional INS catalogue file). Limits: no representation supports analytical scans, text ranking or spatial queries; every analytical need is pushed to the portal or done on at most a few thousand rows. Whether any workload justifies a local representation depends on the scope decision, not on a technical finding.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep transient row-oriented representations until the analytical-scope decision is made. If aggregation or cross-dataset work is accepted, evaluate an embedded columnar engine for derived, rebuildable data rather than a service, weighing the added dependency surface, ingestion limits and cache invalidation (no server calls invalidate today). Alternative: delegate analytics to a downstream service and keep the MCP a thin access layer. Assumption: no commercial or hosting decisions are made here.

**Validation.** Decision recorded in an ADR or KNOWN-LIMITATIONS.md naming the representation per workload; if a store is chosen, a spike measuring parse-to-query time on the largest pinned resource.

**Related questions.** [Q061](#q061), [Q062](#q062), [Q063](#q063), [Q065](#q065), [Q067](#q067), [Q072](#q072)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q061"></a>

### Q061 — Which indexes or specialized access structures are needed for identifier lookups, text search, date ranges, geographic operations, hierarchical queries, and cross-dataset relationships?

| Field | Value |
|---|---|
| Subcategory | 6.1 Data representation and access structures |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision names needed indexes; the MCP builds none (absence verified), and lookups are either portal-side or linear scans, so implementation is not implemented; which indexes the portals have is outside the repository.

**Current state (fact).**

No index or specialised access structure is built or persisted. Identifier lookups rely on the portal (`resource_show`, `package_show`) or on exact string match over cached lists: `Catalogue::cube` and `resolve_cube` scan all cubes linearly and rank substring hits by name length (`crates/tn-ins-client/src/catalogue.rs:133-165`). Text search is delegated to CKAN's `q` or to substring containment over folded names in process; folding and the 24-entry governorate table give name equivalence, not an index (`crates/tn-mcp-common/src/governorates.rs:64-149`). Date ranges are text comparison over a fetched window (`crates/tn-ckan-server/src/climate.rs:371-392`). Geographic search is a linear haversine pass over fetched rows (`crates/tn-ckan-server/src/places.rs:554-560`). Hierarchy (governorate > delegation > imada) is assembled per call from four datasets (`crates/tn-html-crawl/src/divisions.rs:288-515`). No cross-dataset relationship structure exists.

**Evidence.**

- code — `crates/tn-ins-client/src/catalogue.rs:133-165` — Cube lookup is a linear scan with substring matching.
- code — `crates/tn-mcp-common/src/governorates.rs:64-149` — GOVERNORATES: [Governorate; 24] table (line 64); governorate() and same_place() match French, Arabic and Latin spellings folded, by linear find; the only shared entity vocabulary.
- code — `crates/tn-ckan-server/src/places.rs:554-560` — Radius filter and distance rounded to two decimals, computed in-process over rows fetched.
- code — `crates/tn-ckan-server/src/climate.rs:371-392` — Date range (from/to) is applied locally by text comparison on rows already fetched.
- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — The only cross-dataset join: governorates, delegations and imadas assembled from four fixed Interior datasets by folded governorate name; disagreements are reported.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|tantivy|rocksdb|redb|sled|lmdb|diesel|postgres' --include=Cargo.toml crates servers Cargo.toml` — 0 matches in any manifest: no local database, search index or embedded store dependency.
- absence — `grep -rniE 'tantivy|rstar|hnsw|inverted.index|btreeindex|\btrie\b|kdtree|kd_tree|geohash' --include=*.rs --include=Cargo.toml crates servers` — 2 matches, both false positives on the French word 'pluviométrie' (crates/tn-mcp-common/src/text.rs:485, crates/tn-ckan-server/src/server.rs:40); no index or spatial structure crate or type. (The earlier unbounded 'trie' pattern matched 362 lines such as 'entries'/'retries' and was unsound.)

**Assessment.**

Inference: scale today is small (78 INS cubes, hundreds of rows per pinned resource, at most 2,000 rows per climate station read), so linear scans are not shown to be a problem; no measurement of scan cost exists in the repository. The need for indexes arises only if a local store is introduced. Portal-side indexing is the portal's concern and unknown to this audit (not established).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: no index work until the scope decision; if a local engine is adopted, define indexes per access pattern then (identifier hash, folded-name text index, date range, spatial grid for places). Meanwhile record the per-tool scan bounds (already limits) in the capability matrix. Alternative: rely on portal indexes and keep the MCP stateless.

**Validation.** Review against the scope decision; if indexes are added, a benchmark on the largest pinned resource shows lookup latency before and after.

**Related questions.** [Q060](#q060), [Q062](#q062), [Q065](#q065), [Q069](#q069)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q062"></a>

### Q062 — How should datasets be partitioned or clustered by time, geography, institution, or other common access dimensions to reduce unnecessary scanning?

| Field | Value |
|---|---|
| Subcategory | 6.1 Data representation and access structures |
| Decision status | `NOT_APPLICABLE` |
| Implementation status | `NOT_APPLICABLE` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Partitioning or clustering applies to stored datasets; the MCP stores none (absence verified), so no decision is needed unless a store is introduced, which is the scope decision tracked under Q060.

**Current state (fact).**

The MCP holds no dataset at rest: nothing is partitioned, clustered or scanned from local storage. Scanning is bounded by fetch windows instead. Climate reads the 2,000 most recent rows of one station resource, newest first (`DatastoreQuery::new(ROWS_PER_STATION).sort("Date desc")`, `crates/tn-ckan-server/src/climate.rs:709`), and the portal's own resource-per-station layout acts as the partition; the `measurement` filter is pushed to the portal while `from`/`to` are applied locally and cannot reach older rows (`crates/tn-ckan-server/src/climate.rs:876-904`). INS selections push dimension elements and a period range to the portal (`crates/tn-ins-client/src/observations.rs:496-530`). Parsed spreadsheets are cached per resource id and sheet, not partitioned. Taxi and places tools read every pinned resource of a portal up to a row ceiling (`crates/tn-ckan-server/src/taxi.rs:260-266`).

**Evidence.**

- code — `crates/tn-ckan-server/src/climate.rs:709-711` — Climate read fixed at the newest 2,000 rows via portal-side sort.
- code — `crates/tn-ckan-server/src/climate.rs:876-904` — Caveat states that from/to cannot reach rows older than the 2,000 most recent read, because DataStore has no range comparison and SQL is declined.
- code — `crates/tn-ins-client/src/observations.rs:496-530` — GetData request is built as a DataWhere block of dimension/element selections plus an optional Period range; the portal computes the selection.
- code — `crates/tn-ckan-server/src/taxi.rs:260-266` — Taxi tool fetches every wanted resource concurrently up to a per-resource row cap.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|tantivy|rocksdb|redb|sled|lmdb|diesel|postgres' --include=Cargo.toml crates servers Cargo.toml` — 0 matches in any manifest: no local database, search index or embedded store dependency.

**Assessment.**

Inference: because the MCP is a read-through layer, partitioning by time, geography or institution is already determined by how each portal organises resources (one resource per climate station, one dataset per agency). The material scan risk is the opposite: reading a fixed recent window and filtering locally, which silently cannot answer older-range questions except by caveat. This is a scope limit, not a partitioning problem.

**Target recommendation (proposal, not an approved decision).**

No change proposed because there is no stored data to partition. If a local store is adopted under the scope decision (Q060), revisit partitioning by time (period) and by governorate, the two dimensions every current tool already filters on.

**Validation.** Re-evaluate when the Q060 decision is recorded; until then no test applies.

**Related questions.** [Q060](#q060), [Q061](#q061), [Q071](#q071)

**GitHub work.**

No issue: No gap of its own: the question is conditional on introducing a local store, which is decided by the shared gap raised under Q060 ([#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111)); the local-window limitation is already disclosed to callers by a caveat.

---

<a id="q063"></a>

### Q063 — Which transformations should be performed during ingestion and which should be deferred until query time?

| Field | Value |
|---|---|
| Subcategory | 6.1 Data representation and access structures |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** A rule of not normalising across datasets is documented, but no document allocates transformations between fetch-time and query-time, so the decision is undecided; fetch-time parsing and sanitising exist while normalisation is deliberately absent, hence partial.

**Current state (fact).**

There is no ingestion pipeline; the nearest stage is fetch-and-parse on demand. Done when a file is fetched: bounded parse of XLSX/XLS/CSV into typed cells, header detection with a confidence level, column type inference, error cells kept as text, cell truncation at 32 KiB (`crates/tn-tabular/src/parse.rs:584-600`, `crates/tn-tabular/src/limits.rs:49-80`), and sanitising of every portal string before output (`crates/tn-ckan-server/src/rows.rs:275-292`). Column names are kept verbatim and never tidied (`crates/tn-tabular/src/table.rs:77-86`). Done at call time: name folding and matching, comma-decimal parsing of climate values, local date windows, distance, sorting and paging. Deliberately not done anywhere: renaming or normalising columns across datasets, unit conversion and date normalisation (`docs/01-program/COMPATIBILITY.md:530-535`, `README.md:948-952`, `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-125`). No transformed result is persisted; only the parsed table is cached for 24 h.

**Evidence.**

- code — `crates/tn-tabular/src/parse.rs:584-600` — Cell conversion at parse time; formulas are not evaluated; error cells become text.
- code — `crates/tn-tabular/src/limits.rs:49-80` — Default ingestion bounds: 100,000 rows, 512 columns, 32 KiB per cell, 5,000,000 cells, 64 MiB input.
- code — `crates/tn-tabular/src/table.rs:77-86` — Column names used verbatim, never reconstructed.
- code — `crates/tn-ckan-server/src/rows.rs:275-292` — A Sanitiser cleans every column name (clean.text) and every row (clean.row) of the fetched window before output, and its changes become caveats.
- doc — `docs/01-program/COMPATIBILITY.md:530-535` — States that nothing is normalised across datasets because 31 sampled Interior datasets had 30 distinct column-name sets.
- doc — `README.md:948-952` — Repeats the rule: nothing is renamed or normalised across datasets.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-125` — Units are returned verbatim per reading and not normalised; the same measurement appears in conflicting units (Pression atmospherique in hPa and mm/j).
- code — `crates/tn-ckan-server/src/climate.rs:339-363` — valeur typed text upstream; comma replaced by dot, parsed as f64, non-finite values rejected (the caller counts rejected rows, line 787).

**Assessment.**

Inference: leaving normalisation to the reader preserves provenance and avoids confident wrong merges (the project's stated worst failure mode in CONTRIBUTING.md:47-53), but it pushes cleaning, unit reconciliation and date handling onto the model, with no rules written for them. Which fetch-time versus call-time transforms are intended (for example comma decimals, date text) is knowable only from code.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record the split in the data-semantics contract: parse-time (typing, bounds, sanitising, header confidence), call-time (matching, windowing, sorting) and never (cross-dataset renaming, unit conversion), with the reason for each. Alternative considered: a normalised layer built at ingestion; rejected here only as a proposal because it needs the scope decision and a data-steward view on unit and schema authority.

**Validation.** Document reviewed by the Data Steward and each statement tied to a test; sample tools show the documented behaviour.

**Related questions.** [Q060](#q060), [Q066](#q066), [Q068](#q068), [Q073](#q073)

**GitHub work.**

- [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source — Documentation P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

## 6.2 Query language and supported operations

<a id="q064"></a>

### Q064 — What query model should clients use, and how will its semantics remain consistent across different datasets and source adapters?

| Field | Value |
|---|---|
| Subcategory | 6.2 Query language and supported operations |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** The SQL refusal is a documented decision, but the positive query model clients should use is not decided (#68 item 21 is open), so UNDECIDED; each adapter has its own tool-argument model, which is partial consistency; traced in code.

**Current state (fact).**

There is no query language. Clients call tools with typed arguments, each family with its own vocabulary. CKAN: exact-match `filters` (string map), full-text `query`, `fields`, `sort`, `limit`, `offset` passed to `datastore_search` (`crates/tn-ckan-server/src/rows.rs:49-80`, `crates/tn-ckan-client/src/client.rs:524-546`). INS: indicator keys, region, dimension-id to element-key filters and `from_year`/`to_year`, translated into a `GetData` selection that the portal computes (`crates/tn-ins-client/src/server.rs:204-262`). Spreadsheet and Interior/Environment tools offer only `limit`, `offset` (and `sheet`) over a parsed table (`crates/tn-ckan-server/src/rows.rs:82-101`). Typed tools add their own arguments, for example climate `from`/`to` and places `near`/`within_km`. Consistency mechanisms are structural: one result envelope with caveats and one error taxonomy (`docs/01-program/ARCHITECTURE.md:30-40`), shared windows, and refusal of unknown arguments in the shared dispatch before a tool runs (`crates/tn-mcp-common/src/instrument.rs:40-49`). SQL is excluded by documented rule (`docs/01-program/COMPATIBILITY.md:387-391`), enforced by a passing conformance test. The owner has not answered whether compiled structured predicates are allowed (#68 item 21).

**Evidence.**

- code — `crates/tn-ckan-server/src/rows.rs:49-80` — query_tabular_dataset arguments: equality filters, query, fields, sort, limit, offset; doc says no comparisons and no SQL.
- code — `crates/tn-ckan-client/src/client.rs:524-546` — DatastoreQuery: exact-match filters, full-text q, fields, sort, distinct, limit, offset are the whole CKAN query surface.
- code — `crates/tn-ins-client/src/server.rs:204-262` — INS observation arguments: indicator keys, region, dimension filters (equality by element key), from_year/to_year, limit/offset; omission of a dimension returns all combinations.
- code — `crates/tn-ckan-server/src/rows.rs:82-101` — ReadArgs: limit, offset, sheet only; no filter or sort on file reads.
- doc — `docs/01-program/ARCHITECTURE.md:30-40` — Documents the shared invariants (envelope, caveats, error kinds, dispatch) that give uniform result semantics, not a uniform query model.
- code — `crates/tn-mcp-common/src/instrument.rs:40-49` — Shared dispatch refuses any argument a tool does not take, naming it and the accepted arguments (TOOL-08), so every input schema's additionalProperties:false is enforced uniformly.
- doc — `docs/01-program/COMPATIBILITY.md:387-391` — States as a rule that datastore_search_sql is never called because arbitrary SQL from a model is an injection surface; the refusal does not depend on the endpoint working.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` — Passed in test_all.log: no Rust source in the family contains the string literal for datastore_search_sql.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decisions list item 21 (M20): asks whether the datastore_search_sql refusal also covers SQL the server compiles from schema-checked structured predicates; unchecked, so undecided.

**Assessment.**

Inference: the same word means different things across tools: `filters` is equality by column value on CKAN but equality by element key on INS, and `sort` exists only on DataStore reads. A client cannot learn one query model and apply it everywhere. The safe-by-construction choice (no SQL) is sound and decided; the unresolved part is how much expressiveness to add and in which form.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the typed-argument model (no query language) and make it explicit: a small shared vocabulary (filters, window, sort) with per-tool support declared in a capability matrix, plus an owner decision on compiled structured predicates (TOOL-22). Alternatives: a restricted predicate DSL compiled to SQL (injection surface managed by identifier checks), or delegation of all analytics. Trade-off: expressiveness versus the project's read-only, injection-averse stance.

**Validation.** Owner answers #68 item 21; capability matrix exists and a conformance test compares it with published tool schemas.

**Related questions.** [Q065](#q065), [Q067](#q067), [Q068](#q068), [Q071](#q071)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216) Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q065"></a>

### Q065 — Which query operations must be supported: filtering, projection, sorting, pagination, search, grouping, aggregation, joins, statistical functions, time-series operations, and geospatial operations?

| Field | Value |
|---|---|
| Subcategory | 6.2 Query language and supported operations |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document lists required operations, so UNDECIDED; filtering, projection, sorting, paging, search and one radius operation exist while grouping, aggregation, joins, statistics and time-series operations do not, so partial; verified by tracing tools and searching.

**Current state (fact).**

Supported today: equality filtering and full text (CKAN DataStore), projection (`fields`, with a local fallback for column names containing a comma, `crates/tn-ckan-client/src/client.rs:395-397`), sorting by a portal-side expression (DataStore only) or a fixed local order, pagination by `limit`/`offset`/`next_offset` everywhere (`crates/tn-mcp-common/src/window.rs:59-76`, `crates/tn-mcp-common/src/envelope.rs:231-241`), catalogue search (portal full text and folded in-process substring), a distinct-value projection in the client (`DatastoreQuery::distinct`), local date windows for climate (`crates/tn-ckan-server/src/climate.rs:371-392`), INS year range and dimension selection pushed to the portal, and one geospatial operation: haversine radius with nearest-first ordering (`crates/tn-ckan-server/src/places.rs:225-235`, `:554-560`). Absent: comparisons (gt/lt/between), grouping, aggregation, joins, statistical functions and time-series operations such as resampling. The `get_administrative_divisions` assembly is a fixed join, not a general one.

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:524-546` — DatastoreQuery: exact-match filters, full-text q, fields, sort, distinct, limit, offset are the whole CKAN query surface.
- code — `crates/tn-ckan-client/src/client.rs:395-397` — Columns whose names contain a comma are projected locally because CKAN fields has no escape.
- code — `crates/tn-mcp-common/src/window.rs:59-76` — Window::new(default,max) and resolve clamp a caller limit into range; used per tool.
- code — `crates/tn-mcp-common/src/envelope.rs:231-241` — Shared in-memory page(): drain offset rows, truncate to limit, return next_offset; the paging primitive for locally held lists.
- code — `crates/tn-ckan-server/src/climate.rs:371-392` — Date range (from/to) is applied locally by text comparison on rows already fetched.
- code — `crates/tn-ckan-server/src/places.rs:225-235` — Haversine on a spherical Earth, radius 6371 km: the only geospatial computation in the workspace.
- code — `crates/tn-ckan-server/src/places.rs:554-560` — Radius filter and distance rounded to two decimals, computed in-process over rows fetched.
- absence — `grep -rniE 'group_by|groupby|\.sum::<|median|percentile|stddev' --include=*.rs crates servers` — All matches are in crates/tn-http/tests/portal_characterisation.rs (latency percentiles of a measurement harness); none in tool code. A broader check, grep -rnE '\.sum(::<[^>]*>)?\(\)|\baverage\b|\bmean\b|\bavg\b' crates servers --include=*.rs, finds only internal sums (retry budget, fixed delegation/imada totals in divisions.rs:480-490) and metrics means: no caller-facing grouping or aggregation operation.
- test — `crates/tn-ckan-client/src/client.rs::distinct_rides_along_with_a_projection` — Passed: fields and distinct are sent to the portal together.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — Epic M20 includes TOOL-22 (range and aggregate predicates, owner decision) and TOOL-29 (column profiling).

**Assessment.**

Which operations 'must' be supported is unanswered. Inference from the code's own comments: the missing range comparison forces client-side date windows that cannot reach beyond a fetched window, so the gap already causes incomplete answers (disclosed by caveat), and any aggregate question (average rainfall, sum by governorate) must be answered by the model from returned rows, within caps of 50 to 500 rows.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: classify operations as must (done: filter, project, page, search), should (range filter, distinct, group-count via portal where possible), and delegate (joins, statistics, time-series, general geospatial). Decide on compiled predicates for range and aggregate (TOOL-22) before adding any. Alternative: keep the MCP a retrieval layer and recommend a separate analytical service.

**Validation.** Decision record per operation class; if range predicates are accepted, tests show identifier refusal outside the field list and quote escaping, and read_only.rs allows only the compiled path.

**Related questions.** [Q064](#q064), [Q066](#q066), [Q067](#q067), [Q068](#q068), [Q071](#q071)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216) Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q066"></a>

### Q066 — How will the MCP support cross-dataset queries while preserving consistent entity, field, unit, and temporal semantics?

| Field | Value |
|---|---|
| Subcategory | 6.2 Query language and supported operations |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No decision specifies cross-dataset behaviour; the product has no cross-dataset query (absence verified), only name matching and one fixed join, so not implemented.

**Current state (fact).**

There is no canonical cross-source schema, no record linkage and no cross-dataset query. The nearest elements: a 24-entry governorate table that resolves French, Arabic and Latin spellings to one entry (`crates/tn-mcp-common/src/governorates.rs:64-149`, test passed), used by place, taxi and INS name filters; and the Interior administrative-division assembly that joins governorates, delegations and imadas from four fixed datasets by folded governorate name and reports source disagreements rather than choosing (`crates/tn-html-crawl/src/divisions.rs:288-515`). Entity keys differ by source (INS region element keys, CKAN free-text governorate columns, Interior names). Units are returned verbatim and may conflict (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-125`); dates are source text (CKAN naive ISO, Interior YYYY/MM/DD, INS yyyy or m.yyyy) with no date library in the query paths. Documents state that nothing is normalised across datasets.

**Evidence.**

- absence — `grep -rniE 'record linkage|entity resolution|levenshtein|jaro|strsim|edit distance' --include=*.rs --include=Cargo.toml crates servers` — 0 workspace matches: no entity resolution or record linkage.
- code — `crates/tn-mcp-common/src/governorates.rs:64-149` — GOVERNORATES: [Governorate; 24] (line 64); governorate() and same_place() match French, Arabic and Latin spellings folded; the only shared entity vocabulary.
- test — `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` — Passed: each listed name resolves to its own governorate and no other.
- code — `crates/tn-html-crawl/src/divisions.rs:288-515` — The only cross-dataset join: governorates, delegations and imadas assembled from four fixed Interior datasets by folded governorate name; disagreements are reported.
- doc — `docs/01-program/COMPATIBILITY.md:530-535` — States that nothing is normalised across datasets because 31 sampled Interior datasets had 30 distinct column-name sets.
- doc — `README.md:948-952` — Repeats the rule: nothing is renamed or normalised across datasets.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-125` — Units are returned verbatim per reading and not normalised; the same measurement appears in conflicting units (Pression atmospherique in hPa and mm/j).
- absence — `grep -rniE 'chrono|jiff|time = ' --include=Cargo.toml crates servers Cargo.toml` — Only a comment about chrono being optional; no date or time-zone library is a dependency of the query paths. Dates are compared as text.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — TOOL-24 (open, in M20): no stable geographic identifiers, divisions, INS regions, CKAN spatial fields and taxi governorates cannot be joined.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 26 (open): asks which new sources matter and whether a non-government source (OCHA/HDX COD-AB) is acceptable for the geography spine.

**Assessment.**

Inference: a cross-dataset answer today is assembled by the model, using governorate names as the only common key, and unit and period compatibility is the model's responsibility. The refusal to normalise is consistent with the project's failure-mode rule, but it means the MCP cannot promise consistent entity, unit or temporal semantics across datasets. The geography spine depends on a source decision (a non-government source such as HDX COD-AB is an open owner question in #68).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define consistency in tiers: (1) shared place key for governorates and delegations from a recorded authoritative source (TOOL-24), (2) explicit unit and period metadata passed through (already verbatim), (3) no automatic cross-dataset joins. Alternatives: build a federation layer (higher risk of confident wrong merges) or keep model-side joins with better metadata.

**Validation.** Decision record naming the identifier source; a test that all 24 governorates resolve from French, Arabic and Latin variants to one code and every tool that names a place returns that code.

**Related questions.** [Q063](#q063), [Q065](#q065), [Q067](#q067), [Q068](#q068)

**GitHub work.**

- [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q067"></a>

### Q067 — Which operations should be supported directly by the MCP, and which should be explicitly out of scope or delegated to another analytical service?

| Field | Value |
|---|---|
| Subcategory | 6.2 Query language and supported operations |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Read-only and no-SQL are documented rules but the supported versus delegated operation boundary is not written, so UNDECIDED; the boundary exists only implicitly in what tools do, hence partial.

**Current state (fact).**

Directly supported today (code): portal pass-through filtering, projection, sorting and paging; bounded parsing of spreadsheets and PDFs; INS selection of indicators, regions and dimensions; local sorting, name filtering, date windowing and radius filtering on fetched rows. Explicitly excluded by documented rule: any write ('Not disabled by config - absent', `CONTRIBUTING.md:28-30`) and datastore_search_sql (`docs/01-program/COMPATIBILITY.md:387-391`). Stated as declined in code comments: ranges, joins and aggregation that would need SQL (`crates/tn-ckan-client/src/client.rs:346-355`). Nowhere is a list of operations delegated to another analytical service; the README only notes the no-SQL refusal (`README.md:1209`). The open owner question #68 item 21 concerns exactly this boundary.

**Evidence.**

- doc — `CONTRIBUTING.md:28-30` — Hard rule: no write operations, absent rather than disabled.
- doc — `docs/01-program/COMPATIBILITY.md:387-391` — States as a rule that datastore_search_sql is never called because arbitrary SQL from a model is an injection surface; the refusal does not depend on the endpoint working.
- code — `crates/tn-ckan-client/src/client.rs:346-355` — datastore_query docs: comparisons, joins and aggregation would have needed datastore_search_sql, deliberately absent.
- doc — `README.md:1209` — README row: No arbitrary SQL, refused by design.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decisions list item 21 (M20): asks whether the datastore_search_sql refusal also covers SQL the server compiles from schema-checked structured predicates; unchecked, so undecided.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — Epic M20 Capability expansion beyond parity; it holds TOOL-22 (range/aggregate predicates, needs owner), TOOL-23, TOOL-24, TOOL-29.

**Assessment.**

Inference: the effective boundary is 'retrieve a bounded, attributed window and let the model reason', which is coherent but unwritten. Users who need statistics are not told where to go.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write an explicit supported/delegated/out-of-scope table in the docs, with recommended delegation (for example, an external analytical tool reading the file URLs the MCP returns) and labelled as a proposal until the owner accepts it.

**Validation.** Owner sign-off on the table; documentation check that every tool maps to a row.

**Related questions.** [Q064](#q064), [Q065](#q065), [Q071](#q071), [Q072](#q072)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q068"></a>

### Q068 — How will query limits, supported operators, type coercion, null handling, precision, rounding, and aggregation semantics be defined?

| Field | Value |
|---|---|
| Subcategory | 6.2 Query language and supported operations |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines operator, coercion, null, precision or aggregation semantics, so UNDECIDED; row and size limits and some coercion rules exist in code and tests, hence partial; aggregation semantics are absent because aggregation is.

**Current state (fact).**

Limits are defined: per-tool windows clamp `limit` (CKAN rows default 50 max 500, INS 500 default and 1,000 maximum, at most 40 series per page) (`crates/tn-mcp-common/src/window.rs:59-76`, `crates/tn-ins-client/src/server.rs:262-280`), ingestion bounds apply to files (`crates/tn-tabular/src/limits.rs:49-80`), and an unknown dimension id is refused before a request (`crates/tn-ins-client/src/observations.rs:477-494`). Operators: equality and full text only on CKAN. Coercion: spreadsheet columns are typed from data and accept comma decimals (`crates/tn-tabular/src/table.rs:217-272`); `as_f64` replaces every comma with a dot (`:43-50`), so a thousands-separated text value would be read as a different number or fail; climate `valeur` text is parsed the same way, non-finite values dropped (`crates/tn-ckan-server/src/climate.rs:339-363`). Nulls: blank text counts as null (`crates/tn-tabular/src/table.rs:55-58`); unparseable INS values are reported rather than dropped. Precision: INS values are f64 and the portal's formatting (for example ten decimals) is kept in the raw string only when unparseable; distance is rounded to two decimals (`crates/tn-ckan-server/src/places.rs:559`). Aggregation: none. Tests passed: `a_comma_decimal_is_read_as_a_number`, `column_types_are_inferred_from_data_not_declarations`.

**Evidence.**

- code — `crates/tn-mcp-common/src/window.rs:59-76` — Window::new(default,max) and resolve clamp a caller limit into range; used per tool.
- code — `crates/tn-ins-client/src/server.rs:262-280` — INS value window Window::new(500, 1_000) and SERIES_PER_PAGE = 40.
- code — `crates/tn-tabular/src/limits.rs:49-80` — Default ingestion bounds: 100,000 rows, 512 columns, 32 KiB per cell, 5,000,000 cells, 64 MiB input.
- code — `crates/tn-ins-client/src/observations.rs:477-494` — Dimension ids are validated against the cube before the request is sent, because an unknown id would drop the filter and return the whole cube.
- code — `crates/tn-tabular/src/table.rs:217-272` — Column type inferred over all non-empty values: boolean, integer, float (comma decimal accepted), else text.
- code — `crates/tn-tabular/src/table.rs:43-50` — Cell::as_f64 parses text after replacing every comma with a dot; Boolean and Null give None.
- code — `crates/tn-ckan-server/src/climate.rs:339-363` — valeur typed text upstream; comma replaced by dot, parsed as f64, non-finite values rejected (the caller counts rejected rows, line 787).
- code — `crates/tn-ckan-server/src/places.rs:554-560` — Radius filter and distance rounded to two decimals, computed in-process over rows fetched.
- test — `crates/tn-ckan-server/src/climate.rs::a_comma_decimal_is_read_as_a_number` — Passed: comma decimal read as number.
- test — `crates/tn-tabular/src/table.rs::column_types_are_inferred_from_data_not_declarations` — Passed: inference from data (integer, float, text, empty).
- test — `crates/tn-ins-client/src/observations.rs::an_unknown_dimension_id_is_refused_before_the_request_is_sent` — Passed: an unknown dimension id is refused before any request is sent.
- code — `crates/tn-ins-client/src/observations.rs:1040-1049` — INS Point carries value as Option<f64> and raw_value only when unparseable.

**Assessment.**

Inference: rules exist but are scattered and not uniform: nulls are blank text for spreadsheets, JSON null for DataStore, None for INS; rounding applies to one field; a column inferred Float from comma text still holds Text cells, so type and cell can disagree (column type from `t.replace(',', ".").parse::<f64>()`, cell kept as text). Limits are well defined; the rest is implicit. No precision or rounding guarantee can be stated for any computation because none beyond distance exists.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: specify in the data-semantics contract operators per tool, decimal and thousands handling (reject ambiguous 1,234 rather than guess), null representation per family, and that the MCP performs no aggregation (or the semantics if added). Add tests for the ambiguous cases. Alternative: keep rules in code comments only (current), which cannot be checked by clients.

**Validation.** Contract document plus tests for thousands separators, ambiguous decimals and null forms; schema descriptions state limits and operators.

**Related questions.** [Q063](#q063), [Q064](#q064), [Q065](#q065), [Q073](#q073)

**GitHub work.**

- [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source — Documentation P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

## 6.3 Query planning and computation

<a id="q069"></a>

### Q069 — How will a query be translated into an execution plan across datasets, indexes, source connectors, and computation engines?

| Field | Value |
|---|---|
| Subcategory | 6.3 Query planning and computation |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision says a planner is wanted; none exists (absence verified); execution is hard-coded per tool.

**Current state (fact).**

There is no query planner, plan representation or computation engine. Each tool is a fixed procedure: validate arguments, call one or more portal endpoints, convert, filter or sort locally, page and return. Examples: `query_rows` checks `datastore_active`, builds one `DatastoreQuery` and calls `datastore_search` (`crates/tn-ckan-server/src/rows.rs:202-300`); climate resolves a measurement name against the station's vocabulary with one extra request, then filters upstream (`crates/tn-ckan-server/src/climate.rs:709-760`); INS validates dimensions, builds a `GetData` body and lets the portal compute (`crates/tn-ins-client/src/observations.rs:496-530`); the deep `search` fans out one job per portal concurrently (`crates/tn-ckan-server/src/server.rs:1147-1161`). The only data-dependent choice of path is the DataStore versus file fallback and the capability gate (`supports_row_queries`).

**Evidence.**

- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser|duckdb' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no planner, engine or SQL parser exists in the workspace.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|tantivy|rocksdb|redb|sled|lmdb|diesel|postgres' --include=Cargo.toml crates servers Cargo.toml` — 0 matches in any manifest: no local database, search index or embedded store dependency.
- code — `crates/tn-ckan-server/src/climate.rs:709-760` — Fixed pipeline: resolve name, then upstream equality filter, newest-first read.
- code — `crates/tn-ins-client/src/observations.rs:496-530` — GetData request is built as a DataWhere block of dimension/element selections plus an optional Period range; the portal computes the selection.
- code — `crates/tn-ckan-server/src/server.rs:1147-1161` — Fan-out is one job per portal, not a plan.
- code — `crates/tn-ckan-client/src/client.rs:360-370` — Capability gate refuses row queries on portals without DataStore.

**Assessment.**

Inference: with no multi-dataset or computed query there is nothing to plan, so a planner would be over-engineering today; it would become necessary only if cross-dataset or aggregate queries are accepted.

**Target recommendation (proposal, not an approved decision).**

No change proposed now because no operation needs planning. If the scope decision introduces joins or aggregation, design a minimal plan representation then (source calls, pushdown set, local steps) and keep it deterministic and bounded.

**Validation.** Revisit after the scope decision; if built, golden plan tests per query shape.

**Related questions.** [Q065](#q065), [Q070](#q070), [Q071](#q071), [Q072](#q072)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q070"></a>

### Q070 — How will the planner choose join order, join algorithms, filters, projections, aggregation strategies, and execution paths based on data characteristics?

| Field | Value |
|---|---|
| Subcategory | 6.3 Query planning and computation |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision requires cost-based choices; no join algorithm, order selection, statistics or strategy choice exists (absence verified).

**Current state (fact).**

Join order, join algorithms and aggregation strategies do not exist because there are no general joins or aggregates. The only data-driven decisions are hand-coded: climate asks the station for its measurement vocabulary before choosing an equality filter and refuses an ambiguous name rather than picking (`crates/tn-ckan-server/src/climate.rs:716-760`); `distinct` is sent only with a projection so a mistaken request does not become a whole-table scan (`crates/tn-ckan-client/src/client.rs:625-654`); the cache skips the portal when a fresh parse exists (`crates/tn-cache/src/cache.rs:540-561`, with the 24 h parsed-file preset at `crates/tn-cache/src/policy.rs:146-156`). No table statistics, row counts or cost estimates are collected; DataStore `total` is passed through when reported.

**Evidence.**

- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser|duckdb' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no planner, engine or SQL parser exists in the workspace.
- absence — `grep -rniE 'group_by|groupby|\.sum::<|median|percentile|stddev' --include=*.rs crates servers` — All matches are in crates/tn-http/tests/portal_characterisation.rs (latency percentiles of a measurement harness); none in tool code, so no aggregation strategy exists to choose.
- code — `crates/tn-ckan-server/src/climate.rs:716-760` — Name resolution against the live vocabulary before choosing a filter.
- code — `crates/tn-ckan-client/src/client.rs:625-654` — Parameter assembly; distinct dropped without projection.
- test — `crates/tn-ckan-client/src/client.rs::distinct_rides_along_with_a_projection` — Passed: distinct and fields travel together.
- code — `crates/tn-cache/src/cache.rs:540-561` — get_or_refresh returns a fresh hit without calling the portal; only a miss or stale entry triggers the refresh closure.

**Assessment.**

Inference: not needed for the current single-source retrieval workload; the question is contingent on the scope decision and has no independent action.

**Target recommendation (proposal, not an approved decision).**

No change proposed because no operation involves join or aggregation strategy. Revisit with the plan design if joins are accepted; collect only portal-reported totals unless profiling (TOOL-29) is built.

**Validation.** Revisit with the scope decision; no test applies now.

**Related questions.** [Q069](#q069), [Q071](#q071), [Q072](#q072)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q071"></a>

### Q071 — Which operations can be pushed down to source systems or data engines, and which must be executed within the MCP's own data-processing layer?

| Field | Value |
|---|---|
| Subcategory | 6.3 Query planning and computation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** SQL refusal limits pushdown by documented rule, but the pushdown policy itself is not decided (open #68 item 21); equality, text, sort, projection, distinct and INS selection are pushed while ranges and everything analytical run locally or not at all, so partial.

**Current state (fact).**

Pushed to CKAN: equality filters (JSON), full text `q`, `sort`, `fields`, `distinct` (with projection) and limit/offset (`crates/tn-ckan-client/src/client.rs:625-654`, tests passed). Pushed to INS: indicator, region and dimension selection and a period range with frequency mask (`crates/tn-ins-client/src/observations.rs:496-530`). Run in the MCP: climate `from`/`to` (only over the newest 2,000 rows), name folding and substring filters, radius filter and distance, deterministic sorting, paging windows, and projection of columns whose names contain a comma (`crates/tn-ckan-client/src/client.rs:395-397`). A comparison or aggregate cannot be pushed because the only portal mechanism is SQL, which is refused (`docs/01-program/COMPATIBILITY.md:387-391`). Stale statement: the `DatastoreQuery` doc says the SQL endpoint returns HTTP 500 on data.gov.tn, while the library docs and tests record that it works since 2026-08-17 (`crates/tn-ckan-client/src/client.rs:524-529`, `crates/tn-ckan-client/src/lib.rs:17-31`).

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:625-654` — Parameter assembly for the pushed operations.
- test — `crates/tn-ckan-client/src/client.rs::a_filter_value_containing_a_quote_stays_valid_json` — Passed: filter values serialised as JSON.
- test — `crates/tn-ckan-client/src/client.rs::distinct_rides_along_with_a_projection` — Passed: distinct and fields pushed together.
- code — `crates/tn-ins-client/src/observations.rs:496-530` — GetData request is built as a DataWhere block of dimension/element selections plus an optional Period range; the portal computes the selection.
- code — `crates/tn-ckan-server/src/climate.rs:371-392` — Date range (from/to) is applied locally by text comparison on rows already fetched.
- code — `crates/tn-ckan-server/src/climate.rs:876-904` — Caveat states that from/to cannot reach rows older than the 2,000 most recent read, because DataStore has no range comparison and SQL is declined.
- code — `crates/tn-ckan-server/src/places.rs:554-560` — Radius filter and distance rounded to two decimals, computed in-process over rows fetched.
- doc — `docs/01-program/COMPATIBILITY.md:387-391` — States as a rule that datastore_search_sql is never called because arbitrary SQL from a model is an injection surface; the refusal does not depend on the endpoint working.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` — Passed in test_all.log: no Rust source in the family contains the string literal for datastore_search_sql.
- code — `crates/tn-ckan-client/src/client.rs:524-529` — Stale doc comment: says SQL returns HTTP 500 on data.gov.tn and exact match is the whole surface because of it; COMPATIBILITY.md:387-389 records that it was re-tested 2026-08-17 and works, and that the real reason for the refusal is the injection surface.
- code — `crates/tn-ckan-client/src/lib.rs:17-31` — Crate docs record the ban and that its reason is the injection surface, not an upstream defect.

**Assessment.**

Inference: pushdown is maximal within the allowed portal surface, and the only material loss is range predicates, which causes the documented window limitation. The stale comment contradicts the corrected record in lib.rs and read_only.rs and invites the reversal the later tests warn about.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) fix the stale DatastoreQuery comment; (b) decide whether compiled predicates may be pushed via the SQL endpoint (TOOL-22) with identifier and literal controls; (c) until then document the pushdown set. Alternative: accept local windows and keep caveats.

**Validation.** Doc check passes with the corrected comment; if predicates are accepted, tests show identifiers outside the field list are refused and quotes escaped, and read_only.rs allows only the compiled path.

**Related questions.** [Q064](#q064), [Q065](#q065), [Q067](#q067), [Q069](#q069)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#218](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/218) DatastoreQuery documentation states the injection surface, not a stale HTTP 500, as the reason SQL is refused — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216) Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap — Documentation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q072"></a>

### Q072 — Should different workloads use one unified query engine or specialized engines for search, analytics, geospatial operations, and time-series processing?

| Field | Value |
|---|---|
| Subcategory | 6.3 Query planning and computation |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision exists on engine strategy and no engine of either kind exists (absence verified).

**Current state (fact).**

No unified or specialised query engine exists. Search is delegated to CKAN `package_search`/`q` or to substring matching over folded names; analytics is absent; geospatial is a single haversine function over fetched rows; time series is local text-ordered sorting of fetched points with period ordering for INS labels (`crates/tn-ins-client/src/observations.rs:1007-1036`, test `monthly_values_are_ordered_by_date` passed). The dependency manifests contain no search, analytical, geospatial or time-series libraries (Q060/Q061 greps).

**Evidence.**

- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser|duckdb' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no planner, engine or SQL parser exists in the workspace.
- absence — `grep -rniE 'sqlite|rusqlite|sqlx|tantivy|rocksdb|redb|sled|lmdb|diesel|postgres' --include=Cargo.toml crates servers Cargo.toml` — 0 matches in any manifest: no local database, search index or embedded store dependency.
- code — `crates/tn-ckan-server/src/places.rs:225-235` — Haversine on a spherical Earth, radius 6371 km: the only geospatial computation in the workspace.
- code — `crates/tn-ins-client/src/observations.rs:1007-1036` — Local period ordering by (year, month) for yyyy and m.yyyy labels only; unreadable labels keep portal order.
- test — `crates/tn-ins-client/src/observations.rs::monthly_values_are_ordered_by_date` — Passed: monthly series are ordered by date, not by label text.
- absence — `grep -rniE 'geojson|geo-types|rstar|h3o|proj' --include=Cargo.toml crates servers Cargo.toml` — 0 matches: no geospatial library dependency.

**Assessment.**

Inference: the decision cannot be made on technical grounds alone; it depends on whether the product stays a retrieval gateway (no engine needed) or becomes an analytical layer. If analytics is added, a single embedded analytical engine would likely cover aggregation and time series with less dependency surface than four engines, while search quality for Arabic and French would need separate evaluation (inference, no measurements exist).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: defer; if the scope decision accepts analytics, prototype one embedded engine against three representative questions (annual indicator by governorate, station time series, nearest places) and compare against delegation. No decision is made here.

**Validation.** Prototype comparison report with the three questions, dependency and binary-size delta, and memory under the ingestion caps.

**Related questions.** [Q060](#q060), [Q061](#q061), [Q067](#q067), [Q069](#q069)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q073"></a>

### Q073 — How will approximate calculations, statistical methods, sampling, and numerical precision be specified so that results are interpretable and reproducible?

| Field | Value |
|---|---|
| Subcategory | 6.3 Query planning and computation |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision or specification exists for approximate or statistical computation, and none is implemented (absence verified); the numeric behaviour that does exist is f64 parsing and two-decimal distance rounding.

**Current state (fact).**

No approximate calculation, sampling or statistical method exists in the workspace. The numeric operations are: f64 parsing of climate and INS values (non-finite dropped, unparseable counted or reported; `crates/tn-ckan-server/src/climate.rs:339-363`, `crates/tn-ins-client/src/observations.rs:1040-1049`), type inference over all non-empty values, not a sample (`crates/tn-tabular/src/table.rs:217-272`), and a spherical-earth haversine with radius 6371 km, rounded to two decimals, whose docs state a few metres of error against an ellipsoid (`crates/tn-ckan-server/src/places.rs:225-235`, `:559`; test `the_distance_between_tunis_and_sousse_is_about_right` passed). Reproducibility mechanisms exist: total sort orders so paging is stable and a `retrieved_at` timestamp on each answer. Row reads are bounded windows (for example the newest 2,000 climate rows), not statistical samples, and the caveat says so.

**Evidence.**

- absence — `grep -rniE 'sampl(e|ing)|approx|stddev|variance|percentile|confidence interval|random' --include=*.rs crates servers | grep -vi 'test\|approximate_bytes\|sampling the values\|sampled'` — 45 lines remain, all comments, doc strings, test names, fixtures or non-statistical uses: a metrics sample dropped on a poisoned mutex (tn-observability/src/metrics.rs:237), refresh-schedule jitter from RandomState (tn-ckan-server/src/registry.rs:572-581), a coverage sample size in profile.rs, and prose. No sampling, approximation or statistical method operates on returned data.
- absence — `grep -rniE 'group_by|groupby|\.sum::<|median|percentile|stddev' --include=*.rs crates servers` — All matches are in crates/tn-http/tests/portal_characterisation.rs (latency percentiles of a measurement harness); none in tool code: no computed aggregate is returned.
- code — `crates/tn-ckan-server/src/climate.rs:339-363` — valeur typed text upstream; comma replaced by dot, parsed as f64, non-finite values rejected (the caller counts rejected rows, line 787).
- code — `crates/tn-ckan-server/src/places.rs:225-235` — Haversine on a spherical Earth, radius 6371 km: the only geospatial computation in the workspace.
- test — `crates/tn-ckan-server/src/places.rs::the_distance_between_tunis_and_sousse_is_about_right` — Passed: haversine distance Tunis to Sousse within the expected range.
- code — `crates/tn-ckan-server/src/climate.rs:797-805` — Total order including value so paging is reproducible.
- code — `crates/tn-tabular/src/parse.rs:846` — Column type is inferred over every data row of the column (infer_column_type over data_rows), not a sample.
- code — `crates/tn-mcp-common/src/envelope.rs:274-283` — Every result envelope carries retrieved_at as an RFC 3339 UTC timestamp.

**Assessment.**

Inference: because the product returns source values and no derived statistics, the interpretability risk is concentrated in two places: values that are windows presented as series (disclosed by caveat) and rounding of distances. If aggregation is introduced, stating precision, null handling, window and method would be mandatory because sample windows are not random samples.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: put numeric precision and rounding rules in the data-semantics contract now; if statistical tools (TOOL-29 profiling or aggregates) are accepted, require each result to state method, population (rows read versus total), and precision, and pin results with tests.

**Validation.** Contract entry for precision and rounding; for any future statistical tool, tests with fixed inputs and an expected result including the stated population.

**Related questions.** [Q065](#q065), [Q068](#q068), [Q072](#q072)

**GitHub work.**

- [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source — Documentation P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q060](#q060), [Q061](#q061), [Q064](#q064), [Q065](#q065), [Q067](#q067), [Q069](#q069), [Q070](#q070), [Q071](#q071), [Q072](#q072) |
| [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234) Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source | Documentation | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q063](#q063), [Q068](#q068), [Q073](#q073) |
| [#216](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/216) Query-capability matrix lists each tool's filters, sort, projection, range, paging, execution site and cap | Documentation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q064](#q064), [Q065](#q065), [Q071](#q071) |
| [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources | Decision | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q066](#q066) |
| [#218](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/218) DatastoreQuery documentation states the injection surface, not a stale HTTP 500, as the reason SQL is refused | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q071](#q071) |
