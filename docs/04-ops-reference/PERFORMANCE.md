# Performance

How fast and how large a call is, measured on portal answers recorded in files, with the test that holds each budget. The
portals' own network latency is not measured
([what a user sees from a slow portal](#what-a-user-sees-from-a-slow-portal)). The byte size of each tool's answer is in
[RESPONSE-SIZES.md](RESPONSE-SIZES.md).

| Question | Answer |
|---|---|
| How long does a tool call take? | the slowest 61 ms at the median, every other under 26 ms; from the cache under 35 ms |
| How fast does a program start? | the ten release programs answer `initialize` in under 36 ms at the median, and list their tools in under 9 ms the first time, under 1 ms after it |
| How much does it need? | under 18 MiB at rest, and under 21.4 MB on disk |
| Beside a reference server on the official Python SDK | `tn-opendata-mcp` lists the same tools 3.8 times faster over stdio and serves 3.5 to 8 times the requests per second over HTTP ([comparison](#compared-with-a-reference-server-on-the-official-python-sdk)) |
| Beside four reference servers by the protocol's maintainers | the programs start at least 4.3 times faster, hold at least 4.1 times less memory and answer a `ping` in no more time ([comparison](#the-same-measure-on-2027-01-02)) |
| What is the heaviest parse allowed? | a 29 MB CSV at the cell cap: about 1.5 s and 300 MiB |

## Contents

- [Machine and method](#machine-and-method)
- [The release programs: size, start-up, tool list, memory](#the-release-programs-size-start-up-tool-list-memory)
- [Compared with a reference server on the official Python SDK](#compared-with-a-reference-server-on-the-official-python-sdk)
- [Beside reference servers written by the protocol's maintainers](#beside-reference-servers-written-by-the-protocols-maintainers)
- [A tool call, cold and from the cache](#a-tool-call-cold-and-from-the-cache)
- [Parse throughput of the file readers](#parse-throughput-of-the-file-readers)
- [Peak memory](#peak-memory)
- [INS indicator search and key lookup](#ins-indicator-search-and-key-lookup)
- [Places near a point, and the delegation of a point](#places-near-a-point-and-the-delegation-of-a-point)
- [Changes made on 2026-12-19, with their before and after figures](#changes-made-on-2026-12-19-with-their-before-and-after-figures)
- [What was examined and left as it is](#what-was-examined-and-left-as-it-is)
- [Budgets and the tests that hold them](#budgets-and-the-tests-that-hold-them)
- [What a user sees from a slow portal](#what-a-user-sees-from-a-slow-portal)
- [Tools the harness cannot drive](#tools-the-harness-cannot-drive)
- [Running the harness](#running-the-harness)

## Machine and method

![A test harness drives a server over the in-memory pipe and over Streamable HTTP, calling each tool and representative workflows. The server reads loopback portals on 127.0.0.1 that answer from files in the repository, so no real portal is contacted. The harness reports counts of requests, bytes and rows, which are held exactly, and times and memory, which depend on the machine and are held as ratios or as limits about ten times the median.](../assets/diagrams/perf-harness.svg)

The date of a figure is 2026-12-19, except for the release programs, measured on 2027-01-02, the
comparison with a reference server built here, measured on 2026-12-21, and the comparison with the
reference servers of the protocol's maintainers, measured on 2026-12-22 and again on 2027-01-02. The
machine reported the same processor name and core count each time:

| | |
|---|---|
| CPU | Intel Xeon Processor (as `lscpu` names it), 4 cores, x86_64, Linux |
| Memory | 15 GiB |
| Load | shared on 2026-12-19: other builds were running on the same cores, so timings are noisy; minimum, median and maximum are given. Nothing else was running on 2026-12-21. The machine was idle on 2026-12-22: load average 0.45 at the start of the first run and 1.22 at the end of the second. On 2027-01-02 the two runs beside the reference servers started at 1.08 and 1.11 |
| Build | release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`) unless a row says debug |
| Code | commit `468a586` plus the changes committed as `1ffc668` and `72135c2`; the release programs were built before `72135c2`, which does not touch start-up. The figures of 2026-12-21 are commit `cf71c32`. Those of 2026-12-22 are the released 1.1.0 programs, and those of 2027-01-02 commit `f7a03a5` |
| Version | The figures of 2026-12-19 were measured on development code between versions 0.14.0 and 0.15.0, and those of 2026-12-21 on the code of version 0.17.0. Version 1.0.0 carries that code under a new name, version number and `User-Agent` ([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)), and no figure was measured again on it. Version 1.1.0 changes the statistics server: the response sizes that changed with it are among the counts replaced later, below. The only timings of 1.1.0 on this page are those of 2026-12-22. The programs of 2027-01-02 are the code of 1.9.0 with the changes that `CHANGELOG.md` lists as unreleased on that day |
| Network | none: portals are sockets on `127.0.0.1` answering from files in the repository, and the release programs, and on 2026-12-22 the other servers, run in a network namespace of their own (`unshare -rn`) |
| Runs | 21 per figure, unless a row says otherwise |

Counts (requests, bytes, rows) do not depend on the machine and are held exactly. Times and
memory depend on the machine and its load, so their budgets are ratios where a ratio can measure
the thing, and wall-clock limits set at about ten times the measured median where nothing else
can.

## The release programs: size, start-up, tool list, memory

Measured on 2027-01-02 on the static build that the release archives hold, with nothing else
running. Command: `cargo build --release --locked --target x86_64-unknown-linux-musl`, then
`TN_RELEASE_BIN_DIR=target/x86_64-unknown-linux-musl/release cargo test -p tn-conformance --test release_programs -- --ignored --nocapture`.
Each program is started over stdio with an empty home and cache folder and no network, once
unmeasured, then 21 times. Start-up is from process start to the line that answers `initialize`;
the `tools/list` time is from writing the request to reading the answer; peak memory is the
process's `VmHWM` once both answers are in. The programs were built from commit `f7a03a5`, and the table is
the last of three runs, each within the budgets. Over the three, the slowest median start was 35.7 ms and
the slowest median first `tools/list` 8.78 ms, both in an earlier run than the one shown.

| Program | File bytes (stripped) | `initialize` min / median / max ms | `tools/list` min / median / max ms | `tools/list` bytes | Peak resident min / median / max KiB |
|---|---|---|---|---|---|
| `tn-opendata-mcp` | 19,678,704 | 27.3 / 30.8 / 135.3 | 6.14 / 7.84 / 23.21 | 96,588 | 16,516 / 16,560 / 16,664 |
| `tn-ins-mcp` | 14,930,192 | 9.3 / 11.8 / 32.3 | 2.05 / 2.61 / 4.89 | 23,561 | 10,432 / 10,444 / 10,552 |
| `tn-environnement-mcp` | 16,191,440 | 8.3 / 10.1 / 63.3 | 1.04 / 1.39 / 2.33 | 11,822 | 10,300 / 10,312 / 10,412 |
| `tn-interieur-mcp` | 15,388,560 | 9.4 / 11.0 / 51.2 | 1.56 / 1.99 / 3.66 | 19,673 | 10,592 / 10,616 / 10,692 |
| `tn-publications-mcp` | 21,332,080 | 27.0 / 32.7 / 46.8 | 2.87 / 3.52 / 7.62 | 38,509 | 14,092 / 14,184 / 14,232 |
| `tn-geo-mcp` | 20,981,456 | 8.7 / 10.1 / 19.4 | 4.58 / 5.47 / 7.01 | 59,530 | 13,812 / 13,828 / 13,916 |
| `tn-datagovtn-mcp` | 19,678,704 | 11.0 / 20.5 / 26.2 | 3.63 / 4.83 / 10.66 | 51,795 | 14,260 / 15,540 / 15,668 |
| `tn-agridata-mcp` | 19,678,704 | 9.7 / 11.9 / 15.8 | 4.88 / 6.89 / 8.77 | 76,112 | 14,536 / 15,812 / 15,916 |
| `tn-transport-mcp` | 19,678,704 | 9.5 / 12.7 / 15.4 | 4.71 / 5.68 / 10.38 | 62,059 | 14,420 / 15,664 / 15,744 |
| `tn-openculture-mcp` | 19,678,704 | 10.9 / 22.0 / 30.7 | 4.19 / 5.90 / 10.41 | 62,007 | 14,396 / 15,644 / 15,780 |

`initialize` does not wait for the portal checks a CKAN program starts at launch; they run in the
background. The `tools/list` time here is the first one in a new process, which builds the list.
A later call reuses it and takes 0.16 to 0.72 ms at the median
([comparison below](#compared-with-a-reference-server-on-the-official-python-sdk)). The `tools/list`
bytes are the whole JSON-RPC line; the budget on the list itself is `LIST_BUDGET` (see
[Budgets](#budgets-and-the-tests-that-hold-them)).

`tn-relay`, which speaks HTTP and no MCP, is measured by the same test to the first answer of its
health address: 7,867,248 bytes, 28.0 / 34.0 / 122.0 ms (min / median / max) and a peak of
4,908 / 4,936 / 4,980 KiB.

The machine was slower than on the morning of the same day, when `tn-relay`, whose code did not change,
started in 25.7 ms at the median and the slowest program in 24.7 ms.

## Compared with a reference server on the official Python SDK

![Requests answered per second over HTTP with 32 connections, measured on one machine on 21 December 2026. For the list of tools this program answered 2,953 and the reference server on the Python SDK 371. For the list of portals 4,009 against 1,776. For a ping 12,805 against 2,282.](../assets/diagrams/perf-http.svg)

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

Since version 1.4.0 the harness starts each program with pings off
(`TN_MCP_PING_INTERVAL_SECS=0`) and, over HTTP, with sessions off (`TN_MCP_LEGACY_SESSIONS=0`), so
that every run times the same exchange as the runs before it. What a session costs in memory is
in [DEPLOYMENT.md](DEPLOYMENT.md#sessions-for-clients-of-earlier-revisions).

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

- The reference has stub tools and does no portal work. It serves this project's own tool list.
  The reference servers that the protocol's maintainers publish are measured over stdio only,
  in [the next comparison](#beside-reference-servers-written-by-the-protocols-maintainers).
- It times no call that needs a portal. Both sides answer from memory. The sections below time
  tool calls on recorded portal answers, and a live portal adds its own latency.
- The HTTP rates are capacity, measured with the program's rate limit lifted. As shipped,
  remote mode allows each token 10 requests per second with a burst of 20.
- The stdio rates are capacity too. As shipped, a program over stdio answers 100 tool calls
  at once and then 50 a second (`TN_MCP_STDIO_CALL_BURST`, `TN_MCP_STDIO_CALL_RPS`), and
  `scripts/bench-compare/bench.py` raises both.
- The two sides do not do equal work per request. The program checks a bearer token and writes
  its log lines, and the reference checks no token. The reference runs as one process on one
  core, and the program used about three of the four cores at 8 and 32 connections. In a rough
  check on the shared machine, four reference processes served 655 to 1,232 `tools/list`
  requests per second at 8 and 32 connections.
- It is one run. Two earlier runs that day, made while the machine was shared, differed from
  each other by up to 40 percent on the HTTP rates.
- A second agent reviewed the method and corrected it before this run. No person has.

### What is still open

After the fix, nothing measured in this comparison is slower than the reference. One observation has no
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
is held for as long as a program runs, and an assistant can run several programs at once.
The measurement is one run of one program, made on the day of the release.

Reconsider if a hosted deployment serves many clients at once and its rate of calls is
limited by the server's processor, not by the portals. The experiment was a branch that was
not merged; the figures are copied from the report of its run (#480).

## Beside reference servers written by the protocol's maintainers

On 2026-12-22 the eight 1.1.0 release programs started at least 5 times faster than four reference
servers that the protocol's maintainers publish, and held at least 4.8 times less memory. Their
`ping` was slower than that of the three TypeScript servers and faster than that of the Python one.
The cheapest call of each TypeScript server was also faster than `list_portals`. Version 1.2.0
halves the programs' `ping` time:
[The standard-stream change in 1.2.0](#the-standard-stream-change-in-120) has the figures.
The ten programs were measured the same way on 2027-01-02, and every program was ahead of every
reference server on start-up, memory and `ping`:
[The same measure on 2027-01-02](#the-same-measure-on-2027-01-02).

The subjects are the programs from the release archive (static `x86_64-unknown-linux-musl`) and:

- `@modelcontextprotocol/server-everything`, `server-memory` and `server-filesystem` 1.0.0, on the
  TypeScript SDK 1.32.3 and Node 22.23.5;
- `mcp-server-time` 2026.12.18, on the Python SDK `mcp` 2.4.0 and Python 3.13.18.

`scripts/bench-compare/outside.py` takes the measures over stdio, one client, each subject in a
network namespace of its own. It makes 30 cold starts per subject, interleaved, and times 500 calls
of each kind after 50 that are not counted. All subjects negotiated revision `2025-11-25`. No
`initialize` failed and no measured answer was an error. Each figure in the table is the range over
two runs of 2026-12-22; a single value means both runs gave it. Times are medians in milliseconds
unless the column says p99. Resident memory is `VmRSS` after the timed loops.

| Subject | Cold start, ms | Resident memory, kB | `ping`, ms | `ping` p99, ms | `tools/list`, bytes | `tools/list`, ms | Cheapest call | Its answer, bytes | Its time, ms |
|---|---|---|---|---|---|---|---|---|---|
| `tn-agridata-mcp` | 9.13 to 9.84 | 15,016 to 15,072 | 0.093 to 0.100 | 0.155 to 0.173 | 75,592 | 0.757 to 0.759 | `list_portals` | 3,705 | 0.219 to 0.230 |
| `tn-datagovtn-mcp` | 16.67 to 16.82 | 14,892 to 14,900 | 0.088 to 0.098 | 0.145 to 0.171 | 51,214 | 0.471 to 0.511 | `list_portals` | 3,855 | 0.181 to 0.207 |
| `tn-environnement-mcp` | 9.03 to 9.39 | 9,332 | 0.084 to 0.097 | 0.139 to 0.160 | 12,275 | 0.177 to 0.192 | none offered |  |  |
| `tn-ins-mcp` | 8.75 to 10.34 | 9,564 to 9,588 | 0.081 to 0.089 | 0.129 to 0.144 | 24,107 | 0.245 to 0.249 | none offered |  |  |
| `tn-interieur-mcp` | 8.11 to 9.03 | 9,620 to 9,624 | 0.093 | 0.143 | 20,170 | 0.185 to 0.243 | none offered |  |  |
| `tn-openculture-mcp` | 16.11 to 16.70 | 14,928 to 15,048 | 0.086 | 0.142 to 0.148 | 61,461 | 0.529 to 0.641 | `list_portals` | 3,369 | 0.169 to 0.214 |
| `tn-opendata-mcp` | 22.02 to 22.45 | 15,708 to 15,716 | 0.087 to 0.095 | 0.151 to 0.161 | 96,095 | 0.903 to 0.943 | `list_portals` | 10,195 | 0.277 to 0.351 |
| `tn-transport-mcp` | 9.39 to 9.99 | 14,880 to 14,944 | 0.090 to 0.091 | 0.141 to 0.147 | 61,470 | 0.561 to 0.598 | `list_portals` | 3,389 | 0.202 to 0.218 |
| server-everything 1.0.0 (TypeScript) | 138.42 to 144.56 | 131,796 to 133,172 | 0.067 to 0.069 | 0.121 to 0.159 | 7,697 | 0.201 to 0.348 | `echo` | 84 | 0.061 to 0.065 |
| server-memory 1.0.0 (TypeScript) | 126.40 to 134.87 | 128,404 to 129,020 | 0.058 to 0.064 | 0.114 to 0.172 | 11,109 | 0.315 to 0.483 | `read_graph` | 174 | 0.095 to 0.119 |
| server-filesystem 1.0.0 (TypeScript) | 137.92 to 140.45 | 130,668 to 130,904 | 0.066 to 0.071 | 0.154 to 0.164 | 13,157 | 0.642 to 0.653 | `list_allowed_directories` | 264 | 0.051 to 0.070 |
| mcp-server-time 2026.12.18 (Python) | 555.63 to 590.27 | 76,324 to 76,356 | 0.517 to 0.748 | 0.642 to 1.257 | 4,105 | 0.659 to 0.768 | `get_current_time` | 319 to 320 | 1.649 to 1.670 |

A program's cheapest call is `list_portals`, which returns a report for each portal it serves.
`tn-environnement-mcp`, `tn-ins-mcp` and
`tn-interieur-mcp` do not offer it, and no other call was timed for them.

### What it shows

- Cold start: 8.11 to 22.45 ms for the programs, 126.40 to 144.56 ms for the TypeScript servers and
  555.63 to 590.27 ms for the Python one.
- Resident memory after the loops: 9,332 to 15,716 kB for the programs, 128,404 to 133,172 kB for
  the TypeScript servers and 76,324 to 76,356 kB for the Python one. Before the loops, after
  `initialize` and two `tools/list` calls, the figures were 9,120 to 15,324 kB, 66,300 to 67,608 kB
  and 76,196 to 76,240 kB.
- `ping` is the one like-for-like figure, because every subject does the same work for it. The
  median was 0.081 to 0.100 ms for the programs, 0.058 to 0.071 ms for the TypeScript servers and
  0.517 to 0.748 ms for the Python one. Back to back, that is 8,457 to 10,144 calls per second,
  17,541 to 18,920 and 1,467 to 1,732. The p99 ranges of the programs and the TypeScript servers
  overlap.
- The cause of the slower `ping` is known. In 1.1.0, standard input and output go through the
  runtime's blocking thread pool, one hand-off per message. Version 1.2.0 removes the hand-off
  on Linux (#514).
- `tools/list` round-trip times are similar, 0.177 to 0.943 ms for the programs and 0.201 to
  0.768 ms for the reference servers, while the programs' answers are 12,275 to 96,095 bytes and
  theirs 4,105 to 13,157.
- The largest program answer, 96,095 bytes from `tn-opendata-mcp`, took 0.903 to 0.943 ms. That is
  longer than every reference server's answer, the smallest one included (4,105 bytes, 0.659 to
  0.768 ms). Back to back, the programs served 1,055 to 5,715 `tools/list` answers per second and
  the reference servers 1,244 to 3,198.
- The TypeScript servers' cheapest calls (an echo of one string, a read of the memory graph and a
  list of allowed directories) took 0.051 to 0.119 ms for answers of 84 to 264 bytes.
  `list_portals` took 0.169 to 0.351 ms for 3,369 to 10,195 bytes. The Python server's call, the
  current time, took 1.649 to 1.670 ms. Back to back, these are 8,662 to 16,341, 2,698 to 4,976 and
  565 to 590 calls per second.

### What it does not show

- Equal work. Each server has its own tools, so a `tools/list` answer and a cheapest call differ
  from one subject to the next. Only `ping` is the same work.
- The time of a call that reads data. No portal is reached, and the programs' portal reports are
  made with no network.
- HTTP throughput beside these servers. They keep a session per client and answer as an event
  stream, which the load generator does not drive. The
  [HTTP comparison with the reference server built here](#compared-with-a-reference-server-on-the-official-python-sdk)
  stands.
- Servers in general. These are four reference servers, on two SDKs, at the versions named above.
- Another machine or system. Both runs were made back to back on one Linux machine. Two earlier
  runs without the `ping` measure are not used here.

### The standard-stream change in 1.2.0

From 1.2.0 a program on Linux reads and writes its standard streams on the event loop, with no
hand-off to the blocking thread pool (#514). Its `ping` over stdio took 0.033 to 0.047 ms where
1.1.0 took 0.081 to 0.100 ms, and it answered 19,759 to 23,599 back-to-back calls per second where
1.1.0 answered 8,457 to 10,144.

The same harness took the measures, on the same machine and day (2026-12-22), with the same counts.
"New" is a static build of the 1.2.0 tree made before the version was cut. It was given pipes in
two runs and the two ends of a socket pair in two more, because the program takes a different path
for each (`outside.py --streams pipes|sockets`). The 1.1.0 figures are the two runs of the table
above. Each cell is the range over its two runs. Times are medians in milliseconds.

| Subject | `ping`, 1.1.0, pipes | `ping`, new, pipes | `ping`, new, sockets | Calls per second, 1.1.0, pipes | Calls per second, new, pipes | Calls per second, new, sockets |
|---|---|---|---|---|---|---|
| `tn-agridata-mcp` | 0.093 to 0.100 | 0.043 to 0.044 | 0.037 to 0.038 | 8,880 to 9,028 | 21,002 to 21,278 | 20,308 to 21,125 |
| `tn-datagovtn-mcp` | 0.088 to 0.098 | 0.039 to 0.045 | 0.037 to 0.041 | 8,537 to 9,133 | 20,487 to 21,808 | 20,106 to 22,144 |
| `tn-environnement-mcp` | 0.084 to 0.097 | 0.037 to 0.040 | 0.037 to 0.040 | 9,080 to 9,736 | 21,387 to 22,640 | 21,214 to 21,426 |
| `tn-ins-mcp` | 0.081 to 0.089 | 0.037 to 0.044 | 0.038 to 0.043 | 9,680 to 10,144 | 22,719 to 22,812 | 20,131 to 21,305 |
| `tn-interieur-mcp` | 0.093 | 0.037 to 0.044 | 0.036 to 0.044 | 9,225 to 9,938 | 21,057 to 22,513 | 20,473 to 20,592 |
| `tn-openculture-mcp` | 0.086 | 0.041 to 0.042 | 0.038 | 9,396 to 10,124 | 20,940 to 21,252 | 20,938 to 21,108 |
| `tn-opendata-mcp` | 0.087 to 0.095 | 0.039 to 0.047 | 0.033 to 0.039 | 8,828 to 9,374 | 20,395 to 22,918 | 21,339 to 21,706 |
| `tn-transport-mcp` | 0.090 to 0.091 | 0.037 to 0.045 | 0.038 to 0.039 | 8,457 to 9,565 | 19,877 to 23,599 | 19,759 to 21,640 |
| server-everything 1.0.0 (TypeScript) | 0.067 to 0.069 | 0.053 to 0.054 | 0.060 to 0.067 | 18,208 to 18,657 | 19,440 to 21,625 | 17,319 to 17,769 |
| server-memory 1.0.0 (TypeScript) | 0.058 to 0.064 | 0.057 to 0.063 | 0.061 to 0.079 | 18,168 to 18,920 | 18,142 to 20,551 | 17,696 to 18,179 |
| server-filesystem 1.0.0 (TypeScript) | 0.066 to 0.071 | 0.053 to 0.058 | 0.057 to 0.063 | 17,541 to 18,897 | 18,971 to 21,345 | 17,443 to 19,124 |
| mcp-server-time 2026.12.18 (Python) | 0.517 to 0.748 | 0.512 to 0.561 | 0.515 to 0.617 | 1,467 to 1,732 | 1,638 to 1,732 | 1,413 to 1,826 |

A reference server is the same program in every column, so its rows show how far two pairs of runs
differ: 0.053 to 0.079 ms and 17,000 to 21,625 calls per second for the TypeScript servers across
all the runs.

| | |
|---|---|
| Pipes and sockets both gain | Given a socket pair, 1.1.0 itself took 0.074 to 0.111 ms and answered 8,904 to 11,378 calls per second, so the gain comes from the program and not from the kind of stream. |
| Calls that do work gain less | `tools/list` took 0.092 to 0.731 ms over pipes where 1.1.0 took 0.177 to 0.943 ms, and `list_portals` 0.101 to 0.188 ms where 1.1.0 took 0.169 to 0.351 ms. |
| Start-up and memory did not move | Cold start was 7.81 to 22.65 ms, and resident memory after the loops 9,520 to 16,220 kB. |
| Beside the TypeScript servers the programs are now level or ahead in this harness | The gap is a few hundredths of a millisecond, and another client can order the two differently. It is not a ranking. |

What these figures do not cover:

| | |
|---|---|
| macOS and Windows | The change is for Linux. Elsewhere the programs read their streams as in 1.1.0, and nothing was measured there. |
| `TN_MCP_STDIO=blocking` | The setting selects the path of 1.1.0. It was not timed again with this harness. |
| A quiet machine | The six later runs started at a load average of 1.0 to 1.9, because a build ran beside them; the two runs of 1.1.0 over pipes started at 0.5 to 1.1. |
| The released files | The figures are of a build of the tree, not of the 1.2.0 release archive. |
| The last change before the cut | After these runs the choice of streams gained one check at start-up: a socket must have a peer. It runs once per process, changes nothing per message, and was not timed again. |

To repeat it, run `scripts/bench-compare/outside.sh` as [Running the harness](#running-the-harness)
describes, once with `--streams pipes` and once with `--streams sockets`.

### The same measure on 2027-01-02

![The time from starting a program to its answer to initialize, in milliseconds on a log scale, measured on one machine on 2 January 2027. The programs of this project took 9.54 to 32.44. The four reference servers of the protocol's maintainers took 136.55 to 690.11.](../assets/diagrams/perf-start.svg)

![Resident memory in megabytes, measured on one machine on 2 January 2027. The programs of this project held 11.6 to 17.9. The four reference servers of the protocol's maintainers held 75.1 to 132.4.](../assets/diagrams/perf-memory.svg)

![The median round trip of a ping over stdio, in milliseconds on a log scale, measured on one machine on 2 January 2027. The programs of this project took 0.046 to 0.058. The four reference servers of the protocol's maintainers took 0.058 to 1.115.](../assets/diagrams/perf-ping.svg)

On 2027-01-02 every one of the ten programs started faster than every reference server, held less
memory and had a lower median `ping`. The harness, the counts and the reference servers are those of
the table above. The programs are static (`x86_64-unknown-linux-musl`), built from commit `f7a03a5`.
Each cell is the range over two runs made back to back, over pipes.

| Subject | Cold start, ms | Resident memory, kB | `ping`, ms | `ping` p99, ms | Pings per second | `tools/list`, bytes | `tools/list`, ms |
|---|---|---|---|---|---|---|---|
| `tn-agridata-mcp` | 11.21 to 12.34 | 17,908 to 17,924 | 0.048 to 0.055 | 0.101 to 0.133 | 15,054 to 16,570 | 76,112 | 0.567 to 0.586 |
| `tn-datagovtn-mcp` | 20.71 to 22.93 | 17,248 to 17,292 | 0.050 to 0.052 | 0.133 to 0.184 | 16,008 to 16,754 | 51,795 | 0.417 to 0.462 |
| `tn-environnement-mcp` | 9.81 to 10.33 | 11,580 to 11,612 | 0.050 to 0.052 | 0.115 to 0.160 | 15,924 to 17,269 | 11,822 | 0.121 to 0.129 |
| `tn-geo-mcp` | 9.54 to 11.16 | 15,864 to 15,960 | 0.048 to 0.054 | 0.128 to 0.191 | 16,316 to 17,889 | 59,530 | 0.478 to 0.497 |
| `tn-ins-mcp` | 10.41 to 12.04 | 11,660 to 11,684 | 0.051 to 0.058 | 0.155 to 0.184 | 17,384 to 17,641 | 23,561 | 0.201 to 0.225 |
| `tn-interieur-mcp` | 10.54 to 12.12 | 11,676 to 11,748 | 0.051 to 0.054 | 0.130 to 0.246 | 16,454 to 16,847 | 19,673 | 0.154 to 0.164 |
| `tn-openculture-mcp` | 19.88 to 21.81 | 17,228 to 17,244 | 0.048 to 0.050 | 0.117 to 0.147 | 16,755 to 17,375 | 62,007 | 0.498 to 0.499 |
| `tn-opendata-mcp` | 31.40 to 32.34 | 17,888 to 17,940 | 0.046 to 0.052 | 0.108 to 0.151 | 16,305 to 17,708 | 96,588 | 0.656 to 0.707 |
| `tn-publications-mcp` | 30.44 to 32.44 | 15,368 to 15,452 | 0.049 to 0.053 | 0.117 to 0.142 | 15,794 to 15,905 | 38,509 | 0.336 to 0.360 |
| `tn-transport-mcp` | 11.23 to 11.79 | 17,300 to 17,324 | 0.053 to 0.055 | 0.140 to 0.176 | 13,499 to 17,453 | 62,059 | 0.451 to 0.533 |
| server-everything 1.0.0 (TypeScript) | 150.71 to 162.67 | 131,056 to 131,340 | 0.070 to 0.077 | 0.186 to 0.448 | 15,872 to 16,034 | 7,697 | 0.355 to 0.379 |
| server-memory 1.0.0 (TypeScript) | 136.55 to 152.52 | 129,328 to 129,504 | 0.058 to 0.074 | 0.160 to 0.324 | 14,454 to 15,758 | 11,109 | 0.378 to 0.423 |
| server-filesystem 1.0.0 (TypeScript) | 146.34 to 166.68 | 132,300 to 132,432 | 0.069 to 0.074 | 0.192 to 0.228 | 14,619 to 16,771 | 13,157 | 0.440 to 0.721 |
| mcp-server-time 2026.12.18 (Python) | 605.30 to 690.11 | 75,076 to 76,620 | 0.797 to 1.115 | 1.424 to 3.035 | 952 to 1,113 | 4,105 | 1.013 to 1.085 |

| | |
|---|---|
| Cold start | 9.54 to 32.44 ms for the programs, 136.55 to 166.68 ms for the TypeScript servers and 605.30 to 690.11 ms for the Python one. |
| Resident memory after the loops | 11,580 to 17,940 kB, 129,328 to 132,432 kB and 75,076 to 76,620 kB. |
| `ping` | The median was 0.046 to 0.058 ms for the programs, 0.058 to 0.077 ms for the TypeScript servers and 0.797 to 1.115 ms for the Python one. The slowest program was ahead of the fastest reference server by 0.016 ms in the first run and by 0.003 ms in the second, which is less than one server moves between two runs. The p99 ranges overlap: 0.101 to 0.246 ms against 0.160 to 0.448 ms. Back to back, the programs answered 13,499 to 17,889 pings per second and the TypeScript servers 14,454 to 16,771. |
| `tools/list` | 0.121 to 0.707 ms for answers of 11,822 to 96,588 bytes. The TypeScript servers took 0.355 to 0.721 ms for 7,697 to 13,157 bytes, and the Python one 1.013 to 1.085 ms for 4,105. |
| Against 1.3.0 | On 2026-12-22 the same measure gave 6.64 to 17.92 ms for a cold start, 9,868 to 15,988 kB and 0.037 to 0.039 ms for `ping`. The reference servers, the same programs on both days, were slower on 2027-01-02 as well: 100.22 to 109.44 ms became 136.55 to 166.68 ms for a start of the TypeScript servers. So most of the difference in time is the machine, and what the programs themselves lost since 1.3.0 is not separated from it. The memory did grow, by 1,400 to 2,300 kB in each program measured on both days. |
| The stdio rate limit | The harness sets `TN_MCP_STDIO_CALL_RPS` and `TN_MCP_STDIO_CALL_BURST` out of the way, so no timed call is refused. With the defaults a program serves 100 calls at once and 50 a second after that ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). |

The same measure on the 1.3.0 archive is in this page's history:
`git show 1c46eec:docs/04-ops-reference/PERFORMANCE.md`.

What these figures do not cover: macOS and Windows; another client or machine; a call that
reads data. The runs started at load averages of 1.08 and 1.11.

## A tool call, cold and from the cache

Command: `PERF_EDGE=1 PERF_ITERATIONS=21 PERF_OUT=/tmp/perf.json cargo test -p tn-conformance --release --test perf_harness -- --ignored report --nocapture`.
Each case runs on a fresh server and portal ("cold"), then again on the same server
("repeat"). The time is the call as the client sees it, over an in-memory pipe carrying the stdio
framing. Requests and bytes are counted by the local portal. The full document, both transports
included, is `tests/conformance/perf/baseline-2026-12-19-release.json`, and the table below is
transcribed from it.

Later changes replaced counts in that file and in the debug baseline, or added rows. Every time, CPU and memory figure of the
rows that were there is still the 2026-12-19 measurement.

| Date | Issue | What changed |
|---|---|---|
| 2026-12-20 | #257 | Script labels and a caveat add bytes: the six handshake `tools_list_bytes`, and the `response_bytes` of the CKAN search and dataset metadata cases and of the workflow built from them. The new counts are those a run on the merged tree measured. |
| 2026-12-21 | #358 and #184 | The six handshake `tools_list_bytes` rose by 720 (the value-state counts on three tools), and the `response_bytes` of `get_ins_observations` rose by 310 and of `read_environment_inventory` by 136 (the `field_classes` declarations), in both transports and in the two workflows built from them. |
| 2026-12-21 | #477 and #478 | The six handshake `tools_list_bytes` fell by 29 (the number formats left the output schemas, and the descriptions of the search tools gained their first sentence), and the `response_bytes` of `list_portals` rose by 84 (`checked_at_utc`), in both transports. |
| 2026-12-22 | #504 | The `response_bytes` of `list_ins_cubes` rose by 9,360 and of `describe_ins_cube` by 120 (`declared_period`), and of `get_ins_observations` by 54 (`frequencies`), in both transports and in the workflow built from them. |
| 2026-12-22 | #516 | The six handshake `tools_list_bytes` rose by 41 (a row-window cell is declared as text, a number, a boolean or `null`). |
| 2026-12-22 | #538 and #540 | The six handshake `tools_list_bytes` rose by 184 (a count's range is in its description, not in two keywords), and by another 332 at `2026-07-28`, where every result names the server. The `response_bytes` over HTTP, which is at that revision, rose by 332 on the CKAN server, 322 on INS, 317 on the environment server and 356 on the interior one, and by the same for each call of a workflow. Over stdio they did not change. |
| 2026-12-28 | #615 | The six handshake `tools_list_bytes` rose by 73 (the description of `read_pdf_resource` says that numbers are kept apart and no table is rebuilt). |
| 2026-12-28 | #570 | The six handshake `tools_list_bytes` rose by 212 (the caveat tag `transformed_text` in each tool's output schema, and the order of Arabic in the description of `read_pdf_resource`). |
| 2026-12-28 | #571 | The rows of `tn-publications-mcp` were added, measured that day on the 4-core Intel Xeon machine type the table below gives, with the same command. No count of another program changed. |
| 2026-12-28 | #616 | The `response_bytes` of `read_publication_table` rose by 1,790 for the five years it shows by default, because each value now carries its year and status. Its times are those measured for #571, before the change. |
| 2026-12-28 | #577 | The rows of `list_publication_issues` and of the workflow from the list of months to one table were added, and those of `list_publications` and `search` on that program measured again, because their lists now hold the monthly bulletin. Reading the recorded bulletin of December 2025 (11 pages, 683 KB) takes the workflow 60 ms, 54 of them for parsing. The other rows and counts did not change, except 12 bytes of `read_publication_table` over HTTP. |
| 2026-12-28 | #578 | The rows of `read_publication_text` were added, and the other rows of `tn-publications-mcp` measured again. The `response_bytes` of `list_publications` rose from 8,606 to 13,962 and those of `search` from 4,786 to 6,188, because the list has three more publications. The first three pages of the recorded finance law of 2027 take 28 ms, 26 of them for parsing. No count of another program changed. |
| 2026-12-28 | #581 | The `response_bytes` of `list_publications` rose from 13,962 to 18,240, because the list has two more publications, and answers over HTTP by 50 bytes, because the program's description is longer. The times are those measured for #578, before the change. |
| 2026-12-28 | #582 | The `response_bytes` of `list_publications` rose from 18,240 to 20,240, because it names ten tables of the energy report. No other count changed. |
| 2026-12-28 | #583 | The `response_bytes` of `list_publications` rose to 20,490, because the list names the table of the yearly energy balance. |
| 2026-12-28 | #589 | The `response_bytes` of `list_publications` rose to 22,546, because the list has one publication more, the wholesale food prices. |
| 2026-12-28 | #586 | The `response_bytes` of `list_publications` rose to 25,692, because the list has the daily rainfall too, and answers over HTTP by 29 bytes, because the program's description names it. |
| 2026-12-28 | #587 | The `response_bytes` of `list_publications` rose to 25,716, because the list names the two tables of the rainfall reports. |
| 2027-01-02 | #744, #746 and #747 | The rows of `tn-geo-mcp` were added, measured that day on the same machine type with the same command. The first call of a process reads the census table and the outlines into memory, which is the 3.03 ms. No count of another program changed. |
| 2027-01-02 | #749 | `find_geographic_features` was added and the rows of `tn-geo-mcp` were measured again. The case asks for the schools near a point: the map of Sousse from the loopback portal and the 6,104 records of the dated copy, which the first call parses. `list_geographic_layers` now names 20 layers of places, which is why its answer grew from 5,618 to 32,452 bytes. No count of another program changed. |
| 2027-01-02 | #757 | `read_grid_values` was added and the rows of `tn-geo-mcp` were measured again. The case asks for the rain of November 2026 at a point: three parts, 66 KB in all, of one file of 23 MB. They are its head, the list of its blocks and the block that holds the cell. `list_geographic_layers` names 19 grids more, so its answer grew from 32,452 to 70,546 bytes. The heaviest call reads the file of people, 24 MB, whose site sends no part of a file: 49 MB of memory and 33 ms of processor time. No count of another program changed. |
| 2027-01-02 | #691, #698 and #701 | The handshake `tools_list_bytes` fell by 1,644 in both transports: every output schema names `route` and `transport`, and none repeats a `default` any more. The `response_bytes` of the four INS tools rose by 56, because the statistics portal serves plain HTTP and the answer now says so, and those of `find_geographic_features` by 34, because part of its answer comes from a dated copy. |
| 2027-01-02 | #773 to #776 | `find_geographic_sources` and `get_geographic_evidence` were added and the rows of `tn-geo-mcp` were measured again. The case of the second asks for the height of a point with a check: four parts, 2.8 MB in all, of the files of two publishers. The other answers of the program grew by up to 2,066 bytes: `next_call`, the population of a unit, and the coast in the list of layers. No count of another program changed. |
| 2027-01-02 | #761 | The `response_bytes` of `list_geographic_layers` rose by 180 in both transports, because a layer whose publisher gave no answer to its last check now says on which day (`no_answer_on`). The tool list of `tn-geo-mcp` rose by 42 for the same field. The times are those measured for #773, before the change. |
| 2027-01-02 | #765 | The `response_bytes` of `find_geographic_sources` rose by 208 in both transports, because the daily rain reports of the agriculture observatory are described in full. The times are those measured for #773. |

![Bars for the median time of the first call of a tool, in milliseconds, measured against a local portal. get_administrative_divisions 60.73, read_publication_text 28.03, get_interior_dataset 25.36, get_ins_observations 16.54, search_ins_indicators 13.90, read_environment_inventory 10.91, search_interior_datasets 7.76, get_geographic_evidence 6.56, find_geographic_features 3.26, read_publication_table 3.01, list_publication_issues 2.80, read_grid_values 2.36, list_geographic_layers 1.68, list_ins_cubes 1.53. The other tools of the table take at most 1.27.](../assets/diagrams/perf-tools.svg)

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
| `list_publications` | 0.42 / 0.52 / 0.63 | 0.40 / 0.49 / 0.73 | 0 / 0 | 0 | 25,716 |
| `list_publication_issues` | 2.51 / 2.80 / 3.14 | 0.85 / 0.99 / 1.61 | 2 / 0 | 17,569 | 10,710 |
| `read_publication_table` | 2.74 / 3.01 / 3.45 | 0.67 / 0.77 / 1.00 | 2 / 0 | 78,924 | 16,986 |
| `read_publication_text` | 27.43 / 28.03 / 29.66 | 0.85 / 0.94 / 1.08 | 2 / 0 | 121,463 | 30,261 |
| `find_administrative_areas` | 0.33 / 0.42 / 3.50 | 0.29 / 0.47 / 0.71 | 0 / 0 | 0 | 3,778 |
| `find_containing_areas` | 0.39 / 0.48 / 2.13 | 0.35 / 0.46 / 0.69 | 0 / 0 | 0 | 8,512 |
| `list_geographic_layers` | 1.26 / 1.68 / 2.49 | 1.19 / 1.49 / 2.13 | 0 / 0 | 0 | 72,792 |
| `find_geographic_features` | 2.97 / 3.26 / 21.55 | 1.33 / 1.53 / 1.85 | 2 / 0 | 1,757 | 47,462 |
| `read_grid_values` | 2.11 / 2.36 / 5.21 | 0.49 / 0.64 / 1.24 | 3 / 0 | 66,315 | 4,586 |
| `find_geographic_sources` | 0.56 / 0.60 / 0.83 | 0.48 / 0.55 / 0.87 | 0 / 0 | 0 | 9,162 |
| `get_geographic_evidence` | 5.18 / 6.56 / 9.60 | 1.36 / 1.55 / 2.01 | 4 / 0 | 2,844,610 | 16,196 |

The CKAN tools cache nothing, so a repeat makes its request again; the statistics, environment,
interior and publications tools answer a repeat from the cache with no request, except `get_ins_observations`,
which asks again for the observations.

The harness parses in its own process. The program itself reads each workbook of
`read_publication_table` in a separate worker process, which costs about 15 ms more
([parser worker](../05-architecture/parser-worker.md)).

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
| `fixtures/publications/finances/service-dette-2026-07-31.xls`, the largest recorded XLS, measured on 2026-12-28 | XLS | 76,288 | 39 | 0.22 / 0.24 / 0.29 | 318.1 |
| `crates/tn-tabular/fixtures/far-cell.xls`, a hostile file | XLS | 5,632 | refused | 0.007 / 0.007 / 0.012 | n/a |
| `fixtures/pdf/rapport_minimal_2026-12-18.pdf`, one line of text | PDF | 779 | 1 | 0.14 / 0.14 / 0.36 | 5.5 |
| generated, 20 text pages | PDF | 40,513 | 20 | 5.0 / 6.8 / 10.7 | 5.9 |
| generated, 200 text pages | PDF | 402,845 | 200 | 64.0 / 72.2 / 80.0 | 5.6 |

XLSX throughput is per compressed byte. How XLS time grows with size is not measured: the recorded
files are small, and nothing in the workspace writes the format. Ten times the input costs about ten times the time for each measured reader (CSV 12.1,
XLSX 10.9, PDF 10.6 from the medians above). The heaviest parse, the CSV at the cell cap, uses
1.5 s of the 30-second parse limit.

## Peak memory

| What | Peak | Method |
|---|---|---|
| A release program at rest, after `initialize` and `tools/list` | 11,216 to 17,536 KiB at the median, 17,716 KiB at most | `VmHWM` of the process, table above |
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

## Places near a point, and the delegation of a point

Decision (2027-01-02, #710): no spatial index. Both questions are answered by looking at every place or every outline,
and that takes less than a millisecond at the sizes read today.

| Work | Size | Median of four runs | 99th percentile, highest of four |
|---|--:|--:|--:|
| Places within 25 km of a point | 12,000, as many as the largest list a tool reads today | 0.034 to 0.040 ms | 0.15 ms |
| The same | 120,000 | 0.33 to 0.42 ms | 0.55 ms |
| The same | 1,200,000 | 6.2 to 7.1 ms | 8.9 ms |
| The delegations at a point, or the nearest one and its distance | 279 outlines, 38,728 corners | 0.70 to 0.87 ms | 1.2 ms |

A list of places passes a millisecond somewhere between 120,000 and 1,200,000 entries. Past 120,000 entries, or when the
median for an outline passes a millisecond, decision 5 of
[ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md) is open again.

Measured on 2027-01-02 on an Intel Xeon at 2.30 GHz with 4 cores and 15 GiB, release profile, at commit `b9ea4c8`, offline.
Two other programs were running during three of the four runs. The sizes and the seed of the points are in the source.
Each size of list is searched 101 times, and 20,001 points are looked up, some of them at sea:

```sh
cargo run --release -p tn-geo --example measure
```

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
| Size of each release program | 24 MiB (largest measured 21,332,080 bytes, `tn-publications-mcp`) | bytes | `release_programs_stay_within_their_budgets` and, for `tn-relay`, `the_relay_stays_within_the_budgets_of_a_program` in `tests/conformance/tests/release_programs.rs`; `scripts/ci-local.sh`, test job |
| Start-up to the `initialize` answer | median 250 ms per program (slowest median measured 24.7 ms) | wall clock, about ten times the median | same tests |
| `tools/list` answer time | median 50 ms per program (slowest median measured 5.86 ms, the first call in a new process) | wall clock, about nine times the median | `release_programs_stay_within_their_budgets` |
| Peak memory at rest | 40 MiB per program (largest measured 17,716 KiB on the static build, 22,624 KiB on a glibc build) | memory | both tests |
| Standard output carries only the protocol | one line per request; no shipped code writes to stdout | count | `release_programs_stay_within_their_budgets`, and `nothing_but_the_protocol_writes_to_standard_output` in `tests/conformance/tests/stdio_hygiene.rs` (conformance suite) |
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

A heaviest-call case that is over its budget is measured up to twice more, and its lowest CPU time
and its lowest memory count. Other work on the machine only ever adds to these figures. A case whose
own work grew is over its budget all three times and fails the test.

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

The harness measures only what the recorded fixtures can answer. The other tools are listed here
and in the JSON (`unmeasured_tools`) so a gap does not look like a fast tool;
`every_served_tool_is_measured_or_named_as_not` fails when a served tool is in neither list.
Their output schemas are checked all the same, against answers written for the test, by
`tests/conformance/tests/perf_harness/output_schema_rest.rs` and, for the tools that download a
file, by `crates/tn-ckan-server/src/server/output_schema.rs`; they are still not measured.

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

Of `tn-geo-mcp`, one layer of places, one grid and one question with a check are measured. The other
20 layers, 18 grids and 58 questions are not.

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
`/proc/self`); elsewhere CPU time and memory read `n/a`, so no case can be over its budget there, and
the test that lowers the budgets compares figures it is given. To replace
a baseline after a deliberate change, run the command and copy the output over the file; the count
test then holds the new counts. `baseline-2026-12-19-debug.json` is a debug-build run of 15
iterations at commit `68cebcc`, kept for its debug CPU and memory figures.

The [comparison with the maintainers' reference servers](#beside-reference-servers-written-by-the-protocols-maintainers)
is repeated with one command, on Linux, from the repository root, with the release programs built
or unpacked:

```
scripts/bench-compare/outside.sh [PROGRAMS_DIR] [OUT_DIR] [--streams pipes|sockets]
```

`--streams sockets` gives each subject the two ends of a socket pair as its standard streams.
Pipes are the default. The results name the kind that was used.

The script installs the four reference servers at the versions above into `OUT_DIR`, which needs
`npm`, `python3` and access to the two package registries. The measurement itself runs with no
network. The subjects file is the JSON list of the other servers: for each one its name, command
line, environment, package version and cheapest call. The script writes it to
`OUT_DIR/subjects.json` from `scripts/bench-compare/outside-subjects.example.json`, and leaves the
results in `OUT_DIR/results.json` and `OUT_DIR/report.md`. The interpreters are the ones on `PATH`,
so another Node or Python version gives a different comparison.
