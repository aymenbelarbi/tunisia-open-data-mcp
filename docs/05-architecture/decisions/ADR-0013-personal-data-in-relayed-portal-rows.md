# ADR-0013: Personal data in relayed portal rows

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Legal Counsel |
| Questions | [Q147](../audit-2026-12/11-security-architecture.md#q147), [Q148](../audit-2026-12/11-security-architecture.md#q148), [Q149](../audit-2026-12/11-security-architecture.md#q149), [Q150](../audit-2026-12/11-security-architecture.md#q150), [Q151](../audit-2026-12/11-security-architecture.md#q151), [Q152](../audit-2026-12/11-security-architecture.md#q152), [Q153](../audit-2026-12/11-security-architecture.md#q153), [Q248](../audit-2026-12/11-security-architecture.md#q248) |
| Decision issue | [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146) Decide the personal-data handling posture for portal rows relayed to AI clients |

## Context and problem

The servers are generic readers. Besides the domain tools, catalogue search, dataset metadata, DataStore querying and file reading reach any public dataset or file on an allowlisted portal, and rows are returned verbatim under size caps ([Q148](../audit-2026-12/11-security-architecture.md#q148)). No classification of datasets or fields by sensitivity or personal-data content exists in code or documents; no detection, masking, filtering or aggregation threshold is applied for privacy; and no document states who decides whether such rows may be relayed ([Q147](../audit-2026-12/11-security-architecture.md#q147), [Q149](../audit-2026-12/11-security-architecture.md#q149)). Size caps and text hygiene are not privacy controls ([Q149](../audit-2026-12/11-security-architecture.md#q149)). The CKAN client has no typed fields for the author and maintainer contact fields of catalogue records (`crates/tn-ckan-client/src/models.rs:101-160`); it keeps them, with every other unmodelled field, in a flattened `extra` map (`crates/tn-ckan-client/src/models.rs:185-187`), and the dataset-metadata output type has no field that carries them (`crates/tn-ckan-server/src/server.rs:1626-1684`). They are therefore not returned, but this is a consequence of structure rather than a stated rule.

The repository's own recorded schema surveys show that some portal datasets carry columns that can hold names or contact details of identifiable people next to other values: project-owner columns beside subsidy amounts (`fixtures/ckan/openculture_datastore_schemas.json:40-61`), and a directory of regional libraries with director, telephone and e-mail columns (`fixtures/ckan/openculture_datastore_schemas.json:1881-1934`). The fixtures hold column names only. Whether those values refer to natural persons is not shown by the fixtures. The content of the Interior ministry's catalogue is not established, because the portal was unreachable from the audit network and no inventory of its columns exists in the repository.

External research for this audit identified the Tunisian instruments that may be relevant, among them the organic law on the protection of personal data of 27 July 2004 and its implementing decree of 2007, the 2016 law on access to information and the 2021 government decree on open public data, and identified interpretation questions that need a lawyer qualified in Tunisian law, among them whether relaying rows that identify natural persons is processing, who would be responsible for it (publisher, hosted operator or user), and whether relaying rows to a model provider outside Tunisia is a transfer. The research draws no conclusion, and neither does this record.

The servers are stateless; logs go to standard error and hold no portal payloads unless an operator opts in (`crates/tn-observability/src/logging.rs:17-45`). No written data-handling statement says what is kept, logged and cached ([Q151](../audit-2026-12/11-security-architecture.md#q151)).

All questions here are undecided. The problem: whether and how the product may relay rows that identify people is a legal and data-stewardship decision, and no code control can be designed correctly before it is made ([R-22](../audit-2026-12/architecture-risk-register.md#r-22)).

## Decision drivers

- Do not build filtering rules that encode a wrong legal reading.
- Avoid relaying personal data that the operator, publisher or user may not lawfully process, if that is the legal answer.
- Avoid suppressing public-interest information (for example office-holders or subsidy recipients) if publication makes it lawful to reuse, if that is the legal answer.
- Keep any control central and testable rather than per tool.

## Constraints and requirements

- Every legal interpretation requires qualified legal review; this record makes none.
- The servers are open-source software that anyone may run; the role of the software author, a hosted operator and an end user may differ, and that is itself one of the questions for counsel.
- Hosting and data-transfer infrastructure are out of scope; cross-border transfer is raised as a legal question only.
- Logs, audit events and usage records proposed in [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md) and [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md) are also data whose handling this posture must cover.

## Options considered

These options are set out for Legal Counsel and the Data Steward; this record does not choose among them.

**Option 1: relay as published, with a documented posture.** Treat publication on a government portal as the publisher's decision; relay rows verbatim; state the posture, the absence of filtering and an escalation path in the documents.

- Gains: no change to data; maximal fidelity to the source.
- Costs: depends entirely on the legal answer; if relaying is processing with obligations, the posture may be inadequate.

**Option 2: register-driven omission or redaction.** The Data Steward surveys datasets and keeps a classification register of person-level columns; a central hook in the row-assembly path omits or redacts listed columns, with a caveat saying so.

- Gains: targeted; testable; one enforcement point.
- Costs: the register must be maintained as portals change; incomplete coverage of uninventoried datasets; changes answers users may expect to be verbatim.

**Option 3: exclude datasets or sources.** Remove identified person-level datasets, or whole sources, from reach (for example with an operator deny list, see [ADR-0010](ADR-0010-caching-persistence-and-history.md)).

- Gains: simplest to reason about.
- Costs: coarse; may remove legitimate public-interest data.

**Option 4: aggregation thresholds or privacy-preserving transformations.**

- Gains: can reduce re-identification risk.
- Costs: alters source values, which conflicts with the source-faithful default proposed in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md); requires methodology and is not supported by any current component.

On inference attacks ([Q150](../audit-2026-12/11-security-architecture.md#q150)): the servers are stateless and cannot observe query patterns; the records propose controlling exposure at dataset level rather than building query-history analytics, as a position for the owners to confirm.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Recommended for Legal Counsel and the Data Steward to decide:

1. Legal Counsel answers those interpretation questions, as they apply to each role (software author, hosted operator, user), and decides the personal-data handling posture: classification, filtering, retention and escalation ([#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146)). Information counsel needs: the list of exposed sources and generic readers, the fixture evidence of person-level columns, and whether a hosted endpoint is planned (item 19 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).
2. In parallel, the Data Steward surveys portal datasets for person-level columns and records a classification register, because every option above needs that evidence ([#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230)).
3. The Security Owner writes a data-handling statement of what the servers keep, log and cache, and what operators must decide ([#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226)).
4. Only after the posture is decided, and only if it calls for one, the Technical Lead builds the central register-driven omit or redact hook ([#231](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/231)).

Rationale: the survey and the data-handling statement are useful under every legal answer and can proceed at once; any filtering code waits for counsel, so that a wrong rule is not built in.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it. This is an engineering posture only. It is not a legal conclusion, and it does not say whether relaying rows that identify people is lawful.

1. **Relay as published (Option 1), with the posture written down.** The servers return portal rows as the portal published them, under the existing size limits (`crates/tn-mcp-security/src/budget.rs:11-45`). They add nothing to a row: no enrichment, no lookup of a person in another source, and no joining of person-level data across sources. Option 4 (aggregation or transformation) is not taken, because it would change source values.
2. **No filtering hook for now (Option 2 deferred, Option 3 not taken).** No omit-or-redact hook is built, and no dataset or source is removed from reach, until a qualified legal review asks for one. The trigger to build is a written request from that review that names the datasets or columns concerned. The hook itself stays tracked as #231.
3. **Catalogue contact fields stay out of results, now as a stated rule.** The author, maintainer and contact fields of a catalogue record are not returned by the metadata tools. Today this holds because the dataset metadata output type, `DatasetDetail`, has no field for them (`crates/tn-ckan-server/src/server.rs:1626-1684`); the client keeps them only in a flattened `extra` map (`crates/tn-ckan-client/src/models.rs:185-187`). The rule is: a change that adds such a field to any output needs an explicit decision recorded in this record first.
4. **Keep nothing beyond the documented cache.** Servers store no query history and no results. Caches follow `docs/05-architecture/state-and-cache-policy.md`. The one disk cache is the opt-in INS catalogue (metadata only), set by `TN_INS_CACHE_DIR` (`crates/tn-ins-client/src/server.rs:378-392`); CKAN metadata and DataStore rows are not cached, except that the merged place listings built from them are held for five minutes (`docs/05-architecture/state-and-cache-policy.md`). Portal payloads are kept out of logs unless an operator sets `TN_LOG_UNTRUSTED=1` (`crates/tn-observability/src/logging.rs:17-45`). The same rule binds any log line, audit event or usage record added later, including those proposed for the remote edge: none may hold row content. No audit event or usage record exists in `crates/tn-mcp-remote` today.
5. **Survey first.** The dated register of datasets and columns that may hold person-level data goes ahead (#230). It uses four classes: no personal data, organisational contact, possible natural person, unknown. It records identifiers only, never personal values, and states what it did not examine.
6. **Data-handling statement goes ahead (#226).** It states what is kept, logged and cached, and adds the sentence that rows are relayed as published and that the application does not decide whether a row may be relayed.
7. **Inference attacks (Q150).** Exposure is controlled at dataset level through the register. No query-history analysis is built; the servers are stateless.
8. **Roles.** The posture above is the software author's engineering position. For a hosted operator or an end user the legal position is not stated. No qualified counsel has reviewed those roles, so the position for a hosted operator and for an end user is not stated.

## What stays open

- Whether relaying rows that identify natural persons counts as processing, who is responsible in each role (author, hosted operator, user), whether sending rows to a model provider abroad is a transfer, and what obligations on purpose, minimisation, retention and data-subject rights apply. Only a lawyer qualified in Tunisian law can answer. Status: not yet sent to counsel.
- Whether any dataset or column must be omitted, redacted or excluded. This depends on the register (#230) and on counsel.
- Whether the values in the columns seen in fixtures refer to natural persons. The fixtures hold column names only, and the Interior catalogue has never been inventoried.

Reconsider this posture if counsel's review is returned, if the register finds a dataset with person-level columns, if a complaint is received, if a hosted deployment is approved, or if aggregation features are approved.

Status: ACCEPTED IN PART. The engineering posture (relay as published, no enrichment or joining, nothing kept beyond the documented cache, no filtering hook yet) is decided; the legal questions stay open because only a qualified lawyer can answer them.

## Consequences and trade-offs

- Proceeding with the survey and statement now costs little and informs counsel.
- Waiting for counsel before filtering leaves current behaviour (verbatim relay) in place until the decision; that interim exposure is a risk-acceptance matter for the owners, recorded in [R-22](../audit-2026-12/architecture-risk-register.md#r-22).
- Option 2 or 3, if chosen, changes some answers and needs upkeep as portals publish new datasets.

## Affected components, contracts, questions and data domains

- Components: row-assembly paths in `crates/tn-ckan-server`, `crates/tn-tabular`, `crates/tn-html-crawl`; `crates/tn-observability` (logs); `crates/tn-mcp-remote` (any audit events).
- Contracts: a possible caveat for omitted or redacted columns; operator configuration for a deny list.
- Data domains: tabular rows and HTML tables on every portal; catalogue metadata contact fields; edge logs.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Privacy and legal: the subject of this record; nothing here is a legal conclusion.
- Tunisia-specific: the relevant instruments are Tunisian, and counsel's answer may differ for operators outside Tunisia and for transfers to AI providers abroad; both are among the questions for counsel.
- Compatibility: omitting a column from an existing result is a behaviour change to classify under [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md); a caveat announcing it is a minor addition.

## Validation

- Counsel's answers and the decided posture are recorded with date and owner.
- The classification register exists, names its survey scope and date, and is checked against fixtures.
- If a hook is built: a fixture-based conformance test proves listed columns never leave any row-returning tool, and that the caveat is present when they are omitted.
- The data-handling statement is published and matches the logging and cache code.

## Review this decision when

- Counsel's review is returned or the applicable law changes.
- A portal publishes a new dataset with person-level columns, or a complaint is received.
- A hosted or commercial deployment is approved ([ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md)).
- Analytical or aggregation features are approved ([ADR-0005](ADR-0005-query-and-analytical-execution-model.md)).

## Related work

- Gaps: [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#146](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/146), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#230](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/230), [#226](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/226), [#231](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/231).
- Risks: [R-22](../audit-2026-12/architecture-risk-register.md#r-22), [R-03](../audit-2026-12/architecture-risk-register.md#r-03).
- Code review and debt: [TD-003](../audit-2026-12/tech-debt-register.md#td-003).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md), [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md).
