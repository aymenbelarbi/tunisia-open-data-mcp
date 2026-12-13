# After Pushing — local gates are not CI

**Read the workflow result for the commit you just pushed.** Not the previous one, and not
"the tests passed locally".

This runbook exists because that was skipped. `pdf-extract` was added on 2026-08-03 and
pulled in a crate carrying an advisory published five weeks earlier; `Security scan` went red
on that commit and stayed red for **seven** more, each reported as green on the strength of a
local run. Local gates cannot catch it — `cargo audit` and `cargo deny` are CI-only, by
design, because they need the advisory database.

## The check

The runs for the commit you pushed, with the `gh` CLI (REST, so it works where GraphQL is
refused):

```sh
sha=$(git rev-parse HEAD)
gh api "repos/{owner}/{repo}/actions/runs?head_sha=$sha" \
  --jq '.workflow_runs[] | [.name, .status, .conclusion // "-", .html_url] | @tsv'
# and each job of one run, with the runner it got:
gh api "repos/{owner}/{repo}/actions/runs/<run-id>/jobs" \
  --jq '.jobs[] | [.name, .conclusion // .status, .runner_id, (.steps | length)] | @tsv'
```

`gh run list --commit "$sha"` prints the same when `gh`'s GraphQL commands are available.
A run that never started shows `0` as its runner and no steps; see below.

- [ ] `CI` — concluded, and **`success`**. A *cancelled* run is not a pass; it is a commit
      with no verdict.
- [ ] `Security scan` — `cargo-audit`, `cargo-deny` and the SBOM. Fails on informational
      advisories too, deliberately.
- [ ] `Docs check`.
- [ ] If a job is red, fix or accept it **before** the next push, so the failure is attached
      to the commit that caused it rather than inherited by six others.

## First ask whether the job ran at all

A red job is not always a failing job. On 2026-08-06 every job in all three workflows went
red for five consecutive commits **without a single step executing** — GitHub had stopped
assigning runners, and the same "failure" appeared on `docs-check.yml`, which is one ubuntu
step running one shell script. No code change can do that, and bisecting for one wastes a day.
It happened again on 2026-09-14, with the same signature.

Three signals, any of which settles it:

- the job's `runner_id` is `0` and `runner_name` is empty;
- the job object has **no `steps` array**, and `get_job_logs` returns HTTP 404;
- the run finished in seconds rather than minutes, and its log archive is an empty ZIP.

Compare against a job you know ran: it will have a real `runner_id`, a full step list, and
downloadable logs. The 2026-09-07 `Security scan` is a good control — runner `1000005008`,
nine steps, and a `cargo audit` failure that is a genuine finding about the lockfile.

**Then ask the opposite question.** A job with a real runner and a full step list failed on
its merits, and no amount of runner history explains it away. Both mistakes have been made
here, a month apart: a real outage bisected as if it were a code failure, and real code
failures left unread as if they were an outage.

When that is what happened, the failure is upstream of the repository — usually exhausted
Actions minutes or a spending limit, occasionally Actions being disabled or a GitHub incident.
The reason is shown as a banner on the job page in the UI; it is **not** in the API, which
returns `403` for the check-run annotations, the check suite and `/actions/permissions` alike.

- [ ] Record it in an issue naming the commits affected, and list which gates were verified
      locally instead — and which could not be, because a local run is Linux only and the
      matrix is not.

## This is the current state, not a hypothetical — and it has changed twice

Runners were absent from 2026-08-06. **They came back.** Every push of 2026-09-03 got a real
run: real `runner_id`s, full step lists, a CI run that took twelve minutes and forty-three
seconds. The last job to reach a runner ran on 2026-09-07. By the scheduled scans of
2026-09-14 they were gone again, with all three signals above. **They came back a second
time on 2026-10-05** and have been allocated every week since. Tracked as **#49**, closed on
2026-11-27; the consequences for releasing are in
[`../04-ops-reference/RELEASE.md`](../04-ops-reference/RELEASE.md).

**Neither transition was noticed, and the first one cost more.** Twelve commits went out on
2026-09-03 on the assumption that nothing would pick them up. Everything picked them up, and
the verdict was red on the merits: `Test` failed on ubuntu, macOS and windows at
`cargo test --workspace --all-targets`; `Safety guards` failed on its TLS-bypass grep;
`Security scan` failed `cargo audit --deny warnings`. This file was added that morning, second
of the twelve, and its own opening instruction was not followed for any of them. The red stood
for two weeks.

So the assumption to distrust is not *"the tests passed locally"* — that one is already on
this page. It is **"there is no runner, so there is no verdict to read."** That was true for
four weeks, false on at least 2026-09-03 and 2026-09-07, true again by 2026-09-14, and false
from 2026-10-05. **The second recovery went unnoticed for seven weeks**, during which the
Security scan failed on a real runner every Monday and nobody read it. Which state holds
today is a question with an answer, and reading it takes a minute. Documents in this
repository no longer state it; `archive_readme.rs` fails if one starts to again.

The local gauntlet is still not a substitute — `./scripts/ci-local.sh` runs the steps
`ci.yml`, `docs-check.yml` and `security-scan.yml` run, read from the workflows, but on one operating system.
It compiles for Windows when the cross target is installed (`CONTRIBUTING.md` says how),
which is what a Windows leg most often fails on; the Windows and macOS tests themselves
need a runner.
`CONTRIBUTING.md`'s commands were once weaker than CI and reported green on a tree CI was
failing; `tests/conformance/tests/ci_parity.rs` holds them, and the local runner, to it.

## Before a release

Release readiness is not a checklist here — it is
[`../04-ops-reference/RELEASE.md`](../04-ops-reference/RELEASE.md), which carries the pre-tag
commands, what a release produces, and the two routes to a published tag that are currently
shut.
