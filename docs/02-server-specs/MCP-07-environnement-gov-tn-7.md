# MCP-07 — environnement.gov.tn Environment Open Data

## 0. Document control
- **MCP name:** tn-environnement-mcp
- **Tier:** 3
- **Source portal:** https://www.environnement.gov.tn/open-data
- **Underlying platform:** File-based open-data publication plus inventories
- **Target language:** Rust
- **Dependency model:** Separate ETL-oriented adapter, not a standard CKAN client.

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
### Confirmed portal roots
- `https://www.environnement.gov.tn/open-data`
- selected file URLs under `https://www.environnement.gov.tn/fileadmin/Contenu/Open-Data/...`

### Retrieval model
- Primarily HTML page discovery plus file downloads.
- ETL ingestion into local storage is the recommended runtime strategy.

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
