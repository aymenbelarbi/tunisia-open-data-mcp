# Releasing without GitHub Actions

This runbook is for the person who runs `scripts/release-local.sh`: it lists what to install,
the command, what to read in the output, how to publish by hand and how to withdraw a release.
Every version from 0.7.0 to 1.9.0 is built and checked on a maintainer's machine by that one
script. The script publishes nothing. The tag, the GitHub release and the upload are a
separate step, taken by the owner ([Publishing](#publishing)).

`release.yml` and `tag.yml` stay in the repository for the day the owner moves releases to
GitHub, but they are not the route of record (owner decision of 2026-12-13). The gate for ordinary
changes is in [`local-gate.md`](local-gate.md); what a release contains and how a user
verifies it is in [`RELEASE.md`](../04-ops-reference/RELEASE.md).

## Contents

- [What this route produces, and what it does not](#what-this-route-produces-and-what-it-does-not)
- [Prerequisites](#prerequisites)
- [The command](#the-command)
- [The Linux ARM archive](#the-linux-arm-archive)
- [What to check in the output](#what-to-check-in-the-output)
- [The official conformance run](#the-official-conformance-run)
- [Publishing](#publishing)
- [Withdrawing a release](#withdrawing-a-release)
- [How to read the run records](#how-to-read-the-run-records)
- The dated runs, from [Dry runs on 2026-12-13](#dry-runs-on-2026-12-13) to
  [The 1.3.0 run on 2026-12-22](#the-130-run-on-2026-12-22)

## What this route produces, and what it does not

| Produced | Not produced |
| --- | --- |
| One archive per target that was built and smoke-tested on the release machine | An archive for any target that was not both (the manifest lists each, with the reason) |
| `SHA256SUMS` and one `.sha256` per archive and per bundle | Build-provenance attestations: they need Actions |
| From 0.13.0: one MCP Bundle (`.mcpb`) per server, for each Linux target that passed the smoke test, where `npx` is installed ([BUNDLES.md](../04-ops-reference/BUNDLES.md)) | Bundles for macOS and Windows; signed bundles |
| `sbom/workspace.cdx.json`, the merged software bill of materials of the commit, and one document per workspace member | A container image, unless it can be built, run and pushed from this machine; for 1.0.0 none is provided |
| `release-notes.md`, the file for the release page (at most 125,000 characters), and, when the changelog section is longer than that, `release-notes-full.md` with the whole section | |
| `release-manifest.txt`: commit, gate result, targets built and not built, and whether the run is releasable | |

The archive this route builds and can test on a Linux x86_64 host is Linux x86_64 (musl,
static). Linux ARM (aarch64 musl) is built with `cargo-zigbuild` and zig and run under a
user-mode qemu ([The Linux ARM archive](#the-linux-arm-archive)). Without the tools, or without
qemu, the target is recorded as not built or built but not run, and it is not attached. macOS
and Windows have no pre-built archive: they build from source, and the README says so. The
route claims no archive that was not both built and smoke-tested.

## Prerequisites

- A clean checkout of the commit to release, with `CHANGELOG.md` holding a `## v<version>`
  section and the workspace `version` in `Cargo.toml` equal to it. The script refuses
  otherwise (`scripts/check-release-tag.sh`).
- Everything `./scripts/ci-local.sh` needs, including `cargo-audit`, `cargo-deny` and
  `cargo-cyclonedx` (`cargo install cargo-cyclonedx --version 0.5.9 --locked`).
- For each target, `rustup target add <target>` and a C compiler for it, because the TLS
  library compiles C. The build looks for `x86_64-linux-musl-gcc`, and for
  `aarch64-linux-musl-gcc` for ARM. `CC_x86_64_unknown_linux_musl=musl-gcc` points the build
  at the `musl-tools` compiler instead, which has not been tried here. A missing compiler does
  not stop the run: that target is recorded as not built, with the compiler Cargo could not
  find.
- For the ARM archive: `cargo-zigbuild`, a zig and `qemu-user-static` (see
  [The Linux ARM archive](#the-linux-arm-archive)). Without them the run goes on and says that
  no ARM archive was built.
- `unshare` (util-linux) for the smoke test, which runs with no network. Without it the
  script falls back to a proxy address that refuses every connection and says so. The call
  with no network (item 4 of [What to check in the output](#what-to-check-in-the-output))
  needs the namespace and is not made without it.
- For the bundles: `python3`, and `npx`, which comes with Node.js. The first run downloads
  the packaging tool `@anthropic-ai/mcpb` from the npm registry at the version
  `scripts/package-mcpb.sh` pins. Without `npx` the run still succeeds and packs no bundle.

## The command

```sh
./scripts/release-local.sh 1.0.0                  # writes dist/release-1.0.0/
./scripts/release-local.sh 1.0.0 /path/to/outdir  # the folder must be new or empty
```

The commands on this page name 1.0.0; put the version being released in its place. That is
the workspace version in `Cargo.toml`, and the run stops when the two differ.

![The script first checks that the tree is clean, that the version matches the workspace and the changelog, that every change to the tool contract has its changelog entry, and that the gate passes. Then it builds each target with locked dependencies. Then it starts every program of each archive with no network and checks that it answers initialize and tools/list. Last it writes the checksums and verifies them, then the SBOM, the release notes and the manifest. A step that fails stops the run. Nothing is pushed, tagged or uploaded.](../assets/diagrams/release-local-steps.svg)

The script runs these steps in order, and each stops the run when it fails:

1. The tree is clean.
2. The version matches the workspace and the changelog.
3. Every change to the tool contract since the previous release has its `Breaking` or
   `Deprecated` changelog entry (`scripts/check-contract-change.sh`).
4. `ci-local.sh` passes every step.
5. Each target is built with `--locked` by `scripts/package-release.sh`.
6. Every server binary in each archive starts, answers `initialize` and `tools/list` over
   stdio and exits when its input closes. The check runs with no network, so no portal is
   contacted.
7. `SHA256SUMS` is written and verified.
8. The SBOM is written.
9. The release notes are written.
10. The manifest is written.

The script never pushes, tags or uploads.

Two flags exist for rehearsals: `--skip-gate` and `--targets a,b`. Either makes the manifest
say `releasable: no`. Cut a release from a run without them.

## The Linux ARM archive

The route builds the `aarch64-unknown-linux-musl` archive on an x86_64 machine with two tools,
`cargo-zigbuild` and a `zig` compiler, which act as the ARM C compiler and linker (the TLS
library, `aws-lc-sys`, compiles C). `scripts/package-release.sh` uses them when it is asked for
that target on a machine that is not ARM, and `scripts/release-local.sh` smoke-tests the
programs as it does the x86_64 ones.

Install the tools as follows (tried on 2026-12-19 and 2026-12-20 on Ubuntu 24.04, x86_64, with
cargo-zigbuild 0.25.1 and ziglang 0.17.1):

```
rustup target add aarch64-unknown-linux-musl
cargo install cargo-zigbuild --version 0.25.1 --locked
pip install ziglang==0.17.1        # or any other way to get a zig binary
```

The script finds `cargo-zigbuild` on `PATH`, and a zig either through
`CARGO_ZIGBUILD_ZIG_PATH` (the full path of the `zig` file) or as `zig` on `PATH`. For a zig
installed by `pip`, that path is the `zig` file inside the `ziglang` package folder.

What the route does:

- With both tools found, it builds with `cargo zigbuild --release --locked --target
  aarch64-unknown-linux-musl`, packs the archive like the x86_64 one, and adds the archive to
  `SHA256SUMS`, the manifest and the bundles (and the bundles, where `npx` is installed).
- Without them, it builds no ARM archive, prints `release-local: no ARM archive was built:` and
  the missing tool on the terminal, and writes the same words under `not built:` in the
  manifest. The run stays releasable, because the ARM archive is optional.
- It starts each ARM program under `qemu-aarch64-static` (or `qemu-aarch64`) with no network,
  exactly as it starts the x86_64 ones. Install the emulator with
  `apt-get install -y qemu-user-static`. Without it the manifest says the ARM programs were
  built and not run, and the ARM archive is not part of the release. On an ARM machine the
  programs run natively and no emulator is needed.

`scripts/package-release.sh` also copies `docs/assets/diagrams/*.svg` into each archive, beside
the `README.md` that embeds them.

The build with these tools was run on 2026-12-19 and produced the ARM programs. The 0.15.0 run
of 2026-12-20 was the first whole release run to build the ARM archive and start its programs
under qemu. The distribution compiler `gcc-aarch64-linux-gnu` does not work: it targets glibc,
so the link fails on glibc-only symbols (`__memcpy_chk`, `__isoc23_strtol`,
`__vsnprintf_chk`) that musl does not have. Building on an ARM Linux machine with `musl-tools`
and `CC_aarch64_unknown_linux_musl=musl-gcc` is the other way; that setting has not been run.

## What to check in the output

Open `release-manifest.txt` in the output folder and read these lines.

1. `gate:` says `PASSED on <the commit>`, and the commit is the one to be tagged.
2. `tool contract:` says whether the comparison with the previous release was made. `NOT
   COMPARED (...)` means it could not be (the first release, or a clone that lacks the
   previous release's commit). Read the reason, and compare by hand with
   `./scripts/check-contract-change.sh --release <version>` where the commit exists. The
   previous release's commit is the tag `v<previous>` when there is one, else the commit that
   `tests/conformance/golden/release-history.txt` lists for it, else the newest commit whose
   subject starts `Cut version <previous>` (the development branch) or `Version <previous>`
   (the squash merge on `main`). Message bodies are not read.
3. `releasable:` says `yes`. A real run that came out short exits 1 and says why.
4. `built and smoke-tested:` lists the targets that will be attached, and `not built:` lists
   the rest with the reason. The README's platform table must match the first list.
   `one call with no network` says what happened for each target. `answered in N s` is the
   time `tn-opendata-mcp` took to answer a `search` with no network and stop. `FAILED`
   gives the reason: no answer, or more than eight seconds. That archive is dropped. `not
   made` means the machine has no network namespace, so the check did not happen. `not
   reached` means no target got as far as the call.
5. `archives/` holds only the archives of the first list, the bundles listed under
   `bundles`, `SHA256SUMS`, and the checksums. `bundles not packed:` gives the reason for
   each bundle that is missing; a missing bundle does not make the run short.
6. `release page notes:` names the file for the release page. `release-notes.md` is always
   the file to pass to `gh release create`. It holds the changelog section when that fits a
   page, and otherwise a short file (what the release is, the files, how it was checked,
   where the full changes are). In that case `release-notes-full.md` holds the whole section
   and is attached as a file.

## The official conformance run

Before publishing, run the protocol's own conformance suite and the MCP Inspector against the
release build of the commit:

```
cargo build --release --locked --workspace --bins
tests/official-conformance/run.sh --install
```

It must exit `0`. It needs Node and the npm registry, so the gate does not run it
([local-gate.md](local-gate.md)). When the counts differ from the last recorded run, or the
version of either tool changed, add the run to
[`OFFICIAL-CONFORMANCE-RUN.md`](../07-reference/OFFICIAL-CONFORMANCE-RUN.md) with its date.

## Publishing

Publishing cannot be undone, so it is a separate step done by hand. Tags are never moved.

Version 1.0.0 is the first version published. Each version before it gets an annotated tag and
no release page, on the commit that
[`release-history.txt`](../../tests/conformance/golden/release-history.txt) lists for it
([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)).
Versions 1.1.0, 1.2.0, 1.2.1 and 1.3.0 (all 2026-12-22), 1.4.0 (2026-12-23), 1.5.0, 1.6.0 and 1.7.0 (all 2026-12-28) and 1.9.0 (2027-01-01) are published after it, in that order and the same
way: the loop tags each once the list gives its commit, and each release page is created by
the same `gh release create` command with its number in place of 1.0.0, from its own folder
of files. The
loop below tags every version the list gives a commit for, oldest first and one second apart
so that the tags sort in that order. The push and the release page follow it. The loop was run
in a scratch clone on 2026-12-21. The push and the release page were not run here: the session
that maintains this repository is refused both.

```sh
grep -v '^#' tests/conformance/golden/release-history.txt |
while read -r version formerly date commit; do
  [ -z "$version" ] || [ "$commit" = pending ] && continue
  note=""
  case "$formerly" in
    =|-) ;;
    *) note=" (cut as $formerly; renumbered on 2026-12-21, ADR-0016)" ;;
  esac
  git tag -a "v$version" -m "v$version — $date$note" "$commit"
  sleep 1
done
git push origin --tags
gh release create v1.0.0 --verify-tag --title v1.0.0 --notes-file dist/release-1.0.0/release-notes.md \
  dist/release-1.0.0/archives/*.tar.gz dist/release-1.0.0/archives/*.sha256 \
  dist/release-1.0.0/archives/*.mcpb \
  dist/release-1.0.0/archives/SHA256SUMS dist/release-1.0.0/sbom/*.cdx.json \
  dist/release-1.0.0/release-manifest.txt dist/release-1.0.0/release-notes-full.md
```

`--verify-tag` stops `gh release create` when the tag is not on GitHub yet. Without it the
command creates the tag itself, on the head of the default branch.

A later version is tagged alone, on the commit its manifest names, and its release page is
created the same way:

```sh
git tag -a v<version> -m "v<version> — <date>"
git push origin v<version>
```

The bundles (`*.mcpb`) go up beside the archive from 0.13.0, and their checksums are already
in `SHA256SUMS`.

`--notes-file` takes `release-notes.md`, which the script keeps within the 125,000 characters a
release page takes (`gh release create` refuses more). The 0.7.0 changelog section alone was
210,266 bytes, so for such a version the script writes a short `release-notes.md` and keeps the
whole section in `release-notes-full.md`, which goes up as a file. Omit it from the command
when the folder has none. A conformance test fails if the page file is over the limit.

Some development environments refuse a tag push with HTTP 403 (see
`docs/04-ops-reference/RELEASE.md`); push the tags from a machine with ordinary git access. A
tag pushed while `release.yml` can run starts that workflow as well, and it builds a second
set of archives and attestations beside these. The workflow has been disabled in the
repository's Actions settings since 2026-12-21, so a pushed tag starts nothing. Turn it back
on with `gh workflow enable release.yml` (not run here) once the tags of the earlier versions
are pushed and the release pages of 1.0.0, 1.1.0, 1.2.0, 1.2.1, 1.3.0, 1.4.0, 1.5.0, 1.6.0, 1.7.0 and 1.9.0 exist.

## Withdrawing a release

A published tag is never moved or deleted, because someone may already have fetched it. To
withdraw a bad release:

1. Mark it a pre-release, or delete the GitHub release and its assets
   (`gh release delete v1.0.0` keeps the tag).
2. Say why in the issue tracker.
3. Fix the cause and publish the next patch version through this same route.

Do not re-upload different files under the same tag.

## How to read the run records

Each record below is headed by the number its version carries since the renumbering of
2026-12-21 ([how the versions were renumbered](../../CHANGELOG.md#how-the-versions-were-renumbered)).
Commands, file names and program output in a record are quoted as they were on the day, so
they show the number the version carried then. The heading names both.

## Dry runs on 2026-12-13

Run on the development machine (Linux x86_64) at the commit named in each manifest, with
`--skip-gate` because the gate was run separately, so neither run is releasable.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 0.6.0 <dir> --skip-gate --targets x86_64-unknown-linux-gnu` | `x86_64-unknown-linux-gnu` (glibc; a rehearsal target, not one a release ships) | Built, archived and checksummed. All eight server binaries started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The merged SBOM held 301 components from 20 documents. Release notes written. |
| `release-local.sh 0.6.0 <dir> --skip-gate` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | **Neither built.** The `rustup` targets were added, but no C compiler for either exists on this machine: `x86_64-linux-musl-gcc` and `aarch64-linux-musl-gcc` were not found while compiling `aws-lc-sys`. The script recorded both as not built, wrote no archive, and exited 0 only because `--skip-gate` makes the run a rehearsal; without it the missing x86_64 musl archive makes the run exit 1. |

So on that machine no pre-built archive could be produced for the targets the README lists.
A release machine needs the compilers above. The Linux ARM binaries cannot be smoke-tested on
an x86_64 host in any case, which is why that archive is optional.

## The 0.7.0 run on 2026-12-18, run as 1.0.0

Run on the development machine (Linux x86_64, with `musl-tools` installed and
`CC_x86_64_unknown_linux_musl=musl-gcc` set), with no rehearsal flag, at commit `ac4f1d1`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.0.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 21 of 21 steps, 1,402 tests passed, 0 failed. The x86_64 archive was built (48,969,340 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**: `aarch64-linux-musl-gcc` was not found while compiling `aws-lc-sys` (#395; see "The Linux ARM archive"). The manifest says `releasable: yes`. |

Two things the run showed:

- `release-notes.md` came to 210,266 bytes, which is over the limit of a release page. For
  0.7.0 a short notes file was written by hand for the page; the script now writes one itself
  (#394).
- The run tagged and uploaded nothing. Publishing the tag and the page is the owner's step:
  item OA-01 of [`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-01-publish-versions-100-to-190-the-first-public-releases).

## The 0.8.0 run on 2026-12-19, run as 1.1.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `e935ed5`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.1.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 21 of 21 steps, 1,554 tests passed, 0 failed. The x86_64 archive was built (50,316,559 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as in the 0.7.0 run (#395). The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole 0.8.0 changelog section, 37,412 characters, so it goes on
  the release page as it is and no `release-notes-full.md` is written.
- The run tagged and uploaded nothing. As of 2026-12-19 neither v0.7.0 nor v0.8.0 is on the
  Releases page; #55 carries the commit, the checksum and the commands for each.

## The 0.9.0 run on 2026-12-19, run as 1.2.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `dbcc89e`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.2.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 21 of 21 steps, 1,626 tests passed, 0 failed. The x86_64 archive was built (50,582,120 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The machine's disk filled during the preceding gate, and the linker died with a bus error
  rather than a message about space. Deleting the stale `target/debug` folder freed 24 GB;
  the gate then rebuilt from nothing and passed. A linker crash on this machine is a reason
  to look at `df` first.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.


## The 0.10.0 run on 2026-12-19, run as 1.3.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `83d650a`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.3.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 21 of 21 steps, 1,678 tests passed, 0 failed. The x86_64 archive was built (50,786,883 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The release notes came out right without a hand edit: the preamble corrected after the
  0.9.0 run is the one this commit carries.
- With a warm build cache the whole run, gate included, took about fifteen minutes.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.11.0 run on 2026-12-19, run as 1.4.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `aa6b6b7`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.4.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 21 of 21 steps, 1,759 tests passed, 0 failed. The x86_64 archive was built (50,895,007 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The run took about twenty minutes instead of fifteen, because other builds were using the
  same four processors. Nothing failed for it.
- This version tightens two behaviours (#363, #371). The changelog section, and so the
  release notes, open with a migration note for each.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.12.0 run on 2026-12-19, run as 1.5.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `a2af6f6`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.5.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 22 of 22 steps, 1,803 tests passed, 0 failed. The x86_64 archive was built (50,977,314 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The manifest says `tool contract: NOT COMPARED`. On `main` the 0.11.0 release is a squash
  merge titled `Version 1.4.0: …`, and the check looked only for a tag or a `Cut version`
  subject (#427). The check was corrected after this build. Run by hand with the correction
  on the same contract record, the comparison of 0.12.0 with 0.11.0 passes: one reworded
  description, nothing owed. The 0.12.0 archive was not rebuilt for this.
- This version tightens one behaviour (#228): the `governorate` filter no longer matches by
  partial text. The changelog section, and so the release notes, open with the migration note.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.12.1 run on 2026-12-19, run as 1.5.1

Run on the same machine and in the same way, with no rehearsal flag, at commit `cf834fa`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.5.1 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 22 of 22 steps, 1,886 tests passed, 0 failed. The x86_64 archive was built (50,967,933 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. `SHA256SUMS` verified. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`. This is the first run on `main` in which the comparison was made: the
  check found the 0.12.0 release by its squash-merge subject (#427).
- A patch version: no tool gained or lost an argument or a result field, so the release
  notes carry no migration note. The notes of 0.11.0 and 0.12.0 still apply to anyone who ran
  a build older than those.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.13.0 run on 2026-12-19, run as 1.6.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `0ae38da`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.6.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 22 of 22 steps, 1,964 tests passed, 0 failed. The x86_64 archive was built (51,884,512 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. Four bundles were packed, one per server (5,411,581 to 7,169,783 bytes). `SHA256SUMS` verified for the archive and the four bundles. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- This is the first run in which the release route packed the bundles itself (#439). Each
  was validated by `mcpb` 2.1.2, unpacked into a new folder, and its program started from
  there. The manifest lists the four under `bundles (one file per server, not signed)`.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- A minor version: two optional result fields and a new way to install. No tool was renamed
  or removed.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.14.0 run on 2026-12-19, run as 1.7.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `d977e2e`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.7.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 22 of 22 steps, 1,978 tests passed, 0 failed. The x86_64 archive was built (52,276,315 bytes). Every binary started with no network, answered `initialize` and `tools/list` and exited. Four bundles were packed, one per server (5,415,811 to 7,256,115 bytes). `SHA256SUMS` verified for the archive and the four bundles. The ARM archive was **not built**, for the same reason as before (#395). The manifest says `releasable: yes`. |

What the run showed:

- The archive and each of the four bundles carry `THIRD-PARTY-NOTICES.txt`, the notices for
  the script file embedded in the table preview page (#445). It was checked by listing the
  archive and each bundle.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- A minor version: the table preview and the `resources` capability on the programs that
  list `read_tabular_resource`. No tool was renamed or removed.
- The run tagged and uploaded nothing. As of 2026-12-19 no version is on the Releases page;
  #55 carries the commit, the checksum and the commands for each.

## The 0.15.0 run on 2026-12-20, run as 1.8.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `8584764`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.8.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps, 2,186 tests passed, 0 failed. Both archives were built: x86_64 (52,684,101 bytes) and ARM (48,267,414 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- This is the first release with a Linux ARM archive (#395). The ARM programs were built on
  the x86_64 machine with `cargo-zigbuild` and zig 0.17.1 and started under qemu 8.2.2. They
  were not run on ARM hardware.
- The manifest lists one MCP Registry `server.json` for each bundled program, checked
  offline against the registry's schema (#189). Nothing was submitted.
- Under `bundles not packed`, the manifest's four ARM lines show a progress message where a
  reason belongs. The route had started the bundle packer on an ARM program, which cannot run
  directly on this machine, and the packer ended before writing its message. Both are fixed
  after this run: the route packs no bundle for ARM and says so in words, and the packer
  reports a program that does not start.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- A minor version: arguments are checked before a portal is asked, and results and errors say
  more. No tool was renamed or removed.
- The run tagged and uploaded nothing. As of 2026-12-20 no version is on the Releases page;
  #55 carries the commit, the checksums and the commands for each.

## The 0.16.0 run on 2026-12-21, run as 1.9.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `f099b61`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.9.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps, 2,214 tests passed, 0 failed. Both archives were built: x86_64 (52,797,432 bytes) and ARM (48,376,034 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- Under `bundles not packed`, the manifest gives the reason for ARM in words: no bundle is
  packed for that target. The 0.15.0 run showed a progress message there.
- `release-notes.md` is the whole 0.16.0 changelog section, 3,978 characters. From this
  version the changelog gives each change one line, so the section fits a release page.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- The ARM programs were built with `cargo-zigbuild` and zig 0.17.1 and started under qemu
  8.2.2. They were not run on ARM hardware.
- A minor version: results count missing, empty and unknown values per column, a text cut at
  its limit ends in a marker, and the documentation is rewritten. No tool was renamed or
  removed.
- The run tagged and uploaded nothing. As of 2026-12-21 no version is on the Releases page;
  #55 carries the commit, the checksums and the commands for each.

## The 0.17.0 run on 2026-12-21, run as 1.10.0

Run on the same machine and in the same way, with no rehearsal flag, at commit `1fae5ae`.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.10.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (52,823,113 bytes) and ARM (48,395,873 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 3,839 characters.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- The archives carry the name the project had then: `tn-gov-data-mcp-1.10.0-<target>.tar.gz`.
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing, and its files were not handed over: the same day the
  project took its new name and this version became 0.17.0
  ([ADR-0016](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md)).

## The 1.0.0 run on 2026-12-21

Run on the same machine and in the same way, with no rehearsal flag, at commit `bf4a9ff`, the
commit that merged version 1.0.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.0.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (52,820,524 bytes) and ARM (48,387,817 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 7,281 characters.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`.
- The archives carry the project's name: `tunisia-open-data-mcp-1.0.0-<target>.tar.gz`.
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner with a `PUBLISH.md`, and
  publishing them is item OA-01 of the [owner page](../01-program/OWNER-ACTIONS.md).

## The 1.1.0 run on 2026-12-22

Run on the same machine and in the same way, with no rehearsal flag, at commit `7df3412`, the
commit that merged version 1.1.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.1.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (53,206,946 bytes) and ARM (48,768,309 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 9,813 bytes.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`. The release compared with is 1.0.0.
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner with a `PUBLISH.md` that
  covers versions 1.0.0 and 1.1.0, and publishing them is item OA-01 of the
  [owner page](../01-program/OWNER-ACTIONS.md).

## The 1.2.0 run on 2026-12-22

Run on the same machine and in the same way, with no rehearsal flag, at commit `21d1048`, the
commit that merged version 1.2.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.2.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (54,079,632 bytes) and ARM (49,622,859 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 5,710 bytes.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`. The release compared with is 1.1.0.
- After the build, the official conformance suite and the MCP Inspector ran against the eight
  x86_64 programs of the archive, with the test fixture built from the same commit: 1,575
  checks, none failed or warned outside the baseline, and no schema error. The record page
  holds a later run; this run is in its history:
  `git show 3adf3fd:docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md`.
- The official Python and TypeScript SDK clients ran against the same programs: 1,368 checks
  passed, none failed and 160 did not apply
  ([record](../07-reference/SECOND-CLIENT-RUN.md)).
- That run showed how long a static program took to say it has no network: ten seconds a
  call while the first portal check ran. Version 1.2.1 changes it
  ([KNOWN-LIMITATIONS.md](../04-ops-reference/KNOWN-LIMITATIONS.md#a-name-server-that-never-answers-makes-a-call-wait-ten-seconds),
  #518).
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner with a `RELEASE-GUIDE.md`
  that covers versions 1.0.0, 1.1.0 and 1.2.0 and replaces the `PUBLISH.md` of the two earlier
  hand-overs. Publishing them is item OA-01 of the
  [owner page](../01-program/OWNER-ACTIONS.md).

## The 1.2.1 run on 2026-12-22

Run on the same machine and in the same way, with no rehearsal flag, at commit `3adf3fd`, the
commit that merged version 1.2.1.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.2.1 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (54,185,897 bytes) and ARM (49,726,737 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 3,298 bytes.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`. The release compared with is 1.2.0.
- The manifest's new line reads `one call with no network (tn-opendata-mcp, at most 8 s):
  x86_64-unknown-linux-musl: answered in 3 s; aarch64-unknown-linux-musl: answered in 3 s`.
  This is the first release run of that check (#518).
- After the build, the official conformance suite and the MCP Inspector ran against the eight
  x86_64 programs of the archive, with the test fixture built from the same commit: 1,575
  checks, none failed or warned outside the baseline, and no schema error. The record page
  holds a later run; this run is in its history:
  `git show 76596ce:docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md`.
- The official Python and TypeScript SDK clients ran against the same programs: 1,368 checks
  passed, none failed and 160 did not apply, in 34 s
  ([record](../07-reference/SECOND-CLIENT-RUN.md#run-of-2026-12-22-version-121)).
- The same programs were measured twice beside the reference servers. Every program started
  faster than every reference server, held less memory and had a lower median `ping`
  (the figures are in that page's history:
  `git show 76596ce:docs/04-ops-reference/PERFORMANCE.md`). These runs were lines 1 to 5 of
  [the bar](../04-ops-reference/STANDARDS.md#the-bar).
- With no route, the archive's `tn-opendata-mcp` answered a first `search` in 2.99 s and a
  second in 0.00 s. Given a reader that starts 7 seconds after the input ended, it delivered
  its whole answer over pipes and over sockets (#520).
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner with a `RELEASE-GUIDE.md`
  that covers versions 1.0.0, 1.1.0, 1.2.0 and 1.2.1 and replaces the guides sent before it.
  Publishing them is item OA-01 of the
  [owner page](../01-program/OWNER-ACTIONS.md).

## The 1.3.0 run on 2026-12-22

Run on the same machine and in the same way, with no rehearsal flag, at commit `76596ce`, the
commit that merged version 1.3.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.3.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 24 of 24 steps. Both archives were built: x86_64 (54,312,282 bytes) and ARM (49,861,197 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Four bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- `release-notes.md` is the whole changelog section of the version, 5,004 bytes.
- The manifest says `tool contract: compared with the previous release; every change has its
  changelog entry`. The release compared with is 1.2.1.
- The manifest reads `one call with no network (tn-opendata-mcp, at most 8 s):
  x86_64-unknown-linux-musl: answered in 3 s; aarch64-unknown-linux-musl: answered in 3 s`.
- After the build, the official conformance suite and the MCP Inspector ran against the eight
  x86_64 programs of the archive, with the test fixture built from the same commit: 1,575
  checks, none failed or warned outside the baseline, and no schema error
  ([record](../07-reference/OFFICIAL-CONFORMANCE-RUN.md)). Each program passed three
  subscription checks that the run against 1.2.1 skipped (#532).
- The official Python and TypeScript SDK clients ran against the same programs: 1,368 checks
  passed, none failed and 160 did not apply, in 31 s
  ([record](../07-reference/SECOND-CLIENT-RUN.md#run-of-2026-12-22-version-130)).
- The same programs were measured twice beside the reference servers. Every program started
  faster than every reference server, held less memory and had a lower median `ping`
  ([figures](../04-ops-reference/PERFORMANCE.md#the-same-measure-on-130)). These runs are
  lines 1 to 5 of [the bar](../04-ops-reference/STANDARDS.md#the-bar).
- The archive's `tn-opendata-mcp` was then asked for what 1.3.0 changes. Over stdio it refused
  a paging cursor with `-32602`, and acknowledged `subscriptions/listen` with an empty filter
  and closed it with a final result. With the default rate limit it served 102 of 300 calls
  made one after another in 2.6 s, refused the rest with `budget_exceeded`, and served 51 of 80
  after a rest of one second. Over HTTP it answered 403 to an `Origin` that is not allowed,
  with a valid token and with none, and wrote the refusals for a wrong `Accept` and a wrong
  `Content-Type` as JSON-RPC errors (#527 to #530, #532).
- The ARM programs started under qemu. They were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner with a `RELEASE-GUIDE.md`
  that covers versions 1.0.0, 1.1.0, 1.2.0, 1.2.1 and 1.3.0 and replaces the guides sent
  before it. Publishing them is item OA-01 of the
  [owner page](../01-program/OWNER-ACTIONS.md).

## The 1.5.0 run on 2026-12-28

Run on the same machine and in the same way, with no rehearsal flag, at commit `a95cf60`, the
commit that carries version 1.5.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.5.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps. Both archives were built: x86_64 (65,720,560 bytes) and ARM (60,200,229 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Five bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- The x86_64 archive was unpacked in an empty folder and its `tn-publications-mcp` was asked for
  the deficit on the ministry's live site. It answered -9,249.06 million dinars for 2025, a
  result, and -11,365.0 for 2026, a budget law.
- The same program was asked for the six series, every year and every row. The 5,040 values it
  returned were compared with what `xlrd` reads in the files it named, downloaded the same day.
  None differed, and no number of a served row and column was missing.
- The live look (`publications_live`) passed the same day, against the source of the release.
- The official conformance suite and the SDK clients were not run again for this version.
- The ARM programs were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner in one folder with a
  `RELEASE-GUIDE.md` for this version.

## The 1.6.0 run on 2026-12-28

Run on the same machine and in the same way, with no rehearsal flag, at commit `cb58dc4`, the
commit that carries version 1.6.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.6.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps. Both archives were built: x86_64 (66,648,520 bytes) and ARM (61,082,672 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Five bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- A first run stopped in the tests: the changelog's table of renumbered versions lacked 1.6.0. The line was
  added to the commit, which was not published yet, and the whole run started again.
- The x86_64 archive was unpacked in an empty folder and its `tn-publications-mcp` was asked on the
  ministry's live site for the deficit of 2025, for the taxes to the end of November 2025 and for
  article 18 of the finance law of 2027. It answered all three. The first try at the bulletin had no answer
  after three minutes, because the ministry's server left requests unanswered; the second one came through.
- The live look (`publications_live`) passed the same day, against the source of the next change.
- The official conformance suite and the SDK clients were not run again for this version.
- The ARM programs were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner in one folder with a
  `RELEASE-GUIDE.md` for this version.

## The 1.7.0 run on 2026-12-28

Run on the same machine and in the same way, with no rehearsal flag, at commit `a65d1cb`, the
commit that carries version 1.7.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.7.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps, 2,908 tests passed, 0 failed. Both archives were built: x86_64 (66,769,618 bytes) and ARM (61,153,185 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Five bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- The x86_64 archive was unpacked in an empty folder and its `tn-publications-mcp` was asked on the energy
  ministry's live site for the energy balance and the trade to the end of October 2026, and for the yearly
  balance of 2025. It answered all three, the first in 4.5 seconds.
- The live look (`publications_live`) at that ministry passed the same day, against the source of the release.
- The official conformance suite and the SDK clients were not run again for this version.
- The ARM programs were not run on ARM hardware.
- The run tagged and uploaded nothing. Its files went to the owner in one folder with a
  `RELEASE-GUIDE.md` for this version.

## The 1.9.0 run on 2027-01-01

Run on the same machine and in the same way, with no rehearsal flag, at commit `6a2db98`, the
commit that carries version 1.9.0.

| Run | Targets | Result |
| --- | --- | --- |
| `release-local.sh 1.9.0 <dir>` | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | The gate passed on the commit: 23 of 23 steps, 3,065 tests passed, 0 failed. Both archives were built: x86_64 (67,584,275 bytes) and ARM (61,927,225 bytes). Every binary of each archive started with no network, answered `initialize` and `tools/list` and exited; the ARM ones ran under `qemu-aarch64-static`. Five bundles for Linux x86_64 were packed and checked. `SHA256SUMS` verified. The manifest says `releasable: yes`. |

What the run showed:

- The x86_64 archive was unpacked in an empty folder and its programs were asked on the live sites, from
  abroad. They gave the wholesale price of tomatoes in July 2026, the country's rain up to the report of
  25 December 2026, the water alerts of November 2026, Spain's twelve monthly records of extra virgin olive
  oil from Tunisia in 2024 and the United States' record of the year, and datasets of the Humanitarian Data
  Exchange. The Central Bank did not answer from abroad, and the program said where it does.
- The official conformance suite and the SDK clients were not run again for this version.
- The ARM programs were not run on ARM hardware.
- The tests pass on Linux. On GitHub's macOS machine eight of them fail, as they did before this version: six
  need a second loopback address and two depend on timing.
- A first run the same day, on `e37912b`, passed the gate too. Its files were thrown away, because two
  descriptions in them did not name the new sources.
