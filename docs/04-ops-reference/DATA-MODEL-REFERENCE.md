# Data Model Reference

## Purpose
This document summarizes the canonical data shapes used across the family.

## CKAN generic models
- Package
- Resource
- Organization
- Group
- Tag
- DatastoreSearchResult
- DatastoreField

### Non-vanilla package fields (verified 2026-08-01)

`catalog.data.gov.tn` runs `ckanext-scheming`, so packages carry fields beyond the CKAN
base schema. These are an asset, not noise — they enable spatial and temporal filtering
that plain CKAN search cannot express:

```
spatial_geoLevel  spatial_geoName  spatial_locationType  spatial_locationValue
temporal_startDate  temporal_endDate  temporal_frequency
rating  ratings_count  reuses_list  national_theme
```

**Bilingual content lives in flat sibling fields, not language dicts:**

```
title_ar  notes_ar  tag_string_ar  tag_string_fr
```

Although `ckanext-fluent` is installed, `title` and `notes` are **plain strings** across
all sampled packages and `title_translated` / `notes_translated` are null. Model them as
`String`, not `HashMap<String, String>`.

**`national_theme` must not be modelled as a usable facet.** Its values are raw UUIDs plus
literal test data (`ntheme_test` on 151 datasets, `AAAAX-BBBBX-00015`, comma-joined
multi-values). Theme navigation uses `group_list`.

### DataStore field typing varies by portal
- agridata climate tables are long-format (`_id, Date, nom_ar, nom_fr, unite, valeur`)
  with **all values typed `text`** — numbers must be parsed from strings.
- openculture tables are better typed (numeric years and counts).
- data.gov.tn returns mixed `timestamp` / `numeric` / `text`.

Do not assume DataStore types are meaningful; carry the declared type and the raw value.

## INS models
- StatisticalCube
- DimensionElement
- Observation
- Coverage
- Attribution
- DataResponse

### Verified INS wire shape (`GetStructure`, 2026-08-01)

```xml
<Structure Status="Success">
  <Sources>
    <Source Key="642316" Id="C_NSO" Name="Socio-économique">
      <Description>…</Description>
      <Dimensions>
        <Dimension Status="Success" Id="UNITS" Key="31315" Name="Échelle"
                   LastUpdated="…" DimensionType="Custom">…
      </Dimensions>
      <Period><StartYear>…</StartYear><FinishYear>…</FinishYear></Period>
```

**78 cubes** (on 2026-08-01). Ids are `C_NSO` plus 77 `OBJ<digits>`. Dimension ids are either shared
(`UNITS`, `RDS_DICT_INDICATORS_NSO`, `RDS_DICT_REGIONS_NSO`) or per-cube (`OBJ<digits>`).
Elements are bare integers. `Attribution` is mandatory on every data-bearing response; it is
enforced where a series is built (`AttributedSeries::build`) and by the schema test
`no_tool_can_emit_an_observation_without_attribution`, not by the type of an observation.

`GetData` is **mapped** (2026-08-03), from the schema the portal publishes at
`http://dataportal.ins.tn/en/Api`. The request is a `<QueryMessage SourceId='…'>` carrying
a `<Period From To Frequency>` and a `<DataWhere>` of `<Dimension Id><Element>` pairs;
note that `SourceId` is an *attribute* here but a *child element* for
`GetDimensionElements`. The response is a `<Series State="Success">` of `<Set>` elements,
each carrying `Period`, `UNITS` and one attribute per dimension, with the value as text:

```xml
<Set Period="YEARS:2000" UNITS="1"
     RDS_DICT_INDICATORS_NSO="27523489" RDS_DICT_REGIONS_NSO="0">9031580.0000000000</Set>
```

Two consequences for the model. `Attribution` is mandatory on every data-bearing response,
so `AttributedSeries::build` is the only constructor and an observation cannot exist
without it. And an unrecognised `<Dimension Id>` is dropped rather than rejected, so
the indicator and region dimensions are resolved from the cube, and any other dimension id
a caller names in `filters` is checked against the cube's declared dimensions by
`Selection::validate_against` and refused if unknown — see
[`KNOWN-LIMITATIONS.md`](./KNOWN-LIMITATIONS.md).

## Domain models, as built

This section named nine model types before any of them existed. Six were built under
different names, two were **deliberately not built**, and one turned out to be two types.
What follows is the tree, as of 2026-12-18.

Every one of these is returned inside a `ResultEnvelope<T>` — never bare, except the generic
`search` and `fetch` documents below — so a caller always gets provenance and caveats
alongside the data.

