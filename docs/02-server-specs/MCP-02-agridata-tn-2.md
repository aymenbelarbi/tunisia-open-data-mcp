# MCP-02 — agridata.tn Agriculture, Water, Fisheries Open Data

`catalog.agridata.tn` is the Tunisian agriculture portal. It publishes datasets on crop
production, livestock, irrigation, climate stations, water resources, fisheries and
agricultural cooperatives, and `tn-agridata-mcp` reads it. This page tells a reviewer or
contributor what the portal holds, which endpoints the program calls, what its five domain
tools return, and the dated measurements behind each design choice.

| | |
|---|---|
| Portal | https://catalog.agridata.tn |
| Platform | CKAN 2.10.4 with DataStore and xloader |
| Program | `tn-agridata-mcp`, also one of the four portals of the bundled `tn-opendata-mcp` |
| Server code | `tn-ckan-server`, shared with MCP-01, MCP-04 and MCP-05 and differing from them only by profile; client `tn-ckan-client`, shared with MCP-01 |
| Tools | 16: MCP-01's eleven generic tools plus the five domain tools below ([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)) |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 1,167 datasets and 55 organizations (2026-12-21; 1,164 datasets on 2026-12-11; 1,132 datasets and 43+ organizations on 2026-08-01) |
| DataStore coverage | 284 of 455 sampled resources are DataStore-active, 62% (2026-08) |

