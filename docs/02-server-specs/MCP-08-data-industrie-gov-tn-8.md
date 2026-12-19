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
- **Spec status:** **PARKED.** Verified unusable 2026-08-01; still HTTP 503 on the weekly check of 2026-12-11 (`industrie_still_answers_only_503`, [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) § 1). No server is built and none ships as of v1.1.0.
- **Supported access path:** the industrie datasets harvested into
  `catalog.data.gov.tn` (280 on a full-text count of `text:industrie`, 221 under the organisation
  `ministere-industrie`, measured 2026-08-17; see [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md), the MCP-08 entry), served by MCP-01.

## 0.1 Implementation status — 2026-08-03, corrected through 2026-08-17; park re-checked 2026-12-11

**No server, and no dedicated tools — but the subject matter is served.** The portal is
dead: HTTP 500 from a Drupal 7 site with a failed database on 2026-08-01, and HTTP 503
with a generic maintenance page and no Drupal fingerprint on every path since 2026-08-17 —
see § 2. The question this section answers is the one that matters: its data is harvested
into the national catalog, so could § 5's four tools be built against *that* instead?

**Measured on `catalog.data.gov.tn`, re-run 2026-08-17. Each row states the whole
query**, so any figure here can be checked without asking its author what they typed:

| § 5 asked for | `q=` | Datasets | Resources | DataStore-active | Formats |
|---|---|---|---|---|---|
| `searchpetroleumcontracts` | `text:concession AND text:hydrocarbures` | 12 | 15 | **0** | PDF 14 · XLS 1 |
| — the wider subject | `text:petrole OR text:pétrole OR text:hydrocarbure` | 32 | 92 | 2 | XLS 34 · CSV 33 · PDF 24 · XLSX 1 |
| `getenergybalance` | `text:energie` | 275 | 860 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 37 |
| `getminingproduction` | `text:mine` | 274 | 859 | 5 | PDF 486 · XLS 214 · CSV 109 · XLSX 36 |
| `getusefuladdresses` | `text:adresse OR text:adresses` | 49 | 62 | 26 | XLS 36 · XLSX 13 · CSV 11 |

The subjects are well represented. **They are almost entirely files, not rows.** The
contracts themselves — the concession instruments `searchpetroleumcontracts` names — are
15 resources, 14 of them PDF, with *zero* queryable, so a tool returning rows has nothing
to return.

Two of these rows carry a caveat, and both are the same caveat:

- **The energy and mining figures measure a group title, not a subject.** `text:energie`
  and `text:mine` both match the CKAN group *"Industrie, Mines et Energie"* through Solr's
  catch-all field. Their near-identical resource counts and format mixes are that artifact,
  not a coincidence — one group counted twice.
- **The wider petroleum subject has two queryable resources**, a barrel-price series and a
  filling-station list. Neither is a contract, so the refusal stands; but it is not the
  zero the earlier table implied.

**Most of these figures are re-run rather than trusted**, by
`tests/conformance/tests/decisions_live.rs`, which prints the `curl` that reproduces a figure
when it moves. Specifically:

| Row | Guarded |
|---|---|
| contracts — 12 datasets, 0 active | **yes**, both figures; the zero is an `Exact` revisit trigger, checked weekly by `petroleum_contracts_still_have_no_queryable_resource` |
| the wider subject — 32 datasets, 2 active | **yes**, both figures |
| `getusefuladdresses` — 49 datasets | **yes**; the 26 active is printed but asserted only as `> 0` |
| `text:energie` / `text:mine` — 275 / 274 | **no absolute assertion.** What is guarded is that the two stay *converged*, since the finding is that they measure one group rather than two subjects. Either number could drift a long way without failing anything |

The resource counts and format mixes in the table are not asserted at all — they are a
snapshot of what the subjects looked like, and a format mix that shifts is not a finding.
Said explicitly because the earlier version of this sentence claimed every figure was
asserted, which would have let a reader trust two numbers nothing checks.

**So these four stay unbuilt, and the generic tools cover them:**
`search_tunisian_open_data` finds the datasets, `read_tabular_resource` reads the XLS and
CSV, and `read_pdf_resource` reads the PDFs — most national-catalog PDFs carry a text layer
(28 of 29 sampled on 2026-08-03, 23 of 35 on 2026-12-07), which is what makes the petroleum contracts reachable at all. That tool is in no
spec; it exists because the 419-PDF gap was measured rather than accepted.

**A correction worth recording.** An earlier probe here used `q=petrole OR q=energie` style
queries and reported 0 and 1 datasets, nearly closing this as "no data". CKAN's bare `q`
searches a narrow default field with AND-ish minimum-should-match, so `A OR B` is
**narrower** than `A` alone — `production OR peche` matched 50 on agridata where
`production` alone matched 387. Only `text:`-qualified terms union.

**And a second correction, on the correction.** The 2026-08-03 version of the table above
recorded 64 datasets and 0 DataStore-active for petroleum, citing its query as
`text:petrole OR text:hydrocarbure OR …`. **That elision is not recoverable.** No
disjunction reconstructed on 2026-08-17 returns 64: the three-term union returns 32, adding
`gaz` gives 50, adding `concession` gives 88. So the figure was unfalsifiable rather than
merely stale — nobody could confirm or refute it, including its author two weeks later.

That is the whole argument of #62 in one row. Abbreviating a query is the same defect as
omitting it: the number stops being evidence and becomes an assertion. Every query in the
re-run table is therefore written out in full, however long, and lives in
`decisions_live.rs` as a `const` rather than in prose.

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

> **Read the 2026-08-17 correction below before this section.** The failure mode changed:
> it is **HTTP 503** on every path now, with a generic maintenance page and no Drupal
> signature. What follows is the 2026-08-01 measurement, kept because it is what the
> parking decision was made on, and it can no longer be re-derived.

`http://data.industrie.gov.tn` resolves to 193.95.68.142 and returned **HTTP 500 on every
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

If `http://data.industrie.gov.tn/` ever returns **anything other than a 503**, re-run
reconnaissance and decide deliberately whether a dedicated server is warranted, given that
MCP-01 already serves this portal's content. Checked weekly by
`industrie_still_answers_only_503` in `parked_live.rs`.

*This used to read "anything other than the database error page" — a condition that had
already fired by the time it was read again: the database error page is gone, replaced by
a generic 503, and the correction recording that sits eight lines above. A trigger whose
condition has quietly been met is worse than no trigger, because it reads as still
waiting.*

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

> **None of this was built, and the names below exist nowhere in the tree.** No
> `tn-industrie-mcp` crate, no `backenddetect.rs`. This section is the M0 plan for a server
> that was parked once the portal turned out to be dead — kept because the plan is part of
> the record, but it describes nothing that exists. `servers/` holds eight binaries and
> this is not one of them.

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
