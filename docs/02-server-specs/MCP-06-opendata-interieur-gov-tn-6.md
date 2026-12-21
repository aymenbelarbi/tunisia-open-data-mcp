# MCP-06 — opendata.interieur.gov.tn Interior Open Data

`tn-interieur-mcp` reads the Ministry of the Interior's open-data portal, which publishes road
safety, administrative division, municipal, regional and mapping data. The program is built, and
the portal measurements below are dated 2026-08-01 to 2026-08-17. This page tells a reviewer or
contributor what the portal is, which endpoints the program calls, what its five tools do, where
it stops, and the dated evidence behind each claim.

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

The portal answers three kinds of question: which administrative divisions exist, which road
safety data is published, and which datasets relate to municipalities or regional activity.

The program does not write to the portal, does not invent data the portal does not publish, and
does not assume a stable public JSON API. Section 2 records that none exists.

## 2. The portal and its endpoints

### Portal root

`https://opendata.interieur.gov.tn/` answers 200 `text/html` with `Server: Apache` and a PHP
session cookie `data-mi-cookie`. The page is Arabic-first (`<html lang="ar">`) and its title is
«موقع البيانات المفتوحة لوزارة الداخلية». TLS is valid.

### There is no API

`/api/3/action/status_show` answers 404 HTML and `/data.json` answers 404. There are no DKAN or
Drupal markers (no `/sites/`, no `/core/`, no generator meta). Scraping is the only option.

### Verified routes

The routes use CakePHP named parameters:

```
/fr/datas/index                                          listing
/fr/datas/index/page:2/sort:Data.created/direction:desc  pagination + sort
/fr/datas/index/type:11                                  facet
/fr/datas/index/categorie:7                              facet
```

- The catalogue holds 210 datasets in 21 pages of 10. The page states "Page 1 sur 21,
  affichage de 10 enregistrement(s) sur 210".
- The facets are `type:1..11` and `categorie:1..11`. The listing sorts on `type_id`,
  `categorie_id`, `vues`, `notes`, `created`, `modified` and `source_id`.
- The listing markup is `<div class="datas index">` wrapping `<table class="table border-top">`.

### Dataset detail pages

`/fr/catalog/<slug>` and `/ar/catalog/<slug>` are the same dataset; the slug is the key. An
unknown slug answers HTTP 200 with the home page, so the route is checked on every response and
a slug the portal does not know is refused (`crates/tn-html-crawl/src/interieur.rs`). The pattern
`/fr/datas/view/…` does not exist.

### Reliability

DNS round-robins three IPs (196.203.196.30, 196.203.66.252, 193.95.69.66) with intermittent TCP
resets. The portal resets HEAD requests, so probing uses GET throughout
(`crates/tn-http/src/client.rs`). Retry with backoff is mandatory.

At least one GET path of the portal records a dataset rating, so the crawler never follows it
(`tests/conformance/tests/read_only.rs`).

### TLS

