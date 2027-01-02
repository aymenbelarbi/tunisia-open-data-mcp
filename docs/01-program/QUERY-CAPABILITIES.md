# Query capabilities, by tool

Before you ask an assistant for a filtered or sorted answer, this page tells you what each
tool can do: which arguments select what to read, filter, search, sort, choose the columns,
bound a date and page through results, whether the portal or the server does that work, and
the cap on each. It describes current behaviour only. It does not decide which query
operations the project should add; any change to them is the owner's decision
([ADR-0005](../05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md)).

![The assistant starts with list_portals when it does not know where to look, then finds a dataset with search_tunisian_open_data and reads its description with get_dataset_metadata. If the portal keeps the rows in its database, query_tabular_dataset filters them there. Usually it does not, and the resource is a file: read_tabular_resource downloads and reads a spreadsheet or CSV file, and read_pdf_resource reads a PDF that has a text layer. Every result carries the data, its source, the terms the source states and the caveats.](../assets/diagrams/tool-sequence.svg)

## What no tool does

There is no query language. Each tool family has its own typed arguments.

SQL is never used: `datastore_search_sql` is never called (see
[`COMPATIBILITY.md`](COMPATIBILITY.md)).

No tool groups, counts or aggregates for the caller.

## How to read the table

| Column | Means |
|---|---|
| Selects | Names the thing to read: a resource, a station, a cube, an agency. Not a filter. |
| Filter | Keeps some of the rows, items or datasets. |
| Search | Free text matched against titles, rows or names. |
| Sort | Chooses the order. Absent means the order is fixed by the tool ([tool reference](../04-ops-reference/TOOL-REFERENCE.md#conventions-and-exceptions)). |
| Projection | Chooses which columns or fields come back. |
| Range | Bounds a date or year. |
| Paging | Window arguments. |
| Runs at | `portal`: the portal's own API evaluates it. `server`: this server evaluates it, on what it fetched or parsed. |
| Cap | The window bound the argument's description states, then the cap that is not an argument. |

An empty cell in the first seven columns means the tool takes no argument of that kind.

## The table

| Tool | Selects | Filter | Search | Sort | Projection | Range | Paging | Runs at | Cap |
|---|---|---|---|---|---|---|---|---|---|
| `list_portals` | | | | | | | | server: the registry's last checks | none |
| `list_themes` | `portal` | | | | | | | portal | none |
| `list_organizations` | `portal` | | | | | | | portal | none |
| `search_tunisian_open_data` | `portal` | `theme`, `organization`, `tags`, `format`, `spatial_name`, `spatial_level`, `temporal_frequency`, `datastore_only` | `query` | | | | `limit`, `offset` | portal; `datastore_only` narrows the returned page in the server, and a caveat says `total_matched` still counts what it removed | `limit` ≤ 50 (default 10); at most 10 `tags` |
| `get_dataset_metadata` | `dataset`, `portal` | | | | | | | portal | none |
| `get_resource_schema` | `resource_id`, `portal` | | | | | | | portal | none |
| `query_tabular_dataset` | `resource_id`, `portal` | `filters` | `query` | `sort` | `fields` | | `limit`, `offset` | portal | `limit` ≤ 500 (default 50) |
| `read_tabular_resource` | `resource_id`, `portal`, `sheet` | | | | | | `limit`, `offset` | server: the file is downloaded and parsed, then windowed | `limit` ≤ 500 (default 50); file and cell size caps in [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md) |
| `read_pdf_resource` | `resource_id`, `portal` | | | | | | `from_page`, `pages` | server | `pages` ≤ 50 (default 10) |
| `find_cultural_sites` | | `within_km` | `query`, `near_latitude`, `near_longitude` | | | | `limit`, `offset` | server: the pinned resources are read whole, then matched, measured and windowed; `near_*` and `within_km` are a radius on the WGS 84 ellipsoid, computed here | `limit` ≤ 200 (default 50); `within_km` defaults to 25, at most 1,000 |
| `find_cultural_events` | | `within_km` | `query`, `near_latitude`, `near_longitude` | | | | `limit`, `offset` | server, as `find_cultural_sites` | `limit` ≤ 200 (default 50) |
| `find_transport_stops` | | `within_km` | `query`, `near_latitude`, `near_longitude` | | | | `limit`, `offset` | server, as `find_cultural_sites` | `limit` ≤ 200 (default 50) |
| `find_taxi_lines` | | `governorate` | `query` | | | | `limit`, `offset` | server: each governorate resource is read, up to 500 rows, then matched | `limit` ≤ 200 (default 50); 500 rows read per resource |
| `list_climate_stations` | | | `query` | | | | | server: stations are resolved from the catalogue, `query` is a substring match | none |
| `get_climate_observations` | `station` | `measurement` | | | | `from`, `to` | `limit`, `offset` | portal reads the newest 2,000 rows by `Date desc`, with `measurement` as an equality filter; `from`, `to`, windowing and the final order run in the server | `limit` ≤ 500 (default 100); 2,000 rows a page, at most 5 pages, so `from` cannot reach beyond what was read |
| `find_crop_production_data` | | | `query` | | | | `limit`, `offset` | portal for the catalogue search, server for `query` (a substring match on what came back) and the schema inspection | `limit` ≤ 25 (default 10) |
| `find_water_resource_data` | | | `query` | | | | `limit`, `offset` | server, as `find_crop_production_data` | `limit` ≤ 25 (default 10) |
| `find_agricultural_cooperatives` | | | `query` | | | | `limit`, `offset` | server, as `find_crop_production_data` | `limit` ≤ 25 (default 10) |
| `list_ins_cubes` | | | | | | | | portal | none |
| `describe_ins_cube` | `cube` | | | | | | | portal | none |
| `search_ins_indicators` | `cube` | `dimension`, `parent` | `query` | | | | `limit` | server: the cube's dictionary is fetched, then searched ignoring accents | `limit` ≤ 50 (default 10); no `offset` |
| `get_ins_observations` | `cube`, `indicators` | `region`, `filters`, `frequency` | | | `availability_only` | `from_year`, `to_year` | `limit`, `offset` | portal evaluates the selection and the years; the server windows the values | `limit` ≤ 1000 (default 500), counted in values; a page also stops at 40 series |
| `list_environment_inventories` | | | | | | | | server: parsed from the ministry's page | none |
| `read_environment_inventory` | `agency`, `sheet` | | | | | | `limit`, `offset` | server: the workbook is downloaded and parsed, then windowed | `limit` ≤ 500 (default 50) |
| `search_interior_datasets` | | `dataset_type`, `category`, `producer` | `query` | | | | `limit`, `offset` | server: the portal has no API, so the listing is parsed and matched here | `limit` ≤ 200 (default 25) |
| `get_interior_dataset` | `slug` | `table` | | | | | `limit`, `offset` | server: parsed from the dataset's page, then windowed per table | `limit` ≤ 5000 (default 1000) |
| `get_administrative_divisions` | | `governorate` | | | `include_delegation_names` | | | server: four datasets are joined here | none |
| `list_publications` | | | | | | | | server: its own fixed list, no request | none |
| `list_publication_issues` | `publication` | | | | | `year` | `limit`, `offset` | server: the publisher's list is read page by page from the newest on; `year` reads it whole | `limit` ≤ 200 (default 12); at most 30 pages of the list |
| `get_foreign_trade` | `publication`, `product`, `partner`, `flow` | | words of a product, for the institute's record | | | `year`, `month` | `limit`, `offset` | server for the institute's record: the file of the year is downloaded and its lines are matched by exact keys; for Eurostat and UN Comtrade the source picks the lines | `limit` ≤ 200 (default 24) |
| `search_public_procurement` | `publication`, `award` | | `query` | | | `published_from`, `published_to` | `limit`, `offset` | portal: its own list finds the words and the days | `limit` ≤ 50 (default 10) |
| `read_publication_table` | `publication`, `issue`, `table` | | `find` | | | `first_year`, for a yearly series | `limit`, `offset` | server: the file is downloaded and parsed, then the columns of a yearly series are cut at `first_year`, the rows picked by their name with `find`, and windowed | `limit` ≤ 500 (default 50); five years of columns unless `first_year` is given |
| `read_publication_text` | `publication`, `issue` | | `find` | | | | `from_page`, `pages` | server: the document is found in the publisher's list, downloaded and its text extracted; the pages that have the words are kept, then windowed | `pages` ≤ 10 (default 3) |
| `find_administrative_areas` | | `level`, `within` | `query` | | | | `limit`, `offset` | server: a recorded list, no request. `query` is a code, a whole name or the words of one, accents and case ignored | `limit` ≤ 200 (default 50) |
| `find_containing_areas` | `latitude`, `longitude` | `level` | | | | | | server: recorded outlines, no request | none |
| `find_geographic_features` | `category` | `within`, `within_km` | `query`, `near_latitude`, `near_longitude` | | | `from_date`, `to_date`, for events | `limit`, `offset` | server: the whole layer is read from its publisher, or from the copy that is kept, and filtered here. `query` is matched in names and details, accents and case ignored | `limit` ≤ 200 (default 50); `within_km` ≤ 1,000 (default 25) |
| `find_geographic_sources` | `indicator` or `theme`, `latitude`, `longitude`, `within` | `largest_cell_metres`, `purpose`, `corroborate`, `max_reads` | | | | `from`, `to`, a month or a year; `within_km` around a point | | server: its own tables of sources, no request. Rules choose the source, and the answer shows their points | none; `max_reads` bounds what is read, at most 24 |
| `get_geographic_evidence` | `indicator`, `latitude`, `longitude`, `within` | `largest_cell_metres`, `purpose`, `corroborate`, `max_reads` | | | | `from`, `to`, a month or a year; `within_km` around a point | | server: it reads the chosen sources as the two tools around this row do, and compares what they gave | none; `max_reads` bounds what is read, at most 24 |
| `read_grid_values` | `layer`, `latitude`, `longitude` | | | | | `from`, `to`, a month or a year, for a layer that has a map for each | | server: it works out which cell of which file holds the point and asks the publisher for those bytes. Two layers ask a service for the point, rounded | none; at most 12 months or years a call, and `next_from` says where to go on |
| `list_geographic_layers` | | `kind` | | | | | | server: its own fixed list, no request | none |
| `search` | | | `query` | | | | | portal for each source; hits are assembled in the server | none; at most ten hits per portal on `tn-opendata-mcp` |
| `fetch` | `id` | | | | | | | wherever the tool that reads the same record runs | none; one document, see the tool reference for the window of a sheet or PDF |

## The monthly and yearly reports: what is read, and what is planned

`tn-publications-mcp` reads reports in PDF and prices in web pages. The tables of the Central Bank are read by day, month,
quarter or year, and the census and the survey as text ([tool reference](../04-ops-reference/TOOL-REFERENCE.md)).
[ADR-0026](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md) fixes what each PDF gives:

| Publication | As a table | As text only |
|---|---|---|
| Monthly budget bulletin (finance ministry), **available** | seven tables, issues from 2018, with `issue` and `table` | the bulletins before 2018, with `read_publication_text` |
| Monthly energy report (energy ministry), **available** | ten tables: the energy balance, trade, oil, gas, petroleum products and electricity, with `issue` and `table` | everything, every issue since September 2017, with `read_publication_text` |
| Yearly energy balance (energy ministry), **available** | the whole balance, 2010 to 2025, with `issue` | the ministry's reports on it, with `read_publication_text` |
| Wholesale food prices (agriculture observatory), **available** | the whole file of a month, for 46 months since July 2021, with `issue` | none: the files have no pages of text |
| Daily rainfall (agriculture observatory), **available** | the regions or the stations of a full report, with the day, the month and the season, and `issue` as a day; by default the newest one that has them | every report since July 2014, with `issue` as a day. The lists of the last 24 hours whose stations cannot be read are refused |

The finance laws, the half-yearly budget reports and the debt brochures of the finance ministry are read as text.

## Arguments that share a name but not a meaning

`filters` is column equality on `query_tabular_dataset` (`{"column": value}`, run by the
DataStore, no comparisons). On `get_ins_observations` it is dimension-id to element-key
equality, which the portal evaluates, and leaving a dimension out expands it rather than
meaning "the total".

`query` is full text run by the portal on `search_tunisian_open_data` and
`query_tabular_dataset`. On `find_administrative_areas` it is a code or a name: a whole name wins
over a name that only holds the words. On every other tool that takes it, it is a substring match
run in the server, accents and case ignored.

`from` and `to` are applied by the server to the rows already fetched, so they cannot reach
older rows than the fetch did. `from_year` and `to_year` are sent to the INS portal.

`sort` exists on `query_tabular_dataset` only. Every other tool fixes its own order.

`limit` counts different things; see the tool reference.

## How the table is kept true

`tests/conformance/tests/query_capabilities.rs` compares the table with the published tool
schemas in `tests/conformance/golden/tool-schemas/`. Every argument of a tool is in exactly
one of the first seven columns, no column names an argument the tool does not take, every
tool has a row, and the cap column starts with the bound its description states.

## Related documents

- [`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md): every tool's arguments, limits and what `limit` counts.
- [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md): the file and cell size caps, and what does not work.
- [ADR-0005](../05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md): why queries run where they do.
- [`COMPATIBILITY.md`](COMPATIBILITY.md): why `datastore_search_sql` is never called.
