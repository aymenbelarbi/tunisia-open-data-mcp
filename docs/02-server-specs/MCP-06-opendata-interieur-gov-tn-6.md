# MCP-06 — opendata.interieur.gov.tn Interior Open Data

## 0. Document control
- **MCP name:** tn-interieur-mcp
- **Tier:** 2
- **Source portal:** https://opendata.interieur.gov.tn
- **Underlying platform:** Custom **CakePHP** application on Apache. **Not CKAN.** Confirmed 2026-08-01.
- **Target language:** Rust
- **Dependency model:** `html-crawl` — there is no API to adapt to.
- **Scale:** 210 datasets
- **Spec status:** **BUILT** — `servers/tn-interieur-mcp`, shipped in M5 (issue #33).

### 0.1 Implementation status

| Prescribed | Shipped as | Note |
|---|---|---|
| Dataset discovery | `search_interior_datasets` | By title, type, category or producing directorate. Returns every filter value the catalogue actually uses. |
| Dataset detail | `get_interior_dataset` | Metadata plus data tables, column names verbatim. |

**The two-week gap between spec and server was our fault, not the portal's.** This block
previously read *"transport failure after five attempts"* and cited `RECON-2026-08.md`
§ 6.2 as evidence the portal had stopped answering. It had not. This client was rejecting
the certificate: the leaf `CN=*.interieur.gov.tn` is issued by the Sectigo intermediate
already vendored for `*.data.gov.tn`, and only the mapping in `TlsProfile::for_host` was
missing. Measured 2026-08-15 — on `Standard` the client gets `UnknownIssuer`, on `Pinned`
the listing page returns 51,946 bytes.

Two behaviours of this portal are load-bearing and documented where they are handled: it
resets HEAD requests, so probing uses GET throughout (`crates/tn-http/src/client.rs`), and
at least one of its GET paths records a dataset rating, so the crawler must never follow
it (`tests/conformance/tests/read_only.rs`).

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
- `https://opendata.interieur.gov.tn/` — 200 `text/html`, `Server: Apache`, PHP session
  cookie `data-mi-cookie`. Arabic-first (`<html lang="ar">`), title
  «موقع البيانات المفتوحة لوزارة الداخلية». TLS is valid.

### There is no API — this is settled
`/api/3/action/status_show` → **404 HTML**. `/data.json` → **404**. No DKAN or Drupal
markers (no `/sites/`, no `/core/`, no generator meta). The reconnaissance requirement in
the previous version of this spec is now closed: **scraping is the only option.**

### Verified routes (CakePHP named parameters)
```
/fr/datas/index                                          listing
/fr/datas/index/page:2/sort:Data.created/direction:desc  pagination + sort
/fr/datas/index/type:11                                  facet
/fr/datas/index/categorie:7                              facet
```

- **210 datasets**, 21 pages of 10 — the page states
  "Page 1 sur 21, affichage de 10 enregistrement(s) sur 210".
- Facets `type:1..11`, `categorie:1..11`. Sortable on `type_id`, `categorie_id`, `vues`,
  `notes`, `created`, `modified`, `source_id`.
- Listing markup: `<div class="datas index">` wrapping `<table class="table border-top">`.

### Reliability constraints
DNS round-robins three IPs (196.203.196.30, 196.203.66.252, 193.95.69.66) with
intermittent TCP resets. **HEAD requests are reset — use GET.** Retry with backoff is
mandatory, not optional.

### Still UNKNOWN
The dataset detail-page URL pattern. Row links did not match the guessed
`/fr/datas/view/…`; extract a real row link from the listing before building the detail
fetcher.

## 3. Data model
CKAN models do not apply. Use a conservative, source-specific model derived from the
listing table and detail pages, and keep the adapter narrow. Content is road safety,
administrative divisions, municipal and regional data.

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
- `html-crawl` (shared) — the only access path
- `cache` (shared) — cache the crawled index; refresh on a schedule
- `tools/*`

There is no CKAN adapter for this portal.

## 9. Testing plan
- Backend verification tests.
- Smoke tests for discovery pages.
- Conditional live tests if an API is confirmed.

## 10. Deployment notes
- Static binary.
- stdio default.
- Explicit feature flag for any fallback adapter.
