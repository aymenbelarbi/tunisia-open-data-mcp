# Endpoint Reference

This page lists the base URL, the endpoints and the transport of every portal the servers
call, and the requests each tool makes. It is for the contributor who changes a portal
client and the operator who sizes a server against a portal's rate limit. Every base URL
here was verified by live request on 2026-08-01; the evidence and the commands to repeat
it are in `docs/07-reference/RECON-2026-08.md`.

The rule: no spec may state a base URL that is not listed as verified here.

## Contents

- [Verified CKAN bases](#verified-ckan-bases)
- [Hosts that are not APIs: do not use](#hosts-that-are-not-apis-do-not-use)
- [CKAN Action API endpoints used](#ckan-action-api-endpoints-used)
- [DCAT export](#dcat-export-datagovtn-agridata-openculture-not-transport)
- [Non-CKAN sources](#non-ckan-sources)
- [Transport security per host](#transport-security-per-host)
- [Maintainer note](#maintainer-note)

![Five server programs cover the seven portals and the own sites of nine publishers, and a sixth knows the map. tn-opendata-mcp, for datasets and files on any topic, reads the national catalog, the agriculture, transport and culture portals and the Humanitarian Data Exchange. tn-ins-mcp, for official statistics over time, reads the National Institute of Statistics. tn-environnement-mcp reads the Ministry of Environment's inventories. tn-interieur-mcp reads the Ministry of the Interior's road-safety, municipal and administrative-division data. tn-publications-mcp reads the state budget and public debt on the Ministry of Finance's own site, the monthly energy report on the energy ministry's, the wholesale food prices and daily rainfall on the agriculture observatory's, the Central Bank's rates and external debt, public tenders, the statistics institute's trade and census files, what Eurostat and UN Comtrade recorded of Tunisia's trade, and the water cuts that citizens reported to an association. tn-geo-mcp finds the governorate, delegation or sector of a name or of a point, from the units of the 2024 census and the World Bank's outlines, which are inside the program, finds schools, streets, permits, earthquakes and other places in the map services of seven bodies and in files of three of the portals, and reads the height, rain, soil or land cover at a point from the maps of fifteen bodies outside Tunisia. Four more programs, tn-datagovtn-mcp, tn-agridata-mcp, tn-transport-mcp and tn-openculture-mcp, each read one of the first four portals and are meant for debugging that portal.](../assets/diagrams/programs-and-portals.svg)

## Verified CKAN bases

| Portal | Base URL | CKAN version | Datasets |
|---|---|---|---|
| data.gov.tn | `https://catalog.data.gov.tn/api/3/action/` | 2.9.7 | 2,953 (2026-12-21) |
| agridata | `https://catalog.agridata.tn/api/3/action/` | 2.10.4 | 1,167 (2026-12-21) |
| transport | `https://catalogue-data.transport.tn/api/3/action/` | 2.x (unreported) | 136 (2026-08-01; not answering since 2026-10-12, in Tunis either on 2027-01-01) |
| openculture | `http://www.openculture.gov.tn/api/3/action/`, closed by its robots file and not called: see [the open pages](#the-open-pages-of-the-culture-catalogue) | 2.11.7 (2.5.3 until 2026) | 330 (2027-01-02) |
| hdx | `https://data.humdata.org/api/3/action/`, always with `groups:"tun"` | 2.11.7 | 161 on Tunisia (2027-01-01) |

Locale prefixes (`/fr/api/3/action/`) work on the four government portals and are unnecessary. `/en/` returns
404 on data.gov.tn and agridata, because only the `fr` and `ar` locales exist.

## Hosts that are not APIs: do not use

| Host | What it is |
|---|---|
| `http://www.agridata.tn/api/3/action/` | Marketing CMS. Returns **HTTP 200 HTML for every path**, including paths that do not exist, which is worse than a 404 |
| `http://data.transport.tn/api/3/action/` | Portal front-end. Returns 404; the API is on `catalogue-data.transport.tn` |
| `http://www.openculture.gov.tn/apiaction/` | Does not exist (404). A typo for `/api/3/action/` |
| `http://data.industrie.gov.tn/*` | HTTP 503 on every path as of 2026-08-17; cause not observable from outside. The Drupal-with-a-dead-database reading was refuted |
| `http://catalog.industrie.gov.tn` | Resolves (`193.95.63.137`); 301s each of its 20 resource URLs to itself (verified 2026-08-17) |

## CKAN Action API endpoints used

```
status_show      package_search    package_show      resource_show
organization_list  group_list      datastore_search
```

`status_show` is the portal check at startup and every five minutes while a portal is down
([`startup.md`](../06-runbooks/startup.md)). Filtering by tag or publisher is a filter
of `package_search`, not a separate endpoint.

### What the servers never call

`datastore_search_sql` is excluded, because arbitrary SQL from a model is an injection
surface. Do not implement it and do not build a SQL guard for it: a closed surface needs
no guard. It was also broken when the exclusion was decided (HTTP 500 with an HTML
error page on 2026-08-01). Re-tested on 2026-08-17 it works (HTTP 200, `"success": true`);
the exclusion stands, and the reason is the injection surface.

Write operations are excluded family-wide: every CKAN write action, any authenticated
write, and `ajax_rating`. The last is a plain GET on `opendata.interieur.gov.tn` that records
a dataset rating, a write no CKAN-shaped list would catch.

`FORBIDDEN` in [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs)
holds the enumerated list. This page does not repeat it, because a partial copy reads like a
complete one.

### Which tool calls which endpoint

This table is what a maintainer needs when a portal changes. It was last verified against the
tree on 2026-12-18, and for the two geography tools on 2027-01-02. The Requests column is what one call costs at default arguments, so it
shows which tools are cheap to retry and which are not.

The count leaves out one cost. A call to an unavailable portal that has not been checked for
five minutes first starts a `status_show` re-check of it (up to five attempts) and waits up
to three seconds for it. That happens at most once per five minutes per portal, whichever
call or timer gets there first. Every other call to a down portal costs nothing and is
answered at once.

| Tool | Endpoints | Requests |
|---|---|---|
| `list_portals` | none: it reports each portal as last checked; waits up to 3 s for portals still on their first check | 0 |
| `list_themes` | `group_list` | 1 |
| `list_organizations` | `organization_list` | 1 |
| `search_tunisian_open_data` | `package_search`; with a `format` argument, first a `package_search` with `rows=0` that asks the portal how it spells its formats | 1, or 2 with `format` |
| `get_dataset_metadata` | `package_show` | 1 |
| `get_resource_schema` | `resource_show`, `package_show` of the parent for the source terms, then `datastore_search` with `limit=1` | 2–3 |
| `query_tabular_dataset` | `resource_show`, `package_show` of the parent, then `datastore_search` | 2–3 |
| `read_tabular_resource` | on a cache miss or refresh: `resource_show`, `package_show` of the parent, then a **file download** from the resource's own host; on a cached file (24 h): none | 0–3 |
| `read_pdf_resource` | the same as `read_tabular_resource`, for a PDF; the file is held 24 h, so paging a document downloads it once | 0–3 |
| `find_cultural_sites` | `datastore_search` × 5 pinned resources | 5 |
| `find_cultural_events` | `datastore_search` × 4 pinned resources | 4 |
| `find_transport_stops` | `datastore_search` × 5 pinned resources | 5 |
| `list_climate_stations` | `package_search`, then one `datastore_search` **per station** | 1 + n |
| `get_climate_observations` | `package_search`, `datastore_search` for the vocabulary when a `measurement` is named, then `datastore_search` for the rows (up to 5 pages when `from` reaches past the newest 2,000) | 2–7 |
| `find_crop_production_data` | `package_search`, then one `datastore_search` per candidate resource | 1 + up to 25 |
| `find_water_resource_data` | as above | 1 + up to 25 |
| `find_agricultural_cooperatives` | as `find_crop_production_data`, for cooperatives | 1 + up to 25 |
| `find_taxi_lines` | `package_show`, then `datastore_search` × 20 resources | 21 |
| `find_geographic_features` | the files and [map services](#places-and-zones-map-services-and-files) of one category | 1–4, and 0 within a day, or an hour for events |
| `find_geographic_sources` | none: it plans from its own tables | 0 |
| `get_geographic_evidence` | the files, services and grids of the sources it chose, as the two tools around this row | 0–10 for a question without a period, counted for each indicator at eight places against recorded files; up to 60 for twelve months with a second source |
| `read_grid_values` | parts of the [grid files](#values-at-a-point-grids) of one layer | 1–12 for the newest or only map, none for `aquifer-ras-jebel`; up to 120 for twelve months or years |
| `search` | `package_search` on every portal the server fronts, in parallel, each cut off after 20 s | 1 per portal (4 on `tn-opendata-mcp`) |
| `fetch` | a dataset id: `package_show`. A resource id: what `read_tabular_resource` or `read_pdf_resource` does (a PDF is read ten pages unasked) | 1–3 |

The counts are those of a typical cold call. The most requests one call can make, which is
higher where a tool follows pages or a portal grows, is in
[Requests per call](TOOL-REFERENCE.md#requests-per-call).

A `find_cultural_sites`, `find_cultural_events` or `find_transport_stops` listing is held for
five minutes, so the counts above are for a cold call; following `next_offset` reads each pinned
resource once.

### Tools to size before calling at scale

`list_climate_stations` reads each station's own vocabulary, because the stations share a
schema and not a vocabulary: a baked list was wrong for sixteen stations out of seventeen.
`n` is the number of `station-climatique-*` datasets with a DataStore-active resource: 19 in
the 2026-08-03 survey, of which 17 carry the long format. The other two are listed with an
empty `measurements` array and named in a caveat, because dropping them would understate the
portal and returning `[]` silently would misdescribe them. See
`fixtures/ckan/agridata_datastore_schemas.json`.

The agridata discovery tools fetch a schema per candidate because 309 of 360 resources
have a schema shared with nothing else.

The per-item reads of the climate, agridata and taxi tools are cached for 10 minutes and
single-flighted, so ten identical concurrent calls make one set of requests. Each call has
at most 4 in flight and a 20-second budget, and names every read that failed or ran out of
budget with its failure kind. The agridata inspection stops reading schemas once `limit`
tables are collected. The portal client's rate limiter also bounds all of them, and they
report what they did not reach rather than truncating silently.

### Rate limit per portal

The limiter is one bucket per host for the whole process: the API calls and the file
downloads to a portal spend from the same one. Each of the six portals below was measured on
2026-08-06 or 2026-08-15.

| Portal | rps | Evidence |
|---|---|---|
| `catalog.data.gov.tn` | **10** | 24 concurrent tolerated, two runs |
| `www.openculture.gov.tn` | 5 | measured, left low for its 503 history |
| `www.environnement.gov.tn` | 5 | measured, the one host that visibly bends |
| `dataportal.ins.tn` | 2 | measured on a no-work GET; its real calls take minutes |
| `catalog.agridata.tn` | 5 | measured 2026-08-15, one run to concurrency 24 without bending; left at 5 |
| `catalogue-data.transport.tn` | 5 | measured 2026-08-15, the same; the portal has not answered since 2026-10-12 |
| `services-eu1.arcgis.com` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `services5.arcgis.com` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `earthquake.usgs.gov` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `geo.vliz.be` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `ggis.un-igrac.org` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `services.seismofaults.eu` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `maps.effis.emergency.copernicus.eu` | 1 | **unmeasured**: a [map service](#places-and-zones-map-services-and-files), read at most once an hour for each layer |
| `copernicus-dem-30m.s3.eu-central-1.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `deafrica-input-datasets.s3.af-south-1.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `deafrica-services.s3.af-south-1.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `opentopography.s3.sdsc.edu` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `esa-worldcover.s3.eu-central-1.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `io-10m-annual-lulc.s3.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `isdasoil.s3.amazonaws.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `storage.googleapis.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `s3.waw4-1.cloudferro.com` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `cdn.proj.org` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `dmsdata.cr.usgs.gov` | 5 | **unmeasured**: a [store of grid files](#values-at-a-point-grids), on the default |
| `data.worldpop.org` | 1 | **unmeasured**: [grids](#values-at-a-point-grids) on the publisher's own site |
| `rest.emodnet-bathymetry.eu` | 1 | **unmeasured**: [grids](#values-at-a-point-grids) on the publisher's own site |
| `gis.ngdc.noaa.gov` | 1 | **unmeasured**: [grids](#values-at-a-point-grids) on the publisher's own site |
| any other host, `opendata.interieur.gov.tn` included | 5 | **unmeasured**: the default, and never faster |

The request counts above therefore convert to wall-clock time differently per portal.
`find_taxi_lines` at 21 requests and `find_crop_production_data` at up to 26 are the calls
to watch. `tn_http::RateProfile::for_host` holds each number with its evidence or its
explicit absence.

The CKAN client also implements `organization_show` and `group_show`, which no tool calls.

### `datastore_search` parameters in use

- `distinct=true` with a `fields` projection, for `list_climate_stations`: 12 rows back
  instead of 30,768.
- `limit=0`, for the agridata discovery tools: the schema and the row count, no rows.
- `sort=Date desc` with a row cap, for `get_climate_observations`: the cap keeps the
  recent observations instead of an arbitrary window.

Filters are equality and full text only. There are no comparisons: date ranges are
filtered in this process, not upstream, because the SQL endpoint that would provide them
is the one this family refuses to open.

For `get_climate_observations`, a `from` older than the newest 2,000 rows is reached by
`offset` paging of the newest-first listing: up to 5 pages (10,000 rows) in one call, read
one after another, stopping once a row older than `from` has been read. Without `from` one
page is read. Rows are ordered by `Date` then `_id` so pages do not overlap.

The ceiling of 5 pages is provisional: ADR-0006 sets none, and one needs a portal-cost
measurement and the Data Steward's agreement. When the ceiling stops the read, the result
carries `oldest_observation_read`, `window_start_reached: false` and a `window_not_reached`
caveat, which also names the failure kind when an older page did not answer. The rows
already read are kept.

## The open pages of the culture catalogue

Its robots file closes `/api/`, so the programs read these instead (verified 2027-01-02,
[ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)):

| Page | What the programs read from it |
|---|---|
| `http://www.openculture.gov.tn/catalog.jsonld?page=N` | the list, 100 datasets a page, the last changed first. A page is about 0.5 MB and took 1.5 seconds |
| `http://www.openculture.gov.tn/dataset/<number>.jsonld` | one dataset and its files. It takes the dataset's number, not its name |
| `http://www.openculture.gov.tn/datastore/dump/<file>?format=json&limit=N&offset=N` | rows of a table, with the columns and their types. 404 for a file that is no table |
| `http://www.openculture.gov.tn/feeds/group/<theme>.atom?page=N` and `/feeds/dataset.atom?page=N` | the names and themes, when a maintainer records the list with `scripts/record-open-catalogue.py`. No program asks for them |

The file asks for ten seconds between requests. It also closes the search pages (`/dataset?…`), `/dataset/*/history`,
`/dataset/rate/` and `/revision/`.

## DCAT export (data.gov.tn, agridata, openculture, not transport)

`dcat_json_interface` is installed on three of the four government CKAN portals.

DCAT is paginated at 100 datasets per page, so the national catalog still takes about 29
requests. The sizes below are one page each. Use `?page=N` (1-based); a page past the end
returns an empty array. Choose DCAT for standards-compliant metadata, not to save requests.

```
/catalog.jsonld                    612 KB
/catalog.xml                       450 KB
/catalog.ttl                       342 KB
/dcat.json                         194 KB
/api/3/action/dcat_datasets_list   199 KB
```

`/catalog.json` returns 500: do not use it. Gate every endpoint above on the detected
`dcat_bulk` capability (the `dcat_json_interface` extension).

## Non-CKAN sources

### INS statistics: `dataportal.ins.tn`

Plain XML over HTTP on WCF. HTTP only: port 443 resets. POST is required.

```
POST http://dataportal.ins.tn/WebApi/GetData
POST http://dataportal.ins.tn/WebApi/GetStructure
POST http://dataportal.ins.tn/WebApi/GetDataBorders
POST http://dataportal.ins.tn/WebApi/GetDimensionElements
Content-Type: text/xml; charset=UTF-8
```

A `GET` shows whether an operation exists. A real operation returns `Method not allowed` and
a fake one returns `Endpoint not found`, both with HTTP 200. That makes it a smoke test that
sends no POST.

Reference material: `http://dataportal.ins.tn/en/API` (JS-rendered shell) and a 79-page
user guide at `http://dataportal.ins.tn/en/UserGuide/Download` (PDF, 1.7 MB). Neither answered
on 2026-12-21.

State on 2026-12-21, from 23:06 to 23:15 UTC: every POST to `/WebApi/`, on all four operations,
answered `IncorrectRequest`, including a body that is not XML and an empty body. The web pages
`/`, `/en`, `/fr`, `/en/Api` and `/fr/DataAnalysis` answered 403 or 404.
`GET /WebApi/GetStructure` still answered `Method not allowed`, so the `GET` check above passes
while no data can be read. The cause is not in the request
([`REVERIFY-2026-12-21.md` § 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)).
On 2027-01-01 `/`, `/en/Api` and `/fr/DataAnalysis` answered 200 in Tunis and nothing abroad; no POST was
tried in Tunisia ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 4).

While the portal refuses and no cached catalogue is left, `tn-ins-mcp` answers the cube listing
and description from the catalogue it recorded on 2026-08-02
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).

### Environment files: `environnement.gov.tn`

```
https://www.environnement.gov.tn/open-data                              listing page (HTML)
https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/  the 7 xlsx files
https://www.environnement.gov.tn/?type=1533906435                       TYPO3 sitemap (pages only)
```
The path `/fileadmin/Contenu/Open-Data/` returns 403 and is unused.

### Interior: `opendata.interieur.gov.tn`

Custom CakePHP, no API. Named-parameter routes:
```
/fr/datas/index
/fr/datas/index/page:2/sort:Data.created/direction:desc
/fr/datas/index/type:11
/fr/datas/index/categorie:7
```

### Publishers of files: finance, energy, agriculture observatory

`tn-publications-mcp` reads the first two sites whole: a workbook linked from each of the first three pages, the
documents listed on the fourth, and the reports and balances linked from the energy page. On the third site it reads
the wholesale prices and the daily rainfall. All answered 200 on 2026-12-28
([RECON-2026-12-27](../07-reference/RECON-2026-12-27.md)).

```
https://www.finances.gov.tn/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat
https://www.finances.gov.tn/fr/les-indicateurs/ressources
https://www.finances.gov.tn/fr/les-indicateurs/depenses
https://www.finances.gov.tn/fr/telechargement?field_secteur_et_domaines_target_id=75&page=<n>   bulletins
https://www.energiemines.gov.tn/fr/tc/publications/                                            links are relative to /
https://www.onagri.nat.tn/Pluviometrie-journaliere/fr/181?limit=100&page=<n>                    rainfall, the newest on page 1
https://www.onagri.nat.tn/search_3/fr/181?limit=100&titre=<year, or month and year>&page=<n>    rainfall of a year or a month
https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=<n>                  wholesale prices
```

On ONAGRI use `titre=`, not `annee=`, which is ignored for the current year. `titre` finds words side by side
anywhere in the title and ignores accents and capitals: `decembre+2026` finds `25 décembre 2026`, and `1 mars 2026` also finds the 21st
and the 31st. A search that finds nothing answers 200 with a row that says `App.no_results_found`. A page number past
the end returns no entry on the list of prices, and returned the last page again on that of rainfall.
An entry of the prices links its file, or a page `/post/fr/<number>` that links it.

The shared client may reach these three hosts since #564, over HTTPS only and at one request a
second: the finance ministry through the TunTrust anchor, the two others through the ordinary store.
A request may take 60 seconds, and 120 on the energy site.

### Central Bank, procurement, statistics institute, Eurostat, UN Comtrade, water observatory

Read by `tn-publications-mcp` since 1.9.0. Verified on 2027-01-01, the first three from Tunis only
([RECON-2027-01-01](../07-reference/RECON-2027-01-01.md#3-the-central-bank-wwwbctgovtn)).

```
https://www.bct.gov.tn/bct/siteprod/stat_mens_csv.jsp?pilote=PL<table>&cat='0','V<table>001',…&db=<yyyymmdd>&df=<yyyymmdd>&la=
https://www.marchespublics.gov.tn/fr/appels-doffres?draw=1&start=<n>&length=<m>     with X-Requested-With: XMLHttpRequest
https://www.marchespublics.gov.tn/fr/resultats?draw=1&start=<n>&length=<m>          the same
https://www.marchespublics.gov.tn/fr/resultats/Award-<number>
https://www.ins.tn/sites/default/files-ftp3/files/commerce_exterieur/data/commerce_<year>.csv   also nsh.csv, pays.csv
https://www.ins.tn/enquetes/<page of the census or the survey>
https://ec.europa.eu/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?…
https://comtradeapi.un.org/public/v1/preview/C/<A or M>/HS?…
https://www.watchwater.tn/fr/blog/publications/?page=<n>     and the posts it links
```

One request a second to each, over HTTPS. The procurement site goes through the TunTrust anchor, the others through the ordinary
store. A request to the institute may take 120 seconds, because a year of trade weighs 10 MB. The full parameters are in
[MCP-14](../02-server-specs/MCP-14-ins-tn-14.md#2-base-urls-and-files) to
[MCP-17](../02-server-specs/MCP-17-watchwater-tn-17.md#2-base-urls-and-pages) and
[MCP-20](../02-server-specs/MCP-20-partner-trade-records-20.md#2-base-urls-and-endpoints).

### Places and zones: map services and files

Read by `tn-geo-mcp`, for `find_geographic_features` and `get_geographic_evidence`. The services were asked with these addresses on 2027-01-02, and all
answered 200. Terms and robots files are in [GEO-RECON](../07-reference/GEO-RECON-2027-01.md). The full address of each layer,
with its fields, is in [`features.toml`](../../crates/tn-geo-server/resources/features.toml).

```
https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/<service>/FeatureServer/<n>/query?where=1=1&outSR=4326&f=geojson
https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/<service>/FeatureServer/<n>/query?…       the same
https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&eventtype=earthquake&minlatitude=29&…&starttime=1900-01-01
https://geo.vliz.be/geoserver/MarineRegions/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=…&outputFormat=application/json
https://ggis.un-igrac.org/geoserver/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=geonode:tba_map_2025&…
https://services.seismofaults.eu/EFSM20/ows?service=WFS&version=1.0.0&request=GetFeature&typeName=EFSM20:efsm20_cf_top&…
https://maps.effis.emergency.copernicus.eu/effis?service=WFS&version=1.1.0&request=GetFeature&typename=ms:modis.ba.poly&…
```

The first is the municipality of Sousse and the second ETAP, the state oil and gas company. Both hosts are shared by many
organisations, so the program opens the path of these two and no other.

Five files of three portals are downloaded by their own address, without the Action API:

| Layer | Portal | Resource |
|---|---|---|
| Schools | `catalog.data.gov.tn` | `ff93e73a-1b67-4f63-bc9a-0ad4f4043789`, XLS |
| Hill lakes | `catalog.agridata.tn` | `522edfc6-c65d-4159-a879-9ca0f4ea2288`, XLS |
| Rainfall stations | `catalog.agridata.tn` | `f448a7e2-c321-4cf7-9fc1-1cb89556190d`, XLS |
| Cultural centres | `www.openculture.gov.tn` | `be7967a0-b6c6-41d6-9c92-fe525b862751`, CSV |
| Public libraries | `www.openculture.gov.tn` | `ebe893b4-9359-4636-b7c7-26f33cbea37d`, CSV |

A dated copy of each is inside the program and answers when the portal does not. A request may take 60 seconds.

The change of the coast is a table inside the program, and no request is made for it. Its publisher has it in a file of 2.3 GB:
`https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg`. A new version has
[its own steps](../06-runbooks/geo-data.md#the-change-of-the-coast).

### Values at a point: grids

Read by `tn-geo-mcp`, for `read_grid_values` and `get_geographic_evidence`. Each was read on 2027-01-02. Who publishes it, its terms and its robots
file are in [GEO-RECON](../07-reference/GEO-RECON-2027-01.md), and the full address of each number is in
[`grids.toml`](../../crates/tn-geo-server/resources/grids.toml). Twelve hosts serve grid files, and the program asks for a
few kilobytes of a file that can have gigabytes:

| Host | Layers | Path, with what the program fills in |
|---|---|---|
| `copernicus-dem-30m.s3.eu-central-1.amazonaws.com` | `elevation` | `/Copernicus_DSM_COG_10_N<lat>_00_E<lon>_00_DEM/….tif` |
| `deafrica-input-datasets.s3.af-south-1.amazonaws.com` | `elevation-srtm` | `/srtm_dem/srtm_africa.tif` |
| `opentopography.s3.sdsc.edu` | `elevation-aw3d30` | `/raster/AW3D30/AW3D30_global/ALPSMLC30_N<lat>E<lon>_DSM.tif` |
| `cdn.proj.org` | `geoid-height` | `/us_nga_egm08_25.tif` |
| `esa-worldcover.s3.eu-central-1.amazonaws.com` | `land-cover-2020`, `land-cover-2021` | `/v100/2020/map/…_Map.tif`, `/v200/2021/map/…_Map.tif` |
| `io-10m-annual-lulc.s3.amazonaws.com` | `land-cover-yearly` | `/<zone><band>_<year>.tif` |
| `deafrica-services.s3.af-south-1.amazonaws.com` | `vegetation`, `surface-water-yearly` | `/ndvi_anomaly/1-0-0/x<x>/y<y>/<month>--P1M/…`, `/wofs_ls_summary_annual/1-0-0/x<x>/y<y>/<year>--P1Y/…` |
| `s3.waw4-1.cloudferro.com` | `surface-water` | `/swift/v1/global-surface-water/download2024/Aggregated/VER1-5/occurrence/…` |
| `storage.googleapis.com` | `tree-cover`, `evapotranspiration`, `crop-year` | `/earthenginepartners-hansen/GFC-2025-v1.13/…`, `/fao-gismgr-wapor-3-data/DATA/WAPOR-3/MAPSET/…` |
| `dmsdata.cr.usgs.gov` | `rainfall` | `/cogs/fews/chirps_global_month_data/data_<first day>_<last day>.tif` |
| `isdasoil.s3.amazonaws.com` | `soil` | `/soil_data/<property>/<property>.tif` |
| `data.worldpop.org` | `population-2021` | `/GIS/Population/Global_2015_2030/R2025A/2021/TUN/…`, 24 MB, read whole: the site sends no part of a file |

Two services answer for one point. The point is rounded before it is sent:

```
https://rest.emodnet-bathymetry.eu/depth_sample?geom=POINT(<longitude>%20<latitude>)                 sea-depth, three decimals
https://gis.ngdc.noaa.gov/arcgis/rest/services/EMAG2v3/ImageServer/getSamples?geometry=<longitude>,<latitude>&…   magnetic-anomaly, two
```

The layer `aquifer-ras-jebel` comes from inside the program and asks nobody. A month or a place without a file gives a 404
on every one of these stores, and the answer is then `no_file`. How many requests and bytes a series takes is in
[the report](../07-reference/GEO-GRID-CHECK-2027-01-02.md#6-what-a-series-costs).

### Register: `registre.data.gov.tn`

Django, no API. No server is built for it. Same broken TLS chain as data.gov.tn.
```
/fr/inventaire/jeux-de-donnees
/fr/inventaire/jeu-de-donnees/<id>/<slug>
?status=  ?organisme_id=<n>  ?theme_nat=<n>
```
`?page=` is not the pagination parameter and returns 404.

## Transport security per host

| Host | TLS |
|---|---|
| catalog.data.gov.tn, registre.data.gov.tn | HTTPS, **broken chain: pin the Sectigo intermediate** |
| catalog.agridata.tn, www.environnement.gov.tn | HTTPS, valid |
| catalogue-data.transport.tn | HTTPS, valid when last reached (2026-10-05); **443 resets after the ClientHello and 80 times out since 2026-10-12** (`KNOWN-LIMITATIONS.md`) |
| www.openculture.gov.tn | **HTTP only**: 443 resets |
| dataportal.ins.tn | **HTTP only**: 443 resets (refusing every API request on 2026-12-21, see [INS statistics](#ins-statistics-dataportalinstn)) |
| the seven map services | HTTPS, valid on 2027-01-02. The first to expire is `earthquake.usgs.gov`, on 2027-02-27 |
| agridata.tn (apex) | Certificate covers `www.` only |

## Maintainer note

When a portal drifts, update `docs/07-reference/RECON-2026-08.md` first with fresh
evidence, then this file, then the affected per-MCP spec. Five of nine documented
endpoints had already drifted or died before any code was written, so expect drift.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
