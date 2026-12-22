# Performance

On loopback, with the portals answered from recorded files, the slowest tool call answers in
61 ms at the median and every other one in under 26 ms, and a cached call answers in under
35 ms; the eight release programs start and answer
`initialize` in under 25 ms at the median, list their tools in under 5 ms the first time and
under 1 ms after it, hold under 16 MiB at rest and are each under 17.5 MB on disk. Beside a
reference server on the official Python SDK, `tn-opendata-mcp` lists the same tools 3.8 times
faster over stdio and serves 3.5 to 8 times the requests per second over HTTP
([comparison](#compared-with-a-reference-server-on-the-official-python-sdk)). The heaviest parse allowed, a 29 MB CSV at the cell cap,
takes about 1.5 s and 300 MiB. Each figure below has its date, machine, build profile, method and
budget, and names the test that holds the budget.

The page answers how fast and how large a call is on recorded portal answers, how that was
measured, and which test enforces each budget. It leaves the byte size of each tool's answer to
[RESPONSE-SIZES.md](RESPONSE-SIZES.md). The portals' own network latency is not measured: see
[What a user sees from a slow portal](#what-a-user-sees-from-a-slow-portal).

## Contents

- [Machine and method](#machine-and-method)
- [The release programs: size, start-up, tool list, memory](#the-release-programs-size-start-up-tool-list-memory)
- [Compared with a reference server on the official Python SDK](#compared-with-a-reference-server-on-the-official-python-sdk)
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

Every figure on this page was measured on one machine. The date is 2026-12-19, except for the
release programs and the comparison with a reference server, which were measured on 2026-12-21:

| | |
|---|---|
| CPU | Intel Xeon Processor (as `lscpu` names it), 4 cores, x86_64, Linux |
| Memory | 15 GiB |
| Load | shared on 2026-12-19: other builds were running on the same cores, so timings are noisy; minimum, median and maximum are given. Nothing else was running on 2026-12-21 |
| Build | release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`) unless a row says debug |
| Code | commit `468a586` plus the changes committed as `1ffc668` and `72135c2`; the release programs were built before `72135c2`, which does not touch start-up. The figures of 2026-12-21 are commit `cf71c32` |
| Version | The figures of 2026-12-19 were measured on development code between versions 0.14.0 and 0.15.0, and those of 2026-12-21 on the code of version 0.17.0. Version 1.0.0 carries that code under a new name, version number and `User-Agent` ([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)), and no figure was measured again on it. Version 1.1.0 changes the statistics server: the response sizes that changed with it are among the counts replaced later, below, and no timing was measured again on it |
| Network | none: portals are sockets on `127.0.0.1` answering from files in the repository, and the release programs run in a network namespace of their own (`unshare -rn`) |
| Runs | 21 per figure, unless a row says otherwise |

Counts (requests, bytes, rows) do not depend on the machine and are held exactly. Times and
memory depend on the machine and its load, so their budgets are ratios where a ratio can measure
the thing, and wall-clock limits set at about ten times the measured median where nothing else
can.

## The release programs: size, start-up, tool list, memory

Measured on 2026-12-21 on the static build that the release archives hold, with nothing else
running. Command: `cargo build --release --locked --target x86_64-unknown-linux-musl`, then
`TN_RELEASE_BIN_DIR=target/x86_64-unknown-linux-musl/release cargo test -p tn-conformance --test release_programs -- --ignored --nocapture`.
Each program is started over stdio with an empty home and cache folder and no network, once
unmeasured, then 21 times. Start-up is from process start to the line that answers `initialize`;
the `tools/list` time is from writing the request to reading the answer; peak memory is the
process's `VmHWM` once both answers are in.

| Program | File bytes (stripped) | `initialize` min / median / max ms | `tools/list` min / median / max ms | `tools/list` bytes | Peak resident min / median / max KiB |
|---|---|---|---|---|---|
| `tn-opendata-mcp` | 17,431,984 | 8.0 / 21.1 / 21.8 | 4.67 / 4.94 / 13.13 | 96,095 | 15,008 / 15,020 / 15,128 |
| `tn-ins-mcp` | 12,893,232 | 7.0 / 7.3 / 8.1 | 1.59 / 1.66 / 1.76 | 23,926 | 9,192 / 9,196 / 9,244 |
| `tn-environnement-mcp` | 14,318,416 | 6.4 / 6.7 / 41.2 | 0.99 / 1.05 / 1.13 | 12,275 | 8,892 / 8,900 / 8,948 |
| `tn-interieur-mcp` | 13,515,536 | 7.0 / 7.4 / 12.4 | 1.31 / 1.42 / 1.58 | 20,170 | 9,268 / 9,272 / 9,324 |
| `tn-datagovtn-mcp` | 17,431,984 | 8.5 / 16.9 / 17.5 | 2.98 / 3.17 / 5.87 | 51,214 | 12,612 / 13,988 / 14,048 |
| `tn-agridata-mcp` | 17,431,984 | 8.3 / 8.5 / 9.6 | 4.13 / 4.27 / 4.80 | 75,592 | 12,824 / 14,168 / 14,260 |
| `tn-transport-mcp` | 17,431,984 | 8.7 / 9.2 / 10.1 | 3.61 / 3.80 / 4.28 | 61,470 | 12,940 / 14,120 / 14,160 |
| `tn-openculture-mcp` | 17,431,984 | 11.0 / 17.4 / 19.8 | 3.47 / 3.68 / 7.70 | 61,461 | 14,172 / 14,180 / 14,268 |

`initialize` does not wait for the portal checks a CKAN program starts at launch; they run in the
background. The `tools/list` time here is the first one in a new process, which builds the list.
A later call reuses it and takes 0.16 to 0.72 ms at the median
([comparison below](#compared-with-a-reference-server-on-the-official-python-sdk)). The `tools/list` bytes are the whole JSON-RPC line; the budget on the
list itself is `LIST_BUDGET` (see [Budgets](#budgets-and-the-tests-that-hold-them)).

The table of 2026-12-19 was measured on a glibc build (`cargo build --release --locked`) while
the machine was shared. Its largest figures were 17,147,800 bytes, a 24.0 ms `initialize` median,
a 4.06 ms `tools/list` median and a 20,244 KiB peak.

## Compared with a reference server on the official Python SDK

On 2026-12-21 `tn-opendata-mcp` answered `tools/list` in 0.72 ms at the median over stdio. A
reference server on the official Python SDK took 2.76 ms for the same answer. Over HTTP the
program served 1,338 to 2,953 `tools/list` requests per second, the reference 371 to 410.
Version 0.16.0 was the slower of the two on this request, because it rebuilt its tool list on
every call. That is fixed (#479).

The reference is a minimal server on the low-level `mcp.server.Server` of the Python SDK 2.3.0.
It replays the program's own answers, so both sides send the same JSON: the same 20 tool
definitions, and the same `list_portals` result apart from its timestamps. The comparison
measures the protocol layer and the runtime under it. It does not measure a tool's work.

`scripts/bench-compare/run.sh` makes the run. Each subject starts in a network namespace of its
own (`unshare -rn`). Thirty cold starts are interleaved between the subjects. Each round trip is
timed 500 times, after 50 calls that are not counted. Each HTTP cell is 10 s of stateless POST
requests over 1, 8 or 32 keep-alive connections. The load generator's own ceiling is measured
first, and the busiest cell used 25 percent of it. The script writes its tables and the processor
time per request to a folder that is not kept in the repository; the figures of this section are
transcribed from the runs of 2026-12-21.

The machine is the one in [Machine and method](#machine-and-method), with nothing else running
(load average 0.96 at the start). The programs are the release build for
`x86_64-unknown-linux-musl` of commit `cf71c32`, which holds the code of version 0.17.0, and the
0.16.0 release program. The reference was measured over stdio with and without the SDK's default
OpenTelemetry middleware, and each row gives the better of its two figures.

| Over stdio, one client | 0.17.0 code | 0.16.0 | Reference |
|---|---|---|---|
| Start to the `initialize` answer, median of 30 | 22.2 ms | 21.8 ms | 577.2 ms |
| Resident memory after the timed calls | 16,452 kB | 15,004 kB | 68,772 kB |
| `tools/list` round trip, median, 96 kB answer | 0.716 ms | 4.373 ms | 2.756 ms |
| `tools/list` calls per second, back to back | 1,311 | 222 | 337 |
| `list_portals` round trip, median, 10 kB answer | 0.254 ms | 0.235 ms | 0.585 ms |
| `list_portals` calls per second, back to back | 3,762 | 4,058 | 1,702 |

| Requests per second over HTTP | Connections | 0.17.0 code | 0.16.0 | Reference |
|---|---|---|---|---|
| `tools/list` | 1 | 1,338 | 204 | 386 |
| `tools/list` | 8 | 2,808 | 45 | 410 |
| `tools/list` | 32 | 2,953 | 48 | 371 |
| `list_portals` | 1 | 2,211 | 2,293 | 1,457 |
| `list_portals` | 8 | 3,278 | 3,369 | 1,905 |
| `list_portals` | 32 | 4,009 | 3,848 | 1,776 |
| `ping` | 1 | 6,898 | 6,826 | 1,716 |
| `ping` | 8 | 8,442 | 7,900 | 2,243 |
| `ping` | 32 | 12,805 | 9,277 | 2,282 |

At 32 connections the 99th percentile of a `tools/list` answer was 20.9 ms for the 0.17.0 code,
1,164 ms for 0.16.0 and 97.2 ms for the reference. No request failed in any cell of the table.
At revision `2026-07-28` the `tools/list` rates were 1,302, 2,263 and 2,980 for the 0.17.0 code
and 367, 374 and 373 for the reference. The other programs were measured over stdio only: they
start in 7.8 to 17.7 ms at the median and answer `tools/list` in 0.16 to 0.58 ms.

Version 0.16.0 built the list again on every `tools/list`: it flattened every schema and
serialised every output schema to look for one field. At 8 connections that cost 68 ms of
processor time per request. The 0.17.0 code builds the list once per process and shares it
between sessions, and the first `tools/list` of a process pays for it (table above).
`every_server_builds_its_tool_list_once_and_its_clones_share_it` in
`tests/conformance/tests/tool_list_reuse.rs` holds that.

### What the comparison does not show

- The reference has stub tools and does no portal work. It serves this project's own tool list
  ([OA-42](../01-program/OWNER-ACTIONS.md#oa-42-run-the-protocols-own-conformance-suite-or-allow-the-agent-to-install-it)).
- It times no call that needs a portal. Both sides answer from memory. The sections below time
  tool calls on recorded portal answers, and a live portal adds its own latency.
- The HTTP rates are capacity, measured with the program's rate limit lifted. As shipped,
  remote mode allows each token 10 requests per second with a burst of 20.
- The two sides do not do equal work per request. The program checks a bearer token and writes
  its log lines, and the reference checks no token. The reference runs as one process on one
  core, and the program used about three of the four cores at 8 and 32 connections. In a rough
  check on the shared machine, four reference processes served 655 to 1,232 `tools/list`
  requests per second at 8 and 32 connections.
- It is one run. Two earlier runs that day, made while the machine was shared, differed from
  each other by up to 40 percent on the HTTP rates.
- A second agent reviewed the method and corrected it before this run. No person has.

### What is still open

After the fix, nothing measured here is slower than the reference. One observation has no
explanation yet:

- Processor time per request rises between 1 and 8 connections: from 0.82 to 1.05 ms for
  `tools/list`, from 0.53 to 0.89 ms for `list_portals` and from 0.18 to 0.33 ms for `ping`.

Two others are explained by the allocator the static build links, which was measured on
2026-12-21 and kept ([next section](#the-allocator-of-the-static-build-measured-and-kept)):

- On 0.16.0 a glibc build of the same tree answered `tools/list` in 2.716 ms, where the static
  build took 4.496 ms.
- `tn-opendata-mcp`, `tn-openculture-mcp` and `tn-datagovtn-mcp` start in 16.7 to 22.2 ms at
  the median in these runs, with a minimum near 8 ms. With another allocator `tn-opendata-mcp` started in
  8.96 ms at the median.

### The allocator of the static build, measured and kept

The static Linux programs link musl's allocator, and they keep it. On 2026-12-21 the code of
version 0.17.0 was built twice for `x86_64-unknown-linux-musl`: once as released, and once with
mimalloc 0.1.52, built with its `secure` feature, as the global allocator. Both builds of
`tn-opendata-mcp` went through `scripts/bench-compare/run.sh` in one run, on the same machine
with nothing else running (load average 0.03 at the start).

| Measure | musl's allocator, as released | mimalloc |
|---|---|---|
| Cold start to the `initialize` answer, median | 22.22 ms | 8.96 ms |
| `tools/list` over stdio, median | 0.746 ms | 0.602 ms |
| `list_portals` over stdio, median | 0.273 ms | 0.235 ms |
| `tools/list` over HTTP, requests per second at 1, 8 and 32 connections | 1,379, 2,817 and 3,147 | 1,343, 6,455 and 6,424 |
| `list_portals` over HTTP, same connections | 2,068, 2,487 and 2,864 | 3,056, 13,436 and 15,567 |
| Resident memory over stdio after the first two answers | 14,984 kB | 35,728 kB |
| Resident memory over stdio after the timed loops | 15,420 kB | 41,344 kB |
| Highest resident memory over stdio | 15,620 kB | 63,972 kB |
| Highest resident memory over HTTP | 18,624 kB | 78,048 kB |

mimalloc is faster on every timed row except `tools/list` over HTTP at one connection, where
it is about 3 percent slower. It holds 2.4 to 2.7 times the memory over stdio and about four
times at the peak, and 41,344 kB is over the 40,960 kB budget that
[`release_programs`](#budgets-and-the-tests-that-hold-them) holds.

The programs keep musl's allocator for three reasons. The timed rows are calls that reach no
portal; a tool call spends its time waiting for a portal, which no allocator shortens. Memory
is held for as long as a program runs, and an assistant can run several of the eight at once.
The measurement is one run of one program, made on the day of the release.

Reconsider if a hosted deployment serves many clients at once and its rate of calls is
limited by the server's processor, not by the portals. The experiment was a branch that was
not merged; the figures are copied from the report of its run (#480).

## A tool call, cold and from the cache

Command: `PERF_EDGE=1 PERF_ITERATIONS=21 PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture`.
Each case runs on a fresh server and portal ("cold"), then again on the same server
("repeat"). The time is the call as the client sees it, over an in-memory pipe carrying the stdio
framing. Requests and bytes are counted by the local portal. The full document, both transports
included, is `tests/conformance/perf/baseline-2026-12-19-release.json`, and the table below is
transcribed from it.

Four later changes replaced counts in that file and in the debug baseline. Every time, CPU and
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
- On 2026-12-22, for #504: the `response_bytes` of `list_ins_cubes` rose by 9,360 and of
  `describe_ins_cube` by 120 (`declared_period`), and of `get_ins_observations` by 54
  (`frequencies`), in both transports and in the workflow built from them.

| Tool | Cold min / median / max ms | Repeat min / median / max ms | Requests cold / repeat | Bytes down, cold | Response bytes |
|---|---|---|---|---|---|
| `search_tunisian_open_data` | 0.45 / 0.54 / 8.14 | 0.36 / 0.51 / 9.77 | 1 / 1 | 5,242 | 5,962 |
| `get_dataset_metadata` | 0.45 / 0.53 / 9.26 | 0.40 / 0.53 / 15.70 | 1 / 1 | 5,756 | 9,190 |
| `list_themes` | 0.31 / 0.44 / 11.85 | 0.26 / 0.33 / 4.40 | 1 / 1 | 803 | 2,696 |
| `list_portals` | 0.11 / 0.12 / 0.22 | 0.07 / 0.08 / 0.40 | 0 / 0 | 0 | 2,422 |
| `list_ins_cubes` | 1.41 / 1.53 / 13.68 | 0.56 / 0.60 / 10.80 | 1 / 0 | 67,236 | 40,396 |
| `describe_ins_cube` | 0.99 / 1.14 / 9.22 | 0.12 / 0.14 / 0.25 | 1 / 0 | 67,236 | 2,952 |
| `search_ins_indicators` | 4.73 / 13.90 / 23.63 | 1.35 / 1.46 / 6.15 | 2 / 0 | 303,203 | 3,764 |
| `get_ins_observations` | 7.89 / 16.54 / 26.88 | 0.71 / 3.12 / 11.46 | 5 / 1 | 472,783 | 6,822 |
| `list_environment_inventories` | 1.05 / 1.27 / 8.21 | 0.14 / 0.15 / 1.07 | 1 / 0 | 41,580 | 4,510 |
| `read_environment_inventory` | 3.51 / 10.91 / 30.24 | 0.91 / 0.93 / 6.31 | 2 / 0 | 64,503 | 64,062 |
| `search_interior_datasets` | 2.68 / 7.76 / 21.49 | 0.21 / 0.25 / 9.62 | 1 / 0 | 51,944 | 8,738 |
| `get_interior_dataset` | 17.46 / 25.36 / 36.86 | 7.57 / 12.78 / 19.94 | 2 / 0 | 161,970 | 119,050 |
| `get_administrative_divisions` | 42.51 / 60.73 / 89.62 | 21.36 / 32.43 / 55.95 | 4 / 0 | 391,879 | 27,876 |

The CKAN tools cache nothing, so a repeat makes its request again; the statistics, environment
and interior tools answer a repeat from the cache with no request, except `get_ins_observations`,
which asks again for the observations.

Over Streamable HTTP through the hosted edge, the cold median of a tool lies between 4.6 ms
below the pipe's (`search_ins_indicators`) and 4.3 ms above it (`list_ins_cubes`) on loopback. The
machine was shared, and the run shows no steady cost for the edge.

Eight identical calls at once share one request for `describe_ins_cube` and two for
`read_environment_inventory`; `search_tunisian_open_data` makes eight.

Parsing dominates the slowest call: one cold `get_administrative_divisions` spent 66 ms in its
parse stage (four HTML pages on several threads, summed) against 4 ms fetching them. Its repeat
makes no request but still takes 32 ms, and `get_interior_dataset`'s 13 ms, because the cache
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
| A release program at rest, after `initialize` and `tools/list` | 8,900 to 15,020 KiB at the median, 15,128 KiB at most | `VmHWM` of the process, table above |
| One cold tool call, any tool | at most 18,672 KiB of growth | growth of the test process's `VmHWM` per case, harness report |
| The heaviest legal call of a tool other than the file readers | at most 5,572 KiB of growth (`get_interior_dataset`) | each case in its own process, three runs |
| CSV at the cell cap, 28.9 MB | 302,912 KiB of growth | as above |
| XLSX at the row cap, 3.3 MB | 42,244 KiB of growth | as above |
| PDF, 200 pages | 3,616 KiB of growth | as above |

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

One change was made on 2026-12-21: each server builds its tool list once (#479). Its figures
are in [Compared with a reference server on the official Python SDK](#compared-with-a-reference-server-on-the-official-python-sdk).

## What was examined and left as it is

| Examined | Finding | Why it was not changed |
|---|---|---|
| Regular expressions compiled per call | No regular expression is compiled in shipped code | Nothing to change |
| Connections not reused | One HTTP client per portal host is built at start-up and shared by every call | Nothing to change |
| Response compression | Requests do not ask for gzip; the INS dimension of a cold `search_ins_indicators` is 236 KB of XML | It needs a new crate (`async-compression` through a reqwest feature) and a review of the decompression ratio on the download path; recorded in [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md#protocol-limitations) |
| CSV parse at 20 MB/s | A cell is a `String`; the 4.9 million cells at the cap take 1.5 s and 300 MiB | 5 percent of the 30-second limit; a faster table needs a new cell representation, not a cheap change |
| Eight identical CKAN calls make eight requests | No single-flight on the uncached CKAN tools | Needs a cache decision for CKAN answers, not a performance fix |
| Interior pages parsed again on a cache hit | `get_administrative_divisions` takes 33 ms at the median with no request, `get_interior_dataset` 14 ms | Caching the parsed answer adds a cache entry, which goes through the cache-key review (#368); recorded here for that change |

## Budgets and the tests that hold them

| Budget | Value | Kind | Test, and where it runs |
|---|---|---|---|
| Size of each release program | 20 MiB (largest measured 17,431,984 bytes) | bytes | `release_programs_stay_within_their_budgets` in `tests/conformance/tests/release_programs.rs`; `scripts/ci-local.sh`, test job |
| Start-up to the `initialize` answer | median 250 ms per program (slowest median measured 21.1 ms) | wall clock, about twelve times the median | same test |
| `tools/list` answer time | median 50 ms per program (slowest median measured 4.94 ms, the first call in a new process) | wall clock, about ten times the median | same test |
| Peak memory at rest | 40 MiB per program (largest measured 15,128 KiB on the static build, 20,244 KiB on a glibc build) | memory | same test |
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
