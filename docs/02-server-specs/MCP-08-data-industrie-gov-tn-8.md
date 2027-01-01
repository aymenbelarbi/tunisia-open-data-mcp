# MCP-08 — data.industrie.gov.tn Industry, Energy, and Mines Open Data

No program reads data.industrie.gov.tn: no server is built and no release ships one, because the
portal answers HTTP 503 on every path (since 2026-08-17; still 503 in the weekly check of
2026-12-11, and a direct request answered 503 again on 2026-12-21). Its content is harvested into the national catalog, so a user finds the same
datasets with MCP-01 and the generic tools `search_tunisian_open_data`, `read_tabular_resource`
and `read_pdf_resource`. This page tells a reviewer or contributor why the portal is parked, the
dated evidence behind that decision, and the condition that reopens it.

![The industry portal answers HTTP 503 on every path, so nothing can be read from it. Its datasets are harvested into the national catalog, where the subjects of the four planned tools are well represented but almost entirely as files, not rows, and the petroleum contracts are mostly PDFs. So no dedicated tool is built. The assistant finds the datasets with search_tunisian_open_data and reads them with read_tabular_resource or read_pdf_resource. If the portal ever answers something other than 503, reconnaissance is re-run.](../assets/diagrams/industrie-parked.svg)

| | |
|---|---|
| Portal | http://data.industrie.gov.tn |
| Platform | Not CKAN, and not reachable. Recorded 2026-08-01 as Drupal 7 with a dead database; on 2026-08-17 the cause is no longer observable: every path returns a generic 503 maintenance page with no Drupal fingerprint (see § 2) |
| Program | None. The name `tn-industrie-mcp` was planned; no such crate exists and `servers/` holds no such binary |
| Dependency model | None: nothing is built against this portal |
| Status | Parked. In Tunis it answered 503 too, on 2027-01-01 ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 3). Verified unusable 2026-08-01; still HTTP 503 on the weekly check of 2026-12-11 (`industrie_still_answers_only_503`, [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 1), and a direct request on 2026-12-21 answered 503 with the maintenance page ([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) § 3) |
| Supported access path | The industrie datasets harvested into `catalog.data.gov.tn` (280 on a full-text count of `text:industrie`, 221 under the organisation `ministere-industrie`, measured 2026-08-17; see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md), the MCP-08 entry), served by MCP-01 |

## Contents

