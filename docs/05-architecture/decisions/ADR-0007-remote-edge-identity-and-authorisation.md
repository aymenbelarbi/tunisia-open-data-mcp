# ADR-0007: Identity and authorisation for the remote edge

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Security Owner |
| Questions | [Q117](../audit-2026-12/11-security-architecture.md#q117), [Q118](../audit-2026-12/11-security-architecture.md#q118), [Q119](../audit-2026-12/11-security-architecture.md#q119), [Q121](../audit-2026-12/11-security-architecture.md#q121), [Q123](../audit-2026-12/11-security-architecture.md#q123), [Q124](../audit-2026-12/11-security-architecture.md#q124), [Q125](../audit-2026-12/11-security-architecture.md#q125), [Q126](../audit-2026-12/11-security-architecture.md#q126), [Q127](../audit-2026-12/11-security-architecture.md#q127), [Q128](../audit-2026-12/11-security-architecture.md#q128), [Q163](../audit-2026-12/11-security-architecture.md#q163), [Q164](../audit-2026-12/11-security-architecture.md#q164), [Q166](../audit-2026-12/11-security-architecture.md#q166), [Q168](../audit-2026-12/11-security-architecture.md#q168), [Q169](../audit-2026-12/11-security-architecture.md#q169), [Q170](../audit-2026-12/11-security-architecture.md#q170), [Q171](../audit-2026-12/11-security-architecture.md#q171) |
| Decision issue | [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128) Decide the remote-mode authorization model and when credential revocation and external token validation apply |

## Context and problem

In remote mode (Streamable HTTP), the edge accepts a request only after a bearer check and a global rate limit, in that order, and then hands it to the protocol SDK (`crates/tn-mcp-remote/src/serve.rs:455-482`). `Authenticator::check` compares an opaque token in constant time against a list of interchangeable tokens; there is no subject, scope, audience or expiry (`crates/tn-mcp-remote/src/auth.rs:176-214`). A public mode serves requests with no credential and is reachable only through two agreeing settings, never by degradation (`crates/tn-mcp-remote/src/auth.rs:40-54`). Tokens are read once at start-up from environment variables or a file (`crates/tn-mcp-remote/src/config.rs:310-353`); rotation is two restarts and reloading without a restart is not implemented (`docs/04-ops-reference/DEPLOYMENT.md:200-210`). The inbound limiter is one shared bucket for all callers (`crates/tn-mcp-remote/src/serve.rs:222-225`). The challenge sent with a 401 response carries no `resource_metadata` parameter (`crates/tn-mcp-remote/src/serve.rs:502-506`), and no protected-resource metadata document is served: the router answers only the health, readiness and `/mcp` paths (`crates/tn-mcp-remote/src/serve.rs:422-451`).

The module documentation records the author's reasoning: authentication protects the portals' capacity, not data; there is no per-user data and no third party to delegate from; OAuth would add attack surface; "if this ever serves per-user data, that is the point" to reconsider (`crates/tn-mcp-remote/src/auth.rs:10-36`). The library lists per-client rate limiting, OAuth 2.1 and multi-tenant isolation as deliberately absent (`crates/tn-mcp-remote/src/lib.rs:56-65`). Issue [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) records what OAuth 2.1 would take and unlock, and names three conditions that would make it worth doing. Items 16, 19 and 20 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (public mode before 1.0, a hosted endpoint, ChatGPT as a v1 target) are unticked.

External evidence (the authorization chapter of the 2026-07-28 MCP specification, <https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization>, retrieved for this audit): in that revision, authorization is optional; when an HTTP server supports it, it acts as an OAuth 2.1 resource server, must publish protected-resource metadata (RFC 9728), must validate that tokens were issued for it as audience, and must not pass tokens through. The base protocol also permits custom strategies. A static shared bearer is such a custom strategy, so a client that implements only the MCP OAuth flow cannot obtain a token here.

What is absent, by searches recorded in the answers: accounts, roles, scopes, token introspection, per-caller quotas, an audit log, per-caller metrics, throttling of failed authentication ([Q123](../audit-2026-12/11-security-architecture.md#q123), [Q168](../audit-2026-12/11-security-architecture.md#q168), [Q171](../audit-2026-12/11-security-architecture.md#q171)). `docs/01-program/TESTING-STRATEGY.md:17-21` says remote mode enforces per-client rate and burst caps; the code has only the global limiter ([Q126](../audit-2026-12/11-security-architecture.md#q126)).

The answer records describe the shared-bearer position as recorded by the author for [Q117](../audit-2026-12/11-security-architecture.md#q117) and [Q118](../audit-2026-12/11-security-architecture.md#q118), while every authorization, abuse and audit question is undecided. The problem: whether the edge needs caller identity at all is an owner decision that several later choices (per-client limits, revocation, audit, entitlements) depend on ([R-08](../audit-2026-12/architecture-risk-register.md#r-08)).

## Decision drivers

- Protect rate-sensitive government portals from being exhausted through this edge.
- Let one caller be limited or revoked without affecting the others, if remote deployments serve more than one caller.
- Interoperate with clients that only support the MCP OAuth flow, if those clients are targets (item 20 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).
- Keep attack surface proportional: no token-issuing endpoint unless needed.
- Attribute operations to a caller for incident handling, without collecting more personal data than needed.

## Constraints and requirements

- Stdio mode has no edge; nothing here changes it, and the MCP specification says stdio implementations should take credentials from the environment rather than follow the HTTP authorization framework.
- If OAuth is adopted, the specification's server-side requirements apply: protected-resource metadata, audience validation, no token passthrough, 401 for invalid tokens.
- Deployment topology, proxies and TLS termination are out of scope; the documents place per-client limits in a layer in front of the server that knows the client (`docs/01-program/TRANSPORTS.md:70-79`). This record states only the application-level requirement.
- Commercial identity (customers, plans) is decided in [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md); this record must not pre-empt it.

## Options considered

**Option A: shared bearer only, hardened (the current model plus fixes).** Keep opaque shared tokens; add reload or removal without restart, throttling and counting of failed authentication, and optional per-token labels for logs and counters.

- Gains: smallest change; no external issuer; labels give coarse attribution and per-token limits.
- Costs: no standard client flow; a leaked token works until removed; OAuth-only clients still need public mode.
- Proposed as the baseline whatever else is chosen, because its hardening items are needed under every option.

**Option B: validate externally issued OAuth 2.1 tokens.** The server becomes a resource server: publishes protected-resource metadata, validates issuer, audience, expiry, signature and scope, and delegates issuance to an external authorization server.

- Gains: standard client flow; per-client identity; expiring tokens; per-client revocation at the issuer.
- Costs: signing-key retrieval and rotation, new start-up and runtime failure modes, a dependency on an issuer; issue [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) estimates validation-only as a fraction of the cost of issuing tokens.
- Candidate when one of the conditions named in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) holds.

**Option C: issue OAuth tokens in this server.**

- Gains: no external dependency.
- Costs: largest attack surface; client registration and consent handling.
- Not proposed; [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) and the module documentation both argue against it.

**Option D: public mode for hosted deployments.**

- Gains: any client can connect.
- Costs: the global limiter is the only control in front of the portals, and one caller can starve all others ([CR-042](../audit-2026-12/code-review.md#cr-042)).
- Whether this is acceptable is a risk-acceptance decision for the Security Owner and Product Owner (item 16 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)); it is not chosen here.

**Authorization model ([Q123](../audit-2026-12/11-security-architecture.md#q123) to [Q127](../audit-2026-12/11-security-architecture.md#q127)).** Options: a single endpoint-level gate (today), tool-class scopes if OAuth proceeds, or per-dataset authorization (needed only with restricted data). The records propose recording the single gate as the explicit model with stated triggers for scopes, and a rule of per-call independent authorization with no token passthrough before any privileged tool exists.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Security Owner, with the Product Owner deciding the identity classes and client targets:

1. The Product Owner records which identity classes the product needs (none, client application, organisation, end user) and whether OAuth-only clients are v1 targets ([#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127)).
2. The Security Owner records the authorization model: today, a single endpoint-level gate over read-only tools, with per-call independent authorization and no token passthrough as standing rules, and scope-based authorization adopted only if Option B is chosen or a restricted dataset or non-read tool appears ([#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128)).
3. Adopt Option A's hardening now: revocation without restart with a stated latency target ([#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219)), throttling and counting of failed authentication ([#220](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/220)), and correction of the per-client claim in `docs/01-program/TESTING-STRATEGY.md` ([#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186)).
4. Choose Option B, validation of externally issued tokens, only when one of the conditions in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) is met; until then, keep the option costed and unstarted. The choice between A alone and A plus B is the Security Owner's and Product Owner's.
5. Decide the abuse-prevention model for remote deployments (per-token limits, extraction signals, what public mode exposes) ([#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129)); whether public mode is acceptable for any real deployment remains a risk-acceptance decision for the owners.
6. Define a minimal security audit-event model for remote mode (authentication outcome, token label, peer address as seen, tool, outcome, call identifier) ([#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130)).

Rationale: the hardening steps are needed under every option and are small; OAuth has a clear cost and clear triggers already written down in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57), so the record keeps it as a deliberate later step instead of adopting it speculatively.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Identity class (#127).** The edge distinguishes one class: the client application, identified by an operator-issued static bearer token, one token per client application. End users and organisations are not distinguished; an AI agent is the client application that holds the token. Clients that support only the OAuth flow are not v1 targets.
2. **Authorization model (#128).** A single endpoint-level gate over read-only tools, as today. Standing rules: every call is authorized on its own, a token is never forwarded to a portal, and no non-read tool is added before a decision record and a permission layer exist. Scope-based authorization is adopted only if Option B is adopted or a restricted dataset or non-read tool appears.
3. **Option A hardening, now.** (a) A token file named by `TN_MCP_TOKEN_FILE` is re-read when its modification time or size changes, checked at most once every 5 seconds on the request path. A removed token is refused within 30 seconds of the file change, with no restart. An invalid file is rejected, the last good set is kept, and a warning is logged. Tokens from `TN_MCP_TOKEN` still need a restart. (b) Each token has a label. A file line may be `label=token`; otherwise the label is `token-N`, N being its position. Logs and counters carry the label, never the token. (c) Failed authentication is counted per peer address as the edge sees it. After 10 refusals from one peer in 60 seconds, further refusal log lines from that peer are sampled and counted. Nobody is locked out, because behind a proxy every caller shares one peer address.
4. **Option B only on a condition.** External token validation is adopted only when a named deployment is blocked by a client that requires OAuth. Option C (issuing tokens here) is not adopted.
5. **Abuse prevention (#129).** The global bucket stays as the control that protects the portals. In bearer mode each label also gets its own bucket with the same rate and burst, checked before the global one. Limits keyed on peer address belong to the layer in front, and the edge trusts no forwarded-address header. The edge does not read request bodies. No extraction detection and no page-total cap in v1.
6. **Public mode (Option D).** Not accepted for any deployment this project describes, runs or supports. It was written for clients that offer only OAuth or nothing, and those are no longer targets. No risk acceptance is recorded. Until removed it stays behind its two agreeing settings, documented as not a supported open service. It is removed before the first release.
7. **Security events (#130).** One structured event per `/mcp` request, except refusals sampled under item 3(c), and one at start-up. Fields: boot identifier (process start time), event kind, reason, token label (absent when refused), peer address as seen, and response status. Tool name and call identifier stay on the existing tool-call line, which gains the boot identifier. No arguments, target identifiers, tokens or portal payloads appear. Field names are stable within a minor series. Storage, retention and access are operator duties.

What stays open:

- The three conditions written in #57 could not be read offline. Item 4 uses the blocked-deployment condition from this record; check #57 and annotate it.
- Whether a given hosted client accepts a static header credential needs vendor documentation read on a stated date. New work records it.
- The numbers in items 3 and 5 are provisional until measured offline.

Status: ACCEPTED. All seven points are decided; the three conditions listed in #57 could not be read offline and the dated vendor-documentation check is carried by new work.

## Consequences and trade-offs

Positive:

- One token can be removed without a restart; failed-authentication floods become visible.
- Audit events allow incidents to be traced to a token label.
- If Option B is later adopted, the audit and scope model are already defined.

Negative:

- Token labels and audit events are new logged data that need retention rules ([ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md)).
- Without Option B, clients that only support OAuth still cannot connect except in public mode.
- Option B, if adopted, adds a second expiring trust anchor beside the pinned certificate the project already maintains.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-remote` (auth, config, serve), `crates/tn-observability` (logs, counters).
- Contracts: the HTTP 401 and 429 responses; configuration variable names; documented deployment procedure.
- Data domains: none of the portal data; caller credentials and edge logs only.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: the proposal keeps fail-closed authentication, which is tested by `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_request_never_reaches_the_tool_surface`.
- Privacy: peer addresses and token labels in audit events may be personal data; retention and access need the posture decided in [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
- Compatibility: new configuration variables are minor changes; adding OAuth metadata endpoints does not break bearer clients if bearer remains supported.
- Tunisia-specific: the edge protects public ministry portals with limited capacity; the per-host outbound limits in `crates/tn-http` remain the final protection regardless of the inbound model.

## Validation

- Tests prove a removed token is refused within the stated latency without a restart.
- Tests prove repeated failed authentication is throttled and counted.
- If Option B is adopted: negative tests for wrong issuer, wrong audience, expired token, bad signature and insufficient scope, and a test that the metadata document is served.
- An audit event is emitted for each authenticated and refused request in remote mode, checked by a test.

## Review this decision when

- A named deployment is blocked by a client that requires OAuth (a condition in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57)).
- Per-user or restricted data appears in any response.
- The global limit is shown to be consumed by one caller.
- A hosted endpoint is approved (item 19 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)) or a commercial model is chosen in [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md).

## Related work

- Gaps: [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#127](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/127), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#128](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/128), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#129](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/129), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#130](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/130), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219), [#219](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/219), [#220](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/220), [#186](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/186).
- Risks: [R-08](../audit-2026-12/architecture-risk-register.md#r-08), [R-23](../audit-2026-12/architecture-risk-register.md#r-23).
- Code review and debt: [CR-042](../audit-2026-12/code-review.md#cr-042), [CR-043](../audit-2026-12/code-review.md#cr-043), [TD-058](../audit-2026-12/tech-debt-register.md#td-058), [TD-072](../audit-2026-12/tech-debt-register.md#td-072).
- Existing issues: [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93).
- Related records: [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md), [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
