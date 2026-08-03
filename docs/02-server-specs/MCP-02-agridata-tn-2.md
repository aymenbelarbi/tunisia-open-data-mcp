# MCP-02 — agridata.tn Agriculture, Water, Fisheries Open Data

## 0. Document control
- **MCP name:** tn-agridata-mcp
- **Tier:** 1
- **Source portal:** https://catalog.agridata.tn
- **Underlying platform:** CKAN 2.10.4 with DataStore and xloader
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 1,132 datasets, 43+ organizations, 62% of resources DataStore-active
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client` from MCP-01.


## 0.1 Implementation status — 2026-08-03

Built and merged, as `tn-agridata-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. This portal shares `tn-ckan-server` with MCP-01, MCP-04 and MCP-05 and
differs only by profile, so its tool surface is identical to MCP-01's — see
[`MCP-01-data-gov-tn.md`](./MCP-01-data-gov-tn.md) § 0.1 for the name mapping.

Measured here and nowhere else: **284 of 455 sampled resources are DataStore-active
(62%)**, by far the best row-query coverage in the family, and every value is typed as
text upstream — including the numbers.

**Two domain tools ship**, both agridata-only, and neither takes a `portal` argument:

| Issue #28 asked for | Shipped as | Notes |
|---|---|---|
| `getclimateobservations` | `list_climate_stations` + `get_climate_observations` | Split in two: the station identifiers are 60-character portal slugs no caller can guess, so listing them is a requirement, not a nicety |
| `getcropproduction` | *not built* | See below |
| `getwaterresources` | *not built* | See below |

**Why the climate tools need no resource map.** A survey of 183 queryable resources found
**151 distinct schemas** — worse than openculture. But the 28 datasets named
`station-climatique-*` all share exactly one: `Date, nom_ar, nom_fr, unite, valeur`, every
column typed `text`. One schema means stations resolve at call time from the name prefix.
25 stations, 156,156 observations, 12 measurements each with a consistent unit.

**Why crop and water do not.** They are inside those other 151 schemas — water tables
alone appear under at least three mutually incompatible column sets, and one resource is
keyed in mojibake'd Arabic. That is an openculture-sized pinning job, not a tool, and it
stays open on #28 with the number attached.

Evidence: `fixtures/ckan/agridata_datastore_schemas.json`, regenerable with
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
- No PDF or image parsing.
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

### Higher-value endpoint usage
- Use `group_list` for theme discovery.
- Use `package_search` with org/theme filters for dataset discovery.
- Use `datastore_search` against mapped resources for climate and production data.

## 3. Data model
### Shared types
Reuse `Package`, `Resource`, `Organization`, `Group`, and `DatastoreSearchResult`.

### Normalized domain types
```rust
pub struct ClimateObservation {
    pub station_name: String,
    pub governorate: Option<String>,
    pub timestamp: String,
    pub temperature_c: Option<f64>,
    pub humidity_pct: Option<f64>,
    pub precipitation_mm: Option<f64>,
    pub wind_speed: Option<f64>,
}
```

Also define:
- `CropProductionRecord`
- `WaterResourceRecord`

### Mapping rule
Raw field names vary by resource, so a `resources.toml` mapping file must be maintained and validated at startup.

## 4. Query patterns
### One-time reconnaissance
- Enumerate resource IDs for climate, crops, and water.
- Confirm raw columns with `getresourceschema`.
- Populate `resources.toml`.

#### Already verified (2026-08-01)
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
- Use specialized convenience tools for climate, crop, and water data.
- Cache metadata longer than rapidly changing climate observations.

## 5. Tool definitions
### Generic tools
Same generic tools as MCP-01.

### Domain tools
- `getclimateobservations`
- `getcropproduction`
- `getwaterresources`
- `listagriculturalcooperatives`

### Behavioral guidance
- Climate tools may use shorter TTLs.
- Higher-level tools should normalize raw DataStore rows into stable domain structs.

## 6. Security and rate limiting
- Public read-only source.
- No API key required.
- Default rate limit: 5 req/s, burst 10.
- Cache metadata 1 hour.
- Cache some row results briefly.
- Restrict the outbound host to catalog.agridata.tn. Do **not** allowlist www.agridata.tn:
  it is a CMS that answers every path with HTTP 200 HTML.

## 7. Error handling
- Missing mapped resource ID should fail clearly.
- Column-mapping mismatch should degrade gracefully and flag normalized=false.
- Empty datasets are not errors.
- Upstream schema drift must be surfaced.

## 8. Rust crate architecture
### Suggested crate layout
- `tn-agridata-mcp`
- `tn-ckan-client`
- `resources.toml`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`

### Environment variables
- `TNAGRIDATA_RPS`
- `TNAGRIDATA_CACHE_TTL_SECS`
- `TNAGRIDATA_RESOURCE_MAP_PATH`

## 9. Testing plan
- Client tests with fixtures.
- Resource-map tests.
- Normalization tests.
- Live integration tests behind a feature flag.

## 10. Deployment notes
- Static binary.
- stdio by default.
- No database required.
- Document cache refresh and map update commands.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
