# The official conformance suite and the MCP Inspector

On 2027-01-02 the protocol's own conformance suite ran against the ten programs and a test
fixture, at two revisions of the specification, with no network. It made 1,958 checks:
1,260 passed, 656 are in the baseline as not applying, and 42 are information only. None
failed or warned outside the baseline, and no baseline entry was left over. The MCP Inspector's
command line then listed every program's tools at both handshakes and reported no schema error.

The baseline is the list of checks that do not apply to these servers, each with its reason.
A check that fails because of a defect is never put there. Three defects showed on the way,
and all three were fixed in version 1.2.0: [#512](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/512),
[#513](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/513) and
[#516](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/516).

This is evidence about the protocol as the suite checks it. It is not evidence about a client
product: that is the [client verification log](CLIENT-VERIFICATION.md). The runs with the
official SDK clients are in [SECOND-CLIENT-RUN.md](SECOND-CLIENT-RUN.md).

![Inside a network namespace with loopback only, the conformance suite reaches a program or the test fixture through a pass-through proxy that adds the bearer token. The Inspector starts each program over stdio and its tool names are compared with the golden lists. A summary and a report are written from both.](../assets/diagrams/official-conformance-run.svg)

## Contents

- [What is run](#what-is-run)
- [How to repeat it](#how-to-repeat-it)
- [Recorded run, 2027-01-02](#recorded-run-2027-01-02)
- [What the baseline holds](#what-the-baseline-holds)
- [What the suite found, and what was fixed](#what-the-suite-found-and-what-was-fixed)
- [The test fixture](#the-test-fixture)
- [What the run does not cover](#what-the-run-does-not-cover)

## What is run

`tests/official-conformance/run.sh` runs two tools that the protocol's maintainers publish:

- **The conformance suite**, `@modelcontextprotocol/conformance` 0.2.0. It tests a server
  over Streamable HTTP. Each subject is tested twice: at `--spec-version 2025-11-25` and at
  the suite's default revision, `2026-07-28`.
- **The MCP Inspector command line**, `@modelcontextprotocol/inspector` 2.20.0. It connects
  to each program over stdio with both handshakes, lists the tools, and calls `list_portals`
  where a program has it.

Both versions are pinned in `tests/official-conformance/package.json`, with a lock file.

The subjects are the programs and `tn-conformance-fixture`. The suite cannot send a
bearer token, and a program refuses to serve HTTP without one. So the script starts each
subject on `127.0.0.1` with a random token and puts a local pass-through proxy in front of it
that adds the token. The proxy changes nothing else.

Nothing leaves the machine during the run. After the install step the script restarts itself
inside a network namespace that has only a loopback interface, and stops if it is not in one.

## How to repeat it

On Linux, from the repository root, with Node, `npm`, `python3` and `unshare` installed:

```
cargo build --release --locked --workspace --bins
tests/official-conformance/run.sh --install
```

`--install` runs `npm ci` in `tests/official-conformance/`. It is the only step that uses the
network, and it comes before anything is started. Leave it out once the two packages are
installed.

The script writes `summary.json` and `report.md` under `target/official-conformance/`, with
the suite's own files and every log beside them. It exits `0` when no check failed or warned
outside its baseline, no baseline entry is stale or unused, and every Inspector check held.
It exits `1` when one of those is not so, and `2` when a run did not complete.

The run is a pre-release step. It needs Node and two packages from the npm registry, so it is
not part of `cargo test` or of the merge gate. What needs no Node is held by
`tests/conformance/tests/official_conformance.rs` on every gate run: the pins, the form of
every baseline entry, and the fixture's answers.

## Recorded run, 2027-01-02

Run on 2027-01-02 from 12:53:05 to 12:54:02 UTC, on Linux, against static programs
(`x86_64-unknown-linux-musl`) and the test fixture, all built from commit `f7a03a5`. Node
22.24.0. Result: pass. The programs carry the number 1.9.0 and what `CHANGELOG.md` listed as
unreleased on that day, `tn-geo-mcp` included.

The record before it, of version 1.3.0, covered the programs of that time and made 1,575 checks:
`git show 1c46eec:docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md`. At revision `2025-11-25` a
subject now has 65 checks where it had 62. Since version 1.4.0 a program keeps sessions for
clients of that revision, so the suite runs the checks of several streams in one session that
it skipped before with a warning.

### Suite at `--spec-version 2025-11-25`

| Subject | Checks | Passed | Failed, baselined | Warnings, baselined | Info | Outside the baseline |
|---|---|---|---|---|---|---|
| `tn-opendata-mcp` | 65 | 41 | 24 | 0 | 0 | 0 |
| `tn-agridata-mcp` | 65 | 41 | 24 | 0 | 0 | 0 |
| `tn-datagovtn-mcp` | 65 | 41 | 24 | 0 | 0 | 0 |
| `tn-openculture-mcp` | 65 | 41 | 24 | 0 | 0 | 0 |
| `tn-transport-mcp` | 65 | 41 | 24 | 0 | 0 | 0 |
| `tn-ins-mcp` | 65 | 40 | 25 | 0 | 0 | 0 |
| `tn-interieur-mcp` | 65 | 40 | 25 | 0 | 0 | 0 |
| `tn-environnement-mcp` | 65 | 40 | 25 | 0 | 0 | 0 |
| `tn-publications-mcp` | 65 | 40 | 25 | 0 | 0 | 0 |
| `tn-geo-mcp` | 65 | 40 | 25 | 0 | 0 | 0 |
| `tn-conformance-fixture` | 65 | 43 | 22 | 0 | 0 | 0 |

### Suite at the default revision, `2026-07-28`

| Subject | Checks | Passed | Failed, baselined | Warnings, baselined | Info | Outside the baseline |
|---|---|---|---|---|---|---|
| `tn-opendata-mcp` | 113 | 77 | 31 | 2 | 3 | 0 |
| `tn-agridata-mcp` | 113 | 77 | 31 | 2 | 3 | 0 |
| `tn-datagovtn-mcp` | 113 | 77 | 31 | 2 | 3 | 0 |
| `tn-openculture-mcp` | 113 | 77 | 31 | 2 | 3 | 0 |
| `tn-transport-mcp` | 113 | 77 | 31 | 2 | 3 | 0 |
| `tn-ins-mcp` | 113 | 71 | 34 | 4 | 4 | 0 |
| `tn-interieur-mcp` | 113 | 71 | 34 | 4 | 4 | 0 |
| `tn-environnement-mcp` | 113 | 71 | 34 | 4 | 4 | 0 |
| `tn-publications-mcp` | 113 | 71 | 34 | 4 | 4 | 0 |
| `tn-geo-mcp` | 113 | 71 | 34 | 4 | 4 | 0 |
| `tn-conformance-fixture` | 113 | 72 | 30 | 4 | 7 | 0 |

"Failed, baselined" and "Warnings, baselined" are checks the baseline lists as not applying.
"Outside the baseline" counts a failure or a warning the baseline does not list, and a
baseline entry whose check passed or never ran. It is zero in every row.

### MCP Inspector command line, over stdio

| Program | Tools listed, both eras | Tools in the golden file | `list_portals` | Schema note |
|---|---|---|---|---|
| `tn-opendata-mcp` | 20 | 20 | answered, no portal reached | 0 errors, 482 warnings across 20 tools |
| `tn-agridata-mcp` | 16 | 16 | answered, no portal reached | 0 errors, 379 warnings across 16 tools |
| `tn-datagovtn-mcp` | 11 | 11 | answered, no portal reached | 0 errors, 265 warnings across 11 tools |
| `tn-openculture-mcp` | 13 | 13 | answered, no portal reached | 0 errors, 317 warnings across 13 tools |
| `tn-transport-mcp` | 13 | 13 | answered, no portal reached | 0 errors, 316 warnings across 13 tools |
| `tn-ins-mcp` | 6 | 6 | not a tool of this program | 0 errors, 132 warnings across 6 tools |
| `tn-interieur-mcp` | 5 | 5 | not a tool of this program | 0 errors, 111 warnings across 5 tools |
| `tn-environnement-mcp` | 4 | 4 | not a tool of this program | 0 errors, 69 warnings across 4 tools |
| `tn-publications-mcp` | 8 | 8 | not a tool of this program | 0 errors, 199 warnings across 8 tools |
| `tn-geo-mcp` | 9 | 9 | not a tool of this program | 0 errors, 270 warnings across 9 tools |

Every program negotiated `2025-11-25` with the earlier handshake and `2026-07-28` with the
later one, and reported its own name and version. `list_portals` answered and reported no
portal as available, which is the right answer with no network.

The schema note is the Inspector's own count from its schema portability check. An error
fails the run. The 2,540 warnings are kept:
[What the run does not cover](#what-the-run-does-not-cover) says why.

## What the baseline holds

A run is given the baseline files of its revision under `tests/official-conformance/baseline/`.
Each entry is one check, with one of three reasons:

| Reason | What it means | Example |
|---|---|---|
| a | The check calls a diagnostic tool that only a test server has | `test_image_content`, `test_sampling` |
| b | The check uses a feature these servers do not declare | prompts, logging, completions, resource subscriptions |
| c | The check reads a fixture resource (`test://...`) these servers do not have | `resources-read-text` |

A program that serves resources is given 24 entries at `2025-11-25` and 33 at
`2026-07-28`. A program that does not is given 25 and 38. The fixture is given
22 and 34, because it answers the diagnostic tools the programs lack.

The script fails a run when a baselined check passes, so an entry cannot outlive its reason.
A test refuses a baseline that lists either of the two suite findings below.

## What the suite found, and what was fixed

The first runs, against the 1.1.0 programs, reported two defects. A third came from the
Inspector's schema check. All three were fixed in 1.2.0.

| Finding | Check | What 1.1.0 did | What 1.2.0 and later do | Issue |
|---|---|---|---|---|
| A request from the server's own `localhost` address was refused | `dns-rebinding-protection:localhost-host-valid-accepted` | Answered `403` to any request with an `Origin` header that was not listed | Serves a request whose `Origin` is the loopback address it was sent to; every other origin is refused as before ([ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md)) | #512 |
| A resource-not-found error did not name the resource | `sep-2164-resource-not-found:sep-2164-data-uri` | Answered `-32002` with no `data.uri` | Answers `-32002` with the address asked for in `data.uri` | #513 |
| A table cell was declared as any value | The Inspector's `boolean-schema` rule | Declared the cells of a row window as a bare `true` in six programs | Declares each cell as text, a number, a boolean or `null` | #516 |

The request the suite sends to check that another host is refused was refused by 1.1.0 too,
and still is.

## The test fixture

The suite checks tool calls by calling tools with fixed names, such as `test_simple_text`
and `test_tool_with_progress`. The programs serve Tunisian open data and have no such
tools, so against them those checks can only report a missing tool.

`tn-conformance-fixture` has those tools and nothing else of its own. It is built from the
shared code the programs are built on: the same start-up, the same two transports, the same
tool listing, call dispatch, progress heartbeat and error result. A check that passes against
it passes against the code paths every program uses.

The fixture is a test program only: it is not under `servers/`, not in the golden tool lists
and not named by the release packaging, and a test holds all three.

## What the run does not cover

- **A client product.** The suite and the Inspector are test tools. A desktop assistant or a
  hosted connector is a separate check ([CLIENT-VERIFICATION.md](CLIENT-VERIFICATION.md)).
- **The data.** No portal is reached. The run says nothing about what a tool returns from a
  live portal.
- **Features these servers do not offer.** Prompts, logging, completions, sampling,
  elicitation, resource subscriptions, OAuth and tasks are not declared, so their checks are
  baselined or not run. [STANDARDS.md](../04-ops-reference/STANDARDS.md#not-proven-or-not-done)
  lists them.
- **macOS and Windows.** The script needs a Linux network namespace.
- **The Inspector's warnings.** Each one is a field that may be absent, written as a type
  list such as `["string", "null"]`. That spelling is valid JSON Schema, and the Inspector
  warns that some model providers accept a narrower dialect. The schemas keep it, because the
  alternatives say less: [KNOWN-LIMITATIONS.md](../04-ops-reference/KNOWN-LIMITATIONS.md#the-inspector-warns-about-nullable-fields-written-as-a-type-list)
  has the entry.
- **Later versions of the two tools.** The run is evidence about the versions named above. A
  run with another version is another run, recorded here with its date.
