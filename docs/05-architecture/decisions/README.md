# Architecture decision records

This directory holds the architecture decision records (ADRs) of the repository. Use it to
find which record settled a question, what its status is, and which questions are still open.
An ADR states one significant choice: the problem, the options with what each gains and costs,
the proposed choice and its consequences, the accountable owner, and the observable conditions
under which the choice should be reviewed.

The architecture audit of 2026-12-12 wrote the records. Each covers a choice that shapes
interfaces, data contracts, security boundaries, query semantics, data governance or long-term
maintainability, and that the audit's question records found undecided, conflicting, or
decided only implicitly by code. A record is grouped by decision, not by question, so one
record settles several questions. The audit was removed from the tree on 2026-12-19 (see
Removed documents in `docs/00-index/DOCS-INDEX.md`); its question ids (Qnnn) and its risk,
code-review and debt ids, cited in these records, are kept as text.

## Who decided, and what the statuses mean

Records ADR-0001 to ADR-0013 were decided on 2026-12-13. The repository owner delegated the
decisions that day to the AI agent working on this repository, and can reverse any of them.
ADR-0014 and ADR-0015 were written and decided on 2026-12-19, after the audit: ADR-0014 on the
owner's request for an MCP App, ADR-0015 on the owner's instruction of 2026-12-13 to decide
such questions.
ADR-0016 was written and decided on 2026-12-21: the owner decided the project's name and that
the current code is version 1.0.0, and the agent decided the number each earlier version takes.
ADR-0017 was written and decided the same day, on the owner's request that the statistics
server work again while INS refuses every request.
ADR-0018 was written and decided on 2026-12-22, on the owner's request of the day before that
the family cover the energy ministry's published figures.
ADR-0019 was written and decided the same day, after the protocol's official conformance suite
reported that every program refused a request from its own `localhost` address.
ADR-0020 was written and decided the same day, after the comparison of the servers with the
specification's text left four statements where a server has a choice.
ADR-0021, ADR-0022 and ADR-0023 were written and decided the same day, to meet the statements
that comparison still listed: OAuth, sessions over HTTP, and the edges of a stdio session and
of a result.
ADR-0024 was decided by the owner on 2026-12-27, and ADR-0025 and ADR-0026 by the agent the day after,
on the owner's instruction to go ahead with the plan for publishers of files. ADR-0027, ADR-0028 and ADR-0029 were decided by
the agent on 2027-01-01, on the owner's instruction to ship the rest of that plan.

Each record keeps the audit's proposal as it was written and adds a `## Decision` section that
states what was taken, option by option. Three statuses are in use:

- `ACCEPTED`: every point of the record is decided.
- `ACCEPTED IN PART`: the points are decided except those the Decision section lists as open,
  each with what it waits for, either a measurement that does not exist yet or a question only
  a qualified lawyer can answer.
- `SUPERSEDED`: a later record, named beside it, takes its place. The text stays as it was.

A record that was only proposed has status `PROPOSED`; none is left in that state.

No record draws a legal conclusion. [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md),
[ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) and
[ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md) decide the engineering posture only,
and the legal questions stay open in issues #118 and #146.

