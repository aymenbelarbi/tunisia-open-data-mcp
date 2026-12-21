# MCP-09 — registre.data.gov.tn Public Data Inventory Register

No program reads registre.data.gov.tn: no server is built and no release ships one. The register
holds 6 entries, 3 of them test records and 0 open (2026-08-01), and the host answers about one
request in five. It is an inventory of data that is not yet open, and no mirror of it exists in
the national catalog. This page tells a reviewer or contributor
what the register publishes, which endpoints were verified, why nothing is built, and the
condition that reopens the decision.

![Once a week the check asks registre.data.gov.tn for the inventory, with and without status=open. If the host does not answer, which happens most weeks, the week is skipped and proves nothing. If it answers with a page the check cannot read, the check fails. If it answers, the check fails when any entry is open or when the inventory nears fifty entries, because that fires the reopening condition. Otherwise the register stays unbuilt.](../assets/diagrams/registre-weekly-check.svg)

| | |
|---|---|
| Portal | https://registre.data.gov.tn |
| Platform | A Django application (backend domain `datasetregister.gov.tn`). No API. |
| Program | None. The name `tn-registre-mcp` was planned and exists nowhere in the tree |
| Dependency model | `html-crawl`: scraping is the only access path |
| Endpoints verified | 2026-08-01, see `docs/07-reference/RECON-2026-08.md` |
| Scale | 6 entries, 3 of them test records, 0 open |
| Status | No server built, tracked in issue #34. The host answers about one request in five (re-measured 2026-08-17: flaky, not absent; HTTP 502 again in the weekly run of 2026-12-11 and on 2026-12-21), as `RECON-2026-08.md` § 6.2 and `REVERIFY-2026-08-17.md` § 1.5 record. Even reachable, three usable records would not justify a binary |
| Client | The host is in the compiled allowlist (`crates/tn-http/src/allowlist.rs`) and its client retries eight times (`RetryPolicy::for_host` in `crates/tn-http/src/retry.rs`), because the 502 pages come in bursts |

## Contents

- [1. What the register holds](#1-what-the-register-holds)
- [2. The portal and its endpoints](#2-the-portal-and-its-endpoints)
- [3. The decision not to build](#3-the-decision-not-to-build)
- [4. What the original spec planned](#4-what-the-original-spec-planned)

## 1. What the register holds

Read the content volume before building anything. The register is not a data catalog: it is an
inventory of not-yet-open data with an opening-request workflow. As of 2026-08-01 it holds 6
entries, of which 3 are obvious test records (`jeu de données de test`,
`jeu de données numéro 4`, `jeu de données n°2`). The three real entries are health datasets:
`Surveillance COVID-19`, the Hepatitis C elimination plan, and a West Nile Virus early-warning
system.

`?status=open` returns zero results, which agrees with the detail pages showing
`Donnée non ouverte`. The register tracks metadata about public datasets: title, theme, source,
collection period, frequency and status.

The questions it would answer are which datasets exist in the public inventory, which are open,
which are yearly or periodic, and which relate to health, transport, agriculture or other
themes. It makes no assumption that the register provides a polished JSON API, has no write
operations, and invents no dataset content.

## 2. The portal and its endpoints

### Verified routes

- `/` answers 302 to `/fr/`.
- `/fr/inventaire/jeux-de-donnees` answers 200, 129,747 bytes, 6 entries on a single page
  (`1/1`).
- `/fr/inventaire/jeu-de-donnees/<id>/<slug>` is a detail page. Real examples:
  `/187/surveillance-covid-19`, `/156/jeu-de-donnees-de-test`, `/77/jeu-de-donnees-numero-4`,
  `/2/jeu-de-donnees-ndeg2`.
- The query parameters that exist are `?status=`, `?organisme_id=<n>` and `?theme_nat=<n>`.

Two earlier assumptions were wrong. `?page=2` returns 404, so pagination is not `?page=`, and
with a single page there is nothing to page. `?status=open` yields zero datasets (200, 53,460
bytes, no cards): it works, but the register contains no open data. There is also no
CKAN-published inventory mirror; that secondary access path does not exist.

### There is no API

`/api`, `/api/`, `/data.json`, `/catalog.json`, `/api/3/action/status_show` and `/fr/api` all
return 404 HTML. No `fetch` or XHR endpoints appear in the inline JS and there is no
`__NEXT_DATA__`. Scraping is the only option.

### TLS

The host is `*.data.gov.tn` and has the same broken certificate chain as MCP-01, so it needs the
pinned Sectigo intermediate. See MCP-01 §2 and `docs/07-reference/RECON-2026-08.md` §2.2.

### HTML structure

Each entry is a `<div class="data__card">` containing `data__card-info`, `dataset__title` and
`date`, wrapped in `item_in unlock`.

Detail pages expose Producteur, Description, Mots clés, Statut d'ouverture and the count of
opening-priority requests. A "Métadonnées avancées" table follows with Périodicité, Année
première collecte, Année de fin, Précision de la source, Thème organisation, Thème national and
Couverture géographique.

### Reliability

The host returned a branded 502 "Service indisponible" page on about 10 consecutive attempts
before recovering. Retry with backoff is mandatory: the shared client allows this host eight
attempts under a 20-second backoff ceiling.

## 3. The decision not to build

Do not build a dedicated binary for six records. The decision is recorded in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) § MCP-09 with its reopening condition:
revisit when `?status=open` returns a non-zero count, or the inventory passes roughly fifty
non-test entries. Both are one request to check.
`registre_still_lists_nothing_open_and_almost_nothing_at_all` in `parked_live.rs` attempts that
request weekly. The registre answers about one week in five, so most weeks the check is
skipped: a week the host does not answer is skipped, and a fired condition or an answer the
check cannot read fails the check.

## 4. What the original spec planned

The original spec recommended a thin metadata tool on the bundled server instead of a binary,
and named four tools: `listpublicdatasets`, `getdatasetinventorydetails`,
`searchinventorybytheme` and `listopeninventories`. They would list registered datasets, filter
by status or theme, retrieve inventory metadata, and cross-reference entries with CKAN
datasets. The plan modelled the data as `InventoryEntry`, `InventoryStatus`, `InventoryTheme`
and `InventoryCoverage`, normalized into a local model and cross-linked to portal datasets where
possible, and queried by filtering inventory listings, resolving metadata from
detail pages and summarizing by theme, status and periodicity.

It planned a public read-only source, conservative crawl rates, a local cache of inventory pages,
and outbound requests restricted to the register and its documented data.gov.tn mirror surfaces.
Missing pages, stale entries and HTML shape changes were to be reported as warnings, and
inventory cross-reference misses never fabricated. The tests were to be HTML parsing, inventory
filter, mirror cross-reference and live smoke tests, in a static binary on stdio with a local
cache directory.

None of it was built. There is no `tn-registre-mcp` crate in the tree.
