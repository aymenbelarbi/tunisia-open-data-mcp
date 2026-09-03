# MCP-07 — environnement.gov.tn Environment Open Data

## 0. Document control
- **MCP name:** tn-environnement-mcp
- **Tier:** 3
- **Source portal:** https://www.environnement.gov.tn/open-data
- **Underlying platform:** TYPO3 CMS publishing static .xlsx inventory files
- **Target language:** Rust
- **Dependency model:** Shared `tabular` + `html-crawl` crates, not a CKAN client.
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 7 files


## 0.1 Implementation status — 2026-08-03, corrected through 2026-08-17

Built and merged as `tn-environnement-mcp`. Four tools: the two below, plus the generic
`search`/`fetch` pair a deep-research client requires — none of them the four in § 5.

| Spec name | Implemented as | Notes |
|---|---|---|
| `listenvironmentfiles` | `list_environment_inventories` | Seven agencies: ANGED, ANPE, APAL, BNG, CITET, ME, ONAS |
| `queryenvironmentrecords` | `read_environment_inventory` | Parses one agency's workbook into typed rows |
| `getfilemetadata` | *not built* | The reason first given here — that the file list already carries the metadata — was an assertion. The HTTP responses carry two things the list does not, `Content-Length` and `Last-Modified`, but all seven workbooks report the same `Last-Modified` to the second: a deploy stamp, not a revision date, and a caller would read it as one. Measured 2026-08-17. Revisit when the seven values stop being identical; `the_ministry_publishes_no_per_file_revision_date` in `environnement_live.rs` fails on exactly that |
| `refreshenvironmentcatalogue` | *not a tool* | Caching is internal. A refresh tool would expose an operational lever to a model, which is the same reason MCP-03 dropped its own. |

`list_environment_inventories` returns an **error** rather than an empty list if the
ministry's page changes shape: zero workbooks means the markup changed, not that seven
agencies withdrew their data.

## 1. Domain and use cases
The environment portal publishes downloadable files and inventories from environment-related agencies and programs.

### What this MCP should expose
- List available open-data files.
- Normalize selected spreadsheet tables.
- Return file metadata and download links.
- Optionally extract structured rows from maintained ETL inputs.

### Primary user questions
- What environmental datasets are published?
- What is in a specific XLS/XLSX file?
- Which rows correspond to a given program or intervention?

### Explicit exclusions
- No arbitrary binary parsing beyond allowlisted formats.
- No execution of scripts/macros.
- No pretending the portal has a unified API if it does not.

## 2. Base URLs and endpoints
### Verified portal root
- `https://www.environnement.gov.tn/open-data` — 200, TYPO3 CMS, 41,580 bytes, title
  "Open Data - ME". **TLS is valid here** — no workaround needed. `/open-data/` with a
  trailing slash 307-redirects.

### The documented file path is wrong
`/fileadmin/Contenu/Open-Data/` **returns 403 and is referenced by zero links on the
page.** The real location is:

- `https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/`

### The complete inventory — exactly 7 files, all .xlsx
| File | Agency |
|---|---|
| `inventaire_ANGED.xlsx` | waste management |
| `inventaire_ANPE.xlsx` | environmental protection |
| `inventaire_APAL.xlsx` | coastal protection |
| `inventaire_BNG.xlsx` | gene bank |
| `inventaire_CITET.xlsx` | clean technology centre |
| `inventaire_ME.xlsx` | the ministry |
| `inventaire_ONAS.xlsx` | sanitation |

All HEAD-verify 200 with
`Content-Type: application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`.
There are no XLS, CSV or PDF files, and no pagination.

### Retrieval model
- HTML page discovery plus file downloads.
- `/sitemap.xml` and `/rss.xml` return 404, but the TYPO3 SEO sitemap works at
  `https://www.environnement.gov.tn/?type=1533906435` (200 `application/xml`). It indexes
  **pages, not files**, so file discovery still requires HTML parsing.

### Scope note
Seven workbooks do not justify a bespoke ETL pipeline. Use the shared `tabular` crate and
keep this server thin.

## 3. Data model
### Core types
- `OpenDataFile`
- `FileMetadata`
- `IngestionResult`
- domain-specific record structs for curated spreadsheets

### Mapping rule
Because this portal is file-centric, the schema is defined by the downloaded file and must be normalized after ingestion.

## 4. Query patterns
- Discover files from the portal pages.
- Download and parse only curated file types.
- Cache parsed outputs locally.
- Serve data from the local cache rather than re-downloading on every query.

## 5. Tool definitions
- `listenvironmentfiles`
- `getfilemetadata`
- `queryenvironmentrecords`
- `refreshenvironmentcatalogue`

## 6. Security and rate limiting
- Strict file-size caps.
- Format allowlist.
- Parser isolation strongly recommended.
- Conservative request rates.
- Restrict outbound host to the portal domain.

## 7. Error handling
- Unsupported file type should be rejected.
- Partial ingest should not appear as complete.
- Bad spreadsheet content should return structured ingest errors.

## 8. Rust crate architecture
> **This section is the M0 plan, not the tree.** `tn-environnement-mcp` exists as a binary,
> but its server lives in **`tn-html-crawl`** — `environnement.rs` for the crawl and
> `environnement_server.rs` for the tools — because it has one consumer and a crate for
> symmetry would have nothing on the other side of it. There is no `fileingest.rs` or
> `cataloguecache.rs`; workbook parsing is `tn-tabular` and the cache is `tn-cache`. The
> *optional sandboxed parser* was built and is not optional: `tn-tabular` refuses a
> decompression bomb by measuring what it actually reads rather than trusting the archive's
> declared size. The inventory that *is* current is
> [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4, regenerated from
> `Cargo.toml`. Kept because the plan is part of the record.

- `tn-environnement-mcp`
- `fileingest.rs`
- `cataloguecache.rs`
- `tools/*`
- optional sandboxed parser module

## 9. Testing plan
- File discovery tests.
- Spreadsheet parser tests.
- Corrupted file tests.
- Stale-cache behavior tests.

## 10. Deployment notes
- Static binary.
- stdio default.
- Local cache directory required.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