| Model | Type, and where it lives | Tools returning it |
|---|---|---|
| A placed thing | `places::Place`, in `places::Places` | `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` |
| A climate reading | `climate::Observation`, in `climate::Observations` | `get_climate_observations` |
| A weather station | `climate::Station` with its `Measurement` list, in `climate::Stations` | `list_climate_stations` |
| A collective-taxi line | `taxi::TaxiLine`, in `taxi::TaxiLines` | `find_taxi_lines` |
| A queryable statistical table | `agri::DataTable`, in `agri::DataTables` | `find_crop_production_data`, `find_water_resource_data` |
| A dataset, summarised | `catalog::DatasetSummary`, in `catalog::SearchResults` | `search_tunisian_open_data` |
| A dataset, in full | `server::DatasetDetail` | `get_dataset_metadata` |
| A resource's columns | `server::ResourceSchema` | `get_resource_schema` |
| Rows from the DataStore | `rows::QueryResult`, whose `QueryOutcome` is `Rows` **or** `NotQueryable` | `query_tabular_dataset` |
| Rows from a file | `rows::TabularResult` | `read_tabular_resource` |
| Pages from a PDF | `rows::PdfResult` | `read_pdf_resource` |
| An agency inventory | `tn_html_crawl::InventoryTable`, and the list of them as `WorkbookList` | `read_environment_inventory`, `list_environment_inventories` |
| An interior dataset | `InteriorDatasetDetail`, in `DatasetSearch` for a search; `AdministrativeDivisions` for the division hierarchy | `get_interior_dataset`, `search_interior_datasets`, `get_administrative_divisions` |
| Portals, themes, organisations | `PortalReport` (a list), `ThemeList`, `OrganizationList` | `list_portals`, `list_themes`, `list_organizations` |
| A generic search hit and document | `tn_mcp_common::SearchHits` (each `SearchHit` has `id`, `title`, `text`, `url`, `terms`, `portal`, `retrieved_at`) and `FetchedDocument`; not wrapped in an envelope | `search`, `fetch` on every server |
| An INS series | `observations::AttributedLine` (attribution once, coordinates and their names, `Point`s), in `AttributedSeries` | `get_ins_observations` |
| An INS indicator | `server::IndicatorMatch`, in `IndicatorSearch` | `search_ins_indicators` |
| An INS cube | `server::CubeSummary` / `CubeDetail` | `list_ins_cubes`, `describe_ins_cube` |

### Three of the specified models were not built, on purpose

- **`CropProductionRecord` and `WaterResourceRecord`.** MCP-02 § 5 specified normalised
  records. A survey of every DataStore resource matching those subjects found **309
  distinct schemas across 360 resources**, with the crop and the unit written into column
  *names* (`Production lait bovin (tonne)`) and several tables pivoted with years as
  columns. A normalised record would need 309 mappings, most covering one resource, and
  would silently drop whatever it failed to map. `DataTable` says which tables are
  queryable and what columns they carry instead — one extra round trip, no invented
  taxonomy. See [`agri.rs`](../../crates/tn-ckan-server/src/agri.rs).
- **`CulturalInstitution` and `CulturalEvent` are one type.** Both are a name, a point, an
  optional venue and category, and a source dataset. Two structs would have been two
  copies of the same DMS parsing, Tunisia bounds check and haversine ordering.
- **`EnergyBalanceRecord`, `MiningProductionRecord`, `UsefulAddress`** were specified for
  MCP-08, whose portal is down: HTTP 503 on every path since 2026-08-17, cause not
  observable (it showed a Drupal 7 database failure before that). Not modelled until it
  returns.

### Every result carries an envelope

`ResultEnvelope<T>` (`tn-mcp-common`) is `data`, `source`, `caveats` and `warnings`. `source`
(`Provenance`) holds the portal, the URL, the time the data was retrieved and `terms`: the
producer, the licence as published, the source's update date and the register ids of the sources
behind the result and whether this product derived it ([`reuse-conditions-register.md`](../07-reference/reuse-conditions-register.md)).
Construct it with `for_portal(data, portal, url, at)`, which takes the source URL as a
required argument — `list_portals` alone uses `for_server`, because its answer is a
measurement this process took rather than a document it read.
`tests/conformance/tests/provenance.rs` enforces both.

`warnings` duplicates `caveats` as sentences on purpose: the structured form is for code,
and the prose is what a model actually reads.

## Tabular file models

Because only 3.7% of national-catalog resources are DataStore-queryable and the rest are
XLSX/CSV/XLS, the shared `tabular` crate contributes its own core types:

- `TabularTable` — column names, inferred types, rows, total row count
- `ColumnType` — inferred, alongside the raw string value
- `HeaderConfidence` — header detection is heuristic and must be reportable as low

## Normalization principle
Keep raw source fields available in generic payloads, and expose normalized fields only
after mapping is confirmed. Where upstream data is known-malformed — transport's
`taxis-collectifs` header row became a column name — normalization must degrade visibly
rather than silently emitting garbage.

How numbers, dates, time zone, units and currency in those values are read: [`value-conventions.md`](../07-reference/value-conventions.md).
