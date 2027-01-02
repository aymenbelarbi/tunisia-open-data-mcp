# ADR-0010: Caching, persistence and history

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Amended by | [ADR-0032](ADR-0032-recorded-geographic-data.md), 2027-01-01: reference geography is recorded and compiled in; [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md), 2027-01-02: a dated copy of a few files is read when their site does not answer |
| Questions | From the December 2026 architecture audit (removed; see Removed documents in `docs/00-index/DOCS-INDEX.md`), whose question, risk (R-), code-review (CR-) and debt (TD-) ids this record cites as text: Q023, Q024, Q026, Q029, Q054, Q055, Q142, Q198, Q207, Q211, Q213, Q215 |
| Decision issue | [#135](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export |

![Rows, metadata and statistics are always asked of the portal. Lists and parsed files may be in the cache. A fresh one is served with its real age. An old one is refreshed from the portal. If that fails and the grace period is not over, the old one is served and marked stale. Otherwise the call fails. Nothing else is stored.](../../assets/diagrams/adr-0010-cache-or-portal.svg)

## Context and problem

Nothing is ingested or stored long-term. Every tool call fetches, parses, validates and replies. Bounded caches sit in front of some reads, through `crates/tn-cache`, each with a fresh period, a stale grace period, and entry and byte bounds (presets at `crates/tn-cache/src/policy.rs`): parsed files for 24 hours plus 24 hours of grace, the statistics catalogue for 24 hours plus 12 hours, and the Interior crawl indexes for 12 hours plus 12 hours. CKAN catalogue metadata, DataStore rows and statistics observations are read live; the owner settled CKAN metadata caching on 2026-12-11 by deleting the unused presets (item 22 of [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68)). The cache publishes only complete values and serves a stale complete value, with a caveat, when a refresh fails. One refresh per key runs at a time (`crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh`). The statistics catalogue can persist to disk behind an opt-in directory setting.

Known problems:

- A fresh cache hit carries no age and is stamped as retrieved at call time (`crates/tn-cache/src/entry.rs`, `crates/tn-mcp-common/src/envelope.rs`; CR-016) (R-06); the fix belongs to [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md).
- `Cache::invalidate` exists but nothing outside the cache's own tests calls it, while the cache policy and runbook describe operator-triggered and drift-triggered refresh (Q215, evidence marked conflicting).
- The parsed-file cache key is built from the resource identifier and sheet only; disk entries carry no version or hash; a soft-404 page from the Interior portal can be cached for a day (R-20).
- The portal matrix describes the transport source as "CKAN + local index", and no such index exists (Q023, recorded as conflicting).
- No conditional requests exist (no `ETag` or `If-Modified-Since` handling), and per-source update cadence has not been measured; one recorded observation is that all Environment workbooks carried the same `Last-Modified` stamp. The CKAN bulk catalogue export is implemented but unused.
- There are no revisions, snapshots, validity periods or as-known-at queries, and this limit is not stated to users.
- Operators cannot withdraw a dataset or resource from the servers without a release.

The problem: the retrieval mode per source, the acceptable staleness per information type, and whether any persistence or history is in scope are undecided or documented inconsistently.

## Decision drivers

- Honest freshness: a cached answer must say how old it is.
- Protect rate-sensitive portals without serving data older than its users can tolerate.
- Keep the stateless design unless a decided need justifies state, because stored data brings retention, licence and invalidation duties.
- Availability when a portal is down, which is a normal condition for some sources (transport has been unreachable since October 2026 per [#66](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/66)).

## Constraints and requirements

- The single-owner cache rule forbids sharing a cache volume between processes or tenants.
- Storing or redistributing copies of portal data depends on source terms, which need Legal Counsel's review ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Live-portal measurement is restricted by the project's rules and was impossible from the audit network; cadence data must come from a sanctioned measurement step.
- Storage technology and hosting are out of scope.

## Options considered

**Retrieval mode per source**

| Option | Taken |
|---|---|
| R1. On demand with bounded caches (the current behaviour), recorded per source in one checked table, with the portal-matrix claim corrected | **yes** |
| R2. Persisted snapshots for unreliable sources only, served with their snapshot date. Gains availability; adds a stored data asset, retention and licence questions, and a snapshot freshness rule | no |
| R3. A full local mirror | no: large stewardship and licence obligations |

**Staleness and refresh**

| Option | Taken |
|---|---|
| T1. The Product Owner records acceptable staleness per information type; cache windows are aligned to it; cache age is shown on every answer; the documented refresh triggers are either wired or removed from the documents | **yes** |
| T2. Shorten all windows. Simpler; more load on the portals | no |

**History**

| Option | Taken |
|---|---|
| H1. Document the product as a current-view reader: no revisions, no as-known-at queries, with a caveat where it matters | **yes** |
| H2. Version-aware retrieval where a source exposes versions, then a store with both valid and recorded time if demand exists. Requires persistence and is a product decision | no |

| Other point | Choices |
|---|---|
| Operator withdrawal | A configurable deny list of datasets or resources, or none (withdrawal by release only) |

Why: the design without a store is sound and cheap. Its faults were an age that was not shown and documents that promised more than the code did.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Retrieval mode: Option R1 for every built source.** Each source is read on demand, with a bounded cache only where the code already has one. No source gets a snapshot, mirror or local index. The record carries one table of every source, its hosts, what is cached and the window, taken from the code. The transport row of `docs/04-ops-reference/PORTAL-MATRIX.md` stops saying "CKAN + local index": no such index exists, and the portal has not answered since 2026-10-05.
2. **Bulk catalogue export: not used in v1.** No tool calls `CkanClient::dcat_page` (`crates/tn-ckan-client/src/client.rs`; only the live test `crates/tn-ckan-client/tests/live_ckan.rs` calls it). Catalogue-wide listings keep using `package_search`. The method stays as an unused client capability, with a doc comment that points to this record, until the validator and cadence survey (#200) shows a benefit. If that survey shows none, the method is removed.
3. **Staleness: Option T1, with the windows the code has today taken as the stated maximum ages.** Catalogue metadata, DataStore rows and statistics observations are live (maximum age zero). INS catalogue: 24 h fresh plus 12 h stale-on-failure. Parsed files: 24 h plus 24 h. Interior and Environment crawl indexes: 12 h plus 12 h. Pinned resource maps age with the release and carry their `validated` date. Grace is served only after a failed refresh, with an age caveat. None of these ages was measured. A later change to a window must cite the table in `docs/05-architecture/state-and-cache-policy.md`.
4. **Age on every cached answer.** A fresh cache hit must report its real retrieval time or an age. The fix is #159.
5. **Hidden corrections.** The longest a correction or deletion at a portal can stay hidden by our cache is 48 h for a parsed file (24 h fresh plus 24 h grace), 36 h for the INS catalogue, and 24 h for crawl indexes. Metadata, rows and observations are not held by our cache, so it adds no delay for them.
6. **Refresh triggers: wording corrected, nothing wired.** A cache refreshes on expiry and falls back to a stale complete value when a refresh fails. There is no operator refresh command and no drift-triggered invalidation. `Cache::invalidate` has no caller outside tests. The policy section 9 and the runbook say so (#187).
7. **History: Option H1.** The product is a current-view reader. It keeps no revisions, validity periods or as-known-at queries. The README and the tool text will say so, and a documentation guard will check the statement. Callers archive the result envelope if they need reproducibility.
8. **No store, no snapshots, no ingestion.** No copy of portal data is kept beyond the documented caches (the INS catalogue cache can also be written to a directory the operator names with `TN_INS_CACHE_DIR`; it is a cache with the same windows, not a snapshot), so no redistribution question arises from this record. (Added 2027-01-02: [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md) allows one exception, a dated copy of a small file whose terms allow it, used only when its site does not answer.)
9. **Operator withdrawal: none.** The upstream portal is the system of record. A dataset is withdrawn from the servers by a release. No deny list is built.

What stays open:

- Real update cadence and validator support per host. #200 produces it, from a network that can reach the `.tn` hosts. Until then every window is a default, not a measurement.
- Whether any portal ever justifies a snapshot. Reconsider if a source stays unreachable past its grace period and users need its data, if a source exposes versions or reliable validators, or if a qualified legal review permits or forbids storing copies.
- Whether a withdrawal list is needed. Reconsider if a publisher requests removal or the person-level survey (#230) finds content that must be withdrawn.
- Legal questions about copying portal data. They are for qualified legal review. This record draws no conclusion.

Status: ACCEPTED. Every decision point is taken; the real update cadence and validator support per host stay unmeasured until #200 runs, so the windows are provisional.

## Consequences and trade-offs

| Gained | Given up |
|---|---|
| Users and models know the retrieval mode, the staleness bound and the current-view limit. | Under R1, an unreachable portal still yields no data after the stale grace period. |
| Documents stop promising refresh triggers and indexes that do not exist. | Stating the current-view limit may make the product look less capable than users assume. |
| Snapshot and history decisions are made once, with licence input, rather than by accretion. | Aligning windows to staleness requirements may shorten some windows and raise portal load. |

## Affected components, contracts, questions and data domains

| What | Which |
|---|---|
| Components | `crates/tn-cache`, `crates/tn-ckan-server` (rows, registry), `crates/tn-ins-client` (catalogue cache), `crates/tn-html-crawl` (Interior and Environment caches). |
| Contracts | Caveat tags for stale and cached values; documents `docs/05-architecture/state-and-cache-policy.md` and `docs/04-ops-reference/PORTAL-MATRIX.md`. |
| Data domains | Parsed files, catalogue indexes, statistics catalogue; no stored portal data. |

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

| Concern | Effect |
|---|---|
| Security | Disk-cache tamper control is decided in [ADR-0009](ADR-0009-handling-untrusted-portal-content.md); cache keys must not cross tenants if [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) admits tenancy. |
| Privacy | Any snapshot store would hold copies of portal rows, possibly including personal data ([ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md)). |
| Performance | An uncached metadata request precedes every file read today, so a cache hit still costs an upstream call (CR-023); remedies are measured under [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md). |
| Compatibility | Showing cache age adds fields or caveats, which are minor changes. |
| Tunisia-specific | Portal reliability varies widely, and at least one Interior ministry dataset appears to carry a 2026 modification date over content that matches the statistics institute's 2012 delegation counts (an inference from comparing the captured fixtures with that classification, not a confirmed fact), so modification dates are weak freshness signals. |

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

| Kind | Links |
|---|---|
| Gaps | [#135](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/135), [#137](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/137), [#138](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/138), [#136](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/136), [#187](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/187), [#151](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/151), [#200](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/200), [#153](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/153), [#159](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/159). |
| Risks | R-06, R-20, R-09. |
| Code review and debt | CR-016, CR-023, CR-014, CR-109, TD-074. |
| Existing issues | [#66](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/66), [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68). |
| Related records | [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md). |
