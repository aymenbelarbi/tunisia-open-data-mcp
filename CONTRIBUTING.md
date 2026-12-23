# Contributing

This page is for anyone who changes the repository. It gives the rules a change follows, the
commands to run, and the gate a change passes before it merges: `./scripts/ci-local.sh` on
the exact commit.

## Contents

- [Before you write code](#before-you-write-code)
- [The evidence rule](#the-evidence-rule)
- [Hard rules](#hard-rules)
- [Adding or renaming a tool](#adding-or-renaming-a-tool)
- [Security review by change class](#security-review-by-change-class)
- [Failure modes we care about most](#failure-modes-we-care-about-most)
- [The gate](#the-gate)
- [Diagrams](#diagrams)
- [Proving a guard](#proving-a-guard)
- [Workflow](#workflow)
- [What the build enforces](#what-the-build-enforces)
- [Running a live suite](#running-a-live-suite)
- [Recording fixtures (opt-in)](#recording-fixtures-opt-in)
- [Commit size, as measured rather than as wished](#commit-size-as-measured-rather-than-as-wished)
- [Commits and PRs](#commits-and-prs)
- [Reporting portal drift](#reporting-portal-drift)

## Before you write code

1. Read the program-level docs in [`docs/01-program/`](docs/01-program/).
2. Read the spec for the portal you are touching in
   [`docs/02-server-specs/`](docs/02-server-specs/).
3. Read [`docs/07-reference/RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md).
   It records what each portal does, with evidence.

## The evidence rule

**An endpoint is described as verified only if a live probe backs it up in the reconnaissance
document.** If you cannot verify something, mark it UNKNOWN and say why. The rule exists
because the first generation of specs labelled five base URLs "Confirmed" or "Verified" that
live probing proved false (`CLAUDE.md`, Evidence rule).

A new source needs a reconnaissance entry that answers the template in section 7 of that
document, including the personal-data question, before any code.

When a portal drifts, update in this order:

1. `docs/07-reference/RECON-2026-08.md`: the evidence, with the command you ran
2. `docs/04-ops-reference/ENDPOINT-REFERENCE.md`: the derived summary
3. the affected per-MCP spec
4. the code, plus a regression test

## Hard rules

- No write operations to any portal, ever. A write is absent from the code, not disabled by
  configuration.
- Never disable TLS verification. No `danger_accept_invalid_certs`, no `-k`. CI greps for
  both and fails the build. `*.data.gov.tn` has a genuinely broken chain, and the fix is a
  pinned intermediate; the bypass is not an acceptable shortcut under deadline.
- Never invent endpoints, resource IDs or schema fields. What no evidence-backed spec lists
  does not go in the code.
- Treat every portal response as untrusted input, including metadata and downloaded files.
- Put a rule that applies to more than one portal, and is stable, in a shared crate under
  `crates/` rather than copying it. A portal quirk goes in a shared crate only when the spec
  proves it is permanent.
- A number in prose is a claim the suite checks. Tool and program counts must match the
  tree. A superseded figure goes into `SUPERSEDED_NUMBERS` as a number, so that every
  spelling of it is refused. The README's fenced sections are read by the release
  packaging. The rules and their reasons are in `tests/conformance/tests/documented_counts.rs`
  and `tests/conformance/tests/archive_readme.rs`.
- A figure in text a model reads (instructions, tool descriptions, result caveats) carries
  its date (`dated_figures.rs`) and is recomputed from the constant or fixture it came from
  (`quoted_figures.rs`). A new figure adds a row there, or goes.
- A change to a tool's arguments or output updates the tool reference, described below.
- A change that adds or alters a filter, sort, projection, range or paging argument also
  updates [the query-capability table](docs/01-program/QUERY-CAPABILITIES.md), which
  `tests/conformance/tests/query_capabilities.rs` compares with the same schemas.

The tool reference's
[conventions and per-tool tables](docs/04-ops-reference/TOOL-REFERENCE.md#conventions-and-exceptions)
state what `limit` counts, the order, the continuation and which output fields may be omitted.
For each tool they state which fields this product owns and which it passes through from the
portal (a new tool declares both), and what the tool does to the data between the portal and
the result, citing the code. `tests/conformance/tests/tool_contract_page.rs` checks that the
cited symbols exist. It fails when a tool in `tests/conformance/golden/tool-schemas/` has no
row or a row that disagrees, and it checks the per-server argument columns (names, required,
bounds, defaults) against the same schemas. The README holds no argument table, so a changed
argument is updated on the tool reference page only.

## Adding or renaming a tool

A tool is a public API (`docs/01-program/COMPATIBILITY.md`), and the surface is meant to stay
small ([ADR-0011](docs/05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
part 3). For a new tool, a rename, or a change to what an existing tool returns, answer the six
questions below in the pull request before you write the code. The two tables after them say
which files the change touches and how to word the tool.

1. Which layer owns it? One of four: a generic operation tool (any portal, any dataset), a
   per-source tool for a source that is not CKAN, a task tool bound to one portal, or the
   `search` and `fetch` adapter. A task tool is allowed only when a pinned or typed contract
   exists, measured coverage supports a useful answer, and the generic path cannot give the
   same result.
2. Which existing tool could this be? Name it. If an existing tool answers the question with
   one more argument, add the argument. If the new tool overlaps one, say what it returns that
   the other cannot, and which fields they share. The same applies the other way round: a
   change to `search` or `fetch` changes what a deep-research client sees, so it is made in
   step with the typed tool it mirrors. `tests/conformance/tests/search_fetch_consistency.rs`
   fails when the two stop returning the same facts, including the window the portal is asked
   for and the Arabic matching on the interior server.
3. Which verb? One of `search`, `find`, `get`, `list`, `read`, `describe`, `query`, `fetch`.
   A new verb needs a recorded reason.
4. Which golden files change? `golden/tool-schemas/<binary>.json` for every binary that serves
   the tool (the four single-portal ones included), `golden/tool-surface.txt` and
   `golden/single-portal-surface.txt` for names, `golden/instructions/` if the server's text
   changes, and `golden/recorded-answers/` if a family's answer changes. Read each golden
   diff; do not copy it blind.
5. Which contract fields does it share? The result envelope, the caveat tags, the `terms`
   block and the field classes. A new field is a minor change; a removed or retyped one is
   major.
6. Is it documented where it is described? That means the tool reference row, the
   query-capability row and the changelog entry. For a removal or retyping it also means the
   `Breaking` entry the CI job `contract` asks for.

### What a tool change touches

A new tool, a rename, or a changed description or schema touches each file below. The test
named beside a file fails when the file is missed. A golden test prints what it saw and how to
accept it; read the difference before you accept it.

| What changes | Where it is recorded | What fails when it is missed |
|---|---|---|
| The tool's name | `tests/conformance/golden/tool-surface.txt` | `the_tool_surface_matches_the_golden_record` in `tests/conformance/tests/protocol.rs` |
| Its name on a single-portal program | `tests/conformance/golden/single-portal-surface.txt` | `the_single_portal_surfaces_match_the_golden_record` in `tests/conformance/tests/single_portal.rs` |
| Its title, description and schemas | `tests/conformance/golden/tool-schemas/`, one file for every program that serves the tool | `the_tool_schemas_match_the_golden_record` in `tests/conformance/tests/protocol.rs` |
| The server's instructions, when they name the tool | `tests/conformance/golden/instructions/` | `the_server_instructions_match_the_golden_record` in `tests/conformance/tests/protocol.rs` |
| Its class, platform or domain | `tests/conformance/golden/tool-classes.txt` | `every_tool_has_one_class_and_no_class_names_a_tool_that_is_gone` in `tests/conformance/tests/tool_classes.rs` |
| Its entry in the sanitisation ledger | the ledger in `tests/conformance/tests/sanitisation.rs` | `every_published_tool_has_an_entry` in `tests/conformance/tests/sanitisation.rs` |
| Its row in the README | `README.md` | `every_tool_the_family_serves_appears_in_the_readme` in `tests/conformance/tests/documented_counts.rs` |
| Its rows in the tool reference | `docs/04-ops-reference/TOOL-REFERENCE.md` | `every_golden_tool_has_a_row_and_its_derived_columns_are_current` in `tests/conformance/tests/tool_contract_page.rs` |
| A tool count a document states | `README.md` and `docs/` | `every_document_that_states_a_tool_count_states_a_real_one` in `tests/conformance/tests/documented_counts.rs` |
| The size of the tool list | the budget in `tests/conformance/tests/protocol.rs` | `every_tool_list_fits_its_budget` in `tests/conformance/tests/protocol.rs`. A budget rises only with a dated entry in `docs/01-program/COMPATIBILITY.md`. |
| The changelog | `CHANGELOG.md`, under `## Unreleased` | `./scripts/check-contract-change.sh`, for a removed tool, a removed or retyped field and a newly required argument. An addition needs an entry too, and no test asks for it. |

A rename removes one name and adds another, so it is a breaking change. The old name stays,
marked deprecated, for at least one minor release, and is removed only in a major one. The
procedure is in `docs/01-program/COMPATIBILITY.md`, "Breaking-change procedure" and
"Deprecation convention".

### Rules for names, descriptions and arguments

The description is all a model has when it chooses between tools. A rule marked **test:**
fails the build when broken. A rule marked **convention** has no test, so the reviewer
checks it.

| Rule | Held by |
|---|---|
| A name is lowercase snake case, 3 to 64 characters. | **test:** `every_tool_name_is_lowercase_snake_case` in `tests/conformance/tests/protocol.rs` |
| A name is unique across the servers. `search` and `fetch` are shared on purpose. | **test:** `tool_names_are_unique_within_and_across_servers` in `tests/conformance/tests/protocol.rs` |
| A name starts with an allowed verb (question 3). | **test:** `every_tool_name_starts_with_an_allowed_verb` in `tests/conformance/tests/protocol.rs` |
| A description has at least 80 characters of its own, no doubled space and no space at either end. The sentence about source terms that the server appends does not count. | **test:** `every_tool_description_helps_a_model_choose` in `tests/conformance/tests/protocol.rs` |
| The first sentence of a description says what the tool returns. | **convention** |
| A description says when to prefer the tool over its nearest sibling, and names the sibling. | **convention** |
| A tool has a title and declares that it only reads. | **test:** `every_tool_is_annotated_read_only_and_titled` in `tests/conformance/tests/protocol.rs` |
| A tool declares an input schema and an output schema. | **test:** `every_tool_declares_both_schemas` in `tests/conformance/tests/protocol.rs` |
| An input schema refuses unknown arguments and uses standard keywords only. | **test:** `every_input_schema_is_closed_and_uses_only_standard_keywords` in `tests/conformance/tests/client_portability.rs` |
| A count argument states its default in the schema and its range in its description, and publishes no `minimum` or `maximum`: a value outside the range is brought into it. | **test:** `every_count_states_its_window_in_the_schema` in `tests/conformance/tests/client_portability.rs` |
| A year, a date, a coordinate or a filter value states the format it accepts. | **test:** `value_formats_are_stated_in_the_schema` in `tests/conformance/tests/client_portability.rs` |
| A figure measured on a portal carries the date it was measured. | **test:** `every_figure_a_server_states_says_when_it_was_measured` in `tests/conformance/tests/dated_figures.rs` |
| A description holds at most one such figure. | **convention** |
| No text a client sees names a Rust path. | **test:** `nothing_advertised_names_a_rust_path` in `tests/conformance/tests/protocol.rs` |
| An example appears only where a value's format is not obvious. | **convention** |

`tests/conformance/tests/contributor_guide.rs` holds this section in place. It checks the
heading, both tables and every test the tables name.

## Security review by change class

Four classes of change need a named check in the pull request
([ADR-0011](docs/05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
item 7). The pull-request template asks for each class, and a test keeps the template and
this table in step.

| The change | What the pull request shows |
|---|---|
| New or changed tool | The golden files are updated and each diff was read, the questions under [Adding or renaming a tool](#adding-or-renaming-a-tool) are answered, and the sanitisation tests pass: `cargo test -p tn-conformance --locked --test sanitisation --test sanitisation_behaviour --test sanitisation_behaviour_others` |
| New outbound host | The allowlist change is named, with the evidence for it |
| Remote edge change | The edge tests pass: `cargo test -p tn-mcp-remote --locked` |
| Parser change | The matching fuzz target is named, and it is run locally before the release ([`fuzz/README.md`](fuzz/README.md)) |

A change in none of these classes says so in the pull request. An external penetration test
is required before a hosted endpoint is offered to anyone but its operator, and not before.

## Failure modes we care about most

A server that returns nothing is easy to see. A server that returns confidently wrong data
is hard to see, and this domain invites it. Four rules follow:

- Never present a partial crawl as complete.
- Never report zero scraper results as success. They mean the markup changed.
- Never serve stale observation data as current.
- Report low-confidence header detection instead of smoothing it over. One upstream table
  consumed its header row as a column name.

## The gate

![With a clean work tree, run ./scripts/ci-local.sh on the exact commit. It runs every step of ci.yml, docs-check.yml and security-scan.yml. If a step fails, fix it and run the gate again on the new commit. When every step passes, the pull request records the summary of the run, and the change can merge.](docs/assets/diagrams/merge-gate.svg)

**`./scripts/ci-local.sh` is the gate.** A change merges only when it passes every step on
the exact commit that merges, and the pull request records the result: the summary lines the
script prints, and the output of `--bsd-tools` and `--windows` where those tools are
installed. GitHub Actions is not counted on; a green run there adds a signal and replaces
nothing. [`docs/06-runbooks/local-gate.md`](docs/06-runbooks/local-gate.md) lists what replaces
each workflow locally and what no local run covers.

## Diagrams

A diagram is an image. Its source is `docs/assets/diagrams/<name>.dot`, and
`./scripts/render-diagrams.sh` renders `<name>.svg` beside it. Commit both. Rendering needs
Graphviz with its pango plugin (`apt-get install graphviz`, `brew install graphviz`) and
Python 3 with three packages (`pip install fonttools brotli uharfbuzz`). Reading and checking
need neither.

- The diagrams look like the launch film: its dark ground, its two text inks, its one red, and
  its typefaces, Geist and Geist Mono. `scripts/render-diagrams.sh` and
  `scripts/diagram-finish.py` hold that style. A source says what a thing is (`kind=actor`,
  `kind=program`, `kind=portal`, `kind=step`, `kind=decision`, `kind=ok`, `kind=stop`,
  `kind=doc`, `kind=store`) and never sets a colour or a font. The script's header lists the
  vocabulary and shows a complete source.
- A kind is told by more than a shade, so a picture still reads in grey. A program carries a
  red dot, a portal a ring, a good end a check mark, a refusal a cross and a dashed border. A
  question is a diamond, a document a folded sheet, a store a cylinder. The path taken when a
  check fails is dashed, and what comes back is dotted. The red dot means one thing, a program
  of this project: use `kind=program` for nothing else.
- Text is drawn as outlines of the film's fonts in `docs/assets/launch/film/fonts/`, so an
  image needs no font from the reader and looks the same on every machine.
- Draw one flow, structure or choice per diagram, in about a dozen boxes: left to right for
  a sequence, top to bottom for a decision. Name a group in a few words.
- The renderer refuses a picture it cannot draw well: an image wider than 700 points, which
  is about what a GitHub page shows at full size, a label that does not fit its shape, and a
  character the fonts do not have. It moves an edge's label clear of lines and boxes itself.
- Keep figures out of the picture. A count or a date that changes stays in the text beside
  the image, where the count guards read it.
- Describe the picture. The source's `// alt:` line says what it shows, in sentences. Repeat
  it as the alt text where you embed the image, with Markdown image syntax and no `<img>`
  tag. `docs/04-ops-reference/USER-GUIDE.md` shows the form.
- Do not draw with Mermaid: a page that does fails the build.

`tests/conformance/tests/diagrams.rs` checks that every source has an image rendered from it
as it is now, every image is self-contained and described, every embedded image exists, no
image is an orphan, and each document listed in `CARRY_A_DIAGRAM` embeds one. Add a document
to that list when you draw its diagram. The tests cannot tell whether a picture is true or
whether it reads well: render it, look at it at the size a page shows it, and check each box
and arrow against the code or the page.

## Proving a guard

A guard is a test or a check script that fails when a rule is broken. A guard nobody has
seen fail proves nothing: it may match the wrong text, or no text at all.

When a change adds or alters a guard, show it failing once:

1. Break what it guards in the smallest way: rename the heading, delete the row, put the
   old value back.
2. Run the guard alone and keep the failing output.
3. Undo the break and run the guard again, so the tree you commit is the one that passes.
4. Paste both outputs in the pull request, under Evidence.

An example: `every_tool_description_helps_a_model_choose` in `protocol.rs` passed a two-word
description, because it counted a sentence the server appends to every description. Breaking
a description on purpose showed it (#192).

## Workflow

Run seven commands on every commit. The first six are the six commands
`.github/workflows/ci.yml` runs, spelled the same way and under the same `RUSTFLAGS`. The
seventh is the documentation check `docs-check.yml` runs:

```sh
export RUSTFLAGS="-D warnings"                     # ci.yml sets this for every job

cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-targets --no-fail-fast --locked
cargo test --workspace --doc --no-fail-fast --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
cargo +1.89 check --workspace --all-features --locked   # the MSRV, pinned in Cargo.toml

./scripts/check-docs.sh            # indexes, links, stubs, and the generated regions
```

To run them all with one command, read from the workflows themselves:

```sh
./scripts/ci-local.sh              # every run: step of ci.yml, docs-check.yml and security-scan.yml, each reported
./scripts/ci-local.sh --job test   # one job
./scripts/ci-local.sh --bsd-tools  # under macOS's awk and wc (needs `original-awk` on Linux)
./scripts/ci-local.sh --windows    # fail if the Windows compile cannot run here
```

`ci-local.sh` keeps no list of its own. It parses the three workflows and runs each step
under the workflow's `env:`, carrying on past a failure so one failure cannot hide the next.
It also runs the three *Safety guards* greps, which no command above does, and the security
scan: cargo-audit, cargo-deny, the SBOM, the pinned-intermediate revocation check and the
list of updates the MSRV holds back. A scanner that is not installed fails its step and
prints the install command; the step is never skipped. `ci_parity.rs` fails if the script
stops finding a step `ci.yml` runs.

The script cannot run the macOS and Windows test legs. `--bsd-tools` covers the two macOS
differences that have broken this repository: BWK awk, and the padding BSD `wc` adds.

The Windows tests cannot run here, but the Windows build can. When the
`x86_64-pc-windows-gnu` target and a MinGW C compiler are installed, the test job adds one
step: every target of the workspace compiled for Windows, under CI's `RUSTFLAGS`. Code gated
by platform compiles differently there. On 2026-12-08 a test module whose only test was
Linux-only left `use super::*` unused, and `-D warnings` turned that into a red Windows leg
on `main` after every local check had passed. Without the two tools the step is skipped and
the summary says so; `--windows` makes that a failure.

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt-get install gcc-mingw-w64-x86-64   # aws-lc-sys compiles C for the target
RUSTFLAGS="-D warnings" cargo check --target x86_64-pc-windows-gnu --workspace --all-targets
```

The full run needs disk. The test step links a debug binary for every test target (about two
hundred of them), and a change to a crate everything depends on, such as `tn-http`, relinks
them all. On 2026-12-08 `target/` reached 53 GB in a day and the run failed with "No space
left on device" and a linker bus error, which read like a test failure and were not. Two
things keep it in bounds. `CARGO_INCREMENTAL=0 ./scripts/ci-local.sh` drops the incremental
cache (about 12 GB here, and no help to a full run). Deleting the superseded test executables
in `target/debug/deps` (every one but the newest of each name), or running `cargo clean`,
frees the rest.

The commands match CI exactly, down to `RUSTFLAGS` and `--all-targets`. CI compiles the test
targets without `--all-features`, so a field read only behind a feature gate is dead code
there and an error under `-D warnings`; a looser local command compiles the same tree and
says nothing. Twelve commits went out on 2026-09-03 reported green on a looser list, and CI
failed on all three platforms from the first of them.
`tests/conformance/tests/ci_parity.rs` fails if an invocation in `ci.yml` stops appearing
here.

`check-docs.sh` runs `./scripts/regenerate-inventories.sh --check` itself, so the list does
not name it separately. Run it directly when you want the generator's own message about which
region drifted.

Run the commands after every edit, prose included. Two of them read the documentation tree,
one runs the examples inside doc comments, and one denies rustdoc warnings, so a changelog
entry has failed this suite more than once. Print each step's verdict rather than chaining
the commands behind `&&`: a silent chain hid a clippy failure here once.

This is a pre-flight and does not replace CI. Read the workflow result afterwards. The
guards this project relies on live in `cargo test` as well as in workflow YAML, so a commit
is checked whether or not a runner is allocated, which has not been a hypothetical here
(#49).

Live portal tests are feature-gated and `#[ignore]`d. Run them deliberately, never by
default: the portals are government websites, and several are flaky enough to produce false
failures. A unit test that names a portal host asks the policy object (the allowlist, the
rate profile, the retry budget) and never opens a socket.

After pushing, read the workflow result for the commit you just pushed, following
[`docs/06-runbooks/after-pushing.md`](docs/06-runbooks/after-pushing.md). That runbook was
written on 2026-09-03 and not followed on 2026-09-03; the two weeks of red that followed are
the reason the list above is derived from `ci.yml` rather than from memory.

## What the build enforces

| | |
|---|---|
| Toolchain | Pinned to 1.94 in `rust-toolchain.toml`; workspace MSRV **1.89**, checked with `cargo +1.89` |
| Edition | 2024, resolver 3 |
| Lints | `unsafe_code = "forbid"`; `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` denied in production code |
| Panics | Those lints deny panics in this code, but a dependency can still panic on a hostile file. A tool call that panics is caught at dispatch and answered as an internal error, never left unanswered |
| Output safety | `tests/conformance/tests/sanitisation_behaviour.rs` and `tests/conformance/tests/sanitisation_behaviour_others.rs` serve every server a poisoned upstream from loopback and check every byte of every tool's answer; a new tool is covered without being named |
| Time | Parsers run on the blocking pool, two at a time: a parse waits at most 30 s for a slot, then runs at most 30 s before it is abandoned. A call the client cancels is stopped, and any call is stopped after 10 minutes, which can cut short an INS request still retrying |
| Protocol | MCP revision **2026-07-28** via `rmcp` 3.12; clients on `2024-11-05` to `2025-11-25` initialize, `2026-07-28` clients use `server/discover`. `tests/conformance/tests/client_simulation.rs` connects a client at every revision the SDK knows to every server, and fails if the SDK learns one it does not test; `tests/conformance/tests/remote_lifecycle.rs` does the same for both lifecycles over real HTTP. `tools/list` and `server/discover` are cacheable by anyone for five minutes; tool errors are text, never `structuredContent` |
| Layout | 11 library crates in `crates/`, 8 binaries in `servers/`, conformance suite in `tests/conformance/` |
| README length | `README.md` has a working limit of 500 lines. `the_readme_keeps_headroom_under_its_length_limit` in `documented_tree.rs` fails at 490, so a change moves detail only an operator or a contributor needs into a linked document, and never deletes a fact to fit |

## Running a live suite

Live portal tests open real sockets to ministry websites, so two switches guard them: the
`live-tests` feature and `#[ignore]`. Ask for both. The feature alone would not survive
`cargo test --all-features`.

```sh
# One suite:
cargo test -p tn-ckan-server --features live-tests --test culture_live -- --ignored --nocapture

# The search/fetch round trip, across every server type:
cargo test -p tn-conformance --features live-tests --test deep_research_live -- --ignored --nocapture
```

Keep `--nocapture`: these suites skip when a portal is down, and they print the reason
instead of failing. **A skipped run is not evidence the tools work.**

A test skips only when the portal did not answer: a connection failure, a timeout, or
retries exhausted on the connection. Its skip line keeps the client's own wording,
`transport failure contacting <host> after N attempt(s)`, because the weekly drift run
counts that wording (`scripts/drift-unreachable.sh`) to record which host was dark. The
INS suite also skips when `GetStructure` answers `IncorrectRequest`, and names the host
without that wording because the portal did answer. Any other error is an answer and
fails the test: a certificate that verifies without the pin, a refusal for another reason,
an HTTP 200 for a missing dataset. The rule is a small function in each suite's
`tests/support/` folder, held to real error values by an ordinary test
(`unpinned_verdict.rs` in `tn-http`, `no_answer_rule.rs` in `tn-ckan-client` and
`tn-ins-client`).

Two suites are worth running on purpose. `resource_map_live` checks the pinned column names
against the live culture portal and names the file to edit when one drifts; run it when a
culture tool starts returning nothing. `deep_research_live` shows that an id `search` hands
out is one `fetch` takes back, which no offline test can.

## Recording fixtures (opt-in)

Some fixtures are recordings of a portal's real answer. Recording contacts the portal, so
it is deliberate, rate limited by the same client the servers use, and switched like a live
suite (`live-tests` and `#[ignore]`). The INS recorder writes to a scratch directory under
the system temporary directory and leaves `fixtures/ins` unchanged. It replaces the
committed fixtures only when `TN_RECORD_OVERWRITE_FIXTURES=1` is set:

```sh
cargo test -p tn-ins-client --features live-tests --test record_fixtures -- --ignored --nocapture
TN_RECORD_OVERWRITE_FIXTURES=1 cargo test -p tn-ins-client --features live-tests \
    --test record_fixtures -- --ignored --nocapture
```

`tn-ins-mcp` also ships a copy of the recorded catalogue, which it answers from when INS
refuses ([ADR-0017](docs/05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).
After recording a new `fixtures/ins/get_structure.xml`, copy it over
`crates/tn-ins-client/recorded/get_structure.xml`, and set the two date constants,
`RECORDED_ON` and `RECORDED_AT_UNIX`, in `crates/tn-ins-client/src/recorded.rs`. The
suggestion text in the same file also names the date.
`crates/tn-ins-client/tests/recorded_catalogue.rs` fails until the two files are the same.

The CKAN portals have no recorder. A recording is one `curl` of `status_show` or a
`package_search` with `rows=1`, with the body kept unchanged and dated in the fixture's
provenance note (`fixtures/offline/README.md`, `fixtures/ins/README.md`). A fixture written
by hand says so in its name (`_handbuilt`) and in that note, because a hand-built fixture
records what its author believed the portal sends.

## Commit size, as measured rather than as wished

A change passes review when it is correct, tested and documented, not when it compiles.

The rule is one coherent unit per commit, whose message states every distinct thing the
commit contains. The unit bounds the size, not a line count. The defect to avoid is a message
that describes one change while the diff makes five; that happened on 2026-08-03 and was
corrected by amending the message.

A measurement across roughly 45 commits on 2026-08-04 shows why no line count is set: the
median is about 1,100 changed lines over ten files, nine commits exceed 1,500, and the
largest non-fixture one is 2,284 lines across 22 files. Each of those commits is coherent,
with one crate or one feature, never a grab-bag. A 2,000-line diff is still not one a
reviewer reads carefully, so do not call it small.

Where a commit must be large (a new crate, a recorded fixture, a survey), keep a fixture and
the code that reads it together, because a fixture without its reader cannot be reviewed for
correctness.

## Commits and PRs

- Explain why, and what. The reasoning behind a workaround is the part that decays.
- Reference the issue number: `Refs #75`, or `Fixes #75` to close it. A commit that serves
  no issue says `[no-issue]` and why, on the same line. CI's `Commit references` job runs
  `./scripts/check-commit-refs.sh` over the pushed range and fails on a commit that does
  neither. Run the script with no arguments before pushing to check what you have not pushed.
- Update `CHANGELOG.md` for anything user-visible: one line under `## Unreleased`, below the
  heading of its kind (`### Security`, `### Added`, `### Changed`, `### Fixed`, `### Removed`
  or `### Documentation`). The line says what changed for the user and names the issue. The
  account of how it was done belongs in the issue and in the documents.
- Tool name and schema changes are API changes and need a migration note. A removed tool, a
  removed or retyped argument or output field, an argument that became required and a tool
  newly marked deprecated each need a `### Breaking` or `### Deprecated` entry in
  `CHANGELOG.md`. The entry names the binary and the item in backticks and says what
  replaces it. `./scripts/check-contract-change.sh` (the CI job `contract`) compares the
  golden contract record with the last release and fails without the entry. The marker text,
  the minimum period and the entry format are in
  [COMPATIBILITY.md § Deprecation convention](docs/01-program/COMPATIBILITY.md#deprecation-convention).

## Reporting portal drift

Open an issue with the portal-drift template. Include the exact command, the response you
got, and what you expected. Drift is routine: five of nine endpoints had already moved before
the first line of code was written.
