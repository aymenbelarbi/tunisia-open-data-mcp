# Portal Matrix

This page compares every portal of the family on one row: what software it runs, whether it
answers, how many datasets it holds and what the main risk is. It serves the user who
wants to know why a portal is unavailable and the operator who must plan around it. The
portals were first recorded on 2026-08-01
([`RECON-2026-08.md`](../07-reference/RECON-2026-08.md)). Reachability was re-probed for
every portal on 2026-12-21, and the dataset counts of data.gov.tn, agridata and
openculture were re-measured, as were the 210 interior pages and the 7 environment files
([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md)). Every other figure
carries the date it was measured; REVERIFY-2026-12-21 § 9 lists what was not re-measured and why.
On 2027-01-01 every source was asked from Tunis and from abroad at the same time
([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md)), and the column "Reachable" says what differed.

![Five server programs cover the seven portals and the own sites of nine publishers, and a sixth knows the map. tn-opendata-mcp, for datasets and files on any topic, reads the national catalog, the agriculture, transport and culture portals and the Humanitarian Data Exchange. tn-ins-mcp, for official statistics over time, reads the National Institute of Statistics. tn-environnement-mcp reads the Ministry of Environment's inventories. tn-interieur-mcp reads the Ministry of the Interior's road-safety, municipal and administrative-division data. tn-publications-mcp reads the state budget and public debt on the Ministry of Finance's own site, the monthly energy report on the energy ministry's, the wholesale food prices and daily rainfall on the agriculture observatory's, the Central Bank's rates and external debt, public tenders, the statistics institute's trade and census files, what Eurostat and UN Comtrade recorded of Tunisia's trade, and the water cuts that citizens reported to an association. tn-geo-mcp finds the governorate, delegation or sector of a name or of a point, from the units of the 2024 census and the World Bank's outlines, which are inside the program, finds schools, streets, permits, earthquakes and other places in the map services of seven bodies and in files of three of the portals, and reads the height, rain, soil or land cover at a point from the maps of fifteen bodies outside Tunisia. Four more programs, tn-datagovtn-mcp, tn-agridata-mcp, tn-transport-mcp and tn-openculture-mcp, each read one of the first four portals and are meant for debugging that portal.](../assets/diagrams/programs-and-portals.svg)

## Portal by portal

| MCP | Source type | Reachable | Datasets | DataStore | Stateful cache | Main risk | Default stance |
|---|---|---|---|---|---|---|---|
| MCP-01 data.gov.tn | CKAN 2.9.7 | In Tunisia yes, TLS pin needed; **abroad no** on 2027-01-01, yes on 2026-12-21 | 2,953 (2026-12-21) | 4.1% (2026-12-21) | Low | broken cert chain; file-heavy catalog | **Core server** |
| MCP-02 agridata | CKAN 2.10.4 | **No, its certificate expired on 2026-12-26** (last asked 2027-01-01); answered on 2026-12-21 | 1,167 (2026-12-21) | 62% (2026-08) | Medium | resource-map drift | Reuse CKAN core |
| MCP-03 INS | Prognoz POX/XML | **In Tunisia its pages answer, over HTTP only; whether its data requests do was not tried** (2027-01-01). **Abroad, no**: every request was refused from 2026-12-11 on, and none was answered on 2027-01-01 (REVERIFY-2026-12-21 § 2, § 10, § 11; REVERIFY-2027-01-01 § 1). `tn-ins-mcp` then lists and describes the cubes, from the catalogue recorded on 2026-08-02 | 78 cubes (2026-08-01) | n/a | Medium | XML parsing; an unrecognised dimension id returns the whole 29 MB cube as `Success` | Separate adapter |
| MCP-04 transport | CKAN (host corrected) | **No, TLS reset after ClientHello since 2026-10-12; last answered 2026-10-05** (#66); no answer in Tunis either on 2027-01-01 | 136 (2026-08-01) | partial | Medium | unreachable; malformed upstream tables | CKAN + local index; tools say there is no fallback |
| MCP-05 openculture | CKAN 2.11.7 (2.5.3 until 2026), read by its open pages | Yes, **HTTP only** | 330 | partial | Medium | No TLS; its robots file closes the interface | CKAN core + [open pages](ENDPOINT-REFERENCE.md#the-open-pages-of-the-culture-catalogue) |
| MCP-19 hdx | CKAN 2.11.7 | Yes | 161 on Tunisia (2027-01-01) | none: row queries need an account | Low | files of 63 datasets cover other countries too | Reuse CKAN core, in `tn-opendata-mcp` only |
| MCP-06 interieur | Custom CakePHP | **Yes**; the 2026-08-15 failure came from this project's own TLS profile | 210 (2026-08-17, and again 2026-12-21) | none | Medium | TCP resets; HTML drift; a GET path records state | **`tn-interieur-mcp`** (#33) |
| MCP-07 environnement | TYPO3 static files | In Tunisia yes; **abroad no** on 2027-01-01, yes on 2026-12-21 | 7 files (2026-12-21) | n/a | Low | parser/file safety | Shared `tabular` crate |
| MCP-08 industrie | down; cause not observable | **No, HTTP 503** on every path since 2026-08-17, in Tunis too on 2027-01-01 | 0 | n/a | n/a | portal offline | **Parked** |
| MCP-09 registre | Django | **Intermittently**: 502 about four times in five; 502 on 2026-12-11 and again on 2026-12-21, and in Tunis on 2027-01-01. Was transport failure after 5 attempts on 2026-08-03 (RECON § 6.2) | **6 (3 test, 0 open)** (2026-08-17) | none | Low | 502s; near-zero content | **No server built**, issue #34 |
| MCP-10 openbaladiati | WordPress, now a sixteen-post affiliate blog | Yes, no dataset API (137 REST routes, none for datasets, 2026-12-11 and 2026-12-21); `data.openbaladiati.tn` and `catalog.openbaladiati.tn` do not resolve (2026-12-21), and `app.openbaladiati.tn` serves none of the 294 resources the national catalogue lists on it | 1,194 harvested resources on the national catalogue, all dead (12 of 12 sampled answered 404, 2026-08-17) | n/a | n/a | no machine interface, no municipal content | **Parked**: no server; both hosts are off the allowlist (#209) |

## Publishers of files and of tables

`tn-publications-mcp` reads them all. The first three were examined on 2026-12-27 and 2026-12-28
([RECON-2026-12-27](../07-reference/RECON-2026-12-27.md)), the others on 2027-01-01
([RECON-2027-01-01](../07-reference/RECON-2027-01-01.md)).

| Site | Source type | Reachable | Files | Newest | Main risk |
|---|---|---|---|---|---|
| `www.finances.gov.tn` | Drupal, files on pages | In Tunisia yes, with the TunTrust anchor; **abroad no** on 2027-01-01, yes on 2026-12-28 | 6 XLS (read), 186 PDF: 143 monthly bulletins (seven tables read, from 2018 on), 20 half-yearly reports (text) and 23 others (not read); on two more lists 32 finance laws and 82 debt brochures (text) | budget law of 2026; bulletin of December 2025 | no 2026 bulletin; a year written in several ways |
| `www.energiemines.gov.tn` | TYPO3, files on one page | In Tunisia yes; **abroad no** on 2027-01-01, yes on 2026-12-28 | 86 monthly PDF and 22 on yearly balances | October 2026; balance of 2025 | tables inside PDF; slow on some days |
| `www.onagri.nat.tn` | own PHP, lists and a search | Yes | 4,051 rainfall reports, all but two PDF (two tables of a full report, and text); 46 months of wholesale prices in HTML since July 2021 (read) | 28 December 2026; July 2026 | missing days; prices stop in July 2026 |
| `www.bct.gov.tn` | own JSP, tables with an export | In Tunisia yes; **abroad no**, HTTP 500 | nine tables (read) | rates of 28 December 2026 or later; external debt of June 2026 | undocumented export; figures revised |
| `www.marchespublics.gov.tn` | own site, a JSON feed behind its lists | In Tunisia yes, with the TunTrust anchor; **abroad no** | 97,304 tenders and 57,795 results (read) | January 2027 | undocumented feed; names of persons, left out |
| `www.ins.tn` | Drupal, files on pages | In Tunisia yes; **abroad no** | 7 yearly trade files (read), 108 files of the census and the survey (workbooks as text; archives not read) | trade of 2026 | workbooks never opened by this project |
| `ec.europa.eu` | Eurostat's JSON interface | Yes | one dataset, `DS-045409` (read) | October 2026 | none known |
| `comtradeapi.un.org` | UN Comtrade's preview interface | Yes | goods, yearly and monthly (read) | depends on the country | few questions in a row without a key; data may not be passed on |
| `www.watchwater.tn` | an association's own site, posts | Yes | 73 posts on the alerts of a month or a year (text) | November 2026 | not official; some months missing; some figures in pictures |

## Map services

`tn-geo-mcp` reads them, and keeps a layer for a day, or for an hour when it lists events. All answered from abroad on
2027-01-02. None was asked from Tunisia. What each states about reuse is in [GEO-RECON](../07-reference/GEO-RECON-2027-01.md).

| Service | Whose | Interface | Layers read | Records | Main risk |
|---|---|---|---|---|---|
| `services5.arcgis.com` | the municipality of Sousse | ArcGIS, GeoJSON | 7 | 4,626 | one city; schools and facilities last edited in 2022; no terms stated |
| `services-eu1.arcgis.com` | ETAP, the state oil and gas company | ArcGIS, GeoJSON | 3 | 101 | no terms stated; the northern open blocks are missing |
| `earthquake.usgs.gov` | US Geological Survey | FDSN event service | 1 | 883 | small and early earthquakes are missing |
| `geo.vliz.be` | Flanders Marine Institute | WFS | 1 | 4 | not for legal use |
| `ggis.un-igrac.org` | IGRAC, a UNESCO centre | WFS | 1 | 3 | no terms stated |
| `services.seismofaults.eu` | authors of EFSM20 | WFS | 1 | 6 | a model of 2020, not a survey |
| `maps.effis.emergency.copernicus.eu` | EFFIS, European Union | WFS | 1 | 1,074 | burnt areas seen by satellite; small fires are missing |

The change of the coast is not in this table, because no program asks for it: its file, in a store of Digital Earth Africa, has
2.3 GB, and its summary for Tunisia is recorded ([runbook](../06-runbooks/geo-data.md#the-change-of-the-coast)).

Each layer here, and each grid below, is compared with its publisher every Monday
([what is asked and what a difference means](../06-runbooks/smoke-tests.md#maps-and-grids)).

## Stores of grids

`tn-geo-mcp` reads the cell at one point out of these, for `read_grid_values` and `get_geographic_evidence`. All answered from abroad on 2027-01-02.
None was asked from Tunisia. None belongs to a Tunisian body. Terms are in
[GEO-RECON](../07-reference/GEO-RECON-2027-01.md), and addresses in the
[endpoint reference](ENDPOINT-REFERENCE.md#values-at-a-point-grids).

| Layer | Whose | How it is read | Cell | Main risk |
|---|---|---|---|---|
| `elevation`, `elevation-srtm`, `elevation-aw3d30` | ESA; NASA and USGS; JAXA | parts of files | 30 m | roofs and trees count as ground |
| `geoid-height` | US National Geospatial-Intelligence Agency | parts of one file | 4.6 km | not a survey; it turns a GPS height into one above the sea |
| `sea-depth` | EMODnet, European Commission | a service, for one point | 115 m | the page of terms refuses programs |
| `land-cover-2020`, `land-cover-2021` | ESA | parts of files | 10 m | two methods: the years cannot be compared |
| `land-cover-yearly` | Impact Observatory | parts of files | 10 m | one cell that changes can be an error |
| `tree-cover` | University of Maryland | parts of files | 30 m | the map does not say why trees were lost |
| `vegetation`, `surface-water-yearly` | Digital Earth Africa | parts of files | 30 m | a year of months takes half a minute |
| `surface-water` | Joint Research Centre | parts of files | 30 m | water narrower than a cell is missed |
| `rainfall` | University of California, served by USGS | parts of files | 5 km | an estimate over 25 km², not a gauge |
| `evapotranspiration`, `crop-year` | FAO | parts of files | 100 m | computed, not measured |
| `aquifer-ras-jebel` | UNESCO | inside the program | 240 m | one study of one aquifer |
| `population-2021` | University of Southampton | one file, whole | 100 m | a model, not a count |
| `soil` | iSDA | parts of files | 30 m | a model, not a sample of the place |
| `magnetic-anomaly` | NOAA | a service, for one point | 3.7 km | no terms stated |

## How current the reachability column is

**Reachability is as of the last recorded probe** and changes between probes. MCP-06 and
MCP-09 answered during the first reconnaissance pass on 2026-08-01 and stopped answering
from the development network by 2026-08-03; `RECON-2026-08.md` § 6.2 records transport
failure after five attempts for both. MCP-06's failure came from this client's TLS profile,
and MCP-09 is a portal that answers 502 most of the time. Transport has not answered at
all since 2026-10-12. The column says what the last probe said, and from where, because eight sites answered only
inside Tunisia on 2027-01-01. A portal that nothing could reach is never marked "Live".

## What the robots files say

A robots file is read before the first request to a host ([the rule](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)).
On 2027-01-01 the files of 90 Tunisian public sites were read, most of them by a probe in Tunis:

| What the file says | Sites |
|---|---|
| There is none, so nothing is closed | 67 |
| Ordinary rules, which leave the public pages open | 16 |
| The path of the catalogue's interface is closed to every program: `catalog.data.gov.tn`, `catalog.agridata.tn`, `openculture.gov.tn` | 3 |
| The whole site is closed. It is not read and is not named here | 1 |
| No answer | 3 |

The three catalogues stay, by the owner's decision of 2027-01-01, until another way to their data is found (#692). It was
found for the culture catalogue, which is read by its open pages since 2027-01-02
([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)). Each
site's file is in [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md#8-robots-files).

## What the matrix shows

The CKAN portals are data.gov.tn, agridata, transport, openculture and the Humanitarian Data Exchange. They share one client.
Transport has not answered since 2026-10-12, so three of them answer. Those three run three
different CKAN versions (2.9.7, 2.10.4 and 2.11.7; openculture upgraded from 2.5.3 between
2026-08 and 2026-12-11), and agridata and transport do not report theirs. Capability
detection at runtime is required, because version assumptions are not safe.

The national catalog harvests the sector portals. `catalog.data.gov.tn` already carries 280
industrie, 232 openculture, 148 transport and 43 agridata datasets, which is why MCP-08 and
MCP-10 can be parked without losing their content.

DataStore coverage varies by an order of magnitude: 4.1% on the national catalog (2026-12-21)
against 62% on agridata (2026-08). A tool checks each resource, not each portal, and degrades to file
reading or a download link.

Openculture and INS serve no HTTPS at all. This is a documented constraint that operators
must see.

Three portals are measurably flaky. Registre returned 502 on about 10 consecutive attempts,
interieur resets TCP connections and rejects HEAD, and INS returned a transient DNS failure.
Retry with backoff is a baseline requirement, and live tests stay out of the local gate.

The registre row says "transport failure after 5 attempts" on purpose. Five was the shared
default, and a host that fails in correlated bursts needs a longer window, not more attempts
crammed into one. `RetryPolicy::for_host` gives it eight attempts with a 20-second ceiling,
roughly a 32-second window against the default's eight, so the budget is no longer a
compromise with the portals that answer. This is unvalidated against the live host: nothing
in this workspace fetches registre. See `crates/tn-http/src/retry.rs`.

## What follows for each kind of server

- Stateless CKAN servers are the easiest to support and carry the most data.
- File and inventory servers need stronger refresh discipline and must never present a
  partial crawl as complete.
- Dead or API-less portals fail closed and are served through the national catalog where
  possible.
