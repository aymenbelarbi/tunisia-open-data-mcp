# ADR-0001: Product boundary and supported operating modes

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Product Owner |
| Questions | [Q001](../audit-2026-12/01-product-boundary-and-value-proposition.md#q001), [Q002](../audit-2026-12/01-product-boundary-and-value-proposition.md#q002), [Q003](../audit-2026-12/01-product-boundary-and-value-proposition.md#q003), [Q004](../audit-2026-12/01-product-boundary-and-value-proposition.md#q004), [Q005](../audit-2026-12/01-product-boundary-and-value-proposition.md#q005), [Q006](../audit-2026-12/01-product-boundary-and-value-proposition.md#q006), [Q007](../audit-2026-12/01-product-boundary-and-value-proposition.md#q007), [Q021](../audit-2026-12/03-source-integration-and-data-acquisition.md#q021), [Q090](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q090), [Q095](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q095), [Q100](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q100), [Q101](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q101), [Q102](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q102) |
| Decision issue | (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model) |

## Context and problem

The repository ships read-only MCP (Model Context Protocol) servers that fetch Tunisian government data from public portals at call time and hand it to an AI assistant, which writes the answer. The README states this division of labour directly (`README.md:158-168`). Every structured tool result is a `ResultEnvelope` with `data`, `source`, `caveats` and `warnings` (`crates/tn-mcp-common/src/envelope.rs:300-318`). The server advertises the tools capability only (`crates/tn-mcp-common/src/identity.rs:96`). General tools work on any configured CKAN portal (CKAN is the open-data catalogue software behind four of the sources), and nine tools are bound to one named portal in `PORTAL_TOOLS` (`crates/tn-ckan-server/src/server.rs:236-246`). Two operating modes exist: standard input and output (stdio) by default, and Streamable HTTP ("remote mode") selected by configuration, guarded by a shared bearer token or an explicit public mode (`crates/tn-mcp-remote/src/auth.rs:40-54`, `docs/01-program/TRANSPORTS.md:28-37`).

What is missing is a recorded product definition. No document names the primary consumer, the unit of value, the in-scope and out-of-scope workflows, or the rule separating source-faithful values from derived ones ([Q001](../audit-2026-12/01-product-boundary-and-value-proposition.md#q001), [Q003](../audit-2026-12/01-product-boundary-and-value-proposition.md#q003), [Q005](../audit-2026-12/01-product-boundary-and-value-proposition.md#q005)). Values are kept verbatim by documented per-case choices (climate units in `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-126`; no normalisation across the Interior ministry's datasets in `docs/01-program/COMPATIBILITY.md:530-536`), while distances, the merged administrative hierarchy and assembled statistics series are derived, and nothing in the envelope says which is which ([Q006](../audit-2026-12/01-product-boundary-and-value-proposition.md#q006), [Q007](../audit-2026-12/01-product-boundary-and-value-proposition.md#q007)). The source set is compiled in and new sources are an open owner question (item 26 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68); [Q021](../audit-2026-12/03-source-integration-and-data-acquisition.md#q021)). Which clients are v1 targets is open (item 29 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68); [Q090](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q090)), and so is whether third parties may extend the product ([Q101](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q101), [Q102](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q102)).

The problem this record addresses: the coherent behaviour of the code is precedent, not a stated rule, so roadmap items in [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80) and [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) have no criterion for what belongs in the product.

## Decision drivers

- A stated criterion for admitting new sources, tools and capabilities, so that growth is chosen rather than accidental ([R-15](../audit-2026-12/architecture-risk-register.md#r-15)).
- Preservation of what the code already does well: provenance on every structured answer, no write path, verbatim source values where they are ambiguous.
- Clarity for consumers about which values are source facts and which are calculated or merged ([Q007](../audit-2026-12/01-product-boundary-and-value-proposition.md#q007)).
- A bounded support promise: which operating modes and which clients the project commits to test ([R-21](../audit-2026-12/architecture-risk-register.md#r-21)).
- The project's security stance that portal hostnames are a security control and are not runtime configuration (`docs/01-program/COMPATIBILITY.md:328-334`).

## Constraints and requirements

- Read-only by construction, enforced by `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal`. This record does not propose changing it.
- No release has been published (issue [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55)), so no user base can be observed; any statement about who uses the product is an assumption until a release exists.
- Commercial restriction of capabilities is a separate decision for the Commercial Owner ([ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md)); this record assumes universal access unless that record decides otherwise.
- Hosting, deployment and network design are out of scope; remote mode is described here only as an application-level operating mode.

## Options considered

**Option A: provenance-first access and lookup layer (the behaviour the code already has).** The unit of value is a cited, bounded fragment of source data (a dataset record, a table window, a statistics series or a place list) in the shared envelope. Domain lookups are admitted only where a source's shape justifies them. Interpretation stays with the client model.

- Gains: matches the code, so the cost is mostly writing it down; keeps the stateless, read-only design; keeps the evidence-gated tool ledger in `docs/01-program/COMPATIBILITY.md` meaningful.
- Costs: cross-source questions remain the client's job; the product competes on breadth and honesty rather than on analysis.
- Proposed as the default for the owner to confirm, because it requires no architectural change and the answer records for [Q001](../audit-2026-12/01-product-boundary-and-value-proposition.md#q001) and [Q005](../audit-2026-12/01-product-boundary-and-value-proposition.md#q005) describe it as the de facto product.

**Option B: normalised cross-portal data service.** Add a shared reference layer and normalised views, so one question can span sources.

- Gains: answers that today need several calls and model-side reconciliation.
- Costs: depends on the canonical-model and reference-data decisions in [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md) and [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md), and adds curation and licence obligations ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Not proposed as the starting point; it can be adopted incrementally after Option A if those records are accepted.

**Option C: analytical engine or domain-intelligence product.** Server-side aggregation, joins and derived indicators.

- Gains: richer answers per call.
- Costs: a local engine or store, new failure modes and methodology governance; see [ADR-0005](ADR-0005-query-and-analytical-execution-model.md).
- Not proposed without evidence of demand.

**Option D: pure access layer with no domain lookups.**

- Gains: smallest surface and least drift exposure.
- Costs: loses the portal-specific tools that the tool ledger justified individually.
- Not proposed.

Operating modes, considered separately:

- Keep both stdio and remote mode, with stdio as the default (current behaviour). Proposed.
- Keep the single-portal binaries beside the bundled server. Current behaviour after item 17 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) was acted on; whether an aggregated default server replaces them is item 18 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) and stays with the owner.

Extension model ([Q101](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q101), [Q102](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q102)):

- Composition at the MCP layer: third parties publish their own servers following the envelope, caveat and identifier conventions. Proposed by the answer records; costs a published external conformance profile that becomes a compatibility surface.
- In-process plugins: rejected in the answer records because they would share an address space with the sanitisers and the host allowlist.
- No extension at all: simplest, and the de facto state today.

## Proposed decision and rationale

Proposed for the Product Owner to approve or replace:

1. Record Option A as the product definition: a read-only, provenance-first access and lookup layer over Tunisian public-sector sources, whose primary unit of value is a cited, bounded fragment of source data. Name the primary consumer (an AI assistant acting for a person) and an explicit non-goal list (writes, server-generated interpretation, cross-source analytics) ((issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model)).
2. Adopt a boundary rule: raw-reading tools return source values verbatim; any transformation, calculation or merge is named in the tool description and marked in the result; interpretation stays with the client ((issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model)). The machine-readable marker is engineering work that follows ((issue pending: Results declare which returned fields are source, normalised, calculated or inferred values)).
3. Keep a table classifying every tool as platform (works on any portal of its kind) or domain (bound to one source), beside the golden tool list, and let the Product Owner nominate the strategic domain tools ((issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model)).
4. Keep the seven built sources as the v1 scope and admit a new source only after a recorded reconnaissance entry and an owner priority call; the owner also decides whether non-government sources are acceptable ((issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model)).
5. Keep stdio as the default mode and remote mode as an option; name the v1 client and transport targets and who records dated client verification ((issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers)); decide how the generic `search` and `fetch` tools behave when several family servers are installed together ((issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers)).
6. Choose the extension model: composition at the MCP layer, or no extension. In-process plugins are not proposed ((issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model)).

Rationale: Option A is what the code does, so accepting it costs documentation, not redesign, and it gives every later record a criterion to test proposals against. The other options remain open as explicit later steps rather than drifting in through individual tools.

## Consequences and trade-offs

Positive:

- New tools and sources get an admission test; the roadmap epics gain a prioritisation criterion.
- Consumers can tell source facts from derived values once the marker exists.
- The non-goal list makes refusals explainable to users.

Negative:

- A written boundary makes some future requests explicit refusals rather than quiet additions.
- The value-class marker changes the tools-as-API contract; under `docs/01-program/COMPATIBILITY.md:149-185` an added optional field is a minor change, but it must be applied consistently across server families whose dispatch and envelope code is copied ([TD-022](../audit-2026-12/tech-debt-register.md#td-022)).
- Choosing composition for extensions creates a published conformance profile that must be versioned ([ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (envelope, identity), `crates/tn-ckan-server` (portal-bound tools), every binary under `servers/`, `crates/tn-mcp-remote` (operating mode).
- Contracts: the result envelope, the golden tool surface in `tests/conformance/golden/`, the tool ledger in `docs/01-program/COMPATIBILITY.md`.
- Questions: those in the header table.
- Data domains: all built sources (national and sector CKAN portals, the national statistics institute, the Interior and Environment ministries).

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: the proposal keeps read-only construction and compiled-in hostnames; it adds no attack surface.
- Compatibility: recording the definition changes no interface. The derived-value marker is an additive envelope field, classified as minor by the existing policy.
- Tunisia-specific: the source scope is Tunisian public bodies; admitting a non-government source (for example a boundary dataset for the geography spine named in item 26 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) is an owner decision with licence implications ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).

## Validation

- The product definition and non-goal list exist in a document linked from `docs/01-program/ARCHITECTURE.md` and from [#67](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/67).
- Each tool appears in the platform-or-domain table, and a conformance test fails when a tool is added to the golden surface without a row.
- A property test asserts that source columns returned by raw-reading tools are unmodified apart from documented sanitisation.
- Every derived field in a result is marked, checked by a conformance test once the marker exists.

## Review this decision when

- A release is published and real usage shows a dominant workflow that the definition does not cover.
- The owner approves analytical scope in [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) or a commercial model in [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md).
- A third party asks to publish a compatible server or connector.
- A new source is proposed that is not a Tunisian public body.

## Related work

- Gaps: (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Results declare which returned fields are source, normalised, calculated or inferred values), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model).
- Risks: [R-15](../audit-2026-12/architecture-risk-register.md#r-15), [R-21](../audit-2026-12/architecture-risk-register.md#r-21).
- Existing issues: [#67](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/67), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#80](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/80), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md), [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md), [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md).
