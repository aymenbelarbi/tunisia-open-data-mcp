# ADR-0002: Canonical data model and semantic layer

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | [Q033](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q033), [Q034](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q034), [Q035](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q035), [Q036](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q036), [Q037](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q037), [Q039](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q039), [Q041](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q041), [Q042](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q042), [Q047](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q047), [Q063](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q063), [Q066](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q066), [Q068](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q068), [Q073](../audit-2026-12/06-data-representation-query-model-and-analytical-execution.md#q073), [Q098](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q098) |
| Decision issue | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first |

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

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Product Owner, with the Data Steward deciding the vocabulary items and the Technical Lead the representation contract:

1. Adopt Option B as the model strategy: verbatim source values remain the default, and a thin shared reference layer is added beside them ([#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122)).
2. Give shared identity first to geography, then to institutions; other entity types only on demonstrated need ([#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122)). Geography authority is settled in [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md).
3. Express cross-dataset relationships as fields on results, not as a persisted index ([#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124)).
4. The Data Steward decides how terminology and code lists are standardised, by reference to external standards plus a reviewed crosswalk with explicit relation types ([#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123)), and decides cross-dataset semantics for the shared geography key, entity vocabulary, units and time basis ([#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123)).
5. The Data Steward defines one vocabulary for missing, suppressed, not-applicable and unknown values ([#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123)).
6. The Technical Lead writes the data-semantics contract (types, null handling, numeric coercion and precision, units, dates) with the rule that ambiguous numbers are rejected with a caveat rather than guessed, and records which output fields are interface-owned per tool ([#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233), [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203)).

Rationale: Option B keeps the property that protects source meaning today, while closing the confirmed ways numbers and missing values are misread. It is additive, so it fits the existing compatibility policy, and it can grow towards Option C later if the product boundary in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) widens.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Strategy: Option B.** Source values stay verbatim by default. A thin shared reference layer sits beside them. A normalised value always travels next to the raw source value and never replaces it. Option A alone leaves the number and null questions open. Option C is not taken: it would likely need a store, and every mapping would need source and legal checking.
2. **Owner of the layer.** The repository maintainer owns and reviews the reference files. A change is a reviewed pull request that names the source and the retrieval date.
3. **Shared identity, in this order.**
   - (a) Administrative units: the 24 governorates first, then delegations where the chosen source lists them. Identifier: the statistics institute's administrative-unit code, with the ISO 3166-2:TN code beside it where one exists, as recommended in option G1 of [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md). The authority and its edition are settled there and in #125. Results carry the code beside the source's own name. Owner: the repository maintainer.
   - (b) Institutions: deferred. No identifier exists today; institutions are CKAN organisation text. Work starts only when a reported question cannot be answered without them, for example finding the original publisher of a harvested catalogue copy. The portals' organisation names would then be kept as aliases.
   - (c) Companies, suppliers, contracts, budgets, projects and administrative decisions: out of v1. No source for them is built. Each needs a reconnaissance entry and a personal-data and licence review first.
4. **Relationships: fields on results.** A relation is a code carried on an existing result field, checked by fixture tests and queried through an existing filter. There is no persisted link index, and the server stays stateless. New relations are keyed by code, never by folded name. The existing division join stays as built and keeps reporting source disagreements. The first relation is the place code on geographic rows.
5. **Terminology.** External standards are adopted by reference: the statistics institute's administrative classification, ISO 3166-2, ISO 4217 for currency and BCP 47 language tags. One small glossary file, `docs/07-reference/glossary.md`, lists each term with its source institution, a definition reference and a retrieval date. No national taxonomy is authored here.
6. **Crosswalk.** Differences between institutions go in one file, `docs/07-reference/crosswalk.md`. Each entry has: the two terms, their sources, one relation (`exact`, `broader`, `narrower`, `related`, `not-equivalent`), an evidence reference, the reviewer, and a status (`reviewed` or `unresolved`). The rule is: never equate, always map. First entries: the two climate temperature vocabularies (`Température` and `HC Air temperature`), as `related`; and the two Interior delegation datasets (264 listed, 274 counted), as `related` with status `unresolved`.
7. **Harmonisation scope.** Unit conversion, currency conversion, picking one of several units, period harmonisation and aggregation are out of scope. A normalised companion is added only for a source form listed in the data-semantics reference; otherwise there is no companion and the raw value stays.
8. **Value states.** Five states: `missing` (no field, no row, or a JSON null), `empty` (present and blank: a blank cell, blank text, an empty INS set), `not_applicable`, `suppressed`, and `unknown` (a marker the source writes whose meaning it does not document, such as `n/a`, `N/A`, `null` or `-`). A value that is not an ordinary value carries a `value_state` field with one of these names, beside its raw text; an ordinary value carries no state. A marker maps to `not_applicable` or `suppressed` only when the source documents that meaning. No such source documentation is recorded in this repository and no code recognises such a marker, so neither state is emitted yet. The climate tool stops writing the literal `unknown` as a unit; a missing unit becomes an explicit absent value (#233).
9. **Numbers.** Only unambiguous forms are parsed, for example `47,5`, `30.5` and `4 069 681`. A comma followed by exactly three digits, as in `1,234`, is ambiguous: it is returned as text with a caveat, never guessed. The raw text is always kept.

What stays open:

- The current legal count of delegations (264 or 274). The decrees that would settle it were not found; it needs qualified legal review before any figure is asserted.
- Which edition of the geography authority is current, the licence of any code list, and the ISO 3166-2:TN codes, which were confirmed only through secondary sources. These go to #125 and to qualified legal review.
- Whether any source documents a suppression or not-applicable marker. The fixture survey in the value-state work will show it.
- Institution identity and every other entity type, until a need is shown.

Reconsider if a cross-source question is reported that the reference layer cannot answer, if a source publishes its own machine-readable code list, or if the product boundary in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) widens to a normalised service.

Status: ACCEPTED. Option B is taken for strategy, entity order, relationships, terminology, crosswalk, value states and numbers. The geography authority and edition stay with ADR-0003 and #125; the current legal delegation count stays open for qualified legal review.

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

- A localized fixture corpus covers comma decimals, thousands separators, Arabic and French dates and each null form, and tests fail first against today's code ([#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232)).
- A conformance test asserts that every tool states its interface-owned fields.
- No result contains a parsed number whose raw form is ambiguous without a caveat.

## Review this decision when

- A cross-source question is reported by users that the reference layer cannot answer.
- The product boundary in [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) is widened to a normalised service.
- A source publishes a machine-readable schema or code list that could replace a curated mapping.

## Related work

- Gaps: [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#234](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/234), [#203](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/203), [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232).
- Risks: [R-01](../audit-2026-12/architecture-risk-register.md#r-01), [R-11](../audit-2026-12/architecture-risk-register.md#r-11), [R-10](../audit-2026-12/architecture-risk-register.md#r-10).
- Code review and debt: [CR-053](../audit-2026-12/code-review.md#cr-053), [CR-009](../audit-2026-12/code-review.md#cr-009), [TD-010](../audit-2026-12/tech-debt-register.md#td-010).
- Existing issues: [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md), [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md).
