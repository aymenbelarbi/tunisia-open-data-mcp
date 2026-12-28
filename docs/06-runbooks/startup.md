# Startup Runbook

This page tells an operator what each server does when it starts and what to check when a
server will not come up. A server that cannot reach a portal still starts and serves; the
portal is marked unavailable with a reason that `list_portals` reports.

![A server that serves CKAN portals reads its configuration from environment variables, checks the pinned certificate, then answers initialize and tools/list at once. In the background it checks each portal with status_show, records the capabilities and compares them with the baseline, and marks the portal available, or unavailable with a reason and checks it again later. A server that does not serve CKAN portals makes no request at startup and discovers on first use.](../assets/diagrams/startup-sequence.svg)

## Contents

- [What a CKAN server does when it starts](#what-a-ckan-server-does-when-it-starts)
- [What the other three servers do](#what-the-other-three-servers-do)
- [How to confirm a server is up](#how-to-confirm-a-server-is-up)
- [How a server treats a portal that is down](#how-a-server-treats-a-portal-that-is-down)
- [Expected startup failures and what they mean](#expected-startup-failures-and-what-they-mean)
- [Environment variables](#environment-variables)

## What a CKAN server does when it starts

Five servers serve CKAN portals: `tn-opendata-mcp` and the four single-portal binaries. Each
does these steps in order:

1. It reads its configuration. The only inputs are the environment variables in the table
   below; there is no configuration file. In remote mode (`TN_MCP_TRANSPORT=http`) the token,
   bind address and limits are checked first, before any network access, and a bad value stops
   the process with a message that names it ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md)).
   In [OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) the bind address must be loopback,
   unless `TN_MCP_TLS_AT_PROXY=1` states that a proxy ends TLS in front. The program then fetches the issuer's
   keys before it serves, and stops with `OAuth mode could not start` when it cannot.
2. It checks the pinned certificate. The vendored Sectigo intermediate that `*.data.gov.tn`
   needs is checked for expiry, and a near or past expiry is logged and counted as a drift
   signal.
3. It checks each portal in the background with one cheap call per portal: `status_show`. The
   server does not wait for it ([below](#how-a-server-treats-a-portal-that-is-down)).
4. It detects and records the portal's capabilities from the `extensions` list that
   `status_show` returns: `datastore`, `dcat_json_interface`, `scheming_datasets`, and
   `spatial_query` or `spatial_metadata` (`crates/tn-ckan-client/src/capabilities.rs`). Two
   portals do not report `ckan_version`, so behaviour keys off capabilities and not a version
   number.

Each answer is compared with the baseline in `TN_DRIFT_BASELINE`, and a difference is a drift
signal. The CKAN binaries share the baseline file and write it under a lock. A reported
difference is reported again at every start until you accept it with one start under
`TN_DRIFT_ACCEPT=1` (see
[`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#cross-restart-comparison)).

Resource maps are not checked at startup. The openculture and transport maps
(`crates/tn-ckan-server/resources/*.toml`) are compiled in and validated against the live
schema when a `find_*` place tool runs. A mapped resource that has disappeared is reported by
name in that tool's answer and is not skipped.

## What the other four servers do

`tn-ins-mcp`, `tn-environnement-mcp`, `tn-interieur-mcp` and `tn-publications-mcp` make no request at startup. They
discover lazily, because a ministry website should not be asked for something a client may
never use:

- `tn-ins-mcp` fetches its catalogue (and the 2.3 MB indicator dictionary) on first use. If
  the portal refuses or does not answer for the catalogue then, the server uses the one
  recorded on 2026-08-02 that ships inside it, and marks the answer as recorded.
- `tn-environnement-mcp` scrapes its open-data page on first use.
- `tn-interieur-mcp` crawls its index (21 pages per language) on first use.
- `tn-publications-mcp` reads one page and one file the first time a series or the newest bulletin is
  asked for, and up to 20 pages of the ministry's list for an older bulletin.

`tn-ins-mcp` opens its disk cache at startup when `TN_INS_CACHE_DIR` is set. It takes an
operating-system lock on `.owner.lock` (`DiskStore::open`). A second process on the same
directory gets `CacheError::AlreadyOwned`, logs a warning and runs from memory, so it cannot
corrupt the first one's state. The kernel releases the lock when its process ends, however it
ends, so a crash leaves nothing to delete by hand.

`tn-ins-mcp` also checks the directory first. A directory that belongs to another user, or that
group or others can write to, is refused and the server runs from memory (`DEPLOYMENT.md`,
"The cache directory is checked"). The other servers cache in memory.

## How to confirm a server is up

Send one `tools/list` and one trivial tool call. The commands are in
[`smoke-tests.md`](smoke-tests.md).

## How a server treats a portal that is down

A CKAN portal whose check fails is marked unavailable with a reason, which `list_portals`
reports, and the server serves anyway. Failing the whole process because one of the four CKAN
portals is down would make the common case (openculture 503s, transport timeouts) look like a
total outage. The conformance suite builds the bundled server with
`PortalRegistry::connect(&[])`, which has no portal at all, and expects a full tool surface.
The per-portal binaries behave the same way: a binary that exits explains nothing, where one
that serves can say why in `list_portals`.

The checks do not hold up startup. The CKAN servers answer `initialize` and `tools/list` at
once and check the portals in the background. While a portal's first check runs, `list_portals`
reports it as `reachability: connecting`, and a call to it waits up to ten seconds for the
check before answering `portal_unavailable`, which is retryable.
`servers/tn-opendata-mcp/tests/first_response.rs` starts the real binary with every portal
blackholed and fails if the first answer takes more than five seconds.

A portal that is down is checked again every five minutes, give or take a minute, and by the
first call that needs it once five minutes have passed since its last check. One that comes
back is used without a restart, logged as `portal recovered`, and compared with the capability
baseline then, as it would have been at startup.

A portal that stops answering is noticed. Three requests in a row that get no answer mark an
available portal unavailable, with the last failure and its cause as the reason. The portal is
then checked again five minutes later like any other. A request gets no answer when it:

- failed after its retries on timeouts, refused connections or 5xx answers; or
- was cut off by `search` at its twenty-second budget for each portal while the request was
  on the wire.

Any answer in between starts the count again, a 404 included, because it came from a portal
that answered. Downloads of resource files do not count either way.

A search whose request only waited in this server's own per-host request limit, and was never
sent before its budget ended, is not counted. `source_status` reports it as `failed`, saying
it waited for this server's request limit.

A refused portal is not checked. With `TN_REFUSE_PLAINTEXT=1`, or in remote mode unless it is
`0`, a portal that serves no HTTPS is reported by `list_portals` as `reachability: refused`,
with the reason, and is never contacted or re-checked. The start-up log line counts refused
portals separately.

## Expected startup failures and what they mean

| Symptom | Cause | Action |
|---|---|---|
| TLS `unable to get local issuer certificate` on `*.data.gov.tn` | The pinned Sectigo intermediate is missing or expired | See `troubleshooting.md`. **Do not disable verification** |
| HTTP 200 but non-JSON body from agridata | Pointed at `www.agridata.tn` instead of `catalog.agridata.tn` | Fix the base URL |
| 404 from a CKAN action | Wrong prefix, or an `/en/` locale (only `fr`/`ar` exist) | Use `/api/3/action/` |
| Connection reset on 443 | openculture and INS serve HTTP only | Expected: their profiles declare plaintext, and the first client for each logs it. `TN_REFUSE_PLAINTEXT=1` refuses them instead, and remote mode refuses them unless `TN_REFUSE_PLAINTEXT=0` |
| `plaintext HTTP to … is refused by this deployment` | `TN_REFUSE_PLAINTEXT=1` is set, or the server runs in remote mode without `TN_REFUSE_PLAINTEXT=0`, and the portal serves no HTTPS | Expected under that setting; over stdio unset it, in remote mode set `TN_REFUSE_PLAINTEXT=0`, to reach openculture and INS in plaintext |
| HTTP 503, 798-byte maintenance page, industrie | Portal is down; cause not observable from outside | Expected as of 2026-08-17. Portal is parked; use MCP-01 |
| `OAuth mode does not listen on … as it stands` | `TN_MCP_BIND` is not loopback, and nothing states that TLS is in front | Bind loopback, or put a TLS proxy in front and set `TN_MCP_TLS_AT_PROXY=1` ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)) |
| 502 from registre | Known flakiness, recovered after ~10 attempts during recon | No server is built for registre; this appears only in a manual probe. Retry with backoff |

## Environment variables

Base URLs, rate limits and cache TTLs are compiled in (`PortalProfile::of` in
`tn-ckan-server` and `tn_cache::policy::presets`), so there is no per-portal variable. A
portal's base URL is a measured fact recorded in `RECON-2026-08.md`, and making it
configurable would let a misconfiguration point a "government data" tool at an arbitrary host.

What an operator sets:

| Variable | Default | Effect |
|---|---|---|
| `TN_MCP_TRANSPORT` | `stdio` | `http` for Streamable HTTP. Anything unrecognised falls back to `stdio`. |
| `TN_MCP_STDIO` | `auto` | stdio only. `blocking` brings back the standard-stream handles used before 1.2.0, for a client that stops getting answers. |
| `TN_MCP_STDIO_EOF_GRACE_SECS` | `10` | stdio only. Seconds a program may go on after its input ends, to finish answers it owes. |
| `TN_MCP_PING_INTERVAL_SECS` | `60` | Seconds between pings to a client of an earlier revision: over stdio after `initialize`, over HTTP on its session's open stream; `0` sends none. |
| `TN_MCP_PING_MISSES` | `3` | Unanswered pings in a row before the session ends: over stdio the program stops, over HTTP the session is ended; `0` never ends it for that. |
| `TN_MCP_STDIO_CALL_RPS` | `50` | stdio only. Tool calls answered a second; a call over it is refused, retryable. |
| `TN_MCP_STDIO_CALL_BURST` | `100` | stdio only. Tool calls answered at once, before the rate applies. |
| `TN_LOG_FORMAT` | `human` on a terminal, `json` otherwise | `json` for structured logs, `human` for readable lines. Always stderr. |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal-shape baselines are recorded |
| `TN_DRIFT_ACCEPT` | unset | `1` for one start: accept reported capability changes as the new baseline |
| `TN_INS_CACHE_DIR` | unset (memory) | `tn-ins-mcp` only. Persists the cube catalogue only; the indicator dictionary is always held in memory. |
| `RUST_LOG` | `info` | Standard `tracing` filter. The MCP library stays at `info` whatever it says |
| `TN_REFUSE_PLAINTEXT` | unset | `1` refuses every plaintext request; the openculture and INS portals then cannot be reached. Remote mode refuses unless `0` |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included. For a protocol diagnosis only |

Remote mode adds `TN_MCP_TOKEN` or `TN_MCP_TOKEN_FILE` (one is required, unless
`TN_MCP_OAUTH_ISSUER` and `TN_MCP_OAUTH_RESOURCE` turn OAuth mode on; `TN_MCP_OAUTH_JWKS_URL`,
`TN_MCP_OAUTH_SCOPES`, `TN_MCP_OAUTH_SCOPE_IMPLIES` and `TN_MCP_TLS_AT_PROXY` go with those),
`TN_MCP_READYZ_DETAIL`,
`TN_MCP_BIND`, `TN_MCP_RPS`, `TN_MCP_BURST`, `TN_MCP_MAX_BODY_BYTES`, `TN_MCP_BODY_SECONDS`,
`TN_MCP_ALLOWED_HOSTS`, `TN_MCP_ALLOWED_ORIGINS`, `TN_MCP_DRAIN_SECONDS`, `TN_MCP_LEGACY_SESSIONS`,
`TN_MCP_SESSION_IDLE_SECS`, `TN_MCP_SESSION_MAX`, `TN_MCP_PING_INTERVAL_SECS` and
`TN_MCP_PING_MISSES`. Defaults and effects
are in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md). The rule that constrains any future
addition is in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md): a variable's absence must be
the safe outcome.
