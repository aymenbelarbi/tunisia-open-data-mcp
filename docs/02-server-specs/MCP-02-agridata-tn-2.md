# MCP-02 — agridata.tn Agriculture, Water, Fisheries Open Data

`catalog.agridata.tn` publishes the data of Tunisian agriculture: crops, livestock, irrigation, climate
stations, water, fisheries and cooperatives. `tn-agridata-mcp` reads it. This page is for a reviewer or a
contributor: what the portal holds, what the program calls, and why its five domain tools are as they are.

| | |
|---|---|
| Portal | https://catalog.agridata.tn |
| Platform | CKAN 2.10.4 with DataStore and xloader |
| Program | `tn-agridata-mcp`, also one of the five portals of the bundled `tn-opendata-mcp` |
| Server code | `tn-ckan-server`, shared with MCP-01, MCP-04 and MCP-05 and differing from them only by profile; client `tn-ckan-client`, shared with MCP-01 |
| Tools | 16: MCP-01's eleven generic tools plus the five domain tools below ([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)) |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 1,167 datasets and 55 organizations (2026-12-21; 1,164 datasets on 2026-12-11; 1,132 datasets and 43+ organizations on 2026-08-01) |
| DataStore coverage | 284 of 455 sampled resources are DataStore-active, 62% (2026-08) |

