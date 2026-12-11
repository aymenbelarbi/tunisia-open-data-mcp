# Architecture audit — working status and resume guide

This directory is the working state of the audit tracked in issue #94. It is **temporary**:
it exists so that an interrupted session can resume without losing anything, and it is
removed before the pull request is marked ready. The finished documents go to
`docs/05-architecture/audit-2026-12/` and `docs/05-architecture/decisions/`.

Read this file first when you come back.

## What was asked (2026-12-11)

Three things, on the whole repository:

1. A **tech-debt** assessment (prioritised list, effort, business justification, phased plan).
2. A **code review** of everything (security, performance, correctness, maintainability).
3. A **complete architecture audit** following the brief in `BRIEF.md.txt` in this directory:
   252 canonical questions (`Q001` to `Q252`, machine-readable in `questions.json`), current-state
   and target architecture, risk register, quality assessment, ADRs, GitHub issues and
   milestones, and a final report.

A later instruction added: keep everything on record so a session limit loses nothing.

## Fixed facts

| Fact | Value |
|---|---|
| Repository | `aymenbelarbi/tn-gov-data-mcp` (private, default branch `main`) |
| Audit commit | `ce34489844a60e6f81ae974727da98f8d1a5994b` |
| Working branch | `claude/focused-ramanujan-clqlul` |
| Tracking issue | #94 |
| Draft pull request | #95 |
| Scratchpad (live working copy) | `/tmp/claude-0/s/915362962993/scratchpad/audit/` |
| This copy | `audit-work/` on the working branch, written by `tools/checkpoint.sh` |

## How to resume

1. If the scratchpad directory above is empty or missing, run `audit-work/tools/restore.sh`
   from the repository root. It copies this directory back to the scratchpad, renames the
   `*.md.txt` working notes back to `*.md`, and re-fetches the existing GitHub issues.
2. Run `python3 <scratchpad>/tools/status.py` to see what is done. Progress is **derived from
   the output files**, never hand-maintained: an item is done when its file exists and its
   validator passes.
3. If `target/` is missing, rebuild once before any agent needs cargo:
   `CARGO_INCREMENTAL=0 cargo test --workspace --all-targets --no-run --locked`.
4. Relaunch the workflow for the first stage that is not complete (table below), passing only
   the items that are still pending. Every agent prompt tells the agent to continue from a
   partial output file instead of starting over.
5. After each stage, run `tools/checkpoint.sh "<what changed>"` and tick the stage in #94.

## Stages, workflows and outputs

| Stage | Workflow script (in `workflows/`) | Output | Validator |
|---|---|---|---|
| Unit analysis: map + code review + tech debt, one analyst per unit, then an adversarial verifier | `w1-units.js`, args `{ "units": [...] }` taken from `workflows/units.json` (add `"skipAnalysis": true` to a unit whose map and review are done but whose verification is not) | `maps/Unn.md`, `review/Unn.json`, `review/Unn.verified.json` | `tools/validate_review.py`, `tools/validate_verified.py` |
| External evidence | `w1-research.js`, optional args `{ "only": ["R1"] }` | `research/R1-mcp-protocol.md`, `R2-tunisian-law.md`, `R3-source-licences.md`, `R4-tunisia-reference-data.md` | completion marker in the file |
| Cross-cutting sweeps (run after the unit maps exist): X1 security, X2 concurrency and performance, X3 data correctness, X4 architecture debt, X5 dependency debt | `w1-sweeps.js`, optional args `{ "only": ["X1"], "skipSweep": ["X1"] }` | `review/Xn.json`, `review/Xn.verified.json` | same as unit review |
| Answers to the 252 questions, in 23 chunks, then verification | not written yet — design below | `answers/*.json` | `tools/validate_answers.py` |
| Consolidation: code-review report, tech-debt register | scripts not written yet | `synth/` | |
| Synthesis: current state, target, risks, quality, ADRs, issue plan | not written yet | `synth/` | |
| GitHub backlog and milestones | done by the orchestrator with `gh api`, each response checked | `gh/` | |
| Render documents, validate, pull request | renderer not written yet | `docs/05-architecture/audit-2026-12/` | repo doc guards and the test suite |

### The 13 review units

