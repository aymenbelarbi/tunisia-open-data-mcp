# ADR-0010: Caching, persistence and history

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Technical Lead |
| Questions | [Q023](../audit-2026-12/03-source-integration-and-data-acquisition.md#q023), [Q024](../audit-2026-12/03-source-integration-and-data-acquisition.md#q024), [Q026](../audit-2026-12/03-source-integration-and-data-acquisition.md#q026), [Q029](../audit-2026-12/03-source-integration-and-data-acquisition.md#q029), [Q054](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q054), [Q055](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q055), [Q142](../audit-2026-12/11-security-architecture.md#q142), [Q198](../audit-2026-12/12-performance-architecture.md#q198), [Q207](../audit-2026-12/12-performance-architecture.md#q207), [Q211](../audit-2026-12/12-performance-architecture.md#q211), [Q213](../audit-2026-12/12-performance-architecture.md#q213), [Q215](../audit-2026-12/12-performance-architecture.md#q215) |
| Decision issue | (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export) |

## Context and problem

Nothing is ingested or stored long-term. Every tool call fetches, parses, validates and replies ([Q025](../audit-2026-12/03-source-integration-and-data-acquisition.md#q025)). Bounded caches sit in front of some reads, through `crates/tn-cache`, each with a fresh period, a stale grace period, and entry and byte bounds (presets at `crates/tn-cache/src/policy.rs:140-199`): parsed files for 24 hours plus 24 hours of grace, the statistics catalogue for 24 hours plus 12 hours, and the Interior crawl indexes for 12 hours plus 12 hours ([Q213](../audit-2026-12/12-performance-architecture.md#q213)). CKAN catalogue metadata, DataStore rows and statistics observations are read live; the owner settled CKAN metadata caching on 2026-12-11 by deleting the unused presets (item 22 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)). The cache publishes only complete values and serves a stale complete value, with a caveat, when a refresh fails (`crates/tn-cache/src/cache.rs:21-34`). One refresh per key runs at a time (`crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh`). The statistics catalogue can persist to disk behind an opt-in directory setting ([Q211](../audit-2026-12/12-performance-architecture.md#q211)).

Known problems:

- A fresh cache hit carries no age and is stamped as retrieved at call time (`crates/tn-cache/src/entry.rs:46-51`, `crates/tn-mcp-common/src/envelope.rs:389-406`; [CR-016](../audit-2026-12/code-review.md#cr-016)) ([R-06](../audit-2026-12/architecture-risk-register.md#r-06)); the fix belongs to [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md).
- `Cache::invalidate` exists (`crates/tn-cache/src/cache.rs:272`) but nothing outside the cache's own tests calls it, while the cache policy and runbook describe operator-triggered and drift-triggered refresh ([Q215](../audit-2026-12/12-performance-architecture.md#q215), evidence marked conflicting).
- The parsed-file cache key is built from the resource identifier and sheet only (`crates/tn-ckan-server/src/rows.rs:419-431`); disk entries carry no version or hash; a soft-404 page from the Interior portal can be cached for a day ([R-20](../audit-2026-12/architecture-risk-register.md#r-20)).
- The portal matrix describes the transport source as "CKAN + local index" (`docs/04-ops-reference/PORTAL-MATRIX.md:18`), and no such index exists ([Q023](../audit-2026-12/03-source-integration-and-data-acquisition.md#q023), recorded as conflicting).
- No conditional requests exist (no `ETag` or `If-Modified-Since` handling), and per-source update cadence has not been measured; one recorded observation is that all Environment workbooks carried the same `Last-Modified` stamp ([Q024](../audit-2026-12/03-source-integration-and-data-acquisition.md#q024), [Q029](../audit-2026-12/03-source-integration-and-data-acquisition.md#q029)). The CKAN bulk catalogue export is implemented but unused ([Q207](../audit-2026-12/12-performance-architecture.md#q207)).
- There are no revisions, snapshots, validity periods or as-known-at queries, and this limit is not stated to users ([Q054](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q054), [Q055](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q055)).
- Operators cannot withdraw a dataset or resource from the servers without a release ([Q142](../audit-2026-12/11-security-architecture.md#q142)).

The problem: the retrieval mode per source, the acceptable staleness per information type, and whether any persistence or history is in scope are undecided or documented inconsistently.

## Decision drivers

- Honest freshness: a cached answer must say how old it is.
- Protect rate-sensitive portals without serving data older than its users can tolerate.
- Keep the stateless design unless a decided need justifies state, because stored data brings retention, licence and invalidation duties.
- Availability when a portal is down, which is a normal condition for some sources (transport has been unreachable since October 2026 per [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66)).

## Constraints and requirements

- The single-owner cache rule forbids sharing a cache volume between processes or tenants (`docs/04-ops-reference/DEPLOYMENT.md:315-322`).
- Storing or redistributing copies of portal data depends on source terms, which need Legal Counsel's review ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Live-portal measurement is restricted by the project's rules and was impossible from the audit network; cadence data must come from a sanctioned measurement step.
- Storage technology and hosting are out of scope.

## Options considered

**Retrieval mode per source ([Q023](../audit-2026-12/03-source-integration-and-data-acquisition.md#q023), [Q026](../audit-2026-12/03-source-integration-and-data-acquisition.md#q026)).**

- Option R1: on demand with bounded caches (the current behaviour), recorded per source in one checked table, with the portal-matrix claim corrected. Proposed.
- Option R2: persisted snapshots for unreliable sources only, served with their snapshot date. Gains availability; adds a stored data asset, retention and licence questions, and a snapshot freshness rule.
- Option R3: a full local mirror. Not proposed: large stewardship and licence obligations.

**Staleness and refresh ([Q213](../audit-2026-12/12-performance-architecture.md#q213), [Q215](../audit-2026-12/12-performance-architecture.md#q215), [Q029](../audit-2026-12/03-source-integration-and-data-acquisition.md#q029)).**

- Option T1: the Product Owner records acceptable staleness per information type; cache windows are aligned to it; cache age is shown on every answer; the documented refresh triggers are either wired or removed from the documents. Proposed.
- Option T2: shorten all windows. Simpler; more load on the portals.
- Conditional revalidation: measure validator support per host first, then decide ((issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence)).

**History ([Q054](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q054), [Q055](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q055)).**

- Option H1: document the product as a current-view reader: no revisions, no as-known-at queries, with a caveat where it matters. Proposed by the records as the default.
- Option H2: version-aware retrieval where a source exposes versions, then a store with both valid and recorded time if demand exists. Requires persistence and is a product decision.

**Operator withdrawal ([Q142](../audit-2026-12/11-security-architecture.md#q142)).** A configurable deny list of datasets or resources, or none (withdrawal by release only). The records leave this to the Data Steward.

## Proposed decision and rationale

Proposed for the Technical Lead, with the Product Owner and Data Steward deciding their parts:

1. Record option R1 as the retrieval mode for every built source in one table checked against the host lists, and correct the portal matrix ((issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export)).
2. The Product Owner records acceptable staleness per information type, and the Technical Lead aligns cache windows to it ((issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it)). Wire the documented refresh triggers or correct the documents ((issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule)); serve a stale complete value while a bounded refresh continues rather than after it fails ((issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel)).
3. The Product Owner decides whether local snapshots of any dataset, or an ingestion step with a local store, are in scope, and at what freshness ((issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope)). Until then, no store is added.
4. The Product Owner decides between H1 and H2; the records propose H1 with the limit stated in documents and tool text ((issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope)).
5. The Data Steward decides whether operators need a way to withdraw a dataset or resource without a release ((issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release)).
6. Decide whether catalogue-wide operations should use the CKAN bulk export where available, after measuring validator and cadence support ((issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence)).
7. Strengthen cache correctness regardless: include portal and download URL in the parsed-file key ((issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version)); the tamper control for disk entries is decided in [ADR-0009](ADR-0009-handling-untrusted-portal-content.md).

Rationale: the current mode is sound and cheap; the defects are honesty (age), documentation that promises more than the code, and undecided scope. Recording R1, T1 and H1 makes the stateless design explicit, while leaving snapshots and history as visible, owner-level choices.

## Consequences and trade-offs

Positive:

- Users and models know the retrieval mode, the staleness bound and the current-view limit.
- Documents stop promising refresh triggers and indexes that do not exist.
- Snapshot and history decisions are made once, with licence input, rather than by accretion.

Negative:

- Under R1, an unreachable portal still yields no data after the stale grace period.
- Stating the current-view limit may make the product look less capable than users assume.
- Aligning windows to staleness requirements may shorten some windows and raise portal load.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-cache`, `crates/tn-ckan-server` (rows, registry), `crates/tn-ins-client` (catalogue cache), `crates/tn-html-crawl` (Interior and Environment caches).
- Contracts: caveat tags for stale and cached values; documents `docs/05-architecture/state-and-cache-policy.md` and `docs/04-ops-reference/PORTAL-MATRIX.md`.
- Data domains: parsed files, catalogue indexes, statistics catalogue; no stored portal data.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: disk-cache tamper control is decided in [ADR-0009](ADR-0009-handling-untrusted-portal-content.md); cache keys must not cross tenants if [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) admits tenancy.
- Privacy: any snapshot store would hold copies of portal rows, possibly including personal data ([ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md)).
- Performance: an uncached metadata request precedes every file read today, so a cache hit still costs an upstream call ([CR-023](../audit-2026-12/code-review.md#cr-023)); remedies are measured under [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
- Compatibility: showing cache age adds fields or caveats, which are minor changes.
- Tunisia-specific: portal reliability varies widely, and at least one Interior ministry dataset appears to carry a 2026 modification date over content that matches the statistics institute's 2012 delegation counts (an inference from comparing the captured fixtures with that classification, not a confirmed fact), so modification dates are weak freshness signals.

## Validation

- A conformance test checks the retrieval-mode table against the host lists and cache call sites.
- A behavioural test proves each cache's window matches the recorded staleness requirement.
- Either a test proves the documented refresh triggers work, or the documents no longer mention them.
- Tool text states the current-view limit where H1 is chosen, checked by a documentation guard.

## Review this decision when

- A source exposes versions, revision history or reliable validators.
- A source becomes unreachable for longer than its stale grace period and users need its data.
- The Product Owner approves analytical scope requiring stored data ([ADR-0005](ADR-0005-query-and-analytical-execution-model.md)).
- Legal Counsel's review permits or forbids storing copies of a source.

## Related work

- Gaps: (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time).
- Risks: [R-06](../audit-2026-12/architecture-risk-register.md#r-06), [R-20](../audit-2026-12/architecture-risk-register.md#r-20), [R-09](../audit-2026-12/architecture-risk-register.md#r-09).
- Code review and debt: [CR-016](../audit-2026-12/code-review.md#cr-016), [CR-023](../audit-2026-12/code-review.md#cr-023), [CR-014](../audit-2026-12/code-review.md#cr-014), [CR-109](../audit-2026-12/code-review.md#cr-109), [TD-074](../audit-2026-12/tech-debt-register.md#td-074).
- Existing issues: [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
