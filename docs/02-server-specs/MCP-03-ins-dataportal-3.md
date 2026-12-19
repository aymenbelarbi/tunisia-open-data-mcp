# MCP-03 — dataportal.ins.tn National Statistics INS

## 0. Document control
- **MCP name:** tn-ins-mcp
- **Tier:** 1
- **Source portal:** http://dataportal.ins.tn
- **Underlying platform:** Proprietary Prognoz BI/statistics platform
- **Target language:** Rust
- **Dependency model:** Standalone; not CKAN.

## 0.1 Implementation status — 2026-08-03, corrected through 2026-12-18

Built and merged. Six tools: four over all four WebApi operations, and the generic `search` and `fetch`
for clients that can call only those two (`search` matches cube names, `fetch` returns what a cube
measures and its dimensions, with no `url` because INS has no per-cube page this server could verify).
The golden list is [`tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt).

| Spec name | Implemented as | Notes |
|---|---|---|
| `searchstatisticalcubes` | `list_ins_cubes` | 78 cubes: `C_NSO` plus 77 `OBJ*` |
| `listcubedimensions` | `describe_ins_cube` | |
| `resolvedimensionelement` | `search_ins_indicators` | Accent-folding search over a 7,361-node tree |
| `getobservations` | `get_ins_observations` | Pages at 40 series or `limit` values (500 unasked, 1,000 at most); `next_offset` points at the first value left out. Several indicators with no series are named in `source_status` and a caveat (#152) |
| `refreshcatalogue` | *not a tool* | Caching is internal; a refresh tool would expose an operational lever to a model |

Four spec claims turned out to be wrong against the live portal, all recorded in
`RECON-2026-08.md` §5:

1. **`C_FOREIGNTRADE` does not exist here.** It is a stock Prognoz sample. The real
   foreign-trade cube is `OBJ5259409`.
2. **`GetDimensionElements` takes child elements, not attributes.** The attribute form
   returns `Success` with an empty dimension.
3. **The indicator dimension is a tree, not a list** — 7,361 elements, 1,266 with
   children, nested seven deep. Paths are load-bearing: names repeat across branches.
4. **`GetData` uses an attribute for `SourceId`**, disagreeing with
   `GetDimensionElements` in the same API.

### §7's "empty cube vs no-data cube" requirement

Satisfied, and it needed a second operation to satisfy (`get_ins_observations` also reports `source_status` per requested indicator when several are asked for). `GetData` returns an identical
63-byte document for *every* kind of absence — wrong period, nonexistent element,
grouping node, nonexistent cube. **`GetDataBorders` is what tells them apart**: `0..0`
means the selection has no data at any period, while a real range alongside an empty
`GetData` means the window was wrong. `get_ins_observations` calls it whenever the result
is empty and reports which case it is.

### §3's attribution invariant

Satisfied, but **not** from the observation response — `GetData` carries no `SOURCES`,
`METHODOLOGY` or `TIMESTAMP`. Attribution comes from the indicator element's own metadata,
which is fetched during search and therefore known before any value is requested. That
makes the invariant structural rather than a step someone must remember.

### Monthly data: unobserved, and what is pinned instead (2026-12-19)

The portal documents annual and monthly data. No monthly `GetData` or `GetDataBorders`
response has been recorded: every INS operation was refused from the development network on
2026-12-11 (`docs/07-reference/REVERIFY-2026-12-11.md`), and recording is an opt-in live
step that was not run. `fixtures/ins/getdata_monthly_handbuilt.xml`,
`getdataborders_monthly_handbuilt.xml` and `getdataborders_monthly_years_handbuilt.xml` are
**hand-built** from the documented forms (`MONTHS:m.yyyy`; borders as `m.yyyy` or as years)
and say so inside the file. They pin what this code does with those forms: period labels
kept as sent, the monthly frequency, oldest-first ordering by year then month, borders text
kept in `start_raw` and `finish_raw` beside the year, and a border that reads as neither
form refused with its text. They are not evidence of what the portal sends.

Decision (Technical Lead, 2026-12-19): the tool accepts whole-year bounds only. A month
bound is refused with a message naming `yyyy`, the tool description says so, and a window
over a monthly cube returns every month of its years with a `partial_coverage` caveat. The
monthly code is kept because the portal documents it; Reconsider if a recording shows the
portal serves no monthly data, when the monthly variant and the `Y|M` mask should go.
Open: a live recording of one monthly indicator and its borders, run by the owner.

### One hazard the spec did not anticipate

An unrecognised `<Dimension Id>` is **not rejected** — the portal drops the constraint and
returns the whole cube. One mistyped id on `C_NSO` returns **251,141 observations and
29 MB** with `State="Success"`. So every dimension id a caller passes in `filters` is
checked against the cube's declared dimensions before any request is sent, and one the cube
does not have is refused locally instead of being sent.
`search_ins_indicators` does the same for its `dimension` argument, an empty dimension answer
is not cached, and `get_ins_observations` compares each observation's coordinates and period
with the request and says so in a caveat when they differ
(`docs/05-architecture/ins-request-checks.md`).

## 1. Domain and use cases
The INS portal holds statistical cubes for GDP, employment, population, CPI, trade, SDGs, and related time-series data.

### What this MCP should expose
- Search statistical cubes.
- Enumerate cube dimensions.
- Resolve dimension elements.
- Fetch observations.
- Refresh cached catalogue metadata.

### Primary user questions
- What was GDP from 2014 to 2017?
- Show population by governorate and sex.
- What is the unemployment trend?
- What is CPI for month Y?
- Which source cube covers a given indicator?

### Explicit exclusions
- No write operations.
- No rendered exports.
- No assumption of CKAN semantics.

## 2. Base URLs and endpoints
### Portal roots
- `http://dataportal.ins.tn`
- `http://dataportal.ins.tn/en/API`
- `http://dataportal.ins.tn/en/UserGuide/Download`

### Recognized operation families
- list sources/cubes
- list dimensions for a cube
- resolve dimension elements
- fetch observations

### Endpoint note
The exact wire-level endpoint shapes must be verified from the API page and the reference implementation before coding final request builders.

## 3. Data model
### Core types
- `StatisticalCube`
- `DimensionElement`
- `Observation`
- `Coverage`
- `Attribution`
- `DataResponse`

### Mandatory invariant
Every data-bearing response must include attribution. Do not allow an observation payload without source attribution. The attribution sentence names the indicator's source and unit and, where the portal gives it, `indicator metadata last edited <ISO 8601>` (the dictionary entry's edit time, not the data vintage, no time zone stated). Every result also carries `source.terms` (#178).

### Normalization rule
Keep declared coverage, actual coverage, and availability flags separate.

## 4. Query patterns
### Three-step chain
1. search cubes
2. resolve dimensions
3. fetch observations

### Resolution
`search_ins_indicators` ignores accents and matches the French names; it does not match by similarity, and an English query must be translated first. An unknown cube id returns suggestions.

### Catalogue vs data split
- Catalogue metadata is cached for 24 hours with 12 hours of grace; on disk when `TN_INS_CACHE_DIR` is set, in memory otherwise.
- Observations are never cached and there is no deduplication window: portal downtime must fail clearly (see [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4).

## 5. Tool definitions
- `searchstatisticalcubes`
- `listcubedimensions`
- `resolvedimensionelement`
- `getobservations`
- `refreshcatalogue`

## 6. Security and rate limiting
- Public keyless source, served over plain HTTP only (port 443 resets); every result carries a `plaintext_transport` caveat, and `TN_REFUSE_PLAINTEXT=1` refuses the portal, and remote mode refuses it unless `TN_REFUSE_PLAINTEXT=0`.
- Rate limit 2 req/s, burst 3, with a 180-second request timeout, because `GetData` calls take minutes and return up to 29 MB (`RateProfile::for_host` in `crates/tn-http/src/rate.rs`).
- XML parsing must be XXE-safe.
- Validate response structure before mapping.
- Preserve mandatory attribution.

## 7. Error handling
- Empty cube vs no-data cube must be distinguished.
- No-confidence dimension match should return suggestions, not guesses.
- Malformed XML should return structured upstream error.
- Portal downtime should fail clearly and not serve stale observation data silently.

## 8. Rust crate architecture
### Suggested crates
- `tn-ins-mcp`
- `prognoz-client`
- `cataloguecache`
- `fuzzymatch`
- `xmlrequest`
- `xmlresponse`
- `tools/*`

### Environment variables
- `TN_INS_CACHE_DIR` — the only INS-specific variable that exists. It names a *directory*,
  not a file, because `Cache::open` takes a single-owner lockfile inside it. Unset, the
  catalogue lives in memory and is refetched on the next start; it is opt-in so a
  stdio server spawned by a desktop client does not scatter state through a home
  directory uninvited. The directory is created `0700`; an existing one that belongs to another
  user or that group or others can write to is refused and the catalogue stays in memory
  (ADR-0009; `docs/04-ops-reference/DEPLOYMENT.md`).

`TN_INS_BASE_URL`, `TN_INS_RPS` and `TN_INS_CATALOGUE_CACHE_PATH` were specified and are **not implemented**:
the portal host is a compiled security control and the rate limit is a portal profile in `tn-http`, and the cache path became
`TN_INS_CACHE_DIR` when the single-owner lock made a directory the unit of ownership.

## 9. Testing plan
- Fixture tests for XML request/response pairs.
- Parser tests.
- Attribution invariant tests.
- Dictionary-search tests.
- Fuzz targets over the XML parsers (`ins_xml`, in `fuzz/`).
- Live integration tests behind the `live-tests` feature.

## 10. Deployment notes
- Static binary.
- stdio default.
- Cache directory **optional**, via `TN_INS_CACHE_DIR`. Without it the catalogue is
  fetched on each start — 67 KB, plus 2.3 MB for the indicator dictionary on first use.
- First run creates the directory and its lockfile; a second process against the same
  directory gets `CacheError::AlreadyOwned` rather than corrupting it, and falls back to
  memory. The lock is the operating system's, so a crashed server leaves nothing to clear.