Defined in `workflows/units.json`: U01 CKAN server core, U02 CKAN data access, U03 CKAN
domain tools, U04 CKAN client and cache, U05 HTTP client, U06 tabular and PDF ingestion,
U07 HTML crawl servers, U08 INS client and server, U09 MCP common layer, U10 security
primitives, observability and the remote edge, U11 conformance suite, U12 build, CI and
release, U13 documentation set.

### Planned split of the 252 questions into answer chunks

| Category | Chunks |
|---|---|
| 1 Product boundary | Q001–Q008 |
| 2 Capability and MCP surface | Q009–Q020 |
| 3 Source integration | Q021–Q032 |
| 4 Canonical model | Q033–Q043; Q239–Q246 with Q251 |
| 5 Quality, provenance, rights | Q044–Q052; Q053–Q059 with Q247, Q249, Q250 |
| 6 Query model | Q060–Q073 |
| 7 Workflow and failure semantics | Q074–Q086 |
| 8 Protocol and developer experience | Q087–Q095 |
| 9 Evolution and extensibility | Q096–Q102 |
| 10 Commercial access | Q103–Q111 |
| 11 Security | Q112–Q122; Q123–Q133; Q134–Q146; Q147–Q153 with Q248; Q154–Q162; Q163–Q174 |
| 12 Performance | Q175–Q186; Q187–Q198; Q199–Q211; Q212–Q224; Q225–Q238 with Q252 |

Each answer record carries the four independent statuses the brief requires (decision,
implementation, evidence, investigation class), evidence items whose paths and line ranges
the validator checks against the tree, an assessment, a proposed target, an owner role, a
validation method, and the gaps that become GitHub issues.

## Decisions taken by the orchestrator so far (all reversible)

