# Cache Refresh

## Purpose
How each cached surface is refreshed, and what may be served while a refresh is in flight.

## The rule
**Every stateful cache has exactly one owner and explicit refresh rules.** Two processes
sharing a cache directory is a configuration error. A **stale but complete** cache may be
served during refresh; a **partial** cache must never be presented as complete.

## What is cached, and for how long

| Surface | Server | Suggested TTL | Notes |
|---|---|---|---|
| CKAN catalogue metadata | MCP-01/02/04/05 | **not cached** | Every discovery call goes to the portal (CODE-17) |
| DataStore rows | MCP-01/02/04/05 | **not cached** | Every row query goes to the portal |
| Merged place listings | MCP-04/05 | 5 minutes, no grace | Held so paging a `find_*` listing reads the portal once; never served stale |
| Downloaded PDF files | all CKAN servers | 24 hours, 24 hours grace | Paging a PDF downloads it once |
| Parsed tabular files | all (via `tabular`) | 24 hours, 24 hours grace | Files change rarely; parsing is expensive |
| Resource maps (`resources/*.toml`) | MCP-02/04/05 | committed to git | Dated with `validated`; restamp with `scripts/stamp-resource-map.sh` |
| INS catalogue (78 cubes) | MCP-03 | 24 hours, 12 hours grace | Metadata only; observations always live |
| Environment workbooks | MCP-07 | 24 hours | 7 files, small (parsed-files cache) |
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

```sh
curl -sS --cacert /tmp/bundle-fixed.pem "https://catalog.data.gov.tn/dcat.json?page=1"  # 194 KB, 100 records
curl -sS --cacert /tmp/bundle-fixed.pem "https://catalog.data.gov.tn/catalog.jsonld"    # 612 KB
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
```sh
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>'
```
Expect 78 `<Source>` elements. A materially different count means the catalogue changed —
investigate before overwriting the cache.

### Environment files
Re-scrape `https://www.environnement.gov.tn/open-data` for `.xlsx` links under
`/fileadmin/Contenu/inventaire_donnees/`, then re-download and re-parse. **If discovery
returns zero links, abort the refresh and keep the existing cache** — zero links means the
page shape changed, not that the ministry deleted its data.

### Interior / register crawls
Crawl into a staging index. Both hosts are flaky (registre 502s, interieur TCP resets), so
a crawl that ends with fewer pages than expected is incomplete: keep the previous index and
raise a warning.

## Refresh triggers

- Scheduled TTL expiry.
- Operator command.
- **Drift signal** — a mapped `resource_id` no longer resolves, a resource stops being
  `datastore_active`, or a scraper's selectors match zero elements. These indicate the
  cache is describing a world that no longer exists.

## After a refresh

Emit refresh duration, item counts before and after, and any dropped items. A refresh that
silently halves the catalog should be visible in metrics, not discovered by a user.
