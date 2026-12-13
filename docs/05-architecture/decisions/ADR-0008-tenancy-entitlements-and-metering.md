# ADR-0008: Tenancy, entitlements and metering

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Commercial Owner |
| Questions | [Q008](../audit-2026-12/01-product-boundary-and-value-proposition.md#q008), [Q103](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q105](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q105), [Q106](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q106), [Q107](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q107), [Q108](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q108), [Q109](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q109), [Q110](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q110), [Q111](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q129](../audit-2026-12/11-security-architecture.md#q129), [Q130](../audit-2026-12/11-security-architecture.md#q130), [Q131](../audit-2026-12/11-security-architecture.md#q131), [Q132](../audit-2026-12/11-security-architecture.md#q132), [Q133](../audit-2026-12/11-security-architecture.md#q133), [Q167](../audit-2026-12/11-security-architecture.md#q167) |
| Decision issue | [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114) Decide whether the product has any commercial access model, and if so its entitlements and metering |

## Context and problem

Nothing commercial exists in the repository. Searches of the Rust sources for tenant, entitlement, quota, metering, billing, subscription, customer and pricing terms, and of the top-level and programme documents for pricing terms, found only unrelated hits ([Q103](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q107](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q107)). The code licence is Apache-2.0 (`Cargo.toml:9`). All tools and data are available to every caller ([Q008](../audit-2026-12/01-product-boundary-and-value-proposition.md#q008)).

What exists is technical, and each piece sits in one place:

- The remote edge checks a shared bearer token, or allows public mode, then applies one global rate limiter; it attaches no identity to the call (`crates/tn-mcp-remote/src/serve.rs:455-482`, `crates/tn-mcp-remote/src/serve.rs:222-225`).
- The dispatch layer is the one place that sees every tool call and result; it applies argument checks and response budgets and takes no caller input (`crates/tn-mcp-common/src/instrument.rs:12-40`; [Q105](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q105)).
- Outbound per-host token buckets are shared by all callers (`crates/tn-http/src/client.rs:128-165`).
- Per-tool counters and a latency histogram are kept in memory, keyed by tool name only, and the per-call identifier is process id plus a sequence number, so it restarts with each process (`crates/tn-observability/src/metrics.rs:225-290`, `crates/tn-observability/src/correlation.rs:15-50`; [Q107](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q107), [Q110](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q110)).
- The library lists multi-tenant isolation as deliberately absent (`crates/tn-mcp-remote/src/lib.rs:56-65`), and the deployment guide forbids hosting several tenants in one process because the cache design requires one owner per cache volume (`docs/04-ops-reference/DEPLOYMENT.md:315-322`).

There is no durable usage record, deduplication key or reconciliation process, and stdio mode cannot be metered by the server at all ([Q110](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q110)). Fourteen of the sixteen questions in this record are recorded as undecided. The other two, [Q129](../audit-2026-12/11-security-architecture.md#q129) and [Q130](../audit-2026-12/11-security-architecture.md#q130), are recorded as decided only in the sense that the documents prohibit hosting several tenants in one process and keep cache keys shared because all cached data is public; the answer for [Q129](../audit-2026-12/11-security-architecture.md#q129) notes that this is a prohibition rather than an isolation model, and neither answer says whether tenancy is in scope.

The problem: whether the product will ever have customers, tiers, quotas or metering is a commercial decision. Identity, cache isolation and rate limiting would be designed differently depending on the answer, so deciding first is cheaper than designing without a decision ([R-23](../audit-2026-12/architecture-risk-register.md#r-23)).

## Decision drivers

- Avoid building identity or metering infrastructure for a commercial model that may never exist.
- Avoid foreclosing a hosted or paid offering through choices made now (for example cache keys without a tenant dimension).
- Any charge connected to public portal data raises questions that need qualified legal review ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)).
- Fairness between callers on a shared deployment: one caller can consume every caller's allowance today ([CR-042](../audit-2026-12/code-review.md#cr-042)).

## Constraints and requirements

- No pricing, plan or customer strategy is proposed by this audit; those belong to the Commercial Owner.
- Reuse and redistribution terms of each source must be reviewed by Legal Counsel before any paid capability is designed ([#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)).
- Identity at the edge is decided in [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md); entitlements need an identity to attach to.
- Infrastructure and hosting choices are out of scope.

## Options considered

These options are set out for the Commercial Owner. This record does not choose among them.

**Option 1: no commercial access model.** The open-source servers expose all capabilities to every caller; any rate or quota policy stays technical and global, or lives in a layer in front of the server, as the documents already say.

- Gains: no new state; the remote edge stays simple; this audit category closes as not applicable.
- Costs: the server can attribute nothing to a caller; a hosted service by anyone would need its own front layer.

**Option 2: anonymous shared-token access with per-token limits.** Tokens carry labels; limits and counters are per label; no customer accounts.

- Gains: fair sharing and coarse usage figures without accounts.
- Costs: no lifecycle (trial, suspension, cancellation) beyond adding or removing tokens; labels are configuration, not customers.

**Option 3: identified callers with entitlements and metering.** Customers, plans, entitlements evaluated as data, usage recorded as append-only events.

- Gains: supports a hosted or paid service.
- Costs: requires caller identity ([ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md)), a tenancy model, durable usage records outside the process, and legal review of charging for access to public data.

If Option 2 or 3 is chosen, the answer records describe the shape they would take (options for the owner, not decisions):

- Evaluate entitlements at the edge or the dispatch layer, never inside individual tools ([Q105](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q105)).
- Count the customer-visible call as the unit, with retries and cache status as attributes rather than units, so equal requests cost the same ([Q109](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q109)).
- Record append-only events with unique call identifiers stored outside the process ([Q110](../audit-2026-12/10-commercial-access-entitlements-and-usage-accounting.md#q110)).
- Use one process per tenant first, because the cache design forbids shared tenancy in one process ([Q129](../audit-2026-12/11-security-architecture.md#q129), [Q131](../audit-2026-12/11-security-architecture.md#q131)).

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Recommended for the Commercial Owner to decide, in this order:

1. Whether the product has any commercial access model: Option 1, 2 or 3 ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)). Information needed: the product definition from [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md); Legal Counsel's review of source terms ([ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)); whether a hosted endpoint is planned (item 19 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)); and the identity decision in [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md).
2. Only if Option 2 or 3 is chosen: how entitlements and lifecycle events are expressed ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)); the billable unit and attribution granularity ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)); how multi-step calls are counted and what audit and reconciliation standard usage records meet ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)); and whether per-caller quotas and overage behaviour are wanted ([#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114)).
3. The Product Owner decides whether multi-tenant hosting is in scope and, if so, the isolation model ([#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115)). The answer records point out that process-per-tenant is the only approach the current cache design allows.

Independently of the decision, and needing no commercial input: correct `docs/01-program/TESTING-STRATEGY.md`, which describes per-client caps that do not exist ([#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186)).

Rationale for the ordering: every later choice depends on the first, and the first costs little to make. This record does not recommend an option because the choice is commercial and depends on legal input.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **No commercial access model (Option 1).** Every tool and every source is available to every caller that passes the edge. There are no customers, tiers, entitlements, quotas per customer, trials, suspensions or billing. Limits stay technical and global: per-portal outbound rate limits, per-call row and byte budgets, and the one global request limiter at the remote edge (`crates/tn-mcp-remote/src/serve.rs:466-474`). Options 2 and 3 are not adopted.
2. **No metering.** The servers record no usage per caller and keep no durable usage record. The in-process counters stay what they are: per tool, per process, lost on restart (`crates/tn-observability/src/metrics.rs:225-240`). A call identifier that restarts with each process (`crates/tn-observability/src/correlation.rs:15-50`) is for log correlation only and is not a billing key. In stdio mode the server cannot meter at all, and that is accepted.
3. **Fairness between callers is an operator concern, not a server feature.** One caller can use up the shared edge allowance (CR-042). The server does not add per-caller limits for this reason. An operator who needs them puts them in the proxy in front, as `docs/01-program/TRANSPORTS.md:77` already says. The abuse-prevention decision for remote mode is taken in #129 and is not pre-empted here.
4. **Single tenant only; no multi-tenant hosting.** One deployment serves one operator and one trust domain. An operator who serves several organisations runs one process and one cache volume per organisation. This is policy, not only an absence. The cache design already enforces one owner per cache directory (`docs/05-architecture/state-and-cache-policy.md:34-38`), and `docs/04-ops-reference/DEPLOYMENT.md:315-322` already tells operators not to share a process. In-process tenancy is rejected: it would need a tenant part in every cache key, identifier and cursor and a request-context mechanism that does not exist.
5. **Cache keys carry data identity only.** A cache key names the data (for example a resource id), never a caller. This is correct because all cached data is public portal data. Any future caller-specific data needs its own decision and a cross-caller test before it is cached. A review of every cache call site against this rule is filed as new work.
6. **Readiness and counters need no scoping.** Under one process per operator, and because any valid token holder already sees readiness detail, the readiness report (`crates/tn-mcp-remote/src/serve.rs:425-440`) and the global counters describe the operator's own deployment. Nothing is scoped by tenant.
7. **Nothing commercial is built, and no legal conclusion is drawn.** The code is licensed Apache-2.0 (`Cargo.toml:9`) and no charge or restriction exists in it. The legal review of source terms (#118) is not needed to take this decision, because nothing restricts or charges for access. It stays open for its own reasons: reuse and attribution terms must still be relayed accurately.
8. **Documentation fix.** `docs/01-program/TESTING-STRATEGY.md:20` claims per-client request caps that do not exist. It is corrected under #186.

What would reopen the question. Reconsider if any of these is observed: a person other than the owner proposes a hosted or paid offering; one deployment must serve more than one organisation; a named caller is shown to starve the others on a deployment that cannot put a proxy in front; the legal review of source terms returns a restriction that the servers must enforce.

Decided in other records: the abuse-prevention model for remote mode (ADR-0007, #129) and the rule for combining sources (ADR-0004, #119).

What stays open:

- The legal review of reuse, redistribution and attribution terms (#118).

Owner role for this record: the Commercial Owner role named in the record header. No review date is set. The conditions above are the triggers.

Status: ACCEPTED. Option 1 is taken in full: no commercial access model, no entitlements, no metering and no multi-tenant hosting in v1; nothing is built.

## Consequences and trade-offs

- Option 1: simplest; the audit questions on metering and entitlements become not applicable; fairness between callers on a shared deployment must be handled outside the server.
- Option 2: modest code in the edge and observability crates; usage figures become available per label but are lost on restart unless exported.
- Option 3: substantial new components (identity, tenancy, durable usage store) and new obligations (retention of usage records, reconciliation, legal review); the stateless design changes.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-remote` (edge, limiter), `crates/tn-mcp-common` (dispatch as a possible enforcement point), `crates/tn-observability` (counters, call identifiers), `crates/tn-cache` (tenant isolation of caches).
- Contracts: remote-mode configuration; any future usage-record format.
- Data domains: caller identity and usage records (none exist today).

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Privacy: usage records and caller identity are new personal or commercial data; collect no more than needed and decide retention with [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
- Security: entitlements without strong identity can be bypassed by token sharing; Option 3 depends on [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md).
- Legal and Tunisia-specific: charging for access to Tunisian public data, or redistributing it, needs qualified legal review of the national open-data licence and each source's terms; nothing here is a legal conclusion.
- Compatibility: adding labels or quotas changes remote-mode configuration, not the tool surface.

## Validation

- The decision is recorded in this record or in [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), with the owner and date.
- If Option 2 or 3: tests prove one caller cannot exhaust another caller's allowance; usage events are unique per call and survive a restart; entitlements are enforced at one layer, checked by a conformance test that no tool reads plan data.
- If multi-tenancy is in scope: a test proves cache keys and caches cannot cross tenants.

## Review this decision when

- A hosted endpoint or paid offering is proposed.
- A deployment serves more than one organisation.
- Legal Counsel's review of source terms is returned.
- A caller is shown to consume the shared allowance of others.

## Related work

- Gaps: [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#115](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/115), [#114](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/114), [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119).
- Risks: [R-23](../audit-2026-12/architecture-risk-register.md#r-23), [R-08](../audit-2026-12/architecture-risk-register.md#r-08), [R-03](../audit-2026-12/architecture-risk-register.md#r-03).
- Code review and debt: [CR-042](../audit-2026-12/code-review.md#cr-042), [TD-058](../audit-2026-12/tech-debt-register.md#td-058), [TD-083](../audit-2026-12/tech-debt-register.md#td-083), [TD-072](../audit-2026-12/tech-debt-register.md#td-072).
- Existing issues: [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0004](ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md), [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md), [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
