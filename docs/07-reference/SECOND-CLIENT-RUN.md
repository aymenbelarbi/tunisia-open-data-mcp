# Runs with other SDK clients

Clients built on other SDKs than the servers' are run against the built programs, with no
network. On 2027-01-02 the official Python SDK client and the official TypeScript client made
1,676 checks against the ten programs, over stdio and Streamable HTTP, and none failed. Earlier
runs, of 2026-12-21 and 2026-12-22, made 1,368 checks against the programs of that time.
Every client in the conformance suites is `rmcp`, the SDK the servers are built on, so a
defect both halves share cannot show there. These runs are where it would show.

This is evidence about SDKs, not about client products. It does not back the "Tested." label
in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#clients), which needs a row in the
[client verification log](CLIENT-VERIFICATION.md).

![The official Python client and the official TypeScript client each connect to ten programs, over stdio and over HTTP, with the newest revision and with the one before. That makes 80 sessions and 1,676 checks on 2 January 2027, with no failure and no network. It is evidence about the client libraries and not about client products.](../assets/diagrams/two-sdk-clients.svg)

## Contents

- [The two official SDK clients, every program](#the-two-official-sdk-clients-every-program)
- [Run of 2027-01-02](#run-of-2027-01-02)
- [Recorded run, 2026-12-21](#recorded-run-2026-12-21)
- [What the runs of 2026-12-21 found](#what-the-runs-of-2026-12-21-found)
- [Run of 2026-12-22, version 1.2.0](#run-of-2026-12-22-version-120)
- [Run of 2026-12-22, version 1.2.1](#run-of-2026-12-22-version-121)
- [Run of 2026-12-22, version 1.3.0](#run-of-2026-12-22-version-130)
- [The earlier TypeScript SDK, one program](#the-earlier-typescript-sdk-one-program)
- [Recorded run, 2026-12-19](#recorded-run-2026-12-19)
- [What the run of 2026-12-19 found](#what-the-run-of-2026-12-19-found)

## The two official SDK clients, every program

`tests/sdk-interop/run.sh` drives two clients against each program: the official
Python SDK (`mcp` 2.x) and the official TypeScript client (`@modelcontextprotocol/client`
2.6.0, the version `scripts/widget-check/package-lock.json` resolves). Each client connects
over stdio and over Streamable HTTP, in its two ways of connecting: `auto` asks for revision
`2026-07-28` through `server/discover`, and `legacy` sends `initialize` at `2025-11-25`. That
makes 80 sessions.

Each session checks:

- the handshake: the revision the client asked for and the one it got, read from the messages
  on the wire, then `serverInfo`, the declared capabilities and `instructions`;
- `tools/list` as the SDK types it, and every input and output schema against the JSON Schema
  2020-12 meta-schema;
- `list_portals`, where the program has it: a success whose `structuredContent` validates
  against the tool's output schema, with the same JSON in a text block;
- a call that needs a source, with no source reachable: an error result the SDK parses, with
  the failure object in `_meta`. It is `search` for the programs that search a portal,
  `list_publication_issues` for `tn-publications-mcp` and `read_grid_values` for `tn-geo-mcp`.
  Over stdio the statistics server answers from the catalogue it ships instead; that passes only
  when the answer marks the source failed in `source_status`;
- `search` of the last two programs, which reads the lists they ship: an answer, with no source
  reachable;
- a tool that does not exist, and a real tool given an argument it does not take;
- where `resources` is declared: the list, the page, and an address that is not listed;
- over HTTP: `/readyz` without a token, a missing and a wrong bearer token, no session id in
  any answer, and a clean stop on SIGTERM.

No packet leaves the machine. Every program starts inside `unshare -rn`, a network namespace
with loopback only, and the run refuses to start when it cannot make one.

```sh
cargo build --release --locked --target x86_64-unknown-linux-musl
(cd scripts/widget-check && npm ci)              # installs the TypeScript client
sh tests/sdk-interop/run.sh /tmp/sdk-interop     # exit 0 when no check failed
```

The run needs Python with the `mcp` 2.x SDK and `jsonschema`, and Node 22. Installing those
needs PyPI and the npm registry, so the run is not part of `cargo test` or of
`./scripts/ci-local.sh`. It is a pre-release step, like the run of the earlier SDK below.

## Run of 2027-01-02

Static programs (`x86_64-unknown-linux-musl`) of commit `f7a03a5`, with Python 3.13.18 and Node
22.24.0. Exit status 0.

| Client | Transport | Connects with | Passed | Failed | Skipped |
|---|---|---|---|---|---|
| Python `mcp` 2.4.1 | stdio | `auto` | 187 | 0 | 38 |
| Python `mcp` 2.4.1 | stdio | `legacy` | 187 | 0 | 38 |
| Python `mcp` 2.4.1 | Streamable HTTP | `auto` | 237 | 0 | 38 |
| Python `mcp` 2.4.1 | Streamable HTTP | `legacy` | 237 | 0 | 38 |
| TypeScript client 2.6.0 | stdio | `auto` | 177 | 0 | 48 |
| TypeScript client 2.6.0 | stdio | `legacy` | 187 | 0 | 38 |
| TypeScript client 2.6.0 | Streamable HTTP | `auto` | 227 | 0 | 48 |
| TypeScript client 2.6.0 | Streamable HTTP | `legacy` | 237 | 0 | 38 |
| All | | | 1,676 | 0 | 324 |

The same run on the programs that link glibc gave the same count in every row. The 80 timed calls
without a source took between 1.1 ms and 3.3 s, 4.8 ms at the median.

A first run that day reported 16 failures, all of them the check's. It asked every program for a
portal through `search`, and `tn-publications-mcp` and `tn-geo-mcp` search lists they carry, so
they answered where the check expected an error. Each of the two is now asked for something only
its source holds, and its own `search` is a check of its own.

## Recorded run, 2026-12-21

Release build for `x86_64-unknown-linux-musl` of commit `cf71c32`, the code of version 0.17.0
before its number changed, on Ubuntu 24.04.5 with Python 3.13.18 and Node 22.23.5. Exit
status 0 after 2 min 59 s.

| Client | Transport | Connects with | Passed | Failed | Skipped |
|---|---|---|---|---|---|
| Python `mcp` 2.3.0 | stdio | `auto` | 153 | 0 | 18 |
| Python `mcp` 2.3.0 | stdio | `legacy` | 153 | 0 | 18 |
| Python `mcp` 2.3.0 | Streamable HTTP | `auto` | 193 | 0 | 18 |
| Python `mcp` 2.3.0 | Streamable HTTP | `legacy` | 193 | 0 | 18 |
| TypeScript client 2.6.0 | stdio | `auto` | 145 | 0 | 26 |
| TypeScript client 2.6.0 | stdio | `legacy` | 153 | 0 | 18 |
| TypeScript client 2.6.0 | Streamable HTTP | `auto` | 185 | 0 | 26 |
| TypeScript client 2.6.0 | Streamable HTTP | `legacy` | 193 | 0 | 18 |
| All | | | 1,368 | 0 | 160 |

A skipped check is one that does not apply. `tn-environnement-mcp`, `tn-ins-mcp` and
`tn-interieur-mcp` declare no `resources` (72 checks) and have no `list_portals` (72), and the
TypeScript client will not send `ping` on a `2026-07-28` connection, where the method no
longer exists (16).

## What the runs of 2026-12-21 found

The handshake was clean in all 64 sessions. In `auto` each client asked for `2026-07-28` and
got it without falling back. In `legacy` each asked for `2025-11-25` and got it.

A first run that day, against the 0.16.0 release programs, passed 1,365 checks and failed 3.
It led to two changes:

- The three failures were the check's. Over HTTP at `2026-07-28`, a method the program does
  not serve is answered `404` with a `-32601` body, as
  [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) documents. The TypeScript client
  reports that status as "not implemented", where the check expected a protocol error. The
  check now accepts both.
- The TypeScript client's schema validator printed 4,352 "unknown format" lines over 32
  sessions, for the Rust number formats in the output schemas. The formats were removed
  (#477), and the recorded run above printed none.

Two behaviours are worth knowing and are not defects:

- The Python client in `auto` sends `ping`, which `2026-07-28` removed. It is answered
  `-32601`, and the SDK prints a deprecation warning.
- With no portal reachable, the first `search` waits for the portal check before it answers
  `portal_unavailable`. Over the 64 calls that were timed in the recorded run, it took between
  1.7 ms and 13.5 s, 9.1 s at the median.
  [KNOWN-LIMITATIONS.md](../04-ops-reference/KNOWN-LIMITATIONS.md#a-name-server-that-never-answers-makes-a-call-wait-ten-seconds)
  says why a static program took that long, and what 1.2.1 changed.

Not exercised: prompts, completions, logging and tasks, which no program declares; progress
and cancellation; any call that needs a portal to succeed; tools other than `list_portals`
and `search`; a client pinned to a revision older than `2025-11-25`; OAuth; a burst over the
rate limit.

## Run of 2026-12-22, version 1.2.0

The same command, against the release build of the 1.2.0 tree: 1,368 checks passed, none
failed and 160 were skipped, with the same count in every row of the table above. Exit status
0 after 37 s.

One check was corrected first. Since 1.1.0 the statistics server answers a search from the
catalogue it ships when INS does not serve its own, and says so: the answer carries a
`source_failed` caveat and marks the source failed in `source_status`. The check expected an
error from every program, so it failed four times, for `tn-ins-mcp` over stdio. It now accepts
an answer that is not an error only when a source is marked failed.

This run used the programs `cargo build --release` writes to `target/release`, which link
glibc. Its 64 timed `search` calls took between 0.9 ms and 2.9 s, 3.0 ms at the median.

After the release was built, the run was repeated against the static programs of its
archive: 1,368 checks passed, none failed and 160 were skipped, in 177 s. The 64 timed
`search` calls took between 1.7 ms and 13.1 s, 9.1 s at the median, as in the recorded run at
the top of this page (#518).

## Run of 2026-12-22, version 1.2.1

The same command, against the static programs of the 1.2.1 release archive: 1,368 checks
passed, none failed and 160 were skipped, with the same count in every row of the table
above. Exit status 0 after 34 s.

The 64 timed `search` calls took between 0.9 ms and 3.0 s, 3.0 ms at the median.
Against the static programs of 1.2.0 they took up to 13.1 s, 9.1 s at the median: from 1.2.1 a
static program with no route to a name server refuses the lookup at once (#518).

## Run of 2026-12-22, version 1.3.0

The same command, against the static programs of the 1.3.0 release archive: 1,368 checks
passed, none failed and 160 were skipped, with the same count in every row of the table
above. Exit status 0 after 31 s.

The 64 timed `search` calls took between 0.6 ms and 3.2 s, 1.9 ms at the median.
The clients set the stdio call limit of 1.3.0 out of the way, so that none of their calls is
refused for its rate (#530).

## The earlier TypeScript SDK, one program

`tests/second-client/run.mjs`, with `@modelcontextprotocol/sdk` **1.32.3** (pinned in
`tests/second-client/package.json` and `package-lock.json`) on Node 22. For `tn-opendata-mcp`
over stdio and over the Streamable HTTP edge (a random port, a throwaway bearer token) it
performs `initialize`, `tools/list`, and one `tools/call` that needs no source: `list_portals`,
or `list_publications` or `list_geographic_layers` for a program that has no portals. It also fails if a listed tool is not annotated `readOnlyHint: true`.

No packet leaves the machine. The binary is started with every proxy variable pointing at a
local socket that accepts connections and answers nothing, the arrangement of
`servers/tn-opendata-mcp/tests/first_response.rs`, so each portal is as unreachable as a
blackholed host.

```sh
cargo build -p tn-opendata-mcp
cd tests/second-client
npm ci
node run.mjs ../../target/debug/tn-opendata-mcp     # exit 0 when both transports complete
```

`npm ci` leaves `tests/second-client/node_modules/` (ignored by git); delete it before running
`./scripts/check-docs.sh`, which would read the packages' own READMEs.

It needs Node 22 and the npm registry, which is why it is not part of `cargo test` or of
`./scripts/ci-local.sh`. **It is a pre-release step**, to be run by whoever cuts a release and
after an SDK upgrade on either side. The owner has not been asked whether it should join the
CI gate; until then it stays opt-in, and no gate depends on it.

## Recorded run, 2026-12-19

Build of the commit that added `tests/second-client/`, Linux, Node 22.23.5, exit status 0.
The output shows 1.5.0, the number the workspace carried that day; it is 0.12.0 in the
numbering in use since 2026-12-21. Standard output:

```text
stdio initialize: server tn-opendata-mcp 1.5.0, capabilities {"tools":{}}
stdio tools/list: 20 tools: fetch, find_agricultural_cooperatives, find_crop_production_data, find_cultural_events, find_cultural_sites, find_taxi_lines, find_transport_stops, find_water_resource_data, get_climate_observations, get_dataset_metadata, get_resource_schema, list_climate_stations, list_organizations, list_portals, list_themes, query_tabular_dataset, read_pdf_resource, read_tabular_resource, search, search_tunisian_open_data
stdio tools/call list_portals: 3461 characters of text, 4 portals in structuredContent
http initialize: server tn-opendata-mcp 1.5.0, capabilities {"tools":{}}
http tools/list: 20 tools: fetch, find_agricultural_cooperatives, find_crop_production_data, find_cultural_events, find_cultural_sites, find_taxi_lines, find_transport_stops, find_water_resource_data, get_climate_observations, get_dataset_metadata, get_resource_schema, list_climate_stations, list_organizations, list_portals, list_themes, query_tabular_dataset, read_pdf_resource, read_tabular_resource, search, search_tunisian_open_data
http tools/call list_portals: 4171 characters of text, 4 portals in structuredContent
OK: both transports completed initialize, tools/list and tools/call
```

## What the run of 2026-12-19 found

The TypeScript SDK completed all three steps on both transports. It printed, on standard
error, 224 lines of the form `unknown format "uint" ignored in schema at path ...`
(`uint`, `uint32` and `uint64`: 116, 60 and 48 times): its schema validator does not know the
integer formats the servers' output schemas carry on counts and offsets. The warning is
harmless, since the format is ignored and the call is not refused, but a client that treats
unknown formats as errors would refuse those results. The formats were removed from the output schemas on 2026-12-21 (#477).

On 2027-01-02 the same client completed the three steps on both transports against three
programs, and printed no such line:

| Program | Tools listed | The call |
|---|---|---|
| `tn-opendata-mcp` | 20 | `list_portals`: 5 portals |
| `tn-geo-mcp` | 9 | `list_geographic_layers`: 42 layers, grids and recorded tables |
| `tn-publications-mcp` | 8 | `list_publications`: 32 publications |
