# Startup Runbook

This page tells an operator what each server does when it starts and what to check when a
server will not come up. A server that cannot reach a portal still starts and serves; the
portal is marked unavailable with a reason that `list_portals` reports.

![A server that serves CKAN portals reads its configuration from environment variables, checks the pinned certificate, then answers initialize and tools/list at once. In the background it checks each portal with one call, status_show or for the culture catalogue a page of its list, records the capabilities and compares them with the baseline, and marks the portal available, or unavailable with a reason and checks it again later. A server that does not serve CKAN portals makes no request at startup and discovers on first use.](../assets/diagrams/startup-sequence.svg)

## Contents

- [What a CKAN server does when it starts](#what-a-ckan-server-does-when-it-starts)
- [What the other servers do](#what-the-other-servers-do)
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
3. It checks each portal in the background with one call per portal: `status_show`. The culture
   catalogue closes that interface, so its check is one page of its list, which also brings the
   list up to date ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)).
   The server does not wait for any of them ([below](#how-a-server-treats-a-portal-that-is-down)).
4. It detects and records the portal's capabilities from the `extensions` list that
   `status_show` returns: `datastore`, `dcat_json_interface`, `scheming_datasets`, and
   `spatial_query` or `spatial_metadata` (`crates/tn-ckan-client/src/capabilities.rs`). Those of
   the culture catalogue are in the list the program holds. Two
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

## What the other servers do

They make no request at startup: a ministry's website is not asked for something a client may never use.

| Program | On first use it reads |
|---|---|
| `tn-ins-mcp` | its catalogue and the 2.3 MB indicator dictionary. If the portal refuses, it uses the catalogue recorded on 2026-08-02 that ships inside it, and says so |
| `tn-environnement-mcp` | the ministry's open-data page |
| `tn-interieur-mcp` | its index, 21 pages per language |
| `tn-publications-mcp` | one page and one file for a series or the newest bulletin; up to 20 pages of the ministry's list for an older bulletin |
| `tn-geo-mcp` | for a unit or a point, nothing over the network: the unit list and the outlines ship inside it and are read once. For places, every layer of the category asked for, whole. For a grid, the parts of a file that hold the point |

`tn-ins-mcp` opens its disk cache at startup when `TN_INS_CACHE_DIR` is set. The other servers cache in memory.

| The cache directory | Then |
|---|---|
| is free | the program takes an operating-system lock on `.owner.lock` (`DiskStore::open`). The kernel releases it when the process ends, so a crash leaves nothing to delete |
| is held by another process | `CacheError::AlreadyOwned`: a warning, and the program runs from memory |
| belongs to another user, or others can write to it | it is refused, and the program runs from memory (`DEPLOYMENT.md`, "The cache directory is checked") |

## How to confirm a server is up

Send one `tools/list` and one trivial tool call. The commands are in
[`smoke-tests.md`](smoke-tests.md).

## How a server treats a portal that is down

![A state diagram. At the start a portal is connecting while its first check runs. It becomes available when the check is answered and unavailable when it is not. Three requests in a row without an answer make an available portal unavailable. An unavailable portal is checked again every five minutes, or by the first call after five minutes, and becomes available when it answers. A portal that serves no HTTPS is refused when plaintext is refused, and is never contacted.](../assets/diagrams/portal-reachability.svg)

A CKAN server starts and serves even when every portal is down, because one dead portal of five is the common case. A
binary that exits explains nothing; one that serves says why in `list_portals`. `initialize` and `tools/list` are
answered at once, before any check ends.

| State in `list_portals` | How it is reached | What a call gets |
|---|---|---|
| `connecting` | the first check runs in the background | it waits up to ten seconds, then `portal_unavailable`, which is retryable |
| available | the check is answered | the portal's answer |
| unavailable, with a reason | the first check fails, or three requests in a row get no answer | `portal_unavailable`. The portal is checked again every five minutes, give or take a minute, and by the first call once five minutes have passed |
| `refused` | the portal serves no HTTPS, and `TN_REFUSE_PLAINTEXT=1` is set, or the server is in remote mode without `TN_REFUSE_PLAINTEXT=0` | a refusal. The portal is never contacted |

The culture catalogue is the exception in two rows. While it is `connecting` or unavailable, a search, `list_themes` and
`list_organizations` are answered from the list of its datasets that the program holds, with a `stale` caveat and the day
of the list ([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)). Its files and rows
get what the table says.

| This counts as no answer | This does not |
|---|---|
| a request that failed after its retries on timeouts, refused connections or 5xx answers | any answer, a 404 included: it starts the count again |
| one that `search` cut off at its twenty-two second budget while it was on the wire | one that only waited in this server's own request limit: `source_status` reports it as `failed` and says so |
| | the download of a resource file |

A portal that comes back is used without a restart, logged as `portal recovered` and compared with the capability
baseline. `servers/tn-opendata-mcp/tests/first_response.rs` starts the real program with every portal blackholed and
fails if the first answer takes more than five seconds.

## Expected startup failures and what they mean

| Symptom | Cause | Action |
|---|---|---|
| TLS `unable to get local issuer certificate` on `*.data.gov.tn` | The pinned Sectigo intermediate is missing or expired | See `troubleshooting.md`. **Do not disable verification** |
| HTTP 200 but non-JSON body from agridata | Pointed at `www.agridata.tn` instead of `catalog.agridata.tn` | Fix the base URL |
| 404 from a CKAN action | Wrong prefix, or an `/en/` locale (only `fr`/`ar` exist) | Use `/api/3/action/` |
| Connection reset on 443 | openculture and INS serve HTTP only | Expected: their profiles declare plaintext, and the first client for each logs it. `TN_REFUSE_PLAINTEXT=1` refuses them instead, and remote mode refuses them unless `TN_REFUSE_PLAINTEXT=0` |
| `plaintext HTTP to … is refused by this deployment` | `TN_REFUSE_PLAINTEXT=1` is set, or the server runs in remote mode without `TN_REFUSE_PLAINTEXT=0`, and the portal serves no HTTPS | Expected under that setting; over stdio unset it, in remote mode set `TN_REFUSE_PLAINTEXT=0`, to reach openculture and INS in plaintext |
| HTTP 503, 798-byte maintenance page, industrie | Portal is down; cause not observable from outside | Expected as of 2026-08-17. Portal is parked; use MCP-01 |
| `relay configuration`, and a reason | `TN_RELAY_URL` or its token cannot be used | Correct the setting the reason names, or remove the `TN_RELAY_` variables |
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
| `TN_RELAY_URL` | unset | The address of a relay in Tunisia, asked when a Tunisian site does not answer. With `TN_RELAY_TOKEN` or `TN_RELAY_TOKEN_FILE`. A value that cannot be used stops the start ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#from-outside-tunisia)) |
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