The leaf certificate `CN=*.interieur.gov.tn` is issued by the Sectigo intermediate already
vendored for `*.data.gov.tn`; the client maps the host to it in `TlsProfile::for_host`. Measured
2026-08-15: on `Standard` the client gets `UnknownIssuer`, on `Pinned` the listing page returns
51,946 bytes. The "transport failure after five attempts" that
[`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 6.2 recorded came from the client
rejecting the certificate, not from the portal.

## 3. The tools

The catalogue has no CKAN model. The data model is source-specific, derived from the listing
table and the detail pages, and the adapter stays narrow.

| Tool | What it does |
|---|---|
| `search_interior_datasets` | Finds datasets by title (French or Arabic; an Arabic query is matched against the Arabic titles, returned as `title_ar`), type, category or producing directorate. 25 per page unasked, 200 at most. An `offset` at or past the end is refused as `invalid_arguments` (#154). Returns every filter value the catalogue actually uses. The crawled index is de-duplicated by slug and compared with the total the portal states: `total_in_catalogue` is the rows read, `stated_total` the portal's figure, and a mismatch or a crawl stopped by the listing page cap is a `partial_coverage` caveat with both figures (#340). |
| `get_interior_dataset` | Returns metadata plus data tables, column names verbatim. For the datasets whose French page is a placeholder it reads the Arabic page; if that read fails it says so and that a repeated call retries, rather than saying both pages were read (#291). A table longer than `limit` rows (default 1000, at most 5000) is cut and `next_offset` continues it; `table` reads one table by its index (#279). |
| `get_administrative_divisions` | Returns reference data for all 24 governorates: delegation counts, imada counts, delegation names and capital coordinates, joined from four datasets. Added 2026-08-17. The result is marked `source.terms.derived` and lists the register ids of the datasets it was joined from. |
| `search` | Matches French titles, categories and producers and, for an Arabic-script query, the Arabic titles (#291). |
| `fetch` | Reads one dataset by an id from `search`, refuses an id that was guessed, and dates its answer from the cached crawl (#159). |

A contributor confirms that a resource and its schema exist before adding a domain tool, and
the tool surface stays small until the backend is verified.

## 4. Why there are two delegation counts

`get_administrative_divisions` returns both delegation figures with the dataset that states each,
and never picks one. Answering "264 delegations" would be 4% wrong against the portal's own other
dataset, silently.

Crawling all 21 listing pages on 2026-08-17 found six administrative-division datasets on a strict
structural reading and eight counting the municipality directory and the governorate-capital
coordinates. Sampling then measured each one, with the query "read the page and sum the count
column":

| Slug | States | Sums to |
|---|---|---|
| `delegations-par-gouvernorats-de-la-republique` | delegations by name, per governorate | 264, and it names 264 |
| `nombre-de-delegations-par-gouvernorat` | delegation counts | 274 |
| `nombre-de-secteurs-par-gouvernorat` | imada counts | 2,084 |
| `coordonnees-des-chefs-lieux-…` | 24 capitals with coordinates | none |

The two delegation datasets differ in eight governorates, always in the same direction: Gafsa +2,
Kairouan +2, Gabès +1, Kébili +1, Kef +1, Sidi Bouzid +1, Tataouine +1, Tozeur +1. A third source
agrees with 274: `secteurs-territoriaux-par-gouvernorat-et-delegation` has one row per delegation
and 274 of them, but only on its Arabic page.

## 5. Road safety statistics are not built

No road accident or safety tool exists. Re-measured 2026-08-17 across all 210 catalogue titles,
matching `{accident, securite routiere, police/garde de la circulation, infractions routieres,
accidents routiers}` accent-folded: 41 datasets, 29 of them naming 2013 or earlier, and 2015 is
the newest year any title names. A nationally-named, present-tense tool would answer from a
decade-old fragment.

**Re-check trigger:** the newest year moving past 2016.
`the_road_safety_subset_is_still_an_archive_rather_than_a_feed` in `decisions_live.rs` checks it
weekly.

## 6. Limits and security

- Use is public and read-only.
- The rate limit is 5 req/s, burst 10, the conservative default for a host that was not measured
  (`crates/tn-http/src/rate.rs`).
- The outbound host is `opendata.interieur.gov.tn`, in the compiled allowlist
  (`crates/tn-http/src/allowlist.rs`). The certificate needs the pinned Sectigo intermediate.
- The backend is unstable, so the program fails closed: a slug it does not know, or a page that is
  the home page, is an error, never an empty answer.

## 7. Errors

- Tables come back with the portal's own column names; no schema is invented.
- A source dataset that does not answer, or answers with a page whose shape changed, is named with
  the reason (`sources_unavailable` on `get_administrative_divisions`) and its totals are absent,
  not zero; the others still join (#279). A governorate whose parsed delegation names do not
  number the count its dataset states is named in a caveat.
- Backend uncertainty is surfaced: coverage dates are returned with every result.

## 8. Code layout

- `tn-interieur-mcp` is the program.
- `tn-html-crawl` (shared) is the only access path; the tools are `#[tool]` methods in
  `crates/tn-html-crawl/src/interieur_server.rs`.
- `tn-cache` (shared) holds the crawled index 12 hours with 12 hours of grace, and dataset pages
  up to 256 entries within a 256 MiB budget
  ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4). It is read
  when first needed, not on a schedule.

There is no CKAN adapter for this portal.

## 9. Tests

- Parser tests over the recorded listing, detail, soft-404 and placeholder pages
  (`crates/tn-html-crawl/fixtures/`).
- A conformance test that fails if the crawler can reach the rating route (`read_only.rs`), and
  the weekly road-safety check in `decisions_live.rs`.
- Live tests behind the `live-tests` feature.

## 10. Deployment

The program is a static binary. The default transport is stdio. No fallback adapter exists.
