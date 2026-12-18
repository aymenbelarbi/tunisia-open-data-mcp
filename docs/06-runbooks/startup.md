# Startup Runbook

## Purpose
What every server must verify when it starts, and what an operator should check when a
server will not come up.

## Startup checks (in order)

1. **Config parses.** Base URL, action path prefix, rate limit, cache directory, log level.
2. **Cache directory exists and is writable** — only when one is configured. `tn-ins-mcp`
   uses `TN_INS_CACHE_DIR`; the other servers cache in memory. A stateful cache must have
   exactly one owner, and `DiskStore::open` holds an operating-system lock on
   `.owner.lock`, so a second process gets `CacheError::AlreadyOwned` rather than silently
   corrupting the first one's state. The kernel releases the lock when its process ends,
   however it ends, so a crash leaves nothing to delete by hand.
3. **Upstream reachable.** One cheap call per portal:
   - CKAN portals → `status_show`
   - INS → `GET /WebApi/GetStructure` (expect `Method not allowed` — no POST needed)
   - environnement → `HEAD` the open-data page
   - interieur / registre → `GET` the listing page (never `HEAD`; interieur resets it)
4. **Capabilities detected and recorded.** For CKAN portals, read the `extensions` list and
   store which of `datastore`, `dcat`, `scheming`, `spatial` are present. Two portals do not
   report `ckan_version`, so behaviour must key off capabilities, not a version number.
5. **Resource maps validated.** Every `resource_id` in `resources.toml` must still resolve.
   A missing mapped resource is a loud failure, not a silent skip.
6. **Local smoke query.** One `tools/list` and one trivial tool call.

## Degrade, do not crash, and do not wait

A CKAN portal that fails check 3 is marked **unavailable with a reason**, which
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

**A refused portal is not checked.** With `TN_REFUSE_PLAINTEXT=1` a portal that serves no
HTTPS is reported by `list_portals` as `reachability: refused`, with the reason, and is
never contacted or re-checked. The start-up log line counts refused portals separately.

## Expected startup failures and what they mean

| Symptom | Cause | Action |
|---|---|---|
| TLS `unable to get local issuer certificate` on `*.data.gov.tn` | The pinned Sectigo intermediate is missing or expired | See `troubleshooting.md`. **Do not disable verification** |
| HTTP 200 but non-JSON body from agridata | Pointed at `www.agridata.tn` instead of `catalog.agridata.tn` | Fix the base URL |
| 404 from a CKAN action | Wrong prefix, or an `/en/` locale (only `fr`/`ar` exist) | Use `/api/3/action/` |
| Connection reset on 443 | openculture and INS serve **HTTP only** | Expected: their profiles declare plaintext, and the first client for each logs it. `TN_REFUSE_PLAINTEXT=1` refuses them instead |
| `plaintext HTTP to … is refused by this deployment` | `TN_REFUSE_PLAINTEXT=1` is set, and the portal serves no HTTPS | Expected under that setting; unset it to reach openculture and INS in plaintext |
| HTTP 503, 798-byte maintenance page, industrie | Portal is down; cause not observable from outside | Expected as of 2026-08-17. Portal is parked; use MCP-01 |
| 502 from registre | Known flakiness — recovered after ~10 attempts during recon | Retry with backoff |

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
| `TN_LOG_FORMAT` | human-readable | `json` for structured logs. Always stderr. |
| `TN_DRIFT_BASELINE` | platform state directory | Where portal-shape baselines are recorded |
| `TN_INS_CACHE_DIR` | unset (memory) | `tn-ins-mcp` only. Persists the catalogue and indicator dictionary. |
| `RUST_LOG` | `info` | Standard `tracing` filter. The MCP library stays at `info` whatever it says |
| `TN_REFUSE_PLAINTEXT` | unset | `1` refuses every plaintext request; the openculture and INS portals then cannot be reached |
| `TN_LOG_UNTRUSTED` | unset | `1` lets the MCP library log whole requests and results at `debug`, portal text included. For a protocol diagnosis only |

Remote mode adds `TN_MCP_TOKEN` (required), `TN_MCP_BIND`, `TN_MCP_RPS`, `TN_MCP_BURST`,
`TN_MCP_MAX_BODY_BYTES`, `TN_MCP_ALLOWED_HOSTS`, `TN_MCP_ALLOWED_ORIGINS` and
`TN_MCP_DRAIN_SECONDS`. Defaults and effects are in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md); the rule that constrains any future
addition is in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) — **a variable's
absence must be the safe outcome.**
