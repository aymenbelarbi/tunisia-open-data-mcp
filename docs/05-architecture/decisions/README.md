# Architecture decision records

One record per significant choice: the problem, the options with what each gains and costs, the
decision, and what would reopen it. Use this page to find the record that settled a question.

Every record opens with a picture of its decision and ends with the conditions for a review. An
accepted record wins over the prose of any other document
([precedence rule](../../../CLAUDE.md#precedence-when-documents-disagree)).

## Who decided, and when

The owner delegated these decisions to the AI agent working on this repository and can reverse
any of them. Records 1 to 13 come from the architecture audit of 2026-12-12. Its question ids
(Qnnn) and its risk, review and debt ids are kept as text; the audit itself is in
[git history](../../00-index/DOCS-INDEX.md#removed-documents).

| Records | Decided | Why they were written |
|---|---|---|
| 1 to 13 | 2026-12-13 | The audit found the choice undecided, in conflict, or made only by the code |
| 14 | 2026-12-19 | The owner asked for an MCP App |
| 15 | 2026-12-19 | The owner's instruction of 2026-12-13 to decide such questions |
| 16 | 2026-12-21 | The owner chose the name and version 1.0.0; the agent numbered the earlier versions |
| 17 | 2026-12-21 | The owner asked for the statistics server to work while INS refuses every request |
| 18 | 2026-12-22 | The owner asked for the energy ministry's figures |
| 19 | 2026-12-22 | The protocol's conformance suite reported a refused `localhost` request |
| 20 to 23 | 2026-12-22 | The comparison with the specification left statements open |
| 24 | 2026-12-27, by the owner | Which public sources are admitted |
| 25, 26 | 2026-12-28 | The plan for publishers of files |
| 27 to 29 | 2027-01-01 | The rest of that plan |
| 30 to 38 | 2027-01-01 | The owner approved the plan for geographic sources |

| Status | Meaning |
|---|---|
| `ACCEPTED` | Every point is decided |
| `ACCEPTED IN PART` | Decided, except the points its Decision section lists as open, each with what it waits for |
| `SUPERSEDED` | A later record, named beside it, takes its place. The text stays as it was |
| `PROPOSED` | Not decided yet. No record is in this state |

No record draws a legal conclusion. Records 4, 8 and 13 decide the engineering only; the legal
questions stay open in issues #118 and #146.

The Owner column below is the role that answers for the record: Product Owner, Technical Lead, Data
Steward, Security Owner, Commercial Owner or Legal Counsel.

## Records

| Record | Title | Status | Owner | Questions | Decision issue |
|---|---|---|---|---|---|
| [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) | Product boundary and supported operating modes | ACCEPTED | Product Owner | Q001, Q002, Q003, Q004, Q005, Q006, Q007, Q021, Q090, Q095, Q100, Q101, Q102 | [#109](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model |
| [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md) | Canonical data model and semantic layer | ACCEPTED | Product Owner | Q033, Q034, Q035, Q036, Q037, Q039, Q041, Q042, Q047, Q063, Q066, Q068, Q073, Q098 | [#122](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first |
| [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) | Multilingual text and Tunisian reference data | ACCEPTED IN PART | Data Steward | Q040, Q043, Q239, Q240, Q241, Q242, Q243, Q244, Q245, Q246, Q251 | [#125](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries |
| [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md) | Provenance, quality, freshness and usage-rights metadata in the response envelope | ACCEPTED IN PART | Product Owner | Q044, Q046, Q049, Q050, Q052, Q053, Q056, Q057, Q058, Q059, Q082, Q247, Q249, Q250 | [#116](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured |
| [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) | Query and analytical execution model | ACCEPTED IN PART | Product Owner | Q051, Q060, Q061, Q064, Q065, Q067, Q069, Q070, Q071, Q072, Q074, Q075, Q077, Q188, Q189, Q199, Q200, Q201, Q204, Q205, Q217, Q230 | [#111](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine |
| [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md) | Result paging, continuation, completeness and failure semantics | ACCEPTED IN PART | Technical Lead | Q019, Q020, Q076, Q078, Q079, Q080, Q081, Q083, Q084, Q085, Q086, Q225, Q226, Q228, Q229 | [#120](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/120) Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results |
| [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) | Identity and authorisation for the remote edge | ACCEPTED | Security Owner | Q117, Q118, Q119, Q121, Q123, Q124, Q125, Q126, Q127, Q128, Q163, Q164, Q166, Q168, Q169, Q170, Q171 | [#128](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/128) Decide the remote-mode authorization model and when credential revocation and external token validation apply |
| [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) | Tenancy, entitlements and metering | ACCEPTED | Commercial Owner | Q008, Q103, Q104, Q105, Q106, Q107, Q108, Q109, Q110, Q111, Q129, Q130, Q131, Q132, Q133, Q167 | [#114](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering |
| [ADR-0009](ADR-0009-handling-untrusted-portal-content.md) | Handling of untrusted portal content | ACCEPTED IN PART | Security Owner | Q146, Q154, Q155, Q156, Q158, Q159, Q161, Q162, Q165 | [#131](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process |
| [ADR-0010](ADR-0010-caching-persistence-and-history.md) | Caching, persistence and history | ACCEPTED | Technical Lead | Q023, Q024, Q026, Q029, Q054, Q055, Q142, Q198, Q207, Q211, Q213, Q215 | [#135](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/135) Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export |
| [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) | Contract versioning, capability surface and MCP feature adoption | ACCEPTED | Technical Lead | Q009, Q010, Q011, Q012, Q013, Q014, Q015, Q087, Q089, Q096, Q097, Q099, Q136, Q137, Q138, Q174, Q184 | [#139](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/139) Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas |
| [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md) | Performance objectives and benchmarking | ACCEPTED IN PART | Product Owner | Q175, Q176, Q177, Q178, Q179, Q180, Q187, Q206, Q209, Q210, Q219, Q220, Q222, Q234, Q236, Q237, Q238, Q252 | [#143](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/143) Decide workload classes, provisional performance objectives, overload priority and representative workflows |
| [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md) | Personal data in relayed portal rows | ACCEPTED IN PART | Legal Counsel | Q147, Q148, Q149, Q150, Q151, Q152, Q153, Q248 | [#146](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/146) Decide the personal-data handling posture for portal rows relayed to AI clients |
| [ADR-0014](ADR-0014-table-preview-page-for-mcp-apps.md) | A table preview page for assistants that support MCP Apps | ACCEPTED | Technical Lead | None from the audit | [#445](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/445) |
| [ADR-0015](ADR-0015-multi-identifier-operations-and-per-call-caps.md) | Multi-identifier operations and per-call caps | ACCEPTED | Technical Lead | Q189 | [#113](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/113) |
| [ADR-0016](ADR-0016-project-name-and-release-numbering.md) | Project name and release numbering for the public launch | ACCEPTED | Product Owner | None from the audit | [#482](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/482), [#483](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/483) |
| [ADR-0017](ADR-0017-recorded-ins-catalogue.md) | A recorded catalogue answers when INS will not | ACCEPTED | Technical Lead | None from the audit | [#502](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/502) |
| [ADR-0018](ADR-0018-energy-figures-from-the-national-catalogue.md) | Energy figures are read from the national catalogue | SUPERSEDED by ADR-0024 | Technical Lead | None from the audit | [#505](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/505) |
| [ADR-0019](ADR-0019-a-server-is-its-own-origin-on-loopback.md) | On loopback, a server serves a request from its own address | ACCEPTED | Technical Lead | None from the audit | [#512](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/512) |
| [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) | Subscriptions, pings, the server's name in results, and the stdio call limit | ACCEPTED | Technical Lead | None from the audit | [#532](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/532) |
| [ADR-0021](ADR-0021-oauth-resource-server-mode.md) | OAuth 2.1 resource-server mode | ACCEPTED | Technical Lead | None from the audit | [#544](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/544) |
| [ADR-0022](ADR-0022-sessions-for-earlier-revisions.md) | Sessions over HTTP for clients of earlier revisions | ACCEPTED | Technical Lead | None from the audit | [#542](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/542) |
| [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md) | Stdio edges, result metadata and the end of a subscription | ACCEPTED | Technical Lead | None from the audit | [#535](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/535) to [#541](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/541) |
| [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) | Which public sources are admitted | ACCEPTED | Product Owner | None from the audit | [#554](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/554) |
| [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md) | One program for publishers of files | ACCEPTED | Technical Lead | None from the audit | [#555](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/555) |
| [ADR-0026](ADR-0026-tables-in-pdf-reports.md) | Tables in PDF reports | ACCEPTED | Technical Lead | None from the audit | [#557](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/557) |
| [ADR-0027](ADR-0027-international-sources-link-or-read.md) | International sources: link or read | ACCEPTED | Technical Lead | None from the audit | [#610](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/610) |
| [ADR-0028](ADR-0028-public-procurement.md) | Public procurement | ACCEPTED | Technical Lead | None from the audit | [#601](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/601) |
| [ADR-0029](ADR-0029-lines-of-trade-by-exact-key.md) | Lines of trade by exact key | ACCEPTED | Technical Lead | Q061 and Q065, for one source | [#593](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/593) |
| [ADR-0030](ADR-0030-geographic-questions.md) | Which geographic questions are answered, and what happens to a caller's position | ACCEPTED | Product Owner | Q065, for geography | [#667](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/667), [#672](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/672) |
| [ADR-0031](ADR-0031-administrative-levels-and-editions.md) | Administrative units come from the census of 2024, and every answer names the edition | ACCEPTED | Data Steward | Q040 and Q043 | [#668](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/668) |
| [ADR-0032](ADR-0032-recorded-geographic-data.md) | Reference geography is recorded, compiled in and refreshed by a release | ACCEPTED | Technical Lead | Q023 and Q026, for geography | [#669](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/669) |
| [ADR-0033](ADR-0033-geography-crates-program-and-tools.md) | One crate for geography, one program for its tools, and one small dependency | ACCEPTED | Technical Lead | Q009 and Q010, for geography | [#670](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/670), [#676](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/676) |
| [ADR-0034](ADR-0034-distance-extent-and-borders.md) | Distance on the ellipsoid, one extent of Tunisia, and what is said near a border | ACCEPTED | Technical Lead | Q073, for geography | [#671](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/671) |
| [ADR-0035](ADR-0035-several-sources-in-one-answer.md) | An answer with several geographic sources names each, and merges none | ACCEPTED | Product Owner | Q049, Q050 and Q057, for geography | [#673](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/673) |
| [ADR-0036](ADR-0036-what-a-geographic-answer-computes.md) | A geographic answer may compare two values, and never blends them | ACCEPTED | Product Owner | Q065 and Q067, for geography | [#677](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/677) |
| [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) | What a robots file closes, when a site counts as unreachable, and plain HTTP | ACCEPTED | Product Owner | Q057 and Q247, for access | [#681](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/681), [#686](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/686) |
| [ADR-0038](ADR-0038-boundaries-of-delegations.md) | The outlines of delegations come from the World Bank, and answers say so | ACCEPTED | Product Owner | Q057, for boundaries | [#680](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/680), [#731](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/731) |
| [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md) | A Tunisian site that does not answer abroad is asked through a relay, then a dated copy is used | ACCEPTED | Product Owner | Q023, for sites that answer only inside Tunisia | [#696](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/696) |
| [ADR-0040](ADR-0040-a-catalogue-read-by-its-open-pages.md) | The culture catalogue is read by the pages its robots file leaves open, from a list the program is published with | ACCEPTED | Product Owner | Q057 and Q247, for access | [#811](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/811) |

A record states its `Status`, its `Date` (`YYYY-MM-DD`, or `unknown`) and its `Decision owner` in
its first table. `scripts/check-decision-records.sh`, run by `scripts/check-docs.sh`, fails when one
of the three is missing.

No question is open. One listed here would be a question that no record decides.

## Dependencies between records

![ADR-0001, on what the product is, frames ADR-0002, ADR-0005 and ADR-0011. ADR-0003, on reference data, comes before the geography part of ADR-0002. The legal review in ADR-0004 and the posture in ADR-0013 come before any commercial model in ADR-0008 and any snapshot store in ADR-0010. ADR-0007, on caller identity, comes before entitlements or metering in ADR-0008. The deadline in ADR-0012 is an input to the failure semantics in ADR-0006. ADR-0010 left one case open, a portal that stays unreachable, and ADR-0017 settles it for the INS catalogue. ADR-0004 also comes before ADR-0018: a publisher's terms are read before its site is, which is why the energy ministry's own site is not read. ADR-0007 stands behind ADR-0019: a page that has a server's own loopback origin is served that origin check, and is still refused without a token.](../../assets/diagrams/decision-dependencies.svg)

Later records changed earlier ones:

| Record | Changes | How |
|---|---|---|
| [ADR-0017](ADR-0017-recorded-ins-catalogue.md) | [ADR-0010](ADR-0010-caching-persistence-and-history.md) | Settles the case it left open: a portal that stays unreachable |
| [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) | [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) | Adds a rate limit over stdio; the one over HTTP stays |
| [ADR-0021](ADR-0021-oauth-resource-server-mode.md) | [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) | Adds OAuth beside the operator's tokens |
| [ADR-0022](ADR-0022-sessions-for-earlier-revisions.md) | [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md), [ADR-0021](ADR-0021-oauth-resource-server-mode.md) | A session belongs to the caller that either of them names |
| [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md) | [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) | Replaces decisions 2 and 3, amends decision 1 |
| [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) | [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0018](ADR-0018-energy-figures-from-the-national-catalogue.md) | Amends decision 5 of the first, supersedes the second |
| [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md), [ADR-0026](ADR-0026-tables-in-pdf-reports.md) | [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) | Say where the sources it admits are built, and how their PDF tables are read |
| [ADR-0029](ADR-0029-lines-of-trade-by-exact-key.md) | [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) | Amends it for one source: lines found by exact keys |
| [ADR-0030](ADR-0030-geographic-questions.md) | [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) | Admits the geographic questions beyond a radius search, and one tool that reads several geographic layers in a call |
| [ADR-0031](ADR-0031-administrative-levels-and-editions.md) | [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) | Adds delegations and sectors, from the census of 2024, with the edition named |
| [ADR-0032](ADR-0032-recorded-geographic-data.md) | [ADR-0010](ADR-0010-caching-persistence-and-history.md) | Records reference geography in the program instead of reading it on demand |
| [ADR-0036](ADR-0036-what-a-geographic-answer-computes.md) | [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md), [ADR-0027](ADR-0027-international-sources-link-or-read.md) | Lets a geographic answer compare two values of one physical quantity |
| [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) | [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) | Says what a robots file closes, and when a site counts as unreachable |
| [ADR-0038](ADR-0038-boundaries-of-delegations.md) | [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) | Names the source of outlines |
| [ADR-0039](ADR-0039-route-to-tunisian-sites-from-abroad.md) | [ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) | Allows a dated copy of a few files inside a program, and says how a site is read from abroad |
| [ADR-0040](ADR-0040-a-catalogue-read-by-its-open-pages.md) | [ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0037](ADR-0037-what-may-be-read-and-what-reachable-means.md) | Keeps the list of one catalogue inside a program, and ends its exception to a robots file |

## Where else decisions are written

An accepted record is reflected in the document that owns the subject.

| Place | What it decides |
|---|---|
| [`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md) | Versions, what was asked for and refused, and the ledger of tools built and not built, with the measurement behind each |
| [`TRANSPORTS.md`](../../01-program/TRANSPORTS.md), [`TESTING-STRATEGY.md`](../../01-program/TESTING-STRATEGY.md) | Streamable HTTP is the only remote transport; load is not tested |
| [`OWNER-ACTIONS.md`](../../01-program/OWNER-ACTIONS.md) | What only the owner can do or decide, and the record that settled each item of [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68) |
| `tests/conformance/tests/decisions_live.rs` | Repeats the measurements behind build-or-refuse decisions, so that a changed number fails a test |
| `tests/conformance/golden/` | The tool surface |
| `crates/tn-mcp-remote/src/auth.rs`, `lib.rs` | Why the remote edge has two modes, issues no token, and has no tenants |
| [`CLAUDE.md`](../../../CLAUDE.md) | Where a document goes and which one wins |

A question the audit found already settled, such as the read-only rule (Q016), has no record. Work
that is not a choice between options is tracked as an issue.
