# Testing Strategy

This page lists the kinds of test the family has, what each one proves, and what is left
untested on purpose. Read it before adding a test, or to judge what a passing run shows.

## Contents

- [The kinds of test](#the-kinds-of-test)
- [Failure paths are tested, load is measured offline](#failure-paths-are-tested-load-is-measured-offline)
- [What a survey is, and what it is not](#what-a-survey-is-and-what-it-is-not)
- [Required test categories](#required-test-categories)
- [What to test for each kind of server](#what-to-test-for-each-kind-of-server)
- [CI policy](#ci-policy)

## The kinds of test

![Five kinds of test run on every commit and need no network: unit tests of domain logic and parsers, contract tests on recorded fixtures, conformance tests of the MCP protocol shapes, failure-path tests and security negative tests. Integration tests read the live portals and run only when someone asks for them. Load is measured by an offline harness on recorded fixtures and is not asserted against a target.](../assets/diagrams/test-layers.svg)

| Kind | What it proves | Runs |
|---|---|---|
| Unit tests | domain logic and parsers | on every commit |
| Contract tests on recorded fixtures | what a client or a model reads has not moved | on every commit |
| Conformance tests | the protocol's shapes | on every commit |
| Failure-path tests | a dead portal, a retry, a limit | on every commit |
| Security-oriented negative tests | what must be refused is refused | on every commit |
| Integration tests against live portals | the tools handle what the portals publish today | by hand or on a schedule |

### Failure paths are tested, load is measured offline

Failure paths are covered by three groups of tests: retry and backoff in `tn-http`;
`PortalRegistry` degrading a dead portal to `Unavailable` instead of refusing to start; and
`crates/tn-mcp-remote/tests/edge.rs` over the remote edge's rate, body and auth limits.

Load is not tested against a target. This is a decision. There is no deployment to size
against, so a throughput figure would be a number with no target beside it: decoration that
reads as assurance. The bounds that matter are enforced instead: per-portal rate limiting,
per-call row and byte budgets, and in remote mode one token bucket per token label with one
bucket for the whole server behind them (`crates/tn-mcp-remote/src/limits.rs`). Per-client-address
limits are left to the layer in front, see `TRANSPORTS.md`.

What exists is a measurement. An offline harness (`tests/conformance/tests/perf_harness/`,
#147) runs each tool and four representative workflows against loopback portals serving
recorded fixtures, over the in-memory pipe and over Streamable HTTP. It reports latency
percentiles, upstream requests, bytes downloaded, rows, CPU time and peak resident memory. It
contacts no portal and enables no live-test feature.

Its counts are exact, and a test fails when they move
(`a_second_run_reproduces_every_count_and_the_baseline_holds`). Its timings are ranges and are
asserted only as ratios (ten times the input against the time, #457). The command, the
committed baseline (`tests/conformance/perf/`), every budget and the test that holds it are in
[PERFORMANCE.md](../04-ops-reference/PERFORMANCE.md).

Three checks are built on the harness:

- the budget for the heaviest legal call per tool (#241,
  `the_heaviest_calls_stay_within_their_recorded_budgets`);
- the response-size table ([RESPONSE-SIZES.md](../04-ops-reference/RESPONSE-SIZES.md), #364,
  `the_response_size_table_is_current`);
- the parse-scaling check (`parse_time_grows_in_proportion_to_the_input`).

The release programs themselves are measured by `release_programs_stay_within_their_budgets`,
which needs the release build and runs in `scripts/ci-local.sh`. A concurrency or soak test
that drives a server past what one operator would send is absent, for the reason given above.

### What a survey is, and what it is not

| | Answers | Is it a test? |
|---|---|---|
| A survey: `pdf_survey`, `agridata_survey`, the portal schema dumps | what is out there. It writes a fixture | no: it exercises no tool |
| A live test | does the tool handle it | yes |

The climate survey recorded the station schema correctly for weeks while the tool built on it refused fifteen real
measurements: the defect was in the values, not in the schema.

## Required test categories

| Category | What it holds | Where |
|---|---|---|
| JSON-RPC envelope | the protocol's message shapes | `tests/conformance/tests/protocol.rs` |
| Result schemas | every tool a server serves has a structured result checked against the `outputSchema` the same connection lists (#457, #532), with one validator, `tests/conformance/src/json_schema.rs`. `every_served_tool_has_a_structured_result_checked_against_its_schema` fails when a served tool has no such check | `tests/conformance/tests/perf_harness/output_schema.rs` for the tools the recorded fixtures can answer, `output_schema_rest.rs` beside it for the rest, against answers written for the test. `read_tabular_resource`, `read_pdf_resource` and `fetch` of a resource download only from a portal's own host, so they are checked in `crates/tn-ckan-server/src/server/output_schema.rs` |
| Retry and backoff, cache refresh | a slow or failing portal | `tn-http`, `tn-cache` |
| Portal smoke tests, known prefix and endpoint quirks | what a portal does | the `*_live.rs` suites and the regression tests |
| The contract record, for all ten programs (#201) | what a client or a model reads | [below](#the-contract-record) |
| The release comparison (#202) | a removal or a deprecation has its changelog entry. No earlier release is reported as SKIPPED, not as a pass | `tests/conformance/tests/contract_change.rs` drives `scripts/check-contract-change.sh` on a throwaway repository, as `release_tag.rs` drives the tag check. The comparison is `tests/conformance/src/contract.rs` |
| Documentation guards | the prose agrees with the tree: counts, source paths, status blocks, the archive README, the figures that closed decisions. They normalise whitespace before matching and generate every spelling of a banned number | `documented_counts.rs`, `archive_readme.rs`, `derived_docs.rs`, `decisions_live.rs` |
| Protocol abuse over a real socket | invalid JSON, a batch, an unknown method, a disagreeing `MCP-Protocol-Version`, an unsupported HTTP method, an oversize header and a call before `initialize` each get a 4xx or a JSON-RPC error with no path, panic text or stack, and a valid call still succeeds afterwards. **Re-run them after every rmcp upgrade**: a failure is a change in the SDK to be judged | `crates/tn-mcp-remote/tests/protocol_abuse.rs` |
| The remote edge over a real socket | wrong, malformed, prefix and wrong-length tokens, concurrent clients, Host and Origin, rate limits, slow clients | `crates/tn-mcp-remote/tests/edge.rs`. Accepting any non-empty bearer value fails ten of them |
| | a body that trickles; shutdown with a request in flight | `body_deadline.rs`; `drain.rs` |
| | every class of wrong OAuth token, the metadata document, scopes, key rotation, a failed refresh | `oauth.rs`, against a stand-in authorization server on loopback |
| Offline means offline | a unit test that names a portal host asks the policy object (the allowlist, the rate profile, the retry budget) and never opens a socket | a rule and not a guard: `live_gating.rs` cannot see a test that never claims to be live |

### The contract record

![An activity diagram. A test compares what the program serves with the golden file. When they match, the test passes. When they differ, the test writes what it saw under target and prints the command that accepts it. A reviewer reads the difference line by line. If the change was meant, the golden file is updated in the same commit. If it was not, the code is corrected and the test runs again.](../assets/diagrams/golden-change.svg)

| Under `tests/conformance/golden/` | Holds |
|---|---|
| `tool-schemas/<binary>.json` | every tool as served: title, description, both schemas, annotations |
| `instructions/<binary>.txt` | the whole `instructions` string |
| `tool-surface.txt`, `single-portal-surface.txt` | the names |
| `recorded-answers/<family>-<tool>.json` | one complete result per tool family, for a fixed request answered from recorded bytes |
| `open-world.txt`, `request-ceilings.txt` | whether each tool asks a publisher, and the most requests one call makes. A test refuses a pair that contradicts itself |

The tests are `the_tool_schemas_match_the_golden_record` and `the_server_instructions_match_the_golden_record` in
`protocol.rs`, and the `the_recorded_*_answer_is_pinned` tests in `recorded_answers.rs`. All run offline.

**A deliberate change updates the golden in the same commit.** A golden pins the current text and not its
correctness, so a blind `cp` accepts a wrong wording as readily as a right one. Whether a change is breaking is decided
against [COMPATIBILITY.md](COMPATIBILITY.md), not by the test. A new single-portal program or tool family joins
`common::BINARIES` or the list in `recorded_answers.rs`.

## What to test for each kind of server

| Kind of server | Tests it needs |
|---|---|
| Stateless, CKAN | fixture tests heavily, live tests sparingly |
| Stateful, or a crawler | refresh, stale reads and failure recovery as well |
| Heavy on parsers | malformed input, oversized input, poison files, and a fuzz target |

Each parser of portal files and pages has a fuzz target in `fuzz/fuzz_targets/`: XLSX, XLS, CSV, TSV, the
delimited-text reader behind both, PDF, INS XML, the interior ministry's HTML and the culture catalogue's list. Two
more read coordinates as publishers write them and outlines of areas. The answers of CKAN's interface, read by
`serde_json` alone, have none. The targets start from the recorded portal files. One crafted input was enough to abort a
process: a 1.5 KB XLSX and a 1 MB PDF each did in the 2026-11-27 audit.

| A fuzz finding is | It is not |
|---|---|
| an abort, a timeout, memory past the limit, or a panic in this repository's own code | a panic in a dependency, which the servers contain |

`.github/workflows/fuzz.yml` runs each target for ten minutes a week under a 512 MB memory limit. `fuzz/README.md` says
how to run one locally.

### Publishers of files

For [`tn-publications-mcp`](../05-architecture/publications-program.md). A wrong figure from a file
looks exactly like a right one, so these tests come before a publication is offered to anyone:

- **Every number against a second reader.** Each recorded file is read by this project and by an
  independent program, and every number has to agree. A hand-made sample proves less: 200 cells
  without an error still allow, at 95% confidence, one wrong cell in 67.
- **The publisher's own arithmetic.** Where a table prints totals, the parts have to add up to them
  within the rounding of the printed figures. A table that fails is not served, unless the fault is
  the publisher's own: then the answer names it.
- **A layout that changed.** Each adapter is tested with a moved column, a new column, a new header and
  a missing table. A new year is read; anything else is refused.
- **A real assistant, before each release.** [Questions](../07-reference/ASSISTANT-QUESTIONS.md)
  in three languages show whether it finds the right table and reads the right year. `scripts/ask-assistant.py`
  asks them. The rules on that page are the acceptance test of a release.
- **The live site, every Monday.** `publications_live.rs` reads each publication and checks the same
  totals ([what each finding means](../06-runbooks/smoke-tests.md#publishers-of-files)).
- **Real files only for the readers.** The recordings are in
  [`fixtures/publications/`](../../fixtures/publications/README.md), with the hash of what the publisher
  serves and without the names of the employees who made them.

A milestone closes when its gate holds:

| Milestone | Closes when |
|---|---|
| M7, evidence and design | the budget specification answers every question of a builder; the [questions put to an assistant](../07-reference/ASSISTANT-QUESTIONS.md) pass |
| M8, the yearly budget series | every cell of the six workbooks equals the second reader's |
| M9 to M11, the PDF reports, energy, rainfall and prices | the three tests of #556 pass, or the publication is served as page text; the fuzz targets run clean |
| Every release | the local gate, the live suite, the documents, and one question answered in a real assistant |

### Geographic data

For [`tn-geo-mcp`](../02-server-specs/MCP-21-geography-21.md). A unit that is wrong by one border reads like a right
one, so the recorded tables are checked against sources that did not make them:

- **The list of units against the census workbook.** The recording program refuses a workbook whose counts, codes or
  populations do not add up, and a test pins the counts.
- **The outlines against two other publishers.** `crates/tn-geo/examples/compare_areas.rs` places the Ministry of
  Education's schools in them, and compares them with the city of Sousse's own map.
  [The report](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) gives the agreement by distance from a border.
- **The side of a border by a second method.** A test asks both methods about 100,000 places and accepts no difference.
- **Distances against reference values** from a published geodesic library, kept in the test.
- **Every layer of places against what its publisher sent.** `crates/tn-geo-server/tests/feature_layers.rs` asks each category
  over cuts of the real answers in `fixtures/geo/`: each record has its source, a layer that cannot be read is named, and
  the point asked about is in no request. The counts of usable positions are measured on the whole files
  ([the report](../07-reference/GEO-LAYER-QUALITY-2027-01-02.md)).
- **Every value of a grid against another reader.** GDAL read 272 cells of the publishers' files at eight places, and the
  program must find the same numbers in the same bytes: `crates/tn-geo-server/tests/grid_values.rs` replays the parts kept in
  `fixtures/geo/grid-parts/`. The format itself is tested on small grids that a script wrote and GDAL read,
  cut at every byte and changed at every byte (`crates/tn-geo-grid/tests/against_gdal.rs`).
  [The report](../07-reference/GEO-GRID-CHECK-2027-01-02.md) has the numbers, and `scripts/check-grids.py` makes the
  comparison again from the publishers.
- **The choice of a source as a table.** What `get_geographic_evidence` would read for every indicator and purpose is
  recorded in `tests/conformance/golden/geo-plans/`, 98 plans. A new source or a changed rule shows there as a difference that
  a reviewer reads. Four properties are checked on 6,000 questions that a seeded generator makes: the cost stays under the
  ceiling; no source stands twice or against a gate; the order of the sources in the tables changes nothing; and neither does
  a source that was refused (`crates/tn-geo/tests/route.rs`).
- **Twelve questions of the owner's brief, over both transports.** `tests/conformance/tests/geography_scenarios.rs` has one
  test for each: a small radius, the unit that holds a point, a locality by name, cultural sites, transport stops, one school
  in two sources, nothing found, a silent publisher, a position that contradicts its own record, an impossible point,
  outlines over the limits, and an answer that is cut or misses a source. Every point asked about is a publisher's own, with
  its file, date and terms in `fixtures/geo/scenarios.json`. A name is found when it is a unit of the census; a quarter or a
  beach is not, because [no list of such names was built](../05-architecture/decisions/ADR-0030-geographic-questions.md).
- **Five real questions from start to end.** `crates/tn-geo-server/tests/evidence.rs` answers them from what the publishers sent,
  kept in `fixtures/geo/use-case-parts/`, and again with a publisher that is silent.
- **The terms of the data.** `tests/conformance/tests/data_notices.rs` fails when a table inside a program is missing
  from `DATA-NOTICES.txt`.

[`geo-data.md`](../06-runbooks/geo-data.md) says which of these to run when a table is refreshed.

### The way to a site

| What | Where it is tested |
|---|---|
| The order of direct request, relay and dated copy | `crates/tn-http/tests/relay_route.rs`, with a stand-in for the site and one for the relay |
| What the relay carries, refuses and logs | `crates/tn-relay/tests/`, with the real program code on a local port |
| Both ends together, through a proxy with TLS | by hand, [on 2027-01-02](../06-runbooks/relay.md#what-was-tried-and-what-was-not) |
| The same data from Tunisia and from abroad | `scripts/check-routes.py`, [by hand from each place](../06-runbooks/smoke-tests.md#from-abroad); the weekly workflow runs it from abroad |

## CI policy

Default CI uses fixtures and mocks. Live portal tests are feature-gated or scheduled.
