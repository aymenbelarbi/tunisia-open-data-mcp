# Deployment Guide

This guide tells an operator how to install one of the programs and run it, either locally
over stdio or as a remote Streamable HTTP service. A desktop user needs only
[Local stdio](#local-stdio): it is the default and takes no configuration. Remote mode is
opt-in, and nothing in it applies to a desktop install.

## Contents

- [Deployment modes](#deployment-modes)
- [Recommended defaults](#recommended-defaults)
- [Install flow](#install-flow)
- [Environment](#environment)
- [Remote mode](#remote-mode)
- [The parse worker](#the-parse-worker)
- [Packaging notes](#packaging-notes)

## Deployment modes

### Local stdio

Claude Desktop, Cursor and developer machines use this mode. The client launches the binary
and speaks JSON-RPC over its stdin and stdout. No environment variable selects it.

```json
{
  "mcpServers": {
    "tn-opendata": { "command": "/usr/local/bin/tn-opendata-mcp" }
  }
}
```

Diagnostics go to stderr, always, because stdout carries the protocol stream.

### Remote Streamable HTTP

Team or shared deployments, where several clients use one server, run this mode. Set
`TN_MCP_TRANSPORT=http`; [Remote mode](#remote-mode) lists everything it needs.

HTTP+SSE is not implemented and will not be: the current specification deprecates it and
`TRANSPORTS.md` excludes it.

### Optional local daemon

Use a local daemon only for a cache-heavy or multi-window setup in which one local process
owns the cache. The single-owner rule in `state-and-cache-policy.md` applies: two processes
must not share a cache directory.

## Recommended defaults

| Use case | Transport |
|---|---|
| Claude Desktop, Cursor, developer CLI | stdio |
| Team server, shared remote service | Streamable HTTP |
| Anything new | never SSE |

## Install flow

1. Get the binary: unpack the Linux archive of the release (`SHA256SUMS` checks it; see
   [RELEASE.md](RELEASE.md#verifying-a-download)), or build it from source with
   `cargo build --release --bin <server>`. macOS and Windows have no archive.
2. Put it on `PATH`, or configure the client with an explicit path.
3. Set any environment variables you need. None are required for stdio.
4. Register the server in the client configuration.
5. Smoke test: the server starts and answers `tools/list` even with every portal down.

## Environment

These variables apply in both modes. The remote-only variables are in
[Settings](#settings).

| Variable | Default | Meaning |
|---|---|---|
| `RUST_LOG` | `info` | Log filter |
| `TN_LOG_FORMAT` | terminal-dependent | `json` or `human` (`text` and `pretty` mean `human`). Unset or unrecognised: `human` on a terminal, `json` otherwise |
| `TN_REFUSE_PLAINTEXT` | unset over stdio; refuse in remote mode | `1` refuses every plaintext request. See [Plaintext portals](#plaintext-portals) |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included; unset, it stops at `info` whatever `RUST_LOG` says. See [OBSERVABILITY.md](OBSERVABILITY.md) |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal fingerprints persist; see `OBSERVABILITY.md` |
| `TN_DRIFT_ACCEPT` | unset | Set to `1` for one start to record the capability changes it reports as the new baseline; until then a reported change is reported again at every start |
| `TN_INS_CACHE_DIR` | unset | `tn-ins-mcp` only: persist the catalogue of INS cubes (78 on 2026-08-01) across restarts. The directory must belong to the user running the server and not be writable by others; see [The cache directory is checked](#the-cache-directory-is-checked) |
| `TN_MCP_TRANSPORT` | `stdio` | `http` selects remote mode |
| `TN_MCP_STDIO` | `auto` | stdio mode only. `blocking` reads and writes the standard streams with the plain blocking handles, as every version before 1.2.0 did. See [Standard streams](#standard-streams) |
| `TN_MCP_STDIO_EOF_GRACE_SECS` | `10` | stdio mode only: how many seconds a program may go on after its input ends, to finish answers it owes. `0` to `660`; `0` stops at once. Any other value is refused at start. See [When the input ends](#when-the-input-ends) |
| `TN_MCP_PING_INTERVAL_SECS` | `60` | In stdio mode: seconds between the pings sent to a client that used the `initialize` handshake. In HTTP mode the same setting paces the pings of a session ([Pings in a session](#pings-in-a-session)). `0` to `86400`; `0` sends none. Any other value is refused at start. See [Pings](#pings) |
| `TN_MCP_PING_MISSES` | `3` | In stdio mode: how many pings in a row may go unanswered before the program stops. In HTTP mode the same setting ends a session ([Pings in a session](#pings-in-a-session)). `0` to `100`; `0` never stops it for this reason. Any other value is refused at start. See [Pings](#pings) |

An unrecognised `TN_MCP_TRANSPORT` falls back to stdio, so that a typo costs a confusing
startup and never an open port. Surrounding spaces are ignored (`"http "` selects HTTP), and
a value that is neither `http` nor `stdio` logs a warning naming `TN_MCP_TRANSPORT`.

#### Standard streams

Over stdio, on Linux, a program reads and writes on its event loop when both streams are
anonymous pipes or both are connected Unix stream sockets. A message then costs no hand-off
to another thread ([measured](PERFORMANCE.md#the-standard-stream-change-in-120)). A shell and
most launchers hand a program anonymous pipes; a client built on Node hands it sockets.
Everything else uses the plain blocking handles, as before: macOS, Windows, a terminal, a
file, a named pipe, a socket that listens or was never connected.

A pipe is opened a second time, so nothing a wrapper script shares is changed. Pipes the
program cannot open again use the plain handles: pipes that belong to another user, or a
system without `/proc`. A socket cannot be opened twice. It is marked non-blocking while the
program serves, and the mark is taken off when the program stops because its input ended. A
program stopped by a signal leaves the mark, `SIGTERM` and `SIGINT` included. A socket that
standard error also writes to, as under `2>&1`, is never marked and is read with the plain
handles.

A named pipe, the kind `mkfifo` makes, keeps the plain handles. Opened a second time, it
tells the program that its writer has gone only if a writer was there after that opening. A
program whose input was written and closed before it started answered what it had been sent
and then waited for ever. With the plain handles it sees the end of input and stops.

`TN_MCP_STDIO=blocking` selects the plain handles whatever the streams are. Set it if a
client stops getting answers after an upgrade to 1.2.0; nothing else changes. A value that is
neither `auto` nor `blocking` logs a warning naming the variable and means `auto`.

With `RUST_LOG=debug` the line `standard streams` says what was chosen: sockets on the event
loop, the plain handles and why (the setting, a named pipe), or that the choice was left to
the MCP library. The library reports its own choice between pipes on the event loop and the
plain handles on a line that starts `stdio_pipes:`, which is shown only with
`TN_LOG_UNTRUSTED=1`.

Every program answers `--version` (its name and version on one line) and `--help` (what it
is, the variables it reads most, a pointer to the README's Configuration section) on
standard output and exits 0, without serving or reading the network.

A server reads two more things from the environment, in both modes:

- Proxy variables: the HTTP client honours `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and
  `NO_PROXY` (and their lower-case forms), so where the portals are reached only through an
  outbound proxy, set them for the server. No setting turns this off. With a proxy variable
  set, the proxy resolves the portals' names and the server's own check that a name does not
  resolve to a loopback, private or other non-public address does not run: the proxy must
  filter egress by address, and the server logs a warning once, naming the variables, when it
  starts with one set ([`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md#proxy-environment-variables-bypass-the-address-check-287)).
- The state folder: when `TN_DRIFT_BASELINE` is unset, the file is
  `tunisia-open-data-mcp/drift-baseline.json` under `XDG_STATE_HOME`, else under `LOCALAPPDATA`,
  else under `$HOME/.local/state`.

#### When the input ends

The program stops at once if it owes no answer. If it owes one, it finishes the requests it
has read, writes their answers, and stops when the last is written. It has ten seconds for
that, counted from the end of the input, and `TN_MCP_STDIO_EOF_GRACE_SECS` changes them. When
the time is up it stops with status 0, whatever is unfinished: a call still running, or an
answer nobody reads. One line on standard error then says how many answers were dropped and
names the setting.

An MCP client reads its answers before it ends the input, so the setting matters to a shell
pipeline. A call that reads a large file can take minutes: raise the setting for it. The
maximum is a minute more than a tool call may take.

#### Lines that are not messages

A line that is not JSON is answered with the error `-32700`, "Parse error", which carries no
`id`. A line that is JSON and not a message is answered with `-32600`, "Invalid request",
with the line's `id` when that is a string or a whole number of 64 bits. An empty line is
ignored. The session goes on in every case, and such a line before the handshake does not
open one.

A line longer than 16 MiB (16,777,216 bytes, its line end included) is discarded as it arrives.
When it ends it is answered once with `-32600` and a message that names the limit. An input that
ends inside such a line gets no answer to it.

The answer to such a line carries its `id` when the first 8 KiB of the line show it. They must
begin a JSON object with one member `id` at its top level, complete there, whose value is a
string or a whole number of 64 bits, written without a fraction or an exponent. In every other
case the answer has no `id`: the member comes later, is cut at that point, appears twice, or
stands only inside another value such as `params`. A client that writes `id` before `params` gets
it back. Nothing else of the line is kept.

#### Pings

A client that opened its session with `initialize` is sent a `ping` 60 seconds after its
`notifications/initialized`, then every 60 seconds. A client of revision `2026-07-28` sends no
`initialize` and gets no ping: that revision has none.

A ping waits for its answer for 30 seconds, or for one interval when that is shorter, and the
next is not sent before. A ping that has no answer by then is given up: the program sends
`notifications/cancelled` with its id and the reason `request timeout`. The first ping that goes
unanswered logs a warning, the next one answered logs that the client is back, and the line
`stopped` gives the total in `unanswered_pings`.

After three unanswered pings in a row the program takes the connection for failed and stops.
With the default interval that is about three and a half minutes after the last ping the client
answered. `TN_MCP_PING_MISSES` sets the number, and `0` keeps the session open however many are
missed. An answer in time starts the count again, an error included. An answer that comes after the
ping was given up is ignored. A request from the client does not start the count again either,
because it does not show that the client reads.

One line on standard error says that the program stops for this reason and names
`TN_MCP_PING_MISSES` and `TN_MCP_PING_INTERVAL_SECS`. The program reads no further, gives the
calls in progress up to five seconds to finish and be written, and exits with status 0, within
about six seconds even if nothing reads its output. When answers were left unfinished, a line on
standard error says how many were dropped. `TN_MCP_STDIO_EOF_GRACE_SECS` does not apply here.

A script that takes every line it reads for an answer to its own request must set
`TN_MCP_PING_INTERVAL_SECS=0`, or skip the lines that carry a `method`.

### Plaintext portals

Two portals serve no HTTPS: openculture and INS. `TN_REFUSE_PLAINTEXT=1` refuses every
plaintext request, so those two cannot be reached, and `list_portals` reports them with
`reachability` `refused`.

Over stdio the variable is unset by default: the two portals are reached in plaintext and
every affected result says so.

In remote mode (`TN_MCP_TRANSPORT=http`) the default is to refuse. Unset, empty or any value
but exactly `0` refuses them, and only `0` reaches them in plaintext; the server then logs a
warning at start. A value that is neither `0` nor `1`, such as `false`, is named in a warning
and refuses. Set `0` only when the clients and the network between this server and those
portals can be trusted with query text.

### Refreshing the INS catalogue

`TN_INS_CACHE_DIR` is opt-in for two reasons. A stdio server spawned by a desktop client
should not scatter state uninvited. The cache also takes a single-owner lock, so a fixed
default path would make a second copy of the server fail to start. When the lock is already
held, the server logs a warning and runs from memory; nothing is corrupted, because it does
not write.

To refresh, delete the directory or wait for the 24-hour TTL. There is no refresh tool: a
tool would hand a model an operational lever over a portal that unthrottled requests have
taken down once, and refreshing is an operator's decision about staleness, not an answer to a
user's question.

When the portal refuses or does not answer and no cached catalogue is left, the server answers
from the catalogue recorded on 2026-08-02 that ships inside the program
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). It needs no
setting and no cache directory. The answer is marked as recorded.

#### The cache directory is checked

A directory the server creates is made `0700`. One that already exists is checked when it is
opened (ADR-0009, decision 6; a private directory is the control, no hash is stored):

- Refused: a directory that belongs to another user, or that its group or other users can
  write to. The INS server logs `cannot use the disk cache; continuing in memory` with the
  reason and runs without persistence. Fix: `chmod 700 "$TN_INS_CACHE_DIR"` and make sure the
  server's user owns it.
- Used, with a warning: a directory others can read but not write (a `0755` one). `chmod 700`
  it.
- Entry files skipped, with a warning and without being deleted: one that is a link or not
  a regular file, belongs to another user, is writable by group or others, or is over
  64 MiB. A skipped entry costs one refetch.
- The stored write time is not taken at its word. An entry ages from the older of the time
  written inside it and its file's modification time, so a file forged to say it was written
  just now is not served as fresh once its file is old.

The checks need Unix permissions. On Windows only the file type and size apply, and the
directory's access control is the operator's to set.

## Remote mode

Each request to `/mcp` passes these checks, in this order, before a tool runs. The sections below describe each one.

![A client sends a request with a bearer token through your reverse proxy, which ends TLS. The server answers 403 to an Origin that is not allowed, then 401 without a valid token, then 429 when the token's rate limit is spent, then refuses a Host that is not allowed. A tool call that finds no room among the calls in flight is refused with a retryable budget_exceeded error. Otherwise the tool runs and reads a portal.](../assets/diagrams/remote-request-path.svg)

### Required

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

The server refuses to start without a token, or without the settings of
[OAuth mode](#oauth-mode), where an authorization server issues the tokens. The upstream portals are public and keyless, but
the server is a caching, retrying, rate-limited front end to fragile ministry websites, and
left open it amplifies traffic pointed at them. A token shorter than 32 characters is refused
too, because a guessable token makes the deployment look solved, and nobody audits it again.

A token that contains a known placeholder text (`replace-me`, `change-me`, `your-token` and
similar) is refused, and the error does not print it. `examples/hosted/env.example` ships
with no token value, and a test keeps it so.

There is no public mode (ADR-0001, ADR-0007). A start with `TN_MCP_AUTH=public` or
`TN_MCP_PUBLIC_ACK` set fails with a message that says so.

### Settings

| Variable | Default | Notes |
|---|---|---|
| `TN_MCP_TOKEN` | *required* unless the next is set | Comma-separated; every listed token is accepted. Each is at least 32 characters and 8 different ones: `openssl rand -hex 32`. See [Required](#required) for the placeholder check |
| `TN_MCP_TOKEN_FILE` | unset | A file holding the tokens, one per line or comma-separated, read at start and again whenever it changes. Keeps them out of the environment, where `docker inspect` and `/proc/<pid>/environ` show them. Setting this and `TN_MCP_TOKEN` is refused. See [Token rotation](#token-rotation-and-compromise) and [The token file is checked](#the-token-file-is-checked) |
| `TN_MCP_READYZ_DETAIL` | unset | `1`, `true` or `yes` shows the full `/readyz` report to callers without a token; any other value does not. See [Endpoints](#endpoints) |
| `TN_MCP_OAUTH_ISSUER` | unset | Turns on [OAuth mode](#oauth-mode): the issuer identifier of the authorization server whose access tokens are accepted. Needs the next one. Refused beside `TN_MCP_TOKEN` or `TN_MCP_TOKEN_FILE` |
| `TN_MCP_OAUTH_RESOURCE` | required in OAuth mode | This server's own canonical URI, such as `https://tn-mcp.example.org/mcp`: the audience a token must be issued for. The scheme and host are put in lower case and a trailing slash is dropped |
| `TN_MCP_OAUTH_JWKS_URL` | found from the issuer's metadata | Where the issuer's public keys are |
| `TN_MCP_OAUTH_SCOPES` | none | Scopes, separated by spaces, that every request to `/mcp` must hold. `offline_access` is refused |
| `TN_MCP_OAUTH_SCOPE_IMPLIES` | none | Pairs `broader>narrower`, separated by spaces, such as `mcp:admin>mcp:read`: a token with the first scope is taken to hold the second. At most 64. See [Scopes that imply others](#scopes-that-imply-others) |
| `TN_MCP_TLS_AT_PROXY` | unset | `1` states that a proxy ends TLS in front of this listener and that the hop between the two is private. [OAuth mode](#tls-in-front-of-oauth-mode) needs it when `TN_MCP_BIND` is not loopback; static tokens make no use of it. Any other value refuses the start, in both modes |
| `TN_MCP_AUTH` | `bearer` | The only value; static tokens and OAuth access tokens are both bearer tokens. `public` (removed) and anything else refuse to start |
| `TN_MCP_PUBLIC_ACK` | unset | Removed with public mode. Setting it refuses to start, with a message that says why |
| `TN_MCP_BIND` | `127.0.0.1:8080` | Loopback until you say otherwise |
| `TN_MCP_ALLOWED_HOSTS` | loopback only | `Host` allowlist; DNS-rebinding protection |
| `TN_MCP_ALLOWED_ORIGINS` | none | Browser origins accepted; with none set every page on another site is refused. See [Browser origins](#browser-origins) |
| `TN_MCP_RPS` | `10` | Requests per second for each token, and (times the number of tokens) for the whole server. Zero is refused at start, as is zero for the next two. See [Rate limits](#rate-limits) |
| `TN_MCP_BURST` | `20` | Requests allowed at once |
| `TN_MCP_MAX_BODY_BYTES` | `4194304` | Oversized POSTs get `413` |
| `TN_MCP_BODY_SECONDS` | `30` | Total time a request body may take to arrive. Zero is refused. See [Time limits on a connection](#time-limits-on-a-connection) |
| `TN_MCP_MAX_IN_FLIGHT` | `32` | Tool calls in flight at once, all portals together. A call over it is refused at once with a retryable `budget_exceeded` that says the limit was reached; nothing runs and no portal is contacted. Read by every server, stdio included. See [Admission limits](#admission-limits) |
| `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` | `16` | The share of that limit one portal (the call's `portal` argument, or the server's own portal) may use, so a portal that never answers cannot take every place |
| `TN_MCP_MAX_FILES_HELD` | `4` | Downloaded spreadsheets and PDFs held at once, from before the download to the end of the parse: at most that many times the 32 MiB body limit is resident while files wait for one of the two parsing slots. A caller waits 15 s for a place, then is refused, retryable |
| `TN_MCP_STDIO_CALL_RPS` | `50` | stdio only: tool calls answered a second. A call over the rate is refused at once with a retryable `budget_exceeded` that names both settings and says how long to wait; nothing runs and no portal is contacted. Not read over HTTP, where `TN_MCP_RPS` applies. See [Admission limits](#admission-limits) |
| `TN_MCP_STDIO_CALL_BURST` | `100` | stdio only: tool calls answered at once, before the rate applies |
| `TN_MCP_DRAIN_SECONDS` | `20` | Grace period for in-flight requests |
| `TN_MCP_LEGACY_SESSIONS` | on | `0` keeps no session for any client. See [Sessions for clients of earlier revisions](#sessions-for-clients-of-earlier-revisions), as for the next four |
| `TN_MCP_SESSION_IDLE_SECS` | `300` | How long a session may serve nothing before it is ended, from 10 to 86400 |
| `TN_MCP_SESSION_MAX` | `256` | Sessions open at once, from 1 to 65536 |
| `TN_MCP_PING_INTERVAL_SECS` | `60` | Seconds between the pings of a session, from 0 to 86400; `0` sends none. Any other value is refused at start. See [Pings in a session](#pings-in-a-session), as for the next one |
| `TN_MCP_PING_MISSES` | `3` | How many pings in a row may go unanswered in a session before it is ended, from 0 to 100; `0` never ends one for that. Any other value is refused at start |

A request the protocol library refuses, such as a `Host` that is not allowed (`403`), a method
other than `POST`, `GET` and `DELETE` (`405`; other than `POST` with sessions off), a wrong `Accept` or `Content-Type` (`406`, `415`) or an oversized body
(`413`), is answered with a JSON-RPC error.

The error carries the `id` of the request it answers, so a client can tell which of its requests was
refused. This holds for every JSON-RPC refusal of a `POST` that passed the token check: for its
`Accept`, its `Content-Type`, its session or the session limit. The server reads the body for it,
within the size and the time any body has, so the refusal comes when the body has arrived. The
error has no `id` member, and never a null one, when:

- the body is too large, too slow, not JSON, a notification or a response, or holds no usable `id`;
- the request is refused for its `Host` or its `Origin`, which happens without reading the body;
- the request is not a `POST`.

A wrong `MCP-Protocol-Version` header gets `400`, on `initialize` as on any other request:

- `-32020` when the header and the body name different revisions, whichever of them is served,
  and when the header is not text.
- `-32022`, with the revisions the server serves, when the header names one it does not serve
  and the body names the same one or none.

The bind is loopback by default because exposing the port to a network should be something
someone typed. When you do expose it, the server logs a warning saying so.

#### Browser origins

A request to `/mcp` that carries an `Origin` not on `TN_MCP_ALLOWED_ORIGINS` is refused with
`403`, before the token is checked: with a valid token, a wrong one or none, the answer is the
same, as the transport specification requires. Such a request costs no rate limit. The body is a
JSON-RPC error with no `id` and code `-32600`: `Forbidden: Origin header is not allowed`, or
`Forbidden: Invalid Origin header` for a value that does not read as an origin. With no origin
listed, every page on another site is refused. A request without an `Origin` header (every
client that is not a browser page) is not affected, and the probes do not check it.

One origin is served without being listed: the server's own address, on loopback. A request
whose `Host` is `localhost`, an address in `127.0.0.0/8` or `[::1]` is served when its `Origin`
is `http` with the same host and the same port as that `Host`. A port that is not written is
80, in both. Some clients send their target as `Origin`, and such a request does not come from
another site. A `Host` that names anything else keeps the old rule: its origin is listed or
refused, whether or not the two match. `Host` is still checked against `TN_MCP_ALLOWED_HOSTS`,
so a DNS-rebinding request, which names the attacker's host in both headers, is refused as
before. The rule is off when `TN_MCP_ALLOWED_HOSTS` names no loopback address. An entry
counts when it is a name or an address, with or without a port: `localhost`,
`127.0.0.1:8080`, `[::1]`. An entry written any other way, such as `[127.0.0.1]` or
`localhost:080`, leaves the rule off.

A header sent twice is not chosen between. A request with more than one `Origin` is refused
with `403` before the token is checked, and a request with more than one `Host` is answered
`400` after it, whatever the values are. A browser sends one of each.

The server judges the `Host` it receives, which is not always the address a browser used.
Three things turn the rule off for a request, because each says so:

- a forwarding header: `Forwarded`, `X-Forwarded-For`, `X-Forwarded-Host`,
  `X-Forwarded-Proto` or `Via`;
- a `Sec-Fetch-Site` header that is not `same-origin`. A browser sets it, and a page cannot;
- a request made over another scheme than `http`.

Behind a proxy, [pass `Host` through](#behind-a-proxy). The reasoning is in
[ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md).

Each entry must be `null`, or a scheme, host and port, or `:*` for any port (for example
`https://app.example.org:443`). The server refuses to start on any other entry, because the
edge would otherwise drop it without a word.

Listing an origin is necessary and not sufficient: the edge answers no CORS preflight, so a
page on another origin also needs a proxy in front that does.

#### Time limits on a connection

`TN_MCP_BODY_SECONDS` (30 by default) bounds the total time a request body may take to
arrive, counted from the end of its headers. The ten-second limit below still applies to each
pause; this one stops a client that sends a byte every few seconds. Server work after the
body is in is not counted. The default is a first value, not a measured one: set it from real
request sizes and durations.

Two limits are fixed rather than set, because a limit that has to be found and set is one
most deployments do not have:

- At most 512 connections at once. One more is closed as soon as it is accepted, and a
  warning says so. A deployment behind a proxy holds far fewer: the proxy pools them. If
  accepting a connection itself fails (descriptor exhaustion), the server waits 50 ms,
  doubling to one second while it keeps failing, and logs the first failure and then one
  in twenty (#298).
- Ten seconds to make progress. A connection that has made no request ten seconds after
  it opened is closed, whatever it sent: nothing, a few bytes of the HTTP/2 preface, or an
  HTTP/2 preface with no stream. So is a request whose headers take longer than that to
  arrive (the slow-loris pattern), a request body that goes ten seconds without a byte, and
  a response the client goes ten seconds without reading. An HTTP/1 keep-alive connection
  idle for ten seconds between requests is closed the same way; the client opens
  another. An HTTP/2 connection is pinged after twenty seconds of quiet and closed if the
  ping goes unanswered for ten more. A request body also has the total deadline above: one
  that keeps sending just inside the ten seconds is cut off when the deadline runs out, not
  when the body ends (#297). A tool call that runs for minutes is unaffected: none of these
  waits on the client while the server works (SEC-17, M10 review).

**What the limits do not stop.** A client that does make progress (a request every few
seconds on each of its connections, or HTTP/2 connections whose streams it keeps open) can
still hold all 512, and the probes share them: an orchestrator's health check is refused
while they are full. Without a token it takes the probes, which are open by design. A
deployment reachable from the internet needs a proxy in front that limits connections per
client; this server cannot tell clients apart behind one.

### Endpoints

| Path | Auth | Purpose |
|---|---|---|
| `POST/GET/DELETE /mcp` | required | The MCP endpoint |
| `GET /.well-known/oauth-protected-resource`, and the same followed by the path of `TN_MCP_OAUTH_RESOURCE` | none | [OAuth mode](#oauth-mode) only: which authorization server issues tokens for this server. An `Origin` or a `Host` that is not allowed is refused, as on `/mcp`. In the default mode it is `404` |
| `GET /healthz` | none | Liveness |
| `GET /readyz` | none for the status | Readiness. The full report (version, auth mode, portal, call, upstream-request and cache detail) goes only to a caller that may use `/mcp` (a valid token), or to anyone with `TN_MCP_READYZ_DETAIL=1`; everyone else gets `{"status": …}` alone, because the version says which advisories apply |

Probes are unauthenticated and unthrottled on purpose: an orchestrator does not carry a
bearer token, and a rate-limited liveness probe eventually restarts a healthy process under
load. Neither body reveals more than `list_portals` already returns to any caller.

**Readiness does not depend on the portals.** `/readyz` reports `ok` as long as the process
can serve MCP, even with every ministry unreachable. If readiness depended on portal
availability, a rolling deploy during an outage would bring up a pod that never becomes
ready while the old pod is drained anyway, and a partial outage would become a total one. It
would also contradict the design: these servers keep answering so that a model or an
operator can ask why data is missing. Availability is in the response body, where a
dashboard can alert on it and a load balancer does not act on it.

#### What the readiness body reports

The body is read when the probe asks, not at startup. The portals are checked in the
background once the server is listening, so a probe in the first seconds shows them without
a `checked_at`. A portal that is down is checked again every five minutes, and `/readyz`
shows it available again once it answers.

The body carries the process-wide counters from
[`OBSERVABILITY.md`](OBSERVABILITY.md#metrics), as they stand when the probe asks:

- `calls`, by outcome.
- `upstream`: `retries` and `failures`.
- `cache`: `hits`, `misses`, `stale_served` and `incomplete_refreshes`.
- `parsing`: `slots_held` and `abandoned`, the two parsing slots and those held by a parse
  whose caller was answered at the deadline.
- `sessions`: `open` now, and since the start `opened`, `refused_full` (an `initialize` past
  `TN_MCP_SESSION_MAX`), `ended_idle`, `ended_unanswered_pings` and `refused_credential` (a session named with another
  token than the one that opened it).

`upstream.failures` counts requests a portal did not serve: unreachable, server errors or
rate limiting past the retries, a refused certificate. It does not count a 404 for an id a
model guessed, which is the portal answering. A rising count with every portal reported
available means a portal is failing calls between its checks. A portal with three requests
in a row that got no answer, and no answer between them, is marked unavailable for that
reason and checked again five minutes later. `upstream.retries` counts retries, not
requests: one answered on its fourth attempt adds three.

The body also carries `auth_failures`, the requests refused for their credential,
`auth_refusals`, the same requests by reason
([the reasons](OBSERVABILITY.md#security-events-of-the-remote-edge)), and `rate_limited`, the requests refused with `429`, and `origin_refused`, the requests refused
with `403` for their `Origin`. `oauth_key_refresh_failures` counts the fetches of the issuer's
keys that failed, in OAuth mode. All of them count from the start of the process and are in the
metrics snapshot too. `auth` is `bearer`, or `oauth` in OAuth mode.

Refused requests are logged with the peer address, as `peer=<ip>` on the `auth_refused` (a
`401`, `400` or `403`), `rate_limited` (a `429`), `session_refused` (a `503` or a `404`) and
`origin_refused` (a `403`) events. The `rate_limited` and `session_refused` lines also name
the token label. To
keep a flood from writing a line per request, the first ten refusals of one kind from one
peer in a minute are logged (the events are listed in [`OBSERVABILITY.md`](OBSERVABILITY.md))
and after that one in a hundred is, each line saying how many were left out
(`lines_left_out`); the counters still count every refusal.

Nobody is blocked for failing authentication. Behind a reverse proxy the peer address is the
proxy's, and refusing it would lock out every client behind it. Find a prober in the log,
then block its address at the proxy or the firewall.

### Sessions for clients of earlier revisions

A client of `2025-11-25` or an earlier revision works in a session. Nothing has to be set for
it: `initialize` opens one, its answer names it in `Mcp-Session-Id`, and the client sends that
header on every later request. A `2026-07-28` client has no session, and nothing here applies to
it. [ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md) holds
the reasons.

| A request at an earlier revision | Answer |
|---|---|
| `initialize` | A session, or `503` with `Retry-After` when `TN_MCP_SESSION_MAX` are open |
| any other, without `Mcp-Session-Id` | `400` |
| any, naming a session that is unknown, has ended or was opened with another token | `404`; the client starts again with `initialize` |
| `DELETE` | `202`, and the session is over |
| `GET` | The session's event stream. With `Last-Event-ID`, the rest of a stream that was cut |

What a session gives the client:

- `notifications/cancelled` stops the call it names. The reason is in the log.
- A lost connection does not stop a call. It runs to its end, or to the ten-minute deadline,
  and the client can fetch the answer with a `GET` that carries `Last-Event-ID`, up to a minute
  after the call has ended.

A session ends when nothing has used it for `TN_MCP_SESSION_IDLE_SECS`. A call that is running
and a client connected to the stream both count as use. A session also ends when its client
leaves [three pings in a row](#pings-in-a-session) unanswered. Shutdown ends every session.

An event id names one event of a session. The stream that answers `initialize` has one event
with an id, `initialize`. A `GET` that carries it as `Last-Event-ID` gets an empty stream that
ends at once, since nothing follows that answer. The streams opened by a `GET` without
`Last-Event-ID` start with the ids `get-1`, `get-2` and so on. A `GET` that carries one of these
gets what the session has kept for that stream, from the start; one the session never gave gets
an empty stream.

The stream a `GET` opens carries no response and no progress of a call. If a call is cancelled
just as it ends, its late answer is dropped. If the session ends while the stream is being
opened, the answer is `404`.

**Behind a load balancer**, a session lives in the process that opened it. Route each client to
one instance, for example by hashing the `Authorization` header, or set
`TN_MCP_LEGACY_SESSIONS=0` on every instance. With sessions off, a client of an earlier revision
is served as a `2026-07-28` client is: each request stands alone, a `notifications/cancelled` is
accepted and ignored, and closing the connection stops the call.

**A proxy must not buffer the answers.** In a session they are event streams. nginx needs
`proxy_buffering off` for `/mcp`.

**Memory.** `tn-opendata-mcp` held 15.7 MB with no session and 36.9 MB with 256 idle ones, about
83 kB a session (resident memory of the static x86-64 release build, 2026-12-22, median of three
runs, after the same 256 clients had connected). The answer of a call is kept for a minute after
the call ends, so sessions in use hold more.

A session belongs to the token that opened it, by the token's label. Give each token a label
(see [Token rotation and compromise](#token-rotation-and-compromise)): a token without one is
known by its place in the list. When the list changes, a token that moves loses its sessions,
and the token that takes its place could use them if it knew their ids.

#### Pings in a session

A client that holds its session's event stream open (its `GET`) is sent a `ping` on it. The first
comes `TN_MCP_PING_INTERVAL_SECS` after the stream opened, and the next as long after the last was
answered or given up. A ping waits for its answer for 30 seconds, or for one interval when that is
shorter, and no other is sent meanwhile. When a ping is given up, `notifications/cancelled` with its
id and the reason `request timeout` follows on the same stream. Neither has an event id, so neither
is sent again on a stream that is opened later. A client without an open stream gets none, and neither
does a `2026-07-28` client.

After three unanswered pings in a row the server takes the client for gone and ends the session: its
streams close, and a later request that names the session gets `404`. A call that is running loses
its answer and is stopped five seconds later. With the default interval that is four and a half minutes after the stream opened or the
client last answered. `TN_MCP_PING_MISSES` sets the number, and `0` keeps the session however many
are missed. An answer in time starts the count again, an error included. An answer that comes after
the ping was given up gets `202` and is ignored. Another request from the client does not start the
count again.

The first unanswered ping in a row logs a warning with the token's label, and the next answer logs
that the client is back. Another warning says that the session is ended. In `/readyz`,
`sessions.pings_unanswered` counts the pings and `sessions.ended_unanswered_pings` the sessions
ended for them. A ping whose stream closed before the answer came is not counted, and not cancelled.

The answer is a `POST` like any other: it gets `202`, counts against the rate limit and has its
`request` line in the log. With `0` there is no ping, and the stream still carries a comment line
every 15 seconds, so nothing between server and client takes it for dead.

### The token file is checked

`TN_MCP_TOKEN_FILE` is held to the same checks when it is read at start and each time it is
read again. It is refused when it is not a regular file, is over 64 KiB, can be written by
its group or by other users (whoever can add a line can mint a token), or belongs to a user
who is neither the one running the server nor root. At start the server does not start; on a
reload the previous tokens stay in force and one warning gives the reason. It is used with a
warning when other users can read it, since container secrets are often mounted `0444`;
`chmod 600` it where you can. Ownership is checked where `/proc` names the process's user
(Linux); on other systems the writable and size checks still apply, and none of them apply
where there are no Unix permissions.

### Token rotation and compromise

`TN_MCP_TOKEN` and `TN_MCP_TOKEN_FILE` take a list, so no client is refused during a
rotation. Each token has a label, the name the logs use instead of the token. In a token file
a line is `label=token`; a line with no label is called `token-N`, N being its position in
the list from one. A label is 1 to 32 characters of letters, digits, `-`, `_` and `.`, and no
two tokens share one. The file may hold the tokens one per line or comma-separated. Blank
lines, lines starting with `#` and a leading byte-order mark are skipped:

```text
# who holds which token (a comment is a whole line)
alice=<64 hex characters from openssl rand -hex 32>
ci-bot=<another one>
```

#### How the server re-reads the file

The server looks at the token file every five seconds. When its modification time or size
has changed, it reads the file again, checks every token by the rules it applied at start,
and swaps the whole set in. A token removed from the file is refused with `401` from the next
request after that, so within about five seconds of saving and always inside 30. No restart
is needed and no connection is dropped. The log shows `token file reloaded` with the token
count and the labels now accepted. Tokens given in `TN_MCP_TOKEN` are read once: changing one
needs a restart.

A file that cannot be used changes nothing. If it is unreadable, empty, holds only comments,
or holds a weak, repeated or duplicate-labelled token, the previous set stays in force and
one `token file not reloaded` warning gives the reason (never a token). Fix the file and save
it again.

#### Rotating a token

1. Add the new token beside the old one and save the file. Both work from now on.
2. Move clients to the new token.
3. Remove the old line and save. The old token is refused within seconds.

#### When a token leaks

1. Find the holder from the label. Every request that passed authentication is a `request`
   event with `token=<label>` at `info` ([`OBSERVABILITY.md`](OBSERVABILITY.md#security-events-of-the-remote-edge)),
   if you kept the logs, and a reload logs the labels that remain. The full procedure is in
   [`incident-response.md`](../06-runbooks/incident-response.md#token-compromise).
2. Delete that line from the file and save it.
3. Check the log for `token file reloaded` listing the labels without it, or send one
   request with the old token and expect `401`.
4. Issue the holder a new token under a new line, as in the rotation above.

A removed token can still be used for the few seconds until the next look. Only the file is
watched: with `TN_MCP_TOKEN` the same steps need a restart.

### OAuth mode

In OAuth mode the server accepts access tokens that an authorization server you choose issued
for it, and no static token. Use it for clients whose only authenticated option is OAuth. The
server is a resource server as OAuth 2.1 defines it: it checks tokens and issues none.
[ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md) records why
there are two modes.

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_ALLOWED_HOSTS=tn-mcp.example.org
export TN_MCP_OAUTH_ISSUER=https://login.example.org
export TN_MCP_OAUTH_RESOURCE=https://tn-mcp.example.org/mcp
```

`TN_MCP_OAUTH_ISSUER` and `TN_MCP_OAUTH_RESOURCE` turn the mode on together. The server refuses
to start, naming the settings, when:

- one OAuth setting is present without another it needs;
- a static token is configured too;
- the issuer, the resource or the key address is not an `https` URL (`http` is allowed for a
  loopback host only), holds a user name or a fragment, or, for the issuer, a query;
- the path of the resource ends in more than one slash;
- `TN_MCP_OAUTH_SCOPES` holds `offline_access`, in any letter case: a server asks for the scopes of its operations,
  and the client decides whether to ask for a refresh token;
- `TN_MCP_OAUTH_SCOPE_IMPLIES` holds more than 64 pairs, a pair that is not two scopes with one
  `>` between them, or one that names the same scope twice;
- `TN_MCP_BIND` is not a loopback address and `TN_MCP_TLS_AT_PROXY=1` is not set
  ([below](#tls-in-front-of-oauth-mode));
- the issuer's keys cannot be fetched, or none of them can check a token.

#### TLS in front of OAuth mode

An access token must not cross a network unencrypted, and this server speaks plain HTTP. There
are two ways to run it:

- **The proxy is on the same host.** Leave `TN_MCP_BIND` at a loopback address, as the example
  above does. Nothing else is needed.
- **The proxy reaches the server over a network**, such as a container network. The listener is
  then not loopback, and the server starts only when you state that TLS is in front of it:

```sh
export TN_MCP_BIND=0.0.0.0:8080     # reachable by the proxy
export TN_MCP_TLS_AT_PROXY=1        # a proxy ends TLS, and the hop to here is private
```

The container image listens on `0.0.0.0:8080`, so OAuth mode needs the variable there. The
addresses that count as loopback are `127.0.0.0/8` and `::1`; `0.0.0.0` and `::` do not. The
server cannot check the statement. It logs it at start. Before you set it, make sure that nothing
but the proxy can reach the port.

#### What the authorization server must issue

- A signed JWT access token. The algorithms accepted are `RS256`, `RS384`, `RS512`, `PS256`,
  `PS384`, `PS512`, `ES256`, `ES384` and `EdDSA` with Ed25519. An RSA key has at least 2048 bits.
- `iss` equal to `TN_MCP_OAUTH_ISSUER`, character for character.
- `aud` equal to `TN_MCP_OAUTH_RESOURCE`, or a list that holds it. Both are compared in one
  canonical form: scheme and host in lower case, without the slash the path ends in. The port, the
  rest of the path and its case must match exactly. The metadata document publishes that form:
  `https://TN-MCP.example.org/mcp/` is published as `https://tn-mcp.example.org/mcp`. A client
  asks for it with the `resource` parameter of RFC 8707. Many authorization servers need the
  resource registered first.
- `exp`, always. `nbf` and `iat` are checked when present. The clocks may differ by 60 seconds.
- The scopes of `TN_MCP_OAUTH_SCOPES`, if set, or scopes that imply them, in `scope` (separated by
  spaces) or `scp` (a list or a string).
- At most 8 KiB for the whole token.
- Any `typ` header: it is not checked, because many authorization servers do not write
  `at+jwt`. The audience is what keeps out a token made for another server.
- Metadata at `/.well-known/oauth-authorization-server` (RFC 8414) or
  `/.well-known/openid-configuration`, which names the same issuer and a `jwks_uri`. Set
  `TN_MCP_OAUTH_JWKS_URL` for a server that publishes neither.

Registering clients, signing people in and withdrawing a grant are the authorization server's
work. A token it withdraws is accepted here until it expires, so give tokens a short life.

Not supported: opaque tokens and token introspection, tokens bound to a client's key (DPoP or
mutual TLS), and more than one issuer.

#### Scopes that imply others

By default a token must hold each required scope by its own name. If your authorization server
has a broader scope that includes a narrower one, say so:

```sh
export TN_MCP_OAUTH_SCOPES=mcp:read
export TN_MCP_OAUTH_SCOPE_IMPLIES="mcp:admin>mcp:write mcp:write>mcp:read"
```

A token with only `mcp:admin` is then enough: a pair also counts through other pairs. Quote the
value, because `>` redirects output in a shell. A scope whose own name holds `>` cannot be in a
pair. The challenge and the metadata document name the required scopes only.

#### How a request is answered

A client sends `Authorization: Bearer <access token>`. A token in the query string is not read.
Every refusal carries `WWW-Authenticate: Bearer` with `resource_metadata`, the address of the
document that names the authorization server, and with `scope` when scopes are required.

| The request | Status | `error` in the challenge |
|---|---|---|
| No `Authorization` header, or one of another scheme, such as `Basic` | `401` | none |
| A `Bearer` header without exactly one well-formed token, or an `Authorization` header sent twice | `400` | `invalid_request` |
| A token that is expired, not yet valid, from another issuer, for another audience, badly signed, signed with an unknown key, or malformed | `401` | `invalid_token`, with an `error_description` that names which |
| A valid token without a required scope or one that implies it | `403` | `insufficient_scope` |

The default mode answers the first three the same way, with `realm="mcp"` in place of
`resource_metadata` and with no description.

#### The issuer's keys

The server fetches the issuer's public keys at start and every ten minutes. A token that names a
key the server does not hold causes one more fetch, at most once a minute, so a key rotation needs
no restart. When a fetch fails, the last good keys stay in force, an `oauth_keys_not_refreshed`
warning is written and `oauth_key_refresh_failures` rises. A key the issuer removes is refused
after the next successful fetch.

Each fetch is a `GET` without a credential, limited to 10 seconds and 256 KiB. It goes to the host
you configured, or to the one that host's metadata or an `https` redirect names, and uses the
proxy variables of the environment ([Environment](#environment)). It is the only request the server makes to
a host that is not a portal. No tool and no caller can direct it.

#### Callers, logs and limits

A caller is known by a label, `oauth-` and 24 hexadecimal characters: a hash of the token's `iss`,
`sub` and `client_id` (or `azp`). The label is where a token label would be, in the `request` and
`rate_limited` events. Each caller has its own rate bucket, and the ceiling for all callers
together is sized for four. No log line holds a token or the value of a claim.

### Behind a proxy

Terminate TLS at a reverse proxy or ingress. This server does not terminate TLS: deployments
of this shape already have a proxy that renews certificates and knows the real client
address, and a second certificate story would be one more thing to let expire. The project
already tracks one pinned certificate.

A bearer token of either kind can be read by whoever sees the hop between the proxy and this
server, so keep that hop on the same host or on a private network. In
[OAuth mode](#tls-in-front-of-oauth-mode) the server refuses to listen beyond loopback until you
state with `TN_MCP_TLS_AT_PROXY=1` that this is so. With static tokens it starts, and logs a
warning that it is bound beyond loopback.

For the same reason the rate limit is never keyed by the peer address. Behind a proxy every
request appears to come from the proxy, and trusting `X-Forwarded-For` without knowing the
hop count is a spoofing vector. Limits per client address belong at the layer that knows who
the client is.

Have the proxy pass the client's `Host` through, and list only the public name in
`TN_MCP_ALLOWED_HOSTS`. Some proxies rewrite `Host` to the upstream address unless told
otherwise: nginx needs `proxy_set_header Host $host;` and Apache needs `ProxyPreserveHost On`.
A server that receives a loopback `Host` for every request cannot tell a public request from a
local one. The Host allowlist then checks the proxy's upstream address and nothing else, and
the [own-address rule for origins](#browser-origins) compares against that address too. With
`Host` passed through and only the public name listed, a loopback `Host` is refused and that
rule is off.

#### Rate limits

The key is the token label (see [Token rotation and compromise](#token-rotation-and-compromise)).

- Every token has its own bucket of `TN_MCP_RPS` requests a second with a burst of
  `TN_MCP_BURST`. A holder that spends its bucket gets `429` with `Retry-After`; the other
  tokens are untouched.
- Behind the per-token buckets is one bucket for the whole server, the same rate and burst
  times the number of tokens, so it is the ceiling for every holder together. With one
  token the two are the same size.
- At most 1024 callers' buckets are kept. At that number the ones quiet long enough to be full
  again are dropped; if none is, a new caller shares one bucket with others. A reload that
  removes a token drops its bucket.
- Every authenticated request is charged, `initialize` and `tools/list` included. Telling a
  tool call from the rest would mean reading the request body at the edge, which version 1
  does not do. The per-host limits in the HTTP client are what protect a portal.
- The `rate limited` log line names the token (`token=<label>`), which bucket was empty
  (`bucket=caller` or `server`) and how many times that token has been refused.

The rate limit tracks what the portals can absorb, not what this process could serve. The
HTTP client holds each portal host to 5 requests a second, except `catalog.data.gov.tn` at 10
and `dataportal.ins.tn` at 2. The publishers' own sites, such as
`www.finances.gov.tn`, which are not portals, get 1 a second. The evidence for each rate is in
[`ENDPOINT-REFERENCE.md`](ENDPOINT-REFERENCE.md#which-tool-calls-which-endpoint).
Unthrottled probing has taken the INS portal down once during this project.

### Connecting a hosted client

A client that runs somewhere else (a connector configured in a web interface rather than a
binary on your laptop) needs four things to line up. Three of them fail loudly. The fourth,
`TN_MCP_ALLOWED_HOSTS`, costs an afternoon.

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_BIND=0.0.0.0:8080                  # reachable by the proxy
export TN_MCP_ALLOWED_HOSTS=tn-mcp.example.org   # the name clients use
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

Terminate TLS at a proxy in front, forward to `TN_MCP_BIND`, and give the client
`https://tn-mcp.example.org/mcp` and the token. A worked file is in
[`examples/hosted/`](../../examples/hosted/).

Set `TN_MCP_ALLOWED_HOSTS` first. It defaults to loopback because a default that accepted any
`Host` would be a DNS-rebinding hole in every local install. A hosted deployment that does
not set it refuses every request that arrives with the public name in `Host`, and the refusal
says nothing about hostnames: `/readyz`
still answers, the process looks healthy, the logs are quiet, and the failure reads like a
routing problem.

| Forgotten | What you see | Fix |
|---|---|---|
| `TN_MCP_ALLOWED_HOSTS` | Every `/mcp` request refused; `/healthz` and `/readyz` fine; nothing in the log names the cause | Add the hostname clients send, with the port if they send one |
| `TN_MCP_BIND` left at loopback | Proxy cannot connect at all: connection refused, not a status | Bind to the interface the proxy reaches |
| `TN_MCP_TRANSPORT` | No port open; the process serves stdio and waits | Set it to `http`; an unrecognised value falls back to stdio, with a warning naming the variable (surrounding spaces are ignored) |
| The token, client side | `401` with `WWW-Authenticate: Bearer`; `400` if the header holds no token after `Bearer` | Configure the credential in the client |
| TLS | The client refuses a plaintext URL before it sends anything | Terminate at the proxy; this server does not |
| `TN_MCP_TLS_AT_PROXY`, in OAuth mode | The server does not start: `OAuth mode does not listen on 0.0.0.0:8080 as it stands` | Set it to `1` once the TLS proxy is in front ([TLS in front of OAuth mode](#tls-in-front-of-oauth-mode)) |

Two kinds of client cannot connect at all:

- A client that sends no credential. Public mode was removed. A client that requires OAuth
  connects to a server in [OAuth mode](#oauth-mode), and to no other.
- A client that speaks only HTTP+SSE. That transport is deprecated in the current
  specification and excluded on purpose. See
  [`COMPATIBILITY.md` § Clients](../01-program/COMPATIBILITY.md#clients).

Before you hand over the URL, run `curl https://<host>/readyz`. It is unauthenticated and
reports the version, uptime, portal availability and whether the server is asking for a
credential. If that answers and `/mcp` still does not, look at the `Host` allowlist first.

### Shutdown

`SIGTERM` and `SIGINT` both start a graceful drain: the listener stops accepting and
in-flight requests get `TN_MCP_DRAIN_SECONDS` to finish. A call that is running when the
signal arrives is answered, not aborted. A session's own event stream is closed at once, so it
does not hold the drain, and every session is ended after it. Whatever is still running when the time is up is cut
off, and the metrics snapshot is logged on the way out.

### Not supported yet

**Multi-tenancy.** Do not host several tenants in one process. `state-and-cache-policy.md`
requires one cache volume per server with a single owner, so two tenants would share a cache
with no isolation between them. Shared hosting needs a design pass first, and one cache
volume per replica, never a shared directory, which would break the single-owner refresh
rule.

### Admission limits

Beyond the request rate over HTTP, three limits bound what a process accepts at once (#161),
and over stdio a fourth bounds how many tool calls it answers a second (#530). They are
first measured guesses, not tuned values; set them after measuring your own host.

- Calls in flight: `TN_MCP_MAX_IN_FLIGHT` (32) in all, `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` (16)
  for one portal. The excess is refused before the tool runs, with a retryable
  `budget_exceeded` error whose message says which limit was reached. No class of call has
  priority over another (ADR-0012).
- Files held: `TN_MCP_MAX_FILES_HELD` (4). A place is taken before the download starts, so
  ten callers cannot hold ten files while two are parsed.
- The wait for a portal's rate limit is cut at 20 s: a request still queued then fails with
  a retryable `budget_exceeded` error, without being sent and without counting against the
  portal.
- Calls a second, over stdio only: a token bucket of `TN_MCP_STDIO_CALL_BURST` (100) calls
  that fills again at `TN_MCP_STDIO_CALL_RPS` (50) a second. Only tool calls are charged:
  `initialize`, `ping` and `tools/list` are not, and nor is a call refused before admission,
  for an unknown tool name, an unknown argument or a value over a declared limit. A call over the rate is refused with a retryable
  `budget_exceeded` that says how long to wait, and is counted as a call outcome, not in
  `tool_calls_refused_busy`. Both settings are read once, at the first tool call.

The metrics snapshot reports `tool_calls_in_flight`, `tool_calls_refused_busy`,
`download_bytes_held` and `download_bytes_peak` ([`OBSERVABILITY.md`](OBSERVABILITY.md)). A
value that is not a positive whole number is ignored, with a warning, and the default is
used.

## The parse worker

The CKAN binaries read a legacy XLS file or a PDF in a child process: the same executable
started with the hidden argument `--tn-parse-worker`. While such a file is read, the process
list shows a second, short-lived process with that name, for typically well under a second.
It holds up to 512 MiB and is killed at 28 seconds or past that memory, and the tool call
then fails with `budget_exceeded` while the server keeps serving.

Nothing needs configuring. The executable must stay in place while the server runs:
replacing the file under a running server (an upgrade without a restart) makes the next
legacy XLS or PDF read fail with an internal error until the server is restarted. Details and
the measurements: [`parser-worker.md`](../05-architecture/parser-worker.md).

## Packaging notes

- The native binary is the primary artifact. A release ships a Linux x86_64 archive, and a
  Linux ARM archive when `cargo-zigbuild` and a zig compiler were on the build machine; macOS and
  Windows build from source
  ([RELEASE.md](RELEASE.md#what-a-release-produces)).
- From 0.13.0 the servers are also packed as MCP Bundles, one file each that an assistant
  installs directly, for Linux x86_64 only ([BUNDLES.md](BUNDLES.md)).
- The OCI image is optional and mainly useful for remote servers. The `Dockerfile` copies a
  directory `oci/<arch>/` of unpacked musl binaries, which the release workflow's `image`
  job lays out. No release so far has published an image.
- The image is `FROM scratch` plus one file of trust anchors: Mozilla's roots as packaged by
  the pinned Alpine `ca-certificates`, at `/etc/ssl/certs/ca-certificates.crt`
  (`SSL_CERT_FILE` points at it). That is all the portal clients trust through the platform
  verifier; the TunTrust profile keeps its own single anchor. The bundle is refreshed by
  publishing a new image, never at run time. Mount your own bundle over that path to trust a
  corporate proxy's root.
- Verify a download with `sha256sum -c --ignore-missing SHA256SUMS`
  (`shasum -a 256 -c --ignore-missing SHA256SUMS` on macOS). Build-provenance attestations
  exist only for a release built by the workflow route; no release so far has any
  ([RELEASE.md](RELEASE.md#verifying-a-download)).
