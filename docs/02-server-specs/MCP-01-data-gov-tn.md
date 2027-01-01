# MCP-01 — data.gov.tn National Open Data Portal

`catalog.data.gov.tn` is the national open-data catalogue: datasets of ministries and public agencies.
`tn-datagovtn-mcp` reads it. This page is for a reviewer or a contributor: what the program calls, which tools
it serves, and the measurements behind each choice.

| | |
|---|---|
| Portal | https://catalog.data.gov.tn |
| Platform | CKAN 2.9.7 with the DataStore extension, verified with `status_show`. The `3` in `/api/3/` is the API version, not the software version |
| Program | `tn-datagovtn-mcp`, tier 1, written in Rust; also one of the five portals of the bundled `tn-opendata-mcp` |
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

The program is built, on its own and as one of the five portals of `tn-opendata-mcp`. It serves eleven tools:
those built from the names the spec asked for (§ 5), and three more. The checked list is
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
| `listorganizations` | `list_organizations` | Search matches the text of a dataset, not its publisher, so a caller needs this list to learn a publisher's name: 220 bodies nationally, 55 on agriculture |
| `getdownloadlink` | *not built* | `get_dataset_metadata` already gives the address of every resource |

Tools the spec did not name:

| Tool | What it does |
|---|---|
| `read_pdf_resource` | Text of a PDF resource, ten pages unasked, page by page, with Arabic in the order it is read; a scanned PDF is refused with the reason |
| `search` | One-argument search for clients that can call only `search` and `fetch`; a failed or timed-out portal is named in `source_status` and `caveats`, and an answer from no portal is a retryable error |
| `fetch` | Reads one document by an `id` from `search`: a dataset, or a resource as rows or PDF pages |

Every tool of the family has a `snake_case` name, and the conformance suite checks it.

## 1. Who asks what

| A user asks | The program answers with |
|---|---|
| Which datasets exist on a subject? | `search_tunisian_open_data`: by text, organization, theme or format |
| Which tables and files belong to this dataset? | `get_dataset_metadata`, with the address of every file |
| Which columns does this resource have? | `get_resource_schema` |
| Show the rows where governorate = Tunis | `query_tabular_dataset`, or `read_tabular_resource` for a file |
| Who publishes, on which themes? | `list_organizations`, `list_themes` |

It never:

- writes to the portal
- reads a file outside `tn-tabular` and its limits (§ 4)
- fetches an address that a caller makes up

## 2. The portal and its endpoints

### Verified base URLs

| URL | Result |
|---|---|
| `https://catalog.data.gov.tn/api/3/action/` | Canonical |
| `https://catalog.data.gov.tn/fr/api/3/action/` | Also returns 200, but the locale prefix is unnecessary |
| `https://catalog.data.gov.tn/en/api/3/action/` | Returns 404: only the `fr` and `ar` locales exist |

### TLS: the portal serves a broken certificate chain

| Point | Fact |
|---|---|
| The fault | `CN=*.data.gov.tn` was issued by `Sectigo Public Server Authentication CA DV R36`, and the server presents another intermediate, `Sectigo RSA Domain Validation Secure Server CA` |
| Why a browser works | it follows the address of the right intermediate inside the certificate. rustls does not |
| What the client does | it pins the right intermediate as one more trust anchor: `http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt`, valid to 2036 |

**Certificate verification must never be disabled.** Evidence:
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 2.2.

### CKAN Action API endpoints used

The prefix is `/api/3/action/`.

| Action | For |
|---|---|
| `package_search` | listing and search with facets |
| `package_show` | a dataset in full |
| `resource_show` | one resource |
| `organization_list`, `organization_show` | publishers |
| `group_list`, `group_show` | themes |
| `datastore_search` | rows of a table |
| `status_show` | what the portal can do |

### Catalogue export (DCAT)

