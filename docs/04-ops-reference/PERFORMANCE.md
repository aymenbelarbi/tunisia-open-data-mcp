# Performance

On loopback, with the portals answered from recorded files, every tool call answers in under
60 ms at the median and a cached call in under 35 ms; the eight release programs start and answer
`initialize` in under 25 ms at the median, list their tools in under 5 ms, hold under 20 MiB at
rest and are each under 17.2 MB on disk. The heaviest parse allowed, a 29 MB CSV at the cell cap,
takes about 1.5 s and 300 MiB. Each figure below has its date, machine, build profile, method and
budget, and names the test that holds the budget.

The page answers how fast and how large a call is on recorded portal answers, how that was
measured, and which test enforces each budget. It leaves the byte size of each tool's answer to
[RESPONSE-SIZES.md](RESPONSE-SIZES.md). The portals' own network latency is not measured: see
[What a user sees from a slow portal](#what-a-user-sees-from-a-slow-portal).

## Contents

- [Machine and method](#machine-and-method)
- [The release programs: size, start-up, tool list, memory](#the-release-programs-size-start-up-tool-list-memory)
- [A tool call, cold and from the cache](#a-tool-call-cold-and-from-the-cache)
- [Parse throughput of the file readers](#parse-throughput-of-the-file-readers)
- [Peak memory](#peak-memory)
- [INS indicator search and key lookup](#ins-indicator-search-and-key-lookup)
- [Changes made on 2026-12-19, with their before and after figures](#changes-made-on-2026-12-19-with-their-before-and-after-figures)
- [What was examined and left as it is](#what-was-examined-and-left-as-it-is)
- [Budgets and the tests that hold them](#budgets-and-the-tests-that-hold-them)
- [What a user sees from a slow portal](#what-a-user-sees-from-a-slow-portal)
- [Tools the harness cannot drive](#tools-the-harness-cannot-drive)
- [Running the harness](#running-the-harness)

## Machine and method

![A test harness drives a server over the in-memory pipe and over Streamable HTTP, calling each tool and representative workflows. The server reads loopback portals on 127.0.0.1 that answer from files in the repository, so no real portal is contacted. The harness reports counts of requests, bytes and rows, which are held exactly, and times and memory, which depend on the machine and are held as ratios or as limits about ten times the median.](../assets/diagrams/perf-harness.svg)

Every figure on this page was measured on 2026-12-19 on one machine:

| | |
|---|---|
| CPU | Intel Xeon Processor (as `lscpu` names it), 4 cores, x86_64, Linux |
| Memory | 15 GiB |
| Load | shared: other builds were running on the same cores, so timings are noisy; minimum, median and maximum are given |
| Build | release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`) unless a row says debug |
| Code | commit `468a586` plus the changes committed as `1ffc668` and `72135c2`; the release programs were built before `72135c2`, which does not touch start-up |
| Network | none: portals are sockets on `127.0.0.1` answering from files in the repository, and the release programs run in a network namespace of their own (`unshare -rn`) |
| Runs | 21 per figure, unless a row says otherwise |

Counts (requests, bytes, rows) do not depend on the machine and are held exactly. Times and
memory depend on the machine and its load, so their budgets are ratios where a ratio can measure
the thing, and wall-clock limits set at about ten times the measured median where nothing else
can.

## The release programs: size, start-up, tool list, memory

Command: `cargo build --release --locked`, then
`TN_RELEASE_BIN_DIR=target/release cargo test -p tn-conformance --test release_programs -- --ignored --nocapture`.
Each program is started over stdio with an empty home and cache folder and no network, once
unmeasured, then 21 times. Start-up is from process start to the line that answers `initialize`;
the `tools/list` time is from writing the request to reading the answer; peak memory is the
process's `VmHWM` once both answers are in.

| Program | File bytes (stripped) | `initialize` min / median / max ms | `tools/list` min / median / max ms | `tools/list` bytes | Peak resident min / median / max KiB |
|---|---|---|---|---|---|
| `tn-opendata-mcp` | 17,147,768 | 9.2 / 13.8 / 43.0 | 3.11 / 4.06 / 17.90 | 93,687 | 19,264 / 19,932 / 20,244 |
| `tn-ins-mcp` | 12,711,520 | 6.7 / 20.3 / 38.7 | 1.05 / 3.88 / 15.82 | 23,842 | 11,312 / 11,436 / 11,520 |
| `tn-environnement-mcp` | 14,142,544 | 8.2 / 19.4 / 142.7 | 0.85 / 3.78 / 11.80 | 12,233 | 10,968 / 11,240 / 11,496 |
| `tn-interieur-mcp` | 13,312,888 | 7.2 / 24.0 / 40.0 | 0.94 / 3.84 / 15.82 | 19,469 | 11,548 / 11,664 / 11,852 |
| `tn-datagovtn-mcp` | 17,147,768 | 8.8 / 16.1 / 31.7 | 1.89 / 2.11 / 13.07 | 49,817 | 17,968 / 18,252 / 18,544 |
| `tn-agridata-mcp` | 17,147,768 | 5.7 / 8.9 / 33.6 | 2.48 / 2.93 / 7.97 | 73,763 | 18,120 / 18,532 / 18,720 |
| `tn-transport-mcp` | 17,147,800 | 7.4 / 13.9 / 37.9 | 2.19 / 3.89 / 10.30 | 59,834 | 18,332 / 18,732 / 19,292 |
| `tn-openculture-mcp` | 17,147,768 | 7.6 / 13.4 / 34.2 | 2.11 / 3.45 / 10.24 | 59,724 | 17,404 / 18,624 / 19,028 |

`initialize` does not wait for the portal checks a CKAN program starts at launch; they run in the
background. The `tools/list` bytes here are the whole JSON-RPC line; the budget on the list
itself is `LIST_BUDGET` (see [Budgets](#budgets-and-the-tests-that-hold-them)).

## A tool call, cold and from the cache

Command: `PERF_EDGE=1 PERF_ITERATIONS=21 PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture`.
Each case runs on a fresh server and portal ("cold"), then again on the same server
("repeat"). The time is the call as the client sees it, over an in-memory pipe carrying the stdio
framing. Requests and bytes are counted by the local portal. The full document, both transports
included, is `tests/conformance/perf/baseline-2026-12-19-release.json`.

Two later changes replaced counts in that file and in the debug baseline. Every time, CPU and
memory figure is still the 2026-12-19 measurement.

- On 2026-12-20, for #257, whose script labels and caveat add bytes: the six handshake
  `tools_list_bytes`, and the `response_bytes` of the CKAN search and dataset metadata cases and
  of the workflow built from them. The new counts are those a run on the merged tree measured.
- On 2026-12-21, for #358 and #184: the six handshake `tools_list_bytes` rose by 720 (the
  value-state counts on three tools), and the `response_bytes` of `get_ins_observations` rose by
  310 and of `read_environment_inventory` by 136 (the `field_classes` declarations), in both
  transports and in the two workflows built from them.
- On 2026-12-21, for #477 and #478: the six handshake `tools_list_bytes` fell by 29 (the number
  formats left the output schemas, and the descriptions of the search tools gained their first
  sentence), and the `response_bytes` of `list_portals` rose by 84 (`checked_at_utc`), in both
  transports.

| Tool | Cold min / median / max ms | Repeat min / median / max ms | Requests cold / repeat | Bytes down, cold | Response bytes |
|---|---|---|---|---|---|
| `search_tunisian_open_data` | 0.46 / 0.53 / 4.92 | 0.38 / 0.50 / 5.69 | 1 / 1 | 5,242 | 4,918 |
| `get_dataset_metadata` | 0.46 / 1.38 / 6.60 | 0.44 / 0.57 / 12.19 | 1 / 1 | 5,756 | 8,042 |
| `list_themes` | 0.41 / 2.63 / 5.41 | 0.36 / 2.27 / 6.70 | 1 / 1 | 803 | 2,696 |
| `list_portals` | 0.11 / 0.12 / 1.26 | 0.07 / 0.08 / 0.13 | 0 / 0 | 0 | 2,338 |
| `list_ins_cubes` | 1.39 / 4.44 / 8.46 | 0.55 / 0.61 / 6.41 | 1 / 0 | 67,236 | 31,036 |
| `describe_ins_cube` | 1.11 / 3.84 / 19.02 | 0.13 / 0.16 / 2.98 | 1 / 0 | 67,236 | 2,832 |
| `search_ins_indicators` | 5.33 / 9.51 / 17.30 | 1.38 / 1.50 / 6.12 | 2 / 0 | 303,203 | 3,764 |
| `get_ins_observations` | 8.33 / 14.39 / 32.38 | 0.80 / 3.18 / 9.21 | 5 / 1 | 472,783 | 6,458 |
| `list_environment_inventories` | 4.09 / 5.37 / 9.28 | 0.17 / 0.21 / 0.25 | 1 / 0 | 41,580 | 4,510 |
| `read_environment_inventory` | 7.94 / 10.92 / 15.62 | 0.91 / 0.96 / 6.50 | 2 / 0 | 64,503 | 63,926 |
| `search_interior_datasets` | 2.68 / 6.24 / 11.85 | 0.22 / 0.26 / 1.77 | 1 / 0 | 51,944 | 9,234 |
| `get_interior_dataset` | 18.09 / 26.27 / 43.58 | 8.00 / 14.17 / 38.82 | 2 / 0 | 161,970 | 119,014 |
| `get_administrative_divisions` | 40.62 / 48.03 / 71.90 | 22.28 / 33.10 / 43.23 | 4 / 0 | 391,879 | 27,876 |

The CKAN tools cache nothing, so a repeat makes its request again; the statistics, environment
and interior tools answer a repeat from the cache with no request, except `get_ins_observations`,
which asks again for the observations.

Over Streamable HTTP through the hosted edge a call costs up to about 7 ms more at the median on
loopback.

Eight identical calls at once share one request for `describe_ins_cube` and two for
`read_environment_inventory`; `search_tunisian_open_data` makes eight.

Parsing dominates the slowest call: one cold `get_administrative_divisions` spent 73 ms in its
parse stage (four HTML pages on several threads, summed) against 8 ms fetching them. Its repeat
makes no request but still takes 33 ms, and `get_interior_dataset`'s 14 ms, because the cache
holds the pages and each call parses them again.

## Parse throughput of the file readers

Command: `PERF_RUNS=21 cargo test -p tn-conformance --release --test perf_harness -- --ignored reader_throughput --nocapture`
(`tests/conformance/tests/perf_harness/throughput.rs`). The readers are called directly with the
default limits; the generated inputs are the ones the heaviest-call cases use. The largest
recorded fixtures are small, so the generated inputs give the throughput.

| Input | Reader | Bytes | Rows or pages | min / median / max ms | MB/s at the median |
|---|---|---|---|---|---|
| `fixtures/csv/agridata_sample.csv`, the largest recorded CSV | CSV | 22,013 | 399 | 0.39 / 0.41 / 0.50 | 54.3 |
| generated, 10,000 rows by 49 columns | CSV | 2,862,914 | 10,000 | 114.0 / 120.6 / 149.5 | 23.7 |
| generated, 100,000 rows by 49 columns (the cell cap) | CSV | 28,855,796 | 100,000 | 1,385.9 / 1,455.3 / 1,628.6 | 19.8 |
| `fixtures/xlsx/inventaire_ANGED.xlsx`, the largest recorded XLSX | XLSX | 22,923 | 63 | 1.16 / 1.19 / 5.31 | 19.3 |
| generated, 10,000 rows by 10 columns | XLSX | 324,217 | 10,000 | 53.3 / 65.6 / 77.4 | 4.9 |
| generated, 100,000 rows by 10 columns (the row cap) | XLSX | 3,314,655 | 100,000 | 654.6 / 716.1 / 849.9 | 4.6 |
| `crates/tn-tabular/fixtures/far-cell.xls`, the only recorded XLS | XLS | 5,632 | refused | 0.007 / 0.007 / 0.012 | n/a |
| `fixtures/pdf/rapport_minimal_2026-12-18.pdf`, the largest recorded PDF | PDF | 779 | 1 | 0.14 / 0.14 / 0.36 | 5.5 |
| generated, 20 text pages | PDF | 40,513 | 20 | 5.0 / 6.8 / 10.7 | 5.9 |
| generated, 200 text pages | PDF | 402,845 | 200 | 64.0 / 72.2 / 80.0 | 5.6 |

XLSX throughput is per compressed byte. XLS throughput is not measured: the only XLS in the
repository is a hostile file refused before expansion, and nothing in the workspace writes the
format. Ten times the input costs about ten times the time for each measured reader (CSV 12.1,
XLSX 10.9, PDF 10.6 from the medians above). The heaviest parse, the CSV at the cell cap, uses
1.5 s of the 30-second parse limit.

## Peak memory

| What | Peak | Method |
|---|---|---|
| A release program at rest, after `initialize` and `tools/list` | 11,240 to 19,932 KiB at the median, 20,244 KiB at most | `VmHWM` of the process, table above |
| One cold tool call, any tool | at most 17,124 KiB of growth | growth of the test process's `VmHWM` per case, harness report |
| The heaviest legal call of a tool other than the file readers | at most 5,044 KiB of growth (`get_interior_dataset`) | each case in its own process, three runs |
| CSV at the cell cap, 28.9 MB | 302,712 KiB of growth | as above |
| XLSX at the row cap, 3.3 MB | 42,096 KiB of growth | as above |
| PDF, 200 pages | 3,640 KiB of growth | as above |

Memory is resident memory, not heap: the workspace forbids `unsafe`, so no counting allocator is
installed. What a parse may hold is bounded by `IngestLimits` (cells, bytes, pages), not by the
input's size on disk.

## INS indicator search and key lookup

Decision (2026-12-19, #198): key lookup changed, search left as a scan. Naming the coordinates of
an observation answer now uses a key map built once per dimension per call
(`DimensionElements::key_index`), which takes a 14,400-coordinate answer on a 7,361-element
dimension from 640 ms to under 1 ms. Indicator search still folds every name on every query; after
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

Share of a call: in the harness (table above) a cold `search_ins_indicators` spends about 4.2 ms
parsing the 236 KB dimension, and a repeated call, which is this scan over the cached recorded
dimension, answers in 1.5 ms at the median. Against the statistics portal, whose requests are
allowed 180 seconds per attempt, the 8.5 ms scan is not a material share. The coordinate walk
was: 640 ms of one worker's time per large answer, without yielding.

Guard: `naming_coordinates_does_not_grow_with_the_dimension` in
`crates/tn-ins-client/tests/lookup_cost.rs` names 20,000 coordinates on a 736-element and on a
7,360-element tree in one process and fails if the larger takes four times the smaller or more
(a walk per key reads about ten; the key map reads about one). `the_index_agrees_with_a_walk` in
the same file holds the key map to the walk's answer for every key. Allocation counts are not
reported: the workspace forbids `unsafe`, so no counting allocator is installed.

## Changes made on 2026-12-19, with their before and after figures

| Change | Before, median | After, median | Test that holds it |
|---|---|---|---|
| INS coordinates named through a key map, not a walk of the tree per observation (#198) | 640 ms for 14,400 coordinates on 7,361 elements | 0.83 ms | `naming_coordinates_does_not_grow_with_the_dimension` in `crates/tn-ins-client/tests/lookup_cost.rs` |
| INS search builds match records only for the hits returned, and the accent fold makes one intermediate string (#198) | 23.5 ms, broad query on 7,361 elements | 8.5 ms | figures from the `report` test in `crates/tn-ins-client/tests/lookup_cost.rs`; no ratio guard, because the scan stays linear by design |
| The label dimensions of a `get_ins_observations` answer are fetched together (`72135c2`) | 759 ms with a portal holding each label answer 300 ms | 484 ms | `the_dimensions_that_name_coordinates_are_fetched_together` in `tests/conformance/tests/ins_request_checks.rs` |

The label-dimension figures are a debug build of the conformance test with the delay it sets,
21 runs each; the request count is unchanged.

## What was examined and left as it is

| Examined | Finding | Why it was not changed |
|---|---|---|
| Regular expressions compiled per call | No regular expression is compiled in shipped code | Nothing to change |
| Connections not reused | One HTTP client per portal host is built at start-up and shared by every call | Nothing to change |
| Response compression | Requests do not ask for gzip; the INS dimension of a cold `search_ins_indicators` is 236 KB of XML | It needs a new crate (`async-compression` through a reqwest feature) and a review of the decompression ratio on the download path; recorded in [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md#protocol-limitations) |
| The tool list built per `tools/list` | 2 to 4 ms per list in a release build; clients ask once per session | Caching it would save about 2 ms once per session |
| CSV parse at 20 MB/s | A cell is a `String`; the 4.9 million cells at the cap take 1.5 s and 300 MiB | 5 percent of the 30-second limit; a faster table needs a new cell representation, not a cheap change |
| Eight identical CKAN calls make eight requests | No single-flight on the uncached CKAN tools | Needs a cache decision for CKAN answers, not a performance fix |
| Interior pages parsed again on a cache hit | `get_administrative_divisions` takes 33 ms at the median with no request, `get_interior_dataset` 14 ms | Caching the parsed answer adds a cache entry, which goes through the cache-key review (#368); recorded here for that change |

## Budgets and the tests that hold them

| Budget | Value | Kind | Test, and where it runs |
|---|---|---|---|
| Size of each release program | 20 MiB (largest measured 17,147,800 bytes) | bytes | `release_programs_stay_within_their_budgets` in `tests/conformance/tests/release_programs.rs`; `scripts/ci-local.sh`, test job |
| Start-up to the `initialize` answer | median 250 ms per program (slowest median measured 24.0 ms) | wall clock, about ten times the median | same test |
| `tools/list` answer time | median 50 ms per program (slowest median measured 4.06 ms) | wall clock, about twelve times the median | same test |
| Peak memory at rest | 40 MiB per program (largest measured 20,244 KiB) | memory | same test |
| Standard output carries only the protocol | one line per request; no shipped code writes to stdout | count | same test, and `nothing_but_the_protocol_writes_to_standard_output` in `tests/conformance/tests/stdio_hygiene.rs` (conformance suite) |
| Size of each program's tool list | `LIST_BUDGET`, per program | bytes | `every_tool_list_fits_its_budget` in `tests/conformance/tests/protocol.rs` (conformance suite) |
| Response size of each tool on its fixture | exactly the recorded size; 1 MiB limit on any result | bytes | `the_response_size_table_is_current` in `tests/conformance/tests/perf_harness/main.rs` (conformance suite); [RESPONSE-SIZES.md](RESPONSE-SIZES.md) |
| Upstream requests and bytes per call, cold and repeated; none on a cache hit for the cached tools | exactly the baseline's counts | count | `a_second_run_reproduces_every_count_and_the_baseline_holds` in `tests/conformance/tests/perf_harness/main.rs` (conformance suite) |
| CPU and memory of the heaviest legal call per tool | per case and profile, in `tests/conformance/perf/budgets.json` | CPU ticks and memory | `the_heaviest_calls_stay_within_their_recorded_budgets` in `tests/conformance/tests/perf_harness/main.rs` (conformance suite); the two cases at the parser limits in `the_edge_of_the_limits_stays_within_budget` (ignored; run by hand) |
| Parse time against input size | ten times the input under 25 times the time (measured 10.6 to 12.1) | ratio | `parse_time_grows_in_proportion_to_the_input` in `tests/conformance/tests/perf_harness/throughput.rs` (conformance suite) |
| INS coordinate naming against dimension size | ten times the dimension under four times the time | ratio | `naming_coordinates_does_not_grow_with_the_dimension` in `crates/tn-ins-client/tests/lookup_cost.rs` (workspace tests) |
| Label dimensions requested together | all at once | count | `the_dimensions_that_name_coordinates_are_fetched_together` in `tests/conformance/tests/ins_request_checks.rs` (conformance suite) |

The release-program budgets are in `tests/conformance/perf/release-budgets.json`, each with its
reason; `the_release_budgets_are_complete` in `tests/conformance/tests/release_programs.rs`
fails if one has none. The heaviest-call budgets were derived from their measurement (four times
the CPU rounded up to 50 ms with a floor of 200 ms, and twice the peak growth rounded up to a MiB
with a floor of 32 MiB); a budget over the 30-second parse limit is never set, because such a
parse is cut off.

## What a user sees from a slow portal

The portals' network latency is not measured here: it depends on networks and servers this
project does not control, and the tests never contact a live portal. What the servers enforce
instead:

- Every call ends within 600 seconds (`TOOL_DEADLINE`) with a result or a readable tool error.
- One upstream request, retries included, is allowed at most 270 seconds, so two fit in the
  deadline with the 60 seconds a parse may wait and run; a statistics-portal attempt may take up
  to 180 seconds.
- A file parse waits at most 30 seconds for one of two slots and runs at most 30 seconds.
- A client that sends a progress token is told every 5 seconds that the call is still running.
- When a cached value has expired and its refresh has not answered within 20 seconds, the stale
  value is returned with its age.

The deadline and its budgets are decided in
[ADR-0012](../05-architecture/decisions/ADR-0012-performance-objectives-and-benchmarking.md). Many
clients give up sooner than 600 seconds unless they send a progress token or raise their own
timeout.

## Tools the harness cannot drive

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
characterisation and is not covered here.

## Running the harness

```
# the report: tables on stdout, the whole document as JSON in PERF_OUT
PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture

# the same, with the two inputs at the parser limits (a 29 MB CSV and a 100,000-row workbook)
PERF_EDGE=1 PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture
```

`PERF_ITERATIONS` sets how many fresh servers each case is run on (default 15; the release baseline
uses 21) and `PERF_DATE` overrides the date written into the document. Use `--release` for timings:
a debug build is ten to thirty times slower on the parsers. The harness is Linux only (it reads
`/proc/self`); elsewhere CPU time and memory read `n/a` and the budget tests do not apply. To replace
a baseline after a deliberate change, run the command and copy the output over the file; the count
test then holds the new counts. `baseline-2026-12-19-debug.json` is a debug-build run of 15
iterations at commit `68cebcc`, kept for its debug CPU and memory figures.
