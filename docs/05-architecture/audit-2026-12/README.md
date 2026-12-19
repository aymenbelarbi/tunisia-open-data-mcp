# Architecture audit, December 2026

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

An evidence-based audit of the Tunisian open government data MCP servers in this repository: what exists, how it is built, what is decided and what is not, and what should change. Repository `aymenbelarbi/tn-gov-data-mcp`, commit `ce34489844a60e6f81ae974727da98f8d1a5994b`. The snapshot was taken on 2026-12-11 and the audit ran until 2026-12-13.

## Purpose and product boundary

Today the repository ships a family of read-only Model Context Protocol (MCP) servers. MCP is the protocol an AI assistant uses to list and call a server's tools. These servers let an assistant look things up in Tunisian open government data and return bounded, cited results. The README states this purpose and says the programs are read-only by design (`README.md:1-13`). The code backs the read-only claim: a conformance test fails if any code in the family could write to a portal (`tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`). The golden tool-surface file lists 35 tools (`tests/conformance/golden/tool-surface.txt`).

The product is a thin access and lookup layer. Data is fetched at call time. Portal data is held only in in-memory caches and one optional on-disk statistics catalogue cache; the only other file the servers write is a capability-drift baseline. It is not a normalised data service, an analytical engine or a product with accounts. The code has no tenants, entitlements, quotas or metering, and no caller identity: remote mode accepts shared bearer tokens that do not say who is calling ([Q001](01-product-boundary-and-value-proposition.md#q001), [Q008](01-product-boundary-and-value-proposition.md#q008), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103)). No document records the product definition, so [ADR-0001](../decisions/ADR-0001-product-boundary-and-operating-modes.md) proposes one for the Product Owner to confirm.

## Architecture in one page

The workspace holds library crates in `crates/`, eight server binaries in `servers/`, a conformance suite in `tests/conformance` and fuzz targets in `fuzz`. The crate and binary counts and their sources are given in `current-state-architecture.md`. Five CKAN binaries share one implementation in `tn-ckan-server`.

A call enters over standard input and output, or over Streamable HTTP through the remote edge in `tn-mcp-remote`, which checks a bearer token and a global rate limit. It then reaches one dispatch function in `tn-mcp-common`. That function polices arguments, applies a deadline, contains panics and refuses responses over 1 MiB. Tool handlers fetch only through `tn-http`, the single outbound client, which enforces a host allowlist, a public-address check, TLS profiles, per-host rate limits and a body cap. Results come back in a shared envelope with source, caveats and warnings, and portal text is sanitised before it reaches the model.

Diagrams of the system context, crate dependencies and request path are in `current-state-architecture.md`. The proposed target, an evolution rather than a rewrite, is in `target-architecture.md`.

## Key current-state findings

- Spreadsheet and CSV handling can alter content with no caveat, for example merged-cell labels dropped and decimal-comma CSV garbled ([Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045), [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048), [Q155](11-security-architecture.md#q155), [CR-008](code-review.md#cr-008), [CR-009](code-review.md#cr-009)).
- The deep-research `search` tool drops failed portals and can return an empty success when all fail, and the README's sibling-portal fallback is not what the code does ([Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q031](03-source-integration-and-data-acquisition.md#q031), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081), [CR-005](code-review.md#cr-005)).
- Cache hits can be stamped as retrieved now, and source period is not separated from retrieval time ([Q026](03-source-integration-and-data-acquisition.md#q026), [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q053](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [CR-016](code-review.md#cr-016)).
- Hostile or corrupted files can exceed the documented memory and time bounds ([Q146](11-security-architecture.md#q146), [Q155](11-security-architecture.md#q155), [Q221](12-performance-architecture.md#q221)).
- Portal text is sanitised per tool, with no uniform success-path backstop, and no injected-instruction detection exists ([Q158](11-security-architecture.md#q158), [Q161](11-security-architecture.md#q161)).
- Remote mode offers only shared bearer tokens that identify no caller, one global rate bucket, no security audit trail, and revocation only by restarting the server ([Q121](11-security-architecture.md#q121), [Q128](11-security-architecture.md#q128), [Q168](11-security-architecture.md#q168)).
- Reuse, attribution and commercial terms of the data are not established; one tool returns the portal's free-text licence string, and rows and derived results carry no terms ([Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249)).
- The dependency scan fails, the API documentation build fails under the flags CI uses ([#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344)), and continuous integration gives no verdict; no performance measurement exists ([Q157](11-security-architecture.md#q157), [Q176](12-performance-architecture.md#q176)).

## Proposed target-state themes

All of these are proposed and none is approved.

- Proposed: keep the read-only, provenance-first access layer and write the boundary down ([ADR-0001](../decisions/ADR-0001-product-boundary-and-operating-modes.md), [ADR-0005](../decisions/ADR-0005-query-and-analytical-execution-model.md)).
- Proposed: honest results, with one completeness vocabulary, truthful cache age and per-source status ([ADR-0004](../decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0006](../decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md)).
- Proposed: a thin shared reference layer for places, periods and units, with code-based, no-false-merge matching ([ADR-0002](../decisions/ADR-0002-canonical-data-model-and-semantic-layer.md), [ADR-0003](../decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md)).
- Proposed: make parser bounds true and add a central sanitisation backstop ([ADR-0009](../decisions/ADR-0009-handling-untrusted-portal-content.md)).
- Proposed: harden the shared-bearer edge now and accept external OAuth tokens only if the conditions in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) hold ([ADR-0007](../decisions/ADR-0007-remote-edge-identity-and-authorisation.md)).
- Proposed: publish performance figures only after an offline measurement base exists ([ADR-0012](../decisions/ADR-0012-performance-objectives-and-benchmarking.md)).

## Open decisions

- Product definition, value unit and v1 scope: Product Owner, [ADR-0001](../decisions/ADR-0001-product-boundary-and-operating-modes.md). Audience decisions are open in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Reuse terms of each source and the handling of person-level rows: Legal Counsel, with the Data Steward for rows, [ADR-0013](../decisions/ADR-0013-personal-data-in-relayed-portal-rows.md) and the rights part of [ADR-0004](../decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md). No legal conclusion is drawn here.
- Authoritative reference data for administrative geography: Data Steward, [ADR-0003](../decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md).
- Parser isolation and the content-integrity limit: Security Owner, [ADR-0009](../decisions/ADR-0009-handling-untrusted-portal-content.md).
- Identity model for remote mode: Security Owner, [ADR-0007](../decisions/ADR-0007-remote-edge-identity-and-authorisation.md).
- Whether any commercial access model exists: Commercial Owner, [ADR-0008](../decisions/ADR-0008-tenancy-entitlements-and-metering.md).

## Major risks

- [R-01](architecture-risk-register.md#r-01) High: silent alteration of tabular content.
- [R-02](architecture-risk-register.md#r-02) High: silent omission and partial failure shown as complete results.
- [R-04](architecture-risk-register.md#r-04) High: yanked `serde` releases fail the dependency scan and no GitHub Actions job ran.
- [R-05](architecture-risk-register.md#r-05) High: hostile files can exhaust memory or time, or abort the serving process.

No risk is rated Critical. [R-03](architecture-risk-register.md#r-03), [R-22](architecture-risk-register.md#r-22) and [R-23](architecture-risk-register.md#r-23) are rated Unknown because they await owner or legal input.

## Limitations and matters needing human confirmation

- No live portal test was run and no portal's data was queried. The repository forbids live calls by default, and most portal hosts could not be reached from the audit environment. A small number of public licence and terms pages, and the licence lists of two catalogues, were read for the usage-rights questions; they are listed in the method document. Nothing here is evidence about how the portals behave today.
- GitHub Actions ran no job because of the account's billing block. The continuous-integration results quoted are local runs at the audit commit: 1,289 tests passed, the documentation tests passed with two ignored, formatting and lints were clean, and the `cargo deny` dependency scan failed. The repository's local CI script, run during final validation, also showed the API documentation build failing on one doc comment ([#344](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/344)); the first-day baseline had not run that command.
- The audit was carried out by an AI coding agent directing sub-agents, over several interrupted sessions. Each answer, finding and issue text had one independent second reading, which reduces error and does not remove it; the external research notes had none. The method document gives the detail.
- Legal and licence questions are flagged for qualified legal review. No legal conclusion is drawn.
- Performance has no measurements because no benchmark exists.
- Hosting and infrastructure were out of scope.
- Every decision record is a proposal awaiting its owner.

## Documents

| Document | What it holds |
|---|---|
| [00-audit-method-and-scope.md](00-audit-method-and-scope.md) | Method, commit, commands, status definitions, evidence standards, exclusions and limitations |
| [01-product-boundary-and-value-proposition.md](01-product-boundary-and-value-proposition.md) | 1. Product boundary and value proposition: 8 questions |
| [02-capability-architecture-and-mcp-surface.md](02-capability-architecture-and-mcp-surface.md) | 2. Capability architecture and MCP surface design: 12 questions |
| [03-source-integration-and-data-acquisition.md](03-source-integration-and-data-acquisition.md) | 3. Source integration and data acquisition: 12 questions |
| [04-canonical-data-model-and-semantic-interoperability.md](04-canonical-data-model-and-semantic-interoperability.md) | 4. Canonical data model and semantic interoperability: 20 questions |
| [05-data-quality-provenance-temporal-semantics-and-usage-rights.md](05-data-quality-provenance-temporal-semantics-and-usage-rights.md) | 5. Data quality, provenance, temporal meaning, and usage rights: 19 questions |
| [06-data-representation-query-model-and-analytical-execution.md](06-data-representation-query-model-and-analytical-execution.md) | 6. Data representation, query model, and analytical execution: 14 questions |
| [07-workflow-orchestration-results-and-failure-semantics.md](07-workflow-orchestration-results-and-failure-semantics.md) | 7. Workflow orchestration, results, and failure semantics: 13 questions |
| [08-mcp-protocol-client-interoperability-and-developer-experience.md](08-mcp-protocol-client-interoperability-and-developer-experience.md) | 8. MCP protocol, client interoperability, and developer experience: 9 questions |
| [09-evolution-versioning-and-extensibility.md](09-evolution-versioning-and-extensibility.md) | 9. Evolution, versioning, and extensibility: 7 questions |
| [10-commercial-access-entitlements-and-usage-accounting.md](10-commercial-access-entitlements-and-usage-accounting.md) | 10. Commercial access, entitlements, and usage accounting: 9 questions |
| [11-security-architecture.md](11-security-architecture.md) | 11. Security architecture: 64 questions |
| [12-performance-architecture.md](12-performance-architecture.md) | 12. Performance architecture: 65 questions |
| [current-state-architecture.md](current-state-architecture.md) | What exists today: components, flows, trust boundaries, coupling and verified limits, with diagrams |
| [target-architecture.md](target-architecture.md) | The proposed target architecture, its trade-offs and transition plan, with diagrams |
| [question-register.csv](question-register.csv) | One row per question: statuses, summaries, evidence paths, issues and milestones |
| [coverage-traceability.md](coverage-traceability.md) | Where each question is answered, what it relates to and which work tracks it |
| [architecture-risk-register.md](architecture-risk-register.md) | Material risks with evidence, ratings, treatment, owners and issues |
| [quality-assessment.md](quality-assessment.md) | Qualitative assessment of each architecture quality |
| [github-roadmap.md](github-roadmap.md) | Milestones, issues, priorities, dependencies and sequence, mirroring GitHub |
| [code-review.md](code-review.md) | Whole-repository code review: verified findings by severity |
| [tech-debt-register.md](tech-debt-register.md) | Technical debt items scored and prioritised, with a phased plan |
| [../decisions/README.md](../decisions/README.md) | Architecture decision records, all proposed until an owner approves them |

## Question coverage and status counts

252 of 252 questions have an authoritative answer record. The four statuses are independent: a question can be implemented but undecided, decided but unimplemented, or documented without implementation evidence.

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All categories | 252 | 51 | 199 | 1 | 1 |
| 1 | 8 | 0 | 8 | 0 | 0 |
| 2 | 12 | 2 | 10 | 0 | 0 |
| 3 | 12 | 5 | 6 | 1 | 0 |
| 4 | 20 | 0 | 20 | 0 | 0 |
| 5 | 19 | 1 | 18 | 0 | 0 |
| 6 | 14 | 0 | 13 | 0 | 1 |
| 7 | 13 | 3 | 10 | 0 | 0 |
| 8 | 9 | 4 | 5 | 0 | 0 |
| 9 | 7 | 4 | 3 | 0 | 0 |
| 10 | 9 | 0 | 9 | 0 | 0 |
| 11 | 64 | 20 | 44 | 0 | 0 |
| 12 | 65 | 12 | 53 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All categories | 252 | 15 | 161 | 69 | 7 |
| 1 | 8 | 1 | 6 | 1 | 0 |
| 2 | 12 | 4 | 7 | 1 | 0 |
| 3 | 12 | 3 | 8 | 1 | 0 |
| 4 | 20 | 0 | 14 | 6 | 0 |
| 5 | 19 | 0 | 11 | 7 | 1 |
| 6 | 14 | 0 | 7 | 6 | 1 |
| 7 | 13 | 0 | 13 | 0 | 0 |
| 8 | 9 | 3 | 6 | 0 | 0 |
| 9 | 7 | 0 | 5 | 2 | 0 |
| 10 | 9 | 0 | 1 | 8 | 0 |
| 11 | 64 | 3 | 41 | 18 | 2 |
| 12 | 65 | 1 | 42 | 19 | 3 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All categories | 252 | 48 | 198 | 1 | 2 | 3 | 0 |
| 1 | 8 | 0 | 8 | 0 | 0 | 0 | 0 |
| 2 | 12 | 7 | 5 | 0 | 0 | 0 | 0 |
| 3 | 12 | 1 | 11 | 0 | 0 | 0 | 0 |
| 4 | 20 | 5 | 15 | 0 | 0 | 0 | 0 |
| 5 | 19 | 2 | 16 | 1 | 0 | 0 | 0 |
| 6 | 14 | 0 | 14 | 0 | 0 | 0 | 0 |
| 7 | 13 | 5 | 7 | 0 | 0 | 1 | 0 |
| 8 | 9 | 4 | 4 | 0 | 0 | 1 | 0 |
| 9 | 7 | 2 | 5 | 0 | 0 | 0 | 0 |
| 10 | 9 | 0 | 9 | 0 | 0 | 0 | 0 |
| 11 | 64 | 13 | 51 | 0 | 0 | 0 | 0 |
| 12 | 65 | 9 | 53 | 0 | 2 | 1 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All categories | 252 | 72 | 8 | 172 | 0 |
| 1 | 8 | 0 | 0 | 8 | 0 |
| 2 | 12 | 3 | 0 | 9 | 0 |
| 3 | 12 | 4 | 2 | 6 | 0 |
| 4 | 20 | 4 | 2 | 14 | 0 |
| 5 | 19 | 0 | 2 | 17 | 0 |
| 6 | 14 | 0 | 0 | 14 | 0 |
| 7 | 13 | 1 | 0 | 12 | 0 |
| 8 | 9 | 4 | 1 | 4 | 0 |
| 9 | 7 | 2 | 0 | 5 | 0 |
| 10 | 9 | 0 | 0 | 9 | 0 |
| 11 | 64 | 23 | 0 | 41 | 0 |
| 12 | 65 | 31 | 1 | 33 | 0 |

Row labels are category numbers; the documents table above names them.

## Highest-priority GitHub issues

| Issue | Type | Priority | Milestone |
|---|---|---|---|
| [#97](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/97) Supply chain and CI verdict restored: green dependency scan, running CI and pinned workflow actions | Epic | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#98](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/98) Results state their completeness, failures and continuation truthfully | Epic | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#99](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/99) Results carry provenance, freshness, quality and reuse-terms metadata | Epic | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#100](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/100) Spreadsheet, CSV and PDF content is read without silent alteration | Epic | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#104](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/104) Hostile portal content is contained, sanitised and fetched only from trusted hosts | Epic | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#105](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/105) Personal data in relayed portal rows is handled under a posture decided by Legal Counsel | Epic | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time | Decision | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source | Decision | P1 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) |
| [#120](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results | Decision | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process | Decision | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146) Decide the personal-data handling posture for portal rows relayed to AI clients | Decision | P1 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) |
| [#150](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/150) Generic search names failed or timed-out portals, signals truncation and errors when every portal fails | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#152](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/152) Multi-indicator INS answers name every requested indicator that returned no series | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host | Engineering | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169) Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous | Investigation | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date | Engineering | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194) Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#195](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/195) CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208) Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing | Bug | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209) Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist | Bug | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230) Dated register of portal datasets and columns that may hold person-level data, with method and coverage | Investigation | P1 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) |
| [#236](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/236) Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish | Bug | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#242](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/242) Release SBOM is generated from the tag being released, not the default branch | Bug | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#243](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/243) Creating a release tag starts the release workflow, or the runbook states the manual step | Bug | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#244](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/244) Release container image contains a CA trust store so TLS clients can be built in it | Bug | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#256](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/256) CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#258](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/258) INS dimension-element trees of any nesting depth are walked and dropped without aborting the process | Bug | P1 | [Security, privacy and abuse resistance](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/4) |
| [#291](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/291) Interior generic search matches Arabic titles and a failed Arabic fallback is reported as a failure | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) |
| [#301](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/301) GitHub Actions starts jobs again so every guard, scan and drift check yields a verdict | Validation | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55) First release: the publish and image jobs have never executed (prerequisites: tag route, visibility for attestations, green CI and security scan) | Engineering | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |
| [#77](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/77) M15 — First public release (v0.7.0), rehearsed before it is permanent | Epic | P1 | [Verified build, supply chain and first release](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/2) |

The full list, with dependencies and sequence, is in [github-roadmap.md](github-roadmap.md).
