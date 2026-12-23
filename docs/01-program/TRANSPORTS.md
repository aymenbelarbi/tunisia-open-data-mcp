# Transport strategy

This document answers three questions for a contributor and an operator: how a server in this
family gets on a wire, what each mode is responsible for, and what it leaves to the layer
underneath. It is the contract that `crates/tn-mcp-remote` implements and cites by name, so
what is written here is what that crate is entitled to assume.

The configuration values (every variable, its default and its effect) live in the
[README, under Configuration](../../README.md#configuration) and in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md). They are not repeated here: a third
copy is how the last three drift defects in this repository started.

![At start the program reads TN_MCP_TRANSPORT. The value http selects Streamable HTTP, where the MCP edge applies bearer authentication, Host and Origin allowlists, a global rate limit, a body cap and a drain window, and the health probes ignore the portals. Any other value serves stdio, where no HTTP machinery is reachable.](../assets/diagrams/transport-choice.svg)

## Two transports, and how one is chosen

| Mode | Transport | For |
|---|---|---|
| stdio | JSON-RPC over stdin and stdout | Claude Desktop, Cursor, a local CLI. The default and the primary install story |
| Streamable HTTP | HTTP, authenticated at the MCP edge | Team and shared deployments |

`Transport::from_env` reads `TN_MCP_TRANSPORT` and all eight binaries call it. Only the value
`http` selects Streamable HTTP; anything unrecognised falls back to stdio, the mode that
cannot be exposed to a network by accident. A typo must not open a port.

The choice is an environment variable because there is no argument parser in this workspace,
remote mode is configured entirely by environment already, and a container passes
environment more naturally than argv.

stdio is the default in the strong sense: a local user never needs to know the HTTP
machinery exists, and none of it is reachable unless a binary is asked for remote mode. Two
things are on the stdio path: the choice itself, and the shared runtime that makes it. That
is why `tn-mcp-remote` is a dependency of servers that will never serve HTTP.

Over stdio, tool calls have a rate: 100 at once, then 50 a second, set by
`TN_MCP_STDIO_CALL_BURST` and `TN_MCP_STDIO_CALL_RPS`
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#admission-limits)). Over HTTP the edge
charges every request to its caller instead, and these two settings are not read.

## HTTP+SSE is not implemented

The current specification deprecates HTTP+SSE. Streamable HTTP is the only remote transport
here. The decision is closed: no portal change or client request reopens it, and a client
that speaks only HTTP+SSE cannot connect.

## What remote mode is responsible for

`rmcp`'s `StreamableHttpService` already handles the protocol itself, payload caps,
DNS-rebinding protection, statelessness at `2026-07-28` and the running of a session for a
client of an earlier revision. This family adds what it cannot know: a
caching, retrying front end to four fragile ministry websites should not be open to the
internet. The edge adds the following.

- Bearer authentication, with tokens compared in constant time and with rotation. No mode
  serves without a token, and a start that asks for a public, tokenless mode is refused. The
  tokens are the operator's own, or access tokens of an authorization server the operator names
  ([OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode)).
- Host and Origin allowlists. The host allowlist defaults to loopback. That default is
  correct, and it is also the single thing that most often looks like a routing failure: a
  server reached at a real hostname refuses every request until told its own name, while
  `/readyz` still answers and the log stays quiet. An `Origin` that is not allowed is answered
  `403` before the token is checked; a `Host` that is not allowed is refused after it.
- One origin needs no listing: a request whose `Host` is a loopback name and whose `Origin` is
  that same address is served
  ([ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md)).
  Every other origin is listed or refused, and so is this one when the request shows it came
  through a proxy.
- A global rate limit, tuned to what the portals can absorb rather than to what this process
  could serve.
- For sessions: a limit on their number, an idle time, a limit on unanswered pings, and the rule that
  only the token that opened one may use it
  ([ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md)).
- A request body cap and a graceful drain window on shutdown.
- A JSON-RPC error body for each refusal the library writes as plain text, with the `id` of the
  request when its body gives one, and with the status and the other headers kept. An
  `MCP-Protocol-Version` header that is not text is `-32020`.
- A refusal of every request whose `MCP-Protocol-Version` header names a revision the server
  does not serve, `initialize` included: `400`, with `-32020` when the body names another
  revision and otherwise `-32022` with the supported revisions.
- For sessions: an event id of its own for the first event of the `initialize` stream and of each
  standalone stream, and a standalone stream that carries nothing of a call. The library does
  neither.
- For sessions: a ping on the standalone stream, and `notifications/cancelled` after one that is not
  answered in time.

The defaults make the unconfigured outcome the safe one: loopback, and a refusal to start
with no token.

## Health probes do not gate on portals

`/healthz` answers liveness and `/readyz` answers readiness. Neither turns red because a
portal is down.

A `/readyz` that returned 503 when no portal answers would drain the one process able to
explain the outage, because these portals are measurably flaky, and a replacement would
never become ready either. Portal availability is reported through `list_portals` and the
result envelope, where a caller can act on it. It is not a deployment signal.

## What this layer leaves out, and who does it instead

| Not done here | Why, and who does it |
|---|---|
| TLS termination | A deployment of this shape sits behind a reverse proxy or ingress that already terminates TLS, renews certificates and knows the real client address. Terminating here would mean a second certificate story for no gain, and this project already has one pinned certificate to keep track of. In OAuth mode the operator has to state that TLS is in front before the server listens beyond loopback ([DEPLOYMENT.md](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)). |
| Per-client rate limiting | Behind a proxy every request appears to come from the proxy, and trusting `X-Forwarded-For` without knowing the hop count is a spoofing vector. The edge limits per token (each token label has its own bucket, and one server-wide bucket sits behind them), because the token is the one identity it can trust; limits per client address belong at the layer that knows who the client is. |
| Issuing OAuth tokens | The operator's authorization server registers clients, signs people in and issues tokens. In OAuth mode this server checks them, and it has no token endpoint of its own. |
| Multi-tenant isolation | Not attempted, and the cache design currently forbids it: [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) requires one cache volume per server with a single owner, so two tenants cannot share a process. Shared hosting needs a design pass first. |

## Principles

- Local use needs no credential, no port and no configuration.
- Remote use is routable and authenticated, and the unconfigured outcome is a refusal.
- A tool's answer depends on its arguments alone: a server value is built per session or per
  request, and nothing a tool returns depends on which transport or session carried the call.
- A client does not need to know the differences between portals to connect.

## Related documents

| Question | Document |
|---|---|
| Which variable, which default? | [README, Configuration](../../README.md#configuration) · [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md) |
| Which clients can actually connect? | [`COMPATIBILITY.md`](./COMPATIBILITY.md#clients) |
| A deployment to copy, and two `curl`s that prove it | [`examples/hosted/`](../../examples/hosted/) |
| What is untrusted at the edge? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
