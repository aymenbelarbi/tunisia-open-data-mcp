# Deployment Guide

How to install and run the Tunisia MCP servers.

**If you are a local user, you only need [Local stdio](#local-stdio).** Remote
mode is a separate, opt-in section below; nothing in it applies to a desktop
install, and stdio is the default with no configuration at all.

## Deployment modes

### Local stdio

Claude Desktop, Cursor, developer machines. The client launches the binary and
speaks JSON-RPC over its stdin and stdout. This is the default: no environment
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

1. Get the binary: unpack the Linux archive of the release (`SHA256SUMS` checks it; see
   [RELEASE.md](RELEASE.md#verifying-a-download)), or build it from source with `cargo build --release --bin <server>`.
   macOS and Windows have no archive.
2. Put it on `PATH`, or configure the client with an explicit path.
3. Set any environment variables you need. None are required for stdio.
4. Register the server in the client configuration.
5. Smoke test: the server should start and answer `tools/list` even with every
   portal down.

## Environment

Shared by both modes:

| Variable | Default | Meaning |
|---|---|---|
| `RUST_LOG` | `info` | Log filter |
| `TN_LOG_FORMAT` | terminal-dependent | `json` or `human` (`text` and `pretty` mean `human`). Unset or unrecognised: `human` on a terminal, `json` otherwise |
| `TN_REFUSE_PLAINTEXT` | unset | `1` refuses every plaintext request, so the two portals that serve no HTTPS (openculture, INS) cannot be reached; `list_portals` reports them with `reachability` `refused`. Unset over stdio, they are reached in plaintext and every affected result says so. **In remote mode (`TN_MCP_TRANSPORT=http`) the default is to refuse**: unset, empty or any value but exactly `0` refuses them, and only `0` reaches them in plaintext (the server then logs a warning at start; a value that is neither `0` nor `1`, such as `false`, is named in a warning and refuses). Set `0` only when the clients and the network between this server and those portals can be trusted with query text |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included; unset, it stops at `info` whatever `RUST_LOG` says. See [OBSERVABILITY.md](OBSERVABILITY.md) |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal fingerprints persist; see `OBSERVABILITY.md` |
| `TN_DRIFT_ACCEPT` | unset | Set to `1` for one start to record the capability changes it reports as the new baseline; until then a reported change is reported again at every start |
| `TN_INS_CACHE_DIR` | unset | `tn-ins-mcp` only: persist the catalogue of INS cubes (78 on 2026-08-01) across restarts. The directory must belong to the user running the server and not be writable by others; see [The cache directory is checked](#the-cache-directory-is-checked) |
| `TN_MCP_TRANSPORT` | `stdio` | `http` selects remote mode |

An unrecognised `TN_MCP_TRANSPORT` falls back to **stdio**. That direction is
deliberate: a typo should cost a confusing startup, never an open port. Surrounding spaces
are ignored (`"http "` selects HTTP), and a value that is neither `http` nor `stdio` logs a
warning naming `TN_MCP_TRANSPORT`.

Every program answers `--version` (its name and version on one line) and `--help` (what it is,
the variables it reads most, a pointer to the README's Configuration section) on standard
output and exits 0, without serving or reading the network.

A server reads two more things from the environment, in both modes:

- **Proxy variables.** The HTTP client honours `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and
  `NO_PROXY` (and their lower-case forms), so where the portals are reached only through an
  outbound proxy, set them for the server. No setting turns this off. With a proxy variable
  set, the proxy resolves the portals' names and the server's own check that a name does not
  resolve to a loopback, private or other non-public address does not run: the proxy must
  filter egress by address, and the server logs a warning once, naming the variables, when it
  starts with one set ([`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md#proxy-environment-variables-bypass-the-address-check-287)).
- **The state folder.** When `TN_DRIFT_BASELINE` is unset, the file is
  `tn-gov-data-mcp/drift-baseline.json` under `XDG_STATE_HOME`, else under `LOCALAPPDATA`,
  else under `$HOME/.local/state`.

### Refreshing the INS catalogue

`TN_INS_CACHE_DIR` is opt-in for two reasons: a stdio server spawned by a
desktop client should not scatter state uninvited, and the cache takes a
single-owner lock, so a fixed default path would make a *second* copy of the
server fail to start. When the lock is already held the server logs a warning
and runs from memory. Nothing is corrupted, because it does not write.

To refresh: delete the directory, or wait for the 24-hour TTL. There is
deliberately **no refresh tool**. A tool would hand a model an operational lever
over a portal that has been taken down once already in this project by
unthrottled requests, and refreshing is an operator's decision about staleness,
not an answer to a user's question.

#### The cache directory is checked

A directory the server creates is made `0700`. One that already exists is checked when it is
opened (ADR-0009, decision 6; a private directory is the control, no hash is stored):

- **Refused**: a directory that belongs to another user, or that its group or other users can
  write to. The INS server logs `cannot use the disk cache; continuing in memory` with the
  reason and runs without persistence. Fix: `chmod 700 "$TN_INS_CACHE_DIR"` and make sure the
  server's user owns it.
- **Used, with a warning**: a directory others can read but not write (a `0755` one made
  before this check existed). `chmod 700` it.
- **Entry files skipped**, with a warning and without being deleted: one that is a link or not
  a regular file, belongs to another user, is writable by group or others, or is over
  64 MiB. A skipped entry costs one refetch.
- **The stored write time is not taken at its word.** An entry ages from the older of the time
  written inside it and its file's modification time, so a file forged to say it was written
  just now is not served as fresh once its file is old.

The checks need Unix permissions. On Windows only the file type and size apply, and the
directory's access control is the operator's to set.

## Remote mode

Each request to `/mcp` passes these checks, in this order, before a tool runs. The sections below describe each one.

![A client sends a request with a bearer token through your reverse proxy, which ends TLS. The server answers 401 without a valid token, then 429 when the token's rate limit is spent, then refuses a Host or an Origin that is not on its lists. A tool call that finds no room among the calls in flight is refused with a retryable budget_exceeded error. Otherwise the tool runs and reads a portal.](../assets/diagrams/remote-request-path.svg)

### Required

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

**The server refuses to start without a token.** The upstream portals are public
and keyless, so it is tempting to conclude there is nothing to protect. There is:
this is a caching, retrying, rate-limited front end to fragile ministry
websites, and left open it is a convenient amplifier pointed at them. Tokens
shorter than 32 characters are refused too: a guessable token is worse than an
obvious hole, because the deployment looks solved and nobody audits it again.

There is no way to serve without one. An earlier design had a public mode; it was
removed before the first release (ADR-0001, ADR-0007), and a start with
`TN_MCP_AUTH=public` or `TN_MCP_PUBLIC_ACK` set fails with a message that says so.

### Settings

| Variable | Default | Notes |
|---|---|---|
| `TN_MCP_TOKEN` | *required* unless the next is set | Comma-separated; every listed token is accepted. At least 32 characters and 8 different ones each: `openssl rand -hex 32`. A token containing a known placeholder text (`replace-me`, `change-me`, `your-token` and similar) is refused, and the error does not print it; `examples/hosted/env.example` ships with no token value, and a test keeps it so |
| `TN_MCP_TOKEN_FILE` | unset | A file holding the tokens, one per line or comma-separated; a line may be `label=token`, and blank lines, `#` comment lines and a leading byte-order mark are skipped. Read at startup and again whenever the file changes (see [Token rotation](#token-rotation-and-compromise)). Keeps them out of the environment, where `docker inspect` and `/proc/<pid>/environ` show them. Setting this and `TN_MCP_TOKEN` is refused. The file is checked at start and at every reload: see [The token file is checked](#the-token-file-is-checked) |
| `TN_MCP_READYZ_DETAIL` | unset | `1`, `true` or `yes` shows the full `/readyz` report to callers without a token; any other value does not. See [Endpoints](#endpoints) |
| `TN_MCP_AUTH` | `bearer` | The only value. `public` (removed) and anything else refuse to start |
| `TN_MCP_PUBLIC_ACK` | unset | Removed with public mode. Setting it refuses to start, with a message that says why |
| `TN_MCP_BIND` | `127.0.0.1:8080` | Loopback until you say otherwise |
| `TN_MCP_ALLOWED_HOSTS` | loopback only | `Host` allowlist; DNS-rebinding protection |
| `TN_MCP_ALLOWED_ORIGINS` | none | Browser origins accepted. A request to `/mcp` carrying any other `Origin` is refused with `403` (after the token check: without a valid token it is `401` first), so with none set every browser page is refused; a request without an `Origin` (every client that is not a browser page) is not affected, and the probes do not check it. Each entry must be `null` or a scheme, host and port, or `:*` for any port (for example `https://app.example.org:443`), and the server refuses to start on any other, which the edge would otherwise drop without a word. **Listing an origin is necessary, not sufficient**: the edge answers no CORS preflight, so a page on another origin also needs a proxy in front that does. Until 2026-12-08 an unset list switched the check off |
| `TN_MCP_RPS` | `10` | Zero is refused at start, as is zero for the next two (it used to be read as one). Requests per second for each token, and (times the number of tokens) for the whole server. See [Rate limits](#rate-limits) |
| `TN_MCP_BURST` | `20` | Requests allowed at once |
| `TN_MCP_MAX_BODY_BYTES` | `4194304` | Oversized POSTs get `413` |
| `TN_MCP_BODY_SECONDS` | `30` | Total time a request body may take to arrive, counted from the end of its headers. Zero is refused. The ten-second limit below still applies to each pause; this one stops a client that sends a byte every few seconds. Server work after the body is in is not counted. The default is a first value, not a measured one: set it from real request sizes and durations |
| `TN_MCP_MAX_IN_FLIGHT` | `32` | Tool calls in flight at once, all portals together. A call over it is refused at once with a retryable `budget_exceeded` that says the limit was reached; nothing runs and no portal is contacted. Read by every server, stdio included. See [Admission limits](#admission-limits) |
| `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` | `16` | The share of that limit one portal (the call's `portal` argument, or the server's own portal) may use, so a portal that never answers cannot take every place |
| `TN_MCP_MAX_FILES_HELD` | `4` | Downloaded spreadsheets and PDFs held at once, from before the download to the end of the parse: at most that many times the 32 MiB body limit is resident while files wait for one of the two parsing slots. A caller waits 15 s for a place, then is refused, retryable |
| `TN_MCP_DRAIN_SECONDS` | `20` | Grace period for in-flight requests |

Two limits are fixed rather than set, because a limit that has to be found and set is one
most deployments do not have:

- **At most 512 connections at once.** One more is closed as soon as it is accepted, and a
  warning says so. A deployment behind a proxy holds far fewer: the proxy pools them. If
  accepting a connection itself fails (descriptor exhaustion), the server waits 50 ms,
  doubling to one second while it keeps failing, and logs the first failure and then one
  in twenty (#298).
- **Ten seconds to make progress.** A connection that has made no request ten seconds after
  it opened is closed, whatever it sent: nothing, a few bytes of the HTTP/2 preface, or an
  HTTP/2 preface with no stream. So is a request whose headers take longer than that to
  arrive (the slow-loris pattern), a request body that goes ten seconds without a byte, and
  a response the client goes ten seconds without reading. An HTTP/1 keep-alive connection
  idle for ten seconds between requests is closed the same way; the client opens
  another. An HTTP/2 connection is pinged after twenty seconds of quiet and closed if the
  ping goes unanswered for ten more. A request body also has a total deadline
  (`TN_MCP_BODY_SECONDS`, 30 by default): one that keeps sending just inside the ten seconds
  is cut off when the deadline runs out, not when the body ends (#297). A tool call that runs for minutes is unaffected: none
  of these waits on the client while the server works. Until 2026-12-08 none of these had a
  limit, and until 2026-12-09 a partial preface, a body that never came and a response
  nobody read still held their connection for ever (SEC-17, M10 review).

**What the limits do not stop.** A client that does make progress (a request every few
seconds on each of its connections, or HTTP/2 connections whose streams it keeps open)
can still hold all 512, and the probes share them: an orchestrator's health check is
refused while they are full. Without a token it takes the probes, which are
open by design. A deployment reachable from the internet needs a proxy in front that
limits connections per client; this server cannot tell clients apart behind one.

The reasons behind two of the defaults:

- **The bind is loopback.** Exposing the port to a network should be something
  someone typed. When you do, a warning is logged saying so.
- **The rate limit tracks what the *portals* can absorb**, not what this process
  could serve. The HTTP client holds each portal host to 5 requests a second, except
  `catalog.data.gov.tn` at 10 and `dataportal.ins.tn` at 2; the evidence for each rate is in
  [`ENDPOINT-REFERENCE.md`](ENDPOINT-REFERENCE.md#which-tool-calls-which-endpoint).
  Unthrottled probing has already taken the INS portal down once during this project.

### Endpoints

| Path | Auth | Purpose |
|---|---|---|
| `POST/GET/DELETE /mcp` | required | The MCP endpoint |
| `GET /healthz` | none | Liveness |
| `GET /readyz` | none for the status | Readiness. The full report (version, auth mode, portal, call, upstream-request and cache detail) goes only to a caller that may use `/mcp` (a valid token), or to anyone with `TN_MCP_READYZ_DETAIL=1`; everyone else gets `{"status": …}` alone, because the version says which advisories apply |

Probes are unauthenticated and unthrottled on purpose: an orchestrator does not
carry a bearer token, and a rate-limited liveness probe will eventually restart
a healthy process under load. Neither body reveals more than `list_portals`
already returns to any caller.

**Readiness does not depend on the portals.** `/readyz` reports `ok` as long as
the process can serve MCP, even with every ministry unreachable. Making readiness
depend on portal availability would mean that during an outage a rolling deploy brings up
a pod that never becomes ready while the old pod is drained anyway, which turns a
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
`stale_served`, `incomplete_refreshes`) and `parsing` (`slots_held`, `abandoned`: the two parsing
slots and those held by a parse whose caller was answered at the deadline). `upstream.failures` counts requests a portal did
not serve (unreachable, server errors or rate limiting past the retries, a refused
certificate). It does not count a 404 for an id a model guessed, which is the portal answering. A
rising count with every portal reported available is a portal failing calls between its
checks. A portal with three requests in a row that got no answer, and no answer between
them, is marked unavailable for that reason and checked again five minutes later.
`upstream.retries` counts retries, not requests: one answered on its fourth attempt adds
three.

The body also carries `auth_failures`, the requests refused for want of a valid token, and
`rate_limited`, the requests refused with `429`, both counted since the process started and
both in the metrics snapshot too. **Refused requests are logged with the peer address**, as
`peer=<ip>` on the `auth_refused` (a `401`) and `rate_limited` (a `429`) events, and a
`429` line also names the token label. To keep a flood from writing a line per request, the
first ten refusals of one kind from one peer in a minute are logged (the events are listed
in [`OBSERVABILITY.md`](OBSERVABILITY.md)) and after that one in a hundred is, each line
saying how many were left out (`lines_left_out`); the counters still count every refusal. **Nobody is blocked** for failing authentication: behind a reverse
proxy the peer address is the proxy's, and refusing it would lock out every client behind
it. Find a prober in the log, then block its address at the proxy or the firewall.

### The token file is checked

`TN_MCP_TOKEN_FILE` is held to the same checks when it is read at start and each time it is
read again. It is **refused** when it is not a regular file, is over 64 KiB, can be written by
its group or by other users (whoever can add a line can mint a token), or belongs to a user who
is neither the one running the server nor root. At start the server does not start; on a reload
the previous tokens stay in force and one warning gives the reason. It is **used with a
warning** when other users can read it, since container secrets are often mounted `0444`;
`chmod 600` it where you can. Ownership is checked where `/proc` names the process's user
(Linux); on other systems the writable and size checks still apply, and none of them apply
where there are no Unix permissions.

### Token rotation and compromise

`TN_MCP_TOKEN` and `TN_MCP_TOKEN_FILE` take a list, so no client is refused during a
rotation. Each token has a **label**, the name the logs use instead of the token. In a
token file a line is `label=token`; a line with no label is called `token-N`, N being its
position in the list from one. A label is 1 to 32 characters of letters, digits, `-`, `_`
and `.`, and no two tokens share one. Blank lines, lines starting with `#` and a leading
byte-order mark are skipped:

```text
# who holds which token (a comment is a whole line)
alice=<64 hex characters from openssl rand -hex 32>
ci-bot=<another one>
```

**A token file is re-read while the server runs.** The server looks at the file every
five seconds. When its modification time or size has changed it reads it again, checks
every token by the rules it applied at start, and swaps the whole set in. A token removed
from the file is refused with `401` from the next request after that, so within about five
seconds of saving and always inside 30. No restart, and no connection is dropped. The log
shows `token file reloaded` with the token count and the labels now accepted. Tokens given
in `TN_MCP_TOKEN` are read once: changing one needs a restart.

A file that cannot be used changes nothing. If it is unreadable, empty, holds only
comments, or holds a weak, repeated or duplicate-labelled token, the previous set stays in
force and one `token file not reloaded` warning gives the reason (never a token). Fix the
file and save it again.

Rotating without a window in which a client is refused:

1. Add the new token beside the old one and save the file. Both work from now on.
2. Move clients to the new token.
3. Remove the old line and save. The old token is refused within seconds.

If a token leaks:

1. Find the holder from the label. Every request that passed authentication is a `request`
   event with `token=<label>` at `info` ([`OBSERVABILITY.md`](OBSERVABILITY.md#security-events-of-the-remote-edge)),
   if you kept the logs, and a reload logs the labels that remain. The full procedure is in
   [`incident-response.md`](../06-runbooks/incident-response.md#token-compromise).
2. Delete that line from the file and save it.
3. Check the log for `token file reloaded` listing the labels without it, or send one
   request with the old token and expect `401`.
4. Issue the holder a new token under a new line, as in the rotation above.

A removed token can still be used for the few seconds until the next look. Only the
file is watched: with `TN_MCP_TOKEN` the same steps need a restart.

### Behind a proxy

Terminate TLS at a reverse proxy or ingress. This server does not, deliberately:
deployments of this shape already have a proxy that renews certificates and
knows the real client address, and a second certificate story would be one more
thing to let expire. There is already one pinned certificate in this project to
keep track of.

For the same reason the rate limit is never keyed by the peer address: behind a proxy
every request appears to come from the proxy, and trusting `X-Forwarded-For` without
knowing the hop count is a spoofing vector. Limits per client address belong at the layer
that knows who the client is.

#### Rate limits

The key is the **token label** (see [Token rotation and compromise](#token-rotation-and-compromise)).

- Every token has its own bucket of `TN_MCP_RPS` requests a second with a burst of
  `TN_MCP_BURST`. A holder that spends its bucket gets `429` with `Retry-After`; the other
  tokens are untouched.
- Behind the per-token buckets is one bucket for the whole server, the same rate and burst
  times the number of tokens, so it is the ceiling for every holder together. With one
  token the two are the same size.
- At most 1024 tokens' buckets are kept; a label beyond that shares one. A reload that
  removes a token drops its bucket.
- Every authenticated request is charged, `initialize` and `tools/list` included. Telling a
  tool call from the rest would mean reading the request body at the edge, which version 1
  does not do. The per-host limits in the HTTP client are what protect a portal.
- The `rate limited` log line names the token (`token=<label>`), which bucket was empty
  (`bucket=caller` or `server`) and how many times that token has been refused.

### Connecting a hosted client

A client that runs somewhere else (a connector configured in a web interface
rather than a binary on your laptop) needs four things to line up. Three of them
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
local install. The direction is correct, but it means a hosted deployment that
does not set it refuses every request, and the refusal says nothing about
hostnames. `/readyz` still answers, the process looks healthy, and the logs are
quiet. It reads exactly like a routing problem.

| Forgotten | What you see | Fix |
|---|---|---|
| `TN_MCP_ALLOWED_HOSTS` | Every `/mcp` request refused; `/healthz` and `/readyz` fine; nothing in the log names the cause | Add the hostname clients send, with the port if they send one |
| `TN_MCP_BIND` left at loopback | Proxy cannot connect at all: connection refused, not a status | Bind to the interface the proxy reaches |
| `TN_MCP_TRANSPORT` | No port open; the process serves stdio and waits | Set it to `http`; an unrecognised value falls back to stdio, with a warning naming the variable (surrounding spaces are ignored) |
| The token, client side | `401` with `WWW-Authenticate: Bearer` | Configure the credential in the client |
| TLS | The client refuses a plaintext URL before it sends anything | Terminate at the proxy; this server does not |

Two kinds of client cannot connect at all:

- **A client that requires OAuth cannot connect.** There is no OAuth here. If
  the client's only other option is no authentication at all, it cannot reach
  this server: public mode was removed before the first release.
- **A client that speaks only HTTP+SSE cannot connect.** That transport is
  deprecated in the current specification and excluded on purpose. See
  [`COMPATIBILITY.md` § Clients](../01-program/COMPATIBILITY.md#clients).

**Check it before handing over the URL.** `curl https://<host>/readyz` is
unauthenticated and reports the version, uptime, portal availability and whether
the server is asking for a credential. If that answers and `/mcp` still does not,
the `Host` allowlist is the first thing to look at.

### Shutdown

`SIGTERM` and `SIGINT` both start a graceful drain: the listener stops
accepting and in-flight requests get `TN_MCP_DRAIN_SECONDS` to finish. Whatever is
still running when that time is up is cut off, and the metrics snapshot is logged on
the way out. A call that is running when the signal arrives is answered, not aborted
(before 2026-12-19 it was aborted at once and the client saw a 500).

### Not supported yet

**Multi-tenancy.** Do not host several tenants in one process. The cache design
forbids it: `state-and-cache-policy.md` requires one cache volume per server
with a single owner, so two tenants would share a cache with no isolation
between them. Shared hosting needs a design pass first, and one cache volume
per replica, never a shared directory, which would break the single-owner
refresh rule.

### Admission limits

Beyond the request rate, three limits bound what a process accepts at once (#161). They
are the first measured guesses, not tuned values; set them after measuring your own host.

- **Calls in flight**: `TN_MCP_MAX_IN_FLIGHT` (32) in all, `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` (16)
  for one portal. The excess is refused before the tool runs, with a retryable
  `budget_exceeded` error whose message says which limit was reached. No class of call has
  priority over another (ADR-0012).
- **Files held**: `TN_MCP_MAX_FILES_HELD` (4). The spreadsheet's download used to finish
  before the caller asked for a parsing slot, so ten callers held ten files while two were
  parsed; now a place is taken before the download starts.
- **The wait for a portal's rate limit** is cut at 20 s: a request still queued then fails with
  a retryable `budget_exceeded` error, without being sent and without counting against the portal.

The metrics snapshot reports `tool_calls_in_flight`, `tool_calls_refused_busy`,
`download_bytes_held` and `download_bytes_peak` ([`OBSERVABILITY.md`](OBSERVABILITY.md)). A value that is not
a positive whole number is ignored, with a warning, and the default is used.

## The parse worker

The CKAN binaries read a legacy XLS file or a PDF in a child process: the same executable started
with the hidden argument `--tn-parse-worker`. While such a file is read, the process list shows a
second, short-lived process with that name, for typically well under a second; it holds up to
512 MiB and is killed at 28 seconds or past that memory, and the tool call then fails with
`budget_exceeded` while the server keeps serving. Nothing needs configuring, and the executable
must stay in place while the server runs: replacing the file under a running server (an upgrade
without a restart) makes the next legacy XLS or PDF read fail with an internal error until the
server is restarted. Details and the measurements: [`parser-worker.md`](../05-architecture/parser-worker.md).

## Packaging notes

- The native binary is the primary artifact. Every release so far ships one Linux x86_64 archive;
  other platforms build from source ([RELEASE.md](RELEASE.md#what-a-release-produces)).
- From 1.6.0 the four servers are also packed as MCP Bundles, one file an assistant installs
  directly, for Linux x86_64 only ([BUNDLES.md](BUNDLES.md)).
- The OCI image is optional and mainly useful for remote servers. The `Dockerfile` exists;
  it copies a directory `oci/<arch>/` of unpacked musl binaries, which the release workflow's
  `image` job lays out. No release so far has published an image.
- The image is `FROM scratch` plus one file of trust anchors: Mozilla's roots as
  packaged by the pinned Alpine `ca-certificates`, at `/etc/ssl/certs/ca-certificates.crt`
  (`SSL_CERT_FILE` points at it). That is all the portal clients trust through the
  platform verifier; the TunTrust profile keeps its own single anchor. The bundle is
  refreshed by publishing a new image, never at run time. Mount your own bundle over
  that path to trust a corporate proxy's root.
- Verify a download with `sha256sum -c --ignore-missing SHA256SUMS` (`shasum -a 256 -c --ignore-missing SHA256SUMS` on macOS). Build-provenance attestations exist only
  for a release built by the workflow route; no release so far has any
  ([RELEASE.md](RELEASE.md#verifying-a-download)).
