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

There are six, in this order:

1. Unit tests for domain logic and parsers.
2. Integration tests for live portal behavior.
3. Contract tests using recorded fixtures.
4. Conformance tests for MCP protocol shapes.
5. Failure-path tests. Load is measured offline and is not asserted against a target (see below).
6. Security-oriented negative tests.

![Five kinds of test run on every commit and need no network: unit tests of domain logic and parsers, contract tests on recorded fixtures, conformance tests of the MCP protocol shapes, failure-path tests and security negative tests. Integration tests read the live portals and run only when someone asks for them. Load is measured by an offline harness on recorded fixtures and is not asserted against a target.](../assets/diagrams/test-layers.svg)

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

Several suites here are surveys: `pdf_survey`, `agridata_survey` and the portal schema dumps.
They record what a portal contains and write a fixture. They do not exercise a tool, and
treating them as coverage has cost this project a shipped bug: the climate survey recorded the
station schema correctly for weeks while the tool built on it refused fifteen real
measurements, because the defect was in the values, not the schema.

A survey answers "what is out there". A live test answers "does the tool handle it". Both are
needed, and only the second is a test.

## Required test categories

- JSON-RPC envelope tests.
- Schema validation tests. Every tool a server serves has a structured result checked against
  the `outputSchema` the same connection lists (#457, #532). The tools the recorded fixtures can
  answer are checked in `tests/conformance/tests/perf_harness/output_schema.rs`; the rest in
  `output_schema_rest.rs` beside it, against portal answers written for the test, which are not
  recordings. `read_tabular_resource`, `read_pdf_resource` and `fetch` of a resource download
  only from a portal's own host, so they are checked inside the server's crate
  (`crates/tn-ckan-server/src/server/output_schema.rs`), where a test can supply the file. All
  use one validator, `tests/conformance/src/json_schema.rs`.
  `every_served_tool_has_a_structured_result_checked_against_its_schema` fails when a served
  tool has no such check.
- Retry/backoff tests.
- Cache refresh tests.
- Portal-specific smoke tests.
- Regression tests for known prefix or endpoint quirks.
- The contract record, for all nine binaries (#201). Four directories under
  `tests/conformance/golden/` pin what a client or a model reads:
  - `tool-schemas/<binary>.json` holds every tool object as served (title, description, both
    schemas, annotations);
  - `instructions/<binary>.txt` holds the whole `instructions` string;
  - `tool-surface.txt` and `single-portal-surface.txt` hold the names;
  - `recorded-answers/<family>-<tool>.json` holds one complete result envelope per tool
    family (CKAN catalogue search, CKAN dataset metadata, INS, environment ministry, interior
    ministry) for a fixed request answered from the recorded fixture bytes.

  The tests are `the_tool_schemas_match_the_golden_record` and
  `the_server_instructions_match_the_golden_record` in `protocol.rs`, and the
  `the_recorded_*_answer_is_pinned` tests in `recorded_answers.rs`. All run offline.
  **A deliberate change updates the golden in the same commit.** On a mismatch the test writes
  what it saw under `target/` and prints the `cp` that accepts it. The reviewer reads the
  golden diff line by line, because a golden pins the current text and not its correctness,
  and a blind `cp` accepts a wrong wording as readily as a right one. Whether the change is
  breaking is decided against [COMPATIBILITY.md](COMPATIBILITY.md), not by the test. A new
  single-portal binary or a new tool family joins `common::BINARIES` or the list in
  `recorded_answers.rs`.
- The release comparison (#202). `tests/conformance/tests/contract_change.rs` drives
  `scripts/check-contract-change.sh` on a throwaway git repository, as `release_tag.rs` drives
  the tag check. A removal with a `Breaking` entry passes and without one fails. A deprecation
  needs a `Deprecated` entry. A removal that was never deprecated fails. No earlier release is
  reported as SKIPPED rather than as a pass. The comparison is
  `tests/conformance/src/contract.rs` (binary `contract-diff`). The CI job `contract` runs the
  script on every change, so the local gate does.
- Documentation guards. `tests/conformance/tests/documented_counts.rs`, `archive_readme.rs`,
  `derived_docs.rs` and `decisions_live.rs` hold the prose to the tree: tool and program
  counts, cited source paths, the specs' status blocks against the ledger, the archive README
  against the repository copy, and the figures that closed decisions against the portals. Two
  rules shape them. Normalise whitespace before matching prose, because a line wrap hid a
  wrong tool count from a literal match. Generate every spelling of a banned number, because a
  Rust underscore hid a superseded figure from a ban written with a comma.
- Protocol abuse over a real socket. `crates/tn-mcp-remote/tests/protocol_abuse.rs` sends the
  remote edge invalid JSON, a JSON-RPC batch, an unknown method, a disagreeing
  `MCP-Protocol-Version` header, an unsupported HTTP method, an oversize header block and a
  call before `initialize`. It asserts that each is a 4xx or a JSON-RPC error with no source
  path, Rust path, panic text or stack in the answer, and that a valid call still succeeds
  afterwards. Structural validation is delegated to rmcp, so these tests are the only
  observation of its answers. **Re-run them after every rmcp upgrade** and read a failure as a
  change in the SDK to be judged, not as a flaky test. The file header records the answers
  seen and the review of rmcp's request path.
- The remote edge over a real socket. `crates/tn-mcp-remote/tests/edge.rs` covers wrong,
  malformed, prefix and wrong-length tokens, concurrent clients, Host and Origin, rate limits
  and slow clients. `body_deadline.rs` covers a body that trickles. `drain.rs` covers shutdown
  with a request in flight (through `serve_until`, the seam that takes the shutdown trigger as
  a future) and the drain timeout. Weakening the token comparison to accept any non-empty
  bearer value fails ten of them. `oauth.rs` runs OAuth mode against a stand-in authorization
  server on loopback, with keys made for the run: every class of wrong token, the metadata
  document, scopes, key rotation and a failed refresh.
- Offline means offline. A unit test that names a portal host asks the policy object (the
  allowlist, the rate profile, the retry budget) and never opens a socket. One test called
  `download()` to check an allowlist and fetched from three portals on every `cargo test` from
  2026-08-17 until it was found, and it passed whether they answered or not. `live_gating.rs`
  cannot see a test that never claims to be live, so this is a rule and not a guard.

## What to test for each kind of server

Stateless CKAN servers: use fixture tests heavily and live tests sparingly.

Stateful or crawler servers: add refresh, stale-read, and failure-recovery tests.

Parser-heavy servers: add malformed input, oversized input, and poison-file tests.

Those tests missed the two inputs the 2026-11-27 audit found by hand: a 1.5 KB XLSX and a 1 MB
PDF that each aborted the process. Each took one crafted input, which is what a fuzzer
produces. So each parser of portal files and pages has a fuzz target in `fuzz/fuzz_targets/`:
XLSX, XLS, CSV, TSV, the delimited-text reader behind both, PDF, INS XML and the interior
ministry's HTML. CKAN's JSON, read by `serde_json`, has none. The targets are seeded with the
recorded portal files and the audit's reproductions.

`.github/workflows/fuzz.yml` runs each target for ten minutes a week under a 512 MB memory
limit. A finding is an abort, a timeout, memory past the limit, or a panic in this
repository's own code. A dependency's panic is not a finding, because the servers already
contain it. `fuzz/README.md` says how to run one locally.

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
- **A real assistant, before each release.** [Forty questions](../07-reference/ASSISTANT-QUESTIONS.md)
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

## CI policy

Default CI uses fixtures and mocks. Live portal tests are feature-gated or scheduled.
