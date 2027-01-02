# MCP-21 — the geography of Tunisia

`tn-geo-mcp` answers where things are: which governorate and delegation hold a point, what a unit is called, coded and
made of, which schools, permits or earthquakes are near a point or in a unit, and how high, wet, green or built-up the
ground is at a point. For a question that several sources could answer, it picks one by written rules, checks it against
another and says how sure the answer is. This page says what the program serves and from which data. It is written for the person who builds
it or reviews it.

| | |
|---|---|
| Status | **Built** ([#743](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/743), [#749](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/749), [#755](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/755), [#773](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/773), [#774](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/774)), in no release yet |
| Publishers | Institut National de la Statistique, for the units. World Bank, for their outlines. Eleven more for places and seventeen sources of grids: [section 2](#2-where-the-data-comes-from) |
| Sites | For units and points: none, the data is recorded inside the program. For places: three CKAN portals, of which only files are read, seven map services, and the coast, which is recorded. For grids: fourteen stores and sites |
| Tier | none. A tier ranks a portal, and this program has none |
| Program | `tn-geo-mcp` |
| Evidence | [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md), [`GEO-BOUNDARY-CHECK-2027-01-02.md`](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) and [`GEO-GRID-CHECK-2027-01-02.md`](../07-reference/GEO-GRID-CHECK-2027-01-02.md), [`GEO-DATA-QUALITY.md`](../07-reference/GEO-DATA-QUALITY.md) |
| Recorded files | [`crates/tn-geo/data/`](../06-runbooks/geo-data.md#what-is-recorded) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Where the data comes from](#2-where-the-data-comes-from)
- [3. How a question is answered](#3-how-a-question-is-answered)
- [4. Data model](#4-data-model)
- [5. Query patterns](#5-query-patterns)
- [6. Tools](#6-tools)
- [7. Access, limits and security](#7-access-limits-and-security)
- [8. Errors](#8-errors)
- [9. Code layout](#9-code-layout)
- [10. Tests](#10-tests)
- [11. Deployment](#11-deployment)
- [12. What is still open](#12-what-is-still-open)

## 1. Who asks what

| Question | Tool |
|---|---|
| How much did it rain at Sbikha in November 2026, and is that sure? Is the shore at Hammamet retreating? How many people live in the medina of Sousse, and does a satellite estimate agree? | `get_geographic_evidence` |
| Which source would you use for the land cover of this field, and why not another? | `find_geographic_sources` |
| Which delegation is the point 35.83, 10.64 in? | `find_containing_areas` |
| What is the code of El Jem? Which delegation is the sector Ksibet Ech-Chatt in? | `find_administrative_areas` |
| Which delegations does Sousse have, and which were created since 2015? | `find_administrative_areas` with `within` |
| Which schools are within 2 km of this point? Who holds the oil and gas permits of Kébili? Where did the earth shake near Gafsa since 2020? | `find_geographic_features` |
| How high is this hill? How much did it rain at Kairouan each month of 2025? Is the soil at this farm acid? What covered this field in 2018 and in 2025? | `read_grid_values` |
| How good are these outlines, and who drew them? What is there on the map of Sousse? | `list_geographic_layers` |

An assistant that has an address and no point has to get the point elsewhere. This program does not turn an address
into a point ([ADR-0030](../05-architecture/decisions/ADR-0030-geographic-questions.md)).

## 2. Where the data comes from

### Recorded: units and outlines

There is no base URL and no endpoint: a server never reads these files from their publishers. A maintainer does, with
the programs of the [runbook](../06-runbooks/geo-data.md), and the result is compiled in
([ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md)).

| Data | Recorded from | Verified |
|---|---|---|
| 24 governorates, 279 delegations and 2,082 sectors, with French and Arabic names | the workbook "Population par secteur, âge et sexe" of the 2024 census, on `www.ins.tn` | [GEO-RECON § 7](../07-reference/GEO-RECON-2027-01.md#7-files-behind-the-figures) |
| The decree behind each of the 15 delegations created since 2015 | the official gazette | [GEO-RECON § 13](../07-reference/GEO-RECON-2027-01.md#13-acts-and-lists-behind-the-administrative-units) |
| The outlines of the 279 delegations | World Bank Global Administrative Divisions, level 2 | [GEO-RECON § 7](../07-reference/GEO-RECON-2027-01.md#7-files-behind-the-figures), [boundary check](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) |
| The change of the coast from 2000 to 2025, for 3,782 places about 1 km apart | Digital Earth Africa Coastlines, version 0.4.4. Its file has 2.3 GB, too much to read for a question | 2027-01-02, [runbook](../06-runbooks/geo-data.md#the-change-of-the-coast) |

Publisher, edition, terms and changes of each set are in [`DATA-NOTICES.txt`](../../DATA-NOTICES.txt).

### Read when asked: places

Twenty layers in 19 categories, and the recorded coast as the twentieth category. The exact address, the columns and the limits of each are in
`crates/tn-geo-server/resources/features.toml`, and the day each was last counted is in `looked_on` there.

| Source | Base address | Protocol | Layers | Verified |
|---|---|---|---|---|
| Ministry of Education | `https://catalog.data.gov.tn` | one XLS file, no Action API | schools | 2026-12-25 |
| Ministry of Agriculture | `https://catalog.agridata.tn` | two XLS files, no Action API | hill lakes, rainfall stations | 2026-12-25 |
| Ministry of Culture | `http://www.openculture.gov.tn` | two CSV files, no Action API | cultural centres, public libraries | 2026-12-25 |
| Municipality of Sousse | `https://services5.arcgis.com/jrt7qLvyaz5L9bhT/` | ArcGIS feature services, GeoJSON | schools, public facilities, green spaces, quarters, streets, shared-taxi stations, zones of the plan of 2008 | 2027-01-02 |
| ETAP, the state oil and gas company | `https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/` | ArcGIS feature services, GeoJSON | permits, concessions, open blocks | 2027-01-02 |
| US Geological Survey | `https://earthquake.usgs.gov/fdsnws/event/1/query` | FDSN event service, GeoJSON | earthquakes | 2027-01-02 |
| Flanders Marine Institute | `https://geo.vliz.be/geoserver/MarineRegions/wfs` | WFS 2.0.0 | maritime zones | 2027-01-02 |
| IGRAC, a UNESCO centre | `https://ggis.un-igrac.org/geoserver/ows` | WFS 1.0.0 | aquifers shared with a neighbour | 2027-01-02 |
| The fault model EFSM20 (Basili and others), made for the European seismic hazard model | `https://services.seismofaults.eu/EFSM20/ows` | WFS 1.0.0 | faults | 2027-01-02 |
| EFFIS, of the Copernicus programme | `https://maps.effis.emergency.copernicus.eu/effis` | WFS 1.1.0 | burnt areas | 2027-01-02 |

Terms, limits and robots files of each are in [GEO-RECON](../07-reference/GEO-RECON-2027-01.md). The national and
agriculture portals are silent from abroad on some days ([runs](../07-reference/WAYS-IN-2027-01-02.md#1-what-the-weekly-run-reached)),
and the culture portal has answered 503 on others, so the five national files have a dated copy inside the program
([ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md)).

### Read when asked: values of a grid

Nineteen layers with 34 numbers. Each is a file of cells, one number a cell, that its publisher keeps in an open store.
The address rule, the numbers and the limits of each are in `crates/tn-geo-server/resources/grids.toml`. All were compared
with another reader on 2027-01-02 ([report](../07-reference/GEO-GRID-CHECK-2027-01-02.md)). None is from a Tunisian public body,
because no open grid of one was found.

| Question | Layers | Publisher | Base address |
|---|---|---|---|
| Height of the ground | `elevation`, `elevation-srtm`, `elevation-aw3d30` | European Space Agency; NASA, a copy by Digital Earth Africa; JAXA, a copy by OpenTopography | `https://copernicus-dem-30m.s3.eu-central-1.amazonaws.com`, `https://deafrica-input-datasets.s3.af-south-1.amazonaws.com`, `https://opentopography.s3.sdsc.edu` |
| Height of the sea's level | `geoid-height` | US National Geospatial-Intelligence Agency, served by PROJ | `https://cdn.proj.org` |
| Depth of the sea | `sea-depth` | EMODnet | `https://rest.emodnet-bathymetry.eu/depth_sample` |
| What covers the ground | `land-cover-2020`, `land-cover-2021`, `land-cover-yearly` | European Space Agency; Impact Observatory with Esri and Microsoft | `https://esa-worldcover.s3.eu-central-1.amazonaws.com`, `https://io-10m-annual-lulc.s3.amazonaws.com` |
| Trees and their loss | `tree-cover` | University of Maryland | `https://storage.googleapis.com/earthenginepartners-hansen` |
| How green it is | `vegetation` | Digital Earth Africa | `https://deafrica-services.s3.af-south-1.amazonaws.com/ndvi_anomaly` |
| Open water | `surface-water`, `surface-water-yearly` | Joint Research Centre; Digital Earth Africa | `https://s3.waw4-1.cloudferro.com/swift/v1/global-surface-water`, `https://deafrica-services.s3.af-south-1.amazonaws.com/wofs_ls_summary_annual` |
| Rain | `rainfall` | Climate Hazards Center, served by the US Geological Survey | `https://dmsdata.cr.usgs.gov/cogs/fews` |
| Water used and plants grown | `evapotranspiration`, `crop-year` | FAO | `https://storage.googleapis.com/fao-gismgr-wapor-3-data` |
| The aquifer of Ras Jebel | `aquifer-ras-jebel` | a study on UNESCO's water portal | none: six files of 64 KB together are inside the program |
| People | `population-2021` | WorldPop | `https://data.worldpop.org` |
| Soil | `soil` | iSDA | `https://isdasoil.s3.amazonaws.com` |
| Magnetic field | `magnetic-anomaly` | NOAA | `https://gis.ngdc.noaa.gov/arcgis/rest/services/EMAG2v3` |

**Left out on purpose:** sites of the army and the police on the map of Sousse; pharmacies, because each is named after a
person; and every column that names a person or an account of staff.

**Looked for and not found in the open:** a national list of hospitals, clinics or pharmacies with positions; and the
strength of wind and sun at a place, in a form that a program may read.

### Only linked

32 more sources fit a question and are not read: a file too large to read in parts, a site whose content is not checked yet,
or a page made for people. [`sources.toml`](../../crates/tn-geo/data/sources.toml) has them with the reason, and an answer
gives them as links. Seven are of Tunisian public bodies. What would have to be read to replace each is in the
[gap file](../07-reference/GEO-USE-CASE-GAPS-2027-01-02.md).

## 3. How a question is answered

### A point and its delegation

![A flowchart. The assistant calls find_containing_areas with a latitude and a longitude. The program checks that the point is in Tunisia's extent and refuses it with a reason if not. It then tests the point against the recorded outlines, measures the distance to the borders, and adds the names and codes of the census. The answer lists the delegations and governorates, says what each is to the point, and names both sources. No request leaves the program.](../assets/diagrams/geo-point-lookup.svg)

| Point | Rule |
|---|---|
| Near a border | within 1 km of one, the units on both sides are listed and `near_border` is true ([ADR-0034](../05-architecture/decisions/ADR-0034-distance-extent-and-borders.md)) |
| At sea | the answer is in no unit. The closest one is given as `nearest`, with its distance |
| Governorates | are those of the delegations found. No second set of outlines is used for them |
| Where a public body draws it otherwise | a note names both delegations and the body. There is one such area, south of Sousse |
| Words | the answer says "according to the World Bank's outlines". It never calls them official or current |
| Accuracy | is never given as a number. The distance to the border is, and the reader can judge by it |

### Places

![A flowchart. The assistant asks for one category, near a point, in a unit or by name. The program takes every layer of that category. Each layer comes from memory when it was read in the last 24 hours, or hour for events. Otherwise the whole layer is asked of its publisher, without the point. When the publisher does not answer, a dated copy inside the program is used if there is one, and if there is none the layer is named as missing. The program then measures, filters and sorts, and the answer gives each place with its source, and each layer with what it covers.](../assets/diagrams/geo-feature-question.svg)

| Case | Rule |
|---|---|
| Several layers in a category | all are read and nothing is merged. A school can come twice, once from each publisher ([ADR-0035](../05-architecture/decisions/ADR-0035-several-sources-in-one-answer.md)) |
| A layer cannot be read | the others answer, and the missing one is named. When none can be read the call fails |
| A line or an area | gets one position that stands for it, marked `representative`. The distance is to the nearest place on it |
| A position that three records or more share | is marked `representative`: the publisher placed them together |
| A place more than 5 km outside the governorate its publisher names | is returned with the distance, `off_governorate_km`: the position or the name is wrong |
| A record without a position, or outside Tunisia | is left out, and `left_out` counts it |
| `within` a unit | is tested with the World Bank's outlines, and the answer names them as a source |
| Order | nearest first with a point, newest first for events, else as published |

### How a value of a grid is read

![A flowchart. The assistant names a layer and a point, and for some layers months or years. The program works out the name of the file from the point and the month. Two kinds of layers leave the path early: a service that answers for a point is asked for the point, rounded, and a recorded file is read inside the program. For every other file the reader says which bytes it needs next: the header, the lists behind it, the index, and last the block that holds the cell. Bytes read in the last 24 hours come from memory. The others are asked of the publisher, at most 4 megabytes at a time. When the block is there, the reader takes the one cell that holds the point. The answer gives its number or class, or says why there is none.](../assets/diagrams/geo-read-a-grid.svg)

| Case | Rule |
|---|---|
| The reader | is this project's own, `crates/tn-geo-grid`. It opens the kinds of GeoTIFF that these publishers use and refuses any other with the reason ([ADR-0033](../05-architecture/decisions/ADR-0033-geography-crates-program-and-tools.md)) |
| Corner or centre | the file says which its first coordinate marks, and the reader does as it says |
| Projections | degrees on WGS 84, and three systems of metres that the files use: Web Mercator, the equal-area grid EPSG:6933 and the zones of UTM north |
| One file cannot be read in parts | `population-2021` is read whole, 24 MB, and kept for a day |
| Two parts of one file with different marks | the file was replaced meanwhile. It is read again from the start, once |
| No number in the cell | `absent` says `no_data`, `outside` or `no_file`. It is never shown as zero |
| A file that does not answer | the other values come, this one says `not_read`, and the answer has a caveat. When none can be read the call fails |
| A layer with a map a month or a year | without `from`, the newest map is found by asking for the last four. With more than 12 maps asked for, 12 are read and `next_from` says where to go on |
| The numbers | as the publisher has them, after its own scale and unit. Nothing is averaged, filled or smoothed ([ADR-0036](../05-architecture/decisions/ADR-0036-what-a-geographic-answer-computes.md)) |

### How a source is chosen and checked

[The design](../05-architecture/geo-design.md) has the rules, the points and the pictures. In short:

| Step | Rule |
|---|---|
| The question | is one of 59 indicators, a place, a time and a purpose. A place is a point, a unit or the country |
| Which sources fit | a source passes five gates in this order: place, time, cell size, purpose and cost. One that fails is named with its gate |
| Which comes first | for a name or a limit, a Tunisian public body. For something measured, the kind of evidence, and a measurement comes before an estimate. Then the points, then the newer data |
| A second source | is read when the purpose asks for it, or when the first is a model, old, or covers a part. It has to be made from something else |
| A source is silent | the plan is made again without it, at most twice. The answer names both, and its confidence drops |
| Two values | are compared when they measure the same, in one unit, at one place and time, and a tolerance is stated. They are never averaged |
| Confidence | is `high`, `medium` or `low`, by a rule that the answer prints |
| A unit and a grid | the cell of one place inside the unit is read, and the answer says that it is not the unit |
| The cost | is worked out first: at most 24 reads, of which 16 cells. More is refused and nothing is sent |

## 4. Data model

The classes of an answer from several sources are in
[the design](../05-architecture/geo-design.md#what-an-answer-holds). These are the other five:

![A class diagram of five answers. AreasFound holds any number of AdministrativeArea, and a delegation created since 2015 has a CreatedBy with its decree. ContainingAreas holds any number of ContainingArea, each with its relation to the point. FeaturesFound holds any number of FeatureRecord, one or more LayerUsed with what each covers, and a LayerMissing for each layer that could not be read. GridValues holds the MeasureRecord of each number, with its unit, and one or more CellValue, each with its period and its value or the reason why there is none. LayerList holds every Layer, and a layer of grids has GridFacts. All five hold one or more SourceRecord: the publisher, its authority, the kind of evidence, the edition, the terms and the attribution.](../assets/diagrams/geo-answer-types.svg)

Codes are the institute's, as text, because they are names and not quantities. Inside the program a corner of an outline
is a whole number of millionths of a degree, so a point is inside or outside without rounding.

## 5. Query patterns

`get_geographic_evidence` takes one `indicator` and a place. Without `from` it answers for the newest month or year. With
`purpose` set to `compare` it always reads a second source, with `trend` it reads three dates or more, and with `context` it
adds what helps to understand the value. `find_geographic_sources` takes the same arguments and returns the plan, with each
read as a call that is ready to be made, so an assistant can look first or do the reading itself.

Every tool that reads one thing ends with `next_call`, a whole call that is the likely next question: the next page, the
evidence for the value it gave, or the units inside the one it found.

`find_administrative_areas` looks for a code first, then a name, then a recorded spelling, then the words of a name. It
returns the units of the first step that finds any, so an exact name never comes with look-alikes. Names are compared
without case, accents, hyphens and the Arabic article ([fold rules](../07-reference/fold-rules.md)).

A name that several units carry returns all of them, with `ambiguous` set. `level` and `within` narrow it.

`find_geographic_features` takes one `category` and narrows it by a point with a radius, by a unit, by words, by a day, or
by several of these together. Each layer is read whole and filtered in the program. So a page after the first costs no request, the
rules are the same for every publisher, and none of them sees the point.

`read_grid_values` takes one layer and one point, and for a layer with steps a first and a last month or year. All numbers
of the layer come together, because one is often needed to judge another: a greenness with one clear view in the month is
weak. Two layers on one subject, such as two heights, are two calls, and each answer names its own source.

## 6. Tools

Arguments are in [TOOL-REFERENCE](../04-ops-reference/TOOL-REFERENCE.md#tn-geo-mcp--the-geography-of-tunisia-9-tools).

| Tool | Returns | Limits | Never returns |
|---|---|---|---|
| `get_geographic_evidence` | values, counts or places with unit, date, source and confidence; whether two sources agree; what is missing; which sources were left out and why; a summary in words | 24 reads; 60 requests; 30 findings | a mean, a value joined from two sources, a percentage of certainty, a value for a whole area from a grid |
| `find_geographic_sources` | the same choice without reading: sources with points and reasons, ready calls, links | one indicator, or one theme | a value |
| `find_administrative_areas` | units with code, names, population of 2024, the units above and, for a new delegation, its decree | 200 units a page | any other statistic, an outline, a municipality |
| `find_containing_areas` | the governorates and delegations of one point | one point a call, inside Tunisia's extent | an outline, a sector, an address, a confidence score |
| `find_geographic_features` | places and zones of one category, each with position, distance, details and source; what each layer covers | 200 a page; a radius of 1,000 km | an outline, an address looked up, a route, a count that stands for the country |
| `read_grid_values` | what one map holds at one point: number or class, unit, file, date, source and limits | 12 months or years; 120 requests | a value for an area, a mean, a trend, a forecast, a picture, a value worked out between cells |
| `list_geographic_layers` | each table and layer: what it holds, its edition, terms and limits | all in one answer | the data itself |
| `search`, `fetch` | the units again, in the form that some assistants require | 50 hits | the same as `find_administrative_areas` |

**Forbidden in this program:** the outline of a unit read over the network when a question is asked; an address, a filter
expression or a geometry given by the caller; a geometry in an answer; a caller's point in a request to a publisher, but
for the two services named in their layer's limits, which get it rounded; the records or values of two publishers merged
into one; a missing value filled from another source; a request to the Action API of the three CKAN portals; and a picture
of a map read as data.

## 7. Access, limits and security

Every tool is read-only, and no source needs a key or an account.

| | Units and points | Places | Grids |
|---|---|---|---|
| Reaches outside the program | no | yes, `openWorldHint` is true | yes, `openWorldHint` is true |
| Requests | 0 | at most 4 for a category that nobody asked for lately, else 0 ([ceilings](../04-ops-reference/TOOL-REFERENCE.md)) | one to six for a value, at most 120 in a call |
| Hosts | none | the ten of section 2, on a list of their own. On the shared map host only the paths of Sousse and ETAP are open | the fourteen of section 2, on the same list |
| Pace | none | one request a second for each map service; for the three portals, the pace all programs keep ([rates](../04-ops-reference/ENDPOINT-REFERENCE.md#rate-limit-per-portal)) | five a second for a store, one a second for a publisher's own site |
| Largest answer | none | 32 MB | 4 MB for a part, 16 MB once unpacked; 32 MB for the one file read whole |
| Kept | until the next release | 24 hours, and 1 hour for earthquakes and burnt areas; an older answer is used for a day more when the publisher fails, and the answer says so | the parts of files, as for places, up to 256 MB. The answers of the two services are not kept |

A point can say where a person is. It is not written to the log, and a refusal does not repeat it
([DATA-HANDLING](../04-ops-reference/DATA-HANDLING.md)).

## 8. Errors

| Situation | Answer |
|---|---|
| A question of `get_geographic_evidence` without a place, for an indicator that is read at a point | `invalid_arguments`, with what to add |
| Every source that fits needs more reads than `max_reads` allows | `budget_exceeded`, and nothing was sent |
| No source fits a question of `get_geographic_evidence`, or none of them answers | an answer without a value: `gaps` says what is missing, `rejected_sources` why, and `links` where else to look. It is not an error |
| Both a unit and a point, or a word that is no indicator | `invalid_arguments`, with the words that exist |
| The point is outside latitude 29 to 38.5 or longitude 6 to 13.7 | `invalid_arguments`, which says so, and says that the two numbers look exchanged when they do |
| `within` names no governorate or delegation | `not_found`, with what it accepts |
| Half a point, a radius without a point, `from_date` for a category without dates | `invalid_arguments`, with the rule |
| No layer of the category can be read and none has a copy | the failure of the first, `portal_unavailable` for a silent site |
| `from` or `to` for a layer without steps, a month before the first map, or `to` before `from` | `invalid_arguments`, with the rule |
| A grid's file is of a kind the reader does not open | `unsupported_resource`, with what was found |
| No value of a grid could be read | the failure of the first |
| The point is outside a grid, or its cell is empty | an answer with `absent`. It is not an error |
| No unit has the name or the code, or no place answers | an empty list with a note. It is not an error |
| `fetch` gets an id that is not a unit | `not_found` |

## 9. Code layout

| Crate | Holds |
|---|---|
| `crates/tn-geo` | points, lines, areas, distances, the units, the lookup, the lists of sources and indicators, and the rules: which source comes first, what can be compared, how sure a value is. No network, no clock and no MCP type |
| `crates/tn-geo-grid` | one cell of a GeoTIFF. It is given bytes and says which it needs next. No network |
| `crates/tn-geo-server` | the tools, the two tables of layers, the readers of files, map services and grids, the gathering of a plan, the five dated copies, the coast and the Ras Jebel study |
| `servers/tn-geo-mcp` | the program |

The picture of every crate is in [`dependency-matrix.md`](../05-architecture/dependency-matrix.md).

## 10. Tests

| What holds | Where |
|---|---|
| Each table is what its publisher's file gives, and the counts are right | `crates/tn-geo/tests/divisions.rs`, `crates/tn-geo/tests/containing.rs` |
| The lookup gives what a slow method gives, on 100,000 places | `crates/tn-geo/tests/invariants.rs` |
| Known places, a shared border, the sea, refusals, over both transports | `tests/conformance/tests/geography_answers.rs` |
| Each layer is read from an answer that its publisher sent, a silent publisher gives the copy or a missing layer, and no point reaches a publisher | `crates/tn-geo-server/tests/feature_layers.rs` |
| The number of each grid is that of GDAL at eight places, offline and from the parts that its publisher sent | `crates/tn-geo-server/tests/grid_values.rs` |
| Each kind of GeoTIFF is read right or refused, at its edges too | `crates/tn-geo-grid/tests/against_gdal.rs` |
| Each rule of the choice, on a table of sources made for it, and four properties on 6,000 random questions | `crates/tn-geo/tests/route.rs` |
| Which source every indicator gets, for every purpose, at a point, in a unit and for the country | `tests/conformance/tests/geo_plans.rs`, 98 plans |
| Five real questions from start to end, from what the publishers sent | `crates/tn-geo-server/tests/evidence.rs` |
| The list of sources holds what the evidence admits and nothing else | `tests/conformance/tests/geo_sources.rs` |
| Every field that the owner's schema asked for is in the answer | `tests/conformance/tests/geo_answer_shape.rs` |
| The most requests a call can cause | `crates/tn-geo-server/tests/request_ceilings.rs` |
| The wording of each answer | `tests/conformance/golden/recorded-answers/geo-*.json` |
| The reader of outlines takes any input without a crash | the fuzz target `geo_areas` |
| The reader of grids takes any file and any block without a crash | the fuzz targets `geo_grid_file` and `geo_grid_block` |

## 11. Deployment

One program, over standard input and output or over HTTP, like the others
([DEPLOYMENT](../04-ops-reference/DEPLOYMENT.md)). Without a network it still answers for units and
points, for the five national lists that have a copy, and for the study of Ras Jebel. It keeps what it read in memory and writes nothing to disk.

## 12. What is still open

- Nobody publishes outlines of sectors or municipalities under open terms, so no tool says which one holds a point.
- The orders of July 2023 that fix the sectors of 24 governorates were not read. The gazette did not answer from abroad.
- Whether the World Bank's licence covers the Tunisian outlines is a question for a lawyer
  ([OA-58](../01-program/OWNER-ACTIONS.md#oa-58-qualified-review-of-the-questions-on-geographic-data)).
- 17 of the 59 indicators have links only. What each waits for is in the
  [gap file](../07-reference/GEO-USE-CASE-GAPS-2027-01-02.md).
- Only `elevation` has a stated tolerance, so only heights are compared. A tolerance needs a publisher or a study that
  states it, and is then one line in `indicators.toml`.
- No value for a unit, such as the rain of a governorate. A mean over cells is not a figure that anybody published
  ([ADR-0036](../05-architecture/decisions/ADR-0036-what-a-geographic-answer-computes.md)).
- Wind and sun have no layer. The Joint Research Centre's service for the sun is closed until 4 January 2027 and will be
  asked again after that.
- No open list of hospitals, clinics or pharmacies with positions was found for the whole country.
- Transport stops are in [`tn-transport-mcp`](MCP-04-data-transport-tn-4.md), whose portal has not answered since October 2026
  ([#740](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/740)).
