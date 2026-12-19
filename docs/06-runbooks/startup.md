# Startup Runbook

## Purpose
What each server does when it starts, and what an operator should check when a
server will not come up.

## What a server does when it starts

In order, for the five servers that serve CKAN portals (`tn-opendata-mcp` and the four
single-portal binaries):

1. **Configuration is read.** Only the environment variables in the table below; there is no
   configuration file. In remote mode (`TN_MCP_TRANSPORT=http`) the token, bind address and
   limits are checked first, before any network access, and a bad value stops the process with
   a message that names it ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md)).
2. **The pinned certificate is checked.** The vendored Sectigo intermediate that
   `*.data.gov.tn` needs is checked for expiry; a near or past expiry is logged and counted as a
   drift signal.
3. **Each portal is checked in the background**, one cheap call per portal: `status_show`.
   The server does not wait for it (next section).
4. **Capabilities are detected and recorded.** From the `extensions` list that `status_show`
   returns: `datastore`, `dcat_json_interface`, `scheming_datasets`, and `spatial_query` or
   `spatial_metadata` (`crates/tn-ckan-client/src/capabilities.rs`). Two portals do not report
   `ckan_version`, so behaviour keys off capabilities, not a version number. Each answer is
   compared with the baseline in `TN_DRIFT_BASELINE` and a difference is a drift signal. The baseline file is shared by the CKAN binaries and written under a lock; a reported difference is reported again at every start until you accept it with one start under `TN_DRIFT_ACCEPT=1` (see [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md#cross-restart-comparison)).

The three servers that are not CKAN (`tn-ins-mcp`, `tn-environnement-mcp`,
`tn-interieur-mcp`) make **no request at startup**: they discover lazily, because a ministry
website should not be asked for something a client may never use. INS fetches its catalogue
(and the 2.3 MB indicator dictionary) on first use; environnement scrapes its open-data page
on first use; interieur crawls its index (21 pages per language) on first use. `tn-ins-mcp`
opens its disk cache at startup when `TN_INS_CACHE_DIR` is set: it takes an operating-system
lock on `.owner.lock` (`DiskStore::open`), so a second process on the same directory gets
`CacheError::AlreadyOwned`, logs a warning and runs from memory rather than corrupting the
first one's state. The kernel releases the lock when its process ends, however it ends, so a
crash leaves nothing to delete by hand. It also checks the directory first: one that belongs
to another user, or that group or others can write to, is refused and the server runs from
memory (`DEPLOYMENT.md`, "The cache directory is checked"). The other servers cache in memory.

**Resource maps are not checked at startup.** The openculture and transport maps
(`crates/tn-ckan-server/resources/*.toml`) are compiled in and validated against the live
schema when a `find_*` place tool runs; a mapped resource that has disappeared is reported by
name in that tool's answer, not skipped.

**To confirm a server is up**, send one `tools/list` and one trivial tool call; the commands
are in [`smoke-tests.md`](smoke-tests.md).

## Degrade, do not crash, and do not wait

A CKAN portal whose check fails is marked **unavailable with a reason**, which
`list_portals` reports, and the server serves anyway. Failing the whole process because
one of the four CKAN portals is down would make the common case (openculture 503s,
transport timeouts) look like a total outage. The conformance suite builds the bundled
server with `PortalRegistry::connect(&[])` — no portal at all — and expects a full tool
surface, so this is a tested contract rather than an intention.

The per-portal binaries behave the same way. This page once said they should exit
non-zero instead; they never did, and a binary that exits explains nothing, where one
that serves can say why in `list_portals`.

**The checks do not hold up startup.** Since 2026-12-07 the CKAN servers answer
`initialize` and `tools/list` at once and check the portals in the background. Until
then they awaited every portal's `status_show`, retries included, and with
`catalogue-data.transport.tn` unreachable the bundled server said nothing for 53 s.
While a portal's first check runs, `list_portals` reports it as `reachability:
connecting`, and a call to it waits up to ten seconds for the check before answering
`portal_unavailable`, which is retryable. `servers/tn-opendata-mcp/tests/first_response.rs`
starts the real binary with every portal blackholed and fails if the first answer takes
more than five seconds.

**A portal that is down is checked again.** Every five minutes, give or take a minute,
and by the first call that needs it once five minutes have passed since its last check.
One that comes back is used without a restart, logged as `portal recovered`, and
compared with the capability baseline then, as it would have been at startup.

**A portal that stops answering is noticed.** Three requests in a row that get no answer —
failed after their retries on timeouts, refused connections or 5xx answers, or cut off by
`search` at its twenty-second budget for each portal while its request was on the wire — mark an available portal unavailable,
with the last failure and its cause as the reason, and it is checked again five minutes
later like any other. Any answer in between starts the count again, a 404 included: it came
from a portal that answered. Downloads of resource files do not count either way.

A search whose request only waited in this server's own per-host request limit, and was
never sent before its budget ended, is not counted: it is reported in `source_status` as
`failed`, saying it waited for this server's request limit.

**A refused portal is not checked.** With `TN_REFUSE_PLAINTEXT=1`, or in remote mode unless it is `0`, a portal that serves no
HTTPS is reported by `list_portals` as `reachability: refused`, with the reason, and is
never contacted or re-checked. The start-up log line counts refused portals separately.

## Expected startup failures and what they mean

| Symptom | Cause | Action |
|---|---|---|
| TLS `unable to get local issuer certificate` on `*.data.gov.tn` | The pinned Sectigo intermediate is missing or expired | See `troubleshooting.md`. **Do not disable verification** |
| HTTP 200 but non-JSON body from agridata | Pointed at `www.agridata.tn` instead of `catalog.agridata.tn` | Fix the base URL |
| 404 from a CKAN action | Wrong prefix, or an `/en/` locale (only `fr`/`ar` exist) | Use `/api/3/action/` |
| Connection reset on 443 | openculture and INS serve **HTTP only** | Expected: their profiles declare plaintext, and the first client for each logs it. `TN_REFUSE_PLAINTEXT=1` refuses them instead, and remote mode refuses them unless `TN_REFUSE_PLAINTEXT=0` |
| `plaintext HTTP to … is refused by this deployment` | `TN_REFUSE_PLAINTEXT=1` is set, or the server runs in remote mode without `TN_REFUSE_PLAINTEXT=0`, and the portal serves no HTTPS | Expected under that setting; over stdio unset it, in remote mode set `TN_REFUSE_PLAINTEXT=0`, to reach openculture and INS in plaintext |
| HTTP 503, 798-byte maintenance page, industrie | Portal is down; cause not observable from outside | Expected as of 2026-08-17. Portal is parked; use MCP-01 |
| 502 from registre | Known flakiness — recovered after ~10 attempts during recon | No server is built for registre; this appears only in a manual probe. Retry with backoff |

## Environment variables

There is no per-portal variable shape. Base URLs, rate limits and cache TTLs are compiled
in — `PortalProfile::of` in `tn-ckan-server` and `tn_cache::policy::presets` — because a
portal's base URL is a measured fact recorded in `RECON-2026-08.md`, not a deployment
choice, and making it configurable would let a misconfiguration point a "government data"
tool at an arbitrary host.

What an operator actually sets:

| Variable | Default | Effect |
|---|---|---|
| `TN_MCP_TRANSPORT` | `stdio` | `http` for Streamable HTTP. Anything unrecognised falls back to `stdio`. |
| `TN_LOG_FORMAT` | `human` on a terminal, `json` otherwise | `json` for structured logs, `human` for readable lines. Always stderr. |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal-shape baselines are recorded |
| `TN_DRIFT_ACCEPT` | unset | `1` for one start: accept reported capability changes as the new baseline |
| `TN_INS_CACHE_DIR` | unset (memory) | `tn-ins-mcp` only. Persists the cube catalogue only; the indicator dictionary is always held in memory. |
| `RUST_LOG` | `info` | Standard `tracing` filter. The MCP library stays at `info` whatever it says |
| `TN_REFUSE_PLAINTEXT` | unset | `1` refuses every plaintext request; the openculture and INS portals then cannot be reached. Remote mode refuses unless `0` |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included. For a protocol diagnosis only |

Remote mode adds `TN_MCP_TOKEN` or `TN_MCP_TOKEN_FILE` (one is required), `TN_MCP_READYZ_DETAIL`, `TN_MCP_BIND`, `TN_MCP_RPS`, `TN_MCP_BURST`,
`TN_MCP_MAX_BODY_BYTES`, `TN_MCP_BODY_SECONDS`, `TN_MCP_ALLOWED_HOSTS`, `TN_MCP_ALLOWED_ORIGINS` and
`TN_MCP_DRAIN_SECONDS`. Defaults and effects are in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md); the rule that constrains any future
addition is in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) — **a variable's
absence must be the safe outcome.**
