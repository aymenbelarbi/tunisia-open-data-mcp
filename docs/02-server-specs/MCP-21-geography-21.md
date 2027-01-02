# MCP-21 — the geography of Tunisia

`tn-geo-mcp` answers where a place is: which governorate and delegation hold a point, and what a unit is called, coded
and made of. This page says what the program serves and from which data. It is written for the person who builds it or
reviews it.

| | |
|---|---|
| Status | **Built** ([#743](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/743)), in no release yet |
| Publishers | Institut National de la Statistique, for the units. World Bank, for their outlines |
| Sites | none. The program asks no portal: the data is recorded inside it. Not CKAN |
| Tier | none. A tier ranks a portal, and this program has none |
| Program | `tn-geo-mcp` |
| Evidence | [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md) and [`GEO-BOUNDARY-CHECK-2027-01-02.md`](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) |
| Recorded files | [`crates/tn-geo/data/`](../06-runbooks/geo-data.md#what-is-recorded) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Where the data comes from](#2-where-the-data-comes-from)
- [3. How a point gets its delegation](#3-how-a-point-gets-its-delegation)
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
| How good are these outlines, and who drew them? | `list_geographic_layers` |

An assistant that has an address and no point has to get the point elsewhere. This program does not turn an address
into a point ([ADR-0030](../05-architecture/decisions/ADR-0030-geographic-questions.md)).

## 2. Where the data comes from

There is no base URL and no endpoint: a server never reads these files from their publishers. A maintainer does, with
the programs of the [runbook](../06-runbooks/geo-data.md), and the result is compiled in
([ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md)).

| Data | Recorded from | Verified |
|---|---|---|
| 24 governorates, 279 delegations and 2,082 sectors, with French and Arabic names | the workbook "Population par secteur, âge et sexe" of the 2024 census, on `www.ins.tn` | [GEO-RECON § 7](../07-reference/GEO-RECON-2027-01.md#7-files-behind-the-figures) |
| The decree behind each of the 15 delegations created since 2015 | the official gazette | [GEO-RECON § 13](../07-reference/GEO-RECON-2027-01.md#13-acts-and-lists-behind-the-administrative-units) |
| The outlines of the 279 delegations | World Bank Global Administrative Divisions, level 2 | [GEO-RECON § 7](../07-reference/GEO-RECON-2027-01.md#7-files-behind-the-figures), [boundary check](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) |

Publisher, edition, terms and changes of each set are in [`DATA-NOTICES.txt`](../../DATA-NOTICES.txt).

## 3. How a point gets its delegation

![A flowchart. The assistant calls find_containing_areas with a latitude and a longitude. The program checks that the point is in Tunisia's extent and refuses it with a reason if not. It then tests the point against the recorded outlines, measures the distance to the borders, and adds the names and codes of the census. The answer lists the delegations and governorates, says what each is to the point, and names both sources. No request leaves the program.](../assets/diagrams/geo-point-lookup.svg)

| Point | Rule |
|---|---|
| Near a border | within 1 km of one, the units on both sides are listed and `near_border` is true ([ADR-0034](../05-architecture/decisions/ADR-0034-distance-extent-and-borders.md)) |
| At sea | the answer is in no unit. The closest one is given as `nearest`, with its distance |
| Governorates | are those of the delegations found. No second set of outlines is used for them |
| Where a public body draws it otherwise | a note names both delegations and the body. There is one such area, south of Sousse |
| Words | the answer says "according to the World Bank's outlines". It never calls them official or current |
| Accuracy | is never given as a number. The distance to the border is, and the reader can judge by it |

## 4. Data model

![A class diagram. AreasFound holds any number of AdministrativeArea, each with its code, level, names, the unit above it and, for a delegation created since 2015, a CreatedBy with the decree. ContainingAreas holds any number of ContainingArea, each with its code, names, relation to the point and distance to the border. Both hold one or more SourceRecord: the publisher, the edition, the day it was read, the terms and the attribution.](../assets/diagrams/geo-answer-types.svg)

Codes are the institute's, as text, because they are names and not quantities. Inside the program a corner of an outline
is a whole number of millionths of a degree, so a point is inside or outside without rounding.

## 5. Query patterns

`find_administrative_areas` looks for a code first, then a name, then a recorded spelling, then the words of a name. It
returns the units of the first step that finds any, so an exact name never comes with look-alikes. Names are compared
without case, accents, hyphens and the Arabic article ([fold rules](../07-reference/fold-rules.md)).

A name that several units carry returns all of them, with `ambiguous` set. `level` and `within` narrow it.

## 6. Tools

Arguments are in [TOOL-REFERENCE](../04-ops-reference/TOOL-REFERENCE.md#tn-geo-mcp--the-geography-of-tunisia-5-tools).

| Tool | Returns | Limits | Never returns |
|---|---|---|---|
| `find_administrative_areas` | units with code, names, the units above and, for a new delegation, its decree | 200 units a page | a population or another statistic, an outline, a municipality |
| `find_containing_areas` | the governorates and delegations of one point | one point a call, inside Tunisia's extent | an outline, a sector, an address, a confidence score |
| `list_geographic_layers` | each recorded table: what it holds, its edition, terms and limits | every table in one answer | the data itself |
| `search`, `fetch` | the units again, in the form that some assistants require | 50 hits | the same as `find_administrative_areas` |

**Forbidden in this program:** reading an outline over the network when a question is asked, an address or a geometry
given by the caller, a geometry in an answer, and merging the records of two publishers into one.

## 7. Access, limits and security

Every tool is read-only and closed: it reaches nothing outside the program. There is no key, no account and no rate
limit. A question costs no request, and the same arguments give the same answer until the next release.

A point can say where a person is. It is not written to the log, and a refusal does not repeat it
([DATA-HANDLING](../04-ops-reference/DATA-HANDLING.md)).

## 8. Errors

| Situation | Answer |
|---|---|
| The point is outside latitude 29 to 38.5 or longitude 6 to 13.7 | `invalid_arguments`, which says so, and says that the two numbers look exchanged when they do |
| `within` names no governorate or delegation | `invalid_arguments`, with what it accepts |
| No unit has the name or the code | an empty list with a note. It is not an error |
| `fetch` gets an id that is not a unit | `not_found` |

## 9. Code layout

| Crate | Holds |
|---|---|
| `crates/tn-geo` | points, distances, areas, the units and the lookup. No network and no MCP type |
| `crates/tn-geo-server` | the tools, and what an answer says about its sources |
| `servers/tn-geo-mcp` | the program |

The picture of every crate is in [`dependency-matrix.md`](../05-architecture/dependency-matrix.md).

## 10. Tests

| What holds | Where |
|---|---|
| Each table is what its publisher's file gives, and the counts are right | `crates/tn-geo/tests/divisions.rs`, `crates/tn-geo/tests/containing.rs` |
| The lookup gives what a slow method gives, on 100,000 places | `crates/tn-geo/tests/invariants.rs` |
| Known places, a shared border, the sea, refusals, over both transports | `tests/conformance/tests/geography_answers.rs` |
| The wording of each answer | `tests/conformance/golden/recorded-answers/geo-*.json` |
| The reader of outlines takes any input without a crash | the fuzz target `geo_areas` |

## 11. Deployment

One program, over standard input and output or over HTTP, like the others
([DEPLOYMENT](../04-ops-reference/DEPLOYMENT.md)). It needs no network, so it works behind a closed firewall. It keeps
no state.

## 12. What is still open

- Nobody publishes outlines of sectors or municipalities under open terms, so no tool says which one holds a point.
- The orders of July 2023 that fix the sectors of 24 governorates were not read. The gazette did not answer from abroad.
- Whether the World Bank's licence covers the Tunisian outlines is a question for a lawyer
  ([OA-58](../01-program/OWNER-ACTIONS.md#oa-58-qualified-review-of-the-questions-on-geographic-data)).
- Points of schools, wells and stations, and values read from maps of elevation or rain, are not served yet.
