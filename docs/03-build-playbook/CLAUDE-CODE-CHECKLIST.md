# Claude Code Checklist

## Before coding
- [ ] Read the program-level docs.
- [ ] Read the target MCP spec.
- [ ] Confirm whether the server is CKAN, XML-based, or file-based.
- [ ] Confirm the correct base URL and path prefix.
- [ ] Confirm whether write operations are excluded.
- [ ] Confirm the cache strategy.

## Before finishing
- [ ] Run unit tests.
- [ ] Run fixture tests.
- [ ] Run contract tests.
- [ ] Run live smoke tests if appropriate.
- [ ] Check for unsafe URL construction.
- [ ] Check for schema drift handling.
- [ ] Check that docs were updated.

## After pushing — local gates are not CI

**Read the workflow result for the commit you just pushed.** Not the previous
one, and not "the tests passed locally".

This is here because it was skipped. `pdf-extract` was added on 2026-08-03 and
pulled in a crate carrying an advisory published five weeks earlier;
`Security scan` went red on that commit and stayed red for **seven** more, each
reported as green on the strength of a local run. Local gates cannot catch it —
`cargo audit` and `cargo deny` are CI-only, by design, because they need the
advisory database.

- [ ] `CI` — concluded, and **`success`**. A *cancelled* run is not a pass; it
      is a commit with no verdict.
- [ ] `Security scan` — `cargo-audit`, `cargo-deny` and the SBOM. Fails on
      informational advisories too, deliberately.
- [ ] `Docs check`.
- [ ] If a job is red, fix or accept it **before** the next push, so the failure
      is attached to the commit that caused it rather than inherited by six
      others.

## Release readiness
- [ ] Binary builds successfully.
- [ ] Changelog updated.
- [ ] Version bump applied.
- [ ] Security checks passed.