![Two paths. A climate question goes to get_climate_observations, which searches the datasets named station-climatique, reads the rows of one station with datastore_search and returns observations with caveats. A crop or water question goes to a finder tool, which searches the portal for datasets on the subject, reads the schema of each DataStore resource through a shared cache, keeps the tables that have a period and an area column and returns their names, columns and row counts. query_tabular_dataset then reads the table you pick.](../assets/diagrams/agridata-reads.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [What the portal publishes](#what-the-portal-publishes)
- [Endpoints and hosts](#endpoints-and-hosts)
- [What the program returns](#what-the-program-returns)
- [What the portal holds, measured on 2026-08-01](#what-the-portal-holds-measured-on-2026-08-01)
- [Limits, security and errors](#limits-security-and-errors)
- [Code, configuration and tests](#code-configuration-and-tests)

## 0.1 Tools: what the spec asked for and what ships

The program is built. The generic tools are those of
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1. Five more belong to this portal, and take no
`portal` argument.

| § 5 asked for | Shipped as | Notes |
|---|---|---|
| `getclimateobservations` | `list_climate_stations` + `get_climate_observations` | Two tools, because a station's name on the portal has 60 characters and nobody can guess it |
| `getcropproduction` | `find_crop_production_data` | Returns which tables are queryable, with their real columns, rather than normalised records (see "Why crop and water return tables rather than records") |
| `getwaterresources` | `find_water_resource_data` | Same shape, same reasoning |
| `listagriculturalcooperatives` | `find_agricultural_cooperatives` | See "Why the cooperatives tool ships" |

284 of 455 sampled resources can be queried as rows (62%), the best share in the family. The portal types every
value as text, numbers included.

### How the climate and table tools read the portal

![An activity diagram. The tool reads the newest 2,000 rows of the station. Without a start date it answers from them. With one it reads older pages, until it meets a row older than the start, the station has no more rows, or five pages are read. After five pages it says that the window was not reached.](../assets/diagrams/climate-pages.svg)

| `get_climate_observations` | |
|---|---|
| A window the five pages did not reach | `window_start_reached: false`, `oldest_observation_read`, and a caveat. Never shown as complete (#188). The five is provisional |
| A value that is not a number | left out, and counted in `unparseable_values` over the rows of the window (#283) |
| A `Date` that is not a date | counted in `unreadable_dates` |
| `from` and `to` | compared as dates, not as text (#314) |
| The time zone | not known: neither the portal nor a recorded answer states one. Times are compared as written. A final `Z` is accepted, not converted, and named in a caveat (#283) |
| The list of stations | one request of 100 datasets. If the portal holds more, both climate tools say so, and so does a "station not found" error (#283) |

| The table finders and `list_climate_stations` | |
|---|---|
| Read | one DataStore resource per item, each kept for 10 minutes |
| Together | at most 4 at once, 20 seconds in all. The 4 is provisional (#144) |
| If a read fails | the call returns what came, and names each read that did not with its kind of failure (#160) |
| Return | at most `limit` tables (1 to 25, 10 unasked), then page by `offset`. They stop once they have `limit` |

The code is in `crates/tn-ckan-server/src/climate.rs` and `agri.rs`.

### Why the climate tools need no resource map

183 queryable resources have 151 different schemas. The datasets named `station-climatique-*` all have one:
`Date, nom_ar, nom_fr, unite, valeur`, every column typed `text`. So a station is found by its name when the
tool is called, and no list of stations has to be kept.

### One schema is not one vocabulary

The stations use the same columns and different names. Measured on 2026-08-03 over every station that answered:

| | |
|---|---|
| Different measurements | 27 |
| Per station | 2 to 13 |
| Stations that say `Température` / `HC Air temperature` / both | 8 / 5 / 0 |
| Stations that a list of twelve names, taken from one of them, described correctly | 1 of 17 |
| Real measurements that list would have refused | 15, among them `Air pressure`, `Température`, `Rayonnement solaire` |

| So | |
|---|---|
| Names are read from the station's own rows | `datastore_search?fields=nom_fr,unite&distinct=true` answers in 12 rows out of 30,768 |
| A name nobody knows is passed on, not refused | "no rows for that here" is something the code can know; "the portal does not record that" is not (#40) |
| Every unit of a name is returned | `Température` and `Point de Rosée` come in `°C` and `°c`; `Pression atmosphérique` in `hPa` and `mm/j`, a unit of rain. The reader sees the contradiction |

### Why crop and water return tables rather than records

The spec asked for one `CropProductionRecord` and one `WaterResourceRecord`. Measured on 2026-08-03 over every
queryable resource matching `production`, `eau`, `barrage` or `peche`:

| | |
|---|---|
| Resources | 360 |
| Different schemas | 309 |
| Largest group with one schema | 12 resources, 187 rows |
| Crop and unit | written in column names: `Production lait bovin (tonne)`, `Amande_production_tonne`, `lmsHt lmbdhwr@ mn lqmH lSlb` |
| Years | as columns, in several tables |

One record would need 309 mappings, most of them for one resource, and would drop in silence what it could not
map. So the two tools return the tables that can be queried, with their real columns and row counts, and
`query_tabular_dataset` reads the one you pick.

| A table is offered when it is | |
|---|---|
| queryable and not empty | |
| has a column for the period and one for the area | 178 of the 360, held by a test on the recorded file |

No list of resources is pinned: the fifteen largest hold barely half the rows, and a title is a poor guide
(`la-production-des-cereales` would be filed under water, because its columns mention irrigation).

### Why the cooperatives tool ships

| Question | Answer |
|---|---|
| Which word finds them? | `mutuelle`, not `cooperative`: the portal calls them SMSA, Sociétés Mutuelles de Services Agricoles |
| How many? | 14 datasets over 13 of 24 governorates on 2026-08-17; 16 with the four words the tool uses |
| Is it national? | no, and every result says so and names the body behind each table |
| What is left out? | `GDA`, Groupements de Développement Agricole: another legal form, which would take 16 datasets to 37 |

`decisions_live.rs` counts again what these decisions rest on (#61,
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) § MCP-02).

### Evidence

| File | Holds |
|---|---|
| `fixtures/ckan/agridata_datastore_schemas.json` | the climate tables |
| `fixtures/ckan/agridata_domain_schemas.json` | the crop and water tables |

`./scripts/survey-portal.sh agridata`, or the live test `agridata_survey`, makes both again.

## What the portal publishes

| A user asks | The tool |
|---|---|
| What was olive production in this governorate that year? | `find_crop_production_data`, then `query_tabular_dataset` |
| Rainfall at this station? | `list_climate_stations`, then `get_climate_observations` |
| Irrigated areas by delegation? Water volumes of a region? | `find_water_resource_data`, then `query_tabular_dataset` |
| Which datasets concern fisheries? | `search_tunisian_open_data` |

| It does not | |
|---|---|
| write to the portal | |
| read pictures | a PDF is read only if it has text; a scan is refused |
| promise weather in real time | |

## Endpoints and hosts

| Address | Result |
|---|---|
| `https://catalog.agridata.tn/api/3/action/` | the one to use |
| `https://catalog.agridata.tn/fr/api/3/action/` | 200 as well |
| `https://catalog.agridata.tn/en/api/3/action/` | 404 |
| `http://www.agridata.tn/api/3/action/` | not an API: this site answers HTTP 200 with HTML for every path, even one that does not exist. Worse than a 404, because a client sees a success |
| `https://agridata.tn` | TLS fails: its certificate covers `www.` only |

| CKAN action | For |
|---|---|
| `package_search`, `package_show`, `resource_show` | datasets and resources |
| `organization_list`, `organization_show` | publishers |
| `group_list`, `group_show` | themes |
| `datastore_search` | climate rows (`Date`, `nom_fr`, `unite`, `valeur`), and the crop, water and cooperative tables |
| `datastore_search_sql` | never called: [MCP-01](./MCP-01-data-gov-tn.md) § 2 |

## What the program returns

![A class diagram. Observations holds the station, the count that matched, the next offset, the measurements of the station, and how many values and dates could not be read, with the oldest observation that was read. It has many Observation rows: when it was observed, what was measured, the unit and the value as a number.](../assets/diagrams/climate-answer.svg)

| Point | Rule |
|---|---|
| A climate reading | one row for one measurement, because the stations share no vocabulary. One wide row with temperature, humidity and wind was specified and is not what ships |
| Crop and water | tables and their columns. `CropProductionRecord` and `WaterResourceRecord` do not exist |
| A number stored as text | becomes a number; the rest are counted |
| Resource map | none for this portal. Schemas are read when a tool is called, and a column that cannot be matched is named in a caveat |
| Cache | climate rows, metadata and DataStore rows are read each time. Only the schemas and vocabularies read by the finders are kept, for 10 minutes |

The records of the catalogue itself are those of [MCP-01](./MCP-01-data-gov-tn.md#3-data-model).

## What the portal holds, measured on 2026-08-01

Readings of the same day were there. Three resources were checked:

| Resource id | Content |
|---|---|
| `257e23dd-c58c-462b-ab52-d75a02c4980e` | DeltaT, °C |
| `858f385d-88dc-43c5-864f-de2774efb856` | Température, °c |
| `8db5d2d8-586a-4dd3-bedd-9690295b6fe3` | Solar radiation, W/m2 |

| | |
|---|---|
| Climate tables | `_id, Date, nom_ar, nom_fr, unite, valeur`, every value typed `text` |
| Datasets by word | `production` 387, `eau` 104, `pluviometrie` 92, `barrage` 77, `peche` 66, `climat` 17 |
| Files by format | XLSX 775, CSV 168, XLS 143, PDF 66, GeoJSON 11 |
| Publishers | 24 regional `crda-*` units, and national directorates: `dgacta`, `dgre`, `dgf`, `dgeda`, `avfa`, fisheries, production |
| Themes | `donnees-climatiques`, `pluviometrie`, `barrages`, `eau-potable`, `production-agricole`, `foret` and others |
| Rows | not everywhere: the three CSV files of `station-climatique-sousse-chott-meriam-dgacta` have `datastore_active: false`. Check before a query |

The survey is in the two files named under [Evidence](#evidence).

## Limits, security and errors

| Subject | Rule |
|---|---|
| Access | public, read-only, no key |
| Rate | 5 req/s, burst 10. Measured on 2026-08-15 and left there (`crates/tn-http/src/rate.rs`) |
| Hosts | `catalog.agridata.tn`, and the shared list for files (`crates/tn-http/src/allowlist.rs`). `www.agridata.tn` and `agridata.tn` are refused by name |

| Situation | Outcome |
|---|---|
| A station or a measurement matches several | an error that lists them |
| The period or the area column cannot be told | the table is left out, not guessed |
| An empty dataset | not an error |
| The schema changed on the portal | said in the answer |

## Code, configuration and tests

| Subject | |
|---|---|
| Code | `tn-ckan-server` serves all five CKAN portals. `agri.rs` and `climate.rs` hold this portal's subjects. Inventory: [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4 |
| Variables | none for this portal. `TNAGRIDATA_RPS`, `TNAGRIDATA_CACHE_TTL_SECS` and `TNAGRIDATA_RESOURCE_MAP_PATH` were asked for and do not exist ([why](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)). Those that exist: [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment) |
| Tests | recorded answers (`fixtures/ckan/agridata*`), the surveys of the crop, water and climate tables, and live tests behind `live-tests`, `agridata_survey` among them |
| Deployment | one static program, over stdio unless told otherwise, with no database. Cache: [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) |

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
