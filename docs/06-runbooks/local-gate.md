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
| The tests on macOS and on Windows | `--bsd-tools` runs two of the macOS differences that have failed this repository (BWK awk, a `wc` that pads); [Differences between the platforms](#differences-between-the-platforms) has the others. `--windows` compiles every target for Windows under `-D warnings`; it ran on the build machine with MinGW GCC 13 on 2026-12-21 and passed ([Platforms](../01-program/COMPATIBILITY.md#platforms)). The run says which tools it lacked |
| A scheduled scan | a run is a point in time: [what a local run cannot see](after-pushing.md#what-a-local-run-cannot-see) |
| Anything that needs a runner's secrets | |
| The protocol's official conformance suite and the MCP Inspector, which need Node and npm | a step before a release ([release-local.md](release-local.md#the-official-conformance-run)). The gate holds the pinned versions, the baseline's form and the test fixture's answers (`tests/conformance/tests/official_conformance.rs`) |

### Differences between the platforms

Each of these failed a test on GitHub's macOS or Windows runner and none on Linux. A new test that
meets one needs the same care.

| Platform | Difference | What a test does about it |
|---|---|---|
| macOS | The loopback interface has one address, 127.0.0.1. Linux and Windows accept all of 127.0.0.0/8. | `client_from` in `crates/tn-mcp-remote/tests/edge.rs` takes an address of its own where there is one. Tests that share the log tell their lines apart by thread, not by address. |
| macOS and Windows | No `/proc`, so the performance tests measure neither CPU time nor memory. | A test of the budgets says which figures it expects to be missing. |
| Windows | `canonicalize` gives `\\?\D:\a\…`, which `openssl` cannot open and `sha256sum` prints with a `\` in front of the digest. | The file goes to the program on standard input. |
| Windows | `D:/a/…` holds a colon, which ends an entry of `PATH`. | The script enters the folder and adds `$PWD`, which Git Bash writes as `/d/a/…`. |
| Windows | A path is joined with `\`. | Names of files are compared through `relative` in `tests/conformance/src/lib.rs`. |
| Every shared runner | A machine with other work answers late. | A test waits for an event, such as the start of a call, and not for a number of milliseconds. |

To run the tests of the hosted edge with one loopback address on Linux, as root:

```sh
cargo test -p tn-mcp-remote --test edge --no-run
unshare -n sh -c 'ip link set lo up; ip addr flush dev lo; ip addr add 127.0.0.1/32 dev lo
  cargo test --offline -p tn-mcp-remote --test edge'
```

## What the pull request records

The first check in `.github/pull_request_template.md` asks for the result of the run. A
review that finds no result asks for it. The result is the only proof the gate ran, because
nothing else records it.

A run on GitHub, when there is one, is an additional signal. A red local step is not
overruled by a green run there ([`after-pushing.md`](after-pushing.md#reading-a-run-on-github)).
