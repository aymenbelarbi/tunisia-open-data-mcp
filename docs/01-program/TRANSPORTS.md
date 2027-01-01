# Transport strategy

How does a server of this family get onto a wire, and what does each way take care of? This
page is the contract that `crates/tn-mcp-remote` implements and cites by name. The settings,
with their defaults, are in the
[README, under Configuration](../../README.md#configuration) and in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md).

![At start the program reads TN_MCP_TRANSPORT. The value http selects Streamable HTTP, where the MCP edge applies bearer authentication, Host and Origin allowlists, a global rate limit, a body cap and a drain window, and the health probes ignore the portals. Any other value serves stdio, where no HTTP machinery is reachable.](../assets/diagrams/transport-choice.svg)

## Two transports, and how one is chosen

| Mode | Transport | For |
|---|---|---|
| stdio | JSON-RPC over stdin and stdout | Claude Desktop, Cursor, a local command line. The default |
| Streamable HTTP | HTTP, with a credential checked at the edge | Teams and shared deployments |

All nine programs call `Transport::from_env`, which reads `TN_MCP_TRANSPORT`. Only the value
`http` opens a port. Anything else means stdio, so a typing error cannot put a server on a
network. An environment variable is used because these programs read no command line, remote
mode is set by environment anyway, and a container passes environment easily.

With stdio, none of the HTTP code can be reached. Two things are still shared: the choice
itself and the runtime that makes it. That is why `tn-mcp-remote` is a dependency of programs
that will never serve HTTP.

| | stdio | Streamable HTTP |
|---|---|---|
| Who may call | the client that started the program | a holder of a token |
| Rate | 100 tool calls at once (`TN_MCP_STDIO_CALL_BURST`), then 50 a second (`TN_MCP_STDIO_CALL_RPS`). Neither is read over HTTP ([details](../04-ops-reference/DEPLOYMENT.md#admission-limits)) | every request is charged to its token |
| Port | none | `127.0.0.1:8080` unless you say otherwise |
| Started without settings | runs | refuses to start |

![A deployment diagram. On your computer the assistant starts the program and speaks to it over stdin and stdout. As a shared service the program listens on port 8080 behind a reverse proxy that ends TLS on port 443, with its token file and its cache on the same host. Both ways the program reads the portals over the internet.](../assets/diagrams/deployment-two-ways.svg)

## HTTP+SSE is not implemented

The current specification deprecates it. A client that speaks only HTTP+SSE cannot connect.
The decision is closed.

## What remote mode is responsible for

`rmcp`'s `StreamableHttpService` handles the protocol: size of a payload, protection against
DNS rebinding, no state at `2026-07-28`, and sessions for earlier revisions. It cannot know
that behind this server stand fragile ministry websites. So the edge adds this:

| The edge adds | How it behaves |
|---|---|
| A credential on every request | Bearer tokens, compared in constant time and changed without a restart. They are the operator's own, or access tokens of an authorization server the operator names ([OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode)). A start that asks for a public mode is refused |
| A list of `Origin` values | One that is not listed gets `403` before the token is checked |
| A list of `Host` names | Loopback only by default. A server reached at a public name refuses every request until it is told that name, while `/readyz` still answers and the log stays quiet: most "routing problems" are this. Checked after the token |
| The server's own address as an origin | A page served at a loopback name may call the server at that same address, unless the request came through a proxy ([ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md)) |
| A rate limit | Set to what the portals can take, not to what this process could serve |
| A limit on the size of a request, and a drain on shutdown | Requests under way get time to finish |
| A version check | An `MCP-Protocol-Version` that is not served gets `400`, with `-32020` when the body names another revision and `-32022` with the supported ones otherwise. A header that is not text is `-32020` |
| Errors in JSON-RPC form | Where the library answers in plain text, the edge gives an error body with the `id` of the request, and keeps the status and headers |

For a client of an earlier revision the edge also looks after its session
([ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md)):

| For a session, the edge adds | Why |
|---|---|
| A limit on their number, an idle time, a limit on unanswered pings | A session is memory that a client can take |
| Only the token that opened it may use it | The id of a session is not a credential |
| An event id for the first event of the `initialize` stream and of each standalone stream | The library gives each the id `0`, and a client could not tell them apart |
| A standalone stream that carries nothing of a call | The library can put a late answer there |
| A ping on the standalone stream, and `notifications/cancelled` when it is not answered | To notice a client that has gone |

## Health probes do not gate on portals

| Probe | Says | Turns red when a portal is down |
|---|---|---|
| `/healthz` | the process lives | no |
| `/readyz` | the process can serve | no |

These portals are often down. A `/readyz` that turned red with them would take away the one
process that can explain the outage, and its replacement would never become ready. Whether a
portal answers is in `list_portals` and in each result, where a caller can act on it.

## What this layer leaves out, and who does it instead

| Not done here | Why, and who does it |
|---|---|
| TLS termination | Your reverse proxy already does it: it renews certificates and knows the real address of a client. Doing it here too would mean a second certificate that can expire. In OAuth mode you must state that TLS is in front before the server listens beyond loopback ([DEPLOYMENT.md](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)). |
| Per-client rate limiting | Behind a proxy every request seems to come from the proxy, and `X-Forwarded-For` can be forged. The edge limits each token, the one identity it can trust, with one bucket for the whole server behind them. Limits per address belong at the proxy. |
| Issuing OAuth tokens | The operator's authorization server registers clients, signs people in and issues tokens. In OAuth mode this server checks them, and it has no token endpoint of its own. |
| Multi-tenant isolation | Not attempted. A cache directory has one owner ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md)), so two tenants cannot share a process. Shared hosting needs its own design first. |

## Principles

| Principle | In practice |
|---|---|
| Local use needs nothing | no credential, no port, no setting |
| Remote use is never open by accident | without a token the server does not start |
| An answer depends on its arguments alone | not on the transport, and not on the session |
| A client need not know the portals to connect | every server looks the same from outside |

## Related documents

| Question | Document |
|---|---|
| Which variable, which default? | [README, Configuration](../../README.md#configuration) · [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md) |
| Which clients can actually connect? | [`COMPATIBILITY.md`](./COMPATIBILITY.md#clients) |
| A deployment to copy, and two `curl`s that prove it | [`examples/hosted/`](../../examples/hosted/) |
| What is untrusted at the edge? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
