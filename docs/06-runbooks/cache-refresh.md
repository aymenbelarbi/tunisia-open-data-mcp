# Cache Refresh

## Purpose
How each cached surface is refreshed, and what may be served while a refresh is in flight.

## The rule
**Every stateful cache has exactly one owner and explicit refresh rules.** Two processes
sharing a cache directory is a configuration error. A **stale but complete** cache may be
served during refresh; a **partial** cache must never be presented as complete.

While an expired value is still inside its grace period, a caller waits for the refresh at
most 20 seconds and is then handed that value labelled stale with its age; the refresh goes
on and fills the cache. A refresh that every caller has cancelled is stopped after 20
seconds. One upstream request is bounded at 270 seconds. Details and the reasons are in
section 10 of [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md).

A file read that failed in a way that repeats (over the size limit, over its parse budget,
unsupported) is remembered for 60 seconds, so the next call returns the same failure without
a download or a parse; transient failures are not remembered (section 11 of the same document).

## What is cached, and for how long

The code guarantees, and [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md)
states, the rules behind this table; the durations are the presets in `tn_cache::policy::presets`.

| Surface | Server | TTL, grace | Notes |
|---|---|---|---|
| CKAN catalogue metadata | MCP-01/02/04/05 | **not cached** | Every discovery call goes to the portal (CODE-17) |
| DataStore rows | MCP-01/02/04/05 | **not cached** | Every row query goes to the portal |
| Merged place listings | MCP-04/05 | 5 minutes, no grace | Held so paging a `find_*` listing reads the portal once; never served stale |
| Per-item fan-out reads (climate stations, agridata table schemas, taxi line resources) | CKAN servers | 10 minutes, no grace | One cached, single-flighted DataStore read per item, so identical concurrent calls make one set of requests |
| Downloaded PDF files | all CKAN servers | 24 hours, 24 hours grace | Paging a PDF downloads it once |
| Parsed tabular files | all (via `tabular`) | 24 hours, 24 hours grace | Files change rarely; parsing is expensive. A CKAN entry also holds the resource's download URL, format and source terms, so a cached read makes no `resource_show` call |
| Resource maps (`crates/tn-ckan-server/resources/*.toml`) | MCP-04/05 | committed to git | Dated with `validated`; restamp with `scripts/stamp-resource-map.sh` |
| INS catalogue (78 cubes on 2026-08-01) | MCP-03 | 24 hours, 12 hours grace | Metadata only; observations always live |
| Environment workbook list | MCP-07 | 12 hours, 12 hours grace | The list of files found on the open-data page (7 on 2026-08-01); the files themselves are in the parsed-files row |
| Interior crawl index | MCP-06 | 12 hours, 12 hours grace | French and Arabic listings, 21 pages each |

MCP-09 (the register inventory) has no row: no server is built for it, because the portal
publishes six records, three of them test data.

Metadata should always outlive row data. Never cache INS observations beyond a short
deduplication window — the spec requires that portal downtime fail clearly rather than
silently serving stale statistics.

## Bulk refresh for the national catalog

The DCAT endpoints are an alternative to `package_search`, **not a single-request dump**.
`/dcat.json` is paginated at 100 records per page; the 194 KB below is one page, not the
catalog. An earlier version of this runbook claimed "one request instead of 29" — that was
wrong, and the correction is recorded in `docs/07-reference/RECON-2026-08.md`.

`$BUNDLE` is the trust bundle built in
[smoke-tests.md](smoke-tests.md#prerequisite-the-tls-bundle-for-datagovtn).

```sh
curl -sS --cacert "$BUNDLE" "https://catalog.data.gov.tn/dcat.json?page=1"  # 194 KB, 100 records
curl -sS --cacert "$BUNDLE" "https://catalog.data.gov.tn/catalog.jsonld"    # 612 KB
```

So the choice between DCAT and `package_search` is about **shape**, not request count:
DCAT gives standards-conformant metadata, `package_search` gives CKAN's own fields
including the `spatial_*` and `temporal_*` extensions this family relies on. Page until a
page comes back short, exactly as with `package_search`, and gate the whole path on the
detected `dcat_bulk` capability — `dcat_json_interface` is **not** installed on transport.

`/catalog.json` returns 500. Do not use it.

## Refresh procedures

### CKAN metadata
Nothing to refresh: CKAN metadata is not cached, so every call already reads the portal.
This section used to describe refreshing an index that was never built (CODE-17).

### INS catalogue
The server refreshes it on its own when the 24-hour window ends. With `TN_INS_CACHE_DIR` set, the
catalogue also survives a restart; to force a refresh, stop the server and delete that
directory (there is deliberately no refresh tool, see
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#refreshing-the-ins-catalogue)). To compare
the live catalogue with what a server holds:

```sh
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>'
```
Expect 78 `<Source>` elements (measured 2026-08-01). A materially different count means the catalogue changed —
investigate before overwriting the cache.

### Environment files
The server re-reads the page when the workbook list expires. The rule it applies, and an
operator applies by hand: re-scrape `https://www.environnement.gov.tn/open-data` for `.xlsx` links under
`/fileadmin/Contenu/inventaire_donnees/`, then re-download and re-parse. **If discovery
finds fewer links than expected, keep the existing list** — it means the page shape changed,
not that the ministry deleted its data. The server does this: it emits a drift signal and
counts the discarded refresh in `cache_incomplete_refreshes`
([`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)).

### Interior crawl
The index is rebuilt on first use after its 12-hour window. The interieur host is flaky (TCP
resets), so a crawl that ends with fewer pages than expected is incomplete: keep the previous
index and raise a warning. (No server is built for registre, which 502s.)

## Refresh triggers

- Expiry: the next call after a value's freshness window refreshes it. If the refresh fails, a
  stale complete value inside its grace period is served, labelled stale with its age.
- Operator action: restart the server, or stop it and delete the `TN_INS_CACHE_DIR` directory.
  There is no refresh command or tool, and nothing invalidates an entry on request.
- **Drift signal** — a mapped `resource_id` no longer resolves, a resource stops being
  `datastore_active`, or a scraper's selectors match zero elements. A drift signal is
  **report only**: it is logged and counted, and it does not refresh or invalidate any cache.
  It tells you the cache may be describing a world that no longer exists; act on it by hand.

Concurrent identical calls share one refresh per key (single-flight), failures included; see
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md#12-single-flight-one-refresh-per-key).

## After a refresh

Emit refresh duration, item counts before and after, and any dropped items. A refresh that
silently halves the catalog should be visible in metrics, not discovered by a user.
