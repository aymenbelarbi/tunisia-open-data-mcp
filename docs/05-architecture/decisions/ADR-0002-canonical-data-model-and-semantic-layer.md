# ADR-0002: Canonical data model and semantic layer

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Product Owner |
| Questions | [Q033](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q033), [Q034](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q034), [Q035](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q035), [Q036](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q036), [Q037](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q037), [Q039](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q039), [Q041](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q041), [Q042](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q042), [Q047](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q047), [Q063](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q063), [Q066](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q066), [Q068](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q068), [Q073](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q073), [Q098](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q098) |
| Decision issue | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first) |

## Context and problem

There is no canonical cross-source data model. A search of the Rust sources for "canonical", "unified" or "common schema" finds nothing ([Q033](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q033)). Each source family keeps its own shapes: the CKAN client keeps every field it does not model in a flattened `extra` map (`crates/tn-ckan-client/src/models.rs:183-187`), and DataStore columns are returned verbatim (`crates/tn-ckan-client/src/models.rs:359-362`). What is shared across sources is response vocabulary rather than content: the document identifier grammar (`crates/tn-mcp-common/src/id.rs:20-30`), a small `Place` shape for culture and transport places filled through pinned resource maps (`crates/tn-ckan-server/src/places.rs:163-185`), and a 24-entry governorate table with no codes (`crates/tn-mcp-common/src/governorates.rs:19-33`). Columns that a resource map does not map are dropped ([Q035](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q035)).