| Path | Answers |
|---|---|
| `/catalog.jsonld` (612 KB), `/catalog.xml`, `/catalog.ttl`, `/dcat.json` (194 KB) | 200, with DCAT metadata |
| `/api/3/action/dcat_datasets_list` | 200 |
| `/catalog.json` | 500: do not use it |

Each page holds 100 datasets (`?page=N`, from 1), so the whole catalogue takes about 29 requests, as many as
with `package_search`. DCAT is useful for exchange and saves no request.

### Excluded endpoints

| Excluded | Where it is held |
|---|---|
| Every CKAN write action and every signed-in write | `FORBIDDEN` in [`tests/conformance/tests/read_only.rs`](../../tests/conformance/tests/read_only.rs) |
| `datastore_search_sql` | the next heading, and [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md) |

### `datastore_search_sql` is refused and must not be implemented

SQL written by a model is a way in for an attacker, and this family opens none. Rows are read with the filters
of `datastore_search` only.

The endpoint works: on 2026-08-17 `?sql=SELECT 1` answered HTTP 200 with `"success": true` three times. It is
refused for what it allows, not for a fault.

## 3. Data model

![An entity-relationship diagram. An Organization publishes many Packages, which are the datasets. A Package has many Resources, and any number of Groups and Tags. A Resource may have one DataStore table, which has many fields and rows.](../assets/diagrams/ckan-records.svg)

### Normalized Rust types

`tn-ckan-client` has one Rust type for each record above, and two around them:

| Type | Fields |
|---|---|
| `CkanResponse<T>` | `help`, `success`, `result: T`, `error` |
| `PackageSearchResult` | `count`, `results: Vec<Package>` |

### Fields beyond the CKAN base schema (ckanext-scheming)

| Fields | What they hold, and how to read them |
|---|---|
| `spatial_geoLevel`, `spatial_geoName`, `spatial_locationType`, `spatial_locationValue` | the place: filters by place work |
| `temporal_startDate`, `temporal_endDate`, `temporal_frequency` | the period: filters by period work |
| `rating`, `ratings_count`, `reuses_list` | use of the dataset |
| `title_ar`, `notes_ar`, `tag_string_ar`, `tag_string_fr` | the second language, in plain text. `title` and `notes` are plain text too, and the `*_translated` fields are null in every package sampled |
| `national_theme` | raw UUIDs and test data (`ntheme_test` on 151 datasets, `AAAAX-BBBBX-00015`). Never a facet: themes come from `group_list` |

On harvested records the portal puts French text in `title_ar` and `notes_ar`. The server returns it as
published and names its script in `title_ar_script` and `notes_ar_script` (`arabic`, `latin`, `mixed` or
`other`), with a caveat when it has no Arabic letter. `fetch` prints the second title and description only when
they differ from the first.

### Field normalization rule

Generic answers keep the raw CKAN fields. A normalised field is added only where the schema is known and
stable.

## 4. How data is found and read

| Task | Method |
|---|---|
| Enumerate the catalogue | Paginated `package_search` with `rows` and `start`, until all datasets are collected |
| Filter the catalogue | `q` for free text, and `fq` for the organization, theme and format facets |
| Read rows the portal holds | `datastore_search` |
| Read a file | The shared `tn-tabular` crate downloads and parses the resource under a host allowlist, size caps and a format allowlist |

### DataStore coverage is sparse

![One bar for the 5,241 resources of the national catalogue on 21 December 2026. 215 of them, 4.1 percent, can be queried as rows. The other 5,026 are files that have to be downloaded and read.](../assets/diagrams/national-rows-share.svg)

215 of 5,241 resources (4.1%) are `datastore_active`, counted over every resource on 2026-12-21. So a tool
checks each resource, and a file is the usual case, not the exception.

### Files dominate the catalogue

| Format | In the catalogue |
|---|---|
| XLSX | 1,212 |
| CSV | 1,203 |
| XLS | 492 |
| PDF | 419 |
| GeoJSON | 62 |

Rows of these files are read through `tn-tabular`.

