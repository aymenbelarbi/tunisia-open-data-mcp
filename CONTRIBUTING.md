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
- [The website](#the-website)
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
document, including the personal-data question, before any code. Geographic sources are
recorded in [`GEO-RECON-2027-01.md`](docs/07-reference/GEO-RECON-2027-01.md).

**Read the robots file first.** Before the first request to a new host, for a probe or for a
download, read `/robots.txt` and record the time, the status and the lines that apply to the
paths you need. If a line for every program (`User-agent: *`) closes a path, do not ask for it;
if a delay is stated, keep it. A source behind an account, a payment or a robot check does not
go into the repository. [ADR-0037](docs/05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)
has the rule and its named exceptions.

When a portal drifts, update in this order:

1. `docs/07-reference/RECON-2026-08.md`: the evidence, with the command you ran
2. `docs/04-ops-reference/ENDPOINT-REFERENCE.md`: the derived summary
3. the affected per-MCP spec
4. the code, plus a regression test

## Hard rules

| Rule | Why, or what holds it |
|---|---|
| No write operations to any portal, ever | a write is absent from the code, not disabled by configuration |
| Never disable TLS verification: no `danger_accept_invalid_certs`, no `-k` | CI greps for both and fails the build. `*.data.gov.tn` has a genuinely broken chain, and the fix is a pinned intermediate |
| Never invent endpoints, resource IDs or schema fields | what no evidence-backed spec lists does not go in the code |
| Treat every portal response as untrusted input | metadata and downloaded files included |
| Put a stable rule for more than one portal in a shared crate under `crates/` | a portal quirk goes there only when the spec proves it is permanent |
| A number in prose is a claim the suite checks | tool and program counts match the tree. A superseded figure goes into `SUPERSEDED_NUMBERS`, so that every spelling of it is refused (`tests/conformance/tests/documented_counts.rs`). The release packaging reads the README's fenced sections (`tests/conformance/tests/archive_readme.rs`) |
| A figure in text a model reads (instructions, tool descriptions, result caveats) carries its date | `dated_figures.rs`. `quoted_figures.rs` recomputes it from the constant or fixture it came from: a new figure adds a row there, or goes |
| A change to a tool's arguments or output updates the [tool reference](docs/04-ops-reference/TOOL-REFERENCE.md#conventions-and-exceptions) | `tests/conformance/tests/tool_contract_page.rs`: it fails when a tool has no row or a row that disagrees with `tests/conformance/golden/tool-schemas/`, and when a cited symbol does not exist |
| A change to a filter, sort, projection, range or paging argument also updates [the query-capability table](docs/01-program/QUERY-CAPABILITIES.md) | `tests/conformance/tests/query_capabilities.rs` |

The tool reference says what `limit` counts, the order, the continuation, which output fields may be omitted, which
fields this product owns and which it passes through, and what a tool does to the data between the portal and the
result. A new tool declares all of it. The README holds no argument table.

## Adding or renaming a tool

![A decision tree for a new tool. If an existing tool answers the question with one more argument, add the argument. If not, and the generic path gives the same result, no tool is needed. If it does not, a task tool needs a pinned or typed contract and measured coverage that supports a useful answer. Without them the evidence comes first. With them the tool is written, with its golden files, its rows in the references and its changelog entry.](docs/assets/diagrams/add-a-tool.svg)

A tool is a public API (`docs/01-program/COMPATIBILITY.md`), and the surface is meant to stay small ([ADR-0011](docs/05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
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
| Whether it asks a publisher (`openWorldHint`) | `tests/conformance/golden/open-world.txt` | `each_tool_says_truthfully_whether_it_reads_a_publisher` in `tests/conformance/tests/protocol.rs` |
| The most requests one call makes | `tests/conformance/golden/request-ceilings.txt` | the `request_ceilings.rs` of the server's crate |
| When to choose a `find_*` tool | its description | `the_search_tools_say_which_to_pick_and_each_find_tool_says_when` in `tests/conformance/tests/protocol.rs` |
| Its entry in the sanitisation ledger | the ledger in `tests/conformance/tests/sanitisation.rs` | `every_published_tool_has_an_entry` in `tests/conformance/tests/sanitisation.rs` |
| Its row in the README | `README.md` | `every_tool_the_family_serves_appears_in_the_readme` in `tests/conformance/tests/documented_counts.rs` |
| Its rows in the tool reference | `docs/04-ops-reference/TOOL-REFERENCE.md` | `every_golden_tool_has_a_row_and_its_derived_columns_are_current` in `tests/conformance/tests/tool_contract_page.rs` |
| A tool count a document states | `README.md` and `docs/` | `every_document_that_states_a_tool_count_states_a_real_one` in `tests/conformance/tests/documented_counts.rs` |
| The size of the tool list | the budget in `tests/conformance/tests/protocol.rs` | `every_tool_list_fits_its_budget` in `tests/conformance/tests/protocol.rs`. A budget rises only with a dated entry in `docs/01-program/COMPATIBILITY.md`. |
| The changelog | `CHANGELOG.md`, under `## Unreleased` | `./scripts/check-contract-change.sh`, for a removed tool, a removed or retyped field and a newly required argument. An addition needs an entry too, and no test asks for it. |

Two of these rules depend on the program:

- **`openWorldHint`** is `true` when a call may ask a publisher, even if most calls do not. It is `false` only for a
  tool that answers from tables inside the program.
- **A `find_*` tool** says when to prefer it to `search_tunisian_open_data`, on a program that has that search. On any
  other program its description has a sentence that begins with "Not", says what the tool is not for, and names the tool
  that is.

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

A server that returns nothing is easy to see. One that returns confidently wrong data is not.

| Never | Because |
|---|---|
| present a partial crawl as complete | the missing part looks like an absence of data |
| report zero scraper results as success | they mean the markup changed |
| serve stale observation data as current | its date is part of the figure |
| smooth over a low-confidence header | one upstream table consumed its header row as a column name |

## The gate

![With a clean work tree, run ./scripts/ci-local.sh on the exact commit. It runs every step of ci.yml, docs-check.yml and security-scan.yml. If a step fails, fix it and run the gate again on the new commit. When every step passes, the pull request records the summary of the run, and the change can merge.](docs/assets/diagrams/merge-gate.svg)

**`./scripts/ci-local.sh` is the gate.** A change merges only when it passes every step on
the exact commit that merges, and the pull request records the result: the summary lines the
script prints, and the output of `--bsd-tools` and `--windows` where those tools are
installed. GitHub Actions is not counted on; a green run there adds a signal and replaces
nothing. [`docs/06-runbooks/local-gate.md`](docs/06-runbooks/local-gate.md) lists what replaces
each workflow locally and what no local run covers.

## Diagrams

![The shapes used in the diagrams of this repository. A person or client is a rounded box. A program of this project carries a red dot. A portal or another system carries a ring. A step is a plain box. A question is a diamond. A document is a folded sheet and a store is a cylinder. A good end has a check mark, and a refusal a cross and a dashed border. A solid arrow is the normal path, a dashed arrow the path after a failed check and a dotted arrow what comes back.](docs/assets/diagrams/diagram-legend.svg)

A diagram is an image. Its source is `docs/assets/diagrams/<name>.dot`, and `./scripts/render-diagrams.sh` renders
`<name>.svg` beside it. Commit both. Rendering needs Graphviz with its pango plugin (`apt-get install graphviz`,
`brew install graphviz`) and Python 3 with three packages (`pip install fonttools brotli uharfbuzz`). Reading and
checking need neither.

| Rule | How |
|---|---|
| Choose the type by the reader's question | the table below |
| Say what a thing is, never its colour or font | `kind=actor`, `kind=program`, `kind=portal`, `kind=step`, `kind=decision`, `kind=ok`, `kind=stop`, `kind=doc`, `kind=store`. The header of `scripts/render-diagrams.sh` lists the vocabulary and shows a complete source |
| Keep the style of the launch film | its dark ground, its two text inks, its one red, and Geist and Geist Mono: `scripts/render-diagrams.sh` and `scripts/diagram-finish.py` hold it. The red dot means one thing, a program of this project |
| Draw one flow, structure or choice | about a dozen boxes, left to right for a sequence, top to bottom for a decision |
| Keep figures out of the picture | a count or a date that changes stays in the text, where the count guards read it |
| Describe the picture | the source's `// alt:` line, in sentences, and the same text where you embed the image, with Markdown image syntax and no `<img>` tag |
| Stay within 700 points | the renderer refuses a wider image, a label that does not fit and a character the fonts do not have |
| No Mermaid | a page that uses it fails the build |

| The reader asks | Draw |
|---|---|
| Who talks to whom, in what order? | a sequence diagram |
| What can it be, and what changes it? | a state machine |
| What happens next, and when? | an activity diagram or a decision tree |
| Who does which step? | swimlanes |
| What does a record hold? | a class diagram, or an entity-relationship diagram |
| What runs where, and what may it reach? | a deployment or network diagram |
| What depends on what? | a package diagram |
| When did it happen? | a timeline |

`tests/conformance/tests/diagrams.rs` checks that every source has an image rendered from it as it is now, that every
image is self-contained and described, that every embedded image exists, that no image is an orphan, and that each
document listed in `CARRY_A_DIAGRAM` embeds one. Add a document to that list when you draw its diagram. No test can tell
whether a picture is true or reads well: look at it at the size a page shows it, and check each box and arrow against
the code or the page.

## The website

GitHub Pages serves `docs/site/` from `main`, so a page is public as soon as its commit is merged. The files in
`docs/site/pages/` are written by a script and never edited:

```sh
python3 docs/site/source/build.py            # writes every page; needs Python 3.11 or later and nothing else
python3 docs/site/source/build.py --check    # fails when a page is not what the sources give
```

| To change | Edit in `docs/site/source/` |
|---|---|
| A source: its name, what it holds, whether it answers from abroad | `sources.toml`. One entry is one line of the sources page, and the home page counts it. Terms, credit and address of a source of `tn-geo-mcp` come from the program's own catalogue |
| The words of a page, in English, French and Arabic | `content.py`. A text missing in a language stops the build |
| A recorded answer about a place | `places.json`. Each value points into the answer that it quotes |

Rebuild in the same commit when you add a source or a tool, or change the version: the pages take their counts and dates
from the tree. `tests/conformance/tests/website.rs` fails when a committed page is not what the script writes, when a source
is missing or listed twice, or when an address belongs to no program. A test of `tn-geo-mcp` compares the quoted answers
with what the program answers. No test reads French or Arabic: say in the pull request who did
([OA-60](docs/01-program/OWNER-ACTIONS.md#oa-60-have-the-french-and-the-arabic-of-the-website-read)).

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

| Subject | What to know |
|---|---|
| Its list | none of its own: it parses the three workflows, runs each step under the workflow's `env:` and carries on past a failure. It also runs the three *Safety guards* greps and the security scan: cargo-audit, cargo-deny, the SBOM, the pinned-intermediate revocation check and the updates the MSRV holds back. `ci_parity.rs` fails if it stops finding a step `ci.yml` runs |
| A missing scanner | fails its step and prints the install command; the step is never skipped. For `cargo-deny` that is `cargo install cargo-deny --version 0.21.0 --locked`, the newest that builds on the pinned toolchain |
| macOS | its tests cannot run here. `--bsd-tools` covers two of the differences that have broken this repository: BWK awk, and the padding BSD `wc` adds. The rest, and those of Windows, are in [Differences between the platforms](docs/06-runbooks/local-gate.md#differences-between-the-platforms) |
| Windows | its tests cannot run here, its build can: with the `x86_64-pc-windows-gnu` target and a MinGW C compiler the test job compiles every target of the workspace for Windows. Without them the step is skipped and the summary says so; `--windows` makes that a failure |
| The same flags as CI | `RUSTFLAGS` and `--all-targets` included: a field read only behind a feature gate is dead code in CI and an error under `-D warnings`. `tests/conformance/tests/ci_parity.rs` fails if an invocation in `ci.yml` stops appearing here |
| Disk | the test step links a debug program for every test target, about two hundred, and a change to `tn-http` relinks them all: `target/` reached 53 GB in a day. `CARGO_INCREMENTAL=0 ./scripts/ci-local.sh` saves about 12 GB, and `cargo clean` frees the rest. A linker bus error means a full disk |
| The documents | run the commands after every edit, prose included: two of them read the documentation, one runs the examples in doc comments and one denies rustdoc warnings. `check-docs.sh` runs `./scripts/regenerate-inventories.sh --check` itself |
| Chaining | print each step's verdict. A silent `&&` chain hides a failure |
| Live portal tests | never by default: they are feature-gated and `#[ignore]`d, and several portals are flaky. A unit test that names a portal host asks the policy object (the allowlist, the rate profile, the retry budget) and never opens a socket |
| After pushing | [`docs/06-runbooks/after-pushing.md`](docs/06-runbooks/after-pushing.md) |

The Windows build needs:

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt-get install gcc-mingw-w64-x86-64   # aws-lc-sys compiles C for the target
RUSTFLAGS="-D warnings" cargo check --target x86_64-pc-windows-gnu --workspace --all-targets
```

## What the build enforces

| | |
|---|---|
| Toolchain | Pinned to 1.94 in `rust-toolchain.toml`; workspace MSRV **1.89**, checked with `cargo +1.89` |
| Edition | 2024, resolver 3 |
| Lints | `unsafe_code = "forbid"`; `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` denied in production code |
| Panics | Those lints deny panics in this code, but a dependency can still panic on a hostile file. A tool call that panics is caught at dispatch and answered as an internal error, never left unanswered |
| Output safety | `tests/conformance/tests/sanitisation_behaviour.rs` and `tests/conformance/tests/sanitisation_behaviour_others.rs` serve every server a poisoned upstream from loopback and check every byte of every tool's answer; a new tool is covered without being named |
| Time | Parsers run on the blocking pool, two at a time: a parse waits at most 30 s for a slot, then runs at most 30 s before it is abandoned. A call the client cancels is stopped, and any call is stopped after 10 minutes, which can cut short an INS request still retrying |
| Protocol | MCP revision **2026-07-28** via `rmcp` 3.16; clients on `2024-11-05` to `2025-11-25` initialize, `2026-07-28` clients use `server/discover`. `tests/conformance/tests/client_simulation.rs` connects a client at every revision the SDK knows to every server, and fails if the SDK learns one it does not test; `tests/conformance/tests/remote_lifecycle.rs` does the same for both lifecycles over real HTTP. `tools/list` and `server/discover` are cacheable by anyone for five minutes; tool errors are text, never `structuredContent` |
| Layout | 16 library crates in `crates/`, 10 binaries in `servers/`, conformance suite in `tests/conformance/` |
| README length | `README.md` has a working limit of 500 lines. `the_readme_keeps_headroom_under_its_length_limit` in `documented_tree.rs` fails at 490, so a change moves detail only an operator or a contributor needs into a linked document, and never deletes a fact to fit |

## Running a live suite

Live portal tests open real sockets to ministry websites, so two switches guard them: the `live-tests` feature and
`#[ignore]`. Ask for both.

```sh
# One suite:
cargo test -p tn-ckan-server --features live-tests --test culture_live -- --ignored --nocapture

# The search/fetch round trip, across every server type:
cargo test -p tn-conformance --features live-tests --test deep_research_live -- --ignored --nocapture
```

Keep `--nocapture`: a suite prints why it skipped instead of failing. **A skipped run is not evidence the tools work.**

| The portal | The test | Why |
|---|---|---|
| Did not answer: a connection failure, a timeout, retries exhausted | skips, with `transport failure contacting <host> after N attempt(s)` | `scripts/drift-unreachable.sh` counts that wording to record which host was dark |
| INS answers `GetStructure` with `IncorrectRequest` | skips and names the host, without that wording | the portal did answer |
| Gave any other error: a certificate that verifies without the pin, another refusal, HTTP 200 for a missing dataset | fails | it is an answer |

The rule is a small function in each suite's `tests/support/` folder, held to real error values by an ordinary test
(`unpinned_verdict.rs` in `tn-http`, `no_answer_rule.rs` in `tn-ckan-client` and `tn-ins-client`).

| Worth running on purpose | It shows |
|---|---|
| `resource_map_live` | the pinned column names against the live culture portal, and the file to edit when one drifts. Run it when a culture tool starts returning nothing |
| `deep_research_live` | an id that `search` hands out is one `fetch` takes back, which no offline test can show |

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

The rule is one coherent unit per commit, whose message states every distinct thing the commit contains. The unit
bounds the size, not a line count. The defect to avoid is a message that describes one change while the diff makes five.

| Measured over about 45 commits on 2026-08-04 | |
|---|---|
| Median | about 1,100 changed lines over ten files |
| More than 1,500 lines | nine commits |
| The largest without a fixture | 2,284 lines across 22 files |

Each of them is coherent, with one crate or one feature. A 2,000-line diff is still not one a reviewer reads carefully.
Where a commit must be large (a new crate, a recorded fixture, a survey), keep a fixture and the code that reads it
together. A change passes review when it is correct, tested and documented, not when it compiles.

## Commits and PRs

- Explain why, and what. The reasoning behind a workaround is the part that decays.
- Reference the issue number: `Refs #75`, or `Fixes #75` to close it. A commit that serves
  no issue says `[no-issue]` and why, on the same line. CI's `Commit references` job runs
  `./scripts/check-commit-refs.sh` over the pushed range and fails on a commit that does
  neither. Run with no arguments, as the local gate does, the script checks every commit that
  your branch has and `origin/main` has not. Run it before you push: a pushed commit cannot be
  reworded without a force-push.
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
