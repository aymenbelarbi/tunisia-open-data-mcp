# The local gate

A change merges only when `./scripts/ci-local.sh` passes every step on the exact commit that
merges, and the pull request records the result. This runbook is for a contributor: it says
how to run the gate, what each workflow's local equivalent is, and what no local run covers.
The workflows under `.github/workflows/` are unchanged and can run beside the gate, but
nothing in this repository waits for them.

## Run the gate

![With a clean work tree, run ./scripts/ci-local.sh on the exact commit. It runs every step of ci.yml, docs-check.yml and security-scan.yml. If a step fails, fix it and run the gate again on the new commit. When every step passes, the pull request records the summary of the run, and the change can merge.](../assets/diagrams/merge-gate.svg)

1. Run the script from the repository root:

   ```sh
   ./scripts/ci-local.sh                 # every run: step of ci.yml, docs-check.yml and security-scan.yml
   ./scripts/ci-local.sh --bsd-tools     # the same, under macOS's awk and wc (needs original-awk)
   ./scripts/ci-local.sh --windows       # the same, and fail if the Windows compile cannot run here
   ./scripts/ci-local.sh --job audit     # one job, for example while fixing one failing step
   ```

   For each step it prints `==> job / step`, then `<== PASS` or `<== FAIL`. It carries on
   past a failure and exits 1 if any step failed. The last lines count the steps and list
   the failures.

2. If the change touches platform-gated code, run it three times where the tools are
   installed: plain, with `--bsd-tools`, and with `--windows`. A missing tool is reported,
   not skipped: `--bsd-tools` and `--windows` stop with a message naming what to install.

3. Paste the summary (the last lines) into the pull request.

## What the security steps need

| Case | What the local run does |
|---|---|
| `cargo-audit` or `cargo-cyclonedx` is missing | the step fails and prints the command (`cargo install cargo-audit --version <pin> --locked`) |
| It has another version than the pin | the step passes with a note, and the version is printed for the pull request |
| `cargo-deny` | runs with the arguments of the workflow's `with:` block and prints its version; an absent one fails the step. Install it with `cargo install cargo-deny --version 0.21.0 --locked`: 0.22 asks for Rust 1.95, and the pinned toolchain is 1.94. The gate last ran with 0.21.0 on 2027-01-02 |
| The pinned intermediates, and the updates the MSRV holds back | need a network: two certificate revocation lists and the crates index. Without one the step fails and names what it could not fetch |
| The steps that file or close GitHub issues (`report`, `github-script`) | not run: nothing local to do |

## Every workflow and what replaces it

| Workflow | What it does | Local equivalent | What stays unverified |
| --- | --- | --- | --- |
| `ci.yml` | guards, fmt, clippy, tests, doc tests, rustdoc, MSRV check | `ci-local.sh`, every step | the macOS and Windows test runs; `--bsd-tools` covers two macOS differences, `--windows` the Windows compile |
| `docs-check.yml` | the documentation tree check | `ci-local.sh` (job `structure`), or `./scripts/check-docs.sh` | nothing |
| `security-scan.yml` | cargo-audit (root and `fuzz/`), cargo-deny (root and `fuzz/`), SBOM, pinned intermediates, MSRV held back | `ci-local.sh`, every `run:` step and both cargo-deny checks | the weekly schedule: nothing local runs on a timer, so an advisory published after a merge appears in the workflow's weekly run or when someone runs the job; the issue the `report` job files |
| `fuzz.yml` | each parser fuzzed for ten minutes a week | none in the gate. By hand, with a nightly toolchain and `cargo-fuzz`, as `fuzz/README.md` says | the fuzz targets are not run by any gate. They run in the workflow's weekly run, in the weeks GitHub starts it, or when someone runs them |
| `portal-drift.yml` | live portal checks, weekly, reporting only | none in the gate. The `*_live.rs` suites run by hand behind the `live-tests` feature, which no default command enables | whether the portals still match the committed maps. The repository never runs live portal tests by default |
| `portal-characterisation.yml` | concurrency ladder against portals, by hand only | none. Run it deliberately with `cargo test -p tn-http --features live-tests --test portal_characterisation -- --ignored --nocapture` | the latency and concurrency figures; they are measured on request |
| `release.yml` | verify, build, sign and publish a release from a tag | `./scripts/release-local.sh <version>` builds, checks and packages, and publishes nothing (`release-local.md`) | build-provenance attestations and a published container image; neither is produced locally |
| `tag.yml` | push a tag with the workflow's token | `git tag` and `git push` by a maintainer, as `release-local.md` describes | nothing that a person pushing the tag does not do |

## What no local run covers

| Not covered | What reduces the risk |
|---|---|
| The tests on macOS and on Windows | `--bsd-tools` runs the two macOS differences that have failed this repository (BWK awk, a `wc` that pads). `--windows` compiles every target for Windows under `-D warnings`; it ran on the build machine with MinGW GCC 13 on 2026-12-21 and passed ([Platforms](../01-program/COMPATIBILITY.md#platforms)). The run says which tools it lacked |
| A scheduled scan | a run is a point in time: [what a local run cannot see](after-pushing.md#what-a-local-run-cannot-see) |
| Anything that needs a runner's secrets | |
| The protocol's official conformance suite and the MCP Inspector, which need Node and npm | a step before a release ([release-local.md](release-local.md#the-official-conformance-run)). The gate holds the pinned versions, the baseline's form and the test fixture's answers (`tests/conformance/tests/official_conformance.rs`) |

## What the pull request records

The first check in `.github/pull_request_template.md` asks for the result of the run. A
review that finds no result asks for it. The result is the only proof the gate ran, because
nothing else records it.

A run on GitHub, when there is one, is an additional signal. A red local step is not
overruled by a green run there ([`after-pushing.md`](after-pushing.md#reading-a-run-on-github)).
