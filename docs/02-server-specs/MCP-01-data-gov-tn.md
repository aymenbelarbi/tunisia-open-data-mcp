# MCP-01 — data.gov.tn National Open Data Portal

## 0. Document control
- **MCP name:** tn-datagovtn-mcp
- **Tier:** 1
- **Source portal:** https://catalog.data.gov.tn
- **Underlying platform:** CKAN 2.9.7 with DataStore extension (verified via `status_show`; the `3` in `/api/3/` is the API version, not the software version)
- **Target language:** Rust
- **Spec status:** Built. `tn-datagovtn-mcp` ships since v1.0.0; § 0.1 names the tools it serves.
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 2,946 datasets, 220 organizations (2026-12-11; 2,897 on 2026-08-17)
- **Dependency model:** Base CKAN adapter crate reused by other CKAN-backed MCPs.


## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged, as `tn-datagovtn-mcp` and as one of the four portals in the bundled
`tn-opendata-mcp`. The spec's § 5 names are the design intent; these are what `tools/list`
returns. `tn-datagovtn-mcp` serves eleven tools: the rows above that are built, and those in the second table below; the golden list is
[`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt).

| Spec name | Implemented as | Notes |
|---|---|---|
| `searchdatasets` | `search_tunisian_open_data` | Free text over French and Arabic, plus portal, organization, theme, tags, format, spatial and temporal filters; a search that finds nothing names the other language to try |
| `getdatasetdetails` | `get_dataset_metadata` | Each resource carries an `access` sentence naming the tool to use next |
| `getresourceschema` | `get_resource_schema` | Reports "no schema" as a normal outcome, not an error; carries the portal's own column `label` and `notes` when it supplies them |
| `queryresourcerows` | `query_tabular_dataset` | DataStore; reaches 3.7% of resources |
| `readtabularresource` | `read_tabular_resource` | XLSX/XLS/CSV; reaches most of the rest; says when it guessed a separator or character set, cut cells, or found a number or date it cannot read one way |
| `listthemes` | `list_themes` | Backed by `group_list`, never `national_theme` |
| — | `list_portals` | Not in the spec. Added because a model needs to know which portals answered before it chooses one. |
| `listorganizations` | `list_organizations` | Refused once on the grounds that search covered it; it does not — search matches dataset text, not publisher, and there was no way to learn a slug. Measured: 220 bodies nationally, 55 on agriculture. Built 2026-08-15; this row said *not built* until 2026-08-16 |
| `getdownloadlink` | *not built* | The URL is already on every resource in `get_dataset_metadata`; a tool returning one field of another tool's output is a round trip for nothing |

Tools the spec did not name, served by `tn-datagovtn-mcp` as well:

| Tool | What it does |
|---|---|
| `read_pdf_resource` | Text of a PDF resource, ten pages unasked, page by page; a scanned PDF is refused with the reason |
| `search` | One-argument search for clients that can call only `search` and `fetch`; a failed or timed-out portal is named in `source_status` and `caveats`, and an answer from no portal is a retryable error |
| `fetch` | Reads one document by an `id` from `search`: a dataset, or a resource as rows or PDF pages |

Renaming to `snake_case` was deliberate and applies family-wide: the conformance suite
asserts it, so the catalogue reads as one surface rather than three.

## 1. Domain and use cases

![The assistant starts with list_portals when it does not know where to look, then finds a dataset with search_tunisian_open_data and reads its description with get_dataset_metadata. If the portal keeps the rows in its database, query_tabular_dataset filters them there. Usually it does not, and the resource is a file: read_tabular_resource downloads and reads a spreadsheet or CSV file, and read_pdf_resource reads a PDF that has a text layer. Every result carries the data, its source, the terms the source states and the caveats.](../assets/diagrams/tool-sequence.svg)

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
- No file parsing outside `tn-tabular`, under the host allowlist, size caps and format allowlist named in § 4.
- No hidden mutation.
- No proxying arbitrary external URLs.

## 2. Base URLs and endpoints
### Verified base URL
- `https://catalog.data.gov.tn/api/3/action/` — canonical.
- `https://catalog.data.gov.tn/fr/api/3/action/` also returns 200 but the locale prefix is unnecessary.
- `https://catalog.data.gov.tn/en/api/3/action/` returns **404** — only the `fr` and `ar` locales exist.

### TLS: broken certificate chain (portal defect)
This portal serves a certificate chain that does not validate against any standard trust
store. The leaf `CN=*.data.gov.tn` is issued by `Sectigo Public Server Authentication CA
DV R36`, but the server presents the unrelated legacy `Sectigo RSA Domain Validation
Secure Server CA` as its intermediate.

Browsers succeed only because they follow the leaf's Authority Information Access
extension. **rustls does not implement AIA fetching**, so the Rust client must pin the
correct intermediate (obtainable from
`http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt`, valid to 2036) as an
extra trust anchor.

**Certificate verification must never be disabled.** See
`docs/07-reference/RECON-2026-08.md` §2.2 for evidence and the verified workaround.

### CKAN Action API endpoints used
- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `status_show` (capability detection)
- `datastore_search`

### Catalog export (DCAT)
`dcat_json_interface` is installed. These return 200 and provide standards-compliant DCAT
metadata. **They are paginated at 100 datasets per page** (`?page=N`, 1-based), so a full
catalog sync is still ~29 requests — the same as `package_search`. Use DCAT for
interoperability, not to reduce request count:
- `/catalog.jsonld` (612 KB), `/catalog.xml`, `/catalog.ttl`, `/dcat.json` (194 KB)
- `/api/3/action/dcat_datasets_list`

`/catalog.json` returns 500 — do not use it.

### Excluded endpoints
- Every CKAN write action, and any authenticated write operation. The enumerated list is
  `FORBIDDEN` in [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs),
  which is executable; this section listed seven of the nine and the two it omitted are
  both supported by this portal.
- `datastore_search_sql` — refused by design, not excluded for being broken. See
  [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md).

### Endpoint notes
- Use `package_search` for listing and faceted discovery.
- Use `package_show` for full dataset metadata.
- Use `resource_show` for resource-level metadata.
- Use `datastore_search` for safe table queries.

### `datastore_search_sql` is refused — do not implement
Arbitrary SQL composed by a model is an injection surface, and this family opens none.
Row access is via `datastore_search` filters only.

**Corrected 2026-08-17.** This section used to say the endpoint was *unusable*: live
probing on 2026-08-01 returned HTTP 500 with a 39 KB HTML error page rather than a JSON
error. Re-tested 2026-08-17, `?sql=SELECT 1` answers **HTTP 200 with `"success": true`**
and a real result set, three times running. The decision does not change — it never
rested on the endpoint being broken — but the reason recorded here did, and a refusal
justified by a defect that has since been fixed is a refusal someone reverses.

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

### Non-vanilla fields (ckanext-scheming)
Packages on this portal carry fields beyond the CKAN base schema. The following are
verified present and are an asset — they enable real spatial and temporal filtering:

```
spatial_geoLevel  spatial_geoName  spatial_locationType  spatial_locationValue
temporal_startDate  temporal_endDate  temporal_frequency  rating  ratings_count  reuses_list
```

Arabic content lives in **flat sibling fields**, not language dicts: `title_ar`,
`notes_ar`, `tag_string_ar`, `tag_string_fr`. Although `ckanext-fluent` is installed,
`title` and `notes` are plain strings and `*_translated` are null across all sampled
packages — parse them as strings.

The portal fills `title_ar` and `notes_ar` with French text on harvested records (the
recorded record of 2026-12-11 holds the French title and notes in both). The server returns
the text as published and labels it: `title_ar_script` and `notes_ar_script` give the script
of the letters (`arabic`, `latin`, `mixed` or `other`), and a result whose field has no Arabic
letter carries a caveat saying so. `fetch` prints the second title and the second description
only when they differ from the first.

**`national_theme` must not be used as a facet.** Its values are raw UUIDs plus literal
test data: `ntheme_test` appears on 151 datasets, alongside `AAAAX-BBBBX-00015` and
comma-joined multi-values. Use `group_list` for theme navigation, which returns clean
slugs.

### Field normalization rule
This MCP must preserve raw CKAN fields in generic responses and expose normalized higher-level structs only where the schema is stable and known.

## 4. Query patterns
### Catalog enumeration
Use paginated `package_search` with `rows` and `start` until all datasets are collected.

### Catalog filtering
Use `q` for free text and `fq` for organization/theme/format facets.

### DataStore access
- Use `datastore_search` for row retrieval.
- **Coverage is sparse: 192 of 5,157 resources (3.7%) are `datastore_active`** — every resource on the portal, enumerated 2026-08-17, not a sample.
  Tools must check per resource and degrade to a download link when a resource is not
  queryable — this is the common path, not an edge case.

### Reading file resources
Because the catalog is dominated by files (XLSX 1,212 · CSV 1,203 · XLS 492 · PDF 419 ·
GeoJSON 62), a DataStore-only design reaches under a tenth of the datasets. Row access to
the remainder goes through the shared `tabular` crate, which downloads and parses the
resource under a host allowlist, size caps and a format allowlist.

## 5. Tool definitions
### Generic tools
- `searchdatasets` — free text plus organization, group, format, spatial and temporal filters
- `getdatasetdetails`
- `getresourceschema`
- `queryresourcerows` — DataStore; reaches 3.7% of resources
- `readtabularresource` — downloads and parses XLSX/XLS/CSV; reaches the rest
- `listorganizations` (220 organizations)
- `listthemes` — backed by `group_list`, **never** `national_theme`
- `getdownloadlink`

### Recommended tool contracts
Each tool must expose JSON Schema input/output definitions, stable names, and deterministic result ordering.

## 6. Security and rate limiting
- Public read-only source.
- No API key required for reads.
- Rate limit: 10 req/s, burst 20 for `catalog.data.gov.tn`, which was measured on 2026-08-06; 5 req/s, burst 10 for a host that was not measured (`RateProfile::for_host` in `crates/tn-http/src/rate.rs`).
- Backoff on 429/5xx.
- Catalogue metadata and DataStore rows are not cached: every discovery call and row query goes to the portal. Parsed files and downloaded PDFs are held for 24 hours (see [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4).
- Restrict outbound hosts to the compiled allowlist in `crates/tn-http/src/allowlist.rs`:
  the nine portal API hosts (`catalog.data.gov.tn` among them) plus the resource hosts the
  national catalog harvests (`data.transport.tn`, `s3-data.transport.tn` and three municipal
  or ministry hosts), since resource download URLs legitimately point at other portals.
  Anything outside the list is refused. `openbaladiati.tn` and `app.openbaladiati.tn` were
  taken off the list in #209: one now serves an unrelated blog and the other does not resolve.
- Pin the correct Sectigo intermediate; never disable certificate verification.

## 7. Error handling
- CKAN `success=false` becomes a structured MCP error.
- Empty result set is not an error.
- Non-queryable resource should return a structured result naming the download link and
  the `readtabularresource` tool — not an error. This is the majority case.
- Malformed filters should be rejected before the network call.

## 8. Rust crate architecture
> **This section is the M0 plan, not the tree.** `tn-datagovtn-mcp`, `tn-ckan-client`,
> `tn-mcp-common` and `tn-http` all exist. `tabular` and `cache` shipped as `tn-tabular` and
> `tn-cache`; `client` and `tools/*` were never crates — the tools are `#[tool]` methods on
> one server type in `crates/tn-ckan-server/src/server.rs`. The inventory that *is* current is
> [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
> `Cargo.toml`. Kept because the plan is part of the record.

### Suggested crate layout
- `tn-datagovtn-mcp`
- `tn-ckan-client`
- `tn-mcp-common`
- `tn-http` (owns the pinned TLS intermediate, retry/backoff, rate limiting)
- `tabular` (XLSX/CSV reading for the ~96% of resources not in DataStore)
- `cache`
- `client`
- `tools/*`

There is no `sqlguard` crate: `datastore_search_sql` is never called, so there is no SQL
surface to guard. (Not because it is broken — see § 2. It works.)


### Environment variables

**None of these exist.** `TNDATAGOVTN_BASE_URL`, `TNDATAGOVTN_RPS`, `TNDATAGOVTN_CACHE_TTL_SECS` and
`TNDATAGOVTN_LOG_LEVEL` were asked for here and are not offered; the decision, per
variable, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer)
— a portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The variables this family
*does* read are listed in [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment), and a
conformance guard fails the build if the code reads one that is not documented.

## 9. Testing plan
- Unit tests for client serialization and schema models.
- Fixture tests for known CKAN envelopes.
- A conformance test that fails if any code names `datastore_search_sql` or a CKAN write action (`tests/conformance/tests/read_only.rs`).
- Mocked HTTP tests.
- Live integration tests behind the `live-tests` feature, which no default command enables.

## 10. Deployment notes
- Ship as a static binary.
- Default to stdio.
- No external database.
- Example client configurations are in the README.
