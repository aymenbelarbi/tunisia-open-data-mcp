# After Pushing — the local gate is the verdict

The verdict on a commit is the result of `./scripts/ci-local.sh` on that exact commit. This
runbook is for a contributor who is about to push or has just pushed. GitHub Actions is not
counted on (owner decision of 2026-12-13), so there is no workflow run to wait for. A run
there, when GitHub starts one, is an additional signal
([Reading a run on GitHub](#reading-a-run-on-github)). A passing run on the previous commit is
not a verdict, and neither is "the tests passed locally" for a subset of the steps.

The gate includes `cargo audit` and `cargo deny` because a subset once passed for a commit it
did not cover. `pdf-extract` was added on 2026-08-03 and pulled in a crate carrying an
advisory published five weeks earlier. The security scan went red on that commit and stayed
red for seven more, each reported as green on the strength of a local run that did not
include `cargo audit` and `cargo deny`.

## Check the commit before you push

![With a clean work tree, run ./scripts/ci-local.sh on the exact commit. It runs every step of ci.yml, docs-check.yml and security-scan.yml. If a step fails, fix it and run the gate again on the new commit. When every step passes, the pull request records the summary of the run, and the change can merge.](../assets/diagrams/merge-gate.svg)

Run this before you push, and again whenever the commit changes.

1. Confirm the work tree is clean, so the run covers what will be pushed:

   ```sh
   git status --short
   ```

   It prints nothing when the tree is clean.

2. Note the commit the run must name:

   ```sh
   git rev-parse HEAD
   ```

   It prints the commit id.

3. Run the gate:

   ```sh
   ./scripts/ci-local.sh
   ```

   Every step prints `PASS`, and the last lines count the steps.

4. Check the result against these three points:

   - [ ] Every step reports `PASS`, and the run was made on the commit you are pushing. A
         change to any file after the run is a new commit that needs a new run.
   - [ ] The summary of the run is in the pull request, as `.github/pull_request_template.md`
         asks. It is the only proof the gate ran, because nothing else records it.
   - [ ] A step that failed is fixed or explained before the next push, so the failure is
         attached to the commit that caused it and the next commits do not inherit it.

What the gate runs, what replaces each workflow, and what no local run covers (the macOS and
Windows test runs, the fuzzers, the live portal checks, scheduled scans) is in
[`local-gate.md`](local-gate.md). The commands the gate runs are read from the workflows, and
`tests/conformance/tests/ci_parity.rs` holds `CONTRIBUTING.md` and the local runner to them,
so the documented commands cannot drift from what is run.

## What a local run cannot see

A run is a point in time. Advisories are published after a merge, and nothing local runs on a
timer, so a lockfile that passed on Monday can fail on Friday with no commit in between. The
scheduled Security scan covers that only in the weeks GitHub starts it. Run
`./scripts/ci-local.sh --job audit` (and `--job deny`) by hand before a release and whenever a
dependency changes. Portal changes are found the same way: by the weekly drift workflow in the
weeks it runs, and by the live suites in [`smoke-tests.md`](smoke-tests.md) run by hand.

## Reading a run on GitHub

A run on GitHub is an additional signal. A red local step is not overruled by a green run
there. When a run exists for a commit, read it with `gh`. The calls use REST, so they work
where GraphQL is refused:

```sh
sha=$(git rev-parse HEAD)
gh api "repos/{owner}/{repo}/actions/runs?head_sha=$sha" \
  --jq '.workflow_runs[] | [.name, .status, .conclusion // "-", .html_url] | @tsv'
gh api "repos/{owner}/{repo}/actions/runs/<run-id>/jobs" \
  --jq '.jobs[] | [.name, .conclusion // .status, .runner_id, (.steps | length)] | @tsv'
```

The first call prints one tab-separated line per workflow run: name, status, conclusion,
URL. The second prints one line per job: name, conclusion, runner id, step count.

A cancelled run is not a pass. A red job is not always a failing job: when GitHub assigns no
runner, every job goes red with no step executed. Any one of three signals settles it:

- the job's `runner_id` is `0` and `runner_name` is empty;
- the job object has no `steps` array, and the job's logs return HTTP 404;
- the run finished in seconds rather than minutes, and its log archive is an empty ZIP.

A job with a real runner and a full step list that failed, failed on its merits. Both
mistakes have been made here: a real outage bisected as if it were a code failure, and real
code failures left unread as if they were an outage.

When the cause is upstream of the repository (exhausted Actions minutes, a spending limit,
Actions disabled, a GitHub incident), the reason is a banner on the job page in the UI; the
API returns `403` for it. Record it in an issue naming the commits affected.

## History of runner availability

Runners were absent from 2026-08-06, and five commits went red with no step executing. They
returned for 2026-09-03 to 2026-09-07, were gone again by 2026-09-14, and were allocated every
week from 2026-10-05. Neither change was noticed when it happened.

On 2026-09-03 twelve commits went out on the assumption that nothing would pick them up. The
run was red on the merits on all three platforms and stayed red for two weeks. After
2026-10-05 the weekly security scan failed on a real runner for seven weeks and nobody read
it. On 2026-12-13 the owner decided not to count on Actions, and the local gate became the
gate of record (#346).

On 2026-12-12 every job of a pull request ended within seconds with no step executed, and
GitHub's note on the job named failed payments or a spending limit. On 2026-12-21 at 15:05 UTC
a scheduled Security scan still ended with no step executed. The repository became public that
day, and jobs started again in the evening: CI, Docs check and Security scan passed on the
pushes to `main`, the drift workflow ran once, and Dependabot opened two pull requests. The
release workflow was disabled the same day, so that a pushed tag starts nothing
([`RELEASE.md`](../04-ops-reference/RELEASE.md)).

Which state holds today is a question with an answer in the Actions tab. Documents here do
not state it, and `archive_readme.rs` fails if one starts to.

## Before a release

[`release-local.md`](release-local.md) is the release procedure and
[`../04-ops-reference/RELEASE.md`](../04-ops-reference/RELEASE.md) is the guide behind it.
