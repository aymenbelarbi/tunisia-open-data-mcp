# Transport Strategy

How a server in this family gets on a wire, what each mode is responsible for, and what is
deliberately left to the layer underneath.

This document is the **contract**. `crates/tn-mcp-remote` implements it and cites this file
by name in two places, so what is written here is what that crate is entitled to assume.
The configuration *values* — every variable, its default and its effect — live in
the [README, under Configuration](../../README.md#configuration) and
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md). They are not repeated here; a third
copy is how the last three drift defects in this repository started.

## Two transports, and how one is chosen

| Mode | Transport | For |
|---|---|---|
| **stdio** | JSON-RPC over stdin and stdout | Claude Desktop, Cursor, a local CLI — **the default and the primary install story** |
| **Streamable HTTP** | HTTP, authenticated at the MCP edge | Team and shared deployments |

`Transport::from_env` reads `TN_MCP_TRANSPORT` and all eight binaries call it. **Anything
unrecognised falls back to stdio** — the mode that cannot be exposed to a network by
accident. That asymmetry is the point: a typo must not open a port.

The choice is an environment variable rather than a flag because there is no argument
parser in this workspace, remote mode is configured entirely by environment already, and a
container passes environment more naturally than argv.

**stdio is the default in the strong sense**: a local user should never need to know the
HTTP machinery exists, and none of it is reachable unless a binary is asked for remote
mode. What *is* on the stdio path is the choice itself, and the shared runtime that makes
it — which is why `tn-mcp-remote` is a dependency of servers that will never serve HTTP.

## HTTP+SSE is not implemented, and will not be

It is deprecated in the current specification. Streamable HTTP is the only remote transport
here. This is a closed decision, not a gap: no portal change or client request reopens it,
and a client that speaks only HTTP+SSE cannot connect.

## What remote mode is responsible for

`rmcp`'s `StreamableHttpService` already handles the protocol itself, payload caps,
DNS-rebinding protection and statelessness. This family adds the parts it cannot know
about — a caching, retrying front end to four fragile ministry websites should not be open
to the internet:

- **Bearer authentication**, tokens compared in constant time, with rotation. There is no
  mode that serves without a token: the public mode of an earlier design was removed before
  the first release, and a start that still asks for it is refused.
- **Host and Origin allowlists.** The host allowlist defaults to loopback. That default is
  correct and it is also the single thing that most often looks like a routing failure:
  a server reached at a real hostname refuses every request until told its own name, while
  `/readyz` still answers and the log stays quiet.
- **A global rate limit**, tuned to what the portals can absorb rather than to what this
  process could serve.
- **A request body cap** and a **graceful drain window** on shutdown.

Defaults are chosen so that the *unconfigured* outcome is the safe one: loopback, and a
refusal to start with no token.

## Health probes do not gate on portals

`/healthz` answers liveness and `/readyz` answers readiness. **Neither turns red because a
portal is down.**

The tempting design — `/readyz` → 503 when no portal answers — is wrong here, and the
reason is worth keeping: these portals are measurably flaky, so an orchestrator would drain
the one process capable of *explaining* the outage, and a replacement would never become
ready either. Portal availability is reported through `list_portals` and the result
envelope, where a caller can act on it. It is not a deployment signal.

## Not in scope, and where each belongs instead

| Not done here | Why, and who does it |
|---|---|
| **TLS termination** | A deployment of this shape sits behind a reverse proxy or ingress that already terminates TLS, renews certificates and knows the real client address. Terminating here would mean a second certificate story for no gain, and this project already has one pinned certificate to keep track of. |
| **Per-client rate limiting** | Behind a proxy every request appears to come from the proxy, and trusting `X-Forwarded-For` without knowing the hop count is a spoofing vector. The edge limits per **token** (each token label has its own bucket, and one server-wide bucket sits behind them), because the token is the one identity it can trust; limits per client address belong at the layer that knows who the client is. |
| **OAuth 2.1** | Not implemented. A client that requires it cannot connect, and there is no mode without a bearer token. |
| **Multi-tenant isolation** | Not attempted, and the cache design currently forbids it: [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) requires one cache volume per server with a single owner, so two tenants cannot share a process. Shared hosting needs a design pass first. |

## Principles that survived contact

- Keep local use frictionless — no credential, no port, no configuration.
- Keep remote use routable and authenticated, and make the unconfigured outcome refuse.
- No transport-bound state: a server value is built per session, and nothing a tool returns
  depends on which transport carried the request.
- A client should not need to know internal portal differences just to connect.

## Where to go next

| Question | Document |
|---|---|
| Which variable, which default? | [README, Configuration](../../README.md#configuration) · [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md) |
| Which clients can actually connect? | [`COMPATIBILITY.md`](./COMPATIBILITY.md#clients) |
| A deployment to copy, and two `curl`s that prove it | [`examples/hosted/`](../../examples/hosted/) |
| What is untrusted at the edge? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
