# MCP-06 — opendata.interieur.gov.tn Interior Open Data

`opendata.interieur.gov.tn` is the open-data portal of the Ministry of the Interior: governorates and
delegations, municipalities, road safety and maps. It has no API, so `tn-interieur-mcp` reads its pages. This
page is for a reviewer or a contributor; its measurements are from 2026-08-01 to 2026-08-17.

![The assistant calls a tool of tn-interieur-mcp. The tool reads the crawled index or a dataset page from the cache. When the cache has nothing fresh, the crawler fetches the page from opendata.interieur.gov.tn with a GET request through the HTTP client, which checks the allowlist, limits the rate and retries with backoff. The crawler parses the HTML and refuses a page that is the home page instead of the dataset.](../assets/diagrams/interieur-read-path.svg)

| | |
|---|---|
| Portal | https://opendata.interieur.gov.tn |
| Platform | A custom CakePHP application on Apache. Not CKAN. Confirmed 2026-08-01. |
| Program | `tn-interieur-mcp`, in `servers/tn-interieur-mcp`, in release since v0.7.0 (issue #33) |
| Dependency model | `html-crawl`: the portal has no API to adapt to |
| Scale | 210 datasets |
| Tools | `search_interior_datasets`, `get_interior_dataset`, `get_administrative_divisions`, and the generic `search` and `fetch` ([`tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt)) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. The portal and its endpoints](#2-the-portal-and-its-endpoints)
- [3. The tools](#3-the-tools)
- [4. Why there are two delegation counts](#4-why-there-are-two-delegation-counts)
- [5. Road safety statistics are not built](#5-road-safety-statistics-are-not-built)
- [6. Limits and security](#6-limits-and-security)
- [7. Errors](#7-errors)
- [8. Code layout](#8-code-layout)
- [9. Tests](#9-tests)
- [10. Deployment](#10-deployment)

## 1. Who asks what

| A user asks | The tool |
|---|---|
| Which governorates, delegations and sectors exist? | `get_administrative_divisions` |
| What is published about municipalities, regions or road safety? | `search_interior_datasets` |
| What does this dataset hold? | `get_interior_dataset` |

It writes nothing, and adds nothing the portal does not publish.

## 2. The portal and its endpoints

### Portal root

| | |
|---|---|
| `https://opendata.interieur.gov.tn/` | 200 `text/html`, `Server: Apache`, a PHP session cookie `data-mi-cookie` |
| Language | Arabic first (`<html lang="ar">`): «موقع البيانات المفتوحة لوزارة الداخلية» |
| TLS | valid, with one certificate more (see TLS below) |

### There is no API

`/api/3/action/status_show` and `/data.json` answer 404. Nothing on the site belongs to DKAN or Drupal. Reading
the pages is the only way.

### Verified routes

The routes use CakePHP named parameters:

```
/fr/datas/index                                          listing
/fr/datas/index/page:2/sort:Data.created/direction:desc  pagination + sort
/fr/datas/index/type:11                                  facet
/fr/datas/index/categorie:7                              facet
```

| | |
|---|---|
| Size | 210 datasets in 21 pages of 10: "Page 1 sur 21, affichage de 10 enregistrement(s) sur 210" |
| Filters | `type:1..11`, `categorie:1..11` |
| Sorting | `type_id`, `categorie_id`, `vues`, `notes`, `created`, `modified`, `source_id` |
| The list in the page | `<div class="datas index">` around `<table class="table border-top">` |

### Dataset detail pages

| Address | |
|---|---|
| `/fr/catalog/<slug>` and `/ar/catalog/<slug>` | the same dataset in two languages |
| A slug that does not exist | HTTP 200 with the home page. So every answer is checked, and an unknown slug is refused (`crates/tn-html-crawl/src/interieur.rs`) |
| `/fr/datas/view/…` | does not exist |

### Reliability

| What the portal does | What the program does |
|---|---|
| Three addresses in turn (196.203.196.30, 196.203.66.252, 193.95.69.66), which sometimes reset the connection | tries again, and waits longer each time |
| Resets HEAD requests | uses GET for everything (`crates/tn-http/src/client.rs`) |
| At least one GET address records a rating of a dataset | never follows it (`tests/conformance/tests/read_only.rs`) |

### TLS

The certificate `CN=*.interieur.gov.tn` comes from the same Sectigo intermediate as `*.data.gov.tn`, which the
client already pins (`TlsProfile::for_host`). Measured on 2026-08-15: without it `UnknownIssuer`, with it the
list page of 51,946 bytes. The failures in [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 6.2 came
from the certificate, not from the portal.

## 3. The tools

![A class diagram. InteriorDatasetDetail has the slug, the title, the metadata, the totals the page prints and the source page. It has any number of PublishedTable, with an index, columns, the count of rows and the rows, and any number of PublishedFile, with an address and a format.](../assets/diagrams/interior-dataset-type.svg)

| Tool | What it does |
|---|---|
| `search_interior_datasets` | Finds datasets by title in French or Arabic (`title_ar`), by type, category or directorate. 25 a page unasked, 200 at most; an `offset` past the end is refused (#154). Gives every filter value in use. `total_in_catalogue` is what was read, `stated_total` what the portal says, and a difference is a caveat (#340). |
| `get_interior_dataset` | Gives the metadata and the tables, with the portal's column names. If the French page is empty it reads the Arabic one, and says so if that fails (#291). A table over `limit` rows (1000 unasked, 5000 at most) continues at `next_offset`; `table` picks one by its index (#279). |
| `get_administrative_divisions` | The 24 governorates: delegations by name and by count, sectors (imadas), capital and its coordinates, joined from four datasets (§ 4). Marked `source.terms.derived`, with the register ids of the four. |
| `search` | Matches French titles, categories and producers and, for an Arabic-script query, the Arabic titles (#291). |
| `fetch` | Reads one dataset by an id from `search`, refuses an id that was guessed, and dates its answer from the cached crawl (#159). |

A new tool needs a dataset and a schema that were seen on the portal first.

## 4. Why there are two delegation counts

The portal states two: 264 and 274. The tool returns both, each with its dataset, and chooses neither.

![A data-flow diagram. Four datasets of the interior ministry are joined by governorate: the delegations by name, 264 in all; the number of delegations, 274 in all; the number of sectors, 2,084; and the 24 capitals with their coordinates. The answer has 24 governorates and both delegation counts, each with the dataset that states it. A dataset that does not answer is named and its totals are left out.](../assets/diagrams/governorates-join.svg)

| Dataset | States | Sum |
|---|---|---|
| `delegations-par-gouvernorats-de-la-republique` | delegations by name, for each governorate | 264, and it names 264 |
| `nombre-de-delegations-par-gouvernorat` | the number of delegations | 274 |
| `secteurs-territoriaux-par-gouvernorat-et-delegation` | one row for each delegation, on its Arabic page only | 274 |
| `nombre-de-secteurs-par-gouvernorat` | the number of sectors (imadas) | 2,084 |
| `coordonnees-des-chefs-lieux-…` | 24 capitals with coordinates | none |

| Governorate | More in the second count |
|---|---|
| Gafsa, Kairouan | +2 each |
| Gabès, Kébili, Kef, Sidi Bouzid, Tataouine, Tozeur | +1 each |

Measured on 2026-08-17 by reading the 21 list pages and adding up each dataset.

## 5. Road safety statistics are not built

Of 210 titles, 41 are about accidents, traffic police or offences (searched without accents on 2026-08-17). 29 of
them name 2013 or an earlier year, and the newest year in any title is 2015. A tool with a national name would
answer today's question with figures ten years old.

**Look again when** the newest year passes 2016:
`the_road_safety_subset_is_still_an_archive_rather_than_a_feed` in `decisions_live.rs` checks it each week.

## 6. Limits and security

| Subject | Rule |
|---|---|
| Access | public, read-only |
| Rate | 5 req/s, burst 10, as for any host that was not measured (`crates/tn-http/src/rate.rs`) |
| Host | `opendata.interieur.gov.tn` (`crates/tn-http/src/allowlist.rs`), with the pinned Sectigo intermediate |
| Doubt | an unknown slug, or the home page in place of a dataset, is an error, never an empty answer |

## 7. Errors

| Situation | Outcome |
|---|---|
| A table | keeps the portal's column names |
| A dataset does not answer, or its page changed | it is named with the reason (`sources_unavailable`), and its totals are absent, not zero. The others are still joined (#279) |
| The names of a governorate's delegations do not number what its dataset states | a caveat names the governorate |
| Age | every result says when its page was read |

## 8. Code layout

| Crate | Does |
|---|---|
| `tn-interieur-mcp` | the program |
| `tn-html-crawl` | reads the pages; the tools are in `crates/tn-html-crawl/src/interieur_server.rs` |
| `tn-cache` | keeps the list of datasets 12 hours, and 12 more when a refresh fails, and up to 256 dataset pages in 256 MiB ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4). Read when first needed |

There is no CKAN adapter for this portal.

## 9. Tests

| Kind | What it holds |
|---|---|
| Recorded pages | list, dataset, unknown slug and empty page (`crates/tn-html-crawl/fixtures/`) |
| Conformance | the program cannot reach the rating address (`read_only.rs`) |
| Weekly | road safety (`decisions_live.rs`) |
| Live | behind `live-tests` |

## 10. Deployment

One static program, over stdio unless told otherwise. There is no second way to read the portal.
