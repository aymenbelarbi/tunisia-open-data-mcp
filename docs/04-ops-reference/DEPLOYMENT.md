# Deployment Guide

How to install and run the Tunisia MCP servers.

**If you are a local user, you only need [Local stdio](#local-stdio).** Remote
mode is a separate, opt-in section below; nothing in it applies to a desktop
install, and stdio is the default with no configuration at all.

## Deployment modes

### Local stdio

Claude Desktop, Cursor, developer machines. The client launches the binary and
speaks JSON-RPC over its stdin and stdout. This is the default — no environment
variable selects it.

```json
{
  "mcpServers": {
    "tn-opendata": { "command": "/usr/local/bin/tn-opendata-mcp" }
  }
}
```

Diagnostics go to stderr, always, because stdout carries the protocol stream.

### Remote Streamable HTTP

Team or shared deployments where several clients use one server instance. Set
`TN_MCP_TRANSPORT=http`; see [Remote mode](#remote-mode) for everything it
needs.

**HTTP+SSE is not implemented and will not be.** It is deprecated in the current
specification and excluded by `TRANSPORTS.md`.

### Optional local daemon

Only for cache-heavy or multi-window scenarios where one local process should
own the cache. The single-owner rule in `state-and-cache-policy.md` applies:
two processes must not share a cache directory.

## Recommended defaults

| Use case | Transport |
|---|---|
| Claude Desktop, Cursor, developer CLI | stdio |
| Team server, shared remote service | Streamable HTTP |
| Anything new | never SSE |

## Install flow

1. Build or download the release binary.
2. Put it on `PATH`, or configure the client with an explicit path.
3. Set any environment variables you need — none are required for stdio.
4. Register the server in the client configuration.
5. Smoke test: the server should start and answer `tools/list` even with every
   portal down.

## Environment

Shared by both modes:

| Variable | Default | Meaning |
|---|---|---|
| `RUST_LOG` | `info` | Log filter |
| `TN_LOG_FORMAT` | terminal-dependent | `json` or `human` |
| `TN_REFUSE_PLAINTEXT` | unset | `1` refuses every plaintext request, so the two portals that serve no HTTPS (openculture, INS) cannot be reached. Unset, they are reached in plaintext and every affected result says so |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included; unset, it stops at `info` whatever `RUST_LOG` says. See [OBSERVABILITY.md](OBSERVABILITY.md) |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal fingerprints persist; see `OBSERVABILITY.md` |
| `TN_INS_CACHE_DIR` | unset | `tn-ins-mcp` only: persist the 78-cube catalogue across restarts |
| `TN_MCP_TRANSPORT` | `stdio` | `http` selects remote mode |

An unrecognised `TN_MCP_TRANSPORT` falls back to **stdio**. That direction is
deliberate: a typo should cost a confusing startup, never an open port.

### Refreshing the INS catalogue

`TN_INS_CACHE_DIR` is opt-in for two reasons: a stdio server spawned by a
desktop client should not scatter state uninvited, and the cache takes a
single-owner lock, so a fixed default path would make a *second* copy of the
server fail to start. When the lock is already held the server logs a warning
and runs from memory — nothing is corrupted, because it simply does not write.

To refresh: delete the directory, or wait for the 24-hour TTL. There is
deliberately **no refresh tool**. A tool would hand a model an operational lever
over a portal that has been taken down once already in this project by
unthrottled requests, and refreshing is an operator's decision about staleness,
not an answer to a user's question.

## Remote mode

### Required

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

**The server refuses to start without a token.** The upstream portals are public
and keyless, so it is tempting to conclude there is nothing to protect. There is:
this is a caching, retrying, rate-limited front end to four fragile ministry
websites, and left open it is a convenient amplifier pointed at them. Tokens
shorter than 32 characters are refused too — a guessable token is worse than an
obvious hole, because the deployment looks solved and nobody audits it again.

There is exactly one way to serve without one, it is not a flag, and it is
described under [Public mode](#public-mode) below.

### Settings

| Variable | Default | Notes |
|---|---|---|
| `TN_MCP_TOKEN` | *required* unless the next is set | Comma-separated; every listed token is accepted. At least 32 characters and 8 different ones each: `openssl rand -hex 32` |
| `TN_MCP_TOKEN_FILE` | unset | A file holding the tokens, one per line or comma-separated, read once at startup. Keeps them out of the environment, where `docker inspect` and `/proc/<pid>/environ` show them. Setting this and `TN_MCP_TOKEN` is refused |
| `TN_MCP_READYZ_DETAIL` | unset | `1` shows the full `/readyz` report to callers without a token; see [Endpoints](#endpoints) |
| `TN_MCP_AUTH` | `bearer` | `public` serves every request; needs the next variable too |
| `TN_MCP_PUBLIC_ACK` | unset | Must be `yes-serve-unauthenticated`; refused alone |
| `TN_MCP_BIND` | `127.0.0.1:8080` | Loopback until you say otherwise |
| `TN_MCP_ALLOWED_HOSTS` | loopback only | `Host` allowlist; DNS-rebinding protection |
| `TN_MCP_ALLOWED_ORIGINS` | none | Browser origins accepted. A request to `/mcp` carrying any other `Origin` is refused with `403` (after the token check: without a valid token it is `401` first), so with none set every browser page is refused; a request without an `Origin` (every client that is not a browser page) is not affected, and the probes do not check it. Each entry must be `null` or a scheme, host and port, or `:*` for any port — `https://app.example.org:443` — and the server refuses to start on any other, which the edge would otherwise drop without a word. **Listing an origin is necessary, not sufficient**: the edge answers no CORS preflight, so a page on another origin also needs a proxy in front that does. Until 2026-12-08 an unset list switched the check off |
| `TN_MCP_RPS` | `10` | Global requests per second |
| `TN_MCP_BURST` | `20` | Requests allowed at once |
| `TN_MCP_MAX_BODY_BYTES` | `4194304` | Oversized POSTs get `413` |
| `TN_MCP_DRAIN_SECONDS` | `20` | Grace period for in-flight requests |

Two limits are fixed rather than set, because a limit that has to be found and set is one
most deployments do not have:

- **At most 512 connections at once.** One more is closed as soon as it is accepted, and a
  warning says so. A deployment behind a proxy holds far fewer: the proxy pools them.
- **Ten seconds to make progress.** A connection that has made no request ten seconds after
  it opened is closed, whatever it sent — nothing, a few bytes of the HTTP/2 preface, an
  HTTP/2 preface with no stream. So is a request whose headers take longer than that to
  arrive (the slow-loris pattern), a request body that goes ten seconds without a byte, and
  a response the client goes ten seconds without reading. An HTTP/1 keep-alive connection
  idle for ten seconds between requests is closed the same way; the client simply opens
  another. An HTTP/2 connection is pinged after twenty seconds of quiet and closed if the
  ping goes unanswered for ten more. A tool call that runs for minutes is unaffected: none
  of these waits on the client while the server works. Until 2026-12-08 none of these had a
  limit, and until 2026-12-09 a partial preface, a body that never came and a response
  nobody read still held their connection for ever (SEC-17, M10 review).

**What the limits do not stop.** A client that does make progress — a request every few
seconds on each of its connections, or HTTP/2 connections whose streams it keeps open —
can still hold all 512, and the probes share them: an orchestrator's health check is
refused while they are full. Without a token that takes public mode, or the probes, which
are open by design. A deployment reachable from the internet needs a proxy in front that
limits connections per client; this server cannot tell clients apart behind one.

Two defaults are worth explaining:

- **The bind is loopback.** Exposing the port to a network should be something
  someone typed. When you do, a warning is logged saying so.
- **The rate limit tracks what the *portals* can absorb**, not what this process
  could serve. `tn-http` governs each portal at 2–4 requests per second, and
  unthrottled probing has already taken the INS portal down once during this
  project.

### Endpoints

| Path | Auth | Purpose |
|---|---|---|
| `POST/GET/DELETE /mcp` | required, unless [public mode](#public-mode) | The MCP endpoint |
| `GET /healthz` | none | Liveness |
| `GET /readyz` | none for the status | Readiness. The full report — version, auth mode, portal, call, upstream-request and cache detail — only to a caller that may use `/mcp` (a valid token, or anyone in public mode), or to anyone with `TN_MCP_READYZ_DETAIL=1`; everyone else gets `{"status": …}` alone, because the version says which advisories apply |

Probes are unauthenticated and unthrottled on purpose: an orchestrator does not
carry a bearer token, and a rate-limited liveness probe will eventually restart
a healthy process under load. Neither body reveals more than `list_portals`
already returns to any caller.

**Readiness does not depend on the portals.** `/readyz` reports `ok` as long as
the process can serve MCP, even with every ministry unreachable. Gating on
portal availability would mean that during an outage a rolling deploy brings up
a pod that never becomes ready while the old pod is drained anyway — turning a
partial outage into a total one. It also contradicts the rest of the design:
these servers keep answering precisely so a model or an operator can ask *why*
data is missing. Availability is in the response body, where a dashboard can
alert on it and a load balancer will not act on it.

The body is read when the probe asks, not at startup. The portals are checked in the
background once the server is listening, so a probe in the first seconds shows them
without a `checked_at`; one that is down is checked again every five minutes, and
`/readyz` shows it available again once it answers. Before 2026-12-07 the list was
taken once at startup, and a portal down then was reported down until the process
restarted.

The body also carries the process-wide counters from
[`OBSERVABILITY.md`](OBSERVABILITY.md#metrics), as they stand when the probe asks: `calls`
by outcome, `upstream` (`retries`, `failures`) and `cache` (`hits`, `misses`,
`stale_served`, `incomplete_refreshes`). `upstream.failures` counts requests a portal did
not serve — unreachable, server errors or rate limiting past the retries, a refused
certificate — and not a 404 for an id a model guessed, which is the portal answering. A
rising count with every portal reported available is a portal failing calls between its
checks. A portal with three requests in a row that got no answer, and no answer between
them, is marked unavailable for that reason and checked again five minutes later.
`upstream.retries` counts retries, not requests: one answered on its fourth attempt adds
three.

### Token rotation

`TN_MCP_TOKEN` and `TN_MCP_TOKEN_FILE` take a list, so no client is refused during a
rotation. Tokens are read once, at startup, so a rotation is two restarts, each a
short interruption:

1. `TN_MCP_TOKEN=<old>,<new>` (or both lines in the file) and restart.
2. Move clients to `<new>`.
3. `TN_MCP_TOKEN=<new>` and restart.

Reloading tokens without a restart is not implemented.

### Public mode

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_AUTH=public
export TN_MCP_PUBLIC_ACK=yes-serve-unauthenticated
# and no TN_MCP_TOKEN — setting both is refused, not resolved
```

**Every request is answered, from anyone who can route to the port.** This exists
for one reason: some hosted clients cannot carry a bearer token at all. Their
documented choices are OAuth 2.1 or nothing, this family has no OAuth, and
without this mode those clients cannot reach these servers by any route.

Read the trade before using it. Authentication was never what protected the
data — every byte is already public — it is what stopped a stranger spending the
portals' capacity through this server's retries and caching. **In public mode the
rate limit is the only thing left doing that**, so `TN_MCP_RPS` and
`TN_MCP_BURST` stop being tuning and start being the control. Put the port behind
something that can drop packets.

Four things make it hard to end up here by accident:

- **Two variables that must agree.** Either alone refuses to start, in both
  directions — `TN_MCP_AUTH=public` without the acknowledgement, and the
  acknowledgement without the mode. One stray line in a compose file cannot do
  it.
- **The acknowledgement is a phrase, not a boolean.** `1`, `true` and `yes` are
  all rejected. `yes-serve-unauthenticated` is not a value anything sets for
  another purpose.
- **A token alongside it is refused**, not ignored and not preferred. Either
  choice would leave a deployment believing the other one.
- **It announces itself at every startup**, not just the first, and `/readyz`
  reports `"auth":"public"` so a monitor can alert on it without reading logs.

To close it again: unset both variables and set `TN_MCP_TOKEN`.

### Behind a proxy

Terminate TLS at a reverse proxy or ingress. This server does not, deliberately:
deployments of this shape already have a proxy that renews certificates and
knows the real client address, and a second certificate story would be one more
thing to let expire — there is already one pinned certificate in this project to
keep track of.

For the same reason the rate limit is **global, not per client**. Behind a proxy
every request appears to come from the proxy, and trusting `X-Forwarded-For`
without knowing the hop count is a spoofing vector. Per-client limits belong at
the layer that knows who the client is; the global limit here is what protects
the portals.

### Connecting a hosted client

A client that runs somewhere else — a connector configured in a web interface
rather than a binary on your laptop — needs four things to line up. Three of them
fail loudly. The fourth is the one that costs an afternoon.

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_BIND=0.0.0.0:8080                  # reachable by the proxy
export TN_MCP_ALLOWED_HOSTS=tn-mcp.example.org   # the name clients use
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

Terminate TLS at a proxy in front, forward to `TN_MCP_BIND`, and give the client
`https://tn-mcp.example.org/mcp` and the token. A worked file is in
[`examples/hosted/`](../../examples/hosted/).

**`TN_MCP_ALLOWED_HOSTS` is the one to get right first.** It defaults to loopback
because a default that accepted any `Host` would be a DNS-rebinding hole in every
local install — the direction is correct. But it means a hosted deployment that
does not set it refuses every request, and the refusal says nothing about
hostnames. `/readyz` still answers, the process looks healthy, and the logs are
quiet. It reads exactly like a routing problem.

| Forgotten | What you see | Fix |
|---|---|---|
| `TN_MCP_ALLOWED_HOSTS` | Every `/mcp` request refused; `/healthz` and `/readyz` fine; nothing in the log names the cause | Add the hostname clients send, with the port if they send one |
| `TN_MCP_BIND` left at loopback | Proxy cannot connect at all — connection refused, not a status | Bind to the interface the proxy reaches |
| `TN_MCP_TRANSPORT` | No port open; the process serves stdio and waits | Set it to `http`; an unrecognised value falls back to stdio |
| The token, client side | `401` with `WWW-Authenticate: Bearer` | Configure the credential in the client |
| TLS | The client refuses a plaintext URL before it sends anything | Terminate at the proxy; this server does not |

Two more that are not forgettable, only unwelcome:

- **A client that requires OAuth cannot connect.** There is no OAuth here. If
  the client's only other option is no authentication at all, that is what
  [public mode](#public-mode) is for.
- **A client that speaks only HTTP+SSE cannot connect.** That transport is
  deprecated in the current specification and excluded on purpose. See
  [`COMPATIBILITY.md` § Clients](../01-program/COMPATIBILITY.md#clients).

**Check it before handing over the URL.** `curl https://<host>/readyz` is
unauthenticated and reports the version, uptime, portal availability and whether
the server is asking for a credential. If that answers and `/mcp` still does not,
the `Host` allowlist is the first thing to look at.

### Shutdown

`SIGTERM` and `SIGINT` both start a graceful drain: the listener stops
accepting, open streams are cancelled, in-flight requests get
`TN_MCP_DRAIN_SECONDS`, and the metrics snapshot is logged on the way out.

### Not supported yet

**Multi-tenancy.** Do not host several tenants in one process. The cache design
forbids it: `state-and-cache-policy.md` requires one cache volume per server
with a single owner, so two tenants would share a cache with no isolation
between them. Shared hosting needs a design pass first — and one cache volume
per replica, never a shared directory, which would break the single-owner
refresh rule.

## Packaging notes

- Native binary is the primary artifact.
- OCI image is optional, and mainly useful for remote servers.
- Release signing is recommended for all distribution channels.
