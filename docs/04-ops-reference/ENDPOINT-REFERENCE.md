# Endpoint Reference

## Purpose
Cross-server endpoint reference for maintainers. **Every base URL here was verified by live
request on 2026-08-01.** Evidence and re-verification commands are in
`docs/07-reference/RECON-2026-08.md`.

**Rule:** no spec may state a base URL that is not listed as verified here.

## Verified CKAN bases

| Portal | Base URL | CKAN version | Datasets |
|---|---|---|---|
| data.gov.tn | `https://catalog.data.gov.tn/api/3/action/` | 2.9.7 | 2,897 |
| agridata | `https://catalog.agridata.tn/api/3/action/` | 2.10.4 | 1,132 |
| transport | `https://catalogue-data.transport.tn/api/3/action/` | 2.x (unreported) | 136 |
| openculture | `http://www.openculture.gov.tn/api/3/action/` | 2.5.3 | 328 |

Locale prefixes (`/fr/api/3/action/`) work on all four but are unnecessary. **`/en/` returns
404** on data.gov.tn and agridata — only `fr` and `ar` locales exist.

## Hosts that are NOT APIs — do not use

| Host | What it actually is |
|---|---|
| `http://www.agridata.tn/api/3/action/` | Marketing CMS. Returns **HTTP 200 HTML for every path**, including nonexistent ones — worse than a 404 |
| `http://data.transport.tn/api/3/action/` | Portal front-end. Returns 404; the API is on `catalogue-data.transport.tn` |
| `http://www.openculture.gov.tn/apiaction/` | Does not exist (404). A typo for `/api/3/action/` |
| `http://data.industrie.gov.tn/*` | Drupal 7 with a dead database. HTTP 500 on every path |
| `http://catalog.industrie.gov.tn` | Does not resolve |

## CKAN Action API endpoints used

```
package_search   package_show      resource_show
organization_list  organization_show
group_list       group_show        tag_list
datastore_search
```

**`datastore_search_sql` is excluded.** On data.gov.tn it returns HTTP 500 with an HTML
error page, not JSON. Do not implement it, and do not build a SQL guard for it.

**Write operations are excluded family-wide**: `package_create/update/delete`,
`resource_create`, `datastore_create/upsert/delete`, and any authenticated write.

## DCAT export (data.gov.tn, agridata, openculture — **not** transport)

`dcat_json_interface` is installed on three of the four CKAN portals.

**It is paginated at 100 datasets per page**, so the national catalog still takes ~29
requests. The sizes below are one page each, not the whole catalog. Use `?page=N` (1-based);
a page past the end returns an empty array. Choose DCAT for standards-compliant metadata,
not to save requests.

```
/catalog.jsonld                    612 KB
/catalog.xml                       450 KB
/catalog.ttl                       342 KB
/dcat.json                         194 KB
/api/3/action/dcat_datasets_list   199 KB
```

`/catalog.json` returns 500 — do not use it. Gate all of these on the detected `dcat`
capability.

## Non-CKAN sources

### INS statistics — `dataportal.ins.tn`
Plain XML over HTTP on WCF. **HTTP only** — port 443 resets. POST required.

```
POST http://dataportal.ins.tn/WebApi/GetData
POST http://dataportal.ins.tn/WebApi/GetStructure
POST http://dataportal.ins.tn/WebApi/GetDataBorders
POST http://dataportal.ins.tn/WebApi/GetDimensionElements
Content-Type: text/xml; charset=UTF-8
```

Existence oracle: `GET` on a real operation returns `Method not allowed`; on a fake one,
`Endpoint not found`. Both with HTTP 200. Useful as a no-POST smoke test.

Reference material: `http://dataportal.ins.tn/en/API` (JS-rendered shell) and a 79-page
user guide at `http://dataportal.ins.tn/en/UserGuide/Download` (PDF, 1.7 MB).

### Environment files — `environnement.gov.tn`
```
https://www.environnement.gov.tn/open-data                              listing page (HTML)
https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/  the 7 xlsx files
https://www.environnement.gov.tn/?type=1533906435                       TYPO3 sitemap (pages only)
```
The previously documented `/fileadmin/Contenu/Open-Data/` **403s and is unused**.

### Interior — `opendata.interieur.gov.tn`
Custom CakePHP, no API. Named-parameter routes:
```
/fr/datas/index
/fr/datas/index/page:2/sort:Data.created/direction:desc
/fr/datas/index/type:11
/fr/datas/index/categorie:7
```

### Register — `registre.data.gov.tn`
Django, no API. Same broken TLS chain as data.gov.tn.
```
/fr/inventaire/jeux-de-donnees
/fr/inventaire/jeu-de-donnees/<id>/<slug>
?status=  ?organisme_id=<n>  ?theme_nat=<n>
```
`?page=` is not the pagination parameter and returns 404.

## Transport security per host

| Host | TLS |
|---|---|
| catalog.data.gov.tn, registre.data.gov.tn | HTTPS, **broken chain — pin the Sectigo intermediate** |
| catalog.agridata.tn, catalogue-data.transport.tn, www.environnement.gov.tn | HTTPS, valid |
| www.openculture.gov.tn | **HTTP only** — 443 resets |
| dataportal.ins.tn | **HTTP only** — 443 resets |
| agridata.tn (apex) | Certificate covers `www.` only |

## Maintainer note

When a portal drifts, update `docs/07-reference/RECON-2026-08.md` first with fresh
evidence, then this file, then the affected per-MCP spec. Five of nine documented
endpoints had already drifted or died before any code was written, so treat drift as
routine rather than exceptional.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
