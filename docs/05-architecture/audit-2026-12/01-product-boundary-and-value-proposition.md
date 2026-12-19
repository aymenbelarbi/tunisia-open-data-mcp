# 1. Product boundary and value proposition

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q001 to Q008: 8 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category decides what the product is: which unit of value it delivers, for whom, which workflows are in and out of scope, where the line between source-faithful data and derived data falls, how platform capabilities differ from domain capabilities, and whether any capability is ever restricted by customer or use case. It records what the repository shows about each of these and which of them have been decided by a person. It does not design tools or capabilities (category 2) and does not decide commercial access, pricing or entitlement mechanics (category 10). It answers questions [Q001](#q001) to [Q008](#q008).

What this category leaves to its neighbours:

- Tool contracts, schemas and naming of individual capabilities: category 2.
- Canonical data models and cross-source reconciliation: categories 4 and 5, including source licence and reuse terms ([Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059)).
- Commercial packaging, hosted service and monetisation: category 10 ([Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103) to [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105)).
- Transport, authentication and rate limiting mechanics: the remote-mode material in the security and transport categories.

## Current-state architecture

Fact only. The product is a set of read-only MCP (Model Context Protocol) servers that fetch Tunisian government data from portals at call time and hand it to an AI assistant; the assistant writes the answer. The README states this directly: the program "tidies up what comes back" and hands it over "with the source URL and any warnings attached", and "Your assistant writes the answer" (`README.md:158-168`). Counts of servers and tools are carried by the record for [Q001](#q001).

Responsibilities, by layer:

- Result shape. Every tool result is a `ResultEnvelope` holding `data`, a `source` record, structured `caveats` and plain-sentence `warnings` (`crates/tn-mcp-common/src/envelope.rs:300-318`). The `Caveat` enum carries the typed conditions such as stale cache and truncation (`crates/tn-mcp-common/src/envelope.rs:16-79`). The architecture document states that the envelope, error taxonomy, dispatch, transport entry point and HTTP client are identical across all eight binaries, and that no write operation exists (`docs/01-program/ARCHITECTURE.md:27-39`). The `search` and `fetch` tools deliberately use a different shape ([Q005](#q005)).
- Advertised surface. The server advertises tools only; the capabilities builder enables nothing else (`crates/tn-mcp-common/src/identity.rs:96`).
- Raw access versus domain lookups. General tools work on any CKAN portal; nine domain tools are bound to a named portal in `PORTAL_TOOLS` (`crates/tn-ckan-server/src/server.rs:236-246`). Single-portal binaries expose only the tools their portal serves ([Q004](#q004)).
- Light transformation. Column types are inferred by sampling, and column names are kept as they appear in the file (`crates/tn-ckan-server/src/rows.rs:192-200`). Distance ordering uses a haversine function (`crates/tn-ckan-server/src/places.rs:222-236`). INS series leave the server only through `AttributedSeries::build`, which fails unless every observation has an attribution (`crates/tn-ins-client/src/observations.rs:1102-1137`), and the unit test `crates/tn-ins-client/src/server.rs::no_tool_can_emit_an_observation_without_attribution` pins the tool output to that type. The bare `Observation` struct carries no attribution field (`crates/tn-ins-client/src/observations.rs:142-161`), so the crate comment saying the observation type is unconstructable without one (`crates/tn-ins-client/src/lib.rs:68-69`) is looser than the code.
- Source fidelity by documented choice. Climate units are returned as the portal gives them (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-126`), and nothing is normalised across the interior portal's datasets (`docs/01-program/COMPATIBILITY.md:530-536`). The contributor guide names the failure modes the project cares about most, such as partial crawls shown as complete and stale data shown as current (`CONTRIBUTING.md:47-57`).
- Access. Remote mode accepts any token from a list of interchangeable bearer tokens, or a public mode (`crates/tn-mcp-remote/src/auth.rs:40-54`). Multi-tenant isolation, per-client rate limiting and OAuth 2.1 are documented as not implemented (`docs/01-program/TRANSPORTS.md:72-78`, `crates/tn-mcp-remote/src/lib.rs:56-65`). The deployment guide forbids several tenants in one process (`docs/04-ops-reference/DEPLOYMENT.md:312-322`).

What does not exist, and how that was checked. No document names a persona, target audience or customer (a search of the README, `docs/01-program`, `docs/00-index`, `CONTRIBUTING.md` and `Claude.md`, recorded under [Q001](#q001) and [Q003](#q003)). No MCP prompts or resources are advertised, and no sampling or elicitation call exists (a search of `crates` and `servers`, recorded under [Q002](#q002) and [Q007](#q007)). No entitlement, tenant, subscription or billing code exists (a search recorded under [Q008](#q008)). No envelope field marks a value as calculated or inferred ([Q007](#q007)). No document states which tools may normalise, enrich or calculate ([Q002](#q002), [Q006](#q006)).

## Assessment

Status picture, counted from the eight records: none of the eight questions has a recorded decision (all are undecided); one is implemented in code ([Q001](#q001)), six are partly implemented ([Q002](#q002) to [Q007](#q007)) and one is not implemented ([Q008](#q008)); all eight are verified against code or documents, and none is verified by a test that asserts the property in question.

Adequacy. The behaviour is coherent and conservative: a thin, provenance-bearing access layer with a few domain shortcuts, no write path, and a practice of keeping source values verbatim where they are wrong or ambiguous. The weakness is that this coherence is by precedent, not by stated rule.

- The product definition is implicit ([Q001](#q001), [Q003](#q003), [Q005](#q005)). The roadmap speaks of the "best" server and of capability expansion without saying whether the target is breadth of raw access, normalisation or domain intelligence, so new sources are chosen by technical opportunity. No release has been published, so who actually uses the servers is not established.
- The faithful-versus-derived boundary is unwritten ([Q002](#q002), [Q006](#q006), [Q007](#q007)). Distance, the merged administrative hierarchy and assembled INS series are derived, yet nothing in the envelope says so; a consumer must read tool descriptions. No test asserts a general "source fields are unmodified" property.
- Document contradictions: the README says every tool returns the envelope, but `search` and `fetch` do not ([CR-069](code-review.md#cr-069)); the README promises portal fallback that the code only suggests in an error message ([CR-068](code-review.md#cr-068)); the data licence statement at `README.md:1340-1343` is probably not supported by fixtures (a plausible, not confirmed, finding: [CR-071](code-review.md#cr-071)). Hand-maintained statistics repeated across descriptions and the README drift ([TD-011](tech-debt-register.md#td-011)).
- Derivation correctness is partly unobserved: places rows dropped by the mapper are not counted ([CR-019](code-review.md#cr-019)) and the caveat branches of the places tools lack offline tests ([CR-020](code-review.md#cr-020)).
- Universal access is an accident of scope, not a decision ([Q008](#q008)); any restriction depends on licence review and the hosted-endpoint question.

## Target direction (proposed)

All of the following is proposed and needs approval by the named owner.

1. Record a one-paragraph product definition: unit of value, intended users, in-scope and out-of-scope workflows, and a short non-goal list. The records suggest the current behaviour fits "a provenance-first access and lookup layer, with domain lookups only where a source shape justifies them" ([#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109)). Alternatives: grow towards a normalised cross-portal service (higher value, large cost, depends on categories 4 and 5), or drop domain lookups and stay a pure access layer (simplest, loses the distinctive tools).
2. Write the boundary rule: raw-reading tools expose source values verbatim; any transformation, calculation or merge is named and labelled; interpretation stays with the client model ([#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109)). Alternative: an opt-in normalised view per tool, defaults verbatim.
3. Add an optional machine-readable value-class annotation to the shared envelope as an additive change ([#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184)). Trade-off: one change covers every tool, but it alters the tools-as-API contract, which the compatibility policy classifies. Cheaper alternatives (naming convention, descriptions only) are weaker.
4. Classify each tool as platform or domain in a table kept beside the golden tool list, and let the Product Owner nominate strategic domain tools ([#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109)).
5. Record that the open-source servers expose all capabilities to all callers, and require a separate decision, after licence review, before any restriction or entitlement mechanism is built ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)).

Items 2 to 4 depend on item 1. Note that three gaps carry the same title and describe one decision; they should be consolidated when the issues are triaged.

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
|---|---|---|---|
| Product definition: value unit, intended users, in-scope and out-of-scope workflows | Product Owner | [Q001](#q001), [Q003](#q003), [Q005](#q005) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |
| Source-faithful versus derived boundary as a written rule, with labelling of derived fields | Product Owner | [Q002](#q002), [Q006](#q006), [Q007](#q007) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109), [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |
| Platform versus domain classification and the strategic domain tools | Product Owner | [Q004](#q004) | [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) |
| Whether any data or capability will be restricted by segment, subscription or use case | Commercial Owner, with Legal Counsel on reuse terms | [Q008](#q008) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |

The engineering change in [#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184) (Technical Lead) follows the labelling decision and is not itself a decision. Related open owner items already exist on [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), and the roadmap is [#67](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/67).

## Validation plan

Tests that exist today and bear on this category:

- `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` pins the advertised tool surface.
- `tests/conformance/tests/protocol.rs::every_tool_is_annotated_read_only_and_titled` pins the read-only annotations.
- `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` checks that no write request is built.
- `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` checks that arbitrary SQL is never reached (named in the record for [Q002](#q002)).

Not yet existing, and proposed: a documentation check that the README tagline and "cannot do" table agree with the product definition; a conformance check that every tool in the golden surface carries a platform or domain class and a derivation level; a test that every field classed as calculated appears in the proposed envelope annotation for the places, INS and administrative-division tools; a property test that a verbatim-class tool returns values equal to its fixture input; and a review of sample tool outputs against the declared value unit.

Sign-offs needed: Product Owner on the definition, boundary rule and tool classification; Technical Lead on the envelope change and its compatibility classification; Commercial Owner and Legal Counsel on any restriction decision.

## Cross-references

- [Q009](02-capability-architecture-and-mcp-surface.md#q009) to [Q013](02-capability-architecture-and-mcp-surface.md#q013): the organising principle for capabilities, general versus specialised tools, grouping and naming, and reuse across datasets. Owned by the capability design category; they depend on the platform and domain classification here.
- [Q014](02-capability-architecture-and-mcp-surface.md#q014), [Q015](02-capability-architecture-and-mcp-surface.md#q015), [Q016](02-capability-architecture-and-mcp-surface.md#q016): whether information is a tool, a resource or a prompt, and which capabilities are read-oriented. Owned by the capability design category; the read-only posture recorded here is the input.
- [Q018](02-capability-architecture-and-mcp-surface.md#q018), [Q020](02-capability-architecture-and-mcp-surface.md#q020): input and output contracts and common conventions including provenance. Owned by the tool contract questions; the envelope annotation proposed here would be a contract change they govern.
- [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033), [Q035](04-canonical-data-model-and-semantic-interoperability.md#q035), [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036): canonical data model, mapping from source schemas, and the definition of dataset, record and entity. Owned by the data model category; any move beyond source-faithful output depends on them.
- [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q050](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q050), [Q051](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q051), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052): validation outcomes, source identification, transformation lineage, calculation definitions and communication of caveats. Owned by the data quality and lineage questions; they would supply the vocabulary for labelling derived values.
- [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059): source licences, usage restrictions and the difference between access and redistribution rights. Owned by Legal Counsel and the licensing questions.
- [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105): commercial entities, subscription tiers and machine-enforceable entitlements. Owned by the Commercial Owner; this category only records that none exist today.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 8 | 0 | 8 | 0 | 0 |
| 1.1 Product abstraction | 5 | 0 | 5 | 0 | 0 |
| 1.2 Product and data boundaries | 3 | 0 | 3 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 8 | 1 | 6 | 1 | 0 |
| 1.1 Product abstraction | 5 | 1 | 4 | 0 | 0 |
| 1.2 Product and data boundaries | 3 | 0 | 2 | 1 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 8 | 0 | 8 | 0 | 0 | 0 | 0 |
| 1.1 Product abstraction | 5 | 0 | 5 | 0 | 0 | 0 | 0 |
| 1.2 Product and data boundaries | 3 | 0 | 3 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 8 | 0 | 0 | 8 | 0 |
| 1.1 Product abstraction | 5 | 0 | 0 | 5 | 0 |
| 1.2 Product and data boundaries | 3 | 0 | 0 | 3 | 0 |

## Answer records

## 1.1 Product abstraction

<a id="q001"></a>

### Q001 — What is the fundamental product abstraction: access to raw government datasets, a structured data-query interface, a normalized data service, an analytical engine, domain-specific intelligence, or a combination of these?

| Field | Value |
|---|---|
| Subcategory | 1.1 Product abstraction |
| Decision status | `UNDECIDED` |
| Implementation status | `IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document records a decision choosing among the six abstractions; ARCHITECTURE.md describes what was built and says so. The combination described does exist in code and was traced, and its read-only property is also covered by passing tests, but the product-level choice needs the owner.

**Current state (fact).**

The product is a family of 8 read-only MCP server binaries (35 distinct tools in the 4 canonical servers) that fetch Tunisian government data from portals at call time and return it in one result envelope, with the source URL, retrieval time and caveats attached (`README.md:1-14`, `crates/tn-mcp-common/src/envelope.rs:302-317`). Three layers are observable. (1) Raw access: dataset search, metadata and resource reading (`search_tunisian_open_data`, `get_dataset_metadata`, `read_tabular_resource`, `read_pdf_resource`). (2) A structured query interface: `query_tabular_dataset` with filters and sort over CKAN DataStore, INS cube and indicator search. (3) A few domain lookups built on top: `find_cultural_sites`, `find_transport_stops` (distance-ordered), `get_climate_observations`, `find_taxi_lines`, `get_administrative_divisions`. The server advertises tools only: no prompts or resources (`crates/tn-mcp-common/src/identity.rs:92-98`). `ARCHITECTURE.md` states the aim as making seven unlike sources 'answer in one shape' and making their differences visible rather than hidden (`docs/01-program/ARCHITECTURE.md:16-23`). The README's own word is 'look things up' and 'the assistant does not invent the numbers' (`README.md:160-167`). No analytical engine, no persistent normalised store and no cross-source join exist in the tool surface.

**Evidence.**

- doc — `README.md:1-14` — Positions the product as an AI assistant looking things up in government data, read-only, 8 programs and 35 tools.
- doc — `docs/01-program/ARCHITECTURE.md:16-23` — States the architecture's purpose: one answer shape over unlike sources, with differences visible; the document says it describes what was built, not a proposal.
- code — `crates/tn-mcp-common/src/identity.rs:92-98` — Server capabilities builder enables tools only.
- code — `crates/tn-mcp-common/src/envelope.rs:302-317` — ResultEnvelope carries data, source, caveats and warnings for every result.
- code — `crates/tn-ckan-server/src/places.rs:156-170` — Domain lookups (places) are built on top of raw CKAN rows with a haversine ordering.
- test — `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` — Passed in test_all.log: the advertised surface equals the committed golden tool list.
- absence — `grep -rnE "enable_(prompts|resources)|#\[prompt|ListResources" crates servers --include=*.rs` — No output at the audit commit: no prompts or resources are registered (identity.rs:92-98 enables tools only).
- absence — `grep -rniE "persona|target (user|audience)|who (is|are) (this|it) for|primary reader|customer" README.md docs/01-program docs/00-index CONTRIBUTING.md Claude.md` — No output: no document names a customer, persona, target user or primary reader (run at repo root).

**Assessment.**

Fact: the implemented abstraction is a thin, provenance-bearing access and lookup layer with a handful of domain shortcuts. Inference: it is best described as 'raw access plus a structured query interface with a few domain-specific lookups'; it is not a normalised data service or an analytical engine, because there is no canonical cross-portal model and no computation beyond distance ordering and series assembly. The ambiguity matters: the roadmap (#67) says 'best Tunisian open-data MCP' and M20 'capability expansion beyond parity' (#82) without saying whether the target is breadth of raw access, normalisation or domain intelligence, so prioritisation has no stated criterion. Risk: README wording ('answer taken from the government's own data') can be read as a normalised-service promise that the code does not make.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not an approved decision): record a one-paragraph product definition stating that the product is a provenance-first access and lookup layer over Tunisian open-data portals, with domain lookups added only where a source shape justifies it. Alternatives: (a) grow towards a normalised cross-portal service (higher value, large cost, needs Category 4 and 5 decisions first); (b) stay a pure access layer and drop domain lookups (simplest, loses the differentiating tools). Assumes the owner wants the current read-only, on-demand posture to continue.

**Validation.** Owner sign-off on a decision record linked from README.md and docs/00-index/DOCS-INDEX.md; a docs check that README's tagline does not contradict the record.

**Related questions.** [Q002](#q002), [Q003](#q003), [Q004](#q004), [Q005](#q005), [Q009](02-capability-architecture-and-mcp-surface.md#q009), [Q016](02-capability-architecture-and-mcp-surface.md#q016)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q002"></a>

### Q002 — Where is the boundary between data access, data normalization, data enrichment, analytical computation, and AI-generated interpretation?

| Field | Value |
|---|---|
| Subcategory | 1.1 Product abstraction |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Individual boundary decisions are documented per case (read-only, no SQL, no normalisation across interior datasets) but no general boundary between access, normalisation, enrichment, computation and AI interpretation is stated, so the question is undecided and the implementation of a boundary only partial. Behaviour was traced in code.

**Current state (fact).**

Access: portal calls through one HTTP client with an allowlist (`docs/01-program/ARCHITECTURE.md:27-39`). Light normalisation exists: tabular column types are inferred by sampling and header confidence is reported (`crates/tn-ckan-server/src/rows.rs:190-200`; `README.md:615-618`), text is sanitised, counts are clamped with a caveat. Source values are otherwise kept: climate units are returned verbatim and not normalised because 'picking one would hide an upstream data error' (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:110-125`); the interior portal's 31 sampled datasets gave 30 distinct column-name sets and 'nothing is normalised across datasets' (`docs/01-program/COMPATIBILITY.md:530-536`). Enrichment and computation are small: haversine distance ordering (`crates/tn-ckan-server/src/places.rs:222-236`), a merged administrative hierarchy that returns both the 264 and 274 delegation totals (`README.md:938`), INS series assembly with mandatory attribution (`crates/tn-ins-client/src/lib.rs:66-70`). AI interpretation: the server performs none. The README says 'Your assistant writes the answer' (`README.md:160-163`), and no MCP sampling or elicitation call exists (command below). SQL compiled from model input is refused by design (`docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43`).

**Evidence.**

- doc — `README.md:160-167` — States the division of labour: the program fetches and tidies, the assistant writes the answer.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:110-125` — Documented decision not to normalise unit disagreements.
- doc — `docs/01-program/COMPATIBILITY.md:530-536` — Interior portal: tables returned with portal column names; nothing normalised across datasets.
- doc — `docs/04-ops-reference/ENDPOINT-REFERENCE.md:41-43` — datastore_search_sql excluded by design.
- code — `crates/tn-ckan-server/src/rows.rs:190-200` — Column type is inferred by sampling: a normalisation-level transformation.
- code — `crates/tn-ckan-server/src/places.rs:222-236` — Calculated value: great-circle distance used for ordering and returned as distance_km.
- code — `crates/tn-ins-client/src/lib.rs:60-72` — INS invariants: attribution mandatory, upstream text kept and normalised only for display.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_calls_datastore_search_sql` — Passed in test_all.log: the SQL surface stays closed.
- absence — `grep -rnE "create_message|CreateMessage|sampling|elicit" crates servers --include=*.rs` — No MCP sampling or elicitation call in crates or servers (only unrelated comments mention 'sampling' of data): no server-side model call exists.

**Assessment.**

Fact: boundaries are implicit in per-tool behaviour. Gap: there is no single rule saying where normalisation stops and enrichment starts, so each new tool re-decides it (the taxi tool refuses to split free text on dashes, README.md:878-880, while other tools infer types). Inference: the practical boundary today is 'tidy and compute only what is mechanically derivable from one portal response, never reconcile or interpret across sources'. Risk: without a written rule, a future tool could blend or reshape sources silently and so return confidently wrong data, the failure mode CONTRIBUTING.md:47-57 says the project cares about most (that passage names partial crawls, empty scrapes, stale data and smoothed-over headers; it does not mention cross-source blending explicitly).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: adopt a five-level vocabulary (source, normalised, enriched, calculated, interpreted) in docs/01-program/, state that the server performs levels 1 to 4 only within a single source response and never level 5, and require each new tool to declare its level. Alternative: allow cross-source enrichment later behind explicit tools. Dependencies: Category 4 canonical-model and Category 5 lineage decisions.

**Validation.** Decision record plus a conformance test or doc check that each tool in the golden surface is classified.

**Related questions.** [Q001](#q001), [Q006](#q006), [Q007](#q007), [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q050](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q050)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q003"></a>

### Q003 — Which customer problems and workflows is the MCP explicitly designed to solve, and which are outside its intended scope?

| Field | Value |
|---|---|
| Subcategory | 1.1 Product abstraction |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Question-level examples and a 'cannot do' list exist, but no customer or workflow scope decision is recorded and the audience is an open owner decision (#68 item 28). The documented exclusions that are mechanical (no writes, no SQL) are backed by passing conformance tests; the rest of the evidence is documentary, and the intended customer set cannot be established from the repository.

**Current state (fact).**

The README lists 24 example questions and the tool for each (for example museums near Sousse, population 2000 to 2014, collective-taxi lines in Sfax) and a short 'cannot do' table: scanned PDFs, arbitrary SQL, writing or uploading (`README.md:166-218`). Those are lookup-style questions asked through an AI assistant; they define workflows only implicitly. Contributor docs name the failure modes the product guards against: partial crawls shown as complete, zero scraper results shown as success, stale data shown as current (`CONTRIBUTING.md:47-57`). Specific excluded cases are documented per source, for example road-safety lookup 'not built' because the data is a decade-old archive (`docs/01-program/COMPATIBILITY.md:521`; `README.md:944-947`) and taxi origin/destination 'cannot' be answered (`README.md:878-880`). No document names a customer, segment, persona or job-to-be-done (command below). The owner questions 'who is the primary reader? French first, then Arabic, then English?' (#68 item 28) and 'Is ChatGPT a v1 target?' (#68 item 20) are open. Not established: who actually uses the servers, since no release has been published (`README.md:38-40`) and no usage data exists.

**Evidence.**

- doc — `README.md:166-218` — Example-question table and 'Things it cannot do' list.
- doc — `CONTRIBUTING.md:47-57` — Failure modes the product must not exhibit.
- doc — `README.md:878-880` — Documented out-of-scope question for taxi lines.
- doc — `docs/01-program/COMPATIBILITY.md:521` — Road-safety lookup recorded as 'not built': 41 matching datasets, newest year named 2015; exclusion justified by data age, guarded by decisions_live.rs.
- test — `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` — Passed in test_all.log (line 798): the documented 'writing, editing or uploading' exclusion holds in code.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Items 18-20 and 28 (aggregated server, hosted endpoint, ChatGPT target, audience and languages) are unticked owner decisions.
- issue — [#67](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/67) — Roadmap goal is 'the best Tunisian open-data MCP' with no named customer or workflow set.
- absence — `grep -rniE "persona|target (user|audience)|who (is|are) (this|it) for|primary reader|customer" README.md docs/01-program docs/00-index CONTRIBUTING.md Claude.md` — No output at the audit commit: no document names a customer, persona, target audience or primary reader.

**Assessment.**

Fact: the implicit scope is 'ask an assistant a factual lookup question about published Tunisian government data'. Everything else (reporting, monitoring, bulk export, cross-source comparison, decision support, journalism or research workflows) is neither claimed nor excluded. Inference: because no workflow set is stated, per-tool exclusions (road safety, taxi OD) are justified by data quality only, not by product intent. Risk: roadmap M20 (#82) will add sources by technical opportunity rather than customer need. The brief expects no customer strategy to be invented; none is proposed as fact here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: the Product Owner names a small set of primary workflows (for example 'answer a factual question with a citable source' and 'find which dataset holds topic X') and a short explicit non-goal list (bulk export, forecasting, record linkage, writing back). Alternatives: define by user segment (journalists, researchers, civic-tech developers) after interviews. Dependency: #68 item 28.

**Validation.** Decision record reviewed by the owner; README 'cannot do' table aligned with the non-goal list; each M20 candidate source (#68 item 26) mapped to a named workflow.

**Related questions.** [Q001](#q001), [Q004](#q004), [Q005](#q005), [Q008](#q008)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q004"></a>

### Q004 — Which capabilities are intended to be general-purpose platform capabilities, and which are intended to become differentiated, domain-specific products?

| Field | Value |
|---|---|
| Subcategory | 1.1 Product abstraction |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** The code separates shared platform crates from portal-specific tools, but no document says which capabilities are intended as differentiated products; the owner decisions on server packaging (#68 items 17, 18) are unresolved or only partly resolved.

**Current state (fact).**

A platform/domain split exists structurally. Shared capabilities live in library crates and are identical across binaries: one result envelope, one error taxonomy, one dispatch, one transport entry point, one HTTP client, read-only everywhere (`docs/01-program/ARCHITECTURE.md:27-39`). Portal-specific behaviour is a value looked up by host or portal id (`docs/01-program/ARCHITECTURE.md:41-57`). General tools work on any CKAN portal (`search_tunisian_open_data`, `get_dataset_metadata`, `query_tabular_dataset`, `read_tabular_resource`; the README table marks them 'Any CKAN portal'); domain tools are tied to one portal or dataset family (climate, crops, water, cooperatives on agridata; culture and transport places; taxi lines; INS; interior administrative divisions; environment inventories) (`README.md:166-193`, `crates/tn-ckan-server/src/server.rs:236-246`). Single-portal binaries were kept and each lists only the tools its portal can serve, an outcome noted in #68 item 17 on 2026-12-11 ('kept ... Drop them only if you decide to'), whose checkbox is still unticked, so it is an implemented default awaiting owner confirmation rather than a recorded owner decision. Whether a single aggregated `tn-gov-data-mcp` becomes the default install is open (#68 item 18). Domain logic is kept free of the SDK: `agri.rs`, `climate.rs`, `places.rs` and `taxi.rs` contain no `rmcp` references (`docs/01-program/ARCHITECTURE.md:89-92`; re-checked: `grep -c rmcp` returns 0 for each of the four files). No document labels any capability as a differentiated product, and no commercial positioning exists.

**Evidence.**

- doc — `docs/01-program/ARCHITECTURE.md:27-39` — Table of invariants identical across all eight binaries (platform capabilities).
- doc — `docs/01-program/ARCHITECTURE.md:41-57` — What varies by portal, and only these.
- code — `crates/tn-ckan-server/src/server.rs:236-246` — PORTAL_TOOLS filters the shared tool list per binary; domain tools are bound to a portal.
- doc — `README.md:166-193` — Tool table marks general tools 'Any CKAN portal' and domain tools by portal.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 17 (single-portal binaries kept and filtered, note dated 2026-12-11, checkbox still unticked) and item 18 (aggregated server as default, unticked).
- absence — `grep -rniE "differentiat|premium|flagship|moat" README.md docs/00-index docs/01-program docs/02-server-specs Claude.md CONTRIBUTING.md` — Run at the audit commit: only two unrelated hits (README.md:479 links an example prompt set named flagship-path.md; COMPATIBILITY.md:218 calls stdio 'the flagship path'); no document labels any capability as differentiated or premium.

**Assessment.**

Fact: platform layer and domain tools are separable in the code. Gap: 'differentiated, domain-specific product' is not a category the repository uses, so the question's second half has no evidence. Inference: the candidates for differentiation are the tools with hard-won portal knowledge (administrative divisions with both delegation totals, climate station schema handling, INS attribution), which are also the most maintenance-heavy. Risk: expanding domain tools (M20, #82) without a platform-versus-product rule increases per-portal drift exposure.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: classify each tool as platform (works on any CKAN portal, no dataset knowledge) or domain (carries dataset-specific knowledge) in a table maintained beside the golden tool list, and let the owner nominate which domain tools are strategic. Alternative: treat all as one undifferentiated open-source family. Dependency: Q001 product definition, #68 items 18 and 26.

**Validation.** Classification table committed and checked by a conformance test against tool-surface.txt; owner sign-off on strategic domain tools.

**Related questions.** [Q001](#q001), [Q009](02-capability-architecture-and-mcp-surface.md#q009), [Q010](02-capability-architecture-and-mcp-surface.md#q010), [Q012](02-capability-architecture-and-mcp-surface.md#q012), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q005"></a>

### Q005 — What should a consumer receive as the primary unit of value: individual records, datasets, entities, indicators, analytical results, or complete domain workflows?

| Field | Value |
|---|---|
| Subcategory | 1.1 Product abstraction |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document designates a primary value unit; the code returns several different units depending on the tool. The mix was traced in tool code and goldens but the choice is the owner's.

**Current state (fact).**

Different tools deliver different units. Datasets: search and metadata return dataset-level hits with the dataset page as source (`README.md:816-829`). Records: `query_tabular_dataset`, `read_tabular_resource` and `get_interior_dataset` return rows or tables with portal column names. Entities: place and station tools return named things with coordinates (`crates/tn-ckan-server/src/places.rs:156-170`). Indicators: `search_ins_indicators` and `get_ins_observations` return series per indicator and region with source, name and unit stated once (`README.md:915`). Analytical results: none beyond distance ordering and a merged administrative hierarchy. Complete domain workflows: not offered; each call is one step and the model chains them. Every result is wrapped in the same envelope with source URL, retrieval time and caveats (`crates/tn-mcp-common/src/envelope.rs:302-317`), so the common unit is 'a bounded, cited answer to one tool call',. The `search` and `fetch` tools use a different shape (provenance in metadata) (`README.md:825-829`).

**Evidence.**

- doc — `README.md:816-829` — Opaque dataset ids and search/fetch shape that differs from the standard envelope.
- doc — `README.md:915` — get_ins_observations returns series with source, name and unit stated once.
- code — `crates/tn-mcp-common/src/envelope.rs:302-317` — Common result envelope for the primary tools.
- code — `crates/tn-ckan-server/src/places.rs:156-170` — Entity-like unit: Place with name, coordinates, source dataset.
- absence — `grep -rniE "persona|target (user|audience)|who (is|are) (this|it) for|primary reader|customer" README.md docs/01-program docs/00-index CONTRIBUTING.md Claude.md` — No document states a primary value unit or consumer (no output).

**Assessment.**

Fact: the product returns records, datasets, entities and indicator series in different tools, always with provenance. Inference: the de facto unit of value is 'a citable, bounded fragment of source data', not a complete answer. That favours trust and auditability but pushes the workflow assembly onto the model, so correctness of multi-step answers depends on the client model. No measurement of whether this satisfies consumers exists.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: state the primary unit as 'a cited, bounded fragment of source data (record set, dataset description or indicator series)', and treat analytical results and workflows as optional layers that must be labelled as derived (see Q007). Alternative: elevate indicators and entities as the primary unit once Category 4 defines them. Dependency: Q001, Q003.

**Validation.** Decision record; user-facing README sentence consistent with it; sample of tool outputs reviewed against the declared unit.

**Related questions.** [Q001](#q001), [Q003](#q003), [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036), [Q018](02-capability-architecture-and-mcp-surface.md#q018)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 1.2 Product and data boundaries

<a id="q006"></a>

### Q006 — Which parts of the product should expose source data faithfully, and which may expose transformed, enriched, aggregated, or derived representations?

| Field | Value |
|---|---|
| Subcategory | 1.2 Product and data boundaries |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** Faithfulness is applied through several documented per-case choices, but there is no general rule on which parts may transform, so the decision is undecided and implementation partial (behaviour consistent, rule absent). Code and docs were read together.

**Current state (fact).**

Source-faithful by documented choice: column names verbatim, including upstream typos and mojibake (`README.md:598-620`: the `ÿ` is passed through rather than corrected); climate units returned per reading and never normalised (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:110-125`); both 264 and 274 delegation totals returned with the dataset naming each, never picking one (`README.md:938`); interior tables carry the portal's column names with nothing normalised across datasets (`docs/01-program/COMPATIBILITY.md:530-536`); non-numeric climate values excluded and counted rather than coerced to zero (`README.md:860-866`). Transformed: types inferred (`crates/tn-ckan-server/src/rows.rs:190-200`), hidden characters stripped from portal text (alteration reported as `partial_coverage`, presence flagged by `portal_sourced_text`, `README.md:687`), counts clamped with `partial_coverage` caveat (`crates/tn-mcp-common/src/envelope.rs:16-79`). Derived: distance (`crates/tn-ckan-server/src/places.rs:222-236`), merged administrative hierarchy, assembled INS series. The only written policy that touches this is CONTRIBUTING.md's four 'failure modes we care about most' (partial crawl never presented as complete, zero scraper results never reported as success, stale data never served as current, low-confidence headers reported not smoothed) (`CONTRIBUTING.md:47-57`); none of them states which tools may transform, enrich or derive values.

**Evidence.**

- doc — `README.md:598-620` — Mojibake and typos passed through verbatim; header confidence reported.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:110-125` — Units returned verbatim; normalising would hide an upstream data error.
- doc — `docs/01-program/COMPATIBILITY.md:530-536` — Interior: nothing normalised across datasets; hierarchy merged from four datasets.
- doc — `CONTRIBUTING.md:47-57` — Failure modes: confident wrong data, partial presented as complete, stale as current.
- doc — `README.md:687` — portal_sourced_text marks presence of portal prose; alteration (e.g. removed characters) is reported separately as partial_coverage.
- code — `crates/tn-mcp-common/src/envelope.rs:16-79` — The six Caveat variants (stale, truncated, uncertain_header, partial_coverage, plaintext_transport, portal_sourced_text).
- code — `crates/tn-ckan-server/src/places.rs:222-236` — Derived distance value computed server-side.
- test — `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` — Passed in test_all.log: output schemas and tool list match committed goldens (shape only, not the faithfulness policy).

**Assessment.**

Fact: practice leans strongly to faithfulness where the source is wrong or ambiguous, and to derivation where it is mechanical. Gap: the rule is implicit; a new tool author must infer it from precedent. Limitation: the test suite pins shapes and many per-tool behaviours but no test asserts a general 'source fields are unmodified' property across tools. Risk: low today, rises with M20 expansion.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: write the rule as 'raw-reading tools expose source values verbatim; transformations are listed, named and labelled; calculated or merged values are only produced by tools that say so in their description'. Pair with the Q007 labelling work. Alternative: add an opt-in 'normalised' view per tool, leaving defaults verbatim.

**Validation.** Rule documented; per-tool classification reviewed; property test that a verbatim-class tool returns values equal to its fixture input.

**Related questions.** [Q002](#q002), [Q007](#q007), [Q035](04-canonical-data-model-and-semantic-interoperability.md#q035), [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q007"></a>

### Q007 — How will the MCP distinguish source facts, normalized facts, calculated metrics, inferred relationships, and AI-generated explanations in its contracts and outputs?

| Field | Value |
|---|---|
| Subcategory | 1.2 Product and data boundaries |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** The envelope separates provenance and caveats from data, but no contract field classifies a value as source, normalised, calculated, inferred or AI-generated, and no document commits to a scheme. Absence verified by reading the envelope and by repository search. Resolving the question needs an accountable choice of vocabulary and a compatibility ruling on the contract change (the 'how will' is a design decision), hence HUMAN_DECISION_REQUIRED; implementing it afterwards is ordinary engineering.

**Current state (fact).**

Contract-level mechanisms that exist: `ResultEnvelope` splits `data`, `source` (portal, URL, retrieval time), `caveats` and `warnings` (`crates/tn-mcp-common/src/envelope.rs:262-275`, `302-317`); six typed caveats mark truncation, stale cache, uncertain header, partial coverage, plaintext transport and portal-sourced text (`crates/tn-mcp-common/src/envelope.rs:16-79`); INS observations cannot be built without an attribution (`crates/tn-ins-client/src/lib.rs:66-70`); place results name `source_dataset` (`crates/tn-ckan-server/src/places.rs:176-190`); tabular columns carry `inferred_type` (`crates/tn-ckan-server/src/rows.rs:190-200`). Not present: no field marks `distance_km`, a merged hierarchy or an INS stratified series as calculated, and no 'inferred relationship' concept exists because no cross-source linking is implemented. AI-generated explanations: the server produces none (no sampling call, `grep` below), so the distinction is currently moot on the server side; the client model writes the explanation. The documented rule that portal-written free text is labelled `portal_sourced_text` covers one provenance class only (`README.md:687`).

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:262-275` — Provenance holds portal, URL and retrieved_at only; no source-versus-derived marker.
- code — `crates/tn-mcp-common/src/envelope.rs:302-317` — Envelope fields: data, source, caveats, warnings.
- code — `crates/tn-mcp-common/src/envelope.rs:16-79` — The six Caveat variants; none denotes a calculated or inferred value.
- code — `crates/tn-ckan-server/src/places.rs:176-190` — Place carries source_dataset; distance is returned without a derived marker.
- code — `crates/tn-ins-client/src/lib.rs:60-72` — Attribution is structurally mandatory for INS observations.
- absence — `grep -rnE "create_message|CreateMessage|sampling|elicit" crates servers --include=*.rs` — No output relevant to model calls: the server never generates explanations itself.
- absence — `grep -rniE "derived|calculated|inferred" crates/tn-mcp-common/src --include=*.rs` — Run at the audit commit: two hits, both comments about schemars-derived schemas (window.rs:244, envelope.rs:298); no derived-value field or concept exists in the shared contract.

**Assessment.**

Fact: provenance and condition caveats are strong and uniform; value-class labelling is absent. Inference: today a consumer distinguishes source from derived values only by reading tool descriptions and README prose. Because every tool already goes through one envelope, a single additive field would cover all tools; the cost is a contract change under the tools-as-API compatibility policy (`docs/01-program/COMPATIBILITY.md`), which the owner must classify (#68 item 23 raises the same kind of question).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add an optional `derivation` annotation to the envelope (list of field paths with class: source, normalised, calculated, inferred) as an additive minor change, and keep AI-generated text out of server output by rule. Alternatives: mark derived fields by naming convention (cheap, weak); do nothing and rely on descriptions. Depends on Q002 and Q006 vocabulary and on the compatibility policy.

**Validation.** Schema golden updated; conformance test asserting that every field listed as calculated appears in the annotation for places, INS and divisions tools; documentation of the vocabulary.

**Related questions.** [Q002](#q002), [Q006](#q006), [Q018](02-capability-architecture-and-mcp-surface.md#q018), [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q050](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q050), [Q052](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)

**GitHub work.**

- [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184) Results declare which returned fields are source, normalised, calculated or inferred values — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q008"></a>

### Q008 — Which data and capabilities should be available universally, and which may be restricted to specific customer segments, subscriptions, or use cases?

| Field | Value |
|---|---|
| Subcategory | 1.2 Product and data boundaries |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No document decides on universal versus restricted access, and no mechanism for segments or subscriptions exists; absence verified by search. Multi-tenancy is documented as deliberately not attempted, which is a technical limit, not a product decision on segmentation.

**Current state (fact).**

Every tool and dataset is available to every caller who can reach a server. Remote mode accepts any token from a configured list of interchangeable bearer tokens (a list, for rotation; no token is bound to a client identity or to a set of tools), or a public mode that needs two agreeing acknowledgements, and applies one global rate limit (`crates/tn-mcp-remote/src/auth.rs:40-54`; `docs/01-program/TRANSPORTS.md:46-48`, `72-78`; `crates/tn-mcp-remote/src/lib.rs:56-65`). The only restriction mechanism is per-binary tool lists: single-portal binaries expose only the tools their portal serves (`crates/tn-ckan-server/src/server.rs:236-246`), a technical filter not an entitlement. Multi-tenancy is 'not attempted': the single-owner cache rule forbids two tenants in one process (`docs/04-ops-reference/DEPLOYMENT.md:312-322`). OAuth 2.1 is unimplemented and tracked as #57. Whether a hosted public endpoint will exist and who pays for it is an open owner decision (#68 item 19). The README states the code is Apache-2.0, that the data is published under each agency's own licence, and that each CKAN dataset's licence is returned by `get_dataset_metadata` (`README.md:1337-1343`). No entitlement, tenant, subscription, billing or customer concept exists in the Rust code (command below; matches are comments only). Beyond that per-dataset licence field, no per-source record of reuse terms or restrictions exists in the repository (see Q057); this audit draws no legal conclusion from the licences.

**Evidence.**

- doc — `docs/01-program/TRANSPORTS.md:72-78` — Per-client rate limiting, OAuth 2.1 and multi-tenant isolation are explicitly not done.
- code — `crates/tn-mcp-remote/src/auth.rs:40-54` — Authenticator is Bearer{tokens: list} or Public; tokens are interchangeable, with no client identity or per-token scope.
- doc — `docs/01-program/TRANSPORTS.md:46-48` — Bearer tokens with rotation; unauthenticated serving needs two independent acknowledgements.
- code — `crates/tn-mcp-remote/src/lib.rs:56-65` — Library note: multi-tenancy blocked by the single-owner cache rule.
- doc — `docs/04-ops-reference/DEPLOYMENT.md:312-322` — Do not host several tenants in one process.
- code — `crates/tn-ckan-server/src/server.rs:236-246` — PORTAL_TOOLS: tool availability varies by binary, not by caller.
- doc — `README.md:1337-1343` — Licence section: code Apache-2.0; data under each publisher's own licence; each dataset's licence returned by get_dataset_metadata.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 19 (hosted public endpoint, who operates and pays) and item 20 (ChatGPT and OAuth) are unticked.
- issue — [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) — Open; records that OAuth 2.1 is not implemented ('bearer, or nothing at all') and quotes auth.rs: there is no per-user data, which is the point to revisit.
- absence — `grep -rniE "entitle|tenant|subscription|billing|plan_tier|customer" crates servers --include=*.rs` — Only comments match: 'entitled to' (tn-ckan-server/src/server.rs:770), subscriptions (tn-mcp-common/src/identity.rs:86, surface.rs:25) and the multi-tenant not-in-scope note (tn-mcp-remote/src/lib.rs:58); no entitlement, tenant, subscription or billing code.

**Assessment.**

Fact: access is universal by construction, not by policy. Whether any capability should ever be restricted is a commercial and legal matter: it depends on source licences (Category 5, Q057-Q059), on whether a hosted service exists (#68 item 19) and on the load tolerance of ministry portals, which shared rate limiting protects today. Inference: with open data, a read-only code base and no tenancy, universal access is the only coherent current position, but it is an accident of scope rather than a recorded decision. Commercial mechanics belong to Category 10 (Q103-Q111).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: record that the open-source servers expose all capabilities to all callers, and that any future restriction (a hosted tier, premium sources, enriched products) requires its own decision after Q057-Q059 licence review and #68 item 19. No entitlement mechanism should be built before that decision. Alternatives: universal access with only fair-use rate limits; tiered hosted service. Dependencies: Legal Counsel on reuse terms; Commercial Owner on any monetisation.

**Validation.** Owner decision recorded on #68 item 19 and in docs; licence review outcome attached; if tiers are chosen, a policy document and enforcement tests under Category 10.

**Related questions.** [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105), [Q003](#q003)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#109](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/109) Decide the product definition, derived-value boundary rule, source scope and extension model | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q001](#q001), [Q002](#q002), [Q003](#q003), [Q004](#q004), [Q005](#q005), [Q006](#q006), [Q007](#q007) |
| [#184](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/184) Results declare which returned fields are source, normalised, calculated or inferred values | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q007](#q007) |
| [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q008](#q008) |
