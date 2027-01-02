# MCP-21 — the geography of Tunisia

`tn-geo-mcp` answers where things are: which governorate and delegation hold a point, what a unit is called, coded and
made of, and which schools, permits or earthquakes are near a point or in a unit. This page says what the program serves
and from which data. It is written for the person who builds it or
reviews it.

| | |
|---|---|
| Status | **Built** ([#743](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/743), [#749](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/749)), in no release yet |
| Publishers | Institut National de la Statistique, for the units. World Bank, for their outlines. Ten more for places: [section 2](#2-where-the-data-comes-from) |
| Sites | For units and points: none, the data is recorded inside the program. For places: three CKAN portals, of which only files are read, and seven map services |
| Tier | none. A tier ranks a portal, and this program has none |
| Program | `tn-geo-mcp` |
| Evidence | [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md) and [`GEO-BOUNDARY-CHECK-2027-01-02.md`](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) |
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
| Which delegation is the point 35.83, 10.64 in? | `find_containing_areas` |
| What is the code of El Jem? Which delegation is the sector Ksibet Ech-Chatt in? | `find_administrative_areas` |
| Which delegations does Sousse have, and which were created since 2015? | `find_administrative_areas` with `within` |
| Which schools are within 2 km of this point? Who holds the oil and gas permits of Kébili? Where did the earth shake near Gafsa since 2020? | `find_geographic_features` |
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

Publisher, edition, terms and changes of each set are in [`DATA-NOTICES.txt`](../../DATA-NOTICES.txt).

### Read when asked: places

Twenty layers in 19 categories. The exact address, the columns and the limits of each are in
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

**Left out on purpose:** sites of the army and the police on the map of Sousse; pharmacies, because each is named after a
person; and every column that names a person or an account of staff.

**Looked for and not found in the open:** a national list of hospitals, clinics or pharmacies with positions.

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

## 4. Data model

![A class diagram of four answers. AreasFound holds any number of AdministrativeArea, and a delegation created since 2015 has a CreatedBy with its decree. ContainingAreas holds any number of ContainingArea, each with its relation to the point. FeaturesFound holds any number of FeatureRecord, one or more LayerUsed with what each covers, and a LayerMissing for each layer that could not be read. LayerList holds every Layer. All four hold one or more SourceRecord: the publisher, its authority, the kind of evidence, the edition, the terms and the attribution.](../assets/diagrams/geo-answer-types.svg)

Codes are the institute's, as text, because they are names and not quantities. Inside the program a corner of an outline
is a whole number of millionths of a degree, so a point is inside or outside without rounding.

## 5. Query patterns

`find_administrative_areas` looks for a code first, then a name, then a recorded spelling, then the words of a name. It
returns the units of the first step that finds any, so an exact name never comes with look-alikes. Names are compared
without case, accents, hyphens and the Arabic article ([fold rules](../07-reference/fold-rules.md)).

A name that several units carry returns all of them, with `ambiguous` set. `level` and `within` narrow it.

`find_geographic_features` takes one `category` and narrows it by a point with a radius, by a unit, by words, by a day, or
by several of these together. Each layer is read whole and filtered in the program. So a page after the first costs no request, the
rules are the same for every publisher, and none of them sees the point.

## 6. Tools

Arguments are in [TOOL-REFERENCE](../04-ops-reference/TOOL-REFERENCE.md#tn-geo-mcp--the-geography-of-tunisia-6-tools).

| Tool | Returns | Limits | Never returns |
|---|---|---|---|
| `find_administrative_areas` | units with code, names, the units above and, for a new delegation, its decree | 200 units a page | a population or another statistic, an outline, a municipality |
| `find_containing_areas` | the governorates and delegations of one point | one point a call, inside Tunisia's extent | an outline, a sector, an address, a confidence score |
| `find_geographic_features` | places and zones of one category, each with position, distance, details and source; what each layer covers | 200 a page; a radius of 1,000 km | an outline, an address looked up, a route, a count that stands for the country |
| `list_geographic_layers` | each table and layer: what it holds, its edition, terms and limits | all in one answer | the data itself |
| `search`, `fetch` | the units again, in the form that some assistants require | 50 hits | the same as `find_administrative_areas` |

**Forbidden in this program:** the outline of a unit read over the network when a question is asked; an address, a filter
expression or a geometry given by the caller; a geometry in an answer; a caller's point in a request to a publisher; the
records of two publishers merged into one; a request to the Action API of the three CKAN portals; and a picture of a map
read as data.

## 7. Access, limits and security

Every tool is read-only, and no source needs a key or an account.

| | Units and points | Places |
|---|---|---|
| Reaches outside the program | no | yes, `openWorldHint` is true |
| Requests | 0 | at most 4 for a category that nobody asked for lately, else 0 ([ceilings](../04-ops-reference/TOOL-REFERENCE.md)) |
| Hosts | none | the ten of section 2, on a list of their own. On the shared map host only the paths of Sousse and ETAP are open |
| Pace | none | one request a second for each map service; for the three portals, the pace all programs keep ([rates](../04-ops-reference/ENDPOINT-REFERENCE.md#rate-limit-per-portal)) |
| Kept | until the next release | 24 hours, and 1 hour for earthquakes and burnt areas; an older answer is used for a day more when the publisher fails, and the answer says so |

A point can say where a person is. It is not written to the log, and a refusal does not repeat it
([DATA-HANDLING](../04-ops-reference/DATA-HANDLING.md)).

## 8. Errors

| Situation | Answer |
|---|---|
| The point is outside latitude 29 to 38.5 or longitude 6 to 13.7 | `invalid_arguments`, which says so, and says that the two numbers look exchanged when they do |
| `within` names no governorate or delegation | `not_found`, with what it accepts |
| Half a point, a radius without a point, `from_date` for a category without dates | `invalid_arguments`, with the rule |
| No layer of the category can be read and none has a copy | the failure of the first, `portal_unavailable` for a silent site |
| No unit has the name or the code, or no place answers | an empty list with a note. It is not an error |
| `fetch` gets an id that is not a unit | `not_found` |

## 9. Code layout

| Crate | Holds |
|---|---|
| `crates/tn-geo` | points, lines, areas, distances, the units, the lookup and the list of sources. No network and no MCP type |
| `crates/tn-geo-server` | the tools, the table of layers, the reader of files and map services, the five dated copies |
| `servers/tn-geo-mcp` | the program |

The picture of every crate is in [`dependency-matrix.md`](../05-architecture/dependency-matrix.md).

## 10. Tests

| What holds | Where |
|---|---|
| Each table is what its publisher's file gives, and the counts are right | `crates/tn-geo/tests/divisions.rs`, `crates/tn-geo/tests/containing.rs` |
| The lookup gives what a slow method gives, on 100,000 places | `crates/tn-geo/tests/invariants.rs` |
| Known places, a shared border, the sea, refusals, over both transports | `tests/conformance/tests/geography_answers.rs` |
| Each layer is read from an answer that its publisher sent, a silent publisher gives the copy or a missing layer, and no point reaches a publisher | `crates/tn-geo-server/tests/feature_layers.rs` |
| The most requests a call can cause | `crates/tn-geo-server/tests/request_ceilings.rs` |
| The wording of each answer | `tests/conformance/golden/recorded-answers/geo-*.json` |
| The reader of outlines takes any input without a crash | the fuzz target `geo_areas` |

## 11. Deployment

One program, over standard input and output or over HTTP, like the others
([DEPLOYMENT](../04-ops-reference/DEPLOYMENT.md)). Without a network it still answers for units and
points, and for the five national lists that have a copy. It keeps what it read in memory and writes nothing to disk.

## 12. What is still open

- Nobody publishes outlines of sectors or municipalities under open terms, so no tool says which one holds a point.
- The orders of July 2023 that fix the sectors of 24 governorates were not read. The gazette did not answer from abroad.
- Whether the World Bank's licence covers the Tunisian outlines is a question for a lawyer
  ([OA-58](../01-program/OWNER-ACTIONS.md#oa-58-qualified-review-of-the-questions-on-geographic-data)).
- Values read from maps of elevation or rain are not served yet.
- No open list of hospitals, clinics or pharmacies with positions was found for the whole country.
- Transport stops are in [`tn-transport-mcp`](MCP-04-data-transport-tn-4.md), whose portal has not answered since October 2026
  ([#740](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/740)).
