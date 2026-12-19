# Performance measurement

An offline harness measures what this code does with a recorded portal answer: how long a tool call
takes, how many requests it makes upstream, how many bytes it downloads and returns, how much CPU time
and memory it uses, and what a protocol handshake costs. It measures **this code on recorded
fixtures**, not end-to-end latency to a live portal, and it states no target: it reports numbers and
leaves any budget to the owner. Why load is not tested against a target is in
`01-program/TESTING-STRATEGY.md`.

## Running it

```
# the report: tables on stdout, the whole document as JSON in PERF_OUT
PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture
```

`PERF_ITERATIONS` sets how many fresh servers each case is run on (default 15; the baselines use 15) and
`PERF_DATE` overrides the date written into the document. Use `--release` for timings: a debug build
is ten to thirty times slower on the parsers, and the default tests run in whichever profile
`cargo test` was given. The harness is Linux only (it reads `/proc/self`); elsewhere CPU time and
memory read `n/a`. No network is used: every portal is a socket on
`127.0.0.1` answering from files in the repository, and no live-test feature is enabled.

## What it runs

- **Every tool the fixtures can drive**, once per transport, on a fresh server and portal, then a
  second time on the same server. The transports are an in-memory pipe carrying the stdio framing
  (legacy `initialize` handshake, revision 2025-11-25) and Streamable HTTP through the hosted edge
  with its bearer check (the stateless `server/discover` handshake, revision 2026-07-28; the edge runs
  with sessions off, so older revisions are measured on the pipe only).
- **Four workflows** a client would make for one question: find a dataset and read its record; from the
  cube list to a statistical series; from the inventory list to one agency's workbook; from the dataset
  listing to one dataset page. Tool calls, upstream requests, bytes and rows are summed over the steps.
- **Eight identical calls at once** on one connection, for three tools, to show whether concurrent
  callers share an upstream request.
- **Connect and `tools/list` cost per protocol revision**, with the size of the tool list.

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
at commit `68cebcc` plus the change that added the harness, with 15 iterations per case. The release file is the one to read for timings. To replace a baseline after a
deliberate change, run the commands above and copy the output over the file; the count test then
holds the new counts.

What the first numbers show (release build; loopback portals; counts exact, timings approximate):

- A cold call makes one upstream request for most tools. The exceptions are the statistics tools:
  `search_ins_indicators` makes two (the catalogue and the 236 KB indicator dimension, 303 KB in all),
  `get_ins_observations` five (473 KB), and the interior ministry's `get_administrative_divisions`
  four (392 KB) and `get_interior_dataset` two. `read_environment_inventory` makes two (the page, then
  the workbook).
- A repeated call on one server makes no upstream request for the statistics, environment and interior
  tools (their answers are cached) and one for the CKAN tools, which cache nothing. The same holds over
  HTTP, where the edge is handed clones of one server as in a deployment.
- Eight identical calls at once: `describe_ins_cube` shares one upstream request across all eight,
  `read_environment_inventory` two, and `search_tunisian_open_data` makes eight.
- On loopback every call answers in under thirty milliseconds at the median. The heaviest are
  `get_administrative_divisions` (about 27 ms) and `get_ins_observations` (about 13 ms), and the
  stage split shows why: for the divisions the parse stage totals about 44 ms (summed over four pages
  parsed on several threads) against about 1 ms of upstream fetch. The time spent in this code is small
  and dominated by parsing HTML and XML; the time spent waiting for a real portal is not measured here.
- `tools/list` is 49,573 bytes on every revision with an `initialize` handshake and 49,634 on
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
| `read_tabular_resource` | the file download is allowed only to the portals' own hosts and cannot be pointed at a loopback socket; the parse is not driven by this harness |

The name and distance filtering of the `find_*` tools, which scan a whole resource in memory, is
therefore not in the baseline; the INS indicator search over the largest recorded dimension is
(`search_ins_indicators`, whose repeated call, a scan of the cached dimension, takes a couple of
milliseconds in a release build). Live latency to the portals is a separate, manual, opt-in
characterisation and is not covered.

## Thresholds

The harness reports numbers. It sets no latency or regression threshold: the owner sets any budget from
the baselines above, and the byte limits that already exist (the 1 MiB response limit, the 32 MiB
download limit, the parser limits) are enforced, not measured here.