![Two paths. A climate question goes to get_climate_observations, which searches the datasets named station-climatique, reads the rows of one station with datastore_search and returns observations with caveats. A crop or water question goes to a finder tool, which searches the portal for datasets on the subject, reads the schema of each DataStore resource through a shared cache, keeps the tables that have a period and an area column and returns their names, columns and row counts. query_tabular_dataset then reads the table you pick.](../assets/diagrams/agridata-reads.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [What the portal publishes](#what-the-portal-publishes)
- [Endpoints and hosts](#endpoints-and-hosts)
- [What the program returns](#what-the-program-returns)
- [What the portal holds, measured on 2026-08-01](#what-the-portal-holds-measured-on-2026-08-01)
- [Limits, security and errors](#limits-security-and-errors)
- [Code, configuration and tests](#code-configuration-and-tests)

## 0.1 Tools: what the spec asked for and what ships

Status of 2026-08-03, corrected through 2026-12-18. The program is built and merged. See
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1 for the mapping of the generic tool
names. The five domain tools are specific to this portal and none takes a `portal` argument.

| § 5 asked for | Shipped as | Notes |
|---|---|---|
| `getclimateobservations` | `list_climate_stations` + `get_climate_observations` | Split in two: the station identifiers are 60-character portal slugs no caller can guess, so listing them is a requirement, not a nicety |
| `getcropproduction` | `find_crop_production_data` | Returns which tables are queryable, with their real columns, rather than normalised records (see "Why crop and water return tables rather than records") |
| `getwaterresources` | `find_water_resource_data` | Same shape, same reasoning |
| `listagriculturalcooperatives` | `find_agricultural_cooperatives` | Built 2026-08-17, after a refusal that rested on a wrong count (see "Why the cooperatives tool ships") |

Measured here and nowhere else: 284 of 455 sampled resources are DataStore-active (62%), the
best row-query coverage in the family. Every value is typed as text upstream, the numbers
included.

### How the climate and table tools read the portal

The code is in `crates/tn-ckan-server/src/climate.rs` and `agri.rs`.

`get_climate_observations` reads one page of the newest 2,000 rows when `from` is absent.
With `from` it reads older pages by `offset` until one of three things happens: a row older
than `from` is read, the station has no more rows, or 5 pages (10,000 rows) are read. It
reports `oldest_observation_read` and `window_start_reached`. A window the ceiling did not
reach is flagged `false` with a `window_not_reached` caveat and is never presented as
complete (#188). The ceiling of 5 pages is provisional.

Values the portal stores as non-numeric text are excluded and counted in
`unparseable_values`. Rows whose `Date` is not a readable date are counted in
`unreadable_dates`. `unparseable_values` counts only rows inside the window, and its caveat
states the rows of the window as the denominator (#283). `from` and `to` are compared as
dates, not as text (#314).

The time zone of the station `Date` values is not established. No recorded fixture or portal
document states it, and the values carry no offset. Bounds are compared as the clock time
written. A trailing `Z` is accepted and not converted, and the answer carries a caveat. This
was chosen over refusing `Z` so that callers who pass it keep working. Reconsider if a live
check settles the zone (#283).

The station search is one request of 100 datasets. When the portal's reported total is
larger, both climate tools add a partial-coverage caveat, and a "station not found" error
says the index was cut (#283).

`list_climate_stations`, `find_crop_production_data`, `find_water_resource_data` and
`find_agricultural_cooperatives` read one DataStore resource per item. Those reads share a
cache (10 minutes fresh, no grace period) with single-flight, never more than 4 in flight,
and a 20-second budget. A call returns what answered and names each read that did not, with
its failure kind (#160). The 4 is provisional until the fan-out budget decision (#144).

The table finders return at most `limit` tables (1 to 25, 10 unasked) and page by `offset`
over resources. They stop reading schemas once `limit` tables are collected.

### Why the climate tools need no resource map

A survey of 183 queryable resources found 151 distinct schemas, more than openculture. But
the datasets named `station-climatique-*` all share exactly one schema,
`Date, nom_ar, nom_fr, unite, valeur`, with every column typed `text`. One schema means
stations resolve at call time from the name prefix, and a pinned map would be a file to
maintain for no benefit.

### One schema is not one vocabulary

One schema does not mean one set of measurement names, and the stations differ in the names.
Measured on 2026-08-03 across every station that answers:

| | |
|---|---|
| Distinct measurements | 27 |
| Per station | 2 to 13 |
| Stations a twelve-entry constant, taken from one station's first 500 rows, described correctly | 1 of 17 |
| Real measurements that constant refused | 15, including `Air pressure`, `Température`, `Rayonnement solaire` |

The stations are two firmware families with no shared measurement name: eight report
`Température`, five report `HC Air temperature`, and none report both. A fallback that folded
accents and mapped the French name onto the English one made a station whose entire output is
temperature return a successful result with zero rows.

So the vocabularies are read per station from its own rows, with
`datastore_search?fields=nom_fr,unite&distinct=true`. That request answers in 12 rows out of
30,768, so guessing never saved a read. An unrecognised name is passed through rather than
rejected: "no rows for that here" is a claim this code can make, and "the portal does not
record that" is not. This was #40, closed as completed.

Three names carry more than one unit upstream: `Température` and `Point de Rosée` appear as
both `°C` and `°c`, and `Pression atmosphérique` as both `hPa` and `mm/j`, which is a
rainfall unit and cannot be a pressure. Every unit a station reports for a name is returned,
so the contradiction is visible and nothing resolves it arbitrarily.

### Why crop and water return tables rather than records

§ 5 of the original spec asks for normalised `CropProductionRecord` and `WaterResourceRecord`.
The corpus those would be built from does not support that. Measured on 2026-08-03 across
every DataStore-active resource matching `production`, `eau`, `barrage` or `peche`:

| | |
|---|---|
| Resources | 360 |
| Distinct schemas | 309 |
| Largest cluster | 12 resources, 187 rows |

Nine in ten resources share a schema with nothing else. The crop and the unit are written
into column names (`Production lait bovin (tonne)`, `Amande_production_tonne`,
`lmsHt lmbdhwr@ mn lqmH lSlb`), several tables are pivots with years as columns, and some are
transliterated Arabic. A normalised record would need 309 mappings, most covering one
resource, and would silently drop whatever it failed to map.

So `find_crop_production_data` and `find_water_resource_data` return which tables are
queryable, with their real columns and row counts, for `query_tabular_dataset` to read. The
filter keeps a resource that is DataStore-active, non-empty and carries a resolvable period
and area column: 178 of the 360, a figure pinned by a test over the recorded fixture.

No resource map is pinned. The top fifteen resources cover barely half the rows, and keyword
classification is unreliable: `la-production-des-cereales` lands in "water" on a naive title
match, because its columns mention irrigation.

### Why the cooperatives tool ships

`listagriculturalcooperatives` ships as `find_agricultural_cooperatives`. It was first refused
on a number that came from a search on the wrong word. The refusal read: the portal holds one
cooperative dataset, Sociétés Coopératives de Services Agricoles, Gouvernorat de Jendouba,
covering one governorate of 24, and a nationally named tool over a single governorate is a
confident answer from one sample.

The premise was wrong. `cooperative` finds one dataset because the portal titles them
`mutuelle`: SMSA, Sociétés Mutuelles de Services Agricoles. Re-measured on 2026-08-17, the
subject is 14 datasets across 13 of 24 governorates, and 16 under the tool's four-term
union.

`decisions_live.rs` re-runs the counts that close decisions instead of quoting them. See #61
and [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) § MCP-02.

Coverage is regional rather than national, and the tool says so in a caveat on every result,
naming the producing organisation on each table. `GDA`, Groupements de Développement
Agricole, is excluded on purpose: it is a different legal form, and adding it takes the
subject from 16 datasets to 37, which is a different question.

### Evidence

- `fixtures/ckan/agridata_datastore_schemas.json`: the climate corpus.
- `fixtures/ckan/agridata_domain_schemas.json`: the crop and water corpus.

Regenerate both with `./scripts/survey-portal.sh agridata` or the `agridata_survey` live
test.

## What the portal publishes

The portal publishes datasets on crop production, livestock, irrigation, climate stations,
water resources, fisheries and agricultural cooperatives. The program exposes climate
observations, crop production by governorate and year, water-resource exploitation data,
cooperative and directory-like reference data, and the generic CKAN search and metadata tools.

Questions it is built to answer:

- What was olive production in governorate X in year Y?
- Give rainfall observations for station Z.
- List irrigated perimeters by delegation.
- What water-resource volumes exist for region Y?
- Which datasets relate to fisheries and aquaculture?

What it does not do:

- It performs no write operation.
- It does no image parsing. PDF text is read only through `read_pdf_resource`, and a scanned
  PDF is refused.
- It makes no real-time weather guarantee.

## Endpoints and hosts

The canonical base is `https://catalog.agridata.tn/api/3/action/`.
`https://catalog.agridata.tn/fr/api/3/action/` also answers 200, and `/en/` returns a 404 CKAN
error page.

Do not use `www.agridata.tn`. `http://www.agridata.tn/api/3/action/` is not an API. That host
is a marketing and CMS front end that returns HTTP 200 with HTML for every path, including
nonexistent ones. That is more dangerous than a 404, because a naive client sees a success
and a body that is not JSON. The apex `https://agridata.tn` fails TLS: its certificate covers
`www.` only.

The program calls these CKAN endpoints:

- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `datastore_search`

`datastore_search_sql` is never called; see [MCP-01](./MCP-01-data-gov-tn.md) § 2.

Theme discovery uses `group_list`. Dataset discovery uses `package_search` with organization
and theme filters. Climate rows come from `datastore_search` (the station's `Date`, `nom_fr`,
`unite` and `valeur` columns), and so do the crop, water and cooperative tables, on the
resources whose schema the finder tools read at call time.

## What the program returns

The shared types are `Package`, `Resource`, `Organization`, `Group` and `DatastoreSearchResult`.

A climate reading is one long-format row, because the stations share no measurement
vocabulary (see "One schema is not one vocabulary"):

```rust
pub struct Observation {
    pub observed_at: String,
    pub measurement: String,
    pub unit: String,
    pub value: f64,
}
```

`Observations` wraps the rows with `station`, `matched`, `next_offset`, `measurements`,
`unparseable_values`, `unreadable_dates`, `oldest_observation_read` and
`window_start_reached` (`crates/tn-ckan-server/src/climate.rs`). A wide `ClimateObservation`
(temperature, humidity, precipitation and wind columns) was specified and is not what ships.
`CropProductionRecord` and `WaterResourceRecord` were specified and do not exist: the finder
tools return tables and their columns.

No `resources.toml` exists for this portal. Raw field names vary by resource, and the tools
read each schema from the portal at call time rather than pinning a map. The committed
resource maps are the openculture and transport ones (`crates/tn-ckan-server/resources/`). A
mapping a tool cannot resolve is reported in its caveat.

The climate tool converts a numeric text value to a number and counts the rest. Climate rows
are read live on every call. Catalogue metadata and DataStore rows are not cached; only the
per-item schema and vocabulary reads of the fan-outs are, for 10 minutes.

## What the portal holds, measured on 2026-08-01

The survey of every queryable resource is recorded in
`fixtures/ckan/agridata_datastore_schemas.json` and `fixtures/ckan/agridata_domain_schemas.json`.
It led to the design above, not to a `resources.toml`.

DataStore is live and returns readings timestamped the same day. Three resources were
confirmed:

| Resource id | Content |
|---|---|
| `257e23dd-c58c-462b-ab52-d75a02c4980e` | DeltaT, °C |
| `858f385d-88dc-43c5-864f-de2774efb856` | Température, °c |
| `8db5d2d8-586a-4dd3-bedd-9690295b6fe3` | Solar radiation, W/m2 |

Climate tables use a uniform long format: `_id, Date, nom_ar, nom_fr, unite, valeur`, with
all values typed `text`. Normalisation parses numbers from strings and does not rely on
DataStore types.

Theme volumes: `q=production` 387, `q=eau` 104, `q=pluviometrie` 92, `q=barrage` 77,
`q=peche` 66, `q=climat` 17. Formats: XLSX 775, CSV 168, XLS 143, PDF 66, GeoJSON 11.

Organizations are 24 regional `crda-*` units plus national directorates (`dgacta`, `dgre`,
`dgf`, `dgeda`, `avfa`, fisheries, production). Groups include `donnees-climatiques`,
`pluviometrie`, `barrages`, `eau-potable`, `production-agricole` and `foret`.

DataStore coverage is per resource, not universal. For example
`station-climatique-sousse-chott-meriam-dgacta` has three CSVs, all with
`datastore_active: false`. Check before querying.

## Limits, security and errors

The source is public and read-only, and needs no API key.

- Rate limit: 5 req/s, burst 10, the conservative default. The portal was measured on
  2026-08-15 and left there (`crates/tn-http/src/rate.rs`).
- No metadata or row cache. The fan-out read cache is described under 0.1.
- The outbound host is restricted to `catalog.agridata.tn`. Resource hosts are the shared
  allowlist in `crates/tn-http/src/allowlist.rs`. `www.agridata.tn` and `agridata.tn` are
  denied by name, because the first is a CMS that answers every path with HTTP 200 HTML.

Errors:

- A station or measurement that matches more than one candidate is an error that lists them.
- A table whose period or area column cannot be resolved is left out of the finder tools'
  answer, not guessed.
- An empty dataset is not an error.
- Upstream schema drift must be surfaced.

## Code, configuration and tests

One `tn-ckan-server` serves all four CKAN portals; none of them has a crate of its own. The
resource-map code is `resource_map.rs`, and the per-subject modules are `agri.rs` and
`climate.rs`. The tools are `#[tool]` methods on one server type. The current crate inventory
is [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
`Cargo.toml`.

No environment variable is offered for this portal. `TNAGRIDATA_RPS`,
`TNAGRIDATA_CACHE_TTL_SECS` and `TNAGRIDATA_RESOURCE_MAP_PATH` were asked for in the original
spec and do not exist. The decision, per variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer):
a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
does read are listed in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a conformance guard
fails the build if the code reads one that is not documented.

Tests:

- Client tests with fixtures (`fixtures/ckan/agridata*`).
- Schema-survey tests over the recorded crop, water and climate corpora.
- Live integration tests behind the `live-tests` feature, among them `agridata_survey`.

The program is a static binary, speaks stdio by default and needs no database. Cache and
refresh behaviour is in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md).

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
