# MCP-06 — opendata.interieur.gov.tn Interior Open Data

## 0. Document control
- **MCP name:** tn-interieur-mcp
- **Tier:** 2
- **Source portal:** https://opendata.interieur.gov.tn
- **Underlying platform:** Likely CKAN, but not fully confirmed in the spec-writing stage.
- **Target language:** Rust
- **Dependency model:** Prefer `tn-ckan-client` if CKAN is confirmed; otherwise keep a fallback adapter boundary.

## 1. Domain and use cases
The interior ministry portal contains road safety, administrative division, municipal, regional, and mapping data.

### What this MCP should expose
- Dataset discovery.
- Administrative division reference data.
- Road accident or safety statistics.
- Map and municipal reference tools where available.

### Primary user questions
- What administrative divisions exist?
- What road safety data is published?
- What datasets relate to municipalities or regional activity?

### Explicit exclusions
- No assumption of a stable public JSON API until confirmed.
- No write operations.
- No fabrication of unavailable data.

## 2. Base URLs and endpoints
### Portal root
- `https://opendata.interieur.gov.tn/`

### Reconnaissance requirements
- Confirm whether the portal exposes CKAN Action API endpoints.
- If yes, test the action path and catalog shape.
- If not, treat the server as a lower-confidence adapter that may rely on the national catalog mirror.

## 3. Data model
### If CKAN is confirmed
Reuse the standard CKAN models.

### If not confirmed
Use a conservative, source-specific model for administrative reference data and keep the adapter narrow.

## 4. Query patterns
- Start with catalog discovery.
- Confirm resource and schema availability before adding domain tools.
- Do not expose a rich tool surface until the backend is verified.

## 5. Tool definitions
- Minimal discovery tools.
- Administrative division lookup.
- Road safety dataset lookup, only if confirmed.

## 6. Security and rate limiting
- Public read use only.
- Conservative rate limits.
- Outbound host allowlist fixed to the portal domain if direct integration is used.
- If the backend proves unstable, prefer fail-closed behavior over guesswork.

## 7. Error handling
- No silently invented schemas.
- If verification fails, return a clearly disabled or limited-capability mode.
- Surface backend uncertainty explicitly.

## 8. Rust crate architecture
- `tn-interieur-mcp`
- optional `ckan-adapter`
- optional fallback `web-scrape` adapter only if necessary
- `tools/*`

## 9. Testing plan
- Backend verification tests.
- Smoke tests for discovery pages.
- Conditional live tests if an API is confirmed.

## 10. Deployment notes
- Static binary.
- stdio default.
- Explicit feature flag for any fallback adapter.
