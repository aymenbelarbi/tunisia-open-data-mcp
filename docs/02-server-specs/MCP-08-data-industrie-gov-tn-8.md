# MCP-08 — data.industrie.gov.tn Industry, Energy, and Mines Open Data

## 0. Document control
- **MCP name:** tn-industrie-mcp
- **Tier:** 3
- **Source portal:** http://data.industrie.gov.tn
- **Underlying platform:** Likely CKAN, but endpoint confirmation is still required.
- **Target language:** Rust
- **Dependency model:** Conditional CKAN adapter with backend detection.

## 1. Domain and use cases
The industry portal publishes energy, mining, petroleum, industrial infrastructure, and useful-address data.

### What this MCP should expose
- Dataset discovery.
- Theme-aware search.
- Energy balance and mining summaries.
- Useful address lookup.
- Generic catalog access if CKAN is confirmed.

### Primary user questions
- What oil-contract datasets exist?
- What is the energy balance for year X?
- What phosphate or mining datasets exist?
- What useful contacts are published?

### Explicit exclusions
- No real-time energy market data.
- No unrelated investment portal integration.
- No write operations.

## 2. Base URLs and endpoints
### Portal root
- `http://data.industrie.gov.tn`

### Reconnaissance requirement
- Confirm the API path prefix before enabling any tool that assumes CKAN.
- Verify the theme taxonomy against the live catalog if the API exists.

## 3. Data model
### If CKAN is confirmed
Reuse CKAN shared types.

### Normalized domain types
- `PetroleumContract`
- `EnergyBalanceRecord`
- `MiningProductionRecord`
- `UsefulAddress`

## 4. Query patterns
- Favor generic catalog tools.
- Limit bespoke normalization to the highest-value themes.
- Use theme counts as validation if the API is confirmed.

## 5. Tool definitions
- `searchpetroleumcontracts`
- `getenergybalance`
- `getminingproduction`
- `getusefuladdresses`
- generic CKAN discovery tools if verified

## 6. Security and rate limiting
- Conservative request rate.
- Restrict outbound host to data.industrie.gov.tn.
- Prefer fail-closed behavior if backend detection fails.

## 7. Error handling
- If the API prefix is wrong or unverified, fail fast.
- If the portal is not CKAN, keep the MCP disabled or limited.
- Do not fabricate counts or schemas.

## 8. Rust crate architecture
- `tn-industrie-mcp`
- `backenddetect.rs`
- `resourcemap.rs`
- `tools/*`
- feature-flagged CKAN adapter

## 9. Testing plan
- Prefix detection tests.
- Theme count validation tests.
- Generic contract tests if CKAN is confirmed.
- Feature-gated live tests.

## 10. Deployment notes
- Static binary.
- stdio default.
- Reconnaissance at startup.
