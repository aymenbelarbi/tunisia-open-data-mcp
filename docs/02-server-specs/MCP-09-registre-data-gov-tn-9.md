# MCP-09 — registre.data.gov.tn Public Data Inventory Register

## 0. Document control
- **MCP name:** tn-registre-mcp
- **Tier:** 3
- **Source portal:** https://registre.data.gov.tn
- **Underlying platform:** Inventory/register web application with CKAN mirror support
- **Target language:** Rust
- **Dependency model:** Mostly metadata-driven, may rely on CKAN mirror data for structured access.

## 1. Domain and use cases
The register tracks metadata about public datasets: title, theme, source, collection period, frequency, and status.

### What this MCP should expose
- List registered datasets.
- Filter by status or theme.
- Retrieve dataset inventory metadata.
- Cross-reference inventory entries with CKAN datasets.

### Primary user questions
- What datasets exist in the public inventory?
- Which are open?
- Which datasets are yearly or periodic?
- Which datasets relate to health, transport, agriculture, or other themes?

### Explicit exclusions
- No assumption that the register provides a polished JSON API.
- No write operations.
- No invention of unavailable dataset content.

## 2. Base URLs and endpoints
### Register roots
- `https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees`
- `https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees?status=open`
- dataset detail pages under `/fr/inventaire/jeu-de-donnees/...`

### Retrieval model
- Primary access is HTML browsing.
- Secondary access may be via CKAN-published inventory files.

## 3. Data model
### Core types
- `InventoryEntry`
- `InventoryStatus`
- `InventoryTheme`
- `InventoryCoverage`

### Mapping rule
Inventory entries should be normalized into a local model and cross-linked to portal datasets where possible.

## 4. Query patterns
- Filter inventory listings.
- Resolve metadata from detail pages.
- Summarize by theme, status, and periodicity.

## 5. Tool definitions
- `listpublicdatasets`
- `getdatasetinventorydetails`
- `searchinventorybytheme`
- `listopeninventories`

## 6. Security and rate limiting
- Public read-only source.
- Conservative crawl rates.
- Cache inventory pages locally.
- Restrict outbound requests to the register and its documented data.gov.tn mirror surfaces.

## 7. Error handling
- Missing pages or stale entries should be reported clearly.
- Inventory cross-reference misses should not be fabricated.
- HTML shape changes should surface as parsing warnings.

## 8. Rust crate architecture
- `tn-registre-mcp`
- `inventorycrawl.rs`
- `cataloguecache.rs`
- `tools/*`
- optional mirror ingestion from `data.gov.tn`

## 9. Testing plan
- HTML parsing tests.
- Inventory filter tests.
- Mirror cross-reference tests.
- Live smoke tests.

## 10. Deployment notes
- Static binary.
- stdio default.
- Local cache directory recommended.
