# Data Model Reference

This page describes the shapes that tool results use, for a contributor writing a client or a
tool: the CKAN and INS shapes the portals return, the types the servers build from them, and the
envelope that wraps every result.

![A class diagram. A ResultEnvelope has the data, one Provenance, and lists of caveats, warnings and field classes. The Provenance names the portal, the address, the time the data was retrieved and, where it matters, the way it came, and holds the SourceTerms: producer, licence, update date, period and register entries. A Caveat is one of seven kinds.](../assets/diagrams/result-envelope.svg)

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

![An entity-relationship diagram. An Organization publishes many Packages, which are the datasets. A Package has many Resources, and any number of Groups and Tags. A Resource may have one DataStore table, which has many fields and rows.](../assets/diagrams/ckan-records.svg)

The same records serve the five CKAN portals: `Package`, `Resource`, `Organization`, `Group`, `Tag`,
`DatastoreSearchResult` and `DatastoreField`.

### Non-vanilla package fields (verified 2026-08-01)

`catalog.data.gov.tn` runs `ckanext-scheming`, so its packages carry more than plain CKAN:

| Fields | For |
|---|---|
| `spatial_geoLevel`, `spatial_geoName`, `spatial_locationType`, `spatial_locationValue` | filtering by place, which plain CKAN search cannot do |
| `temporal_startDate`, `temporal_endDate`, `temporal_frequency` | filtering by period |
| `rating`, `ratings_count`, `reuses_list` | use of the dataset |
| `title_ar`, `notes_ar`, `tag_string_ar`, `tag_string_fr` | the second language, beside the first |
| `national_theme` | nothing: see below |

| Do not | Because |
|---|---|
| model `title` and `notes` as maps of languages | `ckanext-fluent` is installed, but both are plain text in every package sampled, and `title_translated` and `notes_translated` are null |
| filter by `national_theme` | its values are raw UUIDs and test data: `ntheme_test` on 151 datasets, `AAAAX-BBBBX-00015`, several joined by commas. Themes come from `group_list` |

### DataStore field typing varies by portal

| Portal | What its columns look like |
|---|---|
| agridata, climate tables | one row per value (`_id, Date, nom_ar, nom_fr, unite, valeur`), everything typed `text`. Numbers are read out of text |
| openculture | better typed: years and counts are numbers |
| data.gov.tn | a mix of `timestamp`, `numeric` and `text` |

A DataStore type means little. Carry the declared type and the raw value.

## What the INS portal returns

