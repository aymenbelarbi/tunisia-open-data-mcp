# MCP-07 — environnement.gov.tn Environment Open Data

`tn-environnement-mcp` reads the Ministry of Environment's open-data page, which links seven
`.xlsx` inventory files from the ministry's agencies. The program is built. This page tells a
reviewer or contributor what the portal publishes, which endpoints the program calls, which
tools it ships against the four the original spec asked for, and where it stops.

![The assistant first calls list_environment_inventories, which reads the open-data page of the Ministry of Environment and lists the agencies' workbooks. It then calls read_environment_inventory for one agency. If the parsed workbook is in the cache the rows come from there. Otherwise the server downloads the workbook once, tn-tabular parses it within its size limits, and the parsed workbook is cached in memory so that paging does not download it again. A page with no workbook links is an error, not an empty list.](../assets/diagrams/environnement-read-path.svg)

| | |
|---|---|
| Portal | https://www.environnement.gov.tn/open-data |
| Platform | TYPO3 CMS publishing static `.xlsx` inventory files |
| Program | `tn-environnement-mcp`, built and merged |
| Dependency model | The shared `tn-tabular` and `tn-html-crawl` crates. Not a CKAN client. |
| Endpoints verified | 2026-08-01, see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) |
| Scale | 7 files |

## Contents

