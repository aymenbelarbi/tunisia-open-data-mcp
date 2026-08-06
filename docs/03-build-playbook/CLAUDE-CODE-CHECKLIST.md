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

### First ask whether the job ran at all

A red job is not always a failing job. On 2026-08-06 every job in all three
workflows went red for five consecutive commits **without a single step
executing** — GitHub had stopped assigning runners, and the same "failure"
appeared on `docs-check.yml`, which is one ubuntu step running one shell
script. No code change can do that, and bisecting for one wastes a day.

Three signals, any of which settles it:

- the job's `runner_id` is `0` and `runner_name` is empty;
- the job object has **no `steps` array**, and `get_job_logs` returns HTTP 404;
- the run finished in seconds rather than minutes, and its log archive is an
  empty ZIP.

Compare against a job you know ran: it will have a real `runner_id`, a full step
list, and downloadable logs.

When that is what happened, the failure is upstream of the repository — usually
exhausted Actions minutes or a spending limit, occasionally Actions being
disabled or a GitHub incident. The reason is shown as a banner on the job page
in the UI; it is **not** in the API, which returns `403` for the check-run
annotations, the check suite and `/actions/permissions` alike.

- [ ] Record it in an issue naming the commits affected, and list which gates
      were verified locally instead — and which could not be, because a local
      run is Linux only and the matrix is not.

## Release readiness
- [ ] Binary builds successfully.
- [ ] Changelog updated.
- [ ] Version bump applied.
- [ ] Security checks passed.
