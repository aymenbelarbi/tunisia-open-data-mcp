# MCP-01 — data.gov.tn National Open Data Portal

`catalog.data.gov.tn` is the national open-data catalogue of Tunisia. It aggregates datasets
from ministries and public agencies and offers discovery, metadata and row queries over
tables, and `tn-datagovtn-mcp` reads it. This page tells a reviewer or contributor which
endpoints the program calls, which tools it serves, how those tools map to the names the
original spec asked for, and the dated measurements behind each design choice.

| | |
|---|---|
| Portal | https://catalog.data.gov.tn |
| Platform | CKAN 2.9.7 with the DataStore extension, verified with `status_show`. The `3` in `/api/3/` is the API version, not the software version |
| Program | `tn-datagovtn-mcp`, tier 1, written in Rust; also one of the four portals of the bundled `tn-opendata-mcp` |
| Status | Built. `tn-datagovtn-mcp` ships since v0.7.0; § 0.1 names the tools it serves |
| Server code | `tn-ckan-server` for the tools and `tn-ckan-client` for the API. These are the base CKAN crates that the other CKAN-backed programs reuse |
| Tools | Eleven, named in § 0.1 ([`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt)) |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 2,953 datasets and 220 organizations (2026-12-21; 2,946 datasets on 2026-12-11 and 2,897 on 2026-08-17) |
| DataStore coverage | 215 of 5,241 resources are `datastore_active`, 4.1%. The count covers every resource on the portal, enumerated 2026-12-21 |

![The assistant starts with list_portals when it does not know where to look, then finds a dataset with search_tunisian_open_data and reads its description with get_dataset_metadata. If the portal keeps the rows in its database, query_tabular_dataset filters them there. Usually it does not, and the resource is a file: read_tabular_resource downloads and reads a spreadsheet or CSV file, and read_pdf_resource reads a PDF that has a text layer. Every result carries the data, its source, the terms the source states and the caveats.](../assets/diagrams/tool-sequence.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [1. Who asks what](#1-who-asks-what)
- [2. The portal and its endpoints](#2-the-portal-and-its-endpoints)
- [3. Data model](#3-data-model)
- [4. How data is found and read](#4-how-data-is-found-and-read)
- [5. The tools the spec asked for](#5-the-tools-the-spec-asked-for)
- [6. Limits and security](#6-limits-and-security)
- [7. Errors](#7-errors)
- [8. Code layout](#8-code-layout)
- [9. Tests](#9-tests)
- [10. Deployment](#10-deployment)

## 0.1 Tools: what the spec asked for and what ships

Status of 2026-08-03, corrected through 2026-12-18. The program is built and merged, as
`tn-datagovtn-mcp` and as one of the four portals in the bundled `tn-opendata-mcp`. The first
column holds the names § 5 asked for, which are the design intent. The second column holds
what `tools/list` returns. `tn-datagovtn-mcp` serves eleven tools: the rows of the first
table that are built, and those in the second table. The golden list is
[`single-portal-surface.txt`](../../tests/conformance/golden/single-portal-surface.txt).

| § 5 asked for | Shipped as | Notes |
|---|---|---|
| `searchdatasets` | `search_tunisian_open_data` | Free text over French and Arabic, plus portal, organization, theme, tags, format, spatial and temporal filters; a search that finds nothing names the other language to try |
| `getdatasetdetails` | `get_dataset_metadata` | Each resource carries an `access` sentence naming the tool to use next |
| `getresourceschema` | `get_resource_schema` | Reports "no schema" as a normal outcome, not an error; carries the portal's own column `label` and `notes` when it supplies them |
| `queryresourcerows` | `query_tabular_dataset` | DataStore; reached 4.1% of resources on 2026-12-21 |
| `readtabularresource` | `read_tabular_resource` | XLSX, XLS and CSV; reaches most of the rest; says when it guessed a separator or character set, cut cells, or found a number or date it cannot read one way |
| `listthemes` | `list_themes` | Backed by `group_list`, never `national_theme` |
| none | `list_portals` | Not in the spec. Added because a model needs to know which portals answered before it chooses one |
| `listorganizations` | `list_organizations` | Refused once on the grounds that search covered it. It does not: search matches dataset text, not publisher, and there was no way to learn a slug. Measured: 220 bodies nationally, 55 on agriculture. Built 2026-08-15; this row said *not built* until 2026-08-16 |
| `getdownloadlink` | *not built* | The URL is already on every resource in `get_dataset_metadata`; a tool returning one field of another tool's output is a round trip for nothing |

The spec did not name these tools, and `tn-datagovtn-mcp` serves them as well:

| Tool | What it does |
|---|---|
| `read_pdf_resource` | Text of a PDF resource, ten pages unasked, page by page, with Arabic in the order it is read; a scanned PDF is refused with the reason |
| `search` | One-argument search for clients that can call only `search` and `fetch`; a failed or timed-out portal is named in `source_status` and `caveats`, and an answer from no portal is a retryable error |
| `fetch` | Reads one document by an `id` from `search`: a dataset, or a resource as rows or PDF pages |

Renaming to `snake_case` was deliberate and applies family-wide: the conformance suite
asserts it, so the catalogue reads as one surface rather than three.

## 1. Who asks what

A user of this portal asks questions such as these:

- What datasets exist on topic X?
- What tables and files belong to dataset Y?
- What columns does resource Z contain?
- Show rows from table Z where governorate = Tunis.
- Give me the raw download URL for a file resource.

The spec asked the program to do six things:

- search datasets by free text, organization, theme or format;
- retrieve dataset metadata and the attached resources;
- retrieve schema information for DataStore-enabled resources;
- query rows from DataStore-enabled resources;
- list organizations and themes;
- fetch download links for resources that are not in the DataStore.

No tool was built for the last one, because `get_dataset_metadata` already carries the URL of
every resource (§ 0.1).

The program excludes four things:

- write operations;
- file parsing outside `tn-tabular`, which works under the host allowlist, size caps and
  format allowlist named in § 4;
- hidden mutation;
- proxying arbitrary external URLs.

## 2. The portal and its endpoints

### Verified base URLs

| URL | Result |
|---|---|
| `https://catalog.data.gov.tn/api/3/action/` | Canonical |
| `https://catalog.data.gov.tn/fr/api/3/action/` | Also returns 200, but the locale prefix is unnecessary |
| `https://catalog.data.gov.tn/en/api/3/action/` | Returns 404: only the `fr` and `ar` locales exist |

### TLS: the portal serves a broken certificate chain

The certificate chain this portal serves does not validate against any standard trust store.
The leaf `CN=*.data.gov.tn` is issued by `Sectigo Public Server Authentication CA DV R36`,
but the server presents the unrelated legacy `Sectigo RSA Domain Validation Secure Server CA`
as its intermediate.

Browsers succeed only because they follow the leaf's Authority Information Access extension.
rustls does not implement AIA fetching, so the Rust client must pin the correct intermediate
as an extra trust anchor. The intermediate is obtainable from
`http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt` and is valid to 2036.

**Certificate verification must never be disabled.** See
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 2.2 for the evidence and the verified
workaround.

### CKAN Action API endpoints used

The API prefix is `/api/3/action/`. These actions are used:

- `package_search`
- `package_show`
- `resource_show`
- `organization_list`
- `organization_show`
- `group_list`
- `group_show`
- `status_show`
- `datastore_search`

`package_search` serves listing and faceted discovery, `package_show` full dataset metadata,
`resource_show` resource-level metadata and `datastore_search` safe table queries.
`status_show` is used for capability detection.

### Catalogue export (DCAT)

`dcat_json_interface` is installed. These paths return 200 and standards-compliant DCAT
metadata:

- `/catalog.jsonld` (612 KB), `/catalog.xml`, `/catalog.ttl` and `/dcat.json` (194 KB);
- `/api/3/action/dcat_datasets_list`.

They are paginated at 100 datasets per page (`?page=N`, 1-based), so a full catalogue sync
still takes about 29 requests, the same as `package_search`. Use DCAT for interoperability,
not to reduce the request count.

`/catalog.json` returns 500. Do not use it.

### Excluded endpoints

- Every CKAN write action, and any authenticated write operation. The full list is
  `FORBIDDEN` in
  [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs), which
  is executable. This section once listed seven of the nine, and this portal supports both of
  the two it omitted.
- `datastore_search_sql`, which is refused by design and not for being broken. The next
  heading gives the reason. See also
  [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md).

### `datastore_search_sql` is refused and must not be implemented

Arbitrary SQL composed by a model is an injection surface, and this family opens none. Row
access goes through `datastore_search` filters only.

This section was corrected on 2026-08-17. It used to say the endpoint was unusable: live
probing on 2026-08-01 returned HTTP 500 with a 39 KB HTML error page in place of a JSON
error. Re-tested on 2026-08-17, `?sql=SELECT 1` answered HTTP 200 with `"success": true` and
a real result set, three times running. The decision never rested on the endpoint being
broken, so it stands. The reason recorded here had to change, because a refusal justified by
a defect that has since been fixed is a refusal someone reverses.

## 3. Data model

The shared CKAN types are Package, Resource, Organization, Group, Tag, DatastoreSearchResult
and DatastoreField.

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

### Fields beyond the CKAN base schema (ckanext-scheming)

Packages on this portal carry fields beyond the CKAN base schema. These are verified present,
and they make real spatial and temporal filtering possible:

```
spatial_geoLevel  spatial_geoName  spatial_locationType  spatial_locationValue
temporal_startDate  temporal_endDate  temporal_frequency  rating  ratings_count  reuses_list
```

Arabic content lives in flat sibling fields, not in language dictionaries: `title_ar`,
`notes_ar`, `tag_string_ar` and `tag_string_fr`. `ckanext-fluent` is installed, yet `title`
and `notes` are plain strings and the `*_translated` fields are null across all sampled
packages. Parse them as strings.

The portal fills `title_ar` and `notes_ar` with French text on harvested records (the
recorded record of 2026-12-11 holds the French title and notes in both). The server returns
the text as published and labels it: `title_ar_script` and `notes_ar_script` give the script
of the letters (`arabic`, `latin`, `mixed` or `other`), and a result whose field has no Arabic
letter carries a caveat saying so. `fetch` prints the second title and the second description
only when they differ from the first.

`national_theme` must not be used as a facet. Its values are raw UUIDs and literal test data:
`ntheme_test` appears on 151 datasets, alongside `AAAAX-BBBBX-00015` and comma-joined
multi-values. Use `group_list` for theme navigation, which returns clean slugs.

### Field normalization rule

The program must preserve raw CKAN fields in generic responses and expose normalized
higher-level structs only where the schema is stable and known.

## 4. How data is found and read

| Task | Method |
|---|---|
| Enumerate the catalogue | Paginated `package_search` with `rows` and `start`, until all datasets are collected |
| Filter the catalogue | `q` for free text, and `fq` for the organization, theme and format facets |
| Read rows the portal holds | `datastore_search` |
| Read a file | The shared `tn-tabular` crate downloads and parses the resource under a host allowlist, size caps and a format allowlist |

### DataStore coverage is sparse

215 of 5,241 resources (4.1%) are `datastore_active`. The count covers every resource on the
portal, enumerated on 2026-12-21, and is not a sample. A tool must check each resource and
degrade to a download link when the resource is not queryable. That is the common path,
not an edge case.

### Files dominate the catalogue

By format, the catalogue holds 1,212 XLSX, 1,203 CSV, 492 XLS, 419 PDF and 62 GeoJSON, so a
DataStore-only design reaches under a tenth of the datasets. Row access to the rest goes
through `tn-tabular`.

## 5. The tools the spec asked for

These names are the design intent. § 0.1 gives the name each one ships under.

- `searchdatasets`: free text plus organization, group, format, spatial and temporal filters
- `getdatasetdetails`
- `getresourceschema`
- `queryresourcerows`: DataStore; reached 4.1% of resources on 2026-12-21
- `readtabularresource`: downloads and parses XLSX, XLS and CSV; reaches the rest
- `listorganizations` (220 organizations)
- `listthemes`: backed by `group_list`, never `national_theme`
- `getdownloadlink`

Each tool must expose JSON Schema definitions of its input and output, a stable name and a
deterministic result order. The tools that ship are described in
[`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md).

## 6. Limits and security

| Subject | Rule |
|---|---|
| Access | A public read-only source. Reads need no API key |
| Rate limit | 10 req/s, burst 20 for `catalog.data.gov.tn`, which was measured on 2026-08-06; 5 req/s, burst 10 for a host that was not measured (`RateProfile::for_host` in `crates/tn-http/src/rate.rs`) |
| Retry | Backoff on 429 and 5xx |
| Cache | Catalogue metadata and DataStore rows are not cached: every discovery call and row query goes to the portal. Parsed files and downloaded PDFs are held for 24 hours (see [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4) |
| Outbound hosts | Restricted to the compiled allowlist in `crates/tn-http/src/allowlist.rs`. Anything outside the list is refused |
| TLS | Pin the correct Sectigo intermediate; never disable certificate verification |

The allowlist holds the nine portal API hosts, `catalog.data.gov.tn` among them, plus the
resource hosts the national catalogue harvests: `data.transport.tn`, `s3-data.transport.tn`
and three municipal or ministry hosts. They are on the list because resource download URLs
legitimately point at other portals. `openbaladiati.tn` and `app.openbaladiati.tn` were taken
off the list in #209: one now serves an unrelated blog and the other does not resolve.

## 7. Errors

The spec asks for these outcomes:

| Situation | Outcome |
|---|---|
| CKAN answers `success=false` | A structured MCP error |
| The result set is empty | Not an error |
| The resource is not queryable | A structured result that names the download link and the `readtabularresource` tool, not an error. This is the majority case |
| A filter is malformed | Rejected before the network call |

## 8. Code layout

This section records the M0 plan, not the tree. It is kept because the plan is part of the
record. The current inventory is
[`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
`Cargo.toml`.

| Planned | What became of it |
|---|---|
| `tn-datagovtn-mcp` | Exists |
| `tn-ckan-client` | Exists |
| `tn-mcp-common` | Exists |
| `tn-http`, which owns the pinned TLS intermediate, retry and backoff, and rate limiting | Exists |
| `tabular`, XLSX and CSV reading for the ~96% of resources not in the DataStore | Shipped as `tn-tabular` |
| `cache` | Shipped as `tn-cache` |
| `client` | Never a crate |
| `tools/*` | Never a crate. The tools are `#[tool]` methods on one server type in `crates/tn-ckan-server/src/server.rs` |

There is no `sqlguard` crate. `datastore_search_sql` is never called, so there is no SQL
surface to guard. The endpoint works (§ 2), so that is not the reason.

### Environment variables the spec asked for

None of these exist: `TNDATAGOVTN_BASE_URL`, `TNDATAGOVTN_RPS`, `TNDATAGOVTN_CACHE_TTL_SECS`
and `TNDATAGOVTN_LOG_LEVEL`. The spec asked for them here and the family does not offer them.
A portal hostname is a security control rather than configuration, and a rate or TTL knob
added before anyone reports a problem is a knob tuned by guessing. The decision for each
variable is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer).

The variables this family does read are listed in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment). A conformance guard fails
the build if the code reads one that is not documented.

## 9. Tests

- Unit tests for client serialization and schema models.
- Fixture tests for known CKAN envelopes.
- A conformance test that fails if any code names `datastore_search_sql` or a CKAN write
  action (`tests/conformance/tests/read_only.rs`).
- Mocked HTTP tests.
- Live integration tests behind the `live-tests` feature, which no default command enables.

## 10. Deployment

The program ships as a static binary, speaks stdio by default and needs no external database.
Example client configurations are in the [README](../../README.md).
