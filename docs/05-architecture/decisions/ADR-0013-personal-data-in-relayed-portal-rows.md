# ADR-0013: Personal data in relayed portal rows

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Legal Counsel |
| Questions | [Q147](../audit-2026-12/11-security-architecture.md#q147), [Q148](../audit-2026-12/11-security-architecture.md#q148), [Q149](../audit-2026-12/11-security-architecture.md#q149), [Q150](../audit-2026-12/11-security-architecture.md#q150), [Q151](../audit-2026-12/11-security-architecture.md#q151), [Q152](../audit-2026-12/11-security-architecture.md#q152), [Q153](../audit-2026-12/11-security-architecture.md#q153), [Q248](../audit-2026-12/11-security-architecture.md#q248) |
| Decision issue | (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients) |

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

Recommended for Legal Counsel and the Data Steward to decide:

1. Legal Counsel answers those interpretation questions, as they apply to each role (software author, hosted operator, user), and decides the personal-data handling posture: classification, filtering, retention and escalation ((issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients)). Information counsel needs: the list of exposed sources and generic readers, the fixture evidence of person-level columns, and whether a hosted endpoint is planned (item 19 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).
2. In parallel, the Data Steward surveys portal datasets for person-level columns and records a classification register, because every option above needs that evidence ((issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage)).
3. The Security Owner writes a data-handling statement of what the servers keep, log and cache, and what operators must decide ((issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide)).
4. Only after the posture is decided, and only if it calls for one, the Technical Lead builds the central register-driven omit or redact hook ((issue pending: One register-driven hook omits or masks designated person-level columns in every row-returning tool)).

Rationale: the survey and the data-handling statement are useful under every legal answer and can proceed at once; any filtering code waits for counsel, so that a wrong rule is not built in.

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

- Gaps: (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide), (issue pending: One register-driven hook omits or masks designated person-level columns in every row-returning tool).
- Risks: [R-22](../audit-2026-12/architecture-risk-register.md#r-22), [R-03](../audit-2026-12/architecture-risk-register.md#r-03).
- Code review and debt: [TD-003](../audit-2026-12/tech-debt-register.md#td-003).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md), [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md).
