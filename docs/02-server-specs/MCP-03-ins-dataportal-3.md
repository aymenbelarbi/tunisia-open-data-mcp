# MCP-03 — dataportal.ins.tn National Statistics INS

`dataportal.ins.tn` is the portal of the national statistics institute (INS): cubes of figures on GDP, jobs,
population, prices, trade and the development goals, on a Prognoz BI platform. `tn-ins-mcp` reads it through
its WebApi. This page is for a reviewer or a contributor.

**The portal refuses requests from abroad.** Until it answers again, the program lists and describes the cubes
from a [recorded catalogue](#the-recorded-catalogue), and says so.

| Date | Abroad | In Tunis |
|---|---|---|
| August 2026 | everything answers | not asked |
| between 2026-12-07 and 2026-12-11 | it begins to refuse | not asked |
| 2026-12-21, 23:06 to 23:15 UTC | every POST to `/WebApi/` answers `IncorrectRequest`, whatever it holds; the web pages answer 403 or 404. So the cause is not the request ([`REVERIFY-2026-12-21.md` § 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)) | not asked |
| 2027-01-01 | no answer | the web pages answer 200. The four operations need a POST, which was not tried ([`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) § 1 and § 4) |

| | |
|---|---|
| Portal | http://dataportal.ins.tn |
| Platform | Proprietary Prognoz BI/statistics platform; not CKAN, so no CKAN semantics apply |
| Program | `tn-ins-mcp`, standalone and built on `tn-ins-client` |
| Tools | 6: four over the four WebApi operations, plus the generic `search` and `fetch` ([`tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt)) |
| Scale | 78 cubes: `C_NSO` plus 77 `OBJ*`; an indicator tree of 7,361 nodes |
| Wire evidence | [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5 |

The diagram shows a call without `availability_only` and without `frequency` ([arguments added by
#504](#optional-arguments-and-fields-504)).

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

The program is built. Four tools cover the four WebApi operations. Two more, `search` and `fetch`, serve the
clients that can call only those: `search` matches the names and ids of cubes, then their descriptions, and
`fetch` returns what a cube measures and its dimensions. It gives no `url`, because INS has no page for a cube.

![A sequence between the assistant, tn-ins-mcp and the portal of the statistics institute. The assistant lists the cubes, and the program asks GetStructure once a day. It searches an indicator, and the program asks GetDimensionElements. It asks for observations, and the program sends GetData. If no value comes back the program asks GetDataBorders: years 0 to 0 mean that there is no data at any period, other years mean that the window was wrong. The answer carries the source of the indicator.](../assets/diagrams/ins-question-sequence.svg)

| Spec name | Implemented as | Notes |
|---|---|---|
| `searchstatisticalcubes` | `list_ins_cubes` | 78 cubes: `C_NSO` plus 77 `OBJ*` |
| `listcubedimensions` | `describe_ins_cube` | |
| `resolvedimensionelement` | `search_ins_indicators` | Accent-folding search over a 7,361-node tree |
| `getobservations` | `get_ins_observations` | Pages at 40 series or `limit` values (500 unasked, 1,000 at most); `next_offset` points at the first value left out. Several indicators with no series are named in `source_status` and a caveat (#152) |
| `refreshcatalogue` | *not a tool* | The cache refreshes itself, and a model should not operate the server |

### Optional arguments and fields (#504)

Every argument of each tool is in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#tn-ins-mcp--national-statistics-6-tools). These are
optional:

| Tool | New argument or field | What it does |
|---|---|---|
| `list_ins_cubes`, `describe_ins_cube` | result `declared_period` (`start_year`, `finish_year`) | The years the cube declares, present when the catalogue has both and both are above 0. It is the cube's claim and not a measurement |
| `search_ins_indicators` | argument `parent`: an element key, or `root` | Without `query`, lists the direct children (for `root`, the top level) in the portal's order, up to `limit`. With `query`, searches the elements below `parent` at any depth. An unknown key is `not_found` |
| `search_ins_indicators` | argument `query` is now optional | A call with neither `query` nor `parent` is `invalid_arguments` |
| `search_ins_indicators` | result `matches[].children` | The number of direct children, 0 for a leaf |
| `search_ins_indicators` | result `matches[].aggregate` | Present when the element carries the portal's `ISCALCULATED` attribute: `true` when it holds text, `false` when it is empty |
| `get_ins_observations` | argument `frequency`: `annual`, `quarterly` or `monthly` | This server keeps the values of that grain out of what INS returns. Another value is `invalid_arguments` naming the three |
| `get_ins_observations` | result `frequencies` | The grains of the answer's values over all pages; omitted when there are no values. Several grains add a `partial_coverage` caveat |
| `get_ins_observations` | argument `availability_only` | After the usual dimension checks, sends `GetDataBorders` and no `GetData` |
| `get_ins_observations` | result `available_years` (`first_year`, `last_year`) | Set by `availability_only`, absent when INS reports no data |

When INS refuses a `GetData` or `GetDataBorders` request while its catalogue works, the error carries a
`suggestion` of what to check. INS gives no reason, and none is claimed. The scale of a series of `C_NSO` is in
`coordinate_labels.UNITS`.

### Four claims of the spec the live portal contradicted

| The spec said | The portal |
|---|---|
| Foreign trade is the cube `C_FOREIGNTRADE` | it does not exist: the name is a sample of Prognoz. The cube is `OBJ5259409` |
| `GetDimensionElements` takes attributes | it takes elements. With attributes it answers `Success` and an empty dimension |
| The indicators are a list | they are a tree: 7,361 elements, 1,266 with children, seven levels. Names repeat, so the path matters |
| `SourceId` is written the same way everywhere | it is an attribute in `GetData` and an element in `GetDimensionElements` |

Evidence: [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5.

### Empty cube and no-data cube are told apart

`GetData` answers the same 63 bytes for a wrong period, an element that does not exist, a heading of the tree
and a cube that does not exist. `GetDataBorders` tells them apart:

| `GetDataBorders` says | It means |
|---|---|
| `0..0` | the selection has no data at any period |
| real years | the years asked for were wrong |

`get_ins_observations` asks it each time INS returns no value, and says which case it is. An answer emptied by
`frequency` needs no extra request, because INS did return values. With several indicators, `source_status`
says it for each.

### Attribution comes from the indicator, not from the observation

`GetData` carries no `SOURCES`, `METHODOLOGY` or `TIMESTAMP`. They belong to the indicator, which is read during
the search, before any value is asked for. So no value can leave without its source.

### Monthly data is unobserved (2026-12-19)

The portal documents annual and monthly data. No monthly answer has been recorded: INS refused every request
on 2026-12-11 and 2026-12-21 (`docs/07-reference/REVERIFY-2026-12-21.md`).

| Point | |
|---|---|
| Files written by hand from the documentation, which say so inside | `getdata_monthly_handbuilt.xml`, `getdataborders_monthly_handbuilt.xml`, `getdataborders_monthly_years_handbuilt.xml` in `fixtures/ins/` |
| What they hold | what this code does with `MONTHS:m.yyyy`: labels kept as sent, oldest first, borders kept in `start_raw` and `finish_raw` beside the year, and a border that reads as neither form refused |
| What they are not | evidence of what the portal sends |
| Decision (Technical Lead, 2026-12-19) | the tool takes whole years only. A month is refused with a message that names `yyyy`. A monthly cube returns every month of the years asked for, with a `partial_coverage` caveat |
| Review it | if a recording shows that the portal serves no monthly data: the monthly form and the `Y\|M` mask then go |
| Open | a live recording of one monthly indicator and its borders, by the owner |

### An unrecognised dimension id returns the whole cube

The portal does not refuse a `<Dimension Id>` it does not know. It ignores it and returns everything: one
mistyped id on `C_NSO` brings 251,141 observations, 29 MB, and `State="Success"`.

| Check | Where |
|---|---|
| Every dimension in `filters` is one the cube declares, or nothing is sent | `get_ins_observations` |
| The `dimension` argument is checked the same way | `search_ins_indicators` |
| An empty answer about a dimension is not cached | the client |
| The coordinates and period of each observation are compared with the request, and a difference is a caveat | `get_ins_observations` |

Details: [`ins-request-checks.md`](../05-architecture/ins-request-checks.md).

## Domain, questions and exclusions

| A user asks | The program |
|---|---|
| Which cube covers this indicator? | `list_ins_cubes`, `search` |
| What was GDP from 2014 to 2017? | `search_ins_indicators`, then `get_ins_observations` |
| Population by governorate and sex? | the same, with two dimensions in `filters` |
| How has unemployment moved? Consumer prices in a given month? | the same |

It writes nothing, makes no picture or file, and assumes nothing of CKAN.

## Endpoints

| Address | |
|---|---|
| `http://dataportal.ins.tn` | the portal |
| `http://dataportal.ins.tn/en/API` | its documentation |
| `http://dataportal.ins.tn/en/UserGuide/Download` | its guide |

| Operation | Gives |
|---|---|
| `GetStructure` | the cubes and their dimensions |
| `GetDimensionElements` | the elements of a dimension |
| `GetData` | observations |
| `GetDataBorders` | the years that hold data |

On 2026-12-21 none of the four could be read.

### Reconnaissance: forms this project has not verified

Every row is reconnaissance-required: no live probe of this project backs it.

| Form | What is assumed or open | What the code does |
|---|---|---|
| Quarters as `QUARTERS:n.yyyy`, `n` from 1 to 4 | assumed from `YEARS:yyyy` and `MONTHS:m.yyyy`, which were recorded | reads it. `fixtures/ins/getdata_quarterly_handbuilt.xml` is written by hand with invented values |
| `GetData` without `Period` | no recorded answer with data. The one recorded is the `IncorrectRequest` of 2026-12-21, when everything was refused ([`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md)) | sends it for `frequency: quarterly` and for a call without years |
| The mask `Y\|M` | whether it leaves quarters out; whether `Y\|Q\|M` is accepted | sends `Y\|M` |
| `GetDataBorders` years of a quarterly selection | how they are written | reads `yyyy` and `n.yyyy` |
| `GetDimensionElements` as `<QueryMessage><DataWhere><DimensionId WithData="true">ID</DimensionId></DataWhere></QueryMessage>` | never seen to answer `Success`. Refused on 2026-12-21, like everything ([§ 11](../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests)) | does not build it |
| One frequency code per request (`Y`, `Q` or `M`) | the same | does not build it |
| A flag "has data" for each indicator | `GetDataBorders` with an empty block on the measure dimension is a way to try. Its "no range" is 0 and 0 ([`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) § 5.5.1) | not built |
| A first year before 1900 for a selection without data | not known | `availability_only` would report it as a year with data |
| `UNITS` in `GetData` for a cube other than `C_NSO` | not observed | |
| A non-empty `ISCALCULATED` on an indicator outside the 797 recorded | not observed | |

All need a live probe once the portal answers.

## Data model and attribution

![A star schema. In the middle stands an observation: a period, a unit and a value as text. Around it stand its dimensions: the indicator, which carries the attribution, the region, the scale and any dimension of the cube's own. The cube declares its dimensions and the years it covers.](../assets/diagrams/ins-cube-star.svg)

| Point | Rule |
|---|---|
| Attribution | on every result. It names the indicator's source and unit and, when the portal gives it, `indicator metadata last edited <ISO 8601>`: the time the entry was edited, not the age of the data, with no time zone stated |
| Terms | every result carries `source.terms` (#178) |
| Years declared | `declared_period`: what the cube claims |
| Years that hold data | `available_years`: what `GetDataBorders` says for one selection. It does not say that every year between has a value |
| Frequency | `annual` (`YEARS`), `quarterly` (`QUARTERS`), `monthly` (`MONTHS`), or the portal's own word |
| Dates | a year (`yyyy`), a month (`m.yyyy`) or a quarter (`n.yyyy`) gets `period_start` and `period_end`. Any other label is returned as sent, without them |
| Order | oldest first when every point has a `period_start`, otherwise the portal's order |
| A quarter | written `yyyy-Qn`, and declared `transformed` in `field_classes`. [Not verified](#reconnaissance-forms-this-project-has-not-verified) |
| `ISCALCULATED` | kept when sent. In the recorded region dimension seven elements hold a formula (the root and the macro-regions); in the recorded indicators it is empty on all 797 |

## Query patterns and caching

| To find an indicator | |
|---|---|
| By words | accents are ignored and French names are matched. There is no search by likeness, so translate an English question first |
| By level | `parent: root` lists the top, and the `key` of a hit, passed as `parent`, lists its children |
| Past `limit` (50 at most) | a list has no `offset`: add a `query` under the same `parent` |
| A cube id that does not exist | returns suggestions |

What `get_ins_observations` sends:

| Call | Data requests |
|---|---|
| Both years, `frequency` absent, `annual` or `monthly` | `GetData` with `<Period From To Frequency='Y\|M'>` |
| One year | `GetDataBorders` to complete the window, then as above |
| No year | `GetData` with no `Period` |
| `frequency: quarterly`, with or without years | `GetData` with no `Period`; the years are applied by this server and a caveat says so |
| `availability_only: true` | `GetDataBorders` alone |
| Any of them, when no value comes back | one `GetDataBorders` more |

Cases to know:

| Case | The answer |
|---|---|
| Values came, none of the `frequency` asked for | outcome `data`, and a caveat that names the frequencies INS did return |
| `quarterly`, and every quarter lies outside the years | `outside_range`, with the first and last year of those quarters |
| `quarterly`, no value, and INS reports years that do cover yours | `data`, and a caveat that it does not show whether quarters exist |
| `availability_only` with `frequency`, `limit` or `offset` | they are ignored, and a caveat says so. An unknown frequency is still refused. The years cover all the keys together, and the keys are not checked |

| Kept | How long |
|---|---|
| The catalogue | 24 hours, and 12 more when a refresh fails. On disk if `TN_INS_CACHE_DIR` is set |
| Observations | never: if the portal is down, the call fails ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) § 4) |
| The [recorded catalogue](#the-recorded-catalogue) | part of the program, not of the cache |

### The recorded catalogue

The program ships the answer of `GetStructure` of 2026-08-02: 78 cubes, their dimensions and declared years, no
observation, 67 KB (`crates/tn-ins-client/recorded/get_structure.xml`, the same bytes as
`fixtures/ins/get_structure.xml`).

![A catalogue read in the last 24 hours is used from the cache. Otherwise the institute's portal is asked and given 20 seconds. If it answers, the new catalogue is used. If it refuses, a catalogue read less than 36 hours ago is used. With none, the recording of 2 August 2026 inside the program is used, and the answer gives its date. Figures are never recorded.](../assets/diagrams/adr-0017-recorded-catalogue.svg)

| Step | |
|---|---|
| Nothing in the cache | the portal is asked, for 20 seconds and a quarter: the quarter lets a cached catalogue past its age go first |
| `upstream_rejected` or `portal_unavailable`; a 404 counts as a refusal | the recording answers |
| The next 60 seconds | it answers at once. After that the portal is asked again |
| A refusal of this family's own, such as plain HTTP switched off | stays a failure |

| Tool | From the recording |
|---|---|
| `list_ins_cubes`, `describe_ins_cube`, `fetch` | `retrieved_at` 2026-08-02T12:50:11Z, the `stale` caveat with its age, and a `partial_coverage` caveat that names the recording |
| `describe_ins_cube` | also says that the cube cannot be read now |
| `search` | each hit carries the date; `source_status` and `caveats` say that the recording was used |
| A refusal such as `no cube matching …` or `… is not a dimension of cube …` | names the recording and its date, because a newer cube is not in it. Its declared years refuse no window: the portal is asked |
| `search_ins_indicators`, `get_ins_observations` | still need the portal. They end as `upstream_rejected`, or as `portal_unavailable` after 20 seconds, and say that INS serves no catalogue either, so your arguments are not the cause. A list of elements read in the last 36 hours can still answer a search |

Why: [ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md).

## Limits, security and errors

| Subject | Rule |
|---|---|
| Access | public, no key |
| Transport | plain HTTP only: port 443 resets. Every result carries a `plaintext_transport` caveat. `TN_REFUSE_PLAINTEXT=1` refuses the portal, and remote mode refuses it unless `TN_REFUSE_PLAINTEXT=0` |
| Rate | 2 req/s, burst 3 |
| Time | 180 seconds for a request: `GetData` can take minutes and return 29 MB (`RateProfile::for_host` in `crates/tn-http/src/rate.rs`) |
| XML | read without external entities (XXE), and checked before it is used |

| Situation | Outcome |
|---|---|
| No data, or a wrong window | told apart |
| A dimension that cannot be matched surely | suggestions, not a guess |
| Malformed XML | a structured error. For the catalogue, the [recorded one](#the-recorded-catalogue) answers if the cache is empty |
| The portal is down | observations fail. Lists and descriptions come from the recording, and say so |
| A call fails after the catalogue came from the recording | the error says that the portal is the likely cause, not your arguments |

## Configuration, tests and deployment

`TN_INS_CACHE_DIR` is the only variable of this program:

| Point | |
|---|---|
| It names | a directory, because `Cache::open` keeps a lock inside it |
| Not set | the catalogue stays in memory and is read again at each start: 67 KB, and 2.3 MB for the indicators on first use. This is the default, so that a program started by a desktop client leaves nothing in your home folder |
| Created | with mode `0700`. A directory of another user, or one that others can write to, is refused and memory is used (ADR-0009; [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md)) |
| A second program on it | gets `CacheError::AlreadyOwned` and uses memory. A crash leaves nothing to clear |
| Not offered | `TN_INS_BASE_URL`, `TN_INS_RPS`, `TN_INS_CATALOGUE_CACHE_PATH`: the host is a security control, and the rate belongs to `tn-http` |

The code is `tn-ins-client` and the program `tn-ins-mcp`
([`repo-architecture.md`](../05-architecture/repo-architecture.md) § 4).

| Tests | |
|---|---|
| Recorded pairs of request and answer, and the parsers | |
| Attribution, and the search of the dictionary | |
| Fuzzing of the XML parsers | `ins_xml`, in `fuzz/` |
| The optional arguments, against a stand-in portal | `crates/tn-ins-client/tests/coverage.rs`: what is sent for each `frequency`, years applied to quarters, `parent`, `availability_only`, declared years, the search of descriptions, the suggestion on a refusal |
| Files written by hand, `*_handbuilt*` | monthly, quarterly and other forms no recording shows ([`fixtures/ins/README.md`](../../fixtures/ins/README.md)). They hold what the code does, and prove nothing about the portal |
| Live | behind `live-tests` |

One static program, over stdio unless told otherwise.
