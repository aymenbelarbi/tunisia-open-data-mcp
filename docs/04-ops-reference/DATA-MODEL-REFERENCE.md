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

**78 cubes.** Ids are `C_NSO` plus 77 `OBJ<digits>`. Dimension ids are either shared
(`UNITS`, `RDS_DICT_INDICATORS_NSO`, `RDS_DICT_REGIONS_NSO`) or per-cube (`OBJ<digits>`).
Elements are bare integers. `Attribution` is mandatory on every data-bearing response —
make the observation struct unconstructable without it.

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
dimension ids are resolved from the cube and never accepted as tool arguments — see
[`KNOWN-LIMITATIONS.md`](./KNOWN-LIMITATIONS.md).

## Domain-normalized models
- ClimateObservation
- CropProductionRecord
- WaterResourceRecord
- TransportStop
- CollectiveTaxiLine
- CulturalInstitution
- CulturalEvent
- OpenDataFile
- InventoryEntry

`EnergyBalanceRecord`, `MiningProductionRecord` and `UsefulAddress` were specified for
MCP-08, whose portal is dead (Drupal 7 with a failed database). They are **not modelled**
until that portal returns.

## Tabular file models

Because only 7.5% of national-catalog resources are DataStore-queryable and the rest are
XLSX/CSV/XLS, the shared `tabular` crate contributes its own core types:

- `TabularTable` — column names, inferred types, rows, total row count
- `ColumnType` — inferred, alongside the raw string value
- `HeaderConfidence` — header detection is heuristic and must be reportable as low

## Normalization principle
Keep raw source fields available in generic payloads, and expose normalized fields only
after mapping is confirmed. Where upstream data is known-malformed — transport's
`taxis-collectifs` header row became a column name — normalization must degrade visibly
rather than silently emitting garbage.
