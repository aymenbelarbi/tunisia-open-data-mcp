# MCP-09 — registre.data.gov.tn Public Data Inventory Register

`registre.data.gov.tn` lists public data that is not open yet. No program reads it: it holds 6 entries, 3 of them
tests and none open (2026-08-01), and it answers about one request in five. This page says what it holds, and
what would reopen the decision.

![Once a week the check asks registre.data.gov.tn for the inventory, with and without status=open. If the host does not answer, which happens most weeks, the week is skipped and proves nothing. If it answers with a page the check cannot read, the check fails. If it answers, the check fails when any entry is open or when the inventory nears fifty entries, because that fires the reopening condition. Otherwise the register stays unbuilt.](../assets/diagrams/registre-weekly-check.svg)

| | |
|---|---|
| Portal | https://registre.data.gov.tn |
| Platform | A Django application (backend domain `datasetregister.gov.tn`). No API. |
| Program | None. The name `tn-registre-mcp` was planned and exists nowhere in the tree |
| Dependency model | `html-crawl`: scraping is the only access path |
| Endpoints verified | 2026-08-01, see `docs/07-reference/RECON-2026-08.md` |
| Scale | 6 entries, 3 of them test records, 0 open |
| Status | No program (#34). It answers about one request in five: HTTP 502 on 2026-12-11 and 2026-12-21 (`RECON-2026-08.md` § 6.2, `REVERIFY-2026-08-17.md` § 1.5). Three usable records would not justify a program anyway |
| Client | The host is in the compiled allowlist (`crates/tn-http/src/allowlist.rs`) and its client retries eight times (`RetryPolicy::for_host` in `crates/tn-http/src/retry.rs`), because the 502 pages come in bursts |

## Contents

- [1. What the register holds](#1-what-the-register-holds)
- [2. The portal and its endpoints](#2-the-portal-and-its-endpoints)
- [3. The decision not to build](#3-the-decision-not-to-build)
- [4. What the original spec planned](#4-what-the-original-spec-planned)

## 1. What the register holds

![One bar for the 6 entries of the register on 1 August 2026. 3 are test records. 3 are real, all on health: COVID-19, hepatitis C and West Nile virus. None of the 6 is open.](../assets/diagrams/registre-entries.svg)

| Entry | |
|---|---|
| Real | `Surveillance COVID-19`, the plan to end hepatitis C, and an early warning of West Nile virus |
| Test | `jeu de données de test`, `jeu de données numéro 4`, `jeu de données n°2` |

It is not a catalogue: it describes data that is not open, and lets people ask for it. `?status=open` returns
nothing, and each page says `Donnée non ouverte`.

## 2. The portal and its endpoints

### Verified routes

| Address | Answer |
|---|---|
| `/` | 302 to `/fr/` |
| `/fr/inventaire/jeux-de-donnees` | 200, 129,747 bytes, 6 entries on one page (`1/1`) |
| `/fr/inventaire/jeu-de-donnees/<id>/<slug>` | one entry: `/187/surveillance-covid-19`, `/156/jeu-de-donnees-de-test`, `/77/jeu-de-donnees-numero-4`, `/2/jeu-de-donnees-ndeg2` |
| `?status=`, `?organisme_id=<n>`, `?theme_nat=<n>` | filters |
| `?status=open` | 200, 53,460 bytes, no entry |
| `?page=2` | 404: there is one page |

### There is no API

`/api`, `/api/`, `/data.json`, `/catalog.json`, `/api/3/action/status_show` and `/fr/api` answer 404, and the pages
call no address of their own. Reading the pages is the only way. The national catalogue holds no copy.

### TLS

The same faulty chain as MCP-01 (§ 2), so the same pinned intermediate (`docs/07-reference/RECON-2026-08.md` §2.2).

### HTML structure

![A class diagram. The list page holds Entry cards with a title, a date, and an address made of a number and a slug. Each entry has one detail page: producer, description, keywords, opening status, the count of requests to open it, how often it is updated, first and last year, themes and area covered.](../assets/diagrams/registre-entry-type.svg)

An entry in the list is a `<div class="data__card">` with `data__card-info`, `dataset__title` and `date`, inside
`item_in unlock`. On its page the last rows stand in a table, "Métadonnées avancées".

### Reliability

It answered 502 "Service indisponible" about ten times before it answered. The shared client tries this host eight
times, and waits up to 20 seconds between tries.

## 3. The decision not to build

Six records do not need a program ([`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) § MCP-09).

| Revisit | How it is watched, each week |
|---|---|
| when `?status=open` returns an entry | `registre_still_lists_nothing_open_and_almost_nothing_at_all` in `parked_live.rs` |
| when it passes about fifty entries that are not tests | `registre_still_lists_nothing_open_and_almost_nothing_at_all` |

A week without an answer proves nothing and is skipped. An answer the check cannot read is a failure.

## 4. What the original spec planned

| Planned | |
|---|---|
| Tools | `listpublicdatasets`, `getdatasetinventorydetails`, `searchinventorybytheme`, `listopeninventories`, on the bundled server |
| Records | `InventoryEntry`, `InventoryStatus`, `InventoryTheme`, `InventoryCoverage`, linked to the datasets of the portals |
| Limits | public and read-only, a low rate, a cache of pages, no other host |
| In doubt | a missing page or a changed form is a warning; a link that is not found is never made up |

None of it was built: there is no `tn-registre-mcp`.
