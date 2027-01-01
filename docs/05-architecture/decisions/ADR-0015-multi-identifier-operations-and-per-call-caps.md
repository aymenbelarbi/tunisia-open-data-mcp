# ADR-0015: Multi-identifier operations and per-call caps

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-19 |
| Decided | 2026-12-19 by the AI agent working on this repository, as Technical Lead, on the owner's instruction of 2026-12-13 to make such decisions; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | Q189 of the audit of 2026-12-12 |
| Decision issue | [#113](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/113) Decide which operations accept several identifiers per call and the per-call caps that apply |

![Statistics on several indicators are asked in one call of up to 20 keys, which makes one data request. Any other tool takes one item, and the assistant calls it once for each. Tools that read several files on their own have a cap that a test holds. An item that fails is named, and the others are still returned.](../../assets/diagrams/adr-0015-many-items.svg)

## Context and problem

A client that wants the same answer for several things can call a tool several times or hand the tool a list. A list saves round trips, but the server then makes several upstream requests for one call, and a call that fans out is paid for by the portal, the rate limit and the deadline. [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) keeps composition with the client except where the sub-requests are independent, few and needed together. This record applies that rule to every tool and states the cap of each.

## Decision drivers

- A portal is a small public service; one call must not cost it an unbounded number of requests.
- The tool surface is a contract ([`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md)); every addition is paid for by every client.
- Nothing measured shows a workflow that needs a list where one does not exist.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Add lists to the tools that take one identifier | `get_dataset_metadata`, `get_resource_schema`, `get_climate_observations` and the others would take an array. Each call would make as many requests as it has items, with a cap and per-item failure to write and test for each tool | no |
| B. Add composite tools | A tool that answers a whole question (a station and its readings, a dataset and its schemas). It hides a fan-out behind one name | no |
| C. Keep the surface; state and test every cap | No tool gains a list of identifiers and no composite tool is added. The tools that already compose keep their caps, and each cap is stated and held by a test | **yes** |

## Decision

1. The tool surface stays as it is. `get_ins_observations` is the one tool that takes a list of identifiers (1 to 20 indicator keys, one data request for all of them); no other tool gains one.
2. The composing tools that exist keep their caps. Each cap is stated in the reference entry of the tool, in the section "Requests per call" of [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).
3. Each composing tool reports failure per item: the result names the resource, page, station or key that did not answer and still returns what was read. The one exception is the catalogue crawl of the interior ministry, which fails whole, because an index with a page missing would drop datasets without saying so.
4. The count of requests per call is measured, not asserted. A test with a counting local server calls each tool on a cold cache and compares the count with [`request-ceilings.txt`](../../../tests/conformance/golden/request-ceilings.txt); a conformance test holds the table to the tool surface and to the reference.
5. A tool whose count was unbounded is bounded. The count found one: `find_taxi_lines` read one file per line file the portal lists, with no bound. It now reads at most 40 (twice today's 20) and names the files it did not read in a caveat. This is a fix, not a change to the surface.

## Inventory

Shape: `single-entity` takes one identifier or none; `several-identifiers` takes a list; `composes` reads several upstream documents to answer one call. Requests are the most one call makes on a cold cache, one attempt each, as counted by the tests. All 35 tools of the surface are listed.

| Program | Tool | Shape | Requests, at most | Failure | Reason |
|---|---|---|---|---|---|
| `tn-environnement-mcp` | `fetch` | single-entity | 2 | whole | The inventory page, then one workbook. |
| `tn-environnement-mcp` | `list_environment_inventories` | single-entity | 1 | whole | One page. |
| `tn-environnement-mcp` | `read_environment_inventory` | single-entity | 2 | whole | The inventory page, then one workbook. |
| `tn-environnement-mcp` | `search` | single-entity | 1 | whole | Reads the one inventory page and matches locally. |
| `tn-ins-mcp` | `describe_ins_cube` | single-entity | 1 | whole | One catalogue read, cached. |
| `tn-ins-mcp` | `fetch` | single-entity | 1 | whole | One catalogue read, cached. |
| `tn-ins-mcp` | `get_ins_observations` | several-identifiers | 12 | per-item | The one tool with a list of identifiers: 1 to 20 indicator keys share one data request. The ceiling is the widest recorded cube (structure, borders, 9 dimension reads, data). Keys with no series are named in `source_status`. |
| `tn-ins-mcp` | `list_ins_cubes` | single-entity | 1 | whole | One catalogue read, cached. |
| `tn-ins-mcp` | `search` | composes | 1 | whole | Matches the cached catalogue. |
| `tn-ins-mcp` | `search_ins_indicators` | single-entity | 2 | whole | The cube's structure, then one dimension dictionary. |
| `tn-interieur-mcp` | `fetch` | single-entity | 2 | whole | One dataset page, plus the Arabic page when the French one is a placeholder. |
| `tn-interieur-mcp` | `get_administrative_divisions` | composes | 4 | per-item | Joins four dataset pages; a page that did not answer is named and its figures come back absent. |
| `tn-interieur-mcp` | `get_interior_dataset` | single-entity | 2 | whole | One dataset page, plus the Arabic page when the French one is a placeholder. |
| `tn-interieur-mcp` | `search` | composes | 60 | whole | Crawls the listing: at most 60 pages of the 21 the portal has today, bounded by `MAX_LISTING_PAGES`. A missing page fails the call, because an index with a hole would drop datasets silently. |
| `tn-interieur-mcp` | `search_interior_datasets` | composes | 120 | whole | The same crawl, in French and, for an Arabic query, again in Arabic: 60 pages each. |
| `tn-opendata-mcp` | `fetch` | single-entity | 4 | whole | A dataset is one request; a file is resource, package and download, plus a second download page. |
| `tn-opendata-mcp` | `find_agricultural_cooperatives` | composes | 30 | per-item | Five catalogue pages and 25 schemas at most. |
| `tn-opendata-mcp` | `find_crop_production_data` | composes | 30 | per-item | The same subject read. |
| `tn-opendata-mcp` | `find_cultural_events` | composes | 80 | per-item | Four pinned resources, at most 20 pages of each. |
| `tn-opendata-mcp` | `find_cultural_sites` | composes | 100 | per-item | Five pinned resources, at most 20 pages of each. |
| `tn-opendata-mcp` | `find_taxi_lines` | composes | 41 | per-item | The dataset and at most 40 line files. Before #362 the file count followed the portal without a bound; files past 40 are named in a caveat. |
| `tn-opendata-mcp` | `find_transport_stops` | composes | 100 | per-item | Five pinned resources, at most 20 pages of each. |
| `tn-opendata-mcp` | `find_water_resource_data` | composes | 30 | per-item | The same subject read. |
| `tn-opendata-mcp` | `get_climate_observations` | composes | 7 | per-item | The station index, one vocabulary and at most 5 pages of 2,000 rows. |
| `tn-opendata-mcp` | `get_dataset_metadata` | single-entity | 1 | whole | One package read. |
| `tn-opendata-mcp` | `get_resource_schema` | single-entity | 3 | whole | Three requests: the lookups that name the resource, then its schema. |
| `tn-opendata-mcp` | `list_climate_stations` | composes | 101 | per-item | The index, then one vocabulary per station of the 100 the search returns. |
| `tn-opendata-mcp` | `list_organizations` | single-entity | 1 | whole | One listing. |
| `tn-opendata-mcp` | `list_portals` | single-entity | 0 | whole | Answers from the cache of probes; no request of its own. |
| `tn-opendata-mcp` | `list_themes` | single-entity | 1 | whole | One listing. |
| `tn-opendata-mcp` | `query_tabular_dataset` | single-entity | 3 | whole | Three requests: the lookups that name the resource, then the query. |
| `tn-opendata-mcp` | `read_pdf_resource` | single-entity | 3 | whole | Three requests: the lookups that name the file, then one download. |
| `tn-opendata-mcp` | `read_tabular_resource` | single-entity | 3 | whole | Three requests: the lookups that name the file, then one download. |
| `tn-opendata-mcp` | `search` | composes | 4 | per-item | Asks each of the 4 portals once; a portal that did not answer is named. |
| `tn-opendata-mcp` | `search_tunisian_open_data` | single-entity | 2 | whole | One search; with a `format` filter, one read of the portal's format spellings first. |

No tool is unbounded.

## What stays open

| Point | State |
|---|---|
| Latency | The counts here are requests, not time. What each tool costs in time on the recorded fixtures is in [`PERFORMANCE.md`](../../04-ops-reference/PERFORMANCE.md); latency to a live portal is not measured, because no test reaches one. |
| Target numbers | The caps are the ones the code enforces. The owner can set different ones, and each change is made in the table, the test and the reference together. The fan-out budgets belong to the decision of [#144](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/144). |
| Typical workflows | How many client calls a multi-entity question needs today is not measured. It waits for the client evaluation (epic #83). |

## Consequences and trade-offs

- A client that wants metadata for ten datasets makes ten calls. The calls are independent, run in parallel in a client, and each is cached.
- Raising a cap is a change to the table, the test and the reference together; a count that grows without the table changing fails the crate test.
- The ceilings are counts on fixtures. A portal that serves more pages than the fixture does is bounded by the caps stated above, not by the fixture.

## Review this decision when

- A measured workflow (epic #83, the client evaluation) needs a list that a client cannot make with parallel calls.
- A portal limit makes a call at its ceiling slow or refused.
- A tool is added that reads more than one upstream document.

## Related work

- [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), the orchestration decision this record applies.
- [#362](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/362), the test and the reference section.
