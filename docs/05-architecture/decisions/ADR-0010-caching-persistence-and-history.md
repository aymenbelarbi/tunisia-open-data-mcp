# ADR-0010: Caching, persistence and history

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | [Q023](../audit-2026-12/03-source-integration-and-data-acquisition.md#q023), [Q024](../audit-2026-12/03-source-integration-and-data-acquisition.md#q024), [Q026](../audit-2026-12/03-source-integration-and-data-acquisition.md#q026), [Q029](../audit-2026-12/03-source-integration-and-data-acquisition.md#q029), [Q054](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q054), [Q055](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q055), [Q142](../audit-2026-12/11-security-architecture.md#q142), [Q198](../audit-2026-12/12-performance-architecture.md#q198), [Q207](../audit-2026-12/12-performance-architecture.md#q207), [Q211](../audit-2026-12/12-performance-architecture.md#q211), [Q213](../audit-2026-12/12-performance-architecture.md#q213), [Q215](../audit-2026-12/12-performance-architecture.md#q215) |
| Decision issue | [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export |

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
- Conditional revalidation: measure validator support per host first, then decide ([#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200)).

**History ([Q054](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q054), [Q055](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q055)).**

- Option H1: document the product as a current-view reader: no revisions, no as-known-at queries, with a caveat where it matters. Proposed by the records as the default.
- Option H2: version-aware retrieval where a source exposes versions, then a store with both valid and recorded time if demand exists. Requires persistence and is a product decision.

**Operator withdrawal ([Q142](../audit-2026-12/11-security-architecture.md#q142)).** A configurable deny list of datasets or resources, or none (withdrawal by release only). The records leave this to the Data Steward.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Technical Lead, with the Product Owner and Data Steward deciding their parts:

1. Record option R1 as the retrieval mode for every built source in one table checked against the host lists, and correct the portal matrix ([#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135)).
2. The Product Owner records acceptable staleness per information type, and the Technical Lead aligns cache windows to it ([#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136)). Wire the documented refresh triggers or correct the documents ([#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187)); serve a stale complete value while a bounded refresh continues rather than after it fails ([#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151)).
3. The Product Owner decides whether local snapshots of any dataset, or an ingestion step with a local store, are in scope, and at what freshness ([#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137)). Until then, no store is added.
4. The Product Owner decides between H1 and H2; the records propose H1 with the limit stated in documents and tool text ([#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137)).
5. The Data Steward decides whether operators need a way to withdraw a dataset or resource without a release ([#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138)).
6. Decide whether catalogue-wide operations should use the CKAN bulk export where available, after measuring validator and cadence support ([#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200)).
7. Strengthen cache correctness regardless: include portal and download URL in the parsed-file key ([#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153)); the tamper control for disk entries is decided in [ADR-0009](ADR-0009-handling-untrusted-portal-content.md).

Rationale: the current mode is sound and cheap; the defects are honesty (age), documentation that promises more than the code, and undecided scope. Recording R1, T1 and H1 makes the stateless design explicit, while leaving snapshots and history as visible, owner-level choices.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Retrieval mode: Option R1 for every built source.** Each source is read on demand, with a bounded cache only where the code already has one. No source gets a snapshot, mirror or local index. The record carries one table of every source, its hosts, what is cached and the window, taken from the code. The transport row of `docs/04-ops-reference/PORTAL-MATRIX.md` stops saying "CKAN + local index": no such index exists, and the portal has not answered since 2026-10-05.
2. **Bulk catalogue export: not used in v1.** No tool calls `CkanClient::dcat_page` (`crates/tn-ckan-client/src/client.rs`; only the live test `crates/tn-ckan-client/tests/live_ckan.rs` calls it). Catalogue-wide listings keep using `package_search`. The method stays as an unused client capability, with a doc comment that points to this record, until the validator and cadence survey (#200) shows a benefit. If that survey shows none, the method is removed.
3. **Staleness: Option T1, with the windows the code has today taken as the stated maximum ages.** Catalogue metadata, DataStore rows and statistics observations are live (maximum age zero). INS catalogue: 24 h fresh plus 12 h stale-on-failure. Parsed files: 24 h plus 24 h. Interior and Environment crawl indexes: 12 h plus 12 h. Pinned resource maps age with the release and carry their `validated` date. Grace is served only after a failed refresh, with an age caveat. None of these ages was measured. A later change to a window must cite the table in `docs/05-architecture/state-and-cache-policy.md`.
4. **Age on every cached answer.** A fresh cache hit must report its real retrieval time or an age. The fix is #159.
5. **Hidden corrections.** The longest a correction or deletion at a portal can stay hidden by our cache is 48 h for a parsed file (24 h fresh plus 24 h grace), 36 h for the INS catalogue, and 24 h for crawl indexes. Metadata, rows and observations are not held by our cache, so it adds no delay for them.
6. **Refresh triggers: wording corrected, nothing wired.** A cache refreshes on expiry and falls back to a stale complete value when a refresh fails. There is no operator refresh command and no drift-triggered invalidation. `Cache::invalidate` has no caller outside tests. The policy section 9 and the runbook say so (#187).
7. **History: Option H1.** The product is a current-view reader. It keeps no revisions, validity periods or as-known-at queries. The README and the tool text will say so, and a documentation guard will check the statement. Callers archive the result envelope if they need reproducibility.
8. **No store, no snapshots, no ingestion.** No copy of portal data is kept beyond the documented caches (the INS catalogue cache can also be written to a directory the operator names with `TN_INS_CACHE_DIR`; it is a cache with the same windows, not a snapshot), so no redistribution question arises from this record.
9. **Operator withdrawal: none.** The upstream portal is the system of record. A dataset is withdrawn from the servers by a release. No deny list is built.

What stays open:

- Real update cadence and validator support per host. #200 produces it, from a network that can reach the `.tn` hosts. Until then every window is a default, not a measurement.
- Whether any portal ever justifies a snapshot. Reconsider if a source stays unreachable past its grace period and users need its data, if a source exposes versions or reliable validators, or if a qualified legal review permits or forbids storing copies.
- Whether a withdrawal list is needed. Reconsider if a publisher requests removal or the person-level survey (#230) finds content that must be withdrawn.
- Legal questions about copying portal data. They are for qualified legal review. This record draws no conclusion.

Status: ACCEPTED. Every decision point is taken; the real update cadence and validator support per host stay unmeasured until #200 runs, so the windows are provisional.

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

- Gaps: [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#138](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/138), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#136](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/136), [#187](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/187), [#151](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/151), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159).
- Risks: [R-06](../audit-2026-12/architecture-risk-register.md#r-06), [R-20](../audit-2026-12/architecture-risk-register.md#r-20), [R-09](../audit-2026-12/architecture-risk-register.md#r-09).
- Code review and debt: [CR-016](../audit-2026-12/code-review.md#cr-016), [CR-023](../audit-2026-12/code-review.md#cr-023), [CR-014](../audit-2026-12/code-review.md#cr-014), [CR-109](../audit-2026-12/code-review.md#cr-109), [TD-074](../audit-2026-12/tech-debt-register.md#td-074).
- Existing issues: [#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).