- [0. What ships](#0-what-ships)
- [1. Who asks what](#1-who-asks-what)
- [2. The portal and its endpoints](#2-the-portal-and-its-endpoints)
- [3. Data model](#3-data-model)
- [4. How a workbook is read](#4-how-a-workbook-is-read)
- [5. Limits and security](#5-limits-and-security)
- [6. Errors](#6-errors)
- [7. Code layout](#7-code-layout)
- [8. Tests](#8-tests)
- [9. Deployment](#9-deployment)

## 0. What ships

### 0.1 Implementation status

The program ships four tools: `list_environment_inventories`, `read_environment_inventory`, and
the generic `search` and `fetch` pair a deep-research client requires. None of the four is a
tool the original spec named. The table maps the four names the original spec asked for to what
ships.

| Spec name | Implemented as | Notes |
|---|---|---|
| `listenvironmentfiles` | `list_environment_inventories` | Seven agencies: ANGED, ANPE, APAL, BNG, CITET, ME, ONAS |
| `queryenvironmentrecords` | `read_environment_inventory` | Parses one agency's workbook into typed rows, in the format its link declares (`.xlsx`, or legacy `.xls`; discovery harvests only those two) (#294): 50 unasked, 500 at most, `sheet` to choose one. An `offset` at or past the end is refused as `invalid_arguments` (#154). Hidden sheets are never the default, merged label cells, unreadable sheets, cut cells and ambiguous numbers and dates are named in `partial_coverage` caveats (#194, #382, #196) |
| `getfilemetadata` | *not built* | The HTTP responses carry two things the file list does not, `Content-Length` and `Last-Modified`, but all seven workbooks report the same `Last-Modified` to the second: a deploy stamp, not a revision date, and a caller would read it as one. Measured 2026-08-17. Revisit when the seven values stop being identical; `the_ministry_publishes_no_per_file_revision_date` in `crates/tn-html-crawl/tests/environnement_live.rs` fails on exactly that |
| `refreshenvironmentcatalogue` | *not a tool* | Caching is internal. A refresh tool would expose an operational lever to a model, which is the same reason MCP-03 dropped its own. |

`fetch` reads one inventory by an id from `search` and returns the same 50-row window; when the
sheet is longer, the document metadata carries a `truncated:` caveat giving the rows returned,
the rows in the sheet and the `read_environment_inventory` call that reads the rest (#154).
`search` matches an agency acronym or a word of a file name or label; an English topic matches
nothing.

`list_environment_inventories` returns an error rather than an empty list if the ministry's page
changes shape: zero workbooks means the markup changed, not that seven agencies withdrew their
data.

## 1. Who asks what

The portal answers three kinds of question: which environmental datasets are published, what a
specific XLS or XLSX file holds, and which rows correspond to a given program or intervention.

The program does not parse arbitrary binary files beyond the allowlisted formats, does not
execute scripts or macros, and does not pretend the portal has a unified API.

## 2. The portal and its endpoints

### Portal root

`https://www.environnement.gov.tn/open-data` answers 200 from TYPO3 CMS, 41,580 bytes, title
"Open Data - ME". TLS is valid here, so no workaround is needed. `/open-data/` with a trailing
slash answers 307.

### The documented file path is wrong

`/fileadmin/Contenu/Open-Data/` returns 403 and no link on the page refers to it. The real
location is `https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/`.

### The complete inventory

The portal publishes exactly 7 files, all `.xlsx`:

| File | Agency |
|---|---|
| `inventaire_ANGED.xlsx` | waste management |
| `inventaire_ANPE.xlsx` | environmental protection |
| `inventaire_APAL.xlsx` | coastal protection |
| `inventaire_BNG.xlsx` | gene bank |
| `inventaire_CITET.xlsx` | clean technology centre |
| `inventaire_ME.xlsx` | the ministry |
| `inventaire_ONAS.xlsx` | sanitation |

All seven answer a HEAD request with 200 and
`Content-Type: application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`. There are no
XLS, CSV or PDF files, and no pagination.

### Retrieval model

The program discovers files by reading the HTML page, then downloads them. `/sitemap.xml` and
`/rss.xml` return 404. The TYPO3 SEO sitemap works at
`https://www.environnement.gov.tn/?type=1533906435` (200 `application/xml`), but it indexes
pages, not files, so file discovery still requires HTML parsing.

Seven workbooks do not justify a bespoke ETL pipeline. The server stays thin and uses the shared
`tn-tabular` crate.

## 3. Data model

The portal is file-centric: the schema is defined by the downloaded file and normalized after
ingestion.

## 4. How a workbook is read

1. The server discovers files from the portal page. The crawled index is held 12 hours with 12
   hours of grace.
2. It downloads and parses only an allowlisted format: `.xlsx`, or legacy `.xls`
   (`crates/tn-html-crawl/src/environnement.rs`).
3. It holds the parsed workbook in memory, 24 hours fresh and 24 hours of grace, up to 256
   entries within a 256 MiB budget, so paging a workbook downloads it once
   ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4). Nothing is
   written to disk.

## 5. Limits and security

- The file-size and parse caps are those of `IngestLimits::default()` in
  `crates/tn-tabular/src/limits.rs`: 64 MiB of input, 256 MiB decompressed, a compression ratio
  of 200, 100,000 rows, 512 columns, 32 KiB per cell and 5,000,000 cells. The same caps apply to
  XLSX, XLS and CSV ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)).
  The 64 MiB input cap is twice the 32 MiB cap on one downloaded body in the HTTP client, so
  for a file the server downloads the download cap binds first. The parse cap is reached only
  by a caller that raised the download cap or passes bytes it did not download; `tn-tabular`
  does not depend on the HTTP client, which is why the two numbers are set apart.
- Only allowlisted formats are parsed.
- The parser runs in the server process, bounded by those caps. It runs on a worker the call
  abandons at its deadline; a thread cannot be killed, which
  [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md) records.
- The rate limit is 5 req/s, burst 10: the portal was measured on 2026-08-06, the two runs
  disagreed about a latency knee, and the rate was left at the conservative value
  (`crates/tn-http/src/rate.rs`).
- The outbound host is `www.environnement.gov.tn`, in the compiled allowlist.

## 6. Errors

- An unsupported file type is rejected.
- A partial read is never presented as complete: cut rows, cells and columns, merged regions and
  guessed headers are named in caveats.
- Bad spreadsheet content returns a structured error (for example `budget_exceeded`, or a sheet
  refused as too large).
- A page with no workbook links is an error, never an empty list.

## 7. Code layout

`tn-environnement-mcp` is the binary. Its server lives in `tn-html-crawl`: `environnement.rs`
holds the crawl and `environnement_server.rs` the tools, because the server has one consumer.
Workbook parsing is `tn-tabular` and the cache is `tn-cache`. `tn-tabular` refuses a
decompression bomb by measuring what it actually reads rather than trusting the archive's
declared size.

The current crate inventory, regenerated from `Cargo.toml`, is
[`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4.

## 8. Tests

- File discovery tests over `fixtures/html/environnement_open_data.html`.
- Spreadsheet parser tests, a differential test across XLSX, XLS and CSV, and fuzz targets
  (`tabular_*` in `fuzz/`).
- Corrupted-file, decompression-bomb and hostile-XLS tests (#208).
- Cache-freshness tests that age a parsed workbook with a controlled clock
  (`tests/conformance/tests/cache_freshness.rs`).

## 9. Deployment

The program is a static binary. The default transport is stdio. It has no cache directory: the
server holds nothing on disk.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
