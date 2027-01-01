# MCP-07 — environnement.gov.tn Environment Open Data

The Ministry of Environment publishes one page with seven workbooks: what data each of its agencies holds.
`tn-environnement-mcp` reads the page and the workbooks. This page is for a reviewer or a contributor.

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

Four tools ship: two for the workbooks, and the generic `search` and `fetch`. What became of the names the spec
asked for:

| Spec name | Implemented as | Notes |
|---|---|---|
| `listenvironmentfiles` | `list_environment_inventories` | Seven agencies: ANGED, ANPE, APAL, BNG, CITET, ME, ONAS |
| `queryenvironmentrecords` | `read_environment_inventory` | One agency's workbook as typed rows (`.xlsx` or `.xls`, #294): 50 unasked, 500 at most, `sheet` to choose one. An `offset` past the end is refused (#154). A hidden sheet is never the default. Merged cells, sheets that cannot be read, cut cells and doubtful numbers or dates are named in caveats (#194, #382, #196) |
| `getfilemetadata` | *not built* | On 2026-08-17 all seven files gave the same `Last-Modified`, to the second: the day the site was put online, which a reader would take for the age of the data. Revisit when the seven values differ: `the_ministry_publishes_no_per_file_revision_date` in `crates/tn-html-crawl/tests/environnement_live.rs` fails on exactly that |
| `refreshenvironmentcatalogue` | *not a tool* | The cache refreshes itself, and a model should not operate the server |

| Tool | To know |
|---|---|
| `search` | matches an agency's acronym or a word of a file name or label. An English subject matches nothing |
| `fetch` | returns the first 50 rows. If there are more, a `truncated:` caveat gives both counts and the call that reads the rest (#154) |
| `list_environment_inventories` | no workbook on the page is an error: it means that the page changed, not that seven agencies withdrew their data |

## 1. Who asks what

| A user asks | The tool |
|---|---|
| Which environmental data do the agencies hold? | `list_environment_inventories` |
| What is in the inventory of one agency? Which rows concern this programme? | `read_environment_inventory` |

It reads only the two workbook formats, and runs no macro.

## 2. The portal and its endpoints

### Portal root

`https://www.environnement.gov.tn/open-data` answers 200 (TYPO3, 41,580 bytes, "Open Data - ME"), with valid TLS.
With a slash at the end it answers 307.

### The documented file path is wrong

| Path | |
|---|---|
| `/fileadmin/Contenu/Open-Data/` | 403, and no link leads to it |
| `https://www.environnement.gov.tn/fileadmin/Contenu/inventaire_donnees/` | where the files are |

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

All seven answer 200 as `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`. There is no other
file and no second page.

### Retrieval model

The files are found by reading the page. `/sitemap.xml` and `/rss.xml` answer 404. The site's own map
(`https://www.environnement.gov.tn/?type=1533906435`) lists pages, not files.

## 3. Data model

![A class diagram. The open-data page links seven workbooks. A WorkbookSummary has the agency, the file name, the address and the label. Reading one gives an InventoryTable: the agency, the sheet that was read and the other sheets, the columns with their types, the rows, how many came back, how many there are, and the next offset.](../assets/diagrams/inventory-type.svg)

The columns are those of each file.

## 4. How a workbook is read

| Step | Kept |
|---|---|
| 1. Read the page, and list its workbooks | 12 hours, and 12 more when a refresh fails |
| 2. Download one, if it is `.xlsx` or `.xls` (`crates/tn-html-crawl/src/environnement.rs`) | |
| 3. Read it | in memory, 24 hours and 24 more, up to 256 workbooks in 256 MiB. So its next page costs no download ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4) |

Nothing is written to disk.

## 5. Limits and security

| Limit on a file | |
|---|---|
| Downloaded | 32 MiB |
| Given to the reader | 64 MiB. It counts only if an operator raises the first |
| Unpacked | 256 MiB, and at most 200 times the packed size |
| Table | 100,000 rows, 512 columns, 5,000,000 cells, 32 KiB in a cell |

They are `IngestLimits::default()` in `crates/tn-tabular/src/limits.rs`, the same for XLSX, XLS and CSV.

| Subject | Rule |
|---|---|
| The reader | works inside the server. At its deadline the call gives up, but the work cannot be stopped ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)) |
| Rate | 5 req/s, burst 10. Two measurements of 2026-08-06 disagreed, so it stayed low (`crates/tn-http/src/rate.rs`) |
| Host | `www.environnement.gov.tn` |

## 6. Errors

| Situation | Outcome |
|---|---|
| Another file type | refused |
| Rows, cells or columns cut, merged cells, a guessed header | named in caveats: a part is never shown as the whole |
| A workbook that cannot be read | a structured error, such as `budget_exceeded` |
| A page without workbooks | an error |

## 7. Code layout

| Crate | Does |
|---|---|
| `tn-environnement-mcp` | the program |
| `tn-html-crawl` | `environnement.rs` reads the page, `environnement_server.rs` holds the tools |
| `tn-tabular` | reads the workbooks. It measures what it unpacks and does not trust the size a file declares |
| `tn-cache` | the cache |

Inventory: [`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4.

## 8. Tests

| Kind | What it holds |
|---|---|
| The page | `fixtures/html/environnement_open_data.html` |
| The reader | the same table as XLSX, XLS and CSV, and fuzzing (`tabular_*` in `fuzz/`) |
| Bad files | damaged, unpacking without end, hostile XLS (#208) |
| Age | a workbook aged with a controlled clock (`tests/conformance/tests/cache_freshness.rs`) |

## 9. Deployment

One static program, over stdio unless told otherwise. It keeps nothing on disk.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
