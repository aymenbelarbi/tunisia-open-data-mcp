# Performance measurement

An offline harness measures what this code does with a recorded portal answer: how long a tool call
takes, how many requests it makes upstream, how many bytes it downloads and returns, how much CPU time
and memory it uses, and what a protocol handshake costs. It measures **this code on recorded
fixtures**, not end-to-end latency to a live portal, and it states no target: it reports numbers and
leaves any budget to the owner (see "Budgets"). Why load is not tested against a target is in
`01-program/TESTING-STRATEGY.md`.

## Running it

```
# the report: tables on stdout, the whole document as JSON in PERF_OUT
PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture

# the same, with the two inputs at the parser limits (a 29 MB CSV and a 100,000-row workbook)
PERF_EDGE=1 PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture
```

`PERF_ITERATIONS` sets how many fresh servers each case is run on (default 15; the baselines use 15) and
`PERF_DATE` overrides the date written into the document. Use `--release` for timings: a debug build
is ten to thirty times slower on the parsers, and the default tests below run in whichever profile
`cargo test` was given. The harness is Linux only (it reads `/proc/self`); elsewhere CPU time and
memory read `n/a` and the budget tests do not apply. No network is used: every portal is a socket on
`127.0.0.1` answering from files in the repository, and no live-test feature is enabled.

## What it runs

- **Every tool the fixtures can drive**, once per transport, on a fresh server and portal, then a
  second time on the same server. The transports are an in-memory pipe carrying the stdio framing
  (legacy `initialize` handshake, revision 2025-11-25) and Streamable HTTP through the hosted edge
  with its bearer check (the stateless `server/discover` handshake, revision 2026-07-28; the edge runs
  with sessions off, so older revisions are measured on the pipe only).
