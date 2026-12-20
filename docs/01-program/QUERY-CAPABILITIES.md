# Query capabilities, by tool

What each tool lets a caller select, filter, search, sort, project, range and page by, where
each of those runs, and the cap that applies. It describes **current behaviour only**. It does
not decide which query operations the project should add; any change to them is the owner's
decision ([ADR-0005](../05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md)).

There is no query language. Each tool family has its own typed arguments, and SQL is never
used (`datastore_search_sql` is never called; see
[`COMPATIBILITY.md`](COMPATIBILITY.md)). No tool groups, counts or aggregates for the caller.
`tests/conformance/tests/query_capabilities.rs` compares the table with the published tool
schemas in `tests/conformance/golden/tool-schemas/`: every argument of a tool is in exactly
one of the first seven columns, no column names an argument the tool does not take, every
tool has a row, and the cap column starts with the bound its schema declares.

## The columns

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
| Cap | The window bound the schema declares, then the cap that is not an argument. |

## The table

| Tool | Selects | Filter | Search | Sort | Projection | Range | Paging | Runs at | Cap |
|---|---|---|---|---|---|---|---|---|---|
| `list_portals` | none | none | none | none | none | none | none | server: the registry's last checks | none |
| `list_themes` | `portal` | none | none | none | none | none | none | portal | none |
| `list_organizations` | `portal` | none | none | none | none | none | none | portal | none |
| `search_tunisian_open_data` | `portal` | `theme`, `organization`, `tags`, `format`, `spatial_name`, `spatial_level`, `temporal_frequency`, `datastore_only` | `query` | none | none | none | `limit`, `offset` | portal; `datastore_only` narrows the returned page in the server, and a caveat says `total_matched` still counts what it removed | `limit` ≤ 50 (default 10); at most 10 `tags` |
| `get_dataset_metadata` | `dataset`, `portal` | none | none | none | none | none | none | portal | none |
| `get_resource_schema` | `resource_id`, `portal` | none | none | none | none | none | none | portal | none |
| `query_tabular_dataset` | `resource_id`, `portal` | `filters` | `query` | `sort` | `fields` | none | `limit`, `offset` | portal | `limit` ≤ 500 (default 50) |
| `read_tabular_resource` | `resource_id`, `portal`, `sheet` | none | none | none | none | none | `limit`, `offset` | server: the file is downloaded and parsed, then windowed | `limit` ≤ 500 (default 50); file and cell size caps in KNOWN-LIMITATIONS |
| `read_pdf_resource` | `resource_id`, `portal` | none | none | none | none | none | `from_page`, `pages` | server | `pages` ≤ 50 (default 10) |
| `find_cultural_sites` | none | `within_km` | `query`, `near_latitude`, `near_longitude` | none | none | none | `limit`, `offset` | server: the pinned resources are read whole, then matched, measured and windowed; `near_*` and `within_km` are a haversine radius computed here | `limit` ≤ 200 (default 50); `within_km` defaults to 25 |
| `find_cultural_events` | none | `within_km` | `query`, `near_latitude`, `near_longitude` | none | none | none | `limit`, `offset` | server, as `find_cultural_sites` | `limit` ≤ 200 (default 50) |
| `find_transport_stops` | none | `within_km` | `query`, `near_latitude`, `near_longitude` | none | none | none | `limit`, `offset` | server, as `find_cultural_sites` | `limit` ≤ 200 (default 50) |
| `find_taxi_lines` | none | `governorate` | `query` | none | none | none | `limit`, `offset` | server: each governorate resource is read, up to 500 rows, then matched | `limit` ≤ 200 (default 50); 500 rows read per resource |
| `list_climate_stations` | none | none | `query` | none | none | none | none | server: stations are resolved from the catalogue, `query` is a substring match | none |
| `get_climate_observations` | `station` | `measurement` | none | none | none | `from`, `to` | `limit`, `offset` | portal reads the newest 2,000 rows by `Date desc`, with `measurement` as an equality filter; `from`, `to`, windowing and the final order run in the server | `limit` ≤ 500 (default 100); 2,000 rows a page, at most 5 pages, so `from` cannot reach beyond what was read |
| `find_crop_production_data` | none | none | `query` | none | none | none | `limit`, `offset` | portal for the catalogue search, server for `query` (a substring match on what came back) and the schema inspection | `limit` ≤ 25 (default 10) |
| `find_water_resource_data` | none | none | `query` | none | none | none | `limit`, `offset` | server, as `find_crop_production_data` | `limit` ≤ 25 (default 10) |
| `find_agricultural_cooperatives` | none | none | `query` | none | none | none | `limit`, `offset` | server, as `find_crop_production_data` | `limit` ≤ 25 (default 10) |
| `list_ins_cubes` | none | none | none | none | none | none | none | portal | none |
| `describe_ins_cube` | `cube` | none | none | none | none | none | none | portal | none |
| `search_ins_indicators` | `cube` | `dimension` | `query` | none | none | none | `limit` | server: the cube's dictionary is fetched, then searched ignoring accents | `limit` ≤ 50 (default 10); no `offset` |
| `get_ins_observations` | `cube`, `indicators` | `region`, `filters` | none | none | none | `from_year`, `to_year` | `limit`, `offset` | portal evaluates the selection and the years; the server windows the values | `limit` ≤ 1000 (default 500), counted in values; a page also stops at 40 series |
| `list_environment_inventories` | none | none | none | none | none | none | none | server: parsed from the ministry's page | none |
| `read_environment_inventory` | `agency`, `sheet` | none | none | none | none | none | `limit`, `offset` | server: the workbook is downloaded and parsed, then windowed | `limit` ≤ 500 (default 50) |
| `search_interior_datasets` | none | `dataset_type`, `category`, `producer` | `query` | none | none | none | `limit`, `offset` | server: the portal has no API, so the listing is parsed and matched here | `limit` ≤ 200 (default 25) |
| `get_interior_dataset` | `slug` | `table` | none | none | none | none | `limit`, `offset` | server: parsed from the dataset's page, then windowed per table | `limit` ≤ 5000 (default 1000) |
| `get_administrative_divisions` | none | `governorate` | none | none | `include_delegation_names` | none | none | server: four datasets are joined here | none |
| `search` | none | none | `query` | none | none | none | none | portal for each source; hits are assembled in the server | none; at most ten hits per portal on `tn-opendata-mcp` |
| `fetch` | `id` | none | none | none | none | none | none | wherever the tool that reads the same record runs | none; one document, see the tool reference for the window of a sheet or PDF |

## One name, two meanings

- **`filters`** is column equality on `query_tabular_dataset` (`{"column": value}`, run by the
  DataStore, no comparisons). On `get_ins_observations` it is dimension-id to element-key
  equality, which the portal evaluates, and leaving a dimension out expands it rather than
  meaning "the total".
- **`query`** is full text run by the portal on `search_tunisian_open_data` and
  `query_tabular_dataset`, and a substring match run in the server on every other tool that
  takes it, accents and case ignored.
- **`from` and `to`** are applied by the server to the rows already fetched, so they cannot
  reach older rows than the fetch did. **`from_year` and `to_year`** are sent to the INS
  portal.
- **`sort`** exists on `query_tabular_dataset` only. Every other tool fixes its own order.
- **`limit`** counts different things; see the tool reference.
