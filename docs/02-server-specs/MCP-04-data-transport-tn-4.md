# MCP-04 — data.transport.tn Transport and Logistics Open Data

## 0. Document control
- **MCP name:** tn-transport-mcp
- **Tier:** 2
- **Source portal:** http://data.transport.tn
- **Underlying platform:** CKAN family
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client`.

## 1. Domain and use cases
This portal publishes transport reference data such as stops, collective taxi lines, and transport infrastructure.

### What this MCP should expose
- Nearest stop lookup.
- Area-based stop listing.
- Taxi line search.
- Generic CKAN discovery and metadata.

### Primary user questions
- What is the nearest stop to coordinates X,Y?
- What type of stop is this?
- Which taxi lines depart from governorate A?
- What is the origin/destination for line L?
- What datasets does the ministry publish?

### Explicit exclusions
- No live vehicle tracking.
- No route planning engine.
- No write operations.

## 2. Base URLs and endpoints
### Confirmed base URL
- `http://data.transport.tn/api/3/action/`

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

### Reconnaissance note
Confirm the exact dataset and column names before finalizing the normalization layer.

## 3. Data model
### Shared types
Reuse the generic CKAN structures.

### Normalized domain types
- `TransportStop`
- `CollectiveTaxiLine`
- `StopType`

### Spatial handling
Build a local nearest-neighbor index over the stop dataset rather than relying on portal-side geospatial queries.

## 4. Query patterns
### Nearest-stop lookup
1. Fetch and cache the stop dataset.
2. Build or refresh the local spatial index.
3. Answer nearest-stop queries from the index.

### Taxi line lookup
Use filters and fuzzy matching for origin/destination text.

## 5. Tool definitions
- `findneareststops`
- `liststopsbyarea`
- `findtaxilines`
- plus the generic CKAN discovery tools

## 6. Security and rate limiting
- Public read-only source.
- Default rate limit: 5 req/s, burst 10.
- Cache metadata 1 hour.
- Cache the stop index for longer, because stops change slowly.
- Restrict outbound host to data.transport.tn.

## 7. Error handling
- Invalid latitude/longitude should fail validation.
- Partial stop index should not be served as complete.
- Use stale complete cache if refresh is in progress.

## 8. Rust crate architecture
- `tn-transport-mcp`
- `spatialindex.rs`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`
- shared `tn-ckan-client`

### Environment variables
- `TN_TRANSPORT_RPS`
- `TN_TRANSPORT_CACHE_TTL_SECS`
- `TN_TRANSPORT_STOP_INDEX_TTL_SECS`

## 9. Testing plan
- Spatial correctness tests.
- Bounding box validation tests.
- Fuzzy matching tests.
- Live portal smoke tests.

## 10. Deployment notes
- Static binary.
- stdio default.
- Pre-flight CKAN validation on startup.