- **Four workflows** a client would make for one question: find a dataset and read its record; from the
  cube list to a statistical series; from the inventory list to one agency's workbook; from the dataset
  listing to one dataset page. Tool calls, upstream requests, bytes, rows and the parse stage time are summed over the steps
  (`rows read` is `n/a` when no step's answer states it).
- **Eight identical calls at once** on one connection, for three tools, to show whether concurrent
  callers share an upstream request.
- **Connect and `tools/list` cost per protocol revision**, with the size of the tool list.
- **The heaviest legal call per tool**, each in its own process (see "Budgets").

The workload is in `tests/conformance/tests/perf_harness/cases.rs`.

## What is reported, and how

| Number | How |
|---|---|
| latency p50, p90, max | wall time of the call as the client sees it, nearest-rank over the iterations; a range, never asserted |
| upstream requests, bytes down | counted by the fake portal; exact |
| response bytes | the whole result, serialised, with the portal address and the clock written as fixed-width text; exact |
| rows returned, rows read | from the answer's own fields (`returned` or `count`, and `total_rows` or `total_in_catalogue`), where the answer states them; `n/a` where it does not |
| CPU time | user plus system time of the process, from `/proc/self/stat`, in ticks of 10 ms; over the iterations and divided by them, so a call under 10 ms reads as a mean |
| peak memory | growth of the process's peak resident set over what it held when the case began (`VmHWM`, reset through `/proc/self/clear_refs`); allocator reuse and earlier cases make small values noisy |
| stage split | the `parse`, `sanitise`, `serialise`, `size_check`, `upstream_fetch` and `validate` stage durations the servers already log, taken from one cold call per tool (the `stage_us_one_cold_call` member of each row in the JSON) |

The workspace forbids `unsafe` code, so there is no allocator counter and no `getrusage`: peak memory
is resident memory, not heap, and includes whatever the runtime holds. A parser's wall time ("parse
stage") is measured around the parse call itself.

Counts do not depend on the machine. A second run on one commit reproduces them exactly, and the test
`a_second_run_reproduces_every_count_and_the_baseline_holds` fails when two runs disagree or when a
count differs from a committed baseline. Timings, CPU time and memory depend on the machine and the
other load on it; they are compared on one runner or as ranges.

## The baseline

`tests/conformance/perf/baseline-2026-12-19-release.json` and `baseline-2026-12-19-debug.json` hold the
full documents, each with its date, the commit the work tree was at, the build profile, the iteration
count and the processor count. Both were taken on a shared four-processor build machine on 2026-12-19
at commit `68cebcc` plus the change that added the harness, with 15 iterations per case and the edge
inputs included. The release file is the one to read for timings. To replace a baseline after a
deliberate change, run the commands above and copy the output over the file; the count test then
holds the new counts.

One count in both files was updated by hand on 2026-12-19, not re-measured with the rest: the
`tools_list_bytes` of the six handshake cases rose by 210 bytes when `read_tabular_resource` gained
the keys and the sentence that name its [table preview](TABLE-PREVIEW.md) (#445). The new values
are the ones the count test measured. The timings in the files are still those of the first run. They were updated by hand again on
2026-12-19 for #213: the same six counts rose by 353 bytes when every text, list and map argument
began to advertise its size limit, and by 218 more for #214, which words the `sort` and `fields` grammar.

The `response_bytes` of the interior search and dataset cases and of the two workflows that contain them were also updated by hand on 2026-12-19 (#279, #340): the dataset answer gained `rows_total` per table, and the search answer now indexes each recorded slug once and carries a coverage caveat, because the harness serves one recorded listing page for every page of the crawl. The new values are the ones the count test measured.

What the first numbers show (release build; loopback portals; counts exact, timings approximate):

- A cold call makes one upstream request for most tools. The exceptions are the statistics tools:
  `search_ins_indicators` makes two (the catalogue and the 236 KB indicator dimension, 303 KB in all),
  `get_ins_observations` five (473 KB), and the interior ministry's `get_administrative_divisions`
  four (392 KB) and `get_interior_dataset` two. `read_environment_inventory` makes two (the page, then
  the workbook).
- A repeated call on one server makes no upstream request for the statistics, environment and interior
  tools (their answers are cached), except `get_ins_observations`, which makes one again (the cold call's five
  requests fall to the one that fetches the observations), and one for the CKAN tools, which cache nothing. The same holds over
  HTTP, where the edge is handed clones of one server as in a deployment.
- Eight identical calls at once: `describe_ins_cube` shares one upstream request across all eight,
  `read_environment_inventory` two, and `search_tunisian_open_data` makes eight.
- On loopback every call answers in under thirty milliseconds at the median. The heaviest are
  `get_administrative_divisions` (about 27 ms) and `get_ins_observations` (about 13 ms), and the
  stage split shows why: for the divisions the parse stage totals about 44 ms (summed over four pages
  parsed on several threads) against about 1 ms of upstream fetch. The time spent in this code is small
  and dominated by parsing HTML and XML; the time spent waiting for a real portal is not measured here.
- `tools/list` is 49,783 bytes on every revision with an `initialize` handshake and 49,844 on
  2026-07-28, for the data.gov.tn server's eleven tools; connecting costs about two milliseconds on the
  pipe and four over HTTP.
- Over HTTP a call costs within about a millisecond of the same call over the pipe on loopback.

These are measurements of one machine and a few recorded answers. They are not a claim about what a
portal-sized answer, a loaded host or a slow portal costs.

## What is not measured

Tools with no recorded fixture cannot be driven offline. They are listed here and in the JSON
(`unmeasured_tools`) so a gap does not look like a fast tool; `every_served_tool_is_measured_or_named_as_not`
fails when a served tool is in neither list.

| Tool | Why it is not measured |
|---|---|
| `fetch` | takes an id another tool issued; its cost is the cost of the tool that issued it |
| `find_agricultural_cooperatives` | no recorded agridata catalogue rows beyond one `package_search` row |
| `find_crop_production_data` | no recorded agridata catalogue rows beyond one `package_search` row |
| `find_cultural_events` | no recorded DataStore rows for the culture portal in fixtures/ |
| `find_cultural_sites` | no recorded DataStore rows for the culture portal in fixtures/ |
| `find_taxi_lines` | no recorded DataStore rows for the transport portal in fixtures/ |
| `find_transport_stops` | no recorded DataStore rows for the transport portal in fixtures/ |
| `find_water_resource_data` | no recorded agridata catalogue rows beyond one `package_search` row |
| `get_climate_observations` | no recorded agridata DataStore rows for climate readings |
| `get_resource_schema` | no recorded `resource_show` / DataStore schema answer for the national catalogue in fixtures/ |
| `list_climate_stations` | no recorded agridata DataStore rows for the climate stations |
| `list_organizations` | no recorded `organization_list` answer in fixtures/ |
| `query_tabular_dataset` | no recorded `datastore_search` answer for the national catalogue in fixtures/ |
| `read_pdf_resource` | as read_tabular_resource |
| `read_tabular_resource` | the file download is allowed only to the portals' own hosts and cannot be pointed at a loopback socket; the parser is measured directly in the worst-case set |

The name and distance filtering of the `find_*` tools, which scan a whole resource in memory, is
therefore not in the baseline; the INS indicator search over the largest recorded dimension is
(`search_ins_indicators`, whose repeated call, a scan of the cached dimension, takes a couple of
milliseconds in a release build). Live latency to the portals is a separate, manual, opt-in
characterisation and is not covered.

## The heaviest legal call per tool, and its budget

For each tool the harness runs the heaviest call it accepts on the recorded fixtures: the widest
window, the most indicators a call may name, the largest recorded page, and for the file readers an
input at the edge of the parser limits (`IngestLimits::default()` and the 32 MiB download cap). Each
case runs in a child process of the test binary, so its peak memory is its own, and records the child's
CPU time and peak resident growth. The file readers are run at the parser directly: the download of
`read_tabular_resource` and `read_pdf_resource` is allowed only to the portals' own hosts and cannot be
pointed at a loopback socket, and the cost of those tools is the parse. The inputs that are built in
memory are a CSV of 100,000 rows by 49 columns (4.9 million cells, 28.9 MB), an XLSX of 100,000 rows
by 10 numeric columns (3.3 MB), and a 200-page text PDF (403 KB). A hostile XLS recorded in the
repository (one cell far from the origin) is included to show the refusal is cheap.

| Case | Tool | Release CPU ms | Release peak KiB | Debug CPU ms | Debug peak KiB |
|---|---|---|---|---|---|
| `csv-at-the-cell-cap` | `read_tabular_resource` | 1263 | 303180 | 14097 | 311456 |
| `xlsx-at-the-row-cap` | `read_tabular_resource` | 580 | 42456 | 9103 | 45728 |
| `pdf-200-pages` | `read_pdf_resource` | 53 | 3756 | 783 | 9240 |
| `xlsx-largest-recorded` | `read_environment_inventory` | 0 | 2632 | 13 | 13548 |
| `xls-far-cell-refused` | `read_tabular_resource` | 0 | 1736 | 0 | 9964 |

Every other case, one per remaining tool, took at most 24 ms of CPU in the release build (at most
384 ms in the debug build) and grew peak memory by at most 5,072 KiB (release) or 6,920 KiB (debug).
CPU values are means over three runs in ticks of 10 ms, so a value under 10 ms is a mean of ticks.
All the cases, measured and budgeted, are in `tests/conformance/perf/budgets.json` and the baselines.

**How they relate to the deadline.** A call is answered within the 600-second tool deadline
(`TOOL_DEADLINE`, ADR-0012). Within it, a file parse waits at most 30 seconds for one of two parse slots
and runs at most 30 seconds (`PARSE_DEADLINE`, `crates/tn-mcp-common/src/blocking.rs`), the 60-second
parse allowance the deadline's budget assumes. The heaviest parse measured, the CSV at the cell cap, used
1.3 seconds of CPU in a release build, under five percent of the 30-second run limit, and 14 seconds in a
debug build, which is why the file readers' edge cases run in a release build. No budget is set above
the 30-second parse limit, since a parse that long is cut off.

**Budgets.** `tests/conformance/perf/budgets.json` holds a budget per case and per build profile. The
figures are a proposal derived mechanically from the numbers above, because no owner decision on them
exists yet: CPU is four times the measured value rounded up to 50 ms with a floor of 200 ms (ticks are
10 ms and a shared machine varies) and a ceiling of 30,000 ms; peak growth is twice the measured value
rounded up to a MiB with a floor of 32 MiB. The Technical Lead and the Security Owner confirm or
replace them; a budget changed in the file takes effect on the next run.

**Where it runs.** Two tests are in the default run of `cargo test -p tn-conformance`:
`the_heaviest_calls_stay_within_their_recorded_budgets` runs every case but the two at the parser edge
and fails when one exceeds its budget for the profile the tests were built in, and
`a_deliberately_lowered_budget_is_reported_as_exceeded` runs the same measurements against budgets cut to
a hundredth and asserts that the check reports them. The two edge cases are
`the_edge_of_the_limits_stays_within_budget`, ignored by default because a debug build needs about
half a minute for each:
`cargo test -p tn-conformance --release --test perf_harness -- --ignored the_edge`. A case over its
budget is a finding to investigate (a regression, or a budget that needs the owner), and an input that
exceeds the budget is to be reproduced as a regression case and opened as its own issue; this document
does not widen into parser isolation (#70).

**Margins and flakiness.** CPU time and resident memory vary with the machine and its load, so the
budgets carry a fourfold margin on CPU and twofold on memory; a repeated failure on a quiet machine
means a real change, a single one on a busy machine does not.

## INS indicator search and key lookup

Decision (2026-12-19, #198): key lookup changed, search left as a scan. Naming the coordinates of
an observation answer now uses a key map built once per dimension per call
(`DimensionElements::key_index`), which takes a 14,400-coordinate answer on a 7,361-element
dimension from 560 ms to under 1 ms. Indicator search still folds every name on every query; after
two allocation cuts it takes about 8.5 ms on a 7,361-element tree, which is not worth a stored
folded-name list.

Measured on 2026-12-19 on a shared build machine (Intel Xeon Processor, 4 cores, 15 GiB of memory,
other builds running), release profile, at commit `4217844` plus the change, 21 runs per figure,
offline. The trees are the recorded region dimension (`fixtures/ins/dimension_regions.xml`, 2,374
elements, the recorded dimension with the most elements) and a synthetic tree of 7,361 elements
built in the test, the size of the live indicator dimension, which no recorded fixture reaches.
Command:
`cargo test -p tn-ins-client --release --test lookup_cost -- --ignored report --nocapture`
(`crates/tn-ins-client/tests/lookup_cost.rs`).

| Dimension | Operation | Before, min / median / max ms | After, min / median / max ms |
|---|---|---|---|
| regions (2,374) | search, any of four query shapes | 0.87 / 0.89 to 1.03 / 13.0 | 0.58 / 0.61 to 0.64 / 8.7 |
| synthetic (7,361) | search, exact name (1 match) | 16.5 / 16.6 / 22.8 | 8.8 / 11.2 / 13.6 |
| synthetic (7,361) | search, prefix, contains or accented (6,095 matches) | 18.3 / 23.5 to 24.2 / 31.6 | 8.4 / 8.5 to 8.6 / 12.7 |
| regions (2,374) | name 360 coordinates | 2.58 / 2.63 / 6.73 | 0.09 / 0.09 / 0.13 |
| regions (2,374) | name 14,400 coordinates | 130.5 / 141.0 / 155.4 | 0.30 / 0.33 / 4.48 |
| synthetic (7,361) | name 360 coordinates | 9.57 / 13.8 / 17.9 | 0.44 / 0.48 / 4.58 |
| synthetic (7,361) | name 14,400 coordinates | 556.4 / 639.8 / 722.2 | 0.77 / 0.83 / 5.06 |

"Before" for coordinates is one walk of the tree per observation, as the observation handler did;
"after" is the key map. 360 coordinates is a realistic answer (a few indicators over a few years
and regions); 14,400 is a large one. The search changes are two: the answer's match records
(cloned attribution, joined path) are built for the hits returned, not for every hit, and the
text fold that compares names makes one intermediate string instead of three.

Share of a call: the harness's recorded `search_ins_indicators` call (baseline above) spends about
2.7 ms parsing the 236 KB dimension and answers a repeated call from the cache in about 1.8 ms at
the median; against the statistics portal, whose requests are allowed 180 seconds per attempt, the
8.5 ms scan is not a material share. The coordinate walk was: 560 ms of one worker's time per
large answer, without yielding.

Guard: `naming_coordinates_does_not_grow_with_the_dimension` in
`crates/tn-ins-client/tests/lookup_cost.rs` names 20,000 coordinates on a 736-element and on a
7,360-element tree in one process and fails if the larger takes four times the smaller or more
(a walk per key reads about ten; the key map reads about one). `the_index_agrees_with_a_walk` in
the same file holds the key map to the walk's answer for every key. Allocation counts are not
reported: the workspace forbids `unsafe`, so no counting allocator is installed.

## Thresholds

The harness reports numbers. It sets no latency or regression threshold: the owner sets any budget from
the baselines above, and the byte limits that already exist (the 1 MiB response limit, the 32 MiB
download limit, the parser limits) are enforced, not measured here. Response size by tool and envelope
part is in [RESPONSE-SIZES.md](RESPONSE-SIZES.md).
