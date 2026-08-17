# MCP-08 — data.industrie.gov.tn Industry, Energy, and Mines Open Data

## 0. Document control
- **MCP name:** tn-industrie-mcp
- **Tier:** 3
- **Source portal:** http://data.industrie.gov.tn
- **Underlying platform:** Not CKAN, and not reachable. Recorded 2026-08-01 as **Drupal 7
  with a dead database**; on **2026-08-17 the cause is no longer observable** — every path
  returns a generic 503 maintenance page with no Drupal fingerprint. See § 5.
- **Target language:** Rust
- **Dependency model:** None — nothing is built against this portal.
- **Spec status:** **PARKED.** Verified unusable 2026-08-01.
- **Supported access path:** the 280 industrie datasets harvested into
  `catalog.data.gov.tn`, served by MCP-01.

## 0.1 Implementation status — 2026-08-03

**No server, and no dedicated tools — but the subject matter is served.** The portal is
dead (`http=000` on every probe, Drupal 7 with a failed database). The question this
section answers is the one that matters: its data is harvested into the national catalog,
so could § 5's four tools be built against *that* instead?

**Measured on `catalog.data.gov.tn`, 2026-08-03:**

| § 5 asked for | Datasets | DataStore-active resources | What the resources actually are |
|---|---|---|---|
| `searchpetroleumcontracts` | 64 | **0** | PDF 174 · XLS 23 · CSV 23 |
| `getenergybalance` | 278 | 4 | PDF 180 · XLS 152 · CSV 69 |
| `getminingproduction` | 276 | 4 | PDF 342 · XLS 155 · CSV 72 |
| `getusefuladdresses` | 53 | 26 | XLS 36 · XLSX 16 · CSV 12 |

The subjects are well represented. **They are almost entirely files, not rows** —
consistent with the national catalog's measured 7.5% DataStore coverage. Petroleum
contracts are 174 PDFs and *zero* queryable resources, so a `searchpetroleumcontracts`
returning rows has nothing to return.

**So these four stay unbuilt, and the generic tools cover them:**
`search_tunisian_open_data` finds the datasets, `read_tabular_resource` reads the XLS and
CSV, and `read_pdf_resource` reads the PDFs — 96% of national-catalog PDFs carry a text
layer, which is what makes the petroleum contracts reachable at all. That tool is in no
spec; it exists because the 419-PDF gap was measured rather than accepted.

**A correction worth recording.** An earlier probe here used `q=petrole OR q=energie` style
queries and reported 0 and 1 datasets, nearly closing this as "no data". CKAN's bare `q`
searches a narrow default field with AND-ish minimum-should-match, so `A OR B` is
**narrower** than `A` alone — `production OR peche` matched 50 on agridata where
`production` alone matched 387. Only `text:`-qualified terms union. The table above uses
`text:petrole OR text:hydrocarbure OR …`.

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

> **Corrected 2026-08-17.** It resolves (`193.95.63.137`) and carries **20** resource URLs,
> not two. Each answers a 301 from `nginx/1.4.6` whose `location` is byte-identical to the
> request — a real loop, verified per-resource rather than at the root.
>
> **And the portal's own failure mode has changed.** It now answers **HTTP 503** on every
> path with an 798-byte generic maintenance page: no `<title>`, no
> `Erreur de la base de données`, none of the Drupal 7 signature headers, and `/robots.txt`
> and `/sitemap.xml` no longer return the Apache 403 that supported "the web server is
> healthy and only the database is broken". The parked decision stands; the diagnosis below
> is dated history that can no longer be re-derived.
> See [`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) § 1.3–1.4.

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
