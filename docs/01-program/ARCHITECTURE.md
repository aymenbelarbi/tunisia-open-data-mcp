# Architecture Overview

What every server in this family has in common, what varies by portal, and why.

This document describes **what was built**. It is not a proposal, and where it states a
property that property is checkable — several are checked, and the check is named. For the
inventory — which crates exist, which binaries, how many tools, where the caches are —
see [`repo-architecture.md`](../05-architecture/repo-architecture.md), which is generated
from the tree in eight marked regions and is therefore the number you should trust. This
document does not restate it.

Ten portals are specified in [`../02-server-specs/`](../02-server-specs/). Eight binaries
are built, from three server-side crates. [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md)
records why the rest are not.

## The shape of the problem

Seven upstream data sources are served. Four run CKAN's Action API (three of them answer, on
three different CKAN versions), one is a Prognoz BI box answering plain XML over HTTP, and
two have no API at all and are read as HTML. The transport portal has not answered since
2026-10-12. Two portals serve no HTTPS. One ships a broken TLS chain. Three are
intermittently flaky ([`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) has the
dated measurements).

A model asking a question should not have to know any of that. **The architecture exists to
make seven unlike, unreliable sources answer in one shape** — and to make the ways they are
unlike visible in the answer rather than hidden by it.

## What is identical in all eight binaries

Not "should be" — is, today, in one place each:

| Invariant | Where it lives | What would break it |
|---|---|---|
| Protocol version `2026-07-28` | `ServerIdentity` in `tn-mcp-common` | Set explicitly rather than inherited from rmcp's `LATEST`, which was `2025-11-25` until rmcp 3.12, so the claimed revision moves with this repository, not with the SDK. `identity.rs` asserts the pin. |
| One result envelope, one caveat vocabulary | `ResultEnvelope` and `Caveat` in `tn-mcp-common` | Six variants, each a condition measured in this corpus. A model learns to read caveats once rather than eight phrasings of "approximately". |
| One error taxonomy | `ToolErrorKind` in `tn-mcp-common` | Nine kinds, each with a retryability answer, so a client can decide what to do without parsing prose. |
| One instrumented dispatch | `tn_mcp_common::dispatch` | Every tool call gets metrics, a `call_id` span, and a response-byte budget. A server that bypassed it shipped without any of the three — that is what §0 of #56 was. |
| One transport entry point | `tn_mcp_remote::run` | stdio or Streamable HTTP, chosen by `Transport::from_env`. Four copies of the stdio tail had already drifted before this was one function. |
| One HTTP client | `tn-http` | Host allowlist, pinned TLS intermediates, per-host rate and retry. Nothing else in the workspace opens a socket to a portal. |
| Read-only | everywhere | No write operation exists to be disabled. `tests/conformance/tests/read_only.rs` checks it where it can actually run. |

## What varies by portal, and only these

Everything portal-specific is a value looked up by host or by `PortalId`, never a branch
copied into a server:

- **The upstream protocol** — CKAN Action API (`tn-ckan-client`), Prognoz XML
  (`tn-ins-client`), HTML (`tn-html-crawl`).
- **The portal profile** — dataset counts, DataStore coverage, whether the transport is
  plaintext. `PortalProfile::of`.
- **Rate and retry budgets** — `RateProfile::for_host` and `RetryPolicy::for_host`. Both
  carry evidence at the point of definition; a host with a budget must be one the family
  contacts, and a guard fails the build otherwise.
- **The TLS profile** — `TlsProfile::for_host`. One portal needs a pinned intermediate,
  two serve no HTTPS at all, the rest take the default.
- **Pinned resource maps** — `crates/tn-ckan-server/resources/{openculture,transport}.toml`,
  committed rather than cached, revalidated by a live test.

## Server shapes, named rather than categorised

There are four distinct server implementations behind the eight binaries. Their state is
what actually distinguishes them:

| Implementation | Binaries | State it holds |
|---|---|---|
| `tn-ckan-server` | 5 — the bundled `tn-opendata-mcp` and four single-portal debug builds | One parsed-spreadsheet cache. Discovery and row queries hold nothing between calls. |
| `tn-ins-client`'s server | `tn-ins-mcp` | Catalogue and dimension-element caches; only the catalogue goes to disk when `TN_INS_CACHE_DIR` is set, the dimension elements (the indicator dictionary) stay in memory — 67 KB and 2.3 MB from a slow portal. |
| `tn-html-crawl`'s interior server | `tn-interieur-mcp` | A dataset index and a page cache; the portal has no API, so the index is the product. |
| `tn-html-crawl`'s environment server | `tn-environnement-mcp` | A workbook list and parsed workbooks. |

The cache policy those four share — single owner, complete-versus-partial publication,
staleness surfaced as a caveat rather than swallowed — is in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md).

**Layer C is deliberately not uniform.** The four CKAN portals differ only by profile, so
one server crate serves all four. INS and the environment ministry have a single consumer
each, so their tools live in their own client crate rather than in a one-portal server
crate existing only for symmetry.

## Four things this is not, and the evidence

These were written as prohibitions before the code existed. They held, and three of them
are now properties you can check rather than intentions:

- **No microservices.** One process per binary; the bundled server reaches four portals
  from one process, which is what lets its error name a sibling portal to try when one is down.
  It does not re-run the call there: the caller does
  ([failure semantics](COMPATIBILITY.md#failure-semantics)).
- **No dynamic tool registration.** Every tool is a typed `#[tool]` with a `JsonSchema`
  argument struct. The surface is a committed golden file, and a rename is a reviewable
  diff rather than a call-time surprise.
- **Domain logic does not depend on the MCP SDK.** `agri.rs`, `climate.rs`, `places.rs` and
  `taxi.rs` contain **zero** references to `rmcp`; in `tn-ckan-server` they are in
  `server.rs`, the boundary, and in one test in `registry.rs`. The `*_json` wrappers that used to blur this were removed.
- **No transport-bound state.** A server value is built per session; nothing a tool returns
  depends on which transport carried the request.

## Where to go next

| Question | Document |
|---|---|
| What is in the tree, exactly? | [`repo-architecture.md`](../05-architecture/repo-architecture.md) — generated |
| What may depend on what? | [`crate-boundaries.md`](../05-architecture/crate-boundaries.md) |
| How does it get on a wire? | [`TRANSPORTS.md`](./TRANSPORTS.md) |
| What is untrusted, and what is done about it? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
| What does a portal actually do? | [`../07-reference/RECON-2026-08.md`](../07-reference/RECON-2026-08.md), then [`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) |
