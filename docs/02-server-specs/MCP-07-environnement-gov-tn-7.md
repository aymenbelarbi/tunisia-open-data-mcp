# MCP-07 — environnement.gov.tn Environment Open Data

## 0. Document control
- **MCP name:** tn-environnement-mcp
- **Tier:** 3
- **Source portal:** https://www.environnement.gov.tn/open-data
- **Underlying platform:** TYPO3 CMS publishing static .xlsx inventory files
- **Target language:** Rust
- **Dependency model:** Shared `tn-tabular` + `tn-html-crawl` crates, not a CKAN client.
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** 7 files


## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged as `tn-environnement-mcp`. Four tools: the two below, plus the generic
`search`/`fetch` pair a deep-research client requires — none of them the four in § 5.

| Spec name | Implemented as | Notes |
|---|---|---|
| `listenvironmentfiles` | `list_environment_inventories` | Seven agencies: ANGED, ANPE, APAL, BNG, CITET, ME, ONAS |
| `queryenvironmentrecords` | `read_environment_inventory` | Parses one agency's workbook into typed rows, in the format its link declares (`.xlsx`, or legacy `.xls`; discovery harvests only those two) (#294): 50 unasked, 500 at most, `sheet` to choose one. An `offset` at or past the end is refused as `invalid_arguments` (#154). Hidden sheets are never the default, merged label cells, unreadable sheets, cut cells and ambiguous numbers and dates are named in `partial_coverage` caveats (#194, #382, #196) |
| `getfilemetadata` | *not built* | The reason first given here — that the file list already carries the metadata — was an assertion. The HTTP responses carry two things the list does not, `Content-Length` and `Last-Modified`, but all seven workbooks report the same `Last-Modified` to the second: a deploy stamp, not a revision date, and a caller would read it as one. Measured 2026-08-17. Revisit when the seven values stop being identical; `the_ministry_publishes_no_per_file_revision_date` in `environnement_live.rs` fails on exactly that |
| `refreshenvironmentcatalogue` | *not a tool* | Caching is internal. A refresh tool would expose an operational lever to a model, which is the same reason MCP-03 dropped its own. |

`fetch` reads one inventory by an id from `search` and returns the same 50-row window; when the sheet is
longer, the document metadata carries a `truncated:` caveat giving the rows returned, the rows in the sheet
and the `read_environment_inventory` call that reads the rest (#154). `search` matches an agency acronym or a
word of a file name or label; an English topic matches nothing.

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
- Discover files from the portal pages (the crawled index is held 12 hours with 12 hours of grace).
- Download and parse only the allowlisted format (XLSX).
- Hold parsed workbooks in memory, 24 hours fresh and 24 hours of grace, up to 256 entries within a 256 MiB budget, so paging a workbook downloads it once ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4). Nothing is written to disk.

## 5. Tool definitions
- `listenvironmentfiles`
- `getfilemetadata`
- `queryenvironmentrecords`
- `refreshenvironmentcatalogue`

## 6. Security and rate limiting
- File-size and parse caps from `IngestLimits::default()` in `crates/tn-tabular/src/limits.rs`: 64 MiB of input, 256 MiB decompressed, a compression ratio of 200, 100,000 rows, 512 columns, 32 KiB per cell and 5,000,000 cells; the same caps apply to XLSX, XLS and CSV ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)).
- Format allowlist.
- The parser runs in the server process, bounded by those caps. It runs on a worker the call abandons at its deadline; a thread cannot be killed, which [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md) records.
- Rate limit 5 req/s, burst 10: the portal was measured on 2026-08-06, the two runs disagreed about a latency knee, and it was left at the conservative rate (`crates/tn-http/src/rate.rs`).
- Outbound host: `www.environnement.gov.tn`, in the compiled allowlist.

## 7. Error handling
- Unsupported file type is rejected.
- A partial read is never presented as complete: cut rows, cells and columns, merged regions and guessed headers are named in caveats.
- Bad spreadsheet content returns a structured error (for example `budget_exceeded`, or a sheet refused as too large).
- A page with no workbook links is an error, never an empty list.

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
- File discovery tests over `fixtures/html/environnement_open_data.html`.
- Spreadsheet parser tests, a differential test across XLSX, XLS and CSV, and fuzz targets (`tabular_*` in `fuzz/`).
- Corrupted-file, decompression-bomb and hostile-XLS tests (#208).
- Cache-freshness tests that age a parsed workbook with a controlled clock (`tests/conformance/tests/cache_freshness.rs`).

## 10. Deployment notes
- Static binary.
- stdio default.
- No cache directory: the server holds nothing on disk.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