- [0. Why no server is built](#0-why-no-server-is-built)
- [1. Who would ask what](#1-who-would-ask-what)
- [2. The portal is down](#2-the-portal-is-down)
- [3. What the original spec planned](#3-what-the-original-spec-planned)

## 0. Why no server is built

The portal is dead, and its data is reachable another way. The original spec asked for four
tools. Section 0.1 measures whether those four could be built against the national catalog
instead, and finds that the subjects are well represented there but almost entirely as files,
not rows.

### 0.1 Implementation status

The program has no server and no dedicated tools, and the subject matter is served. The portal
returned HTTP 500 from a Drupal 7 site with a failed database on 2026-08-01, and HTTP 503 with a
generic maintenance page and no Drupal fingerprint on every path since 2026-08-17 (see § 2). Its
data is harvested into the national catalog. The question this section answers is whether the
four tools of the original spec could be built against that catalog instead.

Measured on `catalog.data.gov.tn`, re-run 2026-08-17. Each row states the whole query, so any
figure here can be checked without asking its author what they typed:

| Original spec asked for | `q=` | Datasets | Resources | DataStore-active | Formats |
|---|---|---|---|---|---|
| `searchpetroleumcontracts` | `text:concession AND text:hydrocarbures` | 12 | 15 | **0** | PDF 14 · XLS 1 |
| the wider subject | `text:petrole OR text:pétrole OR text:hydrocarbure` | 32 | 92 | 2 | XLS 34 · CSV 33 · PDF 24 · XLSX 1 |
| `getenergybalance` | `text:energie` | 275 | 860 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 37 |
| `getminingproduction` | `text:mine` | 274 | 859 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 36 |
| `getusefuladdresses` | `text:adresse OR text:adresses` | 49 | 62 | 26 | XLS 36 · XLSX 13 · CSV 11 |

The subjects are well represented, and they are almost entirely files, not rows. The contracts
themselves, the concession instruments `searchpetroleumcontracts` names, are 15 resources, 14 of
them PDF, with zero queryable, so a tool returning rows has nothing to return.

Two of these rows carry a caveat:

- The energy and mining figures measure a group title, not a subject. `text:energie` and
  `text:mine` both match the CKAN group "Industrie, Mines et Energie" through Solr's catch-all
  field. Their near-identical resource counts and format mixes are that artifact: one group
  counted twice.
- The wider petroleum subject has two queryable resources, a barrel-price series and a
  filling-station list. Neither is a contract, so the refusal stands.

`tests/conformance/tests/decisions_live.rs` re-runs most of these figures and prints the `curl`
that reproduces a figure when it moves:

| Row | Guarded |
|---|---|
| contracts: 12 datasets, 0 active | yes, both figures; the zero is an `Exact` revisit trigger, checked weekly by `petroleum_contracts_still_have_no_queryable_resource` |
| the wider subject: 32 datasets, 2 active | yes, both figures |
| `getusefuladdresses`: 49 datasets | yes; the 26 active is printed but asserted only as `> 0` |
| `text:energie` / `text:mine`: 275 / 274 | no absolute assertion. What is guarded is that the two stay converged, since the finding is that they measure one group rather than two subjects. Either number could drift a long way without failing anything |

The resource counts and format mixes in the first table are not asserted at all. They are a
snapshot of what the subjects looked like, and a format mix that shifts is not a finding.

So the four tools stay unbuilt, and the generic tools cover them. `search_tunisian_open_data`
finds the datasets, `read_tabular_resource` reads the XLS and CSV, and `read_pdf_resource` reads
the PDFs. Most national-catalog PDFs carry a text layer (28 of 29 sampled on 2026-08-03, 23 of 35
on 2026-12-07), which is what makes the petroleum contracts reachable at all. `read_pdf_resource`
is in no spec; it exists because the 419-PDF gap was measured rather than accepted.

Two points about the queries themselves. CKAN's bare `q` searches a narrow default field with
AND-ish minimum-should-match, so `A OR B` is narrower than `A` alone: `production OR peche`
matched 50 on agridata where `production` alone matched 387. Only `text:`-qualified terms union.

The 2026-08-03 figure of 64 datasets and 0 DataStore-active for petroleum cited its query as
`text:petrole OR text:hydrocarbure OR …`, and that elision is not recoverable. No disjunction
reconstructed on 2026-08-17 returns 64: the three-term union returns 32, adding `gaz` gives 50,
adding `concession` gives 88. A number whose query is abbreviated is an assertion, not evidence
(the argument of #62), so every query in the table above is written out in full and lives in
`decisions_live.rs` as a `const` rather than in prose.

## 1. Who would ask what

The industry portal publishes energy, mining, petroleum, industrial infrastructure and
useful-address data. The questions it would answer:

- What oil-contract datasets exist?
- What is the energy balance for year X?
- What phosphate or mining datasets exist?
- What useful contacts are published?

It carries no real-time energy market data, does not integrate the unrelated investment portal,
and has no write operations.

## 2. The portal is down

### What it answers since 2026-08-17

`http://data.industrie.gov.tn` answers HTTP 503 on every path with a 798-byte generic
maintenance page: no `<title>`, no `Erreur de la base de données`, none of the Drupal 7
signature headers. `/robots.txt` and `/sitemap.xml` no longer return the Apache 403 that
supported "the web server is healthy and only the database is broken". The parked decision
stands. The diagnosis of 2026-08-01 below is dated and can no longer be re-derived. See
[`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) § 1.3–1.4.

`catalog.industrie.gov.tn`, seen in harvested resource URLs, resolves (`193.95.63.137`) and
carries 20 resource URLs. Each answers a 301 from `nginx/1.4.6` whose `location` is
byte-identical to the request: a real loop, verified per resource rather than at the root.

### What it answered on 2026-08-01

The 2026-08-01 measurement is what the parking decision was made on. `http://data.industrie.gov.tn`
resolved to 193.95.68.142 and returned HTTP 500 on every path (`/`, `/index.php`, `/fr`,
`/dataset`, `/user/login`, `/core/CHANGELOG.txt`, and all three CKAN prefixes) with an identical
276-byte body:

```html
<title>Erreur de la base de données</title>
<h1>Erreur lors de la connexion à la base de données</h1>
```

Three consecutive attempts returned 500. `/robots.txt` and `/sitemap.xml` returned a normal
Apache 403, so the web server was healthy and only the application's database backend was
broken. `https://` resets the connection. `www.data.industrie.gov.tn` is NXDOMAIN. The sibling
`http://www.industrie.gov.tn/` returned 503, which suggested wider trouble.

### The portal is not CKAN

The response headers carry Drupal 7's signature: `expires: Wed, 11 Jan 1984 05:00:00 GMT`,
`cache-control: no-cache, must-revalidate, max-age=0`, `pragma: no-cache`, plus duplicated
`x-frame-options`, `x-content-type-options` and `x-xss-protection`. CKAN (Python/WSGI) never
emits these. A portal that is not CKAN leaves nothing for backend detection to detect.

### Re-check trigger

If `http://data.industrie.gov.tn/` returns anything other than a 503, re-run reconnaissance and
decide deliberately whether a dedicated server is warranted, given that MCP-01 already serves
this portal's content. `industrie_still_answers_only_503` in `parked_live.rs` checks it weekly.

## 3. What the original spec planned

The original spec planned four tools (`searchpetroleumcontracts`, `getenergybalance`,
`getminingproduction`, `getusefuladdresses`) and, if CKAN had been confirmed, a feature-flagged
CKAN adapter reusing the shared CKAN types, with generic CKAN discovery tools. None of it was
built. There is no `tn-industrie-mcp` crate, and `servers/` holds no binary for this portal.

The plan prescribed:

- a conservative request rate and an outbound host restricted to `data.industrie.gov.tn`;
- fail-closed behaviour if backend detection failed, and a fast failure if the API prefix was
  wrong or unverified;
- a refusal to fabricate counts or schemas;
- reconnaissance at startup;
- generic catalog tools first, bespoke normalization only for the highest-value themes, theme
  counts as validation if the API was confirmed, and the server disabled or limited if the portal
  was not CKAN;
- prefix-detection tests, theme-count validation tests, generic contract tests and feature-gated
  live tests;
- a static binary on stdio.
