# MCP-02 — agridata.tn Agriculture, Water, Fisheries Open Data

## 0. Document control
- **MCP name:** tn-agridata-mcp
- **Tier:** 1
- **Source portal:** https://agridata.tn and https://catalog.agridata.tn
- **Underlying platform:** CKAN v3 with DataStore extension
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client` from MCP-01.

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
### Confirmed bases
- `http://www.agridata.tn/api/3/action/`
- `https://catalog.agridata.tn/fr/api/3/action/`

### CKAN endpoints used
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `datastore_search`
- `datastore_search_sql`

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
- Restrict outbound hosts to agridata.tn and catalog.agridata.tn.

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
