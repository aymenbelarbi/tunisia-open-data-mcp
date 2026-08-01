# MCP-08 — data.industrie.gov.tn Industry, Energy, and Mines Open Data

## 0. Document control
- **MCP name:** tn-industrie-mcp
- **Tier:** 3
- **Source portal:** http://data.industrie.gov.tn
- **Underlying platform:** **Drupal 7 with a dead database.** Not CKAN, and not reachable.
- **Target language:** Rust
- **Dependency model:** None — nothing is built against this portal.
- **Spec status:** **PARKED.** Verified unusable 2026-08-01.
- **Supported access path:** the 280 industrie datasets harvested into
  `catalog.data.gov.tn`, served by MCP-01.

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
### Status: dead

`http://data.industrie.gov.tn` resolves to 193.95.68.142 and returns **HTTP 500 on every
path** — `/`, `/index.php`, `/fr`, `/dataset`, `/user/login`, `/core/CHANGELOG.txt`, and
all three CKAN prefixes — with an identical 276-byte body:

```html
<title>Erreur de la base de données</title>
<h1>Erreur lors de la connexion à la base de données</h1>
```

### It was never CKAN

Response headers carry Drupal 7's signature — `expires: Wed, 11 Jan 1984 05:00:00 GMT`,
`cache-control: no-cache, must-revalidate, max-age=0`, `pragma: no-cache`, plus duplicated
`x-frame-options` / `x-content-type-options` / `x-xss-protection`. CKAN (Python/WSGI)
never emits these. So the "likely CKAN" premise was wrong independently of the outage,
and the backend-detection design in this spec has nothing to detect.

### The failure is persistent, not transient

Three consecutive attempts returned 500. `/robots.txt` and `/sitemap.xml` return a normal
Apache **403**, so the web server is healthy and only the application's database backend
is broken. `https://` resets the connection. `www.data.industrie.gov.tn` is NXDOMAIN.
The sibling `http://www.industrie.gov.tn/` returns **503**, suggesting wider trouble.
`catalog.industrie.gov.tn` — seen in two harvested resource URLs — does not resolve.

### Re-check trigger

If `http://data.industrie.gov.tn/` ever returns anything other than the database error
page, re-run reconnaissance and decide deliberately whether a dedicated server is
warranted, given that MCP-01 already serves this portal's content.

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
