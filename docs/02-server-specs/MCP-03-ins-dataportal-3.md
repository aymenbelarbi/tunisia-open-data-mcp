# MCP-03 — dataportal.ins.tn National Statistics INS

`dataportal.ins.tn` is the portal of the national statistics institute (INS). It holds
statistical cubes for GDP, employment, population, CPI, trade, SDGs and related time series,
on a proprietary Prognoz BI platform, and `tn-ins-mcp` reads it through its WebApi. This page
tells a reviewer or contributor what the portal serves, what each tool does with it, and which
claims of the original spec the live portal contradicted.

The portal has refused since some day between 2026-12-07 and 2026-12-11. On 2026-12-21, from
23:06 to 23:15 UTC, every POST to `/WebApi/` answered `IncorrectRequest`: all four operations,
this project's request shapes, another public project's request shapes, a body that is not XML
and an empty body. The web pages `/`, `/en`, `/fr`, `/en/Api` and `/fr/DataAnalysis` answered
403 or 404 where they had answered 200 in August. `GET /WebApi/GetStructure` still answered
"Method not allowed". So the cause is at the portal and not in the request. No network in
Tunisia was tried
([`REVERIFY-2026-12-21.md` § 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-another-projects-requests)).
While the portal refuses, the server lists and describes the cubes from a
[recorded catalogue](#the-recorded-catalogue).

| | |
|---|---|
| Portal | http://dataportal.ins.tn |
| Platform | Proprietary Prognoz BI/statistics platform; not CKAN, so no CKAN semantics apply |
| Program | `tn-ins-mcp`, standalone and built on `tn-ins-client` |
| Tools | 6: four over the four WebApi operations, plus the generic `search` and `fetch` ([`tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt)) |
| Scale | 78 cubes: `C_NSO` plus 77 `OBJ*`; an indicator tree of 7,361 nodes |
| Wire evidence | [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5 |

![You list the cubes with list_ins_cubes, then describe one with describe_ins_cube and find its indicators with search_ins_indicators. get_ins_observations first checks every dimension id against the cube's declared dimensions; an id the cube does not have is refused locally and nothing is sent. Otherwise it calls GetData. A result with values is returned with its attribution. An empty result triggers GetDataBorders, which tells a selection with no data at any period from a window that was wrong.](../assets/diagrams/ins-observation-path.svg)

## Contents

- [0.1 Tools: what the spec asked for and what ships](#01-tools-what-the-spec-asked-for-and-what-ships)
- [Domain, questions and exclusions](#domain-questions-and-exclusions)
- [Endpoints](#endpoints)
- [Data model and attribution](#data-model-and-attribution)
- [Query patterns and caching](#query-patterns-and-caching)
- [Limits, security and errors](#limits-security-and-errors)
- [Configuration, tests and deployment](#configuration-tests-and-deployment)

## 0.1 Tools: what the spec asked for and what ships

Status of 2026-08-03, corrected through 2026-12-21. The program is built and merged. It has six
tools: four over all four WebApi operations, and the generic `search` and `fetch` for clients
that can call only those two. `search` matches cube names. `fetch` returns what a cube
measures and its dimensions, with no `url` because INS has no per-cube page this server could
verify.

Since issue [#502](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/502) the program
also ships a [recorded catalogue](#the-recorded-catalogue). No tool name, argument or result
field changed with it.

| Spec name | Implemented as | Notes |
|---|---|---|
| `searchstatisticalcubes` | `list_ins_cubes` | 78 cubes: `C_NSO` plus 77 `OBJ*` |
| `listcubedimensions` | `describe_ins_cube` | |
| `resolvedimensionelement` | `search_ins_indicators` | Accent-folding search over a 7,361-node tree |
| `getobservations` | `get_ins_observations` | Pages at 40 series or `limit` values (500 unasked, 1,000 at most); `next_offset` points at the first value left out. Several indicators with no series are named in `source_status` and a caveat (#152) |
| `refreshcatalogue` | *not a tool* | Caching is internal; a refresh tool would expose an operational lever to a model |

### Four claims of the spec the live portal contradicted

All four are recorded in [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5.

1. `C_FOREIGNTRADE` does not exist here. It is a stock Prognoz sample. The real foreign-trade
   cube is `OBJ5259409`.
2. `GetDimensionElements` takes child elements, not attributes. The attribute form returns
   `Success` with an empty dimension.
3. The indicator dimension is a tree, not a list: 7,361 elements, 1,266 with children, nested
   seven deep. Paths matter because names repeat across branches.
4. `GetData` uses an attribute for `SourceId`, which disagrees with `GetDimensionElements` in
   the same API.

### Empty cube and no-data cube are told apart

The spec's § 7 requires the two cases to be distinguished, and it took a second operation to
do so. `GetData` returns an identical 63-byte document for every kind of absence: wrong
period, nonexistent element, grouping node, nonexistent cube. `GetDataBorders` tells them
apart. A range of `0..0` means the selection has no data at any period. A real range beside
an empty `GetData` means the window was wrong. `get_ins_observations` calls it whenever the
result is empty and reports which case it is. When several indicators are requested, it also
reports `source_status` per requested indicator.

### Attribution comes from the indicator, not from the observation

The spec's § 3 requires attribution on every result. The observation response cannot supply
it: `GetData` carries no `SOURCES`, `METHODOLOGY` or `TIMESTAMP`. Attribution comes from the
indicator element's own metadata, which is fetched during search and so is known before any
value is requested. That makes the invariant structural rather than a step someone must
remember.

### Monthly data is unobserved (2026-12-19)

The portal documents annual and monthly data. No monthly `GetData` or `GetDataBorders`
response has been recorded. Every INS operation was refused from the development network on
2026-12-11 and again on 2026-12-21 (`docs/07-reference/REVERIFY-2026-12-21.md`), and recording is an opt-in live step
that was not run.

Three fixtures in `fixtures/ins/` are hand-built from the documented forms (`MONTHS:m.yyyy`;
borders as `m.yyyy` or as years) and say so inside the file:

- `getdata_monthly_handbuilt.xml`
- `getdataborders_monthly_handbuilt.xml`
- `getdataborders_monthly_years_handbuilt.xml`

They pin what this code does with those forms: period labels kept as sent, the monthly
frequency, oldest-first ordering by year then month, borders text kept in `start_raw` and
`finish_raw` beside the year, and a border that reads as neither form refused with its text.
They are not evidence of what the portal sends.

Decision (Technical Lead, 2026-12-19): the tool accepts whole-year bounds only. A month bound
is refused with a message naming `yyyy`, and the tool description says so. A window over a
monthly cube returns every month of its years with a `partial_coverage` caveat. The monthly
code is kept because the portal documents it. Reconsider if a recording shows the portal
serves no monthly data; then the monthly variant and the `Y|M` mask should go.

Open: a live recording of one monthly indicator and its borders, run by the owner.

### An unrecognised dimension id returns the whole cube

An unrecognised `<Dimension Id>` is not rejected by the portal. It drops the constraint and
returns the whole cube: one mistyped id on `C_NSO` returns 251,141 observations and 29 MB
with `State="Success"`. So every dimension id a caller passes in `filters` is checked against
the cube's declared dimensions before any request is sent, and one the cube does not have is
refused locally.

Three more checks follow from the same hazard. `search_ins_indicators` checks its `dimension`
argument the same way. An empty dimension answer is not cached. `get_ins_observations`
compares each observation's coordinates and period with the request and says so in a caveat
when they differ. The checks are described in
[`ins-request-checks.md`](../05-architecture/ins-request-checks.md).

## Domain, questions and exclusions

The portal holds statistical cubes for GDP, employment, population, CPI, trade, SDGs and
related time-series data. The spec asked the program to search cubes, enumerate a cube's
dimensions, resolve dimension elements, fetch observations and refresh cached catalogue
metadata. The refresh is not a tool (see 0.1).

Questions it is built to answer:

- What was GDP from 2014 to 2017?
- Show population by governorate and sex.
- What is the unemployment trend?
- What is CPI for month Y?
- Which source cube covers a given indicator?

What it does not do:

- It performs no write operation.
- It produces no rendered export.
- It assumes no CKAN semantics.

## Endpoints

The portal roots are:

- `http://dataportal.ins.tn`
- `http://dataportal.ins.tn/en/API`
- `http://dataportal.ins.tn/en/UserGuide/Download`

The WebApi has four operation families: list sources and cubes, list the dimensions of a
cube, resolve dimension elements, and fetch observations. Four claims the spec made about the
wire are contradicted by the live portal and listed under 0.1.

On 2026-12-21 none of the four operations could be read: each POST answered `IncorrectRequest`,
and the web pages tried answered 403 or 404.

### Reconnaissance: another project's request shapes (not verified by this project)

The public project `tanitdata/ins-tunisia-mcp`, at commit `d3dd93a`, file
`ins_mcp/xml_build.py`, records two request shapes as working in June 2026. This project has
not verified either of them.

- `GetDimensionElements` addressed as
  `<QueryMessage><DataWhere><DimensionId WithData="true">ID</DimensionId></DataWhere></QueryMessage>`.
- One frequency code per request (`Y`, `Q` or `M`, with `S` refused), where this project sends
  the mask `Y|M`.

Neither could be tried out on 2026-12-21, because the portal refused everything. The
`GetDimensionElements` shape was sent that day and was refused like every other request
([`REVERIFY-2026-12-21.md` § 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-another-projects-requests)).
Both need a live probe by this project once the portal answers.

## Data model and attribution

The core types are `StatisticalCube`, `DimensionElement`, `Observation`, `Coverage`,
`Attribution` and `DataResponse`.

Every data-bearing response includes attribution, and no observation payload goes out without
source attribution. The attribution sentence names the indicator's source and unit and, where
the portal gives it, `indicator metadata last edited <ISO 8601>`. That time is the dictionary
entry's edit time, not the data vintage, and no time zone is stated. Every result also
carries `source.terms` (#178).

Declared coverage, actual coverage and availability flags are kept separate.

## Query patterns and caching

A question takes three steps: search the cubes, resolve the dimensions, fetch the
observations.

`search_ins_indicators` ignores accents and matches the French names. It does not match by
similarity, and an English query must be translated first. An unknown cube id returns
suggestions.

Catalogue metadata and observations are cached differently:

- Catalogue metadata is cached for 24 hours with 12 hours of grace, on disk when
  `TN_INS_CACHE_DIR` is set and in memory otherwise.
- Observations are never cached and there is no deduplication window, so portal downtime
  fails clearly (see [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4).
- The [recorded catalogue](#the-recorded-catalogue) is not a cache entry. It is never written
  to the cache, and it writes nothing new to disk.

### The recorded catalogue

The program ships the `GetStructure` answer recorded from the portal on 2026-08-02: 78 cubes
with their dimensions and declared periods, no observation, 67 KB. The file is
`crates/tn-ins-client/recorded/get_structure.xml`, which is `fixtures/ins/get_structure.xml`
byte for byte. The decision and its trade-offs are
[ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md).

With no catalogue in the cache, the portal is asked for one and given 20 seconds, plus a
quarter of a second so that a cached catalogue past its age is served first. The recording is
used when that request ends as `upstream_rejected` or `portal_unavailable`. An
HTTP 404 on an operation counts as a refusal. The failure is remembered for 60 seconds: a
call inside that window answers from the recording at once, and the first call after it asks
the portal again. A refusal this family makes itself, such as plaintext switched off, stays a
failure.

What the tools answer from the recording:

| Tool | Answer |
|---|---|
| `list_ins_cubes`, `describe_ins_cube`, `fetch` | `retrieved_at` 2026-08-02T12:50:11Z, the `stale` caveat with its age, and a `partial_coverage` caveat that names the recording and its date |
| `describe_ins_cube` | also reports the cube as not readable right now |
| `search` | each hit carries the same date, and the `source_status` and `caveats` keys say that the recording was used |

A refusal decided from the recording says so. `no cube matching …` and `… is not a dimension
of cube …` carry a suggestion that names the recording and its date, because a cube or
dimension added since then is not in it. The recording's declared period turns no window of
years away: the portal is asked.

No element list and no observation ships. `search_ins_indicators` needs an element list and
`get_ins_observations` needs `GetData`, so both still need the portal. A refusal ends as
`upstream_rejected`. A portal that stays silent is given 20 seconds and ends as
`portal_unavailable`. Either failure carries a suggestion saying INS is not serving its
catalogue either, so the arguments are not the cause. An element list read in the last 36
hours is still cached and can answer a search.

## Limits, security and errors

The source is public and keyless. It is served over plain HTTP only, because port 443 resets.
Every result carries a `plaintext_transport` caveat. `TN_REFUSE_PLAINTEXT=1` refuses the
portal, and remote mode refuses it unless `TN_REFUSE_PLAINTEXT=0`.

The rate limit is 2 req/s with burst 3, and the request timeout is 180 seconds, because
`GetData` calls take minutes and return up to 29 MB (`RateProfile::for_host` in
`crates/tn-http/src/rate.rs`).

The XML client is XXE-safe. The spec also requires that response structure is validated
before mapping and that mandatory attribution is preserved.

Errors:

- An empty cube and a no-data cube are distinguished.
- A dimension match without confidence returns suggestions, not guesses.
- Malformed XML returns a structured upstream error. For the catalogue request, the
  [recorded catalogue](#the-recorded-catalogue) answers in place of an `upstream_rejected` or
  `portal_unavailable` failure when the cache has nothing to serve.
- Portal downtime fails clearly for observations and does not serve stale observation data
  silently. The tools that only list and describe cubes answer from the recorded catalogue and
  say so.
- A portal call that fails as `upstream_rejected` or `portal_unavailable` after the catalogue
  came from the recording suggests that the portal's state is the cause, not the arguments.

## Configuration, tests and deployment

`TN_INS_CACHE_DIR` is the only INS-specific environment variable. It names a directory, not a
file, because `Cache::open` takes a single-owner lockfile inside it. Unset, the catalogue
lives in memory and is refetched on the next start. It is opt-in so that a stdio server
spawned by a desktop client does not scatter state through a home directory uninvited. The
directory is created `0700`. An existing one that belongs to another user, or that group or
others can write to, is refused and the catalogue stays in memory (ADR-0009;
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md)).

`TN_INS_BASE_URL`, `TN_INS_RPS` and `TN_INS_CATALOGUE_CACHE_PATH` were specified and do not
exist. The portal host is a compiled security control and the rate limit is a portal profile
in `tn-http`. The cache path became `TN_INS_CACHE_DIR` when the single-owner lock made a
directory the unit of ownership.

The code is `tn-ins-client` and the server `tn-ins-mcp`; the current crate inventory is
[`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4.

Tests:

- Fixture tests for XML request and response pairs.
- Parser tests.
- Attribution invariant tests.
- Dictionary-search tests.
- Fuzz targets over the XML parsers (`ins_xml`, in `fuzz/`).
- Live integration tests behind the `live-tests` feature.

The program is a static binary and speaks stdio by default. The cache directory is optional.
Without it the catalogue is fetched on each start: 67 KB, plus 2.3 MB for the indicator
dictionary on first use. The first run creates the directory and its lockfile. A second
process against the same directory gets `CacheError::AlreadyOwned` rather than corrupting it,
and falls back to memory. The lock is the operating system's, so a crashed server leaves
nothing to clear. The program also carries the 67 KB
[recorded catalogue](#the-recorded-catalogue), which needs no directory and no setting.