![A star schema. In the middle stands an observation: a period, a unit and a value as text. Around it stand its dimensions: the indicator, which carries the attribution, the region, the scale and any dimension of the cube's own. The cube declares its dimensions and the years it covers.](../assets/diagrams/ins-cube-star.svg)

The types are `StatisticalCube`, `DimensionElement`, `Observation`, `Coverage`, `Attribution` and
`DataResponse`.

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

| Name | Form |
|---|---|
| A cube | `C_NSO`, or one of 77 `OBJ<digits>`: 78 on 2026-08-01 |
| A dimension | shared (`UNITS`, `RDS_DICT_INDICATORS_NSO`, `RDS_DICT_REGIONS_NSO`) or of one cube (`OBJ<digits>`) |
| An element | a whole number |

No observation leaves without its `Attribution`: `AttributedSeries::build` is the only way to make a series,
and `no_tool_can_emit_an_observation_without_attribution` checks it.

### The `GetData` request and response (mapped 2026-08-03)

The schema is the one the portal publishes at `http://dataportal.ins.tn/en/Api`.

| Message | Form |
|---|---|
| Request | `<QueryMessage SourceId='…'>` with a `<Period From To Frequency>` and a `<DataWhere>` of `<Dimension Id><Element>` pairs. `SourceId` is an attribute here, and an element of its own for `GetDimensionElements` |
| Response | `<Series State="Success">` with `<Set>` elements. Each has `Period`, `UNITS` and one attribute per dimension, and its value as text |

```xml
<Set Period="YEARS:2000" UNITS="1"
     RDS_DICT_INDICATORS_NSO="27523489" RDS_DICT_REGIONS_NSO="0">9031580.0000000000</Set>
```

The portal ignores a `<Dimension Id>` it does not know instead of refusing it. So the indicator and region
dimensions are taken from the cube, and any other that a caller names in `filters` is checked by
`Selection::validate_against` and refused if unknown ([`KNOWN-LIMITATIONS.md`](./KNOWN-LIMITATIONS.md)).

## Domain models, as built

As of 2027-01-02. Every model comes inside a [`ResultEnvelope<T>`](#every-result-carries-an-envelope), except
the documents of the generic `search` and `fetch`.

| Model | Type, and where it lives | Tools returning it |
|---|---|---|
| A placed thing | `places::Place`, in `places::Places` | `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` |
| A climate reading | `climate::Observation`, in `climate::Observations` | `get_climate_observations` |
| An administrative unit | `tn_geo_server::AdministrativeArea`, in `AreasFound`; the record behind it is `tn_geo::divisions::Division` | `find_administrative_areas` |
| A unit and what it is to a point | `tn_geo_server::ContainingArea`, in `ContainingAreas` | `find_containing_areas` |
| A place or a zone of a map | `tn_geo_server::FeatureRecord`, in `FeaturesFound` | `find_geographic_features` |
| What a grid holds at a point | `tn_geo_server::CellValue`, in `GridValues` | `read_grid_values` |
| A plan: which source answers and why | `tn_geo_server::evidence::plan::SourcePlan`, over `tn_geo::route::Plan` | `find_geographic_sources` |
| An answer from several sources | `tn_geo_server::evidence::answer::GeographicEvidence`, with its `Finding` list and `Validation` | `get_geographic_evidence` |
| A layer of geographic records | `tn_geo_server::Layer`, in `LayerList` | `list_geographic_layers` |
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

![A class diagram. Read as a table, a publication gives columns, one for each year, month or day, and rows whose values are keyed by the column. Read as text it gives pages. Foreign trade gives lines with a partner, a period, a quantity and a value. Public procurement gives notices, and one result with its winners.](../assets/diagrams/publication-records.svg)

Each example is a part of an answer of `tn-publications-mcp`, on a file recorded in
[`fixtures/publications/`](../../fixtures/publications/README.md). A test
(`crates/tn-publications/tests/data_model_examples.rs`) fails when one differs from what the program gives. No
publisher has a field of its own.

| Publisher | Source | What to notice |
|---|---|---|
| [Finance ministry](#finance-ministry) | a yearly workbook | a plan and a result of one year are two values |
| [Energy ministry](#energy-ministry) | a page of a PDF | `printed` is the line as the page shows it |
| [Agriculture observatory](#agriculture-observatory) | an HTML file of one month | columns have names; their units are in `columns` |
| [Central Bank](#central-bank) | a page for the days asked for | one euro in dinars |
| [Statistics institute](#statistics-institute) | one line of a yearly file | olive oil sold to Spain, as Tunisia recorded it |
| [Eurostat](#eurostat) | the same product, country and month | as Spain recorded it |
| [Public procurement](#public-procurement) | the page of one result | amounts stay as the page writes them |
| [Water observatory](#water-observatory) | the first line of a post | a text has pages and nothing else |

### Finance ministry

The digits are those of the cell.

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

### Energy ministry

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

### Agriculture observatory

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

### Central Bank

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

### Statistics institute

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

### Eurostat

UN Comtrade's lines have the same form. None is shown, because its terms do not let others publish its data.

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

### Public procurement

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

### Water observatory

```json
{
  "page": 1,
  "publication": "watchwater/monthly-alerts",
  "text": "🚨 La carte de la soif – Novembre 2026 💧"
}
```

## Models specified and not built

| Specified | Not built, because |
|---|---|
| `CropProductionRecord`, `WaterResourceRecord` (MCP-02 § 5) | a survey found 309 different schemas in 360 DataStore resources. Crop and unit are written into column names (`Production lait bovin (tonne)`), and some tables have years as columns. One form would need 309 mappings, most for one resource, and would drop in silence what it could not map. `DataTable` says which tables can be queried and what their columns are: one more call, and no invented classes ([`agri.rs`](../../crates/tn-ckan-server/src/agri.rs)) |
| `CulturalInstitution` and `CulturalEvent`, as two types | both are a name, a point, a venue, a category and a source. They are one type, so the reading of coordinates, the check that a point is in Tunisia and the order by distance exist once |
| `EnergyBalanceRecord`, `MiningProductionRecord`, `UsefulAddress` (MCP-08) | the portal has answered HTTP 503 on every path since 2026-08-17, and what its data look like cannot be seen |

## Every result carries an envelope

| Part | Holds |
|---|---|
| `data` | the answer |
| `source` | a `Provenance`: the portal, the address, the time the data was retrieved, and `terms` ([`reuse-conditions-register.md`](../07-reference/reuse-conditions-register.md)) |
| `caveats` | what to know about it, in a form for code |
| `warnings` | the same as sentences, for a model |
| `field_classes` | for each field that is not the source's own value: transformed, calculated or merged |

| To build one | Use |
|---|---|
| for data that was read | `for_portal(data, portal, url, at)`, which will not do without the address |
| for an answer that no publisher's document stands behind | `for_server`: what this process measured (`list_portals`), what the program lists from its own tables (`list_publications`, `list_geographic_layers`), what it would read (`find_geographic_sources`), and an evidence answer for which no source answered |

`tests/conformance/tests/provenance.rs` holds both rules.

## Tabular file models

Only 4.1% of the national catalogue's resources could be queried in the DataStore on 2026-12-21. The rest are
files, and `tn-tabular` has types for them:

| Type | Holds |
|---|---|
| `TabularTable` | columns, rows, and whether the table was cut |
| `ColumnType` | the type that was inferred: integer, float, boolean, text or empty. The raw value stays beside it |
| `HeaderConfidence` | how sure the program is that it found the header row: high, low or none |

## Normalization principle

| Rule | Example |
|---|---|
| Keep the source's own fields; add a normalised one only when its mapping is confirmed | |
| When the source is malformed, show it | transport's `taxis-collectifs`, where the header row became a column name |

How numbers, dates, time zones, units and currencies are read:
[`value-conventions.md`](../07-reference/value-conventions.md).
