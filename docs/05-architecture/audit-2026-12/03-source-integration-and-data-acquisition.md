# 3. Source integration and data acquisition

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q021 to Q032: 12 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how the servers reach their upstream Tunisian government sources: which sources are in scope, how each is discovered and described, whether data is read on demand or copied, how upstream change is detected, how refresh and failure are handled, and how source-specific behaviour is kept apart from shared code. It answers the questions [Q021](#q021) to [Q032](#q032). The repository reads every source live per request and holds no ingestion pipeline, so this category is mostly about the read path, its caches and its failure behaviour.

What it leaves to its neighbours:

- The canonical data model and any normalisation across sources belong to category 4.
- Data quality, provenance fields and licences belong to category 5.
- Source latency and timeout budgets belong to category 12.
- Source integrity and the safety of fetched content (size caps, parser hardening) belong to category 11.
- Hosting, deployment and network design are out of scope for the whole audit.

## Current-state architecture

Observed fact at the audit commit. Seven sources are built and three are parked (record of [Q021](#q021); matrix at `docs/04-ops-reference/PORTAL-MATRIX.md:14-25`). Four portals speak the CKAN Action API (an open-data catalogue protocol) and are compiled in as an enumeration of portals; the statistics portal speaks an XML-over-POST protocol; the interior ministry portal has no API and is read by an HTML crawl; the environment ministry portal is harvested for spreadsheet links ([Q021](#q021)). The set of hosts the HTTP client may contact is two constant lists, `API_HOSTS` and `RESOURCE_HOSTS` (`crates/tn-http/src/allowlist.rs:65-89`); the second list holds hosts reached only through links in harvested catalogue records. The list cannot change at run time ([Q021](#q021)).

Responsibility is split by crate, not by an adapter interface. Shared behaviour (HTTP client with allowlist, rate and retry per host, sanitising, result envelope, caches, spreadsheet parsing, drift signals, transport) lives in common crates; source-specific behaviour lives in the CKAN client and server, the statistics client and server, and the HTML crawl crate ([Q030](#q030)). The only trait named `Connector` is a test seam for opening a CKAN connection, not a source abstraction (`crates/tn-ckan-server/src/registry.rs:179-193`, per [Q030](#q030)).

Nothing is ingested. Every tool call runs a short pipeline of fetch, parse, structural validation and reply ([Q025](#q025)). Bounded caches sit in front of some reads: parsed files for 24 hours plus 24 hours stale grace (`crates/tn-cache/src/policy.rs:146-160`), the statistics catalogue for 24 hours plus 12 hours grace and the crawl indexes for 12 hours plus 12 hours grace (`crates/tn-cache/src/policy.rs:174-199`); CKAN catalogue metadata, DataStore rows and statistics observations are read live ([Q023](#q023), [Q029](#q029)). A fresh cache hit reports no age (`crates/tn-cache/src/entry.rs:40-55`), and the parsed-file cache key is `tabular-{resource_id}` (`crates/tn-ckan-server/src/rows.rs:419-431`) ([Q026](#q026), [Q027](#q027)).

Failure handling is loud on structure. Zero listing rows on the interior portal is a `ShapeChanged` error (`crates/tn-html-crawl/src/interieur.rs:470-478`); fewer than the expected workbooks aborts environment discovery and keeps the old cache (`crates/tn-html-crawl/src/environnement.rs:120-128`); the project rule is that partial crawls and zero scraper results never read as success (`CONTRIBUTING.md:47-56`). A failing CKAN portal is marked unavailable alone, and its error suggests another portal rather than switching to it (`crates/tn-ckan-server/src/registry.rs:1017-1040`; [Q031](#q031)). Drift signals are emitted by the CKAN runtime and the environment server only ([Q028](#q028)).

What does not exist, and how it was established: no source register as data, no per-source update cadence, owner or last-verified field ([Q022](#q022)); no conditional requests, because the search for `ETag`, `If-None-Match` and `If-Modified-Since` found nothing ([Q024](#q024)); no snapshot, backfill or merge logic ([Q026](#q026)); no adapter trait or shared capability type ([Q030](#q030), [Q032](#q032)); no automatic fallback between portals ([Q031](#q031)). The bulk catalogue export `dcat_page` (`crates/tn-ckan-client/src/client.rs:497`) is built but no tool calls it ([Q024](#q024)).

## Assessment

Status picture, counted from the twelve records of this category. Decisions: five decided ([Q021](#q021), [Q027](#q027), [Q028](#q028), [Q030](#q030), [Q031](#q031)), six undecided ([Q022](#q022), [Q024](#q024), [Q025](#q025), [Q026](#q026), [Q029](#q029), [Q032](#q032)) and one conflicting ([Q023](#q023)). Implementation: three implemented, eight partial, one not implemented ([Q026](#q026)). Evidence: one test-verified ([Q027](#q027)) and eleven code-verified only.

Adequacy. On-demand reads of public, small catalogues are a sound default for a read-only tool, and the read path is repeatable by construction: the read-only conformance test (`tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`) and the single-flight cache test (`crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh`) back [Q027](#q027). Failure isolation between portals is good and startup does not wait on any portal (`servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe`, [Q031](#q031)).

Material gaps and risks:

- Fresh cache hits up to 12 to 24 hours old are stamped as retrieved now, so provenance overstates freshness ([Q026](#q026), [Q029](#q029); [CR-016](code-review.md#cr-016), [CR-016](code-review.md#cr-016)). This is the highest-priority item in the category.
- The deep `search` tool omits failed portals and returns an empty list when all fail ([Q031](#q031); [CR-005](code-review.md#cr-005)). README and architecture wording that the bundle can often answer from a sibling portal is ambiguous: the code does not switch portals, it only suggests one in the error, which the caller can then follow ([CR-068](code-review.md#cr-068)).
- The retrieval-mode statement conflicts across documents: the portal matrix promises a local index for transport that was never built ([Q023](#q023)).
- Drift detection is uneven: the interior server emits no signal ([CR-034](code-review.md#cr-034)), two signal kinds have no production emitter, and one null in a non-optional CKAN field fails a whole response ([CR-078](code-review.md#cr-078)) ([Q028](#q028)).
- Source facts are held in three places and no structured owner, cadence or last-verified field exists ([Q022](#q022)); `openbaladiati.tn` hosts are still allowlisted although the record shows the domain repurposed ([Q021](#q021)).
- Cadence and validator support are largely unmeasured (the one recorded observation is an ignored live test noting that on 2026-08-17 all environment workbooks carried the same `Last-Modified` stamp, `crates/tn-html-crawl/tests/environnement_live.rs:46-70`), so the fixed time-to-live windows are set per cache kind, not tied to source behaviour ([Q024](#q024), [Q029](#q029)). Separately, a stale value is served only after a refresh has failed, so a degraded portal makes post-expiry reads wait out the retry window ([CR-014](code-review.md#cr-014)).
- Reachability of transport and the statistics portal could not be observed from the audit network; that is a limit of the observation, not evidence about the portals.

## Target direction (proposed)

All of the following is proposed and needs an accountable owner's approval.

1. Fix provenance first. Make a cache hit report its original retrieval time or an age caveat, and extend the cache-freshness conformance test from a call-site check to behaviour. Addresses [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) and [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159). Alternative: shorten windows; trade-off is more load on rate-sensitive portals.
2. Record the retrieval mode per source (on demand, bounded cache, persisted snapshot), correct the matrix claim, and state the visibility window for corrections and deletions. A full local mirror is not proposed: it adds stewardship, licence and freshness obligations. Addresses [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) and [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135).
3. Add a machine-checked source register (owner, access method, format, cadence or "not established", limitations, last-verified date) and a lifecycle table per source, checked by a conformance test against the host lists. Addresses [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197) and [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206). Alternative: prose template only; weaker because nothing fails on drift.
4. Write the adapter contract and a typed capability descriptor as documentation plus conformance checks, not a runtime plugin system (the project rejects dynamic registration). Addresses [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) and [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206). Alternative: a Rust trait now, at the cost of refactoring several crates for no user-visible gain.
5. Make drift detection uniform and null-tolerant. Addresses [#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205).
6. Make `search` name skipped portals and fail when all fail; correct the fallback wording. Addresses [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) and [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156).
7. Measure cadence and validator support per source before designing any incremental refresh. Addresses [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) and [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200).
8. Include portal and download URL in the parsed-file cache key. Addresses [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153).
9. Scope: keep the current built sources as the stated v1 scope and gate new sources behind a recorded reconnaissance step. Addresses [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), tracked on [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by |
|---|---|---|---|
| Retrieval mode per source, and which document is authoritative where the matrix and the architecture notes conflict | Technical Lead | [Q023](#q023) | [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135), [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) |
| Whether to adopt a structured source register and what fields are mandatory | Data Steward | [Q022](#q022) | [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197) |
| How long a correction or deletion may stay invisible per source, and how cache age is shown to callers | Technical Lead | [Q026](#q026), [Q029](#q029) | [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) |
| Whether to invest in measuring cadence and conditional-request support before any incremental design | Technical Lead | [Q024](#q024), [Q029](#q029) | [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200), [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) |
| Whether the per-source acquisition lifecycle is documented as a checked table | Technical Lead | [Q025](#q025) | [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) |
| Adapter contract and capability descriptor shape | Technical Lead | [Q032](#q032) | [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) |

Separately, [Q021](#q021) is recorded as decided, but the choice of further sources and the rule for non-government sources remains an open Product Owner decision ([#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) item 26).

## Validation plan

Tests that exist today:

- `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` (no write path; [Q027](#q027)).
- `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` and `crates/tn-cache/tests/disk.rs::concurrent_writes_of_one_key_neither_fail_nor_leave_staging_files` (cache idempotency; [Q027](#q027)).
- `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` and `crates/tn-ckan-server/src/registry.rs::a_down_portal_points_at_the_harvester_that_has_a_copy` (portal isolation; [Q031](#q031)).
- `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` (advertised windows; [Q032](#q032)).
- `tests/conformance/tests/cache_freshness.rs::every_cache_site_surfaces_staleness` (a call-site check, not behaviour; [Q026](#q026)).

Tests or measurements that do not exist yet (proposed): a controlled-clock test that a second cached read states its age; a test that a changed resource URL causes a second download; offline tests per adapter that changed markup yields a typed error and a drift signal in the health report; a test that every drift signal variant has a production emitter; a `search` test with one and with all portals failing; a conformance test that every allowlisted host and built server has a register row with owner, access method, format, cadence and a dated verification; a per-source probe record of validators, modified filters and cadence, to be marked not reachable where portals cannot be contacted.

Reviews and sign-offs: Product Owner on source scope, Technical Lead on retrieval modes and the adapter contract, Data Steward on the first populated register. Live probes need access from a network that can reach the portals; none was run for this audit.

## Cross-references

- [Q001](01-product-boundary-and-value-proposition.md#q001): the fundamental product abstraction (raw access versus a normalised service); this category supplies the source inventory and read-path facts it depends on.
- Category 4 questions on the canonical model: own any shared content schema and normalisation; this category states only that none exists today.
- Category 5 questions on provenance, quality and licences: own the envelope's provenance fields and licence terms per source; the register here only references a licence.
- Category 11 questions on source integrity: own size caps, parser hardening and content safety for fetched files.
- Category 12 questions on latency: own retry budgets and tool deadlines; this category covers only refresh windows and reliability handling.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 5 | 6 | 1 | 0 |
| 3.1 Source inventory and access patterns | 4 | 1 | 2 | 1 | 0 |
| 3.2 Ingestion and synchronization | 5 | 2 | 3 | 0 | 0 |
| 3.3 Source-specific adapters | 3 | 2 | 1 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 3 | 8 | 1 | 0 |
| 3.1 Source inventory and access patterns | 4 | 2 | 2 | 0 | 0 |
| 3.2 Ingestion and synchronization | 5 | 1 | 3 | 1 | 0 |
| 3.3 Source-specific adapters | 3 | 0 | 3 | 0 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 12 | 1 | 11 | 0 | 0 | 0 | 0 |
| 3.1 Source inventory and access patterns | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 3.2 Ingestion and synchronization | 5 | 1 | 4 | 0 | 0 | 0 | 0 |
| 3.3 Source-specific adapters | 3 | 0 | 3 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 12 | 4 | 2 | 6 | 0 |
| 3.1 Source inventory and access patterns | 4 | 0 | 1 | 3 | 0 |
| 3.2 Ingestion and synchronization | 5 | 2 | 1 | 2 | 0 |
| 3.3 Source-specific adapters | 3 | 2 | 0 | 1 | 0 |

## Answer records

## 3.1 Source inventory and access patterns

<a id="q021"></a>

### Q021 — Which government portals, APIs, files, registries, and third-party sources are in scope, and what technical access method is available for each?

| Field | Value |
|---|---|
| Subcategory | 3.1 Source inventory and access patterns |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** The current scope is decided in repository documents (PORTAL-MATRIX default stance, per-spec status blocks, closed issue #39 recording the parking decisions) and implemented as eight binaries over seven built sources, traced in code. What remains open is which uncovered sources to add, which only the owner can choose (#68 item 26).

**Current state (fact).**

Seven sources are built and reachable by code; three are parked. **CKAN JSON API** (`/api/3/action/*`): four portals compiled in as `PortalId` (`data-gov-tn`, `agridata`, `transport`, `openculture`), with base URLs, dated dataset counts and DataStore coverage in `PortalProfile::of` (`profile.rs:17-79`, :205-270). openculture is plain HTTP only; transport has not answered since 2026-10-12 (#66). **INS** (`dataportal.ins.tn`): Prognoz POX/XML over POST, HTTP only, 78 cubes measured 2026-08-01. **Interior ministry**: no API; HTML listing crawl plus per-dataset pages (210 datasets). **Environment ministry**: HTML page harvested for seven `.xlsx`/`.xls` links, files downloaded and parsed. **Files harvested by CKAN** are fetched from further hosts named in `RESOURCE_HOSTS` (transport S3, municipal and procurement sites) (`allowlist.rs:65-89`). **Parked**: industrie (HTTP 503), registre (502 about four times in five, 6 records, 3 test), openbaladiati (no dataset API) (`PORTAL-MATRIX.md:14-25`). The portal list cannot be changed at run time. Registries, third-party commercial sources and non-government sources are not integrated; candidates (Mizaniatouna, BCT, ISIE, INM, HDX COD-AB) are recorded as unverified recon ideas only (#68 item 26).

**Evidence.**

- code — `crates/tn-ckan-server/src/profile.rs:17-79` — PortalId enumerates the four CKAN portals; the list is a compiled-in enum.
- code — `crates/tn-ckan-server/src/profile.rs:205-270` — Per-portal base URL, dated dataset count, DataStore coverage and notes (openculture plain HTTP, transport no DCAT).
- code — `crates/tn-http/src/allowlist.rs:65-89` — API_HOSTS (nine portal hosts incl. INS, interior, environment, registre) and RESOURCE_HOSTS (eight harvested file hosts) are the complete set of hosts the client may contact.
- doc — `docs/04-ops-reference/PORTAL-MATRIX.md:14-25` — Matrix of ten portals with source type, reachability as of last probe, counts and default stance (core, reuse, separate adapter, parked, no server built).
- doc — `docs/07-reference/RECON-2026-08.md:19-35` — Summary table of the measured portal reconnaissance that the matrix derives from.
- code — `crates/tn-html-crawl/src/environnement.rs:120-147` — Environment ministry discovery harvests .xlsx/.xls links from one page and fails below seven.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 26 asks the owner which uncovered sources matter most and whether a non-government source is acceptable; unticked.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — M20 work item TOOL-28 lists high-value uncovered sources as unverified recon candidates; not started.
- issue — [#39](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/39) — Closed: records the decision to park data.industrie.gov.tn (503) and openbaladiati.tn (domain repurposed as an affiliate blog; app.openbaladiati.tn NXDOMAIN) permanently.

**Assessment.**

The inventory is accurate and the access method for every built source is a direct HTTP read, so no third-party aggregator or scraper-as-a-service is involved. Limitations: (1) the only machine-readable inventory is a hand-maintained Rust enum plus the host allowlist; the matrix in the docs is prose and its reachability column is dated (transport and INS were unreachable from the audit network, which is a limitation of the observation, not proof about the portals). (2) Neighbouring families (INS, interior, environment) are not in `PortalId`, so the inventory is split over several code locations. (3) 'Registries' and third-party sources are out of scope today by omission, not by a recorded decision other than parking. (4) Whether the harvested resource hosts (municipal, procurement) are in scope as sources is implicit: they are reachable only via CKAN metadata. (5) Observed fact: `openbaladiati.tn` and `app.openbaladiati.tn` are still in `RESOURCE_HOSTS` (crates/tn-http/src/allowlist.rs:84-85) although #39 records the domain as repurposed and the subdomain as NXDOMAIN; harvested links to them stay contactable. Whether to drop them belongs to the security/allowlist questions.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the current seven-source scope for v1 and record it as the explicit v1 scope in one document; treat additional sources as a separate, owner-prioritised backlog gated by the RECON procedure (probe, access method, format, terms, counts) before any code. Alternative: add a high-value candidate (budget, statistics) first; trade-off is new portal-specific adapters and unverified terms. Depends on Q022 (register) and the licence questions in the legal category.

**Validation.** Owner sign-off recorded on #68 item 26; a documented v1 scope list that matches the `API_HOSTS` set; a test that fails when a host is added to the allowlist without a register row (see Q022).

**Related questions.** [Q022](#q022), [Q030](#q030), [Q032](#q032)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q022"></a>

### Q022 — How will each source be discovered, catalogued, assessed, and registered, including ownership, access method, format, update cadence, and known limitations?

| Field | Value |
|---|---|
| Subcategory | 3.1 Source inventory and access patterns |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document decides a source onboarding or register process; the reconnaissance method and per-source specs exist as practice, and a few attributes are compiled into code, so implementation is partial. Verified by reading the profile/allowlist code and by an absence search for cadence fields.

**Current state (fact).**

There is no source register as data. What exists: (1) a reconnaissance practice, `docs/07-reference/RECON-2026-08.md` with a 'How to re-verify' section, dated REVERIFY records, and one spec per portal in `docs/02-server-specs/` with a status block (for example MCP-06 'Spec status: BUILT') (MCP-06 head). (2) For CKAN portals only, `PortalProfile` holds title, base URL, dataset count with a measurement date, DataStore coverage and free-text notes (`profile.rs:205-270`). (3) A host allowlist (`allowlist.rs:65-89`). (4) Per-host rate and retry profiles, each with a recorded evidence level (`rate.rs:159-275`). (5) A scheduled live check of pinned resource ids (`portal-drift.yml:32-37`). Fields the question asks for that no code or structured file holds: owner/publisher of each source, update cadence, licence, and a last-verified date per source. The only `Frequency` in code is INS's period mask inside parsed observations, not a source attribute. The documented owner decision for new sources (#68 item 26) is unticked, and TOOL-28 in #82 sketches a RECON-per-candidate procedure that is not started.

**Evidence.**

- doc — `docs/07-reference/RECON-2026-08.md:19-35` — Per-portal reconnaissance summary: the de facto discovery and assessment record.
- doc — `docs/02-server-specs/MCP-06-opendata-interieur-gov-tn-6.md:1-12` — Per-source spec with document control, platform, scale and a BUILT status block.
- code — `crates/tn-ckan-server/src/profile.rs:205-270` — The only structured per-source record in code; CKAN portals only; no owner, cadence or licence field.
- code — `crates/tn-http/src/rate.rs:159-275` — Per-host rate profiles with named evidence: a registered, evidence-labelled attribute for each host.
- code — `crates/tn-http/src/allowlist.rs:65-89` — Hosts are registered by being added to two constant lists.
- code — `.github/workflows/portal-drift.yml:1-37` — Weekly (Mondays 06:00 UTC) reporting-only run of the live suites, including resource_map_live for the pinned resource ids; the only scheduled source assessment.
- absence — `grep -rniE "update_frequency|accrual|periodicity|update_freq|\bcadence\b" crates servers --include=*.rs` — 0 lines: no source-level update-cadence attribute exists in code.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — TOOL-28 describes running the RECON procedure per candidate source and writing a RECON-2026-12 record; not started.

**Assessment.**

Discovery and assessment are done well by hand but are not a registered, checkable process. Risks: a source can be added (host allowlisted, adapter written) without a record of ownership, cadence, format and limits; reachability statements age quickly (the matrix itself says reachability is 'as of the last probe'); and facts live in three places (docs, `PortalProfile`, `rate.rs`) that can disagree. Counts in prose are guarded by a conformance suite (`documented_counts.rs`), which shows the project already accepts machine-checked documents; no equivalent exists for source attributes. Inference: a structured register would also give the licence and cadence work in other categories a home.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add one machine-readable source register (for example a TOML file) with, per source: id, publisher/owner, access method, format(s), TLS/plaintext status, update cadence (measured or 'not established'), known limitations, licence reference, last-verified date and evidence link; load it from a test that cross-checks every `API_HOSTS`/`RESOURCE_HOSTS` entry and every `PortalId`. Alternative: keep prose only and add a documentation template; weaker because nothing fails when it drifts. Trade-off: some fields (cadence, owner) need measurement or portal contact, so allow 'not established'.

**Validation.** A conformance test that fails when a host in the allowlist or a built server has no register row, or a row lacks the required fields or a dated verification; review of the first fully populated register by the Data Steward.

**Related questions.** [Q021](#q021), [Q025](#q025), [Q029](#q029), [Q032](#q032)

**GitHub work.**

- [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197) Machine-checked source register: owner, access method, format, cadence, limits, last verification — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q023"></a>

### Q023 — For each source, should the MCP retrieve data on demand, maintain a local representation, or use a hybrid approach?

| Field | Value |
|---|---|
| Subcategory | 3.1 Source inventory and access patterns |
| Decision status | `CONFLICTING` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The architecture documents describe on-demand retrieval with bounded caches, while PORTAL-MATRIX records 'CKAN + local index' as transport's stance that no code implements; no document decides retrieval mode per source. The on-demand-plus-cache behaviour is implemented and was traced in code.

**Current state (fact).**

Every source is read on demand; nothing is copied ahead of a request. State that exists: in-memory (or optionally disk) caches with a TTL and a stale grace, a capability-drift baseline file, and in-memory portal health (`ARCHITECTURE.md:60-75`, `state-and-cache-policy.md:12-30`). Per source: CKAN catalogue metadata and DataStore rows are not cached at all (`cache-refresh.md` table; #68 item 22 records that the unused presets were deleted); parsed spreadsheets are cached 24 h plus 24 h stale grace, max 64 entries and 256 MiB (`policy.rs:146-199`, `rows.rs:1101-1112`); PDFs are fetched and parsed on every call. INS: catalogue cached 24 h plus 12 h grace (optionally persisted to `TN_INS_CACHE_DIR`), dimension trees in memory, observations always live (`cache-refresh.md:10-27`, ins server.rs:396-425). Interior: the crawled index is cached 12 h plus 12 h per locale and is the product because the portal has no API (`interieur_server.rs:636-698`). Environment: workbook list and parsed workbooks cached. A search for databases or indexes finds none (see absence). PORTAL-MATRIX line 18 nevertheless states transport's default stance as 'CKAN + local index; tools say there is no fallback' (`PORTAL-MATRIX.md:18`), and ARCHITECTURE.md says the interior index 'is the product'.

**Evidence.**

- doc — `docs/05-architecture/state-and-cache-policy.md:12-30` — Servers are stateless; caches are exceptions with owners.
- doc — `docs/01-program/ARCHITECTURE.md:60-75` — Table of the state each server implementation holds between calls.
- doc — `docs/06-runbooks/cache-refresh.md:10-27` — What is cached per surface; CKAN metadata and DataStore rows not cached; INS observations always live.
- doc — `docs/04-ops-reference/PORTAL-MATRIX.md:18` — Transport default stance says 'CKAN + local index'; no such index exists in code.
- code — `crates/tn-cache/src/policy.rs:146-199` — Cache presets: parsed files 24 h + 24 h, INS catalogue 24 h + 12 h, crawl index 12 h + 12 h.
- code — `crates/tn-html-crawl/src/interieur_server.rs:636-698` — The interior catalogue index is crawled on first need and cached per locale.
- absence — `grep -rniE "sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel" --include=Cargo.toml --include=*.rs crates servers Cargo.toml` — Only the word 'misled' in two comments: no local database or index is a dependency.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 22 (ticked 2026-12-11): CKAN metadata caching settled in code as 'nothing cached'; no item decides a local representation for any source.

**Assessment.**

On-demand is a sound default for a read-only assistant tool over small, changing public catalogues, and it avoids a data-stewardship burden. Its cost is availability: when a portal is down there is nothing to answer from (transport since 2026-10-12, INS blocking some networks on 2026-12-11), and CKAN search and row reads cannot be served stale. The interior and environment servers are effectively hybrid already (index cached 12 h, with a stale grace on failure). The conflict is documentary: the matrix promises a local index for transport that was never built, and no document states a per-source rule such as 'cache metadata for flaky portals, never rows'. #93 notes that each page of a `find_*` listing re-reads the portal and no snapshot exists. Inference: the right mode may differ per source (static files and slow portals benefit from a persisted copy; fast CKAN APIs do not).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: decide and record, per source, one of three modes: on demand (CKAN metadata, DataStore rows, INS observations), on demand with bounded cache (current for files, INS catalogue, crawl indexes), or persisted snapshot (candidate only for sources that are unreachable or flaky, for example transport coordinates, with explicit staleness labelling). Alternatives: a full local mirror (rejected for now: stewardship, licence and freshness obligations, out of the product's current promise 'nothing is invented') or staying purely on demand (simplest, but no availability gains). Correct the PORTAL-MATRIX stance either way.

**Validation.** A table in ARCHITECTURE.md or the register (Q022) listing the mode per source, signed off by the owner; PORTAL-MATRIX and state-and-cache-policy agree; a conformance check that the cache presets in code match the documented table.

**Related questions.** [Q022](#q022), [Q026](#q026), [Q029](#q029), [Q031](#q031)

**GitHub work.**

- [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q024"></a>

### Q024 — Which sources support incremental retrieval, change detection, filtering, pagination, bulk downloads, conditional requests, or other efficient extraction methods?

| Field | Value |
|---|---|
| Subcategory | 3.1 Source inventory and access patterns |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Filtering and pagination are used where sources offer them, but no conditional request, change detection or modified-since filter is used anywhere and no document decides to use them; whether each portal supports them needs probing the portals, which is externally verifiable.

**Current state (fact).**

**CKAN**: pagination and server-side filtering are implemented: `package_search` with `start`/`rows`/facets, and `datastore_search` with `limit`, `offset`, filters, `q`, sort and field projection (`client.rs:320-345`, :715-845). `/dcat.json` bulk export exists in the client as `dcat_page`, 100 datasets per page (30 pages for the national catalogue), gated on detected capability and absent on transport (`client.rs:475-520`); no tool or server code calls it. `metadata_modified` is parsed but the code documents it as not a freshness signal (`models.rs:127-132`). **INS**: the POX request carries dimension selections so the portal filters; the server pages and sorts results (ins server.rs:712-1080). **Interior**: HTML listing in pages of 10 (`interieur.rs:119-128`); no API filters. **Environment**: static workbooks, windowed locally. No source uses conditional requests: the absence search for ETag, If-None-Match and If-Modified-Since returns 0 lines. No source is read incrementally; CKAN's `modified_since`-style filtering is not exposed (also listed as TOOL-21 in #82). One measurement exists: an ignored live test records that on 2026-08-17 all seven environment workbooks carried the same `Last-Modified` timestamp, read as a deploy stamp rather than a per-file revision date (`environnement_live.rs:46-70`). The audit could not probe the portals (the Tunisian hosts were unreachable from the audit network), so support for ETag/Last-Modified or range requests on the other sources is not established.

**Evidence.**

- code — `crates/tn-ckan-client/src/client.rs:320-345` — datastore_search sends limit and offset; pagination and filters are portal-side.
- code — `crates/tn-ckan-client/src/client.rs:475-520` — dcat_page: paginated DCAT bulk export, 100 per page, capability gated, absent on transport.
- code — `crates/tn-ckan-client/src/models.rs:127-132` — metadata_modified parsed but documented as not a freshness signal.
- code — `crates/tn-html-crawl/src/interieur.rs:119-128` — Interior listing: 210 datasets, 10 rows per page, 21 pages; no filtering API.
- absence — `grep -rniE "if-none-match|if-modified-since|etag|IfNoneMatch" crates servers --include=*.rs` — 0 lines: no conditional request is implemented for any source.
- absence — `grep -rnE "dcat_page" crates servers --include=*.rs | grep -v "^crates/tn-ckan-client"` — 0 lines: the bulk-export method has no consumer outside the client crate.
- doc — `docs/06-runbooks/cache-refresh.md:29-50` — Documents DCAT as paginated, not a single-request dump, and /catalog.json as returning 500.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — TOOL-21 (sort, modified_since, facets) is an unstarted work item.
- code — `crates/tn-html-crawl/tests/environnement_live.rs:46-70` — Ignored live test recording that on 2026-08-17 all seven environment workbooks reported the same Last-Modified (a deploy stamp, not a revision date); it is the re-check trigger for refusing a file-metadata tool. The one place a source's validator behaviour is recorded.
- code — `crates/tn-http/src/client.rs:29-32` — DEFAULT_MAX_RESPONSE_BYTES is 32 MiB, the per-response ceiling referred to in the assessment.

**Assessment.**

Efficient extraction is as good as the portals allow for interactive reads (server-side filters and paging), but there is no freshness-aware or incremental behaviour, which matters mainly if a local representation is ever adopted (Q023). Without conditional requests every cache refresh re-downloads whole spreadsheets (up to 32 MiB per response). The DCAT path is built but unused, so the national catalogue cannot be enumerated efficiently by any tool. Support per portal is mostly unknown rather than known absent (the environment ministry's identical Last-Modified on all workbooks, measured 2026-08-17, is the exception and suggests that host's validator would not signal per-file change): CKAN 2.9/2.10/2.11 behind a web application firewall (REVERIFY section 5) and static file hosts may or may not send validators; nothing records it.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: before choosing any incremental design, run and record a probe per source for ETag/Last-Modified/Range support, `metadata_modified` filtering via `fq`, and DCAT paging; add the results to the register (Q022). If validators exist on the file hosts, add conditional revalidation to cache refresh as a low-risk saving. Alternatives: do nothing (acceptable while no snapshot exists) or expose `modified_since` as a search filter (TOOL-21). Trade-off: extra probe effort against portals that were unreachable from the audit network.

**Validation.** A RECON-style record per source of the probed headers and parameters with dates; if implemented, a test using a recorded portal double that asserts a 304 keeps the cached value and a changed validator replaces it.

**Related questions.** [Q026](#q026), [Q029](#q029), [Q032](#q032)

**GitHub work.**

- [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence — Investigation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

## 3.2 Ingestion and synchronization

<a id="q025"></a>

### Q025 — What ingestion lifecycle will each source follow: discovery, extraction, parsing, validation, normalization, reconciliation, publication, and refresh?

| Field | Value |
|---|---|
| Subcategory | 3.2 Ingestion and synchronization |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines a lifecycle; the stages exist as request-time code per source family, with no reconciliation, publication or scheduled refresh stage. Traced per family in code; the choice of which stages a snapshot design would need is an owner decision.

**Current state (fact).**

No ingestion lifecycle exists because nothing is ingested; each tool call runs a short pipeline, differently per family. **Discovery**: compiled-in portal profiles plus one `status_show` probe per CKAN portal at start, rechecked on a jittered timer (`registry.rs:66-118`); INS reads `GetStructure` once per cache life; the interior index is crawled page by page; the environment page is harvested for workbook links. **Extraction**: all through `tn-http` (allowlist, size cap, retry, rate limit). **Parsing**: CKAN JSON models, INS XML parsers that refuse DTDs, HTML selectors, `tn-tabular` for XLSX/XLS/CSV/PDF. **Validation** is structural only: INS parsers require the expected root element because the portal answers HTTP 200 for failures (`xml.rs:118-143`); zero listing rows is `ShapeChanged` (`interieur.rs:465-480`); fewer than seven workbooks aborts discovery (`environnement.rs:120-147`); pinned resource maps are checked against live columns on each call (`resource_map.rs:330-372`); every INS value must carry its attribution (`observations.rs:1150-1170`). **Normalisation**: strings cleaned, column types inferred; no cross-source units, periods or codes. **Reconciliation**: only the interior division join across four datasets, which reports disagreements (`divisions.rs:1-40`). **Publication**: the result envelope with source, `retrieved_at` and caveats (`envelope.rs:300-317`). **Refresh**: cache expiry only.

**Evidence.**

- code — `crates/tn-ckan-server/src/registry.rs:66-118` — Portal check cadence: five-minute recheck, 60 s timer tick, three consecutive failures mark a portal unavailable.
- code — `crates/tn-ins-client/src/xml.rs:118-143` — Validation of INS responses: expected root required, status other than Success is an error.
- code — `crates/tn-html-crawl/src/interieur.rs:465-480` — Zero rows on a listing page is ShapeChanged rather than an empty success.
- code — `crates/tn-html-crawl/src/environnement.rs:120-147` — Discovery fails below the expected seven workbooks, keeping the previous cache.
- code — `crates/tn-ckan-server/src/resource_map.rs:330-372` — Pinned resource columns are validated against the live column list; drift is a named verdict.
- code — `crates/tn-ins-client/src/observations.rs:1150-1170` — Observation without attribution is an error; value is never returned unattributed.
- code — `crates/tn-html-crawl/src/divisions.rs:1-40` — Module contract: the portal publishes the division hierarchy four times, the copies disagree, and every disagreement is enumerated rather than resolved; the only cross-dataset reconciliation.
- code — `crates/tn-mcp-common/src/envelope.rs:300-317` — Publication step: every result carries data, provenance, caveats and warnings.
- absence — `grep -rniE "cron|scheduler|tokio_cron|background (sync|ingest)|periodic(ally)? (sync|refresh)" --include=*.rs crates servers` — Only the substring 'cron' inside 'acronym' (environnement_server.rs:34,123): no scheduled ingestion.

**Assessment.**

The pipeline is coherent per family and fails loudly on structural change, which is the right bias for this domain (CONTRIBUTING.md:52-55 says zero scraper results and partial crawls must never read as success). Weaknesses: the stages are not written down as a contract, so what 'validated' means differs by source (the interior server emits no drift signal, see Q028); reconciliation and normalisation across sources are absent by design, and the data model section of the architecture notes explicitly that no shared content schema exists. If a snapshot design is ever chosen (Q023), none of the stage boundaries (extraction versus parse versus publish) exist as separable units today.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: document the per-source lifecycle as a table (stage, code location, failure behaviour, evidence) in the register or ARCHITECTURE.md and keep it current via the conformance suite; do not build a staged ingestion pipeline unless Q023 selects snapshots. Alternative: introduce a `SourceAdapter` pipeline abstraction now (Q030); trade-off is refactoring risk with no behaviour change.

**Validation.** Reviewer walks one tool per family against the lifecycle table; a test per family proves the failure behaviour column (shape change yields a typed error, not an empty result).

**Related questions.** [Q022](#q022), [Q023](#q023), [Q028](#q028), [Q030](#q030)

**GitHub work.**

- [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q026"></a>

### Q026 — How will full loads, incremental updates, late-arriving records, deletions, corrections, and historical backfills be handled?

| Field | Value |
|---|---|
| Subcategory | 3.2 Ingestion and synchronization |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No local representation exists, so full/incremental loads, deletions, corrections and backfills have no mechanism, and no document decides how they would be handled; absence verified by search. Source changes are reflected only by cache expiry. Whether any is needed depends on the owner decision in Q023.

**Current state (fact).**

There are no loads, no merge logic and no backfill. Behaviour is determined by the read path: a source change (late record, correction, deletion) appears as soon as the next un-cached read, and is hidden inside a cache for up to the freshness window. Windows: parsed spreadsheets 24 h (plus 24 h stale grace after a failed refresh), INS catalogue 24 h (plus 12 h), interior and environment lists 12 h (plus 12 h) (`policy.rs:146-199`). CKAN catalogue and DataStore rows are read live each time, so deletions and corrections show at once. A resource that is deleted upstream is therefore still served from cache if parsed within 24 h; a past-grace entry is a miss (`policy.rs:2-24`). Historical backfill is whatever the portal returns: INS observations carry a period range, and the code does not store prior versions. A cache hit inside the freshness window is stamped as retrieved now with no age caveat (`stale_age()` is `None` for fresh entries) (`entry.rs:40-55`), so a caller cannot tell a 23-hour-old parse from a fresh download. Paging a listing re-reads the portal each page, with no snapshot between pages (#93).

**Evidence.**

- absence — `grep -rniE "tombstone|backfill|late.arriv|incremental" crates servers --include=*.rs` — Only a comment in portal_characterisation.rs about feeding results incrementally: no load, deletion or backfill logic.
- absence — `grep -rniE "sqlite|rusqlite|sqlx|postgres|duckdb|tantivy|rocksdb|redb|sled|lmdb|diesel" --include=Cargo.toml --include=*.rs crates servers Cargo.toml` — No store in which loads or deletions could be applied.
- code — `crates/tn-cache/src/policy.rs:146-199` — TTL plus stale-grace presets are the only mechanism by which source changes become visible.
- code — `crates/tn-cache/src/entry.rs:40-55` — stale_age() is None for Fresh entries, so a fresh cache hit carries no age.
- code — `crates/tn-ckan-server/src/rows.rs:419-431` — Parsed-file cache key is tabular-{resource_id}: a replaced file under the same id is not seen until expiry.
- doc — `docs/06-runbooks/cache-refresh.md:10-27` — Documents which surfaces are cached and that INS observations are always live.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item: each page of a listing re-reads the portal and nothing holds a snapshot.

**Assessment.**

For an on-demand product this is mostly acceptable, but two things matter. (1) Silent age: the cached-but-fresh reply is stamped as just retrieved, which misstates provenance when a correction was published within the window (review finding, CONFIRMED; related to CONTRIBUTING.md:55 'stale observation data must never be served as current'). (2) Consistency across pages: a multi-page read mixes states of the source if it changes between pages. If a snapshot mode is adopted later, deletions, corrections and late arrivals would require an explicit policy (tombstones, versioning, as-of dates), none of which is designed.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) fix the fresh-hit provenance so the envelope shows the cache age whenever it is above a small threshold (see bug gap); (b) state in the retrieval-mode decision (Q023) that corrections and deletions are visible within the longest freshness window per source; (c) only if snapshots are chosen, design as-of dates and tombstones then. Alternative: shorten TTLs; trade-off is more portal load on sources already known to be rate-sensitive.

**Validation.** A conformance test that fetches twice through a cache and asserts the second envelope exposes the cache age; owner sign-off on the documented visibility window per source.

**Related questions.** [Q023](#q023), [Q027](#q027), [Q029](#q029)

**GitHub work.**

- [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export — Decision P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q027"></a>

### Q027 — How will ingestion be made repeatable and idempotent so that retries or repeated imports do not create duplicate or inconsistent records?

| Field | Value |
|---|---|
| Subcategory | 3.2 Ingestion and synchronization |
| Decision status | `DECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The read-only rule is a stated hard rule (CONTRIBUTING.md) and idempotence of the read path is covered by passing tests (no write code, single-flight refresh, atomic cache writes). Because there is no ingestion, repeated imports cannot create records; the remaining risk is cache-key precision, noted as a gap.

**Current state (fact).**

The question's premise (imports that could duplicate records) does not apply: the system never writes to a store of records, and `CONTRIBUTING.md` records the rule 'No write operations. Not to any portal, ever' (`CONTRIBUTING.md:28-30`). A conformance test scans the code for any write verb or GET-with-side-effect path and passes in the baseline run (`read_only.rs::no_code_in_this_family_can_write_to_a_portal`). Retries are safe by construction: `tn-http` retries GETs and the INS POST, documented as a read verb (`client.rs:322-340`). Concurrent identical refreshes collapse to one upstream call, tested by `concurrent_misses_collapse_into_one_upstream_refresh` and `concurrent_failures_collapse_into_one_upstream_attempt`; disk cache writes stage, sync and rename, tested by `concurrent_writes_of_one_key_neither_fail_nor_leave_staging_files`, and one process owns a cache directory by operating-system lock (`state-and-cache-policy.md:32-60`). Cache keys are deterministic: `tabular-{resource_id}` (and a hashed sheet name) (`rows.rs:419-431`); the key contains neither the portal nor the file URL, while the URL comes from an uncached `resource_show` before the lookup, so a resource whose download URL changes keeps serving the old parse until expiry (inference from the code order). `fan-out` tools that issue many uncached requests per call have no single-flight (review [CR-018](code-review.md#cr-018)).

**Evidence.**

- doc — `CONTRIBUTING.md:28-30` — Hard rule: no write operations to any portal.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` — Passed in test_all.log: no code in the family can write to a portal.
- test — `crates/tn-cache/tests/cache.rs::concurrent_misses_collapse_into_one_upstream_refresh` — Passed: eight concurrent misses produce one upstream refresh.
- test — `crates/tn-cache/tests/cache.rs::concurrent_failures_collapse_into_one_upstream_attempt` — Passed: concurrent failures collapse into one upstream attempt.
- test — `crates/tn-cache/tests/disk.rs::concurrent_writes_of_one_key_neither_fail_nor_leave_staging_files` — Passed: concurrent disk writes of one key leave no partial state.
- code — `crates/tn-http/src/client.rs:322-340` — POST is documented as a read verb on INS, so retrying it is safe; do not use for non-idempotent calls.
- code — `crates/tn-ckan-server/src/rows.rs:387-431` — resource_show is fetched uncached, then the cache key is built from resource id and sheet only.
- doc — `docs/05-architecture/state-and-cache-policy.md:32-60` — One owner per cache directory enforced by OS lock; staged, synced, renamed writes.

**Assessment.**

Repeatability is strong for the read path. The one concrete weakness is the file cache key: it omits portal and download URL (and any validator such as `metadata_modified`), so identity of the cached object is not tied to the object actually fetched. Practical impact is limited (UUIDs are unique and the window is 24 h), so it is low severity. Fan-out tools multiply load on identical concurrent calls ([CR-018](code-review.md#cr-018)), a robustness not an idempotency problem. Not tested: behaviour on the INS retry of a half-received POST body beyond the shared client tests (not established).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: include the download URL (or a hash of it) and the portal id in the parsed-file cache key so a changed URL is a miss. No further change proposed for idempotency: nothing is imported. If snapshots are ever adopted (Q023), require idempotent keys (source id plus content hash) in that design.

**Validation.** Unit test: two reads of one resource id whose `resource_show` URL differs between calls produce two downloads; the existing concurrency and read-only tests keep passing.

**Related questions.** [Q023](#q023), [Q026](#q026), [Q029](#q029)

**GitHub work.**

- [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version — Engineering P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)

---

<a id="q028"></a>

### Q028 — How will source schema changes, endpoint changes, format changes, unavailable files, and undocumented source behavior be detected and handled?

| Field | Value |
|---|---|
| Subcategory | 3.2 Ingestion and synchronization |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** CONTRIBUTING.md states the rule that scraper zero-results and partial crawls must fail loudly, so the policy is decided; the mechanisms cover most but not all sources (interior emits no drift signal; two drift signal kinds are never emitted), hence partial, traced in code.

**Current state (fact).**

Detection is request-time and structural, plus one weekly live suite. **Policy**: zero scraper results and partial crawls must never read as success (`CONTRIBUTING.md:47-56`). **CKAN**: capabilities are read once per connection; extension fingerprints are compared with a baseline file across restarts and a `CkanCapabilitiesChanged` drift signal is emitted (`runtime.rs:140-200`, `drift.rs:46-100`); pinned resource columns are checked on every call and a drifted column is reported by name (`resource_map.rs:330-372`, `places.rs:518-540`); a weekly workflow runs live suites against the pinned maps and opens an issue (`portal-drift.yml:1-37`). **INS**: a response without the expected root or with a non-Success status is an error, DTDs are refused (`xml.rs:118-143`). **Environment**: fewer than seven workbooks fails discovery, keeps the last cache and emits a `SelectorMatchedNothing` drift signal (`environnement_server.rs:610-640`). **Interior**: markup change yields `ShapeChanged` errors (`interieur.rs:465-480`) but the server emits no drift signal or incomplete-refresh record (no `DriftSignal` in `interieur_server.rs`). Two signal kinds, `MappedResourceMissing` and `DatastoreDeactivated`, exist but nothing in non-test code emits them. Undocumented behaviour has occurred and was found by hand: on 2026-12-11 every INS operation answered `IncorrectRequest` from the dev network, and `catalog.data.gov.tn` returned HTTP 500 block pages for some `fq` strings (`REVERIFY-2026-12-11.md:78-101`, :139-160). A CKAN response with a null in a non-optional field fails the whole parse (review [CR-078](code-review.md#cr-078)). Transport has been unreachable since 2026-10-12 (#66).

**Evidence.**

- doc — `CONTRIBUTING.md:47-56` — Failure modes the project cares about: partial crawl, zero scraper results, stale observation data.
- code — `crates/tn-ckan-server/src/runtime.rs:140-200` — Capability drift baseline compared across runs; emitted as a drift signal.
- code — `crates/tn-observability/src/drift.rs:46-100` — DriftSignal kinds: capabilities changed, mapped resource missing, datastore deactivated, selector matched nothing.
- code — `crates/tn-ckan-server/src/resource_map.rs:330-372` — Live column validation of pinned resources; drifted field named with the likely replacement.
- code — `crates/tn-html-crawl/src/environnement_server.rs:610-640` — Selector-matched-nothing drift signal and an incomplete-refresh record on the environment server.
- code — `crates/tn-ins-client/src/xml.rs:118-143` — INS: expected root required and non-Success status rejected because the portal returns HTTP 200 for failures.
- test — `crates/tn-html-crawl/src/harvest.rs::a_markup_change_is_an_error_not_an_empty_list` — Passed: a changed page is an error rather than an empty list.
- test — `crates/tn-html-crawl/src/harvest.rs::a_short_harvest_also_fails_rather_than_quietly_shrinking` — Passed: a harvest below the expected count fails.
- test — `crates/tn-ins-client/src/server.rs::a_dtd_is_reported_as_an_upstream_problem_and_not_retried` — Passed: DTD in INS response is an upstream error, not retried.
- absence — `grep -n "DriftSignal" crates/tn-html-crawl/src/interieur_server.rs` — 0 lines: the interior server emits no drift signal.
- absence — `grep -rnE "MappedResourceMissing|DatastoreDeactivated" crates servers --include=*.rs | grep -v "crates/tn-observability" | grep -v "health.rs"` — 0 lines: two drift signal kinds are never emitted from production code (health.rs only constructs one in a test).
- doc — `docs/07-reference/REVERIFY-2026-12-11.md:78-101` — INS answered IncorrectRequest for every operation from the dev network on 2026-12-11; unresolved.
- issue — [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) — Open item: GitHub Actions runs no jobs (billing refusal), so the weekly drift and characterisation runs cannot currently execute.

**Assessment.**

Strengths: loud failure on structural change, tested at the parser level, plus a weekly live check. Gaps: (1) detection is uneven: the interior server fails per request but never signals, and two declared signal kinds are dead code, so health output can show zero drift when pinned resources vanish (inference from the absence); (2) the drift workflow depends on GitHub Actions, which #93 reports runs no jobs, and a transport check cannot run while the portal is unreachable (#66); (3) undocumented behaviours (INS network-dependent refusal, a web application firewall rejecting some CKAN queries) were found by manual probing, not detected by code, and the client has no specific handling for the WAF block page beyond treating it as an upstream error (not established beyond the documented record). (4) Deserialisation is strict: one null in a non-optional field fails the entire response ([CR-078](code-review.md#cr-078)).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: make drift detection uniform: emit a signal from the interior server on `ShapeChanged` and incomplete refresh; either emit `MappedResourceMissing` and `DatastoreDeactivated` where the resource map and DataStore checks already compute them or remove the variants; make CKAN model fields tolerant of nulls; add a recognised-block-page error for the national catalogue firewall. Keep the weekly live suite and add a documented manual fallback while Actions is blocked (#93). Alternative: rely on request-time errors alone; trade-off is that silent shrinkage goes undetected between calls.

**Validation.** Offline tests per adapter: a fixture with changed markup or schema produces a typed error and a drift signal visible in the health report; a test asserting every DriftSignal variant has a non-test emitter; the weekly live run results referenced in REVERIFY records.

**Related questions.** [Q025](#q025), [Q029](#q029), [Q031](#q031), [Q032](#q032)

**GitHub work.**

- [#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205) Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#263](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/263) Monthly INS observations verified end to end with a recorded fixture and month-aware borders — Validation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#264](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/264) Hand-typed statistics in tool text and caveats are bound to dated measurements or removed — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#276](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/276) CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#277](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/277) Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour — Validation P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#281](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/281) Long-running CKAN clients refresh detected portal capabilities instead of keeping the connect-time list — Engineering P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#288](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/288) Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate — Validation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)
- [#292](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/292) Interior delegation tables keep their governorate column when the portal uses row-spanned cells — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#293](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/293) Interior soft-404 check no longer misfires on pages mentioning /pages/ and refused pages are not cached — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#294](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/294) Environment workbook discovery lists only parseable formats and the header-uncertainty doc matches behaviour — Bug P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#295](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/295) Division join refuses an extra row such as a totals line instead of adding a 25th governorate — Investigation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#296](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/296) Offline tests cover the interior crawler's Arabic fallback failure, rowspan tables and Arabic generic search — Validation P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q029"></a>

### Q029 — How will synchronization schedules and refresh policies account for the different update frequencies and reliability characteristics of government sources?

| Field | Value |
|---|---|
| Subcategory | 3.2 Ingestion and synchronization |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** There are no synchronisation schedules; refresh policy is a small set of fixed TTLs not derived from measured source cadence, and no document decides per-source cadence policy (COMPATIBILITY.md only decides not to offer TTL overrides for now). Reliability handling (retry, rate, health recheck, stale grace) exists and was traced; actual source cadences need external measurement.

**Current state (fact).**

Nothing is synchronised, so the question reduces to refresh policy and reliability handling. **Freshness**: four TTL presets apply by cache kind, not by source cadence: parsed files 24 h + 24 h grace, INS catalogue 24 h + 12 h, crawl index 12 h + 12 h (`policy.rs:146-199`); CKAN catalogue, DataStore rows and INS observations are read live. A stale entry is served only after a refresh has failed, and past TTL plus grace the cache reports a miss (`policy.rs:1-25`); CONTRIBUTING.md:55 states stale observation data must never be served as current. Known source cadence is almost unrecorded: the agridata profile notes climate stations update hourly (`profile.rs:205-270`); no cadence field exists in code. **Reliability**: per-host retry budgets (default five attempts, eight for registre) and per-host rate profiles with named evidence (`retry.rs:30-75`, `rate.rs:159-275`); a portal marked unavailable after three consecutive failures and rechecked every five minutes, with calls waiting at most 10 s for a first check (`registry.rs:66-118`); the server answers `tools/list` before any portal answers (`first_response_does_not_wait_for_the_portal_probe`, passed). A weekly live drift run exists but depends on GitHub Actions (#93). Portal reliability facts are recorded in PORTAL-MATRIX (three flaky portals; transport dark since 2026-10-12).

**Evidence.**

- code — `crates/tn-cache/src/policy.rs:146-199` — Fixed TTL and stale-grace presets by cache kind.
- code — `crates/tn-cache/src/policy.rs:1-25` — Stale grace is measured from the end of the TTL; past it the cache misses rather than serving old statistics.
- code — `crates/tn-http/src/retry.rs:30-75` — Default five attempts with backoff; registre has its own measured budget.
- code — `crates/tn-http/src/rate.rs:159-275` — Per-host rate profiles, each carrying evidence.
- code — `crates/tn-ckan-server/src/registry.rs:66-118` — Portal health: recheck every five minutes, three failures mark a portal stopped, bounded waits for checks.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` — Passed: the real binary answers before any (blackholed) portal answers.
- test — `crates/tn-cache/tests/cache.rs::a_stale_but_complete_value_is_served_when_a_refresh_fails` — Passed: stale-but-complete value served only when the refresh fails.
- doc — `CONTRIBUTING.md:47-56` — Stale observation data must never be served as current; partial crawls and zero results are failures.
- doc — `docs/04-ops-reference/PORTAL-MATRIX.md:14-25` — Per-portal reliability notes and last-probe reachability.
- absence — `grep -rniE "update_frequency|accrual|periodicity|update_freq|\bcadence\b" crates servers --include=*.rs` — 0 lines: no source cadence is modelled in code.
- doc — `docs/01-program/COMPATIBILITY.md:327-337` — Recorded decision: per-portal _RPS and _CACHE_TTL_SECS overrides 'Not offered for now' (reversible); its stated reason that 'Only tn-ins-mcp caches across calls' is inaccurate against the parsed-file and crawl-index caches in code.

**Assessment.**

The fixed TTLs are a reasonable low-risk choice for an on-demand tool and the reliability handling is evidence-based, but they are not tuned to source cadence: files that change hourly (agridata climate rows are DataStore, read live) and files that change yearly share one 24 h window, and unmeasured cadence means nothing shows whether 24 h is right. The project has recorded a decision not to offer per-portal TTL or rate overrides 'for now' (COMPATIBILITY.md:331-332, echoed in retry.rs), but that decision is about configurability, not about tying TTLs to source cadence, and its rationale ('Only `tn-ins-mcp` caches across calls') is inaccurate: the CKAN, interior and environment servers also hold in-process caches across calls (policy.rs presets, rows.rs:1101-1112). Latency risk on degraded portals: a stale value is used only after the whole retry window fails (review [CR-014](code-review.md#cr-014), CONFIRMED), so degraded sources slow every post-TTL read. A fresh hit is not age-labelled ([#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159)). Reachability from outside Tunisia is itself a reliability factor that this audit could not test (transport TLS reset since 2026-10-12, INS 403 on 2026-12-11).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: measure cadence per source ([#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200)), then record a per-source freshness class (for example live, hours, days, static) in the register and map each to a TTL; serve stale immediately and refresh in the background for sources known to be slow (trade-off: more complexity in cache refresh and a need to label age). Alternatives: keep the three fixed presets and document why; or add configurable TTLs, which the project has so far rejected. Fix fresh-hit age labelling first.

**Validation.** Measured cadence table per source; a test that each cache preset used by a source matches its recorded class; a degraded-portal test showing the time to answer with a stale entry and the age caveat.

**Related questions.** [Q023](#q023), [Q024](#q024), [Q026](#q026), [Q028](#q028)

**GitHub work.**

- [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence — Investigation P2 — milestone [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6)
- [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 3.3 Source-specific adapters

<a id="q030"></a>

### Q030 — What responsibilities belong in source-specific connectors or adapters, and what behavior must remain common in the ingestion and query layers?

| Field | Value |
|---|---|
| Subcategory | 3.3 Source-specific adapters |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** CONTRIBUTING.md and ARCHITECTURE.md state the split (shared crate for stable cross-portal rules, quirks out of shared crates, portal variation as looked-up values). The split is implemented but not as an adapter contract: there is no adapter abstraction and some portal knowledge sits in shared crates; traced in code.

**Current state (fact).**

Responsibilities are divided by crate, not by an adapter interface. **Common** (the 'identical in all eight binaries' table, `ARCHITECTURE.md:27-39`): one HTTP client with allowlist, pinned TLS, per-host rate and retry (`tn-http`); sanitising and validation (`tn-mcp-security`); the result envelope, caveat vocabulary, error taxonomy, windows and dispatch (`tn-mcp-common`); caches (`tn-cache`); spreadsheet and PDF parsing (`tn-tabular`); drift and metrics (`tn-observability`); transport (`tn-mcp-remote`). **Source-specific**: the CKAN Action API client (`tn-ckan-client`) and CKAN server with portal profiles, resource maps and domain tools (`tn-ckan-server`: `agri.rs`, `climate.rs`, `places.rs`, `taxi.rs`); the INS POX client and server (`tn-ins-client`); the HTML crawlers and division join (`tn-html-crawl`) (`ARCHITECTURE.md:41-57`, :74-77). Rules: 'Prefer a shared crate over copied code' and 'Portal quirks do not go in shared crates unless the spec proves they are permanent' (`CONTRIBUTING.md:38-40`). The only trait named `Connector` is a test seam for opening a CKAN connection (`registry.rs:179-193`); there is no source adapter trait (search: one match, that trait). Shared crates do hold portal knowledge by design: `tn-http` carries per-host rate, retry and TLS tables and the host allowlists (`rate.rs:159-275`, `allowlist.rs:65-89`); `tn-mcp-common` carries a 24-entry governorate table. ARCHITECTURE.md:43 says everything portal-specific is 'a value looked up by host or by `PortalId`, never a branch copied into a server', but the CKAN server holds a per-portal tool table (`server.rs:236-246`) and a hostname-to-portal match (`catalog.rs:1025-1030`).

**Evidence.**

- doc — `CONTRIBUTING.md:38-40` — Hard rules: prefer shared crates; portal quirks stay out of shared crates unless permanent.
- doc — `docs/01-program/ARCHITECTURE.md:27-39` — Invariants identical in every binary and where each lives.
- doc — `docs/01-program/ARCHITECTURE.md:41-57` — What varies by portal: protocol, profile, rate and retry budgets, TLS profile, pinned maps.
- doc — `docs/01-program/ARCHITECTURE.md:74-77` — Layer C is deliberately not uniform: INS and environment tools live in their own client crates.
- code — `crates/tn-http/src/rate.rs:159-275` — Per-host rate profiles live in the shared HTTP crate.
- code — `crates/tn-http/src/allowlist.rs:65-89` — Portal and resource hosts are enumerated in the shared HTTP crate.
- code — `crates/tn-ckan-server/src/registry.rs:179-193` — The only Connector trait is a test seam for opening a CKAN connection.
- absence — `grep -rniE "trait [A-Za-z]*(Source|Adapter|Connector|Provider)\b" crates servers --include=*.rs` — 1 match, registry.rs:181 `Connector`: no source adapter trait exists.
- code — `crates/tn-ckan-server/src/places.rs:518-540` — Domain tools validate pinned resources, filter and sort in server code over rows fetched by the shared client.
- code — `crates/tn-ckan-server/src/server.rs:236-246` — PORTAL_TOOLS: nine domain tools hard-wired to specific portals, a per-portal branch in the server despite ARCHITECTURE.md:43.
- code — `crates/tn-ckan-server/src/catalog.rs:1025-1030` — Hostname-to-PortalId match in server code: another place a new CKAN portal must be added beyond its profile.

**Assessment.**

The split is sound in intent and mostly enforced by crate boundaries and conformance guards, which is more discipline than most projects of this size. Weaknesses: (1) with no adapter interface, 'what an adapter must provide' is implicit, so INS, interior and environment each re-implement discovery, paging, caching glue and failure mapping (several review findings concern divergence, for example drift signals, offset-past-end behaviour, and unsanitised URLs on the environment server); (2) per-host policy in the shared HTTP crate makes adding a source a change to a shared crate, which CONTRIBUTING.md:40 discourages though ARCHITECTURE.md:41-57 permits for values looked up by host; (3) ARCHITECTURE.md overstates how uniform the layering is. Inference: a thin adapter contract would reduce divergence without needing a plugin system, which the project explicitly does not want (no dynamic registration).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write the adapter contract as a short document and conformance checks rather than a runtime plugin interface: each source family provides discovery, fetch, parse, shape validation, cache keys with provenance, drift signal, capability/limit descriptor (Q032) and failure mapping; common layers own transport, caps, retry/rate, sanitising, envelope, windows and error kinds. Alternative: introduce a Rust trait now; trade-off is refactoring four server crates for no user-visible gain. Correct ARCHITECTURE.md statements that no longer hold.

**Validation.** A conformance test that every server family exposes the contract items (drift signal, limits descriptor, provenance) and review that ARCHITECTURE.md statements are each backed by a named check.

**Related questions.** [Q022](#q022), [Q025](#q025), [Q028](#q028), [Q031](#q031), [Q032](#q032)

**GitHub work.**

- [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q031"></a>

### Q031 — How will source-specific quirks be isolated so that one provider's structure or failure behavior does not leak into unrelated datasets or tools?

| Field | Value |
|---|---|
| Subcategory | 3.3 Source-specific adapters |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Isolation of portal quirks is a stated principle (CONTRIBUTING.md, ARCHITECTURE.md). It is implemented through per-portal state, per-host policy and separate binaries, but docs promise a sibling-portal fallback that the code only suggests, and the deep search hides failed portals; verified by code reading and passing registry tests.

**Current state (fact).**

Mechanisms: (1) **Per-portal state**: each CKAN portal has its own client, health status and capabilities; one portal's failure marks only that portal unavailable and the others keep serving (`registry.rs:66-110`); startup does not wait for any portal (`first_response_does_not_wait_for_the_portal_probe`, passed). (2) **Per-host policy**: separate rate, retry and TLS profiles keyed by host (`rate.rs:159-275`, `retry.rs:30-75`). (3) **Process separation**: INS, interior and environment run as separate binaries from the CKAN family; the bundle process serves only the four CKAN portals (`ARCHITECTURE.md:58-77`). (4) **Quirk modules**: climate, places, taxi and agri logic sits in dedicated modules of `tn-ckan-server`, with pinned resource maps validated per call (`resource_map.rs:330-372`). (5) A failing portal's error names alternatives: it points to the national catalogue, which harvests the sector portals, or to the portals still reachable (test `a_down_portal_points_at_the_harvester_that_has_a_copy`) (`registry.rs:1017-1040`). **Leaks and gaps**: README.md and ARCHITECTURE.md say the bundle 'can often answer from a sibling' when a portal is down (`README.md:236-238`, `ARCHITECTURE.md:82-85`); the code only suggests another portal in the error, it does not retry elsewhere itself (the sentence is true only in the sense that a caller can follow the suggestion within the same server). The generic `search` tool queries all portals concurrently and, when one fails or times out, only logs it: the result contract has no field naming the missing portal, and if all fail the answer is an empty list (`server.rs:1148-1175`). Crawl servers' failure behaviour differs (the interior server emits no drift signal). The parsed-file cache key does not include the portal ([#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153)).

**Evidence.**

- code — `crates/tn-ckan-server/src/registry.rs:66-110` — Per-portal health and recheck constants; independent portal slots.
- code — `crates/tn-ckan-server/src/registry.rs:1017-1040` — Down portal produces an error suggesting the harvesting catalogue or reachable portals; no automatic retry elsewhere.
- test — `crates/tn-ckan-server/src/registry.rs::a_down_portal_points_at_the_harvester_that_has_a_copy` — Passed: the failure suggests the national catalogue when it is up.
- test — `servers/tn-opendata-mcp/tests/first_response.rs::first_response_does_not_wait_for_the_portal_probe` — Passed: startup is not blocked by unreachable portals.
- code — `crates/tn-ckan-server/src/server.rs:1148-1175` — Deep search proceeds without failed portals and only logs which one was skipped.
- code — `crates/tn-http/src/rate.rs:159-275` — Quirks per host kept in value tables rather than branches in servers.
- doc — `README.md:236-238` — Claims the bundled server can often answer from a sibling when a portal is down.
- doc — `docs/01-program/ARCHITECTURE.md:82-85` — Says the one-process bundle is what lets it answer from a sibling when one portal is down.
- doc — `CONTRIBUTING.md:38-40` — Rule: portal quirks do not go in shared crates unless permanent.

**Assessment.**

Failure isolation across portals is good for health, startup and per-host budgets. Weaknesses: (1) the README and ARCHITECTURE wording ('can often answer from a sibling') is ambiguous: no automatic fallback exists, only a suggestion in the error that a caller may follow, so a reader can infer behaviour the code does not perform; (2) the generic `search` hides a missing portal from the caller, so an empty list can mean 'all portals failed' (a silent-omission risk against the partial-results rule in CONTRIBUTING.md:52); (3) quirks are isolated by crate but not by contract, so behaviour for the same condition differs by family (drift signals, offset past end returns an empty page with no error on interior and CKAN rows, per review findings). The transport portal's outage affects only transport-dependent tools.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (a) correct README.md and ARCHITECTURE.md to say the server suggests rather than performs a fallback, or implement an explicit, labelled fallback to the harvesting catalogue (trade-off: the harvested copy may lag the source and must be caveated); (b) return the list of skipped portals from `search` (extend the result contract or add a caveat) and an error when all portals fail; (c) cover cross-family consistency through the adapter contract (Q030).

**Validation.** Offline test with doubles: when one of four portals fails, the `search` result names it; when all fail, the result is an error not an empty list; a doc check that README and ARCHITECTURE statements about fallback match test-verified behaviour.

**Related questions.** [Q023](#q023), [Q028](#q028), [Q030](#q030), [Q032](#q032)

**GitHub work.**

- [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#257](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/257) title_ar and notes_ar are no longer presented as Arabic when portals fill them with French — Engineering P3 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q032"></a>

### Q032 — How will source adapters expose capabilities and limitations, such as supported filters, pagination rules, maximum result sizes, and update metadata, to the rest of the system?

| Field | Value |
|---|---|
| Subcategory | 3.3 Source-specific adapters |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Capabilities and limits are exposed to callers in several ways (list_portals report, tool schema bounds, caveats), but not through one typed descriptor, and no document decides what an adapter must expose; verified in code and in the golden schema record.

**Current state (fact).**

There is no shared capability type; exposure is by channel. (1) **CKAN `list_portals`**: per portal, reachability, last check time, CKAN version, DataStore installed, measured DataStore coverage with a sentence, plaintext flag, bulk-export availability, dataset count with measurement date and notes (`server.rs:48-118`). (2) **Tool input schemas**: row windows are declared per tool (`Window::new(default, max)`, for example interior search 25 default and 200 max, INS points 500 and 1000) and appear in the advertised JSON schema as default, minimum and maximum, which the committed golden record pins (`the_tool_schemas_match_the_golden_record`, passed; `interieur_server.rs:82`, `window.rs:1-60`). (3) **Caveats in results**: partial coverage, stale, plaintext and map-validated-at ride the result envelope (`envelope.rs:300-317`). (4) **INS**: `describe_ins_cube` lists dimensions; interior search returns every filter value the catalogue uses. (5) **Update metadata**: CKAN `metadata_modified` is parsed but not exposed as freshness; no source exposes update cadence; INS observations carry an attribution line with an update timestamp. Size limits not tied to a window (response byte budget, download caps) are not described to callers. The capability record the CKAN registry builds (`Capabilities`) is CKAN-only; INS, interior and environment have no equivalent and nothing tells a caller, for example, that the interior server's generic `search` matches the French listing only although its schema invites Arabic queries (`interieur_server.rs:326-331`, :629-631).

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:48-118` — PortalReport: reachability, version, DataStore, coverage, plaintext, bulk export, counts with dates, notes.
- code — `crates/tn-mcp-common/src/window.rs:1-60` — Window(default, max) is the shared mechanism for row limits.
- code — `crates/tn-html-crawl/src/interieur_server.rs:82` — Interior search window 25 default, 200 max.
- code — `crates/tn-ins-client/src/server.rs:183` — INS search window 10 default, 50 max (POINTS 500/1000 at :273).
- test — `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` — Passed: advertised schemas, including limit bounds, equal the committed golden record.
- code — `crates/tn-mcp-common/src/envelope.rs:300-317` — Caveats and warnings carry source-specific limitations in every result.
- code — `crates/tn-ckan-client/src/models.rs:127-132` — Update metadata exists in raw form (metadata_modified) but is documented as not a freshness signal.
- absence — `grep -rniE "trait [A-Za-z]*(Source|Adapter|Connector|Provider)\b" crates servers --include=*.rs` — 1 match (test seam): no common capability or adapter interface.
- code — `crates/tn-html-crawl/src/interieur_server.rs:326-331` — Generic search argument documented as French or Arabic title words.
- code — `crates/tn-html-crawl/src/interieur_server.rs:629-631` — catalogue() used by the generic search reads the French listing only, so an Arabic query finds nothing and no caveat says why.
- code — `crates/tn-html-crawl/src/environnement_server.rs:554-583` — fetch reads with limit and offset None (default window 50 of READ_ROWS at :100) and renders the rows without total or next-offset information.

**Assessment.**

What a model needs most (limits and defaults) is exposed reliably through schemas that a test pins; CKAN capability detail is thorough. Gaps: capability and limit information is not uniform across source families, supported filters and paging rules differ per tool and are discoverable only by reading each schema or description, update metadata is not exposed anywhere uniformly, and other limits (response byte budget, file size caps, the environment `fetch` applies its 50-row default window without passing on a paging signal (environnement_server.rs:100 and :554-583)) are not surfaced. Because the descriptor is not typed, nothing prevents a new adapter from omitting it. Inference: one small typed record per source (filters, paging, max window, freshness class, known limits) would feed `list_portals`-style tools, the register (Q022) and the conformance suite from one place.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define a `SourceDescriptor` value per source family (filters supported, paging style, max window, response caps, update metadata availability and cadence class, plaintext, known limitations with dated evidence) published by each adapter and returned by a uniform capabilities tool or embedded in existing discovery tools; generate the register and the golden record check from it. Alternative: keep per-channel exposure and document it; trade-off is continued inconsistency across families. Depends on the adapter contract (Q030) and cadence measurement (Q024).

**Validation.** A conformance test that every server exposes a descriptor with all fields (or 'not established'); descriptor values cross-checked against the window constants and the golden schemas.

**Related questions.** [Q022](#q022), [Q024](#q024), [Q030](#q030), [Q031](#q031)

**GitHub work.**

- [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q021](#q021) |
| [#197](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/197) Machine-checked source register: owner, access method, format, cadence, limits, last verification | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q022](#q022) |
| [#135](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export | Decision | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q023](#q023), [Q026](#q026) |
| [#200](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/200) Survey per source the validators, range and modified-since support and observed update cadence | Investigation | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q024](#q024), [Q029](#q029) |
| [#206](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/206) Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table | Documentation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q025](#q025), [Q030](#q030), [Q032](#q032) |
| [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q026](#q026), [Q029](#q029) |
| [#153](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/153) Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version | Engineering | P2 | [Measured performance and efficient upstream use](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/6) | [Q027](#q027) |
| [#205](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/205) Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#263](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/263) Monthly INS observations verified end to end with a recorded fixture and month-aware borders | Validation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#264](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/264) Hand-typed statistics in tool text and caveats are bound to dated measurements or removed | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#276](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/276) CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q028](#q028) |
| [#277](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/277) Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour | Validation | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q028](#q028) |
| [#281](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/281) Long-running CKAN clients refresh detected portal capabilities instead of keeping the connect-time list | Engineering | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#288](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/288) Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate | Validation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q028](#q028) |
| [#292](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/292) Interior delegation tables keep their governorate column when the portal uses row-spanned cells | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#293](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/293) Interior soft-404 check no longer misfires on pages mentioning /pages/ and refused pages are not cached | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#294](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/294) Environment workbook discovery lists only parseable formats and the header-uncertainty doc matches behaviour | Bug | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#295](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/295) Division join refuses an extra row such as a totals line instead of adding a 25th governorate | Investigation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#296](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/296) Offline tests cover the interior crawler's Arabic fallback failure, rowspan tables and Arabic generic search | Validation | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q028](#q028) |
| [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q031](#q031) |
| [#156](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/156) Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected | Documentation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q031](#q031) |
| [#257](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/257) title_ar and notes_ar are no longer presented as Arabic when portals fill them with French | Engineering | P3 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q031](#q031) |
