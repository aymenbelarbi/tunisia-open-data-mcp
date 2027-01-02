# Cache Refresh

This runbook tells an operator how each cached surface is refreshed and what a caller is
served while a refresh is in flight. CKAN catalogue metadata and DataStore rows are not cached,
and the procedures below cover the INS catalogue, the environment workbook list and the
interior crawl index.

![A call that finds a value inside its freshness window gets it. After the window, the call starts one refresh per key. If the expired value is still inside its grace period, the caller waits for the refresh at most 20 seconds and then gets the value labelled stale with its age, while the refresh goes on and fills the cache. If the refresh fails inside the grace, the caller also gets the stale value. Outside the grace the caller waits for the refresh. A drift signal refreshes nothing.](../assets/diagrams/cache-refresh.svg)

## Contents

- [The rule](#the-rule)
- [What is cached, and for how long](#what-is-cached-and-for-how-long)
- [Bulk refresh for the national catalog](#bulk-refresh-for-the-national-catalog)
- [Refresh procedures](#refresh-procedures)
- [Refresh triggers](#refresh-triggers)
- [After a refresh](#after-a-refresh)

## The rule

| When | What happens |
|---|---|
| The value is fresh | it is served |
| It expired and is inside its grace period | the caller waits for the refresh at most 20 seconds, then gets the value labelled stale with its age. The refresh goes on and fills the cache |
| That refresh fails inside the grace | the caller gets the stale value |
| No usable value is held | the caller waits for the refresh. Callers for one key share it |
| Every caller has cancelled | the refresh is stopped after 20 seconds |
| A file read failed in a way that repeats: too large, over its parse budget, unsupported | the failure is remembered for 60 seconds and given again without a download or a parse |
| A failure that may pass | it is not remembered |

Every stateful cache has exactly one owner and explicit refresh rules. Two processes sharing a cache directory is a
configuration error. A partial cache is never presented as complete. One upstream request is bounded at 270 seconds.
The reasons are in sections 10 and 11 of [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md).

## What is cached, and for how long

The code guarantees the rules behind this table, and
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) states them. The
durations are the presets in `tn_cache::policy::presets`.

| Surface | Server | TTL, grace | Notes |
|---|---|---|---|
| CKAN catalogue metadata | MCP-01/02/04/05 | not cached | Every discovery call goes to the portal (CODE-17) |
| DataStore rows | MCP-01/02/04/05 | not cached | Every row query goes to the portal |
| Merged place listings | MCP-04/05 | 5 minutes, no grace | Held so paging a `find_*` listing reads the portal once; never served stale |
| Per-item fan-out reads (climate stations, agridata table schemas, taxi line resources) | CKAN servers | 10 minutes, no grace | One cached, single-flighted DataStore read per item, so identical concurrent calls make one set of requests |
| Downloaded PDF files | all CKAN servers | 24 hours, 24 hours grace | Paging a PDF downloads it once |
| Parsed tabular files | all (via `tabular`) | 24 hours, 24 hours grace | Files change rarely; parsing is expensive. A CKAN entry also holds the resource's download URL, format and source terms, so a cached read makes no `resource_show` call |
| Resource maps (`crates/tn-ckan-server/resources/*.toml`) | MCP-04/05 | committed to git | Dated with `validated`; restamp with `scripts/stamp-resource-map.sh` |
| Geographic tables (`crates/tn-geo/data/`) | `tn-geo-mcp` | committed to git | A server never refreshes them. A new edition is a new release: [`geo-data.md`](geo-data.md) |
| Layers of places and parts of grid files | `tn-geo-mcp` | 24 hours, 24 hours grace; earthquakes and burnt areas 1 hour | A restart empties them. A grid file that its publisher replaced is noticed by its mark of edition and read again |
| Dated copies of five lists of places (`crates/tn-geo-server/recorded/`) | `tn-geo-mcp` | committed to git | Read only when the site answers neither the program nor a relay. Each copy's first lines name its source, day, checksum and terms. Past 366 days the live check reports it. To renew one: [`resource-map.md`](resource-map.md) |
| INS catalogue (78 cubes on 2026-08-01) | MCP-03 | 24 hours, 12 hours grace | Metadata only; observations always live |
| Environment workbook list | MCP-07 | 12 hours, 12 hours grace | The list of files found on the open-data page (7 on 2026-08-01); the files themselves are in the parsed-files row |
| Interior crawl index | MCP-06 | 12 hours, 12 hours grace | French and Arabic listings, 21 pages each |

MCP-09 (the register inventory) has no row: no server is built for it, because the portal
publishes six records, three of them test data.

Metadata should always outlive row data. INS observations are never cached beyond a short deduplication
window, because the spec requires that portal downtime fail clearly and not silently serve
stale statistics.

## Bulk refresh for the national catalog

The DCAT endpoints are an alternative to `package_search`, and not a dump in one request.

| Address | Gives | Measured |
|---|---|---|
| `/dcat.json?page=1` | 100 records a page, in the DCAT standard | 194 KB |
| `/catalog.jsonld` | the same standard as JSON-LD | 612 KB |
| `/catalog.json` | HTTP 500: do not use it | |
| `package_search` | CKAN's own fields, with the `spatial_*` and `temporal_*` ones this family relies on | |

`$BUNDLE` is the trust bundle of
[smoke-tests.md](smoke-tests.md#prerequisite-the-tls-bundle-for-datagovtn).

```sh
curl -sS --cacert "$BUNDLE" "https://catalog.data.gov.tn/dcat.json?page=1"  # 194 KB, 100 records
curl -sS --cacert "$BUNDLE" "https://catalog.data.gov.tn/catalog.jsonld"    # 612 KB
```

Page until a page comes back short, and use this path only where the detected `dcat_bulk` capability says so: the
transport portal has no `dcat_json_interface` ([evidence](../07-reference/RECON-2026-08.md)).

## Refresh procedures

### CKAN metadata

There is nothing to refresh. CKAN metadata is not cached, so every call already reads the
portal.

### INS catalogue

![A catalogue read in the last 24 hours is used from the cache. Otherwise the institute's portal is asked and given 20 seconds. If it answers, the new catalogue is used. If it refuses, a catalogue read less than 36 hours ago is used. With none, the recording of 2 August 2026 inside the program is used, and the answer gives its date. Figures are never recorded.](../assets/diagrams/adr-0017-recorded-catalogue.svg)

The server refreshes the catalogue on its own when the 24-hour window ends. With
`TN_INS_CACHE_DIR` set, the catalogue also survives a restart. To force a refresh, stop the
server and delete that directory. There is deliberately no refresh tool; see
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#refreshing-the-ins-catalogue).

When the portal refuses or does not answer and no cached catalogue is left, the server answers
from the catalogue recorded on 2026-08-02 that ships inside the program
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). Restarting or
deleting the directory does not change that copy. Updating it takes a new recording and a new
build ([`CONTRIBUTING.md`](../../CONTRIBUTING.md#recording-fixtures-opt-in)).

To compare the live catalogue with what a server holds, run:

```sh
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>'
```

On 2026-12-21 the portal answered this request with `Status="IncorrectRequest"`. When it
answers, expect 78 `<Source>` elements (measured 2026-08-01). A materially different count means the
catalogue changed: investigate before overwriting the cache.

### Environment files

The server re-reads the page when the workbook list expires. An operator applies the same rule
by hand: re-scrape `https://www.environnement.gov.tn/open-data` for `.xlsx` links under
`/fileadmin/Contenu/inventaire_donnees/`, then re-download and re-parse.

If discovery finds fewer links than expected, keep the existing list: fewer links means the
page shape changed, and does not mean the ministry deleted its data. The server does this itself. It emits a drift signal
and counts the discarded refresh in `cache_incomplete_refreshes`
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
- Drift signal: a mapped `resource_id` no longer resolves, a resource stops being
  `datastore_active`, or a scraper's selectors match zero elements. A drift signal is report only:
  it is logged and counted, and it does not refresh or invalidate any cache. It tells you the
  cache may be describing a world that no longer exists; act on it by hand.

Concurrent identical calls share one refresh per key (single-flight), failures included; see
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md#12-single-flight-one-refresh-per-key).

## After a refresh

Emit the refresh duration, the item counts before and after, and any dropped items. A refresh
that silently halves the catalog should be visible in metrics and not discovered by a user.