## 5. The tools the spec asked for

§ 0.1 gives the name each one ships under.

| Name in the spec | Asked for |
|---|---|
| `searchdatasets` | free text, with filters by organization, group, format, place and period |
| `getdatasetdetails` | a dataset in full |
| `getresourceschema` | the columns of a table |
| `queryresourcerows` | rows from the DataStore, which reached 4.1% of resources on 2026-12-21 |
| `readtabularresource` | rows from XLSX, XLS and CSV files: the rest |
| `listorganizations` | the 220 organizations |
| `listthemes` | themes from `group_list`, never `national_theme` |
| `getdownloadlink` | the address of a file |

Each tool has a JSON Schema for its input and its output, a fixed name and a fixed order of results
([`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md)).

## 6. Limits and security

| Subject | Rule |
|---|---|
| Access | A public read-only source. Reads need no API key |
| Rate limit | 10 req/s, burst 20 for `catalog.data.gov.tn`, which was measured on 2026-08-06; 5 req/s, burst 10 for a host that was not measured (`RateProfile::for_host` in `crates/tn-http/src/rate.rs`) |
| Retry | Backoff on 429 and 5xx |
| Cache | Catalogue metadata and DataStore rows are not cached: every discovery call and row query goes to the portal. Parsed files and downloaded PDFs are held for 24 hours (see [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4) |
| Outbound hosts | Restricted to the compiled allowlist in `crates/tn-http/src/allowlist.rs`. Anything outside the list is refused |
| TLS | Pin the correct Sectigo intermediate; never disable certificate verification |

A file of this catalogue often lies on another public site, so the allowlist also holds `data.transport.tn`,
`s3-data.transport.tn` and three hosts of municipalities and ministries. `openbaladiati.tn` and
`app.openbaladiati.tn` are not on it (#209): one serves an unrelated blog, the other does not resolve.

## 7. Errors

What a caller gets:

| Situation | Outcome |
|---|---|
| CKAN answers `success=false` | A structured MCP error |
| The result set is empty | Not an error |
| The resource is not queryable | A structured result that names the download link and the `readtabularresource` tool, not an error. This is the majority case |
| A filter is malformed | Rejected before the network call |

## 8. Code layout

The tools are `#[tool]` methods of one server type in `crates/tn-ckan-server/src/server.rs`. The inventory
taken from the tree is [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4.

| Crate | Does |
|---|---|
| `tn-datagovtn-mcp` | the program |
| `tn-ckan-server` | the tools |
| `tn-ckan-client` | the CKAN API |
| `tn-tabular` | XLSX, XLS, CSV and PDF files |
| `tn-cache` | the cache |
| `tn-http` | the pinned certificate, retries, waits and request rates |
| `tn-mcp-common` | what every server shares |

There is no `sqlguard` crate: no SQL is ever sent (§ 2).

### Environment variables the spec asked for

| Asked for, not offered | Why |
|---|---|
| `TNDATAGOVTN_BASE_URL` | the address of a portal is a security control, not a setting |
| `TNDATAGOVTN_RPS`, `TNDATAGOVTN_CACHE_TTL_SECS`, `TNDATAGOVTN_LOG_LEVEL` | nobody has reported a need, so a value would be a guess |

The decision on each:
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#fourteen-variables-the-specs-asked-for-and-this-family-does-not-offer).
The variables that exist: [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#environment). A test fails when
the code reads one that is not listed there.

## 9. Tests

| Kind | What it holds |
|---|---|
| Unit | reading and writing of the CKAN types |
| Recorded answers | known CKAN replies |
| Conformance | no code names `datastore_search_sql` or a CKAN write action (`tests/conformance/tests/read_only.rs`) |
| Loopback HTTP | the client against a server on the same machine |
| Live | behind the `live-tests` feature, which no default command turns on |

## 10. Deployment

One static program, over stdio unless told otherwise, with no database. Configurations for each client:
[README](../../README.md).
