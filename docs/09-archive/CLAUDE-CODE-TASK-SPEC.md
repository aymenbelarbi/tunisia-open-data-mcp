# Claude Code Task Specification


> **Superseded, archived 2026-09-03.** How to turn a server spec into implementation tasks,
> written before there were specs to turn into anything. The task format, lifecycle and types
> describe work that has finished.
>
> **One section of this document was live, and has been moved rather than archived.** Its
> *"What was actually done, measured 2026-08-04"* — that the instruction to produce small
> reviewable diffs was not followed, that the median commit is roughly 1,100 changed lines
> over ten files, and the rule as it is actually practised — now lives in
> [`CONTRIBUTING.md`](../../CONTRIBUTING.md) § *Commits and PRs*, next to the aspirational
> sentence it corrects. It was the only measured claim in this directory, and archiving it
> with the rest would have buried a rule still in force.

## Purpose
This document tells Claude Code exactly how to turn a server spec into implementation work.

## Task format
Every implementation task should include:
- target MCP file,
- target crate or module,
- endpoint and schema references,
- tool names to implement,
- tests required,
- done criteria.

## Suggested task lifecycle
1. Read the per-MCP spec.
2. Identify shared dependencies.
3. Implement client or parser code.
4. Implement tool registration.
5. Add validation.
6. Add tests.
7. Run formatting and linting.
8. Run smoke tests.
9. Update docs.

## Required task types
- Foundation tasks.
- Adapter tasks.
- Tool tasks.
- Test tasks.
- Release tasks.
- Maintenance tasks.

## Output expectations

Claude Code should produce small, reviewable diffs rather than large undifferentiated
rewrites.

### What was actually done, measured 2026-08-04

This rule was not followed, and saying so is cheaper than leaving a rule the whole history
violates. Across ~45 commits the median is **≈1,100 changed lines over ~10 files**; nine
commits exceed 1,500 lines and the largest non-fixture one is 2,284 lines across 22 files.

They are **coherent** — one crate or one feature each, never a grab-bag — but a 2,000-line
diff is not one a reviewer can read carefully, and calling it "small" would be the same
species of untrue claim this project keeps removing from its documentation.

**The rule as it is now practised:** one coherent unit per commit, whose message states
every distinct thing it contains. Size is bounded by the unit, not by a line count. A
commit whose message describes one change while the diff makes five is the real defect —
that happened once, on 2026-08-03, and was corrected by amending the message rather than
by pretending the other four were not there.

Where a commit must be large — a new crate, a recorded fixture, a survey — the fixture and
the code that reads it belong together, because a fixture without its reader cannot be
reviewed for correctness anyway.
