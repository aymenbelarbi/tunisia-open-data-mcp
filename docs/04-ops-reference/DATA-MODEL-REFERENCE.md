# Data Model Reference

This page describes the shapes that tool results use, for a contributor writing a client or a
tool: the CKAN and INS shapes the portals return, the types the servers build from them, and the
envelope that wraps every result.

![A result envelope holds four parts: data, source, caveats and warnings. The source holds the portal, the URL, the time the data was retrieved and the terms. The terms hold the producer, the licence as published, the source's update date, the register ids and whether this product derived the result. The warnings repeat the caveats as sentences.](../assets/diagrams/result-envelope.svg)

## Contents

- [What CKAN portals return](#what-ckan-portals-return)
- [What the INS portal returns](#what-the-ins-portal-returns)
- [Domain models, as built](#domain-models-as-built)
- [One real answer of each publisher](#one-real-answer-of-each-publisher)
- [Models specified and not built](#models-specified-and-not-built)
- [Every result carries an envelope](#every-result-carries-an-envelope)
- [Tabular file models](#tabular-file-models)
- [Normalization principle](#normalization-principle)

## What CKAN portals return

The generic CKAN models are `Package`, `Resource`, `Organization`, `Group`, `Tag`,
`DatastoreSearchResult` and `DatastoreField`.

### Non-vanilla package fields (verified 2026-08-01)

`catalog.data.gov.tn` runs `ckanext-scheming`, so packages carry fields beyond the CKAN base
schema. They allow spatial and temporal filtering that plain CKAN search cannot express:

```
spatial_geoLevel  spatial_geoName  spatial_locationType  spatial_locationValue
temporal_startDate  temporal_endDate  temporal_frequency
rating  ratings_count  reuses_list  national_theme
```

Bilingual content lives in flat sibling fields, not language dicts:

```
title_ar  notes_ar  tag_string_ar  tag_string_fr
```

`ckanext-fluent` is installed, but `title` and `notes` are plain strings across all sampled
packages and `title_translated` and `notes_translated` are null. Model them as `String`, not
`HashMap<String, String>`.

Do not model `national_theme` as a usable facet. Its values are raw UUIDs plus literal test data
(`ntheme_test` on 151 datasets, `AAAAX-BBBBX-00015`, comma-joined multi-values). Theme
navigation uses `group_list`.

### DataStore field typing varies by portal

- agridata climate tables are long-format (`_id, Date, nom_ar, nom_fr, unite, valeur`) with all
  values typed `text`, so numbers must be parsed from strings.
- openculture tables are better typed (numeric years and counts).
- data.gov.tn returns mixed `timestamp`, `numeric` and `text`.

Do not assume DataStore types are meaningful. Carry the declared type and the raw value.

## What the INS portal returns

The INS shapes are `StatisticalCube`, `DimensionElement`, `Observation`, `Coverage`,
`Attribution` and `DataResponse`.

### The `GetStructure` response (verified 2026-08-01)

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

The portal lists 78 cubes (on 2026-08-01). Their ids are `C_NSO` plus 77 `OBJ<digits>`.
Dimension ids are either shared (`UNITS`, `RDS_DICT_INDICATORS_NSO`, `RDS_DICT_REGIONS_NSO`) or
per-cube (`OBJ<digits>`). Elements are bare integers.

`Attribution` is mandatory on every data-bearing response. `AttributedSeries::build` enforces it
where a series is built, and the schema test `no_tool_can_emit_an_observation_without_attribution`
checks it. The type of an observation does not carry it.

### The `GetData` request and response (mapped 2026-08-03)

`GetData` is mapped from the schema the portal publishes at `http://dataportal.ins.tn/en/Api`.
The request is a `<QueryMessage SourceId='…'>` carrying a `<Period From To Frequency>` and a
`<DataWhere>` of `<Dimension Id><Element>` pairs. `SourceId` is an attribute here and a child
element for `GetDimensionElements`.

The response is a `<Series State="Success">` of `<Set>` elements. Each carries `Period`, `UNITS`
and one attribute per dimension, with the value as text:

```xml
<Set Period="YEARS:2000" UNITS="1"
     RDS_DICT_INDICATORS_NSO="27523489" RDS_DICT_REGIONS_NSO="0">9031580.0000000000</Set>
```

Two consequences follow for the model. `AttributedSeries::build` is the only constructor, so an
observation cannot exist without its `Attribution`. And the portal drops an unrecognised
`<Dimension Id>` instead of rejecting it, so the indicator and region dimensions are resolved
from the cube. Any other dimension id a caller names in `filters` is checked against the cube's
declared dimensions by `Selection::validate_against` and refused if unknown. See
[`KNOWN-LIMITATIONS.md`](./KNOWN-LIMITATIONS.md).

## Domain models, as built

The table below is current as of 2027-01-01. Every model is returned inside a `ResultEnvelope<T>`,
never bare, except the generic `search` and `fetch` documents. A caller therefore always gets
provenance and caveats alongside the data.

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
| Rows from the DataStore | `rows::QueryResult`, whose `QueryOutcome` is `Rows` or `NotQueryable` | `query_tabular_dataset` |
| Rows from a file | `rows::TabularResult` | `read_tabular_resource` |
| Pages from a PDF | `rows::PdfResult` | `read_pdf_resource` |
| An agency inventory | `tn_html_crawl::InventoryTable`, and the list of them as `WorkbookList` | `read_environment_inventory`, `list_environment_inventories` |
| An interior dataset | `InteriorDatasetDetail`, in `DatasetSearch` for a search; `AdministrativeDivisions` for the division hierarchy | `get_interior_dataset`, `search_interior_datasets`, `get_administrative_divisions` |
| A table of a publisher of files | `tn_publications::PublicationTable`, with a `SeriesColumn` per year, month or day and a `TableRow` per label, whose values are keyed by the column; the list of publications as `PublicationList`, the dates of one as `PublicationIssues` | `read_publication_table`, `list_publications`, `list_publication_issues` |
| A line of foreign trade | `tn_publications::TradeLine`, in `TradeLines` | `get_foreign_trade` |
| A public tender or its result | `tn_publications::Notice` in `Notices`; one result in full as `Award` with its `Winner`s | `search_public_procurement` |
| Pages of a law, a report or a brochure | `tn_publications::PublicationText` | `read_publication_text` |
| Portals, themes, organisations | `PortalReport` (a list), `ThemeList`, `OrganizationList` | `list_portals`, `list_themes`, `list_organizations` |
| A generic search hit and document | `tn_mcp_common::SearchHits` (each `SearchHit` has `id`, `title`, `text`, `url`, `terms`, `portal`, `retrieved_at`) and `FetchedDocument`; not wrapped in an envelope | `search`, `fetch` on every server |
| An INS series | `observations::AttributedLine` (attribution once, coordinates and their names, `Point`s), in `AttributedSeries` | `get_ins_observations` |
| An INS indicator | `server::IndicatorMatch`, in `IndicatorSearch` | `search_ins_indicators` |
| An INS cube | `server::CubeSummary` / `CubeDetail` | `list_ins_cubes`, `describe_ins_cube` |

## One real answer of each publisher

Each example is a part of an answer of `tn-publications-mcp`, on a file recorded in
[`fixtures/publications/`](../../fixtures/publications/README.md). `crates/tn-publications/tests/data_model_examples.rs`
fails when one differs from what the program gives. No publisher has a field of its own.

**Finance ministry,** a yearly workbook. A plan and a result of one year are two values. The digits are those of the cell.

```json
{
  "publication": "finances/public-finance-indicators",
  "row": {
    "at": 8,
    "label": "Déficit Budgétaire (*)",
    "unit": "million TND",
    "values": {
      "2022 amended_budget_law": -11048.999999999993,
      "2022 budget_law": -9124.0,
      "2022 result": -11061.819999999992,
      "2023 amended_budget_law": -12288.0,
      "2023 budget_law": -8507.000000000007,
      "2023 result": -11658.430000000008,
      "2024 budget_law": -11515.0,
      "2024 result": -10782.969999999994,
      "2025 budget_law": -10150.0,
      "2025 result": -9249.05999999999,
      "2026 budget_law": -11365.0
    }
  }
}
```

**Energy ministry,** a page of a PDF. `printed` is the line as the page shows it.

```json
{
  "publication": "energiemines/monthly-report",
  "row": {
    "at": 12,
    "label": "Solde avec comptabilisation de la redevance / Balance, the royalty counted as a national resource",
    "printed": "-6248 | -3158 | -5283 | -5923",
    "values": {
      "2025 result": -6248.0,
      "January-October 2015 result": -3158.0,
      "January-October 2025 result": -5283.0,
      "January-October 2026 provisional": -5923.0
    }
  }
}
```

**Agriculture observatory,** an HTML file of one month. The columns have names, and their units are in `columns`.

```json
{
  "publication": "onagri/wholesale-prices",
  "row": {
    "at": 3,
    "label": "خوخ",
    "values": {
      "days": 27.0,
      "price 2025": 2967.0,
      "price 2026": 4235.0,
      "price change": 43.0,
      "quantity 2025": 845.0,
      "quantity 2026": 469.0,
      "quantity change": -44.0
    }
  }
}
```

**Central Bank,** a page for the days asked for. One euro in dinars.

```json
{
  "publication": "bct/daily-rates",
  "row": {
    "at": 2,
    "label": "Euro",
    "values": {
      "2026-12-28": 3.31259
    }
  }
}
```

**Statistics institute,** one line of a file of the year. Tunisia's record of the olive oil it sold to Spain.

```json
{
  "line": {
    "partner": "ESPAGNE",
    "partner_code": 724,
    "period": "2026-01",
    "quantity": 12891978.0,
    "value": 145686938.854
  },
  "publication": "ins/trade",
  "quantity_unit": "kg",
  "value_unit": "TND"
}
```

**Eurostat,** the same product, country and month as Spain recorded it. UN Comtrade's lines have the same form. None is shown, because its terms do not let others publish its data.

```json
{
  "line": {
    "partner": "Spain",
    "partner_code": 724,
    "period": "2026-01",
    "quantity": 63793.8,
    "value": 23799855.0
  },
  "publication": "eurostat/trade",
  "quantity_unit": "100 kg",
  "value_unit": "EUR"
}
```

**Public procurement,** the page of one result. Amounts stay as the page writes them.

```json
{
  "award": {
    "before_tax": "703713.02 TND",
    "buyer": "Société d'Exploitation du Canal et Adduction des Eaux du Nord",
    "outcome": "Attribué",
    "published": "27.12.2026",
    "subject": "Portefeuille assurance 2027-2028-2029",
    "tender": "Tender-104108",
    "winners": [
      {
        "company": "ZITOUNA TAKAFUL",
        "nationality": "TUNISIE",
        "region": "TUNIS",
        "registry_number": "1183749M",
        "small_firm": "Non"
      }
    ],
    "with_tax": "787735.532 TND"
  },
  "publication": "marchespublics/awards"
}
```

**Water observatory,** the first line of a post. A text has pages and nothing else.

```json
{
  "page": 1,
  "publication": "watchwater/monthly-alerts",
  "text": "🚨 La carte de la soif – Novembre 2026 💧"
}
```

## Models specified and not built

Three groups of specified models do not exist, each for its own reason.

`CropProductionRecord` and `WaterResourceRecord` were specified as normalised records in MCP-02
§ 5. A survey of every DataStore resource matching those subjects found 309 distinct schemas
across 360 resources. The crop and the unit are written into column names
(`Production lait bovin (tonne)`) and several tables are pivoted with years as columns. A
normalised record would need 309 mappings, most covering one resource, and would silently drop
whatever it failed to map. `DataTable` says which tables are queryable and what columns they
carry. That costs one extra round trip and invents no taxonomy. See
[`agri.rs`](../../crates/tn-ckan-server/src/agri.rs).

`CulturalInstitution` and `CulturalEvent` are one type. Both are a name, a point, an optional
venue and category, and a source dataset. Two structs would hold two copies of the same DMS
parsing, Tunisia bounds check and haversine ordering.

`EnergyBalanceRecord`, `MiningProductionRecord` and `UsefulAddress` were specified for MCP-08,
whose portal is down: HTTP 503 on every path since 2026-08-17, cause not observable (it showed a
Drupal 7 database failure before that). They are not modelled until the portal returns.

## Every result carries an envelope

`ResultEnvelope<T>` (`tn-mcp-common`) has four parts: `data`, `source`, `caveats` and `warnings`.

`source` is a `Provenance`. It holds the portal, the URL, the time the data was retrieved and
`terms`: the producer, the licence as published, the source's update date, the register ids of
the sources behind the result and whether this product derived it
([`reuse-conditions-register.md`](../07-reference/reuse-conditions-register.md)).

Construct the envelope with `for_portal(data, portal, url, at)`, which takes the source URL as a
required argument. Only `list_portals` uses `for_server`, because its answer is a measurement
this process took and not a document it read. `tests/conformance/tests/provenance.rs` enforces
both.

`warnings` repeats `caveats` as sentences on purpose. The structured form is for code, and the
prose is what a model reads.

## Tabular file models

Only 4.1% of national-catalog resources were DataStore-queryable when counted on 2026-12-21. The rest are XLSX, CSV or XLS
files, so the shared `tabular` crate defines its own core types:

- `TabularTable`: column names, inferred types, rows and the total row count.
- `ColumnType`: the inferred type, kept alongside the raw string value.
- `HeaderConfidence`: header detection is heuristic, so a low confidence must be reportable.

## Normalization principle

Keep raw source fields available in generic payloads, and expose normalized fields only after
the mapping is confirmed. Where upstream data is known to be malformed, normalization must
degrade visibly and never emit garbage silently. An example is transport's `taxis-collectifs`,
whose header row became a column name.

How numbers, dates, time zone, units and currency in those values are read:
[`value-conventions.md`](../07-reference/value-conventions.md).