Values are passed as published: dates, units and currencies are not converted ([Q034](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q034)), and numeric coercion replaces every comma with a dot before parsing (`crates/tn-tabular/src/table.rs:43-49`), so a thousands-separated value such as "1,234" is read as 1.234 ([Q068](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q068), [CR-053](../audit-2026-12/code-review.md#cr-053)). Nulls are represented in three ways across families, and missing, suppressed and not-applicable values share no vocabulary ([Q047](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q047), [Q073](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q073)). The only cross-dataset join is the Interior ministry's administrative-division hierarchy, assembled at call time from four datasets and reporting disagreements rather than resolving them (`crates/tn-html-crawl/src/divisions.rs:288-300`). The compatibility policy says portal changes to result contents are drift, not version changes (`docs/01-program/COMPATIBILITY.md:274-285`), and it is not stated per tool which output fields are owned by the interface and which are source columns ([Q098](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q098)).

All twenty questions in the audit's canonical-data-model category, which this record and [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md) share, are recorded as undecided. The problem: without a recorded strategy, source-specific shapes keep accumulating, and consumers must interpret each source's numbers, dates and missing values themselves.

## Decision drivers

- Do not alter source meaning silently; the most serious confirmed defects are silent misreadings of numbers and tables ([R-01](../audit-2026-12/architecture-risk-register.md#r-01), [R-11](../audit-2026-12/architecture-risk-register.md#r-11)).
- Make cross-source questions possible where a shared key exists, without false merges.
- Keep curation cost proportionate to a small maintainer team ([R-17](../audit-2026-12/architecture-risk-register.md#r-17)).
- Keep the result contract stable under the tools-as-API policy ([ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).

## Constraints and requirements

- The repository's own rule against inventing schema fields, recorded in the target direction of the versioning answer for [Q098](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q098).
- Any reference data used for joins needs a named authority and refresh source first ([ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md)).
- Licence and attribution must survive any mapping ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- No persistent store exists; a canonical store would be a scope change governed by [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) and [ADR-0010](ADR-0010-caching-persistence-and-history.md).

## Options considered

**Option A: verbatim pass-through only (the current behaviour, written down).**

- Gains: no curation; no risk of lossy mapping; nothing new to maintain.
- Costs: callers meet mixed formats and three null forms; cross-source questions are left entirely to the client model; the silent number misreading remains a contract question.
- Not proposed alone, because it leaves the parsing ambiguities in [Q068](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q068) undecided.

**Option B: verbatim values plus a thin shared reference layer.** Keep source values verbatim by default, and add beside them a small set of shared, versioned references: geography codes, a period representation, unit and currency tags, language tags, and one vocabulary for missing, suppressed, not-applicable and unknown values. Relationships between datasets are expressed as fields on results, not as a stored link index.

- Gains: enables joins on stable keys where they exist; fixes the ambiguity in numbers and nulls by contract; additive to the envelope.
- Costs: a maintained reference asset with drift risk; parsers must carry both raw and parsed values.
- Proposed.

**Option C: full canonical schema.** Map every source onto a common entity model.

- Gains: strongest support for cross-source questions.
- Costs: high curation cost; requires source and legal verification of every mapping; risk of confident wrong merges; would likely need a store.
- Not proposed at this stage.

Sub-options inside Option B:

- Numbers: parse only unambiguous forms and caveat the rest (proposed in the records), or guess by locale (not proposed: it repeats today's defect in another form).
- Relationship model: fields on results (proposed) or a persisted link index (needs a store; deferred).
- Terminology: reference external standards plus a reviewed crosswalk of institutional differences (proposed by the Data Steward records), or invent an internal taxonomy (not proposed).

## Proposed decision and rationale

Proposed for the Product Owner, with the Data Steward deciding the vocabulary items and the Technical Lead the representation contract:

1. Adopt Option B as the model strategy: verbatim source values remain the default, and a thin shared reference layer is added beside them ((issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first)).
2. Give shared identity first to geography, then to institutions; other entity types only on demonstrated need ((issue pending: Decide the canonical-model strategy and which entity types receive shared identity first)). Geography authority is settled in [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md).
3. Express cross-dataset relationships as fields on results, not as a persisted index ((issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index)).
4. The Data Steward decides how terminology and code lists are standardised, by reference to external standards plus a reviewed crosswalk with explicit relation types ((issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources)), and decides cross-dataset semantics for the shared geography key, entity vocabulary, units and time basis ((issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources)).
5. The Data Steward defines one vocabulary for missing, suppressed, not-applicable and unknown values ((issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources)).
6. The Technical Lead writes the data-semantics contract (types, null handling, numeric coercion and precision, units, dates) with the rule that ambiguous numbers are rejected with a caveat rather than guessed, and records which output fields are interface-owned per tool ((issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Periods, units, currency and language tags returned as normalised companions beside verbatim source values), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields)).

Rationale: Option B keeps the property that protects source meaning today, while closing the confirmed ways numbers and missing values are misread. It is additive, so it fits the existing compatibility policy, and it can grow towards Option C later if the product boundary in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) widens.

## Consequences and trade-offs

Positive:

- Consumers get one meaning for nulls and one rule for numbers across families.
- Geography joins become possible on codes rather than on folded names.
- The confirmed silent numeric misreadings become explicit caveats.

Negative:

- Parsed-plus-raw values increase response size, which interacts with the token budget in [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md).
- A reference layer is a data asset that needs an owner and a refresh process.
- Rejecting ambiguous numbers turns some answers that look complete today into caveated answers.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-tabular` (cell parsing), `crates/tn-ckan-client` and `crates/tn-ckan-server` (rows, places), `crates/tn-ins-client` (series), `crates/tn-html-crawl` (Interior and Environment), `crates/tn-mcp-common` (envelope, governorates, identifiers).
- Contracts: output schemas pinned in `tests/conformance/golden/tool-schemas/`; the caveat vocabulary (`crates/tn-mcp-common/src/envelope.rs:16-79`).
- Data domains: catalogue metadata, tabular rows, statistics series, place lists, administrative divisions.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Compatibility: new optional fields and caveat tags are minor changes under `docs/01-program/COMPATIBILITY.md:149-185`; changing a field's type from text to number would be major, so parsed values go beside raw ones rather than replacing them.
- Migration: none for stored data, because nothing is stored.
- Performance: parsing once per cache fill rather than per call is proposed in the performance records ([Q198](../audit-2026-12/12-performance-architecture.md#q198)); no figures are claimed.
- Tunisia-specific: the portal captures kept as test fixtures contain comma decimals and space thousands separators (for example `"47,5"` and `"4 069 681"` in `fixtures/ckan/agridata_datastore_schemas.json`), French and Arabic month names, and the currency written as `Dt` or `DT` (`fixtures/ins/dimension_indicators_sample.xml`) or in millimes; the contract must name each form.

## Validation

- A localized fixture corpus covers comma decimals, thousands separators, Arabic and French dates and each null form, and tests fail first against today's code ((issue pending: Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates)).
- A conformance test asserts that every tool states its interface-owned fields.
- No result contains a parsed number whose raw form is ambiguous without a caveat.

## Review this decision when

- A cross-source question is reported by users that the reference layer cannot answer.
- The product boundary in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) is widened to a normalised service.
- A source publishes a machine-readable schema or code list that could replace a curated mapping.

## Related work

- Gaps: (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Periods, units, currency and language tags returned as normalised companions beside verbatim source values), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields), (issue pending: Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates).
- Risks: [R-01](../audit-2026-12/architecture-risk-register.md#r-01), [R-11](../audit-2026-12/architecture-risk-register.md#r-11), [R-10](../audit-2026-12/architecture-risk-register.md#r-10).
- Code review and debt: [CR-053](../audit-2026-12/code-review.md#cr-053), [CR-009](../audit-2026-12/code-review.md#cr-009), [TD-010](../audit-2026-12/tech-debt-register.md#td-010).
- Existing issues: [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md), [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md).
