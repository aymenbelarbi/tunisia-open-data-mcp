# MCP-03 — dataportal.ins.tn National Statistics INS

## 0. Document control
- **MCP name:** tn-ins-mcp
- **Tier:** 1
- **Source portal:** http://dataportal.ins.tn
- **Underlying platform:** Proprietary Prognoz BI/statistics platform
- **Target language:** Rust
- **Dependency model:** Standalone; not CKAN.

## 1. Domain and use cases
The INS portal holds statistical cubes for GDP, employment, population, CPI, trade, SDGs, and related time-series data.

### What this MCP should expose
- Search statistical cubes.
- Enumerate cube dimensions.
- Resolve dimension elements.
- Fetch observations.
- Refresh cached catalogue metadata.

### Primary user questions
- What was GDP from 2014 to 2017?
- Show population by governorate and sex.
- What is the unemployment trend?
- What is CPI for month Y?
- Which source cube covers a given indicator?

### Explicit exclusions
- No write operations.
- No rendered exports.
- No assumption of CKAN semantics.

## 2. Base URLs and endpoints
### Portal roots
- `http://dataportal.ins.tn`
- `http://dataportal.ins.tn/en/API`
- `http://dataportal.ins.tn/en/UserGuide/Download`

### Recognized operation families
- list sources/cubes
- list dimensions for a cube
- resolve dimension elements
- fetch observations

### Endpoint note
The exact wire-level endpoint shapes must be verified from the API page and the reference implementation before coding final request builders.

## 3. Data model
### Core types
- `StatisticalCube`
- `DimensionElement`
- `Observation`
- `Coverage`
- `Attribution`
- `DataResponse`

### Mandatory invariant
Every data-bearing response must include attribution. Do not allow an observation payload without source attribution.

### Normalization rule
Keep declared coverage, actual coverage, and availability flags separate.

## 4. Query patterns
### Three-step chain
1. search cubes
2. resolve dimensions
3. fetch observations

### Fuzzy resolution
Use fuzzy matching for place names and transliteration variance.

### Catalogue vs data split
- Cache catalogue metadata on disk.
- Fetch observations live, with only a short deduplication window.

## 5. Tool definitions
- `searchstatisticalcubes`
- `listcubedimensions`
- `resolvedimensionelement`
- `getobservations`
- `refreshcatalogue`

## 6. Security and rate limiting
- Public keyless source.
- Conservative default rate limit.
- XML parsing must be XXE-safe.
- Validate response structure before mapping.
- Preserve mandatory attribution.

## 7. Error handling
- Empty cube vs no-data cube must be distinguished.
- No-confidence dimension match should return suggestions, not guesses.
- Malformed XML should return structured upstream error.
- Portal downtime should fail clearly and not serve stale observation data silently.

## 8. Rust crate architecture
### Suggested crates
- `tn-ins-mcp`
- `prognoz-client`
- `cataloguecache`
- `fuzzymatch`
- `xmlrequest`
- `xmlresponse`
- `tools/*`

### Environment variables
- `TN_INS_BASE_URL`
- `TN_INS_RPS`
- `TN_INS_CATALOGUE_CACHE_PATH`

## 9. Testing plan
- Fixture tests for XML request/response pairs.
- Parser tests.
- Attribution invariant tests.
- Fuzzy match tests.
- Live integration tests behind a flag.

## 10. Deployment notes
- Static binary.
- stdio default.
- Cache directory required.
- Document first-run cache creation.
