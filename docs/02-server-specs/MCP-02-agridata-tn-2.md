# MCP-02 — agridata.tn Agriculture, Water, Fisheries Open Data

## 0. Document control
- **MCP name:** tn-agridata-mcp
- **Tier:** 1
- **Source portal:** https://catalog.agridata.tn
- **Underlying platform:** CKAN 2.10.4 with DataStore and xloader
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 1,164 datasets, 55 organizations (2026-12-11; 1,132 and 43+ on 2026-08-01), 62% of resources DataStore-active (2026-08)
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client` from MCP-01.


## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged, as `tn-agridata-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. This portal shares `tn-ckan-server` with MCP-01, MCP-04 and MCP-05 and
differs only by profile, so `tn-agridata-mcp` serves MCP-01's eleven tools plus the
five domain tools below (16 tools; [`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)). See
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1 for the name mapping.

Measured here and nowhere else: **284 of 455 sampled resources are DataStore-active
(62%)**, by far the best row-query coverage in the family, and every value is typed as
text upstream — including the numbers.

**Five domain tools ship**, all agridata-only, and none takes a `portal` argument:

| § 5 asked for | Shipped as | Notes |
|---|---|---|
| `getclimateobservations` | `list_climate_stations` + `get_climate_observations` | Split in two: the station identifiers are 60-character portal slugs no caller can guess, so listing them is a requirement, not a nicety |
| `getcropproduction` | `find_crop_production_data` | Returns which tables are queryable, with their real columns, rather than normalised records — the reasoning is under *Why crop and water return tables rather than records*, below |
| `getwaterresources` | `find_water_resource_data` | Same shape, same reasoning |
| `listagriculturalcooperatives` | `find_agricultural_cooperatives` | Built 2026-08-17, after a refusal on a count that was wrong — see below |

**What the climate and table tools do now** (`crates/tn-ckan-server/src/climate.rs`, `agri.rs`):

- `get_climate_observations` reads one page of the newest 2,000 rows when `from` is absent. With
  `from` it reads older pages by `offset` until a row older than `from` is read, the station has
  no more rows, or 5 pages (10,000 rows) are read, and reports `oldest_observation_read` and
  `window_start_reached`; a window the ceiling did not reach is flagged `false` with a
  `window_not_reached` caveat, never presented as complete (#188). The ceiling of 5 pages is
  provisional. Values the portal stores as non-numeric text are excluded and counted in
  `unparseable_values`; rows whose `Date` is not a readable date are counted in
  `unreadable_dates`. `from` and `to` are compared as dates, not as text (#314).
  `unparseable_values` counts only rows inside the window, and its caveat states the rows of the
  window as the denominator (#283).
- The zone of the station `Date` values is **not established**: no recorded fixture or portal
  document states it and the values carry no offset. Bounds are compared as the clock time
  written; a trailing `Z` is accepted, not converted, and the answer carries a caveat. Chosen
  over refusing `Z` so callers who pass it keep working; reconsider if a live check settles the
  zone (#283).
- The station search is one request of 100 datasets. When the portal's reported total is larger,
  both climate tools add a partial-coverage caveat and a "station not found" error says the
  index was cut (#283).
- `list_climate_stations`, `find_crop_production_data`, `find_water_resource_data` and
  `find_agricultural_cooperatives` read one DataStore resource per item. Those reads share a cache
  (10 minutes fresh, no grace period) with single-flight, never more than 4 in flight, and a
  20-second budget: a call returns what answered and names each read that did not, with its
  failure kind (#160). The 4 is provisional until the fan-out budget decision (#144).
- The table finders return at most `limit` tables (1 to 25, 10 unasked) and page by `offset` over
  resources; they stop reading schemas once `limit` tables are collected.

**Why the climate tools need no resource map.** A survey of 183 queryable resources found
**151 distinct schemas** — worse than openculture. But the datasets named
`station-climatique-*` all share exactly one: `Date, nom_ar, nom_fr, unite, valeur`, every
column typed `text`. One schema means stations resolve at call time from the name prefix,
and a pinned map would be a file to maintain for no benefit.

**One schema is not one vocabulary, and confusing the two shipped a bug.** The first
version baked the *values* of `nom_fr` into a twelve-entry constant taken from one station's
first 500 rows, and used it both to advertise what a station records and to reject anything
else. Re-measured 2026-08-03 across every station that answers:

| | |
|---|---|
| Distinct measurements | **27** |
| Per station | **2 to 13** |
| Stations the constant described correctly | **1 of 17** |
| Real measurements it refused | **15**, incl. `Air pressure`, `Température`, `Rayonnement solaire` |

The stations are two firmware families with **no shared measurement name**: eight report
`Température`, five report `HC Air temperature`, none report both. The accent-folding
fallback mapped the French name onto the English one, so a station whose entire output is
temperature returned a *successful* result with zero rows.

Vocabularies are now read per station from its own rows —
`datastore_search?fields=nom_fr,unite&distinct=true`, which answers in 12 rows out of
30,768, so there was never an efficiency argument for guessing. An unrecognised name is
passed through rather than rejected: "no rows for that here" is a claim this code can make,
"the portal does not record that" is not. This was #40, closed as completed.

Three names carry more than one unit upstream — `Température` and `Point de Rosée` as both
`°C` and `°c`, and `Pression atmosphérique` as both `hPa` and `mm/j`, which is a rainfall
unit and cannot be a pressure. Every unit a station reports for a name is returned, so the
contradiction is visible rather than resolved arbitrarily.

**Why crop and water return tables rather than records.** § 5 asks for normalised
`CropProductionRecord` and `WaterResourceRecord`. Surveying the corpus those would be built
from says that cannot be done honestly. Measured 2026-08-03 across every DataStore-active
resource matching `production`, `eau`, `barrage` or `peche`:

| | |
|---|---|
| Resources | **360** |
| Distinct schemas | **309** |
| Largest cluster | 12 resources, 187 rows |

Nine in ten resources share a schema with nothing else. The crop and the unit are written
into *column names* — `Production lait bovin (tonne)`, `Amande_production_tonne`,
`lmsHt lmbdhwr@ mn lqmH lSlb` — several tables are pivots with years as columns, and some
are transliterated Arabic. A normalised record would need 309 mappings, most covering one
resource, and would quietly drop whatever it failed to map.

So `find_crop_production_data` and `find_water_resource_data` return **which tables are
queryable, with their real columns and row counts**, for `query_tabular_dataset` to read.
The filter is the value — DataStore-active, non-empty, and carrying a resolvable period and
area column: **178 of the 360**, a figure pinned by a test over the recorded fixture. No
resource map is pinned, because the top fifteen resources cover barely half the rows and
keyword classification is unreliable — `la-production-des-cereales` lands in "water" on a
naive title match, since its columns mention irrigation.

**`listagriculturalcooperatives` ships, under the name `find_agricultural_cooperatives`,
and the number that refused it was a search artefact.**

The refusal recorded here read: *the portal holds one cooperative dataset — Sociétés
Coopératives de Services Agricoles, Gouvernorat de Jendouba — covering one governorate of
24, and a nationally-named tool over a single governorate is a confident answer from one
sample.* The premise was wrong. `cooperative` finds one dataset because the portal titles
them **`mutuelle`**: SMSA, *Sociétés Mutuelles de Services Agricoles*. Re-measured
2026-08-17, the subject is **14 datasets across 13 of 24 governorates, and 16 under the
tool's four-term union**.

The reasoning was sound and applied to a count produced by asking the wrong word — which
is why `decisions_live.rs` now re-runs the counts that close decisions instead of quoting
them. See #61 and `docs/01-program/COMPATIBILITY.md § MCP-02`.

**Coverage is still regional rather than national, and the tool says so** in a caveat on
every result, naming the producing organisation on each table. `GDA` — *Groupements de
Développement Agricole* — is deliberately excluded: a different legal form, and adding it
takes the subject from 16 datasets to 37, which is a different question wearing this
one's name.

Evidence: `fixtures/ckan/agridata_datastore_schemas.json` (the climate corpus) and
`fixtures/ckan/agridata_domain_schemas.json` (crop and water), regenerable with
`./scripts/survey-portal.sh agridata` or the `agridata_survey` live test.

## 1. Domain and use cases
The agriculture portal publishes datasets on crop production, livestock, irrigation, climate stations, water resources, fisheries, and agricultural cooperatives.

### What this MCP should expose
- Climate observations.
- Crop production by governorate and year.
- Water resource exploitation data.
- Cooperative and directory-like reference data.
- Generic CKAN search and metadata access.

### Primary user questions
- What was olive production in governorate X in year Y?
- Give rainfall observations for station Z.
- List irrigated perimeters by delegation.
- What water-resource volumes exist for region Y?
- Which datasets relate to fisheries and aquaculture?

### Explicit exclusions
- No write operations.
- No image parsing. PDF text is read only through `read_pdf_resource`; a scanned PDF is refused.
- No real-time weather guarantee.

## 2. Base URLs and endpoints
### Verified base
- `https://catalog.agridata.tn/api/3/action/` — canonical.
- `https://catalog.agridata.tn/fr/api/3/action/` also 200; `/en/` returns a 404 CKAN error page.

### Do not use `www.agridata.tn`
`http://www.agridata.tn/api/3/action/` is **not an API**. That host is a marketing/CMS
front-end that returns **HTTP 200 with HTML for every path**, including nonexistent ones.
This is more dangerous than a 404, because a naive client sees success and non-JSON.

Also note the apex `https://agridata.tn` fails TLS — the certificate covers `www.` only.

### CKAN endpoints used
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `datastore_search`

`datastore_search_sql` is never called; see [MCP-01](./MCP-01-data-gov-tn.md) § 2.

### Higher-value endpoint usage
- Use `group_list` for theme discovery.
- Use `package_search` with org/theme filters for dataset discovery.
- Use `datastore_search` for climate rows (the station's `Date`, `nom_fr`, `unite`, `valeur` columns) and, for crop, water and cooperative tables, on the resources whose schema the finder tools read at call time.

## 3. Data model
### Shared types
Reuse `Package`, `Resource`, `Organization`, `Group`, and `DatastoreSearchResult`.

### Domain types as built
The first design asked for a wide `ClimateObservation` (temperature, humidity, precipitation and wind
columns) and for `CropProductionRecord` and `WaterResourceRecord`. What ships is one long-format row per
reading, because the stations share no measurement vocabulary (§ 0.1):

```rust
pub struct Observation {
    pub observed_at: String,
    pub measurement: String,
    pub unit: String,
    pub value: f64,
}
```

`Observations` wraps the rows with `station`, `matched`, `next_offset`, `measurements`,
`unparseable_values`, `unreadable_dates`, `oldest_observation_read` and `window_start_reached`
(`crates/tn-ckan-server/src/climate.rs`). The crop and water record types were not built; the
finder tools return tables and their columns (§ 0.1).

### Mapping rule
No `resources.toml` exists for this portal. Raw field names vary by resource, and the tools read each
schema from the portal at call time rather than pinning a map; the committed resource maps are the
openculture and transport ones (`crates/tn-ckan-server/resources/`). A mapping a tool cannot resolve is
reported in its caveat.

## 4. Query patterns
### One-time reconnaissance (done)
The survey of every queryable resource is recorded in `fixtures/ckan/agridata_datastore_schemas.json`
and `fixtures/ckan/agridata_domain_schemas.json`; it led to the design in § 0.1, not to a
`resources.toml`.

#### Verified (2026-08-01)
DataStore is live and returns readings timestamped the same day. Confirmed resources:

| Resource id | Content |
|---|---|
| `257e23dd-c58c-462b-ab52-d75a02c4980e` | DeltaT, °C |
| `858f385d-88dc-43c5-864f-de2774efb856` | Température, °c |
| `8db5d2d8-586a-4dd3-bedd-9690295b6fe3` | Solar radiation, W/m2 |

Climate tables use a uniform **long format**: `_id, Date, nom_ar, nom_fr, unite, valeur`,
with all values typed `text` — normalisation must parse numbers from strings rather than
relying on DataStore types.

Theme volumes: `q=production` 387, `q=eau` 104, `q=pluviometrie` 92, `q=barrage` 77,
`q=peche` 66, `q=climat` 17. Formats: XLSX 775, CSV 168, XLS 143, PDF 66, GeoJSON 11.

Organizations are 24 regional `crda-*` units plus national directorates (`dgacta`, `dgre`,
`dgf`, `dgeda`, `avfa`, fisheries, production). Groups include `donnees-climatiques`,
`pluviometrie`, `barrages`, `eau-potable`, `production-agricole`, `foret`.

**Caveat:** DataStore coverage is per-resource, not universal — e.g.
`station-climatique-sousse-chott-meriam-dgacta` has three CSVs all with
`datastore_active: false`. Always check before querying.

### Runtime query patterns
- Use generic CKAN tools for catalog discovery.
- Use specialized convenience tools for climate, crop, water and cooperative data.
- Catalogue metadata and DataStore rows are not cached; only the per-item schema and vocabulary reads of the fan-outs are, for 10 minutes (§ 0.1).

## 5. Tool definitions
### Generic tools
Same generic tools as MCP-01.

### Domain tools
- `getclimateobservations`
- `getcropproduction`
- `getwaterresources`
- `listagriculturalcooperatives`

### Behavioral guidance
- Climate rows are read live on every call.
- The climate tool converts a numeric text value to a number and counts the rest; the finder tools return tables and columns, not normalised rows (§ 0.1).

## 6. Security and rate limiting
- Public read-only source.
- No API key required.
- Rate limit: 5 req/s, burst 10, the conservative default; the portal was measured on 2026-08-15
  and left there (`crates/tn-http/src/rate.rs`).
- No metadata or row cache; the fan-out read cache is described in § 0.1.
- Restrict the outbound host to catalog.agridata.tn (resource hosts are the shared allowlist in
  `crates/tn-http/src/allowlist.rs`). `www.agridata.tn` and `agridata.tn` are denied by name: the
  first is a CMS that answers every path with HTTP 200 HTML.

## 7. Error handling
- A station or measurement that matches more than one candidate is an error that lists them.
- A table whose period or area column cannot be resolved is left out of the finder tools' answer, not guessed.
- Empty datasets are not errors.
- Upstream schema drift must be surfaced.

## 8. Rust crate architecture
### Suggested crate layout
> **This section is the M0 plan, not the tree.** None of the four CKAN portals got a crate
> of its own. They differ only by profile, so **one `tn-ckan-server` serves all four**;
> `resourcemap.rs` shipped as `resource_map.rs` and `domain.rs` as the per-subject modules
> `agri.rs` and `climate.rs`. `tools/*` was never a directory — the tools are `#[tool]`
> methods on one server type. The inventory that *is* current is
> [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
> `Cargo.toml`. Kept because the plan is part of the record.

- `tn-agridata-mcp`
- `tn-ckan-client`
- `resources.toml`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`

### Environment variables

**None of these exist.** `TNAGRIDATA_RPS`, `TNAGRIDATA_CACHE_TTL_SECS` and `TNAGRIDATA_RESOURCE_MAP_PATH` were asked for here and are not offered; the decision, per
variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)
— a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
*does* read are listed in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a
conformance guard fails the build if the code reads one that is not documented.

## 9. Testing plan
- Client tests with fixtures (`fixtures/ckan/agridata*`).
- Schema-survey tests over the recorded crop, water and climate corpora.
- Live integration tests behind the `live-tests` feature (the `agridata_survey` test among them).

## 10. Deployment notes
- Static binary.
- stdio by default.
- No database required.
- Cache and refresh behaviour: [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md).

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
