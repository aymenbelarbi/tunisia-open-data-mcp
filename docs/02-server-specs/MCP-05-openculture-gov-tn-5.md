# MCP-05 — openculture.gov.tn Culture Open Data

## 0. Document control
- **MCP name:** tn-openculture-mcp
- **Tier:** 2
- **Source portal:** http://www.openculture.gov.tn
- **Underlying platform:** CKAN with legacy `apiaction` prefix
- **Target language:** Rust
- **Dependency model:** Reuses `tn-ckan-client`, but with configurable prefix support.

## 1. Domain and use cases
This portal publishes cultural institutions, events, heritage, and statistics.

### What this MCP should expose
- Search cultural institutions.
- Search cultural events.
- Generic CKAN discovery.
- Row queries on read-only DataStore resources.

### Primary user questions
- Which museums, theaters, or libraries exist in governorate X?
- What cultural events are happening in city Y?
- What heritage-site details are available?
- What datasets does the ministry publish?

### Explicit exclusions
- No ticketing or booking.
- No media proxying.
- No write operations.

## 2. Base URLs and endpoints
### Verified base URL
- `http://www.openculture.gov.tn/apiaction/`

### Required client behavior
The CKAN client must support a configurable action-path prefix because this portal does not use the same prefix as the CKAN portals above.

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

### Denylisted endpoints
- `datastore_create`
- `datastore_upsert`
- any write/delete operation

## 3. Data model
### Shared types
Use CKAN generic structs.

### Normalized domain types
- `CulturalInstitution`
- `CulturalEvent`
- `CulturalInstitutionType`

### Mapping rule
The actual DataStore columns must be confirmed from live schema discovery before the normalization layer is finalized.

## 4. Query patterns
### Mandatory reconnaissance
1. Confirm the action prefix.
2. Enumerate datasets.
3. Inspect schemas for institution and event datasets.
4. Populate `resources.toml`.

## 5. Tool definitions
- `findculturalinstitutions`
- `findculturalevents`
- plus the generic CKAN discovery tools

## 6. Security and rate limiting
- Public read-only source.
- No API key for reads.
- Default rate limit: 5 req/s, burst 10.
- Restrict outbound host to www.openculture.gov.tn.
- Reject any request that attempts to hit write paths.

## 7. Error handling
- Wrong prefix should fail fast with a clear diagnostic.
- Unmapped filters should degrade gracefully.
- Missing schema fields should be reported clearly.

## 8. Rust crate architecture
- `tn-openculture-mcp`
- configurable `CkanClientConfig`
- `resources.toml`
- `resourcemap.rs`
- `domain.rs`
- `tools/*`

### Environment variables
- `TN_OPENCULTURE_BASE_HOST`
- `TN_OPENCULTURE_ACTION_PATH_PREFIX`
- `TN_OPENCULTURE_RPS`
- `TN_OPENCULTURE_CACHE_TTL_SECS`

## 9. Testing plan
- Prefix smoke test.
- Denylist tests.
- CKAN contract tests with the correct prefix.
- Live integration tests behind a flag.

## 10. Deployment notes
- Static binary.
- stdio default.
- Prefix validation at startup.
