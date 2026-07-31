# MCP-01 — data.gov.tn National Open Data Portal

## 0. Document control
- **MCP name:** tn-datagovtn-mcp
- **Tier:** 1
- **Source portal:** https://catalog.data.gov.tn
- **Underlying platform:** CKAN v3 with DataStore extension
- **Target language:** Rust
- **Spec status:** Ready for implementation
- **Dependency model:** Base CKAN adapter crate reused by other CKAN-backed MCPs.

## 1. Domain and use cases
The national data portal is the central Tunisian open-data catalog. It aggregates datasets from ministries and public agencies and provides discovery, metadata, and tabular row query capabilities.

### What this MCP should expose
- Search datasets by free text, organization, theme, or format.
- Retrieve dataset metadata and attached resources.
- Retrieve schema information for DataStore-enabled resources.
- Query rows from DataStore-enabled resources.
- List organizations and themes.
- Fetch download links for non-DataStore resources.

### Primary user questions
- What datasets exist on topic X?
- What tables and files belong to dataset Y?
- What columns does resource Z contain?
- Show rows from table Z where governorate = Tunis.
- Give me the raw download URL for a file resource.

### Explicit exclusions
- No write operations.
- No file parsing.
- No hidden mutation.
- No proxying arbitrary external URLs.

## 2. Base URLs and endpoints
### Confirmed base URL
- `https://catalog.data.gov.tn/fr/api/3/action/`

### CKAN Action API endpoints used
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `tag_list`
- `datastore_search`
- `datastore_search_sql`

### Excluded endpoints
- `datastore_create`
- `datastore_upsert`
- `datastore_delete`
- `package_create`
- `package_update`
- `package_delete`
- `resource_create`
- any authenticated write operation

### Endpoint notes
- Use `package_search` for listing and faceted discovery.
- Use `package_show` for full dataset metadata.
- Use `resource_show` for resource-level metadata.
- Use `datastore_search` for safe table queries.
- Use `datastore_search_sql` only with strict SQL guardrails.

## 3. Data model
### Shared CKAN types
- Package
- Resource
- Organization
- Group
- Tag
- DatastoreSearchResult
- DatastoreField

### Normalized Rust types
```rust
pub struct CkanResponse<T> {
    pub help: Option<String>,
    pub success: bool,
    pub result: T,
    pub error: Option<CkanError>,
}

pub struct PackageSearchResult { pub count: u64, pub results: Vec<Package>, }
pub struct Package { pub id: String, pub name: String, pub title: String, /* ... */ }
pub struct Resource { pub id: String, pub format: Option<String>, pub url: String, /* ... */ }
```

### Field normalization rule
This MCP must preserve raw CKAN fields in generic responses and expose normalized higher-level structs only where the schema is stable and known.

## 4. Query patterns
### Catalog enumeration
Use paginated `package_search` with `rows` and `start` until all datasets are collected.

### Catalog filtering
Use `q` for free text and `fq` for organization/theme/format facets.

### DataStore access
- Use `datastore_search` for safe row retrieval.
- Use `datastore_search_sql` only when the query can be validated as a single read-only SELECT.

### SQL guardrail policy
- Allow only SELECT queries.
- Enforce a LIMIT if missing.
- Reject dangerous keywords.
- Never interpolate raw user text unescaped.

## 5. Tool definitions
### Generic tools
- `searchdatasets`
- `getdatasetdetails`
- `getresourceschema`
- `queryresourcerows`
- `listorganizations`
- `listthemes`
- `getdownloadlink`

### Recommended tool contracts
Each tool must expose JSON Schema input/output definitions, stable names, and deterministic result ordering.

## 6. Security and rate limiting
- Public read-only source.
- No API key required for reads.
- Default rate limit: 5 req/s, burst 10.
- Backoff on 429/5xx.
- Cache metadata longer than table rows.
- Restrict outbound host to catalog.data.gov.tn.
- Log sanitized SQL calls.

## 7. Error handling
- CKAN `success=false` becomes a structured MCP error.
- Empty result set is not an error.
- Non-queryable resource should instruct user to use download link.
- Bad SQL or malformed filters should be rejected before network call.

## 8. Rust crate architecture
### Suggested crate layout
- `tn-datagovtn-mcp`
- `tn-ckan-client`
- `tn-mcp-common`
- `sqlguard`
- `cache`
- `client`
- `tools/*`

### Environment variables
- `TNDATAGOVTN_BASE_URL`
- `TNDATAGOVTN_RPS`
- `TNDATAGOVTN_CACHE_TTL_SECS`
- `TNDATAGOVTN_LOG_LEVEL`

## 9. Testing plan
- Unit tests for client serialization and schema models.
- Fixture tests for known CKAN envelopes.
- SQL guard negative tests.
- Mocked HTTP tests.
- Live integration tests behind a feature flag.

## 10. Deployment notes
- Ship as a static binary.
- Default to stdio.
- No external database.
- Example Claude Desktop config should be documented in the README.
