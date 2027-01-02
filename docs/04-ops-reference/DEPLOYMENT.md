# Deployment Guide

How to install one of the programs and run it: on one computer over stdio, or as a shared
service over HTTP. A desktop user needs only [Local stdio](#local-stdio), which takes no
configuration. Everything under [Remote mode](#remote-mode) is for an operator.

To put a server online step by step, with Docker, at a cloud provider, in Kubernetes or at home,
follow one of the [hosting guides](hosting/README.md). This page is the reference they build on:
it says what each setting does, and why.

![A deployment diagram. On your computer the assistant starts the program and speaks to it over stdin and stdout. As a shared service the program listens on port 8080 behind a reverse proxy that ends TLS on port 443, with its token file and its cache on the same host. Both ways the program reads the portals over the internet.](../assets/diagrams/deployment-two-ways.svg)

## Contents

- [Deployment modes](#deployment-modes)
- [Install flow](#install-flow)
- [Environment](#environment)
- [From outside Tunisia](#from-outside-tunisia)
- [Remote mode](#remote-mode)
- [The parse worker](#the-parse-worker)
- [Packaging notes](#packaging-notes)

## Deployment modes

| You want | Transport | Start |
|---|---|---|
| A program for yourself: Claude Desktop, Cursor, a command line | stdio | nothing to set |
| One server for a team, or a hosted connector | Streamable HTTP | `TN_MCP_TRANSPORT=http` and [the required settings](#required) |
| One local process that keeps the cache for several windows | Streamable HTTP on loopback | the same |
| HTTP+SSE | not offered: the specification deprecates it | |

### Local stdio

The client starts the program and speaks JSON-RPC over its stdin and stdout.

```json
{
  "mcpServers": {
    "tn-opendata": { "command": "/usr/local/bin/tn-opendata-mcp" }
  }
}
```

Diagnostics go to stderr, always, because stdout carries the protocol.

### Remote Streamable HTTP

Several clients use one server. [Remote mode](#remote-mode) lists what it needs.

### Optional local daemon

Two processes must not share a cache directory (`state-and-cache-policy.md`). A local process
that several windows use is the way to share one.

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
| `TN_RELAY_URL` | unset | The address of a relay in Tunisia, asked when a Tunisian site does not answer. Starts with `https://`, or with `http://` for a tunnel that ends on this machine. See [From outside Tunisia](#from-outside-tunisia), as for the next two |
| `TN_RELAY_TOKEN` | unset | The token the relay's operator gave you. Needed with `TN_RELAY_URL`, here or in the file of the next one |
| `TN_RELAY_TOKEN_FILE` | unset | A file whose first line is that token, which keeps it out of the environment |
| `TN_MCP_TRANSPORT` | `stdio` | `http` selects remote mode |
| `TN_MCP_STDIO` | `auto` | stdio mode only. `blocking` reads and writes the standard streams with the plain blocking handles, as every version before 1.2.0 did. See [Standard streams](#standard-streams) |
| `TN_MCP_STDIO_EOF_GRACE_SECS` | `10` | stdio mode only: how many seconds a program may go on after its input ends, to finish answers it owes. `0` to `660`; `0` stops at once. Any other value is refused at start. See [When the input ends](#when-the-input-ends) |
| `TN_MCP_PING_INTERVAL_SECS` | `60` | In stdio mode: seconds between the pings sent to a client that used the `initialize` handshake. In HTTP mode the same setting paces the pings of a session ([Pings in a session](#pings-in-a-session)). `0` to `86400`; `0` sends none. Any other value is refused at start. See [Pings](#pings) |
| `TN_MCP_PING_MISSES` | `3` | In stdio mode: how many pings in a row may go unanswered before the program stops. In HTTP mode the same setting ends a session ([Pings in a session](#pings-in-a-session)). `0` to `100`; `0` never stops it for this reason. Any other value is refused at start. See [Pings](#pings) |

An unrecognised `TN_MCP_TRANSPORT` falls back to stdio, so that a typo costs a confusing
startup and never an open port. Surrounding spaces are ignored (`"http "` selects HTTP), and
a value that is neither `http` nor `stdio` logs a warning naming `TN_MCP_TRANSPORT`.

#### Standard streams

On Linux, a program reads and writes on its event loop when both streams are anonymous pipes or
both are connected Unix stream sockets. A message then needs no second thread
([measured](PERFORMANCE.md#the-standard-stream-change-in-120)). Shells and most launchers give
pipes; a client built on Node gives sockets.

| The streams are | What the program does |
|---|---|
| anonymous pipes | opens each pipe a second time, so nothing that a wrapper script shares is changed |
| connected Unix sockets | marks the socket non-blocking while it serves, and takes the mark off when its input ends. A program stopped by a signal, `SIGTERM` and `SIGINT` included, leaves the mark |
| a socket that standard error also writes to (`2>&1`) | uses the plain blocking handles |
| a pipe of another user, or a system without `/proc` | plain handles |
| a named pipe (`mkfifo`) | plain handles. Opened a second time, it would not show that its writer had already gone, and the program would wait for ever |
| a terminal, a file, a socket that listens or was never connected | plain handles |
| anything on macOS or Windows | plain handles |

| To | Set |
|---|---|
| use the plain handles whatever the streams are, if a client stops getting answers | `TN_MCP_STDIO=blocking`. A value that is neither `auto` nor `blocking` logs a warning and means `auto` |
| see what was chosen, and why | `RUST_LOG=debug`, line `standard streams`. The MCP library's own choice is on the line `stdio_pipes:`, shown only with `TN_LOG_UNTRUSTED=1` |

Every program answers `--version` and `--help` on standard output and exits 0, without serving
or reading the network.

A server reads two more things from the environment, in both modes:

| What | How it is used |
|---|---|
| `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY`, and their lower-case forms | The HTTP client follows them, and no setting turns that off. The proxy then resolves the portals' names, so the server's own check against private addresses does not run: the proxy must filter by address. The server logs one warning at start that names the variables ([`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md#proxy-environment-variables-bypass-the-address-check-287)) |
| The state folder, when `TN_DRIFT_BASELINE` is unset | `tunisia-open-data-mcp/drift-baseline.json` under `XDG_STATE_HOME`, else `LOCALAPPDATA`, else `$HOME/.local/state` |

#### When the input ends

| The program | Then |
|---|---|
| owes no answer | stops at once |
| owes answers | finishes the requests it has read, writes their answers and stops |
| is not done after ten seconds (`TN_MCP_STDIO_EOF_GRACE_SECS`) | stops with status 0. One line on standard error says how many answers were dropped |

An MCP client reads its answers before it ends the input, so this matters to a shell pipeline.
Raise the setting for a call that reads a large file. The maximum is a minute more than a tool
call may take.

#### Lines that are not messages

| The line | Answer |
|---|---|
| is not JSON | error `-32700`, "Parse error", without an `id` |
| is JSON but not a message | error `-32600`, "Invalid request", with the `id` when it is a string or a whole number of 64 bits |
| is empty | none |
| is longer than 16 MiB (16,777,216 bytes with its line end) | it is thrown away as it arrives, then answered once with `-32600` and a message that names the limit. No answer when the input ends inside it |

The session goes on in every case, and such a line before the handshake does not open one.

The `id` of a line that is too long is found only in its first 8 KiB, and only when it stands
complete at the top level of the JSON object, once, as a string or a whole number of 64 bits
without fraction or exponent. A client that writes `id` before `params` gets it back.

#### Pings

A client that opened its session with `initialize` is sent pings. A client of revision
`2026-07-28` is not: that revision has none.

| Moment | What the program does |
|---|---|
| 60 seconds after `notifications/initialized`, then every 60 seconds | sends a `ping` (`TN_MCP_PING_INTERVAL_SECS`) |
| 30 seconds without an answer, or one interval when that is shorter | gives the ping up: sends `notifications/cancelled` with its id and the reason `request timeout`. The next ping is not sent before |
| first ping missed | logs a warning; the next answer logs that the client is back |
| three missed in a row (`TN_MCP_PING_MISSES`), about three and a half minutes after the last answer | takes the connection for failed. It reads no further, gives calls up to five seconds, and exits with status 0 within about six |

An answer in time starts the count again, even if it is an error. An answer that comes too late
is ignored. A request from the client does not start the count again, because it does not show
that the client reads. `0` for `TN_MCP_PING_MISSES` never stops the program.

The line on standard error names both settings, and another says how many answers were dropped.
The line `stopped` gives the total in `unanswered_pings`. `TN_MCP_STDIO_EOF_GRACE_SECS` does not
apply here.

A script that takes every line it reads for an answer must set `TN_MCP_PING_INTERVAL_SECS=0`, or
skip the lines that carry a `method`.

### Plaintext portals

Two portals serve no HTTPS: openculture and INS.

| `TN_REFUSE_PLAINTEXT` | Over stdio | In remote mode |
|---|---|---|
| unset or empty | both are read over HTTP, and every affected result says so | refused |
| `1` | refused | refused |
| `0` | read over HTTP | read over HTTP, with a warning at start |
| anything else, such as `false` | read over HTTP | refused, with a warning that names the value |

`list_portals` shows a refused portal with `reachability` `refused`. Set `0` in remote mode only
when you trust the network between this server and those portals with the words of a question.

### Refreshing the INS catalogue

| Question | Answer |
|---|---|
| Why is `TN_INS_CACHE_DIR` not set by default? | A program started by a desktop client should not leave files uninvited. And the cache has one owner: with a fixed path, a second copy could not use it |
| What if another process holds the cache? | The server logs a warning and runs from memory. It writes nothing, so nothing is damaged |
| How do I refresh it? | Delete the directory, or wait for the 24 hours to end |
| Why is there no tool for it? | A model would hold a lever over a portal that requests without a limit have taken down once |
| What if the portal does not answer and nothing is cached? | The server answers from the catalogue recorded on 2026-08-02 that ships inside it, and marks the answer as recorded ([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)) |

#### The cache directory is checked

A directory the server creates is made `0700`. One that exists is checked when it is opened
(ADR-0009, decision 6):

| Found | Result | Do |
|---|---|---|
| The directory belongs to another user, or its group or others can write to it | refused: the log says `cannot use the disk cache; continuing in memory` | `chmod 700 "$TN_INS_CACHE_DIR"`, and let the server's user own it |
| Others can read the directory (`0755`) | used, with a warning | `chmod 700` |
| An entry is a link, is not a regular file, belongs to another user, can be written by others, or is over 64 MiB | that entry is skipped, with a warning, and not deleted | nothing: it costs one read of the portal |
| An entry says it was written later than its file | its age is counted from the older of the two times, so a forged time does not make old data fresh | |

On Windows only the type of a file and its size are checked, and access to the directory is
yours to set.

## From outside Tunisia

**The place of the program decides which sites answer it.** On 2027-01-01 a probe in Tunis got an answer from 90 of 98
Tunisian public sites that had given none abroad. Of eight main ones, none answered from France, Germany or the United States,
at home or in a data centre. On other days some of them do. The measurements are in
[`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md), and [`PORTAL-MATRIX.md`](PORTAL-MATRIX.md) has each site.

| You | What helps | What it needs |
|---|---|---|
| install a program on a computer abroad | a relay: the program uses it only for a site that is silent | somebody's machine in Tunisia with `tn-relay` ([`relay.md`](../06-runbooks/relay.md)), and the settings below |
| use an assistant that runs in a cloud, or give one address to a team | the programs themselves, served from Tunisia | [a machine there](#serve-the-programs-from-a-machine-in-tunisia) |
| have a proxy in Tunisia already | `HTTPS_PROXY` and `HTTP_PROXY` for the program | nothing else. Every request then goes through it, to sites abroad too, and the proxy has to filter addresses in place of the program |
| are in Tunisia | nothing | |

No relay is offered to the public today: who runs the machine is still to be decided
([ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md)).

### Use a relay

```json
{
  "mcpServers": {
    "tn-opendata": {
      "command": "/usr/local/bin/tn-opendata-mcp",
      "env": {
        "TN_RELAY_URL": "https://relay.example.org",
        "TN_RELAY_TOKEN_FILE": "/home/you/.config/tn-relay-token"
      }
    }
  }
}
```

![Flowchart of one request. The program asks the site directly. If the site answers, with any status, the answer is used and the route is direct. If it is silent and no relay is set for it, or the relay gets nothing either, the program looks for a dated copy. With a relay the relay asks the site, and its answer is used with the route relay, and for ten minutes the relay is then asked first. With a dated copy the answer comes from the copy, says its day and has the route copy. Without one the call fails and says that the site may be working inside Tunisia.](../assets/diagrams/route-to-a-site.svg)

| Question | Answer |
|---|---|
| How do I see which way an answer came? | `source.route` is `direct`, `relay` or `copy`. An answer from several requests has the least direct of them. An answer that asked no site has none. Without a relay only `copy` is written |
| What goes through the relay? | Requests for the Tunisian sites on its list that did not answer. Never a site abroad, and never more than the program would have asked the site itself |
| What does its operator learn? | The pages you read, as any proxy would. So take a relay only from someone you would let choose your data: the program checks the relay's certificate, and the relay checks the site's |
| What if the relay is down? | The program leaves it alone for a minute and goes on without it |
| How do I switch it off? | Remove `TN_RELAY_URL`. Then no program asks anyone but the publishers |
| What does a mistake in the settings do? | The program does not start, and says what is wrong. A token without an address is a mistake too |

A few files have a dated copy in the programs, for when neither way works: the schools, the hill lakes, the rainfall stations,
the cultural centres, the libraries, and the list of cubes of the statistics institute. An answer from one says "a copy of" and
the day.

### The settings of a relay

For the person who runs `tn-relay` ([`relay.md`](../06-runbooks/relay.md)):

| Variable | Default | Notes |
|---|---|---|
| `TN_RELAY_CONTACT` | *required* | Where a publisher can write to you: an https address or an e-mail address, without spaces, at most 200 characters. Every site is sent it |
| `TN_RELAY_TOKENS_FILE` | *required* | One line for each program that may ask, `name=token`. The rules are those of [the token file](#the-token-file-is-checked) |
| `TN_RELAY_LISTEN` | `127.0.0.1:8090` | Another address than loopback is refused, because the relay speaks plain HTTP, unless the next one is set |
| `TN_RELAY_TLS_AT_PROXY` | unset | `1` states that a proxy ends TLS in front, and that the hop between the two is private |
| `TN_RELAY_REQUESTS_PER_SECOND` | `2` | For each token, from 1 to 20, and fifteen seconds' worth at once |

These are fixed: two requests a second to one site, eight pages read at once, 64 connections, 32 MiB for a page.

### Serve the programs from a machine in Tunisia

It is [remote mode](#remote-mode) on a machine that the sites answer. Nothing else is different, and no relay is needed.

1. Check the machine first, with [step 1 of the relay's runbook](../06-runbooks/relay.md#1-check-that-the-machine-is-in-the-right-place).
2. Follow [`examples/hosted/`](../../examples/hosted/README.md) for one program.
3. For several, install the unit [`tn-mcp@.service`](../../examples/hosted/tn-mcp@.service) once. Each program gets a file of
   settings with a port of its own, and starts with its name:

   ```sh
   sudo install -m 600 examples/hosted/env.example /etc/tn-mcp/tn-ins-mcp.env    # TN_MCP_BIND=127.0.0.1:8081
   sudo install -m 600 examples/hosted/env.example /etc/tn-mcp/tn-geo-mcp.env    # TN_MCP_BIND=127.0.0.1:8082
   sudo systemctl enable --now tn-mcp@tn-ins-mcp tn-mcp@tn-geo-mcp
   ```

   Give each a name of its own at the proxy, such as `ins.example.org`: every program answers at `/mcp`.
4. Two portals serve no HTTPS, and remote mode refuses them unless you set [`TN_REFUSE_PLAINTEXT=0`](#plaintext-portals).
   From inside Tunisia their pages cross fewer networks, and the decision stays yours.
5. From abroad, run the [smoke tests](../06-runbooks/smoke-tests.md#from-abroad).

The same machine can run both, the programs and a relay. Nobody but the author has followed this recipe, and it has not been run
in Tunisia yet.

## Remote mode

Only the proxy may reach the server, and the server reaches only the sources and, in OAuth mode,
the authorization server:

![A network diagram with three zones. From the internet, assistants reach the proxy on port 443. In your network the proxy alone reaches the server on port 8080. The server goes out to the portals on port 443, to two portals on port 80, and in OAuth mode to the authorization server on port 443. Nothing else may reach port 8080.](../assets/diagrams/network-zones.svg)

Each request to `/mcp` passes these checks, in this order, before a tool runs:

![A client sends a request with a bearer token through your reverse proxy, which ends TLS. The server answers 403 to an Origin that is not allowed, then 401 without a valid token, then 429 when the token's rate limit is spent, then refuses a Host that is not allowed. A tool call that finds no room among the calls in flight is refused with a retryable budget_exceeded error. Otherwise the tool runs and reads a portal.](../assets/diagrams/remote-request-path.svg)

### Required

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

The server does not start without a token, or the settings of [OAuth mode](#oauth-mode). The
data is public, but the server stands in front of fragile ministry websites, and open it would
multiply traffic pointed at them.

| A start is refused with | Why |
|---|---|
| a token shorter than 32 characters | it can be guessed, and a server that looks protected is not checked again |
| a token that holds a placeholder (`replace-me`, `change-me`, `your-token` and similar) | it was copied from an example. The error does not print it |
| `TN_MCP_AUTH=public` or `TN_MCP_PUBLIC_ACK` | there is no public mode (ADR-0001, ADR-0007) |

`examples/hosted/env.example` ships with no token value, and a test keeps it so.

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

#### How a refused request is answered

Always with a JSON-RPC error:

| Refused for | Status | Code |
|---|---|---|
| a `Host` that is not allowed | `403` | |
| a method other than `POST`, `GET` and `DELETE`, or other than `POST` with sessions off | `405` | |
| a wrong `Accept`, a wrong `Content-Type` | `406`, `415` | |
| a body that is too large | `413` | |
| an `MCP-Protocol-Version` that differs from the one in the body, or that is not text | `400` | `-32020` |
| an `MCP-Protocol-Version` that is not served, when the body names the same or none | `400` | `-32022`, with the revisions served |

For a `POST` that passed the token check, the error carries the `id` of the request, so the
client knows which one was refused. The server reads the body for that, within the size and time
of any body. The error has no `id` member, and never a null one, when:

- the body is too large, too slow, not JSON, a notification or a response, or holds no usable `id`;
- the request is refused for its `Host` or its `Origin`, which happens without reading the body;
- the request is not a `POST`.

The server listens on loopback until you say otherwise. When you open it to a network, it logs a
warning.

#### Browser origins

| A request to `/mcp` with | Answer |
|---|---|
| no `Origin` (every client that is not a web page) | served as usual |
| an `Origin` on `TN_MCP_ALLOWED_ORIGINS` | served as usual |
| any other `Origin` | `403` before the token is checked, whatever the token. It costs no rate limit. The body is an error `-32600` without an `id`: `Forbidden: Origin header is not allowed`, or `Forbidden: Invalid Origin header` |
| more than one `Origin` | `403`, before the token |
| more than one `Host` | `400`, after the token |
| the server's own loopback address as `Origin` | served, by the rule below |

With no origin listed, every page on another site is refused. The probes do not check `Origin`.

**The server's own address.** A request whose `Host` is `localhost`, an address in `127.0.0.0/8`
or `[::1]` is served when its `Origin` is `http` with the same host and port. A port that is not
written is 80, in both. Some clients send their target as `Origin`, and that is not another
site. `Host` is still checked against `TN_MCP_ALLOWED_HOSTS`, so an attack by DNS rebinding,
which names the attacker's host in both headers, is refused. The rule is off for a request when:

| Sign | Why it turns the rule off |
|---|---|
| `Forwarded`, `X-Forwarded-For`, `X-Forwarded-Host`, `X-Forwarded-Proto` or `Via` is present | the request came through a proxy |
| `Sec-Fetch-Site` is not `same-origin` | the browser says the page is another site. A page cannot set it |
| another scheme than `http` | it is not this server's address |
| `TN_MCP_ALLOWED_HOSTS` names no loopback address. `localhost`, `127.0.0.1:8080` and `[::1]` count; `[127.0.0.1]` and `localhost:080` do not | you closed loopback |

Behind a proxy, [pass `Host` through](#behind-a-proxy). The reasons are in
[ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md).

**Writing the list.** An entry is `null`, or a scheme, host and port, or `:*` for any port:
`https://app.example.org:443`. The server does not start on any other entry. A listed origin is
not enough for a page on another site: the edge answers no CORS preflight, so that page needs a
proxy that does.

#### Time limits on a connection

| Limit | Value | What happens |
|---|---|---|
| A request body arrives whole | `TN_MCP_BODY_SECONDS`, 30 | counted from the end of its headers. The work that follows is not counted |
| A connection makes progress | 10 seconds, fixed | closed when it made no request, when its headers or its body pause that long, when the client stops reading the answer, or when it is idle between two requests. The client opens another |
| An HTTP/2 connection is alive | pinged after 20 quiet seconds | closed after 10 more without an answer |
| Connections at once | 512, fixed | one more is closed at once, and a warning says so |
| Accepting fails (no descriptors left) | waits 50 ms, doubling to one second | the first failure is logged, then one in twenty (#298) |

The 30 seconds are a first value, not a measured one: set it from your own requests. The fixed
limits are fixed because one that has to be found is one most servers would not have (#297,
SEC-17). A tool call that runs for minutes is not affected.

**What these limits do not stop.** A client that keeps making progress can hold all 512, and the
health probes share them. Without a token it can do so on the probes, which are open. A server
that the internet can reach needs a proxy that limits connections per client: behind one, this
server cannot tell clients apart.

### Endpoints

| Path | Credential | Purpose |
|---|---|---|
| `POST/GET/DELETE /mcp` | required | The MCP endpoint |
| `GET /.well-known/oauth-protected-resource`, and the same followed by the path of `TN_MCP_OAUTH_RESOURCE` | none | [OAuth mode](#oauth-mode) only: which authorization server issues tokens for this server. An `Origin` or a `Host` that is not allowed is refused, as on `/mcp`. In the default mode it is `404` |
| `GET /healthz` | none | The process lives |
| `GET /readyz` | none for the status | The process can serve. Without a token it says `{"status": …}` and nothing else, because the version tells which advisories apply. A caller with a valid token, or anyone when `TN_MCP_READYZ_DETAIL=1`, gets the full report |

The probes ask for no credential and have no rate limit: an orchestrator carries no token, and a
probe that is throttled ends up restarting a healthy process under load.

**`/readyz` does not depend on the portals.** It says `ok` while the process can serve, even with
every ministry unreachable. Otherwise an update during an outage would start a server that never
becomes ready and stop the old one, and a partial outage would become a total one. Whether a
portal answers is in the body, where a dashboard can watch it.

#### What the readiness body reports

The body is read when the probe asks. The portals are checked in the background once the server
listens, so in the first seconds they show no `checked_at`. A portal that is down is checked
again every five minutes.

| Part of the body | Holds |
|---|---|
| `calls` | tool calls, by outcome |
| `upstream` | `retries`, and `failures`: requests that a portal did not serve (unreachable, server errors or rate limits past the retries, a refused certificate). A `404` for an id that a model guessed does not count, because the portal answered |
| `cache` | `hits`, `misses`, `stale_served`, `incomplete_refreshes` |
| `parsing` | `slots_held` and `abandoned`: the two parsing slots, and those held by a file whose caller was answered at the deadline |
| `sessions` | `open` now, and since the start `opened`, `refused_full` (past `TN_MCP_SESSION_MAX`), `ended_idle`, `ended_unanswered_pings`, `refused_credential` (named with another token than the one that opened it) |
| `auth`, `auth_failures`, `auth_refusals` | `bearer` or `oauth`; the requests refused for their credential; the same by [reason](OBSERVABILITY.md#security-events-of-the-remote-edge) |
| `rate_limited`, `origin_refused` | requests answered `429`; requests answered `403` for their `Origin` |
| `oauth_key_refresh_failures` | fetches of the issuer's keys that failed |

Everything counts from the start of the process and is in the
[metrics snapshot](OBSERVABILITY.md#metrics) too.

| You see | It means |
|---|---|
| `upstream.failures` rises while every portal shows available | a portal fails calls between two checks. After three requests in a row without an answer it is marked unavailable and checked again five minutes later |
| `upstream.retries` is 3 | one request was answered at its fourth attempt, for example: it counts retries, not requests |

**Refused requests in the log.** Each line has the address of the peer, as `peer=<ip>`:

| Event | For |
|---|---|
| `auth_refused` | `401`, `400`, `403` |
| `rate_limited` | `429`, with the token's label |
| `session_refused` | `503` or `404`, with the token's label |
| `origin_refused` | `403` |

In one minute the first ten refusals of one kind from one peer are logged, then one in a hundred,
each line with the number left out (`lines_left_out`). The counters count them all
([`OBSERVABILITY.md`](OBSERVABILITY.md)).

Nobody is blocked for a wrong credential: behind a proxy the peer is the proxy, and refusing it
would lock out everyone. Find the address in the log and block it at the proxy or the firewall.

### Sessions for clients of earlier revisions

A client of `2025-11-25` or an earlier revision works in a session. Nothing has to be set for it.
A `2026-07-28` client has none, and nothing here applies to it
([reasons](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md)).

![A state machine. An initialize request opens a session when fewer than 256 are open, and is refused with 503 otherwise. An open session is idle or serving a call. It ends when the client deletes it, after 300 seconds without use, after three unanswered pings, or when the server stops. A request that names an ended session gets 404.](../assets/diagrams/adr-0022-session-life.svg)

| A request at an earlier revision | Answer |
|---|---|
| `initialize` | A session, named in `Mcp-Session-Id`, which the client sends on every later request. Or `503` with `Retry-After` when `TN_MCP_SESSION_MAX` are open |
| any other, without `Mcp-Session-Id` | `400` |
| any, naming a session that is unknown, has ended or was opened with another token | `404`; the client starts again with `initialize` |
| `DELETE` | `202`, and the session is over |
| `GET` | The session's event stream. With `Last-Event-ID`, the rest of a stream that was cut |

| In a session | What happens |
|---|---|
| `notifications/cancelled` arrives | the call it names stops. The reason is in the log |
| the connection is lost during a call | the call goes on, to its end or to ten minutes. A `GET` with `Last-Event-ID` fetches the answer up to a minute after that |
| nothing uses it for `TN_MCP_SESSION_IDLE_SECS` | it ends. A running call and an open stream are uses |
| [three pings in a row](#pings-in-a-session) go unanswered | it ends |
| the server stops | every session ends |

An event id names one event of a session:

| `Last-Event-ID` | What the `GET` gets |
|---|---|
| `initialize`, the one event of the answer to `initialize` | an empty stream that ends at once: nothing follows |
| `get-1`, `get-2`, …, the first events of the streams opened by a plain `GET` | what the session has kept for that stream, from the start |
| a `get-` number the session never gave | an empty stream |

The stream that a `GET` opens carries no response and no progress of a call. A late answer of a
call that was cancelled just as it ended is dropped. A session that ends while its stream is being
opened gives `404`.

| For the operator | |
|---|---|
| Several instances behind a load balancer | A session lives in the process that opened it. Send each client to one instance, for example by a hash of `Authorization`, or set `TN_MCP_LEGACY_SESSIONS=0` everywhere. With sessions off each request stands alone, `notifications/cancelled` is accepted and ignored, and closing the connection stops the call |
| A proxy in front | It must not buffer the answers, which are event streams. nginx needs `proxy_buffering off` for `/mcp` |
| Memory | `tn-opendata-mcp` held 15.7 MB with no session and 36.9 MB with 256 idle ones, about 83 kB each (resident memory of the static x86-64 release build, 2026-12-22, median of three runs, after the same 256 clients had connected). Answers are kept for a minute after a call, so sessions in use hold more |
| Tokens | A session belongs to the label of the token that opened it. Give every token a label ([Token rotation and compromise](#token-rotation-and-compromise)). A token without one is known by its place in the list: when the list changes it can lose its sessions, and the token that takes its place could use them if it knew their ids |

#### Pings in a session

A client that keeps its event stream open (its `GET`) is sent pings on it. A client without an
open stream gets none, and neither does a `2026-07-28` client.

![A sequence. Sixty seconds after the client opened its stream the server sends a ping. An answer within thirty seconds starts the count again. Without one the ping is cancelled. After three unanswered pings in a row the session ends and a later request gets 404.](../assets/diagrams/session-pings.svg)

| Point | Rule |
|---|---|
| When a ping is sent | `TN_MCP_PING_INTERVAL_SECS` (60) after the stream opened, then as long after the last one was answered or given up |
| How long it waits | 30 seconds, or one interval when that is shorter. No other is sent meanwhile |
| When it is given up | `notifications/cancelled` follows on the same stream, with its id and the reason `request timeout`. Neither has an event id, so neither is sent again on a later stream |
| After three in a row (`TN_MCP_PING_MISSES`; `0` never) | the session ends: streams close, later requests get `404`, and a running call is stopped five seconds later. With the defaults that is four and a half minutes after the stream opened or the client last answered |
| An answer in time, an error included | starts the count again. It gets `202`, counts against the rate limit and has its `request` line in the log |
| An answer that comes too late | gets `202` and is ignored |
| Another request from the client | does not start the count again |
| A stream that closes before the answer comes | the ping is neither counted nor cancelled |

The log says when the first ping is missed, with the token's label, when the client is back, and
when the session ends. `/readyz` counts the pings in `sessions.pings_unanswered` and the sessions
ended for them in `sessions.ended_unanswered_pings`. With `TN_MCP_PING_INTERVAL_SECS=0` there is no
ping, and a comment line every 15 seconds keeps the stream alive.

### The token file is checked

`TN_MCP_TOKEN_FILE` is checked at start and each time it is read again:

| Found | Result |
|---|---|
| not a regular file; over 64 KiB; writable by its group or by others (who can add a line can make a token); owned by someone who is neither the server's user nor root | refused. At start the server does not start. Later, the tokens it holds stay in force and one warning gives the reason |
| readable by others | used, with a warning, because container secrets are often mounted `0444`. `chmod 600` it where you can |

The owner is checked where `/proc` names the process's user (Linux). Elsewhere the size and the
write permission are still checked, and nothing is where there are no Unix permissions.

### Token rotation and compromise

`TN_MCP_TOKEN` and `TN_MCP_TOKEN_FILE` take a list, so a token can be changed without refusing
anyone:

![A sequence. The operator adds the new token to the file. The server looks at the file every five seconds, checks every token and accepts both. Clients move to the new one. The operator removes the old line, the server reads the file again, and the old token gets 401.](../assets/diagrams/token-rotation.svg)

Each token has a label, which the logs use in its place. In the file a line is `label=token`:

```text
# who holds which token (a comment is a whole line)
alice=<64 hex characters from openssl rand -hex 32>
ci-bot=<another one>
```

| Point | Rule |
|---|---|
| A label | 1 to 32 letters, digits, `-`, `_` and `.`. No two tokens share one |
| A line without a label | is called `token-N`, its place in the list from one |
| Separators | one token per line, or commas |
| Skipped | blank lines, lines that start with `#`, a byte-order mark at the start |

#### How the server re-reads the file

Every five seconds the server looks at the file's size and time. When either has changed it reads
the file, checks every token by the rules it used at start, and swaps the whole set.

| The file is now | What happens |
|---|---|
| valid | the new set counts from the next request, without a restart or a lost connection. A removed token gets `401` within about five seconds of saving, and always within 30. The log says `token file reloaded`, with the number and the labels |
| unreadable, empty, only comments, or with a weak, repeated or same-label token | nothing changes. One warning, `token file not reloaded`, gives the reason and never a token. Correct the file and save it again |

Tokens in `TN_MCP_TOKEN` are read once: changing one needs a restart.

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

The server accepts access tokens that an authorization server you choose issued for it, and no
static token. Use it for clients whose only way to sign in is OAuth. This server checks tokens and
issues none, as a resource server of OAuth 2.1
([why there are two modes](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)).

![A sequence. The server fetches the issuer's public keys at start. A client calls without a token and gets 401 with the address of the metadata. It reads which issuer to use, gets a token there, and calls again. The server checks the signature, the issuer, the audience, the times and the scopes, and runs the tool.](../assets/diagrams/adr-0021-oauth-token.svg)

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_ALLOWED_HOSTS=tn-mcp.example.org
export TN_MCP_OAUTH_ISSUER=https://login.example.org
export TN_MCP_OAUTH_RESOURCE=https://tn-mcp.example.org/mcp
```

`TN_MCP_OAUTH_ISSUER` and `TN_MCP_OAUTH_RESOURCE` turn the mode on together. The server does not
start, and names the setting, when:

| Setting | Problem |
|---|---|
| any OAuth setting | another it needs is missing, or a static token is set too |
| issuer, resource, address of the keys | not an `https` URL (`http` is allowed for a loopback host only), or holds a user name or a fragment; for the issuer, a query |
| `TN_MCP_OAUTH_RESOURCE` | its path ends in more than one slash |
| `TN_MCP_OAUTH_SCOPES` | holds `offline_access`, in any letter case: a server asks for the scopes of its operations, and the client decides about a refresh token |
| `TN_MCP_OAUTH_SCOPE_IMPLIES` | more than 64 pairs, a pair that is not two scopes with one `>` between them, or one that names a scope twice |
| `TN_MCP_BIND` | not loopback, without `TN_MCP_TLS_AT_PROXY=1` ([below](#tls-in-front-of-oauth-mode)) |
| the issuer's keys | cannot be fetched, or none of them can check a token |

#### TLS in front of OAuth mode

An access token must not cross a network unencrypted, and this server speaks plain HTTP:

| The proxy is | Do |
|---|---|
| on the same host | leave `TN_MCP_BIND` on loopback, as above. Nothing else |
| reached over a network, such as a container network | state that TLS is in front of the server, as below |

```sh
export TN_MCP_BIND=0.0.0.0:8080     # reachable by the proxy
export TN_MCP_TLS_AT_PROXY=1        # a proxy ends TLS, and the hop to here is private
```

The container image listens on `0.0.0.0:8080`, so OAuth mode needs the variable there. Loopback
means `127.0.0.0/8` and `::1`; `0.0.0.0` and `::` are not loopback. The server cannot check your
statement, and logs it at start. Before you set it, make sure that only the proxy can reach the
port.

#### What the authorization server must issue

A signed JWT access token of at most 8 KiB:

| Part | Requirement |
|---|---|
| Signature | `RS256`, `RS384`, `RS512`, `PS256`, `PS384`, `PS512`, `ES256`, `ES384`, or `EdDSA` with Ed25519. An RSA key has at least 2048 bits |
| `iss` | equal to `TN_MCP_OAUTH_ISSUER`, character for character |
| `aud` | `TN_MCP_OAUTH_RESOURCE`, or a list that holds it. Both are compared in one form: scheme and host in lower case, without the last slash of the path. The port and the rest of the path must match exactly. `https://TN-MCP.example.org/mcp/` is published as `https://tn-mcp.example.org/mcp` |
| `exp` | always. `nbf` and `iat` are checked when present. The clocks may differ by 60 seconds |
| `scope` (separated by spaces) or `scp` (a list or a string) | the scopes of `TN_MCP_OAUTH_SCOPES`, if set, or scopes that imply them |
| `typ` | anything: many authorization servers do not write `at+jwt`. The audience is what keeps out a token made for another server |

The issuer publishes metadata at `/.well-known/oauth-authorization-server` (RFC 8414) or
`/.well-known/openid-configuration`, which names the same issuer and a `jwks_uri`. For one that
publishes neither, set `TN_MCP_OAUTH_JWKS_URL`. A client asks for this server's audience with the
`resource` parameter of RFC 8707, and many authorization servers need the resource registered
first.

| Not done here | Who does it |
|---|---|
| Registering clients, signing people in, withdrawing a grant | the authorization server. A token it withdraws works here until it expires, so give tokens a short life |
| Opaque tokens and introspection, tokens bound to a client's key (DPoP, mutual TLS), more than one issuer | not supported |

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

| When | The server |
|---|---|
| at start, then every ten minutes | fetches the issuer's public keys |
| a token names a key it does not hold | fetches them once more, at most once a minute. So a key rotation needs no restart |
| a fetch fails | keeps the last good keys, writes the warning `oauth_keys_not_refreshed` and raises `oauth_key_refresh_failures` |
| the issuer removes a key | refuses it after the next successful fetch |

A fetch is a `GET` without a credential, limited to 10 seconds and 256 KiB. It goes to the host
you configured, or to the one that host's metadata or an `https` redirect names, and follows the
proxy variables of the [environment](#environment). It is the only request the server makes to a
host that is not a source, and no tool and no caller can direct it.

#### Callers, logs and limits

A caller is known by a label: `oauth-` and 24 hexadecimal characters, a hash of the token's `iss`,
`sub` and `client_id` (or `azp`). It stands where a token's label would, in the `request` and
`rate_limited` events. Each caller has its own rate, and the ceiling for all together is sized for
four. No log line holds a token or the value of a claim.

### Behind a proxy

| Point | What to do | Why |
|---|---|---|
| TLS | End it at the proxy | The proxy renews certificates and knows the real address of a client. This server does not do TLS |
| The hop from the proxy to this server | Keep it on one host or on a private network | Whoever sees it can read a token. In [OAuth mode](#tls-in-front-of-oauth-mode) the server does not start beyond loopback until you state it with `TN_MCP_TLS_AT_PROXY=1`. With static tokens it starts and logs a warning |
| `Host` | Pass the client's through: nginx needs `proxy_set_header Host $host;`, Apache `ProxyPreserveHost On` | If every request arrives with a loopback `Host`, the server cannot tell a public request from a local one |
| `TN_MCP_ALLOWED_HOSTS` | List only the public name | A loopback `Host` is then refused, and the [own-address rule for origins](#browser-origins) is off |
| Limits per client address | Set them at the proxy | Here every request seems to come from the proxy, and `X-Forwarded-For` can be forged. The rate limit counts per token |

#### Rate limits

![A request first takes from its token's own bucket of 10 a second with 20 at once. Then it takes from the server's bucket, which is as large as all tokens together. An empty bucket answers 429 with Retry-After. A tool call then waits for the source's own rate, from 1 to 10 requests a second, for at most 20 seconds.](../assets/diagrams/rate-buckets.svg)

| Point | Rule |
|---|---|
| Each token | `TN_MCP_RPS` requests a second, `TN_MCP_BURST` at once. Past that it gets `429` with `Retry-After`, and the other tokens notice nothing |
| The whole server | one more bucket, the same rate and burst times the number of tokens |
| What is charged | every request with a valid token, `initialize` and `tools/list` included. Telling a tool call from the rest would mean reading the body at the edge |
| How many callers are remembered | 1024. Beyond that, buckets that are full again are dropped; if there is none, a new caller shares one. Removing a token drops its bucket |
| In the log | `rate limited` names the token (`token=<label>`), the bucket that was empty (`bucket=caller` or `server`) and how often that token has been refused |

The limit follows what the portals can take, not what this process could serve. Whatever the
callers do, the HTTP client holds each portal host to 5 requests a second, except
`catalog.data.gov.tn` at 10 and `dataportal.ins.tn` at 2. The hosts of maps, such as
`services5.arcgis.com`, and publishers' own sites, such as `www.finances.gov.tn`, get 1 a second. The evidence for each is in
[`ENDPOINT-REFERENCE.md`](ENDPOINT-REFERENCE.md#which-tool-calls-which-endpoint). Requests without
a limit have taken the INS portal down once during this project.

### Connecting a hosted client

A client that runs somewhere else, such as a connector set up in a web page, needs four things to
line up. Three fail loudly. The fourth, `TN_MCP_ALLOWED_HOSTS`, costs an afternoon: set it first.

```sh
export TN_MCP_TRANSPORT=http
export TN_MCP_BIND=0.0.0.0:8080                  # reachable by the proxy
export TN_MCP_ALLOWED_HOSTS=tn-mcp.example.org   # the name clients use
export TN_MCP_TOKEN="$(openssl rand -hex 32)"
```

End TLS at a proxy, forward to `TN_MCP_BIND`, and give the client `https://tn-mcp.example.org/mcp`
and the token. A worked file is in [`examples/hosted/`](../../examples/hosted/).

| Forgotten | What you see | Fix |
|---|---|---|
| `TN_MCP_ALLOWED_HOSTS` | Every `/mcp` request refused; `/healthz` and `/readyz` fine; nothing in the log names the cause | Add the hostname clients send, with the port if they send one |
| `TN_MCP_BIND` left at loopback | Proxy cannot connect at all: connection refused, not a status | Bind to the interface the proxy reaches |
| `TN_MCP_TRANSPORT` | No port open; the process serves stdio and waits | Set it to `http`; an unrecognised value falls back to stdio, with a warning naming the variable (surrounding spaces are ignored) |
| The token, client side | `401` with `WWW-Authenticate: Bearer`; `400` if the header holds no token after `Bearer` | Configure the credential in the client |
| TLS | The client refuses a plaintext URL before it sends anything | Terminate at the proxy; this server does not |
| `TN_MCP_TLS_AT_PROXY`, in OAuth mode | The server does not start: `OAuth mode does not listen on 0.0.0.0:8080 as it stands` | Set it to `1` once the TLS proxy is in front ([TLS in front of OAuth mode](#tls-in-front-of-oauth-mode)) |

The default is loopback because one that accepted any `Host` would open every local install to DNS
rebinding.

| A client that | Can it connect? |
|---|---|
| sends no credential | no: there is no public mode |
| requires OAuth | to a server in [OAuth mode](#oauth-mode), and to no other |
| speaks only HTTP+SSE | no ([`COMPATIBILITY.md` § Clients](../01-program/COMPATIBILITY.md#clients)) |

Before you hand over the URL, run `curl https://<host>/readyz`. If it answers and `/mcp` does not,
look at `TN_MCP_ALLOWED_HOSTS` first.

### Shutdown

`SIGTERM` and `SIGINT` both start it:

![At SIGTERM or SIGINT the server stops accepting connections and closes the sessions' own event streams. Calls that are running get the drain time to finish and are answered. What still runs when the time is up is cut off. The metrics are written to the log and the process ends.](../assets/diagrams/shutdown-drain.svg)

A call that is running when the signal arrives is answered, if it ends within
`TN_MCP_DRAIN_SECONDS` (20). A session's own event stream closes at once, so that it does not hold
the drain, and every session ends after it.

### Not supported yet

**Several tenants in one process.** They would share one cache with nothing between them
(`state-and-cache-policy.md`: one owner per cache directory). Shared hosting needs its own design,
and one cache directory per instance, never a shared one.

### Admission limits

Beyond the request rate, these limits bound what a process accepts at once (#161, #530). They are
first guesses that have been measured, not tuned values: set them after measuring your own host.

| Limit | Setting | Past it |
|---|---|---|
| Tool calls in flight, in all | `TN_MCP_MAX_IN_FLIGHT` (32) | refused before the tool runs |
| Tool calls in flight, for one portal | `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` (16) | the same, so a portal that never answers cannot take every place |
| Files held | `TN_MCP_MAX_FILES_HELD` (4) | the call waits for a place, taken before the download starts |
| The wait for a portal's rate limit | 20 seconds, fixed | the request fails without being sent, and does not count against the portal |
| Tool calls a second, over stdio only | `TN_MCP_STDIO_CALL_BURST` (100) at once, then `TN_MCP_STDIO_CALL_RPS` (50) a second | refused, with how long to wait. Both are read once, at the first tool call |

Every refusal is a retryable `budget_exceeded` that says which limit was reached. No kind of call
has priority over another (ADR-0012). Over stdio only tool calls are charged: not `initialize`,
`ping` or `tools/list`, and not a call with an unknown name, an unknown argument or a value over its
limit.

The metrics report `tool_calls_in_flight`, `tool_calls_refused_busy`, `download_bytes_held` and
`download_bytes_peak` ([`OBSERVABILITY.md`](OBSERVABILITY.md)). A call over the stdio rate is counted
as an outcome, not in `tool_calls_refused_busy`. A setting that is not a positive whole number is
ignored with a warning, and the default is used.

## The parse worker

Programs that read a legacy XLS file or a PDF do it in a child process: the same program, started
with the hidden argument `--tn-parse-worker`.

![The server process receives a legacy XLS file or a PDF. It starts its own executable again in worker mode, sends one request on the worker's standard input and reads one JSON answer on its standard output. The answer is a table, page text or a refusal, and it reaches the caller. If the worker runs too long, holds too much resident memory, writes too much, or dies without an answer, the server kills it and the call fails with budget_exceeded.](../assets/diagrams/parse-worker.svg)

| You may notice | Explanation |
|---|---|
| a second process with the same name, for well under a second as a rule | the worker |
| a call that fails with `budget_exceeded` while the server goes on | the worker passed 512 MiB or 28 seconds and was stopped |
| internal errors on XLS and PDF after an upgrade | the program's file was replaced under a running server. Restart it |

Nothing has to be configured ([measurements](../05-architecture/parser-worker.md)).

## Packaging notes

| Form | For | Notes |
|---|---|---|
| Native program | everyone | Linux x86_64, and Linux ARM when `cargo-zigbuild` and a zig compiler were on the build machine. macOS and Windows build from source ([RELEASE.md](RELEASE.md#what-a-release-produces)) |
| MCP Bundle | an assistant that installs one file | Linux x86_64 only ([BUNDLES.md](BUNDLES.md)) |
| OCI image | remote servers | `FROM scratch`, for x86_64 and ARM, built with `scripts/build-image.sh` ([how](hosting/CONTAINER-IMAGE.md)). No release so far has published one |

The image trusts one file: Mozilla's roots, as packaged by the pinned Alpine release, at
`/etc/ssl/certs/ca-certificates.crt` (`SSL_CERT_FILE` points at it). The TunTrust profile keeps its
own anchor. The file is refreshed with a new image, never while running. To trust the root of a
company proxy, mount your own file over that path.

Verify a download with `sha256sum -c --ignore-missing SHA256SUMS`
(`shasum -a 256 -c --ignore-missing SHA256SUMS` on macOS). Build provenance exists only for a
release built by the workflow route, and no release so far has any
([RELEASE.md](RELEASE.md#verifying-a-download)).