| Decision | Why |
|---|---|
| Final documents go under `docs/05-architecture/audit-2026-12/`, ADRs under `docs/05-architecture/decisions/` | `Claude.md` fixes the numbered doc tree and says it wins over any other layout; `05-architecture/` is the layer for repo-wide technical decisions. The brief says to follow the existing structure where one exists. |
| Every new document is added to `docs/00-index/DOCS-INDEX.md` | `scripts/check-docs.sh` fails on an unindexed document. |
| The audit documents will carry the `historical-count` marker with a reason | They are a dated record of counts measured on the audit date, like `docs/07-reference/AUDIT-2026-11-27.md`. |
| Category documents and the CSV register are rendered from the same JSON records | So the documents, the register and the status counts cannot disagree. |
| GitHub milestones will be created as real milestone objects | The repository has none; it has used epic issues and `milestone:Mn` labels. The brief asks for milestones. Existing epics (#76 to #83) are linked, not replaced. |
| Existing labels are reused (`type:*`, `area:*`, `priority:P0` to `P3`, `portal:*`); no new label taxonomy | Brief: use repository conventions. |
| GitHub issues are created, not only drafted | The brief requires it when access exists, and the user asked for the audit "as per the attachment". Admin permission was verified. |
| Working notes are committed as `*.md.txt` | The repository's guards read every `*.md` in the tree; working notes are not published prose. |

## Constraints learned

- Only `gh api` (REST) works here; `gh issue` and `gh pr` are refused.
- GitHub Actions runs no jobs on this repository at present (billing, see #93), so the local
  run of the test suite and `scripts/check-docs.sh` is the only verdict.
- The `.tn` government hosts do not answer from this environment, so no live portal test can
  run and no portal fact can be re-measured. `modelcontextprotocol.io` and
  `legislation-securite.tn` do answer.
- The repository's conformance suite reads prose: a backticked source path ending in `.rs`
  must exist, an identifier placed "in" a file must be defined there, counts of programs
  and tools must match the tree, some superseded figures are banned, and a sentence stating
  a condition for reopening a decision must name what checks it. Markdown links are checked
  by `scripts/check-docs.sh` with a pattern that matches any closing-bracket-open-parenthesis
  pair, so that pair must not appear except in a real link.
- Each commit message references an issue or says `[no-issue]` with a reason
  (`scripts/check-commit-refs.sh`).
- A usage limit can end every running agent at once. See the session log.

## Baseline measured on the audit commit (2026-12-11)

| Check | Result | Log |
|---|---|---|
| `cargo test --workspace --all-targets --no-fail-fast --locked` | 1,289 passed, 0 failed, 102 test binaries | `logs/test_all.log` |
| `cargo test --workspace --doc --no-fail-fast --locked` | 23 passed, 2 ignored | `logs/test_doc.log` |
| `cargo fmt --all --check` | clean | `logs/fmt.log` |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | clean | `logs/clippy.log` |
| `./scripts/check-docs.sh` | Doc tree OK | `logs/check_docs.log` |
| `cargo audit` 0.23.0 | 0 vulnerabilities, 3 yanked-crate warnings | `logs/cargo_audit.log` |
| `cargo deny check` 0.21.0 | advisories FAILED; bans, licenses, sources ok | `logs/cargo_deny.tail.log` |
| `cargo update --dry-run` | 21 packages behind, including `rmcp` 3.12.1 to 3.13.0 and `zip` 9.7.3 to 9.9.0 | `logs/cargo_update_dryrun.log` |

## Progress

<!-- progress:start -->
_Derived from the files on 2026-12-11 19:26 UTC by `tools/status.py`._

| Item | Map | Review | Verification |
|---|---|---|---|
| U01 | missing | missing | missing |
| U02 | missing | missing | missing |
| U03 | missing | missing | missing |
| U04 | missing | missing | missing |
| U05 | partial (sections missing: none, no completion marker) | partial (OK: 0 findings, 0 debt items; not marked complete) | missing |
| U06 | missing | missing | missing |
| U07 | missing | missing | missing |
| U08 | missing | missing | missing |
| U09 | missing | missing | missing |
| U10 | missing | missing | missing |
| U11 | missing | missing | missing |
| U12 | missing | missing | missing |
| U13 | missing | missing | missing |
| X1 (sweep) | n/a | missing | missing |
| X2 (sweep) | n/a | missing | missing |
| X3 (sweep) | n/a | missing | missing |
| X4 (sweep) | n/a | missing | missing |
| X5 (sweep) | n/a | missing | missing |

| Research note | State |
|---|---|
| R1 | partial (474 chars, no completion marker) |
| R2 | missing |
| R3 | missing |
| R4 | missing |

| Answer file | State |
|---|---|
| (none yet) | |

Synthesis files: (none yet)
<!-- progress:end -->

## Session log

- **2026-12-11 15:29 UTC** — Session started. Fetched `origin`; branch equals `main` at the
  audit commit.
- **15:30–15:36** — Read the brief (1,132 lines). Discovery: workspace layout, doc tree and
  its guards, the prior audit of 2026-11-27, 85 existing issues (14 open), labels, no
  milestones, admin permission, sub-issue and dependency endpoints readable.
- **15:36–15:46** — Built all test targets; ran the baseline checks in the table above.
  Extracted the 252 questions to `questions.json` (category counts: 8, 12, 12, 20, 19, 14,
  13, 9, 7, 9, 64, 65).
- **15:39–15:45** — Launched four workflows (27 agents: map, review, sweeps, research).
  **All 27 were ended by the usage limit before any finished; nothing was produced.** The
  limit reset at 19:20 UTC.
- **19:21** — Resumed. Scratchpad and build output had survived. Opened tracking issue #94.
  Redesigned the first wave to cost less and to survive interruption: one analyst per unit
  writes the map and the review in a single pass over the code (instead of two agents reading
  the same code), every agent saves as it goes and continues from a partial file, completion
  is marked explicitly, and the sweeps now start from the unit maps. Wrote `status.py`,
  `checkpoint.sh` and `restore.sh`.
- **19:40** — First checkpoint pushed (`93f9ed9`). Opened draft pull request #95 and
  subscribed to its activity. Relaunched wave 1 as three workflows: unit analysis for U01,
  U05, U09, U02, U03, U04, U13 (run `wf_0644869b-cd4`); unit analysis for U10, U06, U07, U08,
  U11, U12 (run `wf_3ac138de-6e7`); research R1 to R4 (run `wf_3df186b0-e72`). Two agents run
  at a time in each. A background job (`tools/autocheckpoint.sh`) checkpoints the scratchpad
  to the branch every eight minutes when something changed. The sweeps X1 to X5 start once
  the unit maps exist.
