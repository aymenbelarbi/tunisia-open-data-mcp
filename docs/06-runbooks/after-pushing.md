# After Pushing — the local gate is the verdict

The verdict on a commit is the result of `./scripts/ci-local.sh` on that exact commit. This runbook is for a contributor
who is about to push or has just pushed. GitHub Actions is not counted on (owner decision of 2026-12-13): a run there is
an additional signal ([Reading a run on GitHub](#reading-a-run-on-github)).

| This is not a verdict | Why |
|---|---|
| A pass on the previous commit | another tree |
| "The tests passed" for some of the steps | a subset once passed while `cargo audit` and `cargo deny`, which it left out, were red for eight commits |
| A green run on GitHub beside a red local step | the local step stands |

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

| What changes after the run | How it is found |
|---|---|
| An advisory published after a merge, with the same lockfile | `./scripts/ci-local.sh --job audit` and `--job deny`, by hand before a release and whenever a dependency changes; the scheduled scan, in the weeks GitHub starts it |
| A portal | the weekly drift workflow in the weeks it runs, and the live suites of [`smoke-tests.md`](smoke-tests.md) by hand |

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

![A decision tree. A red job whose runner id is zero, which has no steps, or whose run ended in seconds was given no runner and says nothing about the commit. A red job with a real runner and a full list of steps failed on its merits and has to be fixed.](../assets/diagrams/red-job.svg)

A cancelled run is not a pass. When GitHub assigns no runner, every job goes red with no step executed. Any one of
three signals settles it:

- the job's `runner_id` is `0` and `runner_name` is empty;
- the job object has no `steps` array, and the job's logs return HTTP 404;
- the run finished in seconds rather than minutes, and its log archive is an empty ZIP.

A job with a real runner and a full step list that failed, failed on its merits.

When the cause is upstream of the repository (exhausted Actions minutes, a spending limit,
Actions disabled, a GitHub incident), the reason is a banner on the job page in the UI; the
API returns `403` for it. Record it in an issue naming the commits affected.

## History of runner availability

| Period | Runners |
|---|---|
| From 2026-08-06 | absent: five commits went red with no step executed |
| 2026-09-03 to 2026-09-07 | present, and red on the merits on all three platforms |
| 2026-09-14 | gone again |
| From 2026-10-05 | allocated every week; the weekly security scan failed for seven weeks unread |
| 2026-12-12 | every job ended within seconds with no step; GitHub's note named failed payments or a spending limit |
| 2026-12-13 | the owner decided not to count on Actions, and the local gate became the gate of record (#346) |
| 2026-12-21 | the repository became public, and jobs started again that evening: CI, Docs check and Security scan passed on the pushes to `main`. The release workflow was disabled ([`RELEASE.md`](../04-ops-reference/RELEASE.md)) |

Which state holds today is a question with an answer in the Actions tab. Documents here do not state it, and
`archive_readme.rs` fails if one starts to.

## Before a release

[`release-local.md`](release-local.md) is the release procedure and
[`../04-ops-reference/RELEASE.md`](../04-ops-reference/RELEASE.md) is the guide behind it.
