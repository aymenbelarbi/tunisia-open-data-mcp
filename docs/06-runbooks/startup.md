# Startup Runbook

## Purpose
What every server must verify at startup, and what an operator should check when a server
will not come up.

## Startup checks (in order)

1. **Config parses.** Base URL, action path prefix, rate limit, cache directory, log level.
2. **Cache directory exists and is writable** — required for MCP-03 (INS catalogue),
   MCP-07 (parsed files), MCP-09 (inventory). A stateful cache must have exactly one owner;
   two processes sharing a cache directory is a configuration error, not a supported mode.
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

## Degrade, do not crash

In the bundled server, a portal that fails checks 3–5 is marked **unavailable with a
reason** and excluded from `list_portals`. The server still starts. Failing the whole
process because one of five portals is down would make the common case (registre 502s,
interieur TCP resets) look like a total outage.

Per-portal binaries have no such fallback and should exit non-zero with the diagnostic.

## Expected startup failures and what they mean

| Symptom | Cause | Action |
|---|---|---|
| TLS `unable to get local issuer certificate` on `*.data.gov.tn` | The pinned Sectigo intermediate is missing or expired | See `troubleshooting.md`. **Do not disable verification** |
| HTTP 200 but non-JSON body from agridata | Pointed at `www.agridata.tn` instead of `catalog.agridata.tn` | Fix the base URL |
| 404 from a CKAN action | Wrong prefix, or an `/en/` locale (only `fr`/`ar` exist) | Use `/api/3/action/` |
| Connection reset on 443 | openculture and INS serve **HTTP only** | Expected; confirm the config declares plaintext deliberately |
| HTTP 500, 276-byte body, industrie | Portal's database is dead | Expected. Portal is parked; use MCP-01 |
| 502 from registre | Known flakiness — recovered after ~10 attempts during recon | Retry with backoff |

## Environment variables

Each server documents its own in the per-MCP spec. Common shape:

```
TN_<PORTAL>_BASE_URL
TN_<PORTAL>_RPS
TN_<PORTAL>_CACHE_TTL_SECS
TN_<PORTAL>_CACHE_PATH
RUST_LOG=info
```
