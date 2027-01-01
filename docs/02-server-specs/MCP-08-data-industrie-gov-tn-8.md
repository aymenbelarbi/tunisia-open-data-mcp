# MCP-08 — data.industrie.gov.tn Industry, Energy, and Mines Open Data

No program reads `data.industrie.gov.tn`: it answers HTTP 503 on every path. The national catalogue holds copies
of its datasets, so MCP-01 finds them with `search_tunisian_open_data` and reads them with
`read_tabular_resource` and `read_pdf_resource`. This page says why, and what would reopen the decision.

![The industry portal answers HTTP 503 on every path, so nothing can be read from it. Its datasets are harvested into the national catalog, where the subjects of the four planned tools are well represented but almost entirely as files, not rows, and the petroleum contracts are mostly PDFs. So no dedicated tool is built. The assistant finds the datasets with search_tunisian_open_data and reads them with read_tabular_resource or read_pdf_resource. If the portal ever answers something other than 503, reconnaissance is re-run.](../assets/diagrams/industrie-parked.svg)

| | |
|---|---|
| Portal | http://data.industrie.gov.tn |
| Platform | Not CKAN. Drupal 7 with a dead database on 2026-08-01; since 2026-08-17 a maintenance page that shows nothing of what runs behind it (§ 2) |
| Program | None. The name `tn-industrie-mcp` was planned; no such crate exists and `servers/` holds no such binary |
| Dependency model | None: nothing is built against this portal |
| Status | Parked. Evidence: [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 1, [`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) § 3, [`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 3 |
| Supported access path | The industrie datasets harvested into `catalog.data.gov.tn` (280 on a full-text count of `text:industrie`, 221 under the organisation `ministere-industrie`, measured 2026-08-17; see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md), the MCP-08 entry), served by MCP-01 |

## Contents

- [0. Why no server is built](#0-why-no-server-is-built)
- [1. Who would ask what](#1-who-would-ask-what)
- [2. The portal is down](#2-the-portal-is-down)
- [3. What the original spec planned](#3-what-the-original-spec-planned)

## 0. Why no server is built

![A timeline of data.industrie.gov.tn. 1 August 2026: HTTP 500, its database does not answer. 17 August: HTTP 503 on every path. 11 and 21 December: still 503. 1 January 2027: 503 in Tunis as well.](../assets/diagrams/industrie-outage.svg)

The data is reachable another way. Could the four tools of the spec be built on the national catalogue instead?
Its subjects are there, but as files, not as rows.

### 0.1 Implementation status

Measured on `catalog.data.gov.tn` on 2026-08-17, with the whole query in each row:

| Original spec asked for | `q=` | Datasets | Resources | DataStore-active | Formats |
|---|---|---|---|---|---|
| `searchpetroleumcontracts` | `text:concession AND text:hydrocarbures` | 12 | 15 | **0** | PDF 14 · XLS 1 |
| the wider subject | `text:petrole OR text:pétrole OR text:hydrocarbure` | 32 | 92 | 2 | XLS 34 · CSV 33 · PDF 24 · XLSX 1 |
| `getenergybalance` | `text:energie` | 275 | 860 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 37 |
| `getminingproduction` | `text:mine` | 274 | 859 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 36 |
| `getusefuladdresses` | `text:adresse OR text:adresses` | 49 | 62 | 26 | XLS 36 · XLSX 13 · CSV 11 |

| Row | To know |
|---|---|
| Contracts | 15 resources, 14 of them PDF, none that can be queried: a tool that returns rows has nothing to return |
| The wider subject | the two that can be queried are a series of barrel prices and a list of filling stations. Neither is a contract |
| Energy and mines | one group counted twice: both words are in the title of the CKAN group "Industrie, Mines et Energie" |

`tests/conformance/tests/decisions_live.rs` counts again, and prints the `curl` for a figure that moved:

| Row | Guarded |
|---|---|
| contracts: 12 datasets, 0 active | yes, both. The zero reopens the decision when it moves (`petroleum_contracts_still_have_no_queryable_resource`, weekly) |
| the wider subject: 32 datasets, 2 active | yes, both figures |
| `getusefuladdresses`: 49 datasets | yes; the 26 active is printed but asserted only as `> 0` |
| `text:energie` / `text:mine`: 275 / 274 | that the two stay close, because they measure one group |
| resources and formats | no: they describe one day |

So the four tools stay unbuilt, and the generic ones cover the subjects. The PDFs can be read because most of them
hold text: 28 of 29 sampled on 2026-08-03, 23 of 35 on 2026-12-07.

**How to query.** Only terms with `text:` add up. Without it CKAN searches one narrow field and wants most of the
words, so `A OR B` finds less than `A`: on agridata `production OR peche` matched 50 and `production` 387. A figure
is evidence only with its whole query (#62), so each one is a `const` in `decisions_live.rs`.

## 1. Who would ask what

| A user would ask | Today |
|---|---|
| Which oil contracts are published? | MCP-01, mostly as PDF |
| The energy balance of a year? | MCP-01, or the monthly report read by [MCP-12](./MCP-12-energiemines-gov-tn-12.md) |
| Phosphate and mines? Useful addresses? | MCP-01 |

It held no live energy prices.

## 2. The portal is down

### What it answers since 2026-08-17

| Address | Answer |
|---|---|
| `http://data.industrie.gov.tn`, every path | HTTP 503, a maintenance page of 798 bytes with no title and no sign of Drupal |
| `/robots.txt`, `/sitemap.xml` | 503 too. They answered 403 on 1 August |
| `catalog.industrie.gov.tn`, seen in copied datasets | it resolves (`193.95.63.137`) and has 20 resources. Each answers a 301 to itself: a loop, checked one by one |

Evidence: [`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) § 1.3–1.4.

### What it answered on 2026-08-01

| Address | Answer |
|---|---|
| `/`, `/index.php`, `/fr`, `/dataset`, `/user/login`, `/core/CHANGELOG.txt`, and the three CKAN prefixes, at 193.95.68.142 | HTTP 500 three times, the same 276 bytes: "Erreur de la base de données", "Erreur lors de la connexion à la base de données" |
| `/robots.txt`, `/sitemap.xml` | 403 from Apache: the web server worked, the database behind it did not |
| `https://` | the connection is reset |
| `www.data.industrie.gov.tn` | does not exist |
| `http://www.industrie.gov.tn/` | 503 |

### The portal is not CKAN

Its headers of 1 August were those of Drupal 7: `expires: Wed, 11 Jan 1984 05:00:00 GMT`,
`cache-control: no-cache, must-revalidate, max-age=0`, `pragma: no-cache`, and doubled `x-frame-options`,
`x-content-type-options` and `x-xss-protection`. CKAN never sends these.

### Re-check trigger

If the portal answers anything but 503, study it again, then decide whether it needs a program of its own.
`industrie_still_answers_only_503` in `parked_live.rs` checks it each week.

## 3. What the original spec planned

| Planned | |
|---|---|
| Tools | `searchpetroleumcontracts`, `getenergybalance`, `getminingproduction`, `getusefuladdresses` |
| Program | `tn-industrie-mcp`, with a CKAN adapter if CKAN had been confirmed |
| Host and rate | `data.industrie.gov.tn` only, at a low rate |
| In doubt | stop: no count and no schema made up, and the server off if the portal was not CKAN |

None of it was built.
