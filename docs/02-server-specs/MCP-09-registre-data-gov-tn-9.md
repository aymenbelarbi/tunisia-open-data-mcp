# MCP-09 — registre.data.gov.tn Public Data Inventory Register

## 0. Document control
- **MCP name:** tn-registre-mcp
- **Tier:** 3
- **Source portal:** https://registre.data.gov.tn
- **Underlying platform:** **Django** application (backend domain `datasetregister.gov.tn`). No API.
- **Target language:** Rust
- **Dependency model:** `html-crawl` — scraping is the only access path.
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`
- **Scale:** **6 entries, 3 of them test records, 0 open.** Lowest priority in the family.
- **Spec status:** **NO SERVER BUILT**, and none ships as of v1.1.0. The host answers about one
  request in five (re-measured 2026-08-17: flaky, not absent; HTTP 502 again in the weekly run of
  2026-12-11), as `RECON-2026-08.md` § 6.2 and `REVERIFY-2026-08-17.md` § 1.5 record. Tracked in issue
  #34. Even reachable, three usable records would not justify a binary. The spec below is design intent.
  The host is in the compiled allowlist (`crates/tn-http/src/allowlist.rs`) and its client retries eight
  times (`RetryPolicy::for_host` in `crates/tn-http/src/retry.rs`), because the 502 pages come in bursts.

## 1. Domain and use cases

**Read the content volume before building this.** The register is *not a data catalog* —
it is an inventory of **not-yet-open** data with an opening-request workflow. As of
2026-08-01 it holds **6 entries**, of which **3 are obvious test records**
(`jeu de données de test`, `jeu de données numéro 4`, `jeu de données n°2`). The three
real entries are health datasets: `Surveillance COVID-19`, the Hepatitis C elimination
plan, and a West Nile Virus early-warning system. **`?status=open` returns zero results**,
consistent with detail pages showing `Donnée non ouverte`.

**Recommendation:** do not build a dedicated binary for six records. Expose the register
as a thin metadata tool on the bundled server, and revisit if the inventory grows.
*(Superseded: nothing was built; see § 8. The inventory is asked for weekly by
`registre_still_lists_nothing_open_and_almost_nothing_at_all` in `parked_live.rs`. Registre
answers about one week in five; a week it does not is skipped, and an answer the check
cannot read fails it.)*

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
### Verified routes
- `/` → 302 → `/fr/`
- `/fr/inventaire/jeux-de-donnees` → 200, 129,747 bytes, **6 entries, single page (`1/1`)**
- `/fr/inventaire/jeu-de-donnees/<id>/<slug>` — real examples: `/187/surveillance-covid-19`,
  `/156/jeu-de-donnees-de-test`, `/77/jeu-de-donnees-numero-4`, `/2/jeu-de-donnees-ndeg2`
- Query params that exist: `?status=`, `?organisme_id=<n>`, `?theme_nat=<n>`

### There is no API
`/api`, `/api/`, `/data.json`, `/catalog.json`, `/api/3/action/status_show` and `/fr/api`
all return 404 HTML. No `fetch`/XHR endpoints appear in the inline JS and there is no
`__NEXT_DATA__`. Scraping is the only option.

### TLS
This host is `*.data.gov.tn` and therefore has the **same broken certificate chain** as
MCP-01 — it needs the pinned Sectigo intermediate. See MCP-01 §2 and
`docs/07-reference/RECON-2026-08.md` §2.2.

### HTML structure
Each entry is a `<div class="data__card">` containing `data__card-info`,
`dataset__title` and `date`, wrapped in `item_in unlock`.

Detail pages expose: Producteur, Description, Mots clés, **Statut d'ouverture**, the count
of opening-priority requests, then a "Métadonnées avancées" table with Périodicité, Année
première collecte, Année de fin, Précision de la source, Thème organisation, Thème
national, Couverture géographique.

### Corrections to earlier assumptions
- **`?page=2` returns 404.** Pagination is not `?page=`; with a single page there is
  nothing to page.
- **`?status=open` yields zero datasets** (200, 53,460 bytes, no cards) — it "works" but
  the register contains no open data.
- There is no CKAN-published inventory mirror; that secondary access path does not exist.

### Reliability
The host returned a branded 502 "Service indisponible" page on ~10 consecutive attempts
before recovering. Aggressive retry with backoff is mandatory: the shared client allows this host eight
attempts under a 20-second backoff ceiling.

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

> **None of this was built, and the names below exist nowhere in the tree.** No
> `tn-registre-mcp`, no `inventorycrawl.rs`, no `cataloguecache.rs`. The decision not to
> build is recorded in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) § MCP-09 with
> its reopening condition — *revisit when `?status=open` returns a non-zero count, or the
> inventory passes roughly fifty non-test entries* — and both are one request to check,
> attempted weekly by `registre_still_lists_nothing_open_and_almost_nothing_at_all` in
> `parked_live.rs`. Registre answers about one week in five, so most weeks the check is
> skipped.
> Kept because the plan is part of the record; it describes nothing that exists.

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
