# After Pushing — the local gate is the verdict

**The verdict on a commit is the result of `./scripts/ci-local.sh` on that exact commit.**
GitHub Actions does not run on this account (owner decision of 2026-12-13), so there is no
workflow run to read and nothing to wait for. A passing run on the previous commit, or
"the tests passed locally" for a subset of the steps, is not a verdict.

This runbook exists because that was once skipped. `pdf-extract` was added on 2026-08-03 and
pulled in a crate carrying an advisory published five weeks earlier; the security scan went
red on that commit and stayed red for seven more, each reported as green on the strength of a
local run that did not include `cargo audit` and `cargo deny`. The local gate now includes
them.

## The check

Before you push, and again if the commit changes:

```sh
git status --short              # empty: the run covers what will be pushed
git rev-parse HEAD              # the commit the run must name
./scripts/ci-local.sh           # every step PASS; the last lines count the steps
```

- [ ] Every step reports `PASS`, and the run was made on the commit you are pushing. A change
      to any file after the run is a new commit that needs a new run.
- [ ] The summary of the run is in the pull request, as `.github/pull_request_template.md`
      asks. It is the only proof the gate ran, because nothing else records it.
- [ ] A step that failed is fixed or explained **before** the next push, so the failure is
      attached to the commit that caused it and not inherited by the next ones.

What the gate runs, what replaces each workflow, and what no local run covers (the macOS and
Windows test runs, the fuzzers, the live portal checks, scheduled scans) is in
[`local-gate.md`](local-gate.md). The commands the gate runs are read from the workflows, and
`tests/conformance/tests/ci_parity.rs` holds `CONTRIBUTING.md` and the local runner to them, so
the documented commands cannot drift from what is run.

## What a local run cannot see

A run is a point in time. Advisories are published after a merge, and nothing here runs on a
timer, so a lockfile that passed on Monday can fail on Friday with no commit in between.
Run `./scripts/ci-local.sh --job audit` (and `--job deny`) by hand before a release and
whenever a dependency changes. Portal changes are found the same way: the live suites in
[`smoke-tests.md`](smoke-tests.md) are run by hand.

## If GitHub Actions runs again

Its verdict is an additional signal. It does not replace the local one, and a red local step
is not overruled by a green run there. When a run exists for a commit, read it with `gh`
(REST, so it works where GraphQL is refused):

```sh
sha=$(git rev-parse HEAD)
gh api "repos/{owner}/{repo}/actions/runs?head_sha=$sha" \
  --jq '.workflow_runs[] | [.name, .status, .conclusion // "-", .html_url] | @tsv'
gh api "repos/{owner}/{repo}/actions/runs/<run-id>/jobs" \
  --jq '.jobs[] | [.name, .conclusion // .status, .runner_id, (.steps | length)] | @tsv'
```

A *cancelled* run is not a pass. A red job is not always a failing job: when GitHub assigns no
runner, every job goes red with no step executed. Three signals, any of which settles it:

- the job's `runner_id` is `0` and `runner_name` is empty;
- the job object has no `steps` array, and the job's logs return HTTP 404;
- the run finished in seconds rather than minutes, and its log archive is an empty ZIP.

A job with a real runner and a full step list that failed, failed on its merits. Both mistakes
have been made here: a real outage bisected as if it were a code failure, and real code
failures left unread as if they were an outage. When the cause is upstream of the repository
(exhausted Actions minutes, a spending limit, Actions disabled, a GitHub incident), the reason
is a banner on the job page in the UI; the API returns `403` for it. Record it in an issue
naming the commits affected.

## History

Runners were absent from 2026-08-06; five commits went red with no step executing. They
returned for 2026-09-03 to 2026-09-07, were gone again by 2026-09-14, and were allocated every
week from 2026-10-05. Neither change was noticed when it happened. On 2026-09-03 twelve commits
went out on the assumption that nothing would pick them up; the run was red on the merits on
all three platforms and stayed red for two weeks. After 2026-10-05 the weekly security scan
failed on a real runner for seven weeks and nobody read it. On 2026-12-13 the owner decided
not to count on Actions, and the local gate became the gate of record (#346). Which state
holds today is a question with an answer in the Actions tab; documents here do not state it,
and `archive_readme.rs` fails if one starts to.

## Before a release

[`release-local.md`](release-local.md) is the release procedure and
[`../04-ops-reference/RELEASE.md`](../04-ops-reference/RELEASE.md) is the guide behind it.