In the table below, the Owner column names the role the audit expected to decide, and the
Status column says what was decided. The owner roles are Product Owner, Technical Lead, Data
Steward, Security Owner, Commercial Owner and Legal Counsel. Each record names the items of
[#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68) and the existing issues it
overlaps, so that a decision is taken once and recorded in both places.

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

Every record opens with a table that states its `Status`, its `Date` (`YYYY-MM-DD`, or
`unknown` when it cannot be established) and its `Decision owner` role.
`scripts/check-decision-records.sh`, run by `scripts/check-docs.sh`, fails when one of the
three is missing. An accepted record wins over the prose of any other document; the one
precedence rule of the repository is in
[`CLAUDE.md`](../../../CLAUDE.md#precedence-when-documents-disagree).

## Open questions

No question is open. One listed here would be a question no record decides, and no document may
present it as decided. The last, OAuth 2.1 for the remote edge, is decided by
[ADR-0021](ADR-0021-oauth-resource-server-mode.md).

## Dependencies between records

![ADR-0001, on what the product is, frames ADR-0002, ADR-0005 and ADR-0011. ADR-0003, on reference data, comes before the geography part of ADR-0002. The legal review in ADR-0004 and the posture in ADR-0013 come before any commercial model in ADR-0008 and any snapshot store in ADR-0010. ADR-0007, on caller identity, comes before entitlements or metering in ADR-0008. The deadline in ADR-0012 is an input to the failure semantics in ADR-0006. ADR-0010 left one case open, a portal that stays unreachable, and ADR-0017 settles it for the INS catalogue. ADR-0004 also comes before ADR-0018: a publisher's terms are read before its site is, which is why the energy ministry's own site is not read. ADR-0007 stands behind ADR-0019: a page that has a server's own loopback origin is served that origin check, and is still refused without a token.](../../assets/diagrams/decision-dependencies.svg)

Some decisions come before others:

- [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) (what the product is) frames [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) and [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).
- [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) (authority for reference data) comes before the geography part of [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md).
- Legal Counsel's review in [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md) and the posture in [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md) come before any commercial model in [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) and any snapshot store in [ADR-0010](ADR-0010-caching-persistence-and-history.md).
- [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) (caller identity) comes before entitlements or metering in [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md).
- The deadline in [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md) is an input to the failure semantics in [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md).
- The token in [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) stands behind [ADR-0019](ADR-0019-a-server-is-its-own-origin-on-loopback.md): a page that has a server's own loopback origin passes the origin check and is still refused without a token.
- The rate limit over HTTP is [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md)'s; [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) adds the one over stdio and leaves the first as it is.
- [ADR-0021](ADR-0021-oauth-resource-server-mode.md) adds a second way to name a caller beside the tokens of [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md), and the session of [ADR-0022](ADR-0022-sessions-for-earlier-revisions.md) belongs to the caller either of them names.
- [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md) replaces decisions 2 and 3 of [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) and amends its decision 1.
- [ADR-0024](ADR-0024-which-public-sources-are-admitted.md) amends decision 5 of [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) and supersedes [ADR-0018](ADR-0018-energy-figures-from-the-national-catalogue.md). [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md) says where the sources it admits are built, and [ADR-0026](ADR-0026-tables-in-pdf-reports.md) how their PDF tables are read.

## Where else the repository records decisions

A record does not replace the repository's other conventions, and an accepted record is
reflected back into the document that owns the subject.

- Programme documents. `docs/01-program/COMPATIBILITY.md` is the main decision log in practice.
  It holds the versioning policy, tables headed "Asked for | Decision" (for example the refusal
  to make portal hostnames configurable, in its "Fourteen variables the specs asked for and
  this family does not offer" section), and a ledger of tools built and not built, each with
  the measurement behind it. Other documents state closed decisions in prose. Streamable HTTP
  is the only remote transport, and HTTP with server-sent events "is a closed decision, not a
  gap" (`docs/01-program/TRANSPORTS.md`, "HTTP+SSE is not implemented, and will not be").
  Load is not tested "and that is a decision rather than an omission"
  (`docs/01-program/TESTING-STRATEGY.md`, "Load is not tested at all").
- The architecture folder. `docs/05-architecture/` is described as the home of "repo-wide
  technical decisions too large for ARCHITECTURE.md" (`docs/00-index/DOCS-INDEX.md`,
  "Architecture"): crate inventory, boundaries, dependency rules and cache policy.
- Tests. `tests/conformance/tests/decisions_live.rs`, an ignored live suite, re-runs the
  measurements that closed a build-or-refuse decision, so a decision fails visibly when the
  number behind it changes. The golden files under `tests/conformance/golden/` pin the tool
  surface that the compatibility policy governs.
- Module documentation. Some decisions are argued where the code lives, for example why the
  remote edge has two modes and issues no token (`crates/tn-mcp-remote/src/auth.rs`, "Two modes") and why
  per-client limits and multi-tenancy are absent (`crates/tn-mcp-remote/src/lib.rs`, "Not in
  scope").
- Owner decisions. [`OWNER-ACTIONS.md`](../../01-program/OWNER-ACTIONS.md) lists what only the
  repository owner can do or decide. It replaced issue
  [#68](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/68) on 2026-12-20, and its last
  section names the record that settled each item of #68 no longer waiting. The roadmap was
  [#67](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/67).
  [#57](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/57) holds the costing of OAuth 2.1
  that came before [ADR-0021](ADR-0021-oauth-resource-server-mode.md); it is closed.
- The repository contract. `CLAUDE.md` sets file placement, evidence and conflict rules for the
  documentation itself.

## Questions and gaps not covered by a record

The audit's records found some questions already decided and adequately implemented, for
example the read-only rule (Q016), so they have no record here. Undecided items that are
engineering, documentation or validation work rather than a choice between options are tracked
as gaps on their questions, not as records.
