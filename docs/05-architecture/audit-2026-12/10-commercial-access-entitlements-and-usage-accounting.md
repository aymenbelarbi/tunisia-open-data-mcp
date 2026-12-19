# 10. Commercial access, entitlements, and usage accounting

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q103 to Q111: 9 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category asks whether the product has any commercial access model: who the customers are, what each is entitled to, how usage is measured, and how limits are enforced. It answers questions [Q103](#q103) to [Q111](#q111). The audit finds that no such model exists in code or in documents, and that no accountable owner has said whether one is intended. Most of the category is therefore a single open decision, not a set of defects.

What this category owns:

- the commercial entities and tiers ([Q103](#q103), [Q104](#q104));
- how entitlements and lifecycle events would be expressed ([Q105](#q105), [Q106](#q106));
- the billable unit, attribution, consistency and auditability of usage ([Q107](#q107) to [Q110](#q110));
- quotas, allowances and overage behaviour ([Q111](#q111)).

What it leaves to neighbours:

- Caller identity, authentication, token handling and OAuth 2.1 belong to category 11 (security architecture). Category 10 only states what it would need from identity.
- The product boundary, and whether the product is meant to be hosted for third parties, belong to category 1.
- Hosting, deployment and network design are out of scope for the whole audit.

## Current-state architecture

Fact only. Nothing commercial exists. Absence was verified by searching the Rust sources under `crates` and `servers` for tenant, entitlement, quota, metering, billing, subscription, customer, pricing, overage and monetisation terms, and by searching the top-level and programme documents for pricing and commercial terms. The only hits were unrelated ([Q103](#q103), [Q107](#q107)). The crate documentation lists multi-tenant isolation and per-client rate limiting as deliberately absent (`crates/tn-mcp-remote/src/lib.rs:56-65`). The licence is Apache-2.0 (`Cargo.toml:9`).

What does exist is technical, and each piece sits in one place:

- **Remote edge.** `crates/tn-mcp-remote/src/serve.rs:455-482` checks a bearer token (or allows public mode), then one global rate limiter, then passes the request on. It derives no subject and attaches no identity to the call ([Q103](#q103), [Q104](#q104)). The limiter is a single shared bucket built once from configuration (`crates/tn-mcp-remote/src/serve.rs:222-225`).
- **Tokens.** They are shared, read at start-up and identify nobody (`crates/tn-mcp-remote/src/auth.rs:10-30`). Changing one needs a restart (`docs/04-ops-reference/DEPLOYMENT.md:200-210`, [Q106](#q106)). Authentication is documented as deciding who may spend portal capacity, not as protecting data (`docs/01-program/SECURITY-MODEL.md:279-291`).
- **Dispatch layer.** `crates/tn-mcp-common/src/instrument.rs:12-40` is the one place that sees every tool call and result. It applies response byte budgets and argument checks. It takes no caller input ([Q105](#q105), [Q109](#q109)).
- **Outbound limits.** Per-host token buckets are shared by all callers, and every retry waits for a token like a first attempt (`crates/tn-http/src/client.rs:128-165`, `crates/tn-http/src/client.rs:426-434`, [Q109](#q109)).
- **Counters.** Per-tool call counters and global upstream and cache counters are held in memory, keyed by tool name only (`crates/tn-observability/src/metrics.rs:225-290`). The per-call identifier is process id plus a sequence number (`crates/tn-observability/src/correlation.rs:15-50`), so it restarts with each process ([Q107](#q107), [Q108](#q108), [Q110](#q110)).
- **Tests.** `crates/tn-mcp-remote/tests/edge.rs::the_rate_limit_returns_429_with_retry_after` and `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_flood_does_not_consume_the_quota` cover the global limiter ([Q111](#q111)).

There is no durable usage record, audit log, deduplication key or reconciliation process, and the client's own name (`clientInfo`) is not read or recorded by the edge, observability or common crates ([Q108](#q108), [Q110](#q110)). Documents place per-client limits in a layer in front of the server that knows the client (`docs/01-program/TRANSPORTS.md:70-79`). The deployment guide forbids hosting several tenants in one process because of the cache design (`docs/04-ops-reference/DEPLOYMENT.md:315-322`).

## Assessment

Status picture, counted from the nine records: all nine questions have decision status undecided. Eight are not implemented and one ([Q111](#q111)) is partly implemented, because technical limits exist but no policy model does. All nine are code-verified; none is decided, and none is test-verified as a commercial capability. Only [Q111](#q111) cites passing tests, and those cover the global limiter, not commercial behaviour.

Findings:

- The absence is consistent with a free open-source tool over public data (inference). The risk is an unstated direction, not a defect: if hosting for third parties is intended, the customer definition shapes identity, cache isolation and rate limiting, and is cheaper to decide first ([Q103](#q103), [Q104](#q104); existing issues [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) and [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).
- Entitlements have nothing to attach to. The dispatch layer is a natural single enforcement point (inference), but it needs a caller identity first ([Q105](#q105)). The shared-token design is itself a tracked debt item ([TD-058](tech-debt-register.md#td-058)).
- Lifecycle events (trial, suspension, cancellation) have no object to act on, and credential changes need a restart ([Q106](#q106), [TD-072](tech-debt-register.md#td-072)).
- Usage figures cannot be produced. Candidate units differ in stability: counting internal retries or cache hits would make equal requests cost different amounts (inference, [Q109](#q109)). Metrics are lost on restart, and stdio mode cannot be metered server-side at all ([Q110](#q110)). A metrics export path for long-running remote mode is also missing ([TD-083](tech-debt-register.md#td-083)).
- One caller can consume every caller's allowance, because the inbound limiter is one global bucket, including in public mode ([CR-042](code-review.md#cr-042), [Q111](#q111)).
- Contradiction: `docs/01-program/TESTING-STRATEGY.md:19-21` lists per-client rate and burst caps in remote mode as enforced, but the code has only the global limiter ([Q111](#q111), [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186)).
- Any charge for access to public portal data needs qualified legal review. The licence evidence is in the legal research for the data-rights category, not here ([Q104](#q104)).

## Target direction (proposed)

All of this is proposed. Nothing is approved.

1. **Decide first, design second (proposed).** The Commercial Owner records whether any commercial access model is intended, in an ADR or in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68). The options are: no commercial model, so this category closes as not applicable; anonymous shared-token access only; or an identified-caller model. The trade-off is that deciding early costs little, while designing identity or metering without a decision risks building the wrong target. This is tracked by [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), the same gap that the records for [Q104](#q104) to [Q111](#q111) raise ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)).
2. **Fix the false documentation now (proposed).** Correct `docs/01-program/TESTING-STRATEGY.md` so it describes the limiter as global and points to `docs/01-program/TRANSPORTS.md`. This needs no commercial decision ([#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186)).
3. **If a model is chosen, keep the shape simple (proposed).** Evaluate entitlements as data at the edge or at the dispatch layer, never inside individual tools ([Q105](#q105)). Measure usage at the customer-visible call, treating retries and cache status as attributes rather than units ([Q109](#q109)). Record append-only events with unique call identifiers, stored outside the process ([Q110](#q110)). Derive identity at the edge and operation at dispatch, collecting no more personal data than needed ([Q108](#q108)). Sequence this with the identity work in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57). These are options for the owner, tied to the same decision gap above.
4. **Alternative considered.** Leave per-client limits and any metering to a layer in front of the server, as the documents already say. This keeps the server stateless and simple but gives it no attribution of its own. It is the default if the owner decides there is no commercial model.

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by (gap tokens) |
|---|---|---|---|
| Whether the product has any commercial access model (customers, tiers, metering, quotas), and if so which entities | Commercial Owner | [Q103](#q103), [Q104](#q104) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |
| How entitlements and subscription lifecycle events would be expressed and applied, conditional on the first decision | Commercial Owner | [Q105](#q105), [Q106](#q106) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |
| Which event is the billable unit, and at what attribution granularity | Commercial Owner | [Q107](#q107), [Q108](#q108) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |
| How multi-step calls are counted, and what auditability and reconciliation standard usage records must meet | Commercial Owner | [Q109](#q109), [Q110](#q110) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |
| Whether per-caller quotas, budgets and overage behaviour are wanted, or limits stay technical and global | Commercial Owner | [Q111](#q111) | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) |

The documentation correction [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) is not a decision; it belongs to the Technical Lead. Legal Counsel would need to review any charge for access to public portal data.

## Validation plan

Tests that exist today:

- `crates/tn-mcp-remote/tests/edge.rs::the_rate_limit_returns_429_with_retry_after` shows the global limiter refuses with a retry hint.
- `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_flood_does_not_consume_the_quota` shows refused unauthenticated requests do not spend the bucket.

Neither proves anything about per-caller or commercial behaviour.

Not yet existing, and needed only if a commercial model is approved:

- a recorded owner decision naming the entities, or stating that none are planned, reviewed against [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) and [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) ([Q103](#q103));
- a conformance test that every tool call passes through one policy check ([Q105](#q105));
- a test that a suspended credential is refused on its next request without restart ([Q106](#q106));
- an owner-approved unit definition with worked examples (cache hit, partial result, error, retry), then a test matrix proving one measure per request in each case ([Q107](#q107), [Q109](#q109));
- a test that one call yields one record carrying each approved dimension ([Q108](#q108));
- a reconciliation test where duplicate delivery yields one billed unit ([Q110](#q110));
- a documentation check that no claim of per-client caps remains ([Q111](#q111)).

Reviews and sign-offs: Commercial Owner approval of the decision and unit; Security Owner and Legal Counsel review of identity data collected and of charging for public data.

## Cross-references

- [Q117](11-security-architecture.md#q117) and [Q118](11-security-architecture.md#q118): how end users, client applications and machine integrations are authenticated and which mechanisms are supported. Category 11 owns identity; this category depends on it.
- [Q121](11-security-architecture.md#q121): credential provisioning, rotation and revocation. Category 11 owns it; it bears on the restart-only rotation noted in [Q106](#q106).
- [Q123](11-security-architecture.md#q123) and [Q124](11-security-architecture.md#q124): the authorisation model and its granularity. Category 11 owns roles and permissions; this category only supplies the commercial reason for them.
- [Q112](11-security-architecture.md#q112): critical assets to protect, including usage records. Category 11 owns the asset list.
- [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058) and [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059): usage restrictions on source data and the difference between public access and permission to redistribute or commercialise. Category 5 owns these; this category does not repeat them.
- [Q001](01-product-boundary-and-value-proposition.md#q001) to [Q003](01-product-boundary-and-value-proposition.md#q003): the product abstraction and intended problems. Category 1 owns the product boundary, which decides whether a commercial model is in scope.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 0 | 9 | 0 | 0 |
| 10.1 Customer and subscription model | 4 | 0 | 4 | 0 | 0 |
| 10.2 Metering and billing semantics | 5 | 0 | 5 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 0 | 1 | 8 | 0 |
| 10.1 Customer and subscription model | 4 | 0 | 0 | 4 | 0 |
| 10.2 Metering and billing semantics | 5 | 0 | 1 | 4 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 9 | 0 | 9 | 0 | 0 | 0 | 0 |
| 10.1 Customer and subscription model | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 10.2 Metering and billing semantics | 5 | 0 | 5 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 9 | 0 | 0 | 9 | 0 |
| 10.1 Customer and subscription model | 4 | 0 | 0 | 4 | 0 |
| 10.2 Metering and billing semantics | 5 | 0 | 0 | 5 | 0 |

## Answer records

## 10.1 Customer and subscription model

<a id="q103"></a>

### Q103 — What are the commercial entities in the product: individual users, customer organizations, applications, service accounts, or a combination?

| Field | Value |
|---|---|
| Subcategory | 10.1 Customer and subscription model |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No document names any commercial entity, so the decision is UNDECIDED; no entity records exist in code (NOT_IMPLEMENTED, verified by absence search); a commercial or product owner must state whether such entities are wanted (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

The product has no commercial entities. A grep of crates and servers for customer, tenant, subscription, entitlement, quota, metering and billing finds only unrelated hits and one comment listing multi-tenancy as out of scope (`crates/tn-mcp-remote/src/lib.rs:56-65`). The only principal-like object is a shared bearer token (or no credential in public mode) checked by the remote edge; the edge derives no subject and attaches no identity to the call (`crates/tn-mcp-remote/src/serve.rs:455-482`). Tokens come from `TN_MCP_TOKEN`/`TN_MCP_TOKEN_FILE`, are read at start-up and identify nobody (`crates/tn-mcp-remote/src/auth.rs:10-30`). So individual users, customer organisations, applications and service accounts are all unrepresented; stdio mode has no principal at all. Documents describe authentication as protecting the portals' capacity, not data (`docs/01-program/SECURITY-MODEL.md:279-291`). No document states any commercial intent (see absence search). The licence is Apache-2.0 (`Cargo.toml:9`). Open decisions #68 items 19 and 20 concern a hosted endpoint and ChatGPT/OAuth, not commercial entities.

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- absence — `grep -rniE "monetiz|monetis|pricing|paid tier|subscription tier|commercial" Claude.md CONTRIBUTING.md README.md SECURITY.md docs/01-program docs/04-ops-reference docs/02-server-specs docs/05-architecture` — One hit, an unrelated string in a transport dataset (docs/02-server-specs/MCP-04-data-transport-tn-4.md:121, 'CENTRE COMMERCIAL'). No document states a commercial intent, plan or pricing.
- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — The edge checks the bearer (or public mode), then one global rate limiter, then hands the request to the MCP service; no subject, customer or client identity is derived, recorded or attached to the call.
- code — `crates/tn-mcp-remote/src/lib.rs:56-65` — Crate doc: TLS termination, per-client rate limiting, OAuth 2.1 and multi-tenant isolation are 'deliberately absent'; multi-tenancy is blocked by the single-owner cache rule.
- code — `crates/tn-mcp-remote/src/auth.rs:10-30` — States auth is about who spends the portals' capacity, not data; says if the server ever serves per-user data that is the point to revisit shared tokens; public mode exists for clients that cannot carry a token.
- doc — `docs/01-program/SECURITY-MODEL.md:279-291` — Authentication protects nobody's secrets (there are none); it decides who may spend portal capacity. Public mode is the one supported exception.
- code — `Cargo.toml:9` — Workspace licence is Apache-2.0 (LICENSE is the Apache-2.0 text). Nothing in the repository restricts or conditions use by plan.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decisions list: item 19 asks whether to run a public hosted endpoint and who operates and pays; item 20 asks whether ChatGPT is a v1 target (decides OAuth). Both unchecked. No item concerns customers, tiers or billing.

**Assessment.**

Fact: no entity model exists and none is documented. Inference: this is consistent with a free, open-source tool over public data, and the code comments say the first trigger for identity is per-user data or a blocked client (#57), not commercialisation. The risk is not a defect but an unstated direction: if hosting for third parties is intended (#68 item 19), the answer to 'who is the customer' shapes identity (#57), cache isolation and rate limiting, and is cheaper to decide first.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: the Commercial Owner records whether any commercial access model is intended. If no, close category 10 as not applicable and note it in #68. If yes, choose the entity set (for example organisation, client application) before any identity work, and sequence it with #57. Alternatives: keep anonymous shared-token access only; delegate identity to an external issuer (#57 'worth costing first'). No design is proposed here.

**Validation.** A recorded owner decision (ADR or #68 item) naming the entity types or stating that none are planned; reviewed against #57 and #68 item 19.

**Related questions.** [Q104](#q104), [Q105](#q105), [Q108](#q108), [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036), [Q112](11-security-architecture.md#q112)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q104"></a>

### Q104 — Which capabilities, datasets, query types, and service levels belong to each subscription or entitlement tier?

| Field | Value |
|---|---|
| Subcategory | 10.1 Customer and subscription model |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No tier, plan or service level is defined anywhere (UNDECIDED, NOT_IMPLEMENTED); established by absence search; needs a commercial or product owner (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

No subscription tiers or entitlements exist. All tools of a given server are available to any caller who passes the edge; the edge has no per-caller capability filter (`crates/tn-mcp-remote/src/serve.rs:455-482`). Differences between deployments are by binary and toolset (single-portal binaries list only the tools their portal serves; #68 item 17 is annotated 2026-12-11 as 'kept', although its checkbox is still open, item 18 on an aggregate with `TN_TOOLSETS` is open), not by customer. Service levels are not defined: DEPLOYMENT.md describes rate limit settings `TN_MCP_RPS` and `TN_MCP_BURST` as operator tuning, not entitlements (`docs/04-ops-reference/DEPLOYMENT.md:212-232`), and no availability, latency or support commitment is documented (see absence search for pricing/commercial terms). Dataset and query-type differences exist only as technical limits of the sources (for example DataStore coverage per portal), not as commercial classes. The licence is Apache-2.0 (`Cargo.toml:9`).

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- absence — `grep -rniE "monetiz|monetis|pricing|paid tier|subscription tier|commercial" Claude.md CONTRIBUTING.md README.md SECURITY.md docs/01-program docs/04-ops-reference docs/02-server-specs docs/05-architecture` — One hit, an unrelated string in a transport dataset (docs/02-server-specs/MCP-04-data-transport-tn-4.md:121, 'CENTRE COMMERCIAL'). No document states a commercial intent, plan or pricing.
- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — The edge checks the bearer (or public mode), then one global rate limiter, then hands the request to the MCP service; no subject, customer or client identity is derived, recorded or attached to the call.
- doc — `docs/04-ops-reference/DEPLOYMENT.md:212-232` — Public mode section: TN_MCP_RPS and TN_MCP_BURST become the only control; they are tuning for the operator, not per-customer allowances.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner decisions list: item 19 asks whether to run a public hosted endpoint and who operates and pays; item 20 asks whether ChatGPT is a v1 target (decides OAuth). Both unchecked. No item concerns customers, tiers or billing.
- code — `Cargo.toml:9` — Workspace licence is Apache-2.0 (LICENSE is the Apache-2.0 text). Nothing in the repository restricts or conditions use by plan.

**Assessment.**

Fact: nothing to map tiers onto. Inference: all datasets are public portal data, so any tier boundary would be about service (rate, freshness, support) rather than data ownership; whether charging for access to public data is acceptable is a legal and policy question reserved for people (see the licence questions [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) to [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), which need Legal Counsel). No legal conclusion is drawn here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not define tiers until the Commercial Owner decides whether a commercial model exists (shared gap). If it does, list candidate differentiators as options for the owner: request allowance, concurrency, result size limits, cross-portal tools, support level. Legal Counsel should confirm source-licence compatibility before any charge relating to portal data.

**Validation.** Owner-approved tier table (or recorded decision that none exist) cross-checked against the tool list and the source licences by Legal Counsel.

**Related questions.** [Q103](#q103), [Q105](#q105), [Q111](#q111), [Q112](11-security-architecture.md#q112)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q105"></a>

### Q105 — How will customer entitlements be represented as machine-enforceable policies rather than scattered checks inside individual tools?

| Field | Value |
|---|---|
| Subcategory | 10.1 Customer and subscription model |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No policy model exists; the question presupposes entitlements, which are undecided (UNDECIDED, NOT_IMPLEMENTED); absence verified by code search; resolution needs a commercial decision first, then a technical design (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

There is no entitlement policy representation, centralised or scattered. The only access checks are the edge authenticator (token present and valid, or public mode) and the global rate limiter (`crates/tn-mcp-remote/src/serve.rs:455-482`); tools run with no caller context. A central place that sees every tool call does exist: `crates/tn-mcp-common/src/instrument.rs` applies the response byte budget and argument checks for all tools in one dispatch layer (module doc `crates/tn-mcp-common/src/instrument.rs:12-40`), but it takes no caller input and enforces technical limits, not entitlements. No roles or permissions exist (see current-state absence searches). Single-portal binaries filter their tool lists at build/registration time, not per caller.

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — The edge checks the bearer (or public mode), then one global rate limiter, then hands the request to the MCP service; no subject, customer or client identity is derived, recorded or attached to the call.
- code — `crates/tn-mcp-common/src/instrument.rs:12-40` — Module doc explains why the response budget and argument checks live in the one dispatch layer that sees every tool's result rather than in each tool; shows the existing single-enforcement-point pattern, with no caller identity.
- code — `crates/tn-mcp-remote/src/lib.rs:56-65` — Crate doc: TLS termination, per-client rate limiting, OAuth 2.1 and multi-tenant isolation are 'deliberately absent'; multi-tenancy is blocked by the single-owner cache rule.
- issue — [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) — Records OAuth 2.1 as the option not taken; lists per-client identity and per-client limits as what it would unlock, and names real triggers (a blocked deployment, per-user data, one caller consuming the global limit). Open and unstarted by design.

**Assessment.**

Fact: no entitlement policy and no caller identity to evaluate one against. Inference: the dispatch layer in instrument.rs is the natural single enforcement point if entitlements ever arise, matching the repository's own stated lesson that per-tool checks drift; this is an observation, not a decision. Prerequisite: an identity at the edge (#57) and a decision that entitlements exist.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (only after the shared decision gap resolves to 'yes'): represent entitlements as data evaluated at the edge/dispatch layer, not in tools; keep tools unaware of plans. Alternatives: enforce at a gateway in front (out of scope here, infrastructure). Dependencies: #57, caller identity, Q111 enforcement semantics.

**Validation.** A conformance test that every tool call passes through the one policy check (analogous to existing guard tests), plus a review that no tool reads plan data directly.

**Related questions.** [Q103](#q103), [Q104](#q104), [Q111](#q111), [Q036](04-canonical-data-model-and-semantic-interoperability.md#q036)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q106"></a>

### Q106 — How will subscription changes, trials, suspensions, renewals, and cancellations affect active credentials, sessions, and ongoing access?

| Field | Value |
|---|---|
| Subcategory | 10.1 Customer and subscription model |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No subscriptions or sessions tied to accounts exist, so lifecycle behaviour is undecided and unimplemented; absence verified; owner decision required.

**Current state (fact).**

There are no subscriptions, trials, suspensions, renewals or cancellations. Credentials are static shared tokens read once at start-up; changing or revoking one requires a restart (`crates/tn-mcp-remote/src/config.rs:310-392`; rotation is two restarts and reloading without restart 'is not implemented', `docs/04-ops-reference/DEPLOYMENT.md:200-210`, also #57). Tokens carry no expiry, no state and no link to an account (`crates/tn-mcp-remote/src/auth.rs:10-30`). The server is stateless across calls apart from caches; there is no per-caller session record that lifecycle events could act on (`crates/tn-mcp-remote/src/serve.rs:455-482`). The authenticator is checked per request, so removing a token at restart takes effect on the next request, but already-open streams are cancelled only by the shutdown drain (`docs/04-ops-reference/DEPLOYMENT.md:309-313`), not by credential change.

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-mcp-remote/src/config.rs:310-392` — Token loading from TN_MCP_TOKEN or TN_MCP_TOKEN_FILE at start-up with strength rules; no runtime reload, expiry or per-token state.
- code — `crates/tn-mcp-remote/src/auth.rs:10-30` — States auth is about who spends the portals' capacity, not data; says if the server ever serves per-user data that is the point to revisit shared tokens; public mode exists for clients that cannot carry a token.
- issue — [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) — Records OAuth 2.1 as the option not taken; lists per-client identity and per-client limits as what it would unlock, and names real triggers (a blocked deployment, per-user data, one caller consuming the global limit). Open and unstarted by design.
- doc — `docs/04-ops-reference/DEPLOYMENT.md:200-210` — Token rotation: tokens are read once at start-up, rotation is two restarts, and 'Reloading tokens without a restart is not implemented.'
- doc — `docs/04-ops-reference/DEPLOYMENT.md:309-313` — Shutdown: SIGTERM/SIGINT drain, open streams cancelled, in-flight requests get TN_MCP_DRAIN_SECONDS; no credential-driven termination.

**Assessment.**

Fact: revocation is by restart. Inference: with no accounts, lifecycle effects have nothing to attach to; #57 itself lists revoking one client without a restart as a benefit of identity. The question matters only if commercial entities are introduced.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (conditional on the shared decision): if accounts exist, decide for each lifecycle event (trial end, suspension, cancellation) whether in-flight calls finish and when credentials stop working; require the policy check to be evaluated per request so changes apply without restart. Not designed here.

**Validation.** Owner-approved lifecycle table plus a test that a suspended credential is refused on its next request without restart.

**Related questions.** [Q103](#q103), [Q105](#q105), [Q111](#q111), [Q112](11-security-architecture.md#q112)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 10.2 Metering and billing semantics

<a id="q107"></a>

### Q107 — What constitutes a billable unit: request, tool invocation, record returned, dataset accessed, query complexity, computation consumed, or another measurable event?

| Field | Value |
|---|---|
| Subcategory | 10.2 Metering and billing semantics |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No billable unit is defined in docs or code (UNDECIDED, NOT_IMPLEMENTED); verified by absence search; needs the owner to choose (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

No billable unit is defined and no billing exists (verified by the absence searches). What the code can count today is operational: per-tool call counters and latency buckets, plus process-wide upstream retry, failure and cache hit/miss counters, held in memory and not tied to a caller (`crates/tn-observability/src/metrics.rs:225-290`). A per-call identifier exists as process id plus sequence (`crates/tn-observability/src/correlation.rs:40-50`). Rows returned per call and bytes are bounded by per-tool caps and a response byte budget applied in the dispatch layer (`crates/tn-mcp-common/src/instrument.rs:12-40`), but those quantities are not recorded. One MCP request can cause several upstream portal requests, retries and cache hits, so the candidate units (request, tool call, record, dataset, computation) are not equal and none is measured as a usage figure.

**Evidence.**

- absence — `grep -rniE "billing|invoice|metering|usage.?record|chargeable" crates servers --include=*.rs --include=*.toml` — No hits for billing, invoice, metering, usage record or chargeable. No hits for 'plan'/'tier' in a commercial sense either (only unrelated PDF page plan and a 'Tier-3' crate doc).
- absence — `grep -rniE "monetiz|monetis|pricing|paid tier|subscription tier|commercial" Claude.md CONTRIBUTING.md README.md SECURITY.md docs/01-program docs/04-ops-reference docs/02-server-specs docs/05-architecture` — One hit, an unrelated string in a transport dataset (docs/02-server-specs/MCP-04-data-transport-tn-4.md:121, 'CENTRE COMMERCIAL'). No document states a commercial intent, plan or pricing.
- code — `crates/tn-observability/src/metrics.rs:225-290` — record_call keyed by tool name (unknown names folded into one bucket), plus global upstream retry/failure/cache counters; in-memory, no caller dimension.
- code — `crates/tn-observability/src/correlation.rs:40-50` — CallId is process id plus sequence, an operational correlation id, not a durable unique usage identifier.

**Assessment.**

Fact: only operational counters. Inference: because the data is public and the cost driver for this server is portal capacity (SECURITY-MODEL.md:279-291), a capacity-based unit (upstream requests) and a call-based unit (tool invocations) would be the closest to real cost, but choosing is a commercial decision; a record-count unit would be easiest to explain but hardest to meter across caches and partial results. No pricing figures are proposed.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (conditional): the Commercial Owner selects the unit after deciding whether a commercial model exists; present options with trade-offs (tool invocation: simple, ignores size; upstream request: tracks portal cost, hidden from customers; record or byte volume: fair, cache-dependent). Prefer a unit that can be observed at the single dispatch layer.

**Validation.** Owner-approved definition of the unit with worked examples (cache hit, partial result, error, retry) agreed before any meter is built.

**Related questions.** [Q108](#q108), [Q109](#q109), [Q110](#q110), [Q111](#q111)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q108"></a>

### Q108 — At what granularity must usage be attributed: customer, organization, user, client application, tool, dataset, operation, and request?

| Field | Value |
|---|---|
| Subcategory | 10.2 Metering and billing semantics |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No attribution requirement is stated and the code has no caller dimension (UNDECIDED, NOT_IMPLEMENTED); verified by code reading and absence search; owner decision required.

**Current state (fact).**

Usage cannot be attributed to a customer, organisation, user or client application because none is identified: the edge records no subject (`crates/tn-mcp-remote/src/serve.rs:455-482`) and the token identifies nobody (`crates/tn-mcp-remote/src/auth.rs:10-30`). Attribution to tool exists only as in-memory per-tool counters (`crates/tn-observability/src/metrics.rs:225-240`). Attribution to a request exists only as a per-call correlation id in tracing spans, which are log lines to standard error, not stored records (`crates/tn-observability/src/correlation.rs:40-50`). Dataset and operation are not recorded as dimensions: counters are keyed by tool name only. The MCP client's own identity (clientInfo sent at initialisation) is not read or recorded by the edge, observability or common crates (see grep). The documented per-client limit position is that it belongs to a proxy that knows the client (`docs/01-program/TRANSPORTS.md:70-79`).

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — The edge checks the bearer (or public mode), then one global rate limiter, then hands the request to the MCP service; no subject, customer or client identity is derived, recorded or attached to the call.
- code — `crates/tn-mcp-remote/src/auth.rs:10-30` — States auth is about who spends the portals' capacity, not data; says if the server ever serves per-user data that is the point to revisit shared tokens; public mode exists for clients that cannot carry a token.
- code — `crates/tn-observability/src/metrics.rs:225-240` — Counters are keyed by tool name only; no customer, dataset or client dimension.
- code — `crates/tn-observability/src/correlation.rs:40-50` — Correlation id has no subject component.
- doc — `docs/01-program/TRANSPORTS.md:70-79` — Table of what is not done: per-client rate limiting (belongs to the layer that knows the client), OAuth 2.1, multi-tenant isolation ('shared hosting needs a design pass first').
- absence — `grep -rniE "client_info|clientinfo|user.agent" crates/tn-mcp-remote crates/tn-observability crates/tn-mcp-common --include=*.rs` — One hit only: a test fixture sending clientInfo in crates/tn-mcp-remote/tests/edge.rs:126. The connecting client's name is not read or recorded by the edge, observability or common crates.

**Assessment.**

Fact: the only attribution dimensions are tool and per-call id, and neither is persisted. Inference: coarse attribution (per credential) would need the edge to tag the call; finer attribution (dataset, operation) would need tools to report it, a cross-cutting change. Required granularity depends on the billing model, which is undecided.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (conditional): decide the minimum attribution dimensions with the unit (Q107). Prefer deriving customer or credential at the edge and operation/dataset in the dispatch layer, not in each tool. Do not collect personal data beyond what billing needs; privacy review is a Legal Counsel concern.

**Validation.** A written dimension list approved by the owner and a test showing one call produces one record carrying each approved dimension.

**Related questions.** [Q103](#q103), [Q107](#q107), [Q109](#q109), [Q110](#q110)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q109"></a>

### Q109 — How will usage measurement remain consistent when a single user request triggers multiple internal operations, source calls, joins, or derived computations?

| Field | Value |
|---|---|
| Subcategory | 10.2 Metering and billing semantics |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No usage measurement exists, so consistency across fan-out is undefined (UNDECIDED, NOT_IMPLEMENTED); fan-out behaviour itself was verified in code; resolution needs the owner to define the unit first.

**Current state (fact).**

A tool call can trigger several internal operations: HTTP requests with retries and a per-host token bucket where every attempt including retries waits for a token (`crates/tn-http/src/client.rs:128-165`, `crates/tn-http/src/rate.rs`), cache lookups counted as hit, miss, stale-served (`crates/tn-observability/src/metrics.rs:259-280`), and upstream retry and failure counters (`crates/tn-observability/src/metrics.rs:248-258`). Those counters are process-wide and are not associated with the tool call or caller that caused them. The dispatch layer sees each tool call once and its serialized result (`crates/tn-mcp-common/src/instrument.rs:12-40`), so a per-call measurement point exists, but no code attributes upstream requests, cache hits or derived computation to it. No usage figure is therefore consistent or inconsistent: none is produced.

**Evidence.**

- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-http/src/client.rs:128-165` — Per-host process-wide limiter shared by all clients of a host; retries consume tokens like first attempts; not per caller or per tool call.
- code — `crates/tn-observability/src/metrics.rs:248-280` — Upstream retry/failure and cache counters are global atomics, not tied to a call.
- code — `crates/tn-mcp-common/src/instrument.rs:12-40` — Dispatch layer is the single point that sees every tool call and result.
- code — `crates/tn-http/src/client.rs:426-434` — The retry loop waits on the host limiter before every attempt, retries included, so one call can spend several upstream tokens.

**Assessment.**

Fact: no per-call roll-up of internal work exists. Inference: because retries and cache hits vary with portal health and cache state, a unit that counts internal operations would make the same request cost different amounts; a unit anchored to the customer-visible call would be stable. That is an input to the owner's decision, not a conclusion.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (conditional): bill or count on the customer-visible event (the dispatch-layer call), and keep internal operations as diagnostic cost data; record retries and cache status as attributes rather than units. Alternatives in Q107.

**Validation.** A test matrix (cache hit, retry then success, partial failure, multi-source call) showing the measure per request equals the approved definition in each case.

**Related questions.** [Q107](#q107), [Q108](#q108), [Q110](#q110)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q110"></a>

### Q110 — How will usage records be made auditable, deduplicated, reconciled, and sufficiently accurate for billing and customer reporting?

| Field | Value |
|---|---|
| Subcategory | 10.2 Metering and billing semantics |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No usage records exist to audit or reconcile (UNDECIDED, NOT_IMPLEMENTED); verified by absence search of audit logs and usage records; requires owner decisions on accuracy and retention.

**Current state (fact).**

No durable usage record, audit log of tool calls, deduplication key or reconciliation process exists (absence search). The call id is process id plus sequence (`crates/tn-observability/src/correlation.rs:40-50`), so it restarts with each process and is not globally unique across restarts or replicas. Metrics are in memory and dumped as a snapshot on request or at shutdown (`crates/tn-observability/src/metrics.rs:287`; shutdown logging described in `docs/04-ops-reference/DEPLOYMENT.md:309-313`); a crash or restart loses them. Per-call tracing spans go to standard error with no caller identity. Storage of records would also be a new persistent state, which the repository's cache policy restricts to one owner per volume (`docs/04-ops-reference/DEPLOYMENT.md:315-322`).

**Evidence.**

- absence — `grep -rniE "audit.?log|audit trail|usage record|access log|idempoten" crates servers --include=*.rs` — No audit log, audit trail, usage record or access log hits. The only 'idempoten' hits are a doc comment on a retry method and idempotent_hint tool annotations (MCP read-only hints), not call deduplication.
- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-observability/src/correlation.rs:40-50` — Display format process-sequence; not unique across restarts.
- code — `crates/tn-observability/src/metrics.rs:287-300` — snapshot() returns an in-memory value; no persistence.
- doc — `docs/04-ops-reference/DEPLOYMENT.md:315-322` — 'Multi-tenancy. Do not host several tenants in one process' because the cache design forbids it.

**Assessment.**

Fact: nothing meets any of the four properties (auditable, deduplicated, reconciled, accurate). Inference: stdio mode runs on the user's machine, so server-side accounting there would be neither possible nor appropriate; only remote mode could ever produce records. Accuracy requirements depend on whether money is involved, which is undecided. Persisting caller-linked records also raises data-protection questions for Legal Counsel.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (conditional): if billing is needed, emit append-only events with a globally unique call id at the dispatch layer, reconcile against an independent source, and keep storage outside the server process. Define accuracy tolerance with the owner. Not designed here.

**Validation.** A reconciliation test over a recorded session showing event count equals the number of calls, with duplicate delivery producing one billed unit.

**Related questions.** [Q107](#q107), [Q109](#q109), [Q111](#q111), [Q112](11-security-architecture.md#q112)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q111"></a>

### Q111 — How will quotas, rate allowances, query budgets, feature entitlements, and overage behavior be represented and enforced consistently?

| Field | Value |
|---|---|
| Subcategory | 10.2 Metering and billing semantics |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** Technical, uniform limits exist (one global inbound rate limiter with 429 overage, per-host outbound limiters, a response byte budget), but per-caller quotas, budgets, feature entitlements and any shared policy representation are absent (PARTIAL). TRANSPORTS.md records only that per-client rate limits are left to a proxy; no commercial allowance or overage model is decided (UNDECIDED). The global limiter is exercised by passing edge tests and the absences were verified by code search; overall CODE_VERIFIED because the central claim is about absent mechanisms. Needs an owner decision (HUMAN_DECISION_REQUIRED).

**Current state (fact).**

What exists: one global inbound token-bucket limiter for the whole remote edge, checked after authentication, returning 429 with Retry-After (`crates/tn-mcp-remote/src/serve.rs:222-225`, `:455-482`; tests passed in the audit run: `the_rate_limit_returns_429_with_retry_after`, `an_unauthenticated_flood_does_not_consume_the_quota` in `crates/tn-mcp-remote/tests/edge.rs`); per-host outbound limiters shared by all callers (`crates/tn-http/src/client.rs:128-165`); a response byte budget and per-tool row caps in the dispatch layer (`crates/tn-mcp-common/src/instrument.rs:12-40`); fixed limits of at most 512 open connections and a ten-second progress timeout (`README.md:1078-1083`). What does not exist: per-caller quotas, daily or monthly budgets, feature entitlements, overage behaviour or any shared representation of them. Documents decide that per-client limits belong to the proxy layer that knows the client (`docs/01-program/TRANSPORTS.md:70-79`, `docs/04-ops-reference/DEPLOYMENT.md:250-262`). Contradiction: `docs/01-program/TESTING-STRATEGY.md:19-21` lists 'per-client RPS and burst caps in remote mode' as an enforced bound, but the code limiter is global and none is per client (verified at `crates/tn-mcp-remote/src/serve.rs:222-225`).

**Evidence.**

- code — `crates/tn-mcp-remote/src/serve.rs:455-482` — Auth then one global limiter check then the MCP service; denial returns 429 with Retry-After.
- code — `crates/tn-mcp-remote/src/serve.rs:222-225` — The limiter is built once from config requests_per_second and burst; one shared bucket.
- test — `crates/tn-mcp-remote/tests/edge.rs::the_rate_limit_returns_429_with_retry_after` — Passed in test_all.log: at RPS 1 and burst 1 a 429 with Retry-After appears within 8 requests.
- test — `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_flood_does_not_consume_the_quota` — Passed in test_all.log: unauthenticated requests are refused with 401 before the limiter, so they do not spend the bucket.
- doc — `docs/01-program/TRANSPORTS.md:70-79` — Per-client limiting is deliberately left to the layer that knows the client; global limit protects portals.
- doc — `docs/01-program/TESTING-STRATEGY.md:19-21` — Claims per-client RPS and burst caps in remote mode; contradicts the code, which has a single global limiter.
- absence — `grep -rniE "tenant|entitlement|quota|metering|billing|subscription|customer|pricing|overage|monetiz|monetis" crates servers --include=*.rs` — Hits are only governor rate-limit Quota values in tn-http (crates/tn-http/src/client.rs:128-162), a doc comment on MCP list-changed subscriptions (crates/tn-mcp-common/src/identity.rs:86), the word 'quota' in two edge-test/serve comments about the inbound rate bucket, unrelated words (quotable, pricing table column name) and the single out-of-scope comment in crates/tn-mcp-remote/src/lib.rs:58. No commercial concept exists in code.
- code — `crates/tn-http/src/client.rs:128-165` — Outbound per-host token buckets shared across all callers.
- doc — `README.md:1078-1083` — Two fixed limits: at most 512 open connections and ten seconds to make progress; recommends a proxy with per-client limits in front.

**Assessment.**

Fact: limits exist only as technical protections, uniform for everyone; one heavy caller can consume the shared allowance (the scenario #57 names). Overage today means a 429, not a charge or degradation. Inference: since the global limiter, per-host limiters and byte budgets are separate mechanisms with separate configuration, a future allowance model would have to relate them deliberately or they will drift. The TESTING-STRATEGY wording overstates the protection and should be corrected regardless of the commercial decision.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) correct TESTING-STRATEGY.md now to say the remote limiter is global (small documentation fix, independent of any commercial decision). (2) Conditional on the shared decision, define one policy representation covering rate, volume budget and feature access, evaluated at the edge/dispatch layer; overage behaviours (reject, throttle, bill) are the owner's choice. Alternatives: leave per-client limits to a fronting proxy as documented.

**Validation.** Documentation: grep shows no remaining claim of per-client caps. Policy: tests for each overage behaviour chosen, demonstrating one shared policy source.

**Related questions.** [Q104](#q104), [Q105](#q105), [Q107](#q107), [Q109](#q109), [Q110](#q110)

**GitHub work.**

- [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps — Documentation P3 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q103](#q103), [Q104](#q104), [Q105](#q105), [Q106](#q106), [Q107](#q107), [Q108](#q108), [Q109](#q109), [Q110](#q110), [Q111](#q111) |
| [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186) TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps | Documentation | P3 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q111](#q111) |
