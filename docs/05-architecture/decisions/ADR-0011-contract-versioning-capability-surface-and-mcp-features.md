# ADR-0011: Contract versioning, capability surface and MCP feature adoption

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | PROPOSED |
| Date | 2026-12-12 |
| Decision owner | Technical Lead |
| Questions | [Q009](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q009), [Q010](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q010), [Q011](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q011), [Q012](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q012), [Q013](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q013), [Q014](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q014), [Q015](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q015), [Q087](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q087), [Q089](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q089), [Q096](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q096), [Q097](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q097), [Q099](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q099), [Q136](../audit-2026-12/11-security-architecture.md#q136), [Q137](../audit-2026-12/11-security-architecture.md#q137), [Q138](../audit-2026-12/11-security-architecture.md#q138), [Q174](../audit-2026-12/11-security-architecture.md#q174), [Q184](../audit-2026-12/12-performance-architecture.md#q184) |
| Decision issue | (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas) |

## Context and problem

The tool surface is declared the public API and is versioned with semantic-versioning rules: a renamed or removed tool, a new required input, a removed or retyped output field and a removed enum variant are major changes; a new tool, optional field or enum variant is minor (`docs/01-program/COMPATIBILITY.md:149-185`). A four-step breaking-change procedure is documented: land the new beside the old, mark the old deprecated in its description, ship at least one minor release with both, then remove in the next major with a migration note (`docs/01-program/COMPATIBILITY.md:342-352`). Change detection uses golden files in `tests/conformance/golden/`, compared by `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` and `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record`. Each server's tool list has a byte budget enforced by `tests/conformance/tests/protocol.rs::every_tool_list_fits_its_budget`. The surface is static and marked cacheable for five minutes; no server declares `listChanged` (`docs/01-program/COMPATIBILITY.md:60-67`).

Gaps in what is versioned: the document identifier grammar (`crates/tn-mcp-common/src/id.rs:20-30`) and the meaning of query arguments have no row in the versioning table, and a description rewording is a patch, so a semantic change can ship as a patch ([Q096](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q096)). No deprecation marker exists in code and none has been exercised; no release has been published, so the policy has never run against a published baseline ([Q097](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q097); [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55)). Schema goldens cover four of the binaries; the single-portal binaries are pinned by name only ([Q099](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q099), [CR-063](../audit-2026-12/code-review.md#cr-063)).

Capability surface: servers are organised source first (one binary per source family), with generic operations inside, nine portal-bound task tools, and a generic `search` and `fetch` pair; no document states this as a principle, a granularity rule or a naming vocabulary ([Q009](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q009) to [Q012](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q012)). The bundled server is near its tool-list budget, and no growth policy says whether to split, page or defer when it is reached ([Q184](../audit-2026-12/12-performance-architecture.md#q184)).

MCP features: every server prefers protocol revision 2026-07-28 and serves older revisions from 2024-11-05 through `initialize`, a preference rather than a floor (`crates/tn-mcp-common/src/identity.rs:9-19`); HTTP with server-sent events is closed by documented decision (`docs/01-program/TRANSPORTS.md:33-37`; [Q087](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q087)). Only the tools capability is declared (`crates/tn-mcp-common/src/identity.rs:96`); resources, prompts, completions, tasks, sampling, elicitation and roots are absent, and unadvertised list methods answer method-not-found ([Q089](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q089), [Q014](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q014)). Item 23 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (protocol floor and whether moving validation failures from protocol errors to tool results is minor or major) is unticked. Epic [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) lists resources, prompts and completions, with no owner decision recorded. No rule says what security review a new capability or material change needs ([Q136](../audit-2026-12/11-security-architecture.md#q136), [Q174](../audit-2026-12/11-security-architecture.md#q174)).

The problem: the versioning policy is strong where it exists, but its edges (identifiers, semantics, deprecation, protocol floor), the design rules for the capability surface, and the rule for adopting new MCP features are undecided, so the next change is decided by precedent ([R-16](../audit-2026-12/architecture-risk-register.md#r-16), [R-21](../audit-2026-12/architecture-risk-register.md#r-21)).

## Decision drivers

- Clients and models depend on stable names, schemas, identifiers and meanings.
- Detect breaking changes mechanically rather than by memory.
- Keep the surface small enough for clients to load and for models to choose among tools.
- Adopt optional MCP features only where they add measured value and can be tested and secured.

## Constraints and requirements

- The first release number (item 8 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) is the baseline against which any release check compares.
- Client support for optional MCP features is uneven, so any addition must be additive; tools remain the required path.
- Any new capability passes through the same sanitisation and read-only guards ([ADR-0009](ADR-0009-handling-untrusted-portal-content.md)).

## Options considered

**Versioning scope ([Q096](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q096), [Q097](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q097), [Q099](../audit-2026-12/09-evolution-versioning-and-extensibility.md#q099)).**

- Option V1: complete the existing table with rows for the identifier grammar (adding a portal or kind is minor; changing segment shape is major) and query semantics (a changed meaning of an existing argument is major even when the schema is unchanged); mechanise the deprecation text and a release-time check that golden differences against the previous tag have changelog entries; extend schema goldens to every binary. Proposed in the records.
- Option V2: per-tool contract version fields. Cheaper to check per call; duplicates the package version. Not proposed.

**Capability-surface principles ([Q009](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q009) to [Q013](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q013), [Q184](../audit-2026-12/12-performance-architecture.md#q184)).**

- Option S1: record the existing layered principle (source binary, generic operations, evidence-gated task tools, search and fetch adapter), granularity criteria, the verb vocabulary and the reuse boundary; add a new-tool overlap checklist; prefer splitting servers over raising the size budget. Proposed.
- Option S2: a flat cross-source namespace. Reduces duplication but renames tools, which is a major change; deferred until evaluation evidence exists.

**Optional MCP features ([Q014](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q014), [Q015](../audit-2026-12/02-capability-architecture-and-mcp-surface.md#q015), [Q089](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q089)).**

- Option F1: tools only for v1, written down, with a protocol-feature table showing what a client observes. Lowest risk.
- Option F2: add resource templates for datasets and statistics cubes, a few workflow prompts and argument completions, additively. Gains stable dataset identifiers and guided workflows; costs test burden, a new security surface ([Q137](../audit-2026-12/11-security-architecture.md#q137)) and uneven client support.
- The choice between F1 and F2 is the Product Owner's.

**Protocol floor ([Q087](../audit-2026-12/08-mcp-protocol-client-interoperability-and-developer-experience.md#q087)).** Keep "preference, no floor", or set a floor revision and a retirement rule. The owner's choice (item 23 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).

**New-capability rule ([Q136](../audit-2026-12/11-security-architecture.md#q136) to [Q138](../audit-2026-12/11-security-architecture.md#q138), [Q174](../audit-2026-12/11-security-architecture.md#q174)).** Require a security decision and a tripwire test before any new MCP capability, and define review by change class; or rely on existing CI checks only.

## Proposed decision and rationale

Proposed for the Technical Lead, with the Product Owner and Security Owner deciding their parts:

1. Adopt option V1: add the identifier-grammar and query-semantics rows to the versioning table ((issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas)); mechanise deprecation and the release-time changelog check ((issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note)); extend goldens to all binaries ((issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries)).
2. Adopt option S1 as the written capability-surface principle, with a catalogue-growth policy that prefers splitting servers over raising the budget ((issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas)); add the overlap checklist and a consistency test between `search`/`fetch` and the typed tools ((issue pending: New-tool overlap review and a test that search and fetch return the same facts as the typed tools)).
3. The Product Owner decides between F1 and F2 and records the v1 feature boundary, with written criteria for tool versus resource versus prompt ((issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions)). The records lean towards recording F1 for v1 and evaluating F2 under [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
4. The repository owner decides the protocol floor and revision-retirement rule (item 23 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)), and the Technical Lead records it ((issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions)).
5. The Security Owner records the rule that any new MCP capability (resources, prompts, subscriptions, sampling, elicitation, roots) needs a security decision and a tripwire test ((issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes)), and the security review required before releasing new capabilities or material changes ((issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes)).

Rationale: the policy and its golden-file gate already work; extending them to identifiers and meaning closes the route by which a breaking change can ship as a patch. Writing down the surface principle costs little and gives the next tool a rule.

## Consequences and trade-offs

Positive:

- Semantic and identifier changes become visible in version numbers.
- Deprecations become machine-checkable before the first release.
- Feature adoption is deliberate and tested.

Negative:

- More goldens raise review cost on each accepted change.
- Classifying semantic changes as major may force major releases more often.
- Staying tools-only forgoes stable resource identifiers and argument completion until F2 is approved.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (identity, surface, identifiers), `tests/conformance/` (goldens, protocol tests), every binary under `servers/`.
- Contracts: `docs/01-program/COMPATIBILITY.md`, the golden files, `CHANGELOG.md`.
- Data domains: none directly.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: new capabilities add method and identifier attack surface; the new-capability rule exists to gate it.
- Compatibility: the core of this record; the first published release becomes the baseline for every later check.
- Performance: the tool-list size budget is a context-cost control; the growth policy keeps it.
- Migration: none until the first release; afterwards the four-step procedure applies.

## Validation

- The versioning table has identifier and semantics rows, and a test checks the deprecation text convention.
- A release check fails when a golden difference against the previous tag has no changelog entry.
- Schema goldens exist for every binary under `servers/`.
- If F2 is approved: each new capability has a tripwire test and passes the sanitisation sweep.

## Review this decision when

- The first release is published.
- A new MCP specification revision changes required behaviour or deprecates a used feature.
- The bundled server's tool list reaches its size budget.
- A client evaluation shows measurable benefit from resources, prompts or completions.

## Related work

- Gaps: (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: New-tool overlap review and a test that search and fetch return the same facts as the typed tools), (issue pending: COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test).
- Risks: [R-16](../audit-2026-12/architecture-risk-register.md#r-16), [R-21](../audit-2026-12/architecture-risk-register.md#r-21), [R-14](../audit-2026-12/architecture-risk-register.md#r-14).
- Code review and debt: [CR-063](../audit-2026-12/code-review.md#cr-063), [TD-023](../audit-2026-12/tech-debt-register.md#td-023), [TD-022](../audit-2026-12/tech-debt-register.md#td-022).
- Existing issues: [#55](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/55), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#77](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/77), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0009](ADR-0009-handling-untrusted-portal-content.md).
