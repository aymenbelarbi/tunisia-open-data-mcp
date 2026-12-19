# MCP-06 — opendata.interieur.gov.tn Interior Open Data

## 0. Document control
- **MCP name:** tn-interieur-mcp
- **Tier:** 2
- **Source portal:** https://opendata.interieur.gov.tn
- **Underlying platform:** Custom **CakePHP** application on Apache. **Not CKAN.** Confirmed 2026-08-01.
- **Target language:** Rust
- **Dependency model:** `html-crawl` — there is no API to adapt to.
- **Scale:** 210 datasets
- **Spec status:** **BUILT** — `servers/tn-interieur-mcp`, shipped in M5 (issue #33) and in v1.0.0. Five tools: the four below and the generic `search` and `fetch` ([`tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt)).

### 0.1 Implementation status — corrected through 2026-12-18

| Prescribed | Shipped as | Note |
|---|---|---|
| Dataset discovery | `search_interior_datasets` | By title (French or Arabic; an Arabic query is matched against the Arabic titles, returned as `title_ar`), type, category or producing directorate; 25 per page unasked, 200 at most. An `offset` at or past the end is refused as `invalid_arguments` (#154). Returns every filter value the catalogue actually uses. The crawled index is de-duplicated by slug and compared with the total the portal states: `total_in_catalogue` is the rows read, `stated_total` the portal's figure, and a mismatch or a crawl stopped by the listing page cap is a `partial_coverage` caveat with both figures (#340). |
| Dataset detail | `get_interior_dataset` | Metadata plus data tables, column names verbatim. For the datasets whose French page is a placeholder it reads the Arabic page; if that read fails it says so and that a repeated call retries, rather than saying both pages were read (#291). A table longer than `limit` rows (default 1000, at most 5000) is cut and `next_offset` continues it; `table` reads one table by its index (#279). |
| Administrative division reference data | `get_administrative_divisions` | Added 2026-08-17. All 24 governorates with delegation counts, imada counts, delegation names and capital coordinates, joined from four datasets; the result is marked `source.terms.derived` and lists the register ids of the datasets it was joined from. |
| Road accident or safety statistics | **not built** | Re-measured 2026-08-17 across all 210 catalogue titles, matching `{accident, securite routiere, police/garde de la circulation, infractions routieres, accidents routiers}` accent-folded: **41 datasets, 29 of them naming 2013 or earlier, and 2015 is the newest year any title names.** A nationally-named, present-tense tool would answer from a decade-old fragment. Guarded weekly by `the_road_safety_subset_is_still_an_archive_rather_than_a_feed` in `decisions_live.rs`; **re-check trigger:** the newest year moving past 2016. |

**The division tool was refused for two days on a count that was wrong.** The refusal read
*"the subset is two datasets, and neither was sampled"*. Crawling all 21 listing pages on
2026-08-17 found **six** on a strict structural reading and **eight** counting the
municipality directory and the governorate-capital coordinates. Neither figure had a query
or a method beside it, which is why nobody could check it — the argument of #62.

Sampling then produced the constraint the tool is shaped by. Measured, with the query in
each case being *"read the page and sum the count column"*:

| Slug | States | Sums to |
|---|---|---|
| `delegations-par-gouvernorats-de-la-republique` | delegations by name, per governorate | **264**, and it names 264 |
| `nombre-de-delegations-par-gouvernorat` | delegation counts | **274** |
| `nombre-de-secteurs-par-gouvernorat` | imada counts | **2,084** |
| `coordonnees-des-chefs-lieux-…` | 24 capitals with coordinates | — |

The two delegation datasets differ in **eight governorates**, always in the same direction:
Gafsa +2, Kairouan +2, Gabès +1, Kébili +1, Kef +1, Sidi Bouzid +1, Tataouine +1, Tozeur +1.
A third source agrees with 274 — `secteurs-territoriaux-par-gouvernorat-et-delegation` has
one row per delegation and 274 of them — but only on its **Arabic** page.

So the tool returns both figures with the dataset that states each, and never picks one. A
`get_administrative_divisions` answering "264 delegations" would be 4% wrong against the
portal's own other dataset, silently, which is the failure the original "no sample" worry
was gesturing at, reached from the opposite direction.

**The two-week gap between spec and server was our fault, not the portal's.** This block
previously read *"transport failure after five attempts"* and cited `RECON-2026-08.md`
§ 6.2 as evidence the portal had stopped answering. It had not. This client was rejecting
the certificate: the leaf `CN=*.interieur.gov.tn` is issued by the Sectigo intermediate
already vendored for `*.data.gov.tn`, and only the mapping in `TlsProfile::for_host` was
missing. Measured 2026-08-15 — on `Standard` the client gets `UnknownIssuer`, on `Pinned`
the listing page returns 51,946 bytes.

The generic `search` matches French titles, categories and producers and, for an Arabic-script query,
the Arabic titles (#291); `fetch` reads one dataset by an id from `search`, refuses an id that was guessed,
and dates its answer from the cached crawl (#159).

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

### Dataset detail pages
`/fr/catalog/<slug>` and `/ar/catalog/<slug>` are the same dataset; the slug is the key. An unknown slug
answers HTTP 200 with the home page, so the route is checked on every response and a slug the portal does
not know is refused (`crates/tn-html-crawl/src/interieur.rs`). The guessed `/fr/datas/view/…` pattern did
not exist.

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
- Rate limit 5 req/s, burst 10, the conservative default for a host that was not measured (`crates/tn-http/src/rate.rs`).
- Outbound host: `opendata.interieur.gov.tn`, in the compiled allowlist (`crates/tn-http/src/allowlist.rs`); the certificate needs the pinned Sectigo intermediate.
- Unstable backend: fail closed. A slug it does not know, or a page that is the home page, is an error, never an empty answer.

## 7. Error handling
- No silently invented schemas: tables come back with the portal's own column names.
- A source dataset that does not answer, or answers with a page whose shape changed, is named with the reason (`sources_unavailable` on `get_administrative_divisions`) and its totals are absent, not zero; the others still join (#279). A governorate whose parsed delegation names do not number the count its dataset states is named in a caveat.
- Surface backend uncertainty explicitly: coverage dates are returned with every result.

## 8. Rust crate architecture
- `tn-interieur-mcp`
- `tn-html-crawl` (shared) — the only access path; the tools are `#[tool]` methods in `crates/tn-html-crawl/src/interieur_server.rs`
- `tn-cache` (shared) — the crawled index is held 12 hours with 12 hours of grace, and dataset pages up to 256 entries within a 256 MiB budget ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4); it is read when first needed, not on a schedule

There is no CKAN adapter for this portal.

## 9. Testing plan
- Parser tests over the recorded listing, detail, soft-404 and placeholder pages (`crates/tn-html-crawl/fixtures/`).
- A conformance test that fails if the crawler can reach the rating route (`read_only.rs`), and the weekly road-safety check in `decisions_live.rs`.
- Live tests behind the `live-tests` feature.

## 10. Deployment notes
- Static binary.
- stdio default.
- No fallback adapter exists.
