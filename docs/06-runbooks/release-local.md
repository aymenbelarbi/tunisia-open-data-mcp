# Releasing without GitHub Actions

For the person who runs `scripts/release-local.sh`: what to install, the command, what to read in its output, how
to publish by hand and how to withdraw a release. The script builds and checks; it publishes nothing.

Ordinary changes pass the [local gate](local-gate.md). What a release contains and how a user verifies it is in
[`RELEASE.md`](../04-ops-reference/RELEASE.md). `release.yml` and `tag.yml` stay in the repository and are not the
route of record (owner decision of 2026-12-13).

![Four lanes. The maintainer puts the changelog and the version in one commit. The script on the maintainer's machine runs the gate, builds the archives, starts every program with no network and writes the manifest. If the manifest says the run is not releasable, nothing is published. If it does, the owner tags the commit and pushes the tag, and GitHub shows the release page with the files the owner attached.](../assets/diagrams/release-who-does-what.svg)

## Contents

- [What this route produces, and what it does not](#what-this-route-produces-and-what-it-does-not)
- [Prerequisites](#prerequisites)
- [The command](#the-command)
- [The Linux ARM archive](#the-linux-arm-archive)
- [What to check in the output](#what-to-check-in-the-output)
- [The official conformance run](#the-official-conformance-run)
- [Publishing](#publishing)
- [Withdrawing a release](#withdrawing-a-release)
- [The runs](#the-runs)

## What this route produces, and what it does not

| Produced | Not produced |
| --- | --- |
| One archive per target that was built and smoke-tested on the release machine | An archive for any target that was not both (the manifest lists each, with the reason) |
| `SHA256SUMS` and one `.sha256` per archive and per bundle | Build-provenance attestations: they need Actions |
| One MCP Bundle (`.mcpb`) per server, for each Linux target that passed the smoke test, where `npx` is installed ([BUNDLES.md](../04-ops-reference/BUNDLES.md)) | Bundles for macOS and Windows; signed bundles |
| `sbom/workspace.cdx.json`, the merged software bill of materials of the commit, and one document per workspace member | A container image, unless it can be built, run and pushed from this machine |
| `release-notes.md`, the file for the release page (at most 125,000 characters), and, when the changelog section is longer than that, `release-notes-full.md` with the whole section | |
| `release-manifest.txt`: commit, gate result, targets built and not built, and whether the run is releasable | |

| Platform | On a Linux x86_64 release machine |
| --- | --- |
| Linux x86_64 (musl, static) | built and tested |
| Linux ARM (aarch64, musl) | built with `cargo-zigbuild` and zig, run under qemu ([below](#the-linux-arm-archive)). Without them it is recorded as not built or not run, and not attached |
| macOS, Windows | no archive: built from source, as the README says |

## Prerequisites

| You need | For | Without it |
|---|---|---|
| A clean checkout of the commit, a `## v<version>` section in `CHANGELOG.md` and the same `version` in `Cargo.toml` | `scripts/check-release-tag.sh` | the script refuses |
| Everything `./scripts/ci-local.sh` needs, `cargo-audit`, `cargo-deny` and `cargo-cyclonedx` included (`cargo install cargo-cyclonedx --version 0.5.9 --locked`) | the gate and the bill of materials | the run fails |
| `rustup target add <target>` and a C compiler for the target: `x86_64-linux-musl-gcc`, or `musl-tools` with `CC_x86_64_unknown_linux_musl=musl-gcc` | the TLS library compiles C | the target is recorded as not built, with the compiler Cargo did not find |
| `cargo-zigbuild`, a zig and `qemu-user-static` | the [ARM archive](#the-linux-arm-archive) | the run goes on and says that no ARM archive was built |
| `unshare` (util-linux) | the smoke test runs with no network | the script uses a proxy address that refuses every connection, says so, and does not make the [call with no network](#what-to-check-in-the-output) |
| `python3`, and `npx` from Node.js | the bundles: the first run downloads `@anthropic-ai/mcpb` at the version `scripts/package-mcpb.sh` pins | no bundle is packed, and the run still succeeds |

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

`cargo-zigbuild` and a `zig` compiler act as the ARM C compiler and linker, so the
`aarch64-unknown-linux-musl` archive is built on an x86_64 machine. Install them (run on 2026-12-19 and 2026-12-20 on
Ubuntu 24.04, x86_64, with cargo-zigbuild 0.25.1 and ziglang 0.17.1):

```
rustup target add aarch64-unknown-linux-musl
cargo install cargo-zigbuild --version 0.25.1 --locked
pip install ziglang==0.17.1        # or any other way to get a zig binary
```

The script looks for `cargo-zigbuild` on `PATH`, and for zig in `CARGO_ZIGBUILD_ZIG_PATH` (the full path of the `zig`
file, which for `pip` is inside the `ziglang` package folder) or on `PATH`.

| On the machine | What the script does |
|---|---|
| Both tools | builds with `cargo zigbuild --release --locked --target aarch64-unknown-linux-musl`, packs the archive like the x86_64 one and adds it to `SHA256SUMS` and the manifest |
| One is missing | prints `release-local: no ARM archive was built:` and the missing tool, writes the same under `not built:` in the manifest, and stays releasable |
| `qemu-aarch64-static` or `qemu-aarch64` (`apt-get install -y qemu-user-static`) | starts each ARM program with no network, exactly as the x86_64 ones |
| No qemu | the manifest says the programs were built and not run, and the archive is not part of the release |
| An ARM machine | the programs run natively and need no emulator |

`gcc-aarch64-linux-gnu` does not work: it targets glibc, and the link fails on symbols that musl does not have
(`__memcpy_chk`, `__isoc23_strtol`, `__vsnprintf_chk`). On an ARM Linux machine, `musl-tools` with
`CC_aarch64_unknown_linux_musl=musl-gcc` is the other way; it has not been run.
`scripts/package-release.sh` also copies `docs/assets/diagrams/*.svg` into each archive, beside the `README.md`
that shows them.

## What to check in the output

Open `release-manifest.txt` and read these lines.

| Line | Must say | Otherwise |
|---|---|---|
| `gate:` | `PASSED on <the commit>`, the commit to be tagged | do not publish |
| `tool contract:` | compared with the previous release | `NOT COMPARED (...)` gives the reason, such as a clone without the previous release's commit. Compare by hand with `./scripts/check-contract-change.sh --release <version>` |
| `releasable:` | `yes` | the run exits 1 and says why |
| `built and smoke-tested:` | every target to attach. The README's platform table must match | `not built:` lists the rest with the reason |
| `one call with no network` | `answered in N s`, the time of one `search` by `tn-opendata-mcp` with no network | `FAILED`: no answer, or more than eight seconds, and the archive is dropped. `not made`: no network namespace. `not reached`: no target got that far |
| `bundles` | one per server | `bundles not packed:` gives the reason. A missing bundle does not make the run short |
| `release page notes:` | the file for the release page, always `release-notes.md` | when the changelog section is too long for a page, that file is a short text and `release-notes-full.md` is attached with the whole section |

`archives/` holds only the archives and bundles of those lists, and the checksums. The previous release's commit is
the tag `v<previous>`, else the commit in `tests/conformance/golden/release-history.txt`, else the newest commit whose
subject starts `Cut version <previous>` or `Version <previous>`. Message bodies are not read.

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

| Step | Do | Never |
|---|---|---|
| 1 | Mark it a pre-release, or delete the release and its files: `gh release delete v1.0.0` keeps the tag | move or delete a published tag: someone may have fetched it |
| 2 | Say why in the issue tracker | |
| 3 | Fix the cause and publish the next patch version through this same route | upload different files under the same tag |

## The runs

Every row is a whole run on one machine (Linux x86_64) with no rehearsal flag. In each, the gate passed on the
commit, every program started with no network, answered `initialize` and `tools/list` and ended, `SHA256SUMS` was
verified, and the manifest says `releasable: yes`. No run tagged or uploaded anything.

| Version | Day | Commit | Gate steps | Tests passed | x86_64 archive, bytes | ARM archive, bytes | Bundles |
|---|---|---|--:|--:|--:|--:|--:|
| 0.7.0 | 2026-12-18 | `ac4f1d1` | 21 | 1,402 | 48,969,340 | not built | none |
| 0.8.0 | 2026-12-19 | `e935ed5` | 21 | 1,554 | 50,316,559 | not built | none |
| 0.9.0 | 2026-12-19 | `dbcc89e` | 21 | 1,626 | 50,582,120 | not built | none |
| 0.10.0 | 2026-12-19 | `83d650a` | 21 | 1,678 | 50,786,883 | not built | none |
| 0.11.0 | 2026-12-19 | `aa6b6b7` | 21 | 1,759 | 50,895,007 | not built | none |
| 0.12.0 | 2026-12-19 | `a2af6f6` | 22 | 1,803 | 50,977,314 | not built | none |
| 0.12.1 | 2026-12-19 | `cf834fa` | 22 | 1,886 | 50,967,933 | not built | none |
| 0.13.0 | 2026-12-19 | `0ae38da` | 22 | 1,964 | 51,884,512 | not built | 4 |
| 0.14.0 | 2026-12-19 | `d977e2e` | 22 | 1,978 | 52,276,315 | not built | 4 |
| 0.15.0 | 2026-12-20 | `8584764` | 23 | 2,186 | 52,684,101 | 48,267,414 | 4 |
| 0.16.0 | 2026-12-21 | `f099b61` | 23 | 2,214 | 52,797,432 | 48,376,034 | 4 |
| 0.17.0 | 2026-12-21 | `1fae5ae` | 24 | not noted | 52,823,113 | 48,395,873 | 4 |
| 1.0.0 | 2026-12-21 | `bf4a9ff` | 24 | not noted | 52,820,524 | 48,387,817 | 4 |
| 1.1.0 | 2026-12-22 | `7df3412` | 24 | not noted | 53,206,946 | 48,768,309 | 4 |
| 1.2.0 | 2026-12-22 | `21d1048` | 24 | not noted | 54,079,632 | 49,622,859 | 4 |
| 1.2.1 | 2026-12-22 | `3adf3fd` | 24 | not noted | 54,185,897 | 49,726,737 | 4 |
| 1.3.0 | 2026-12-22 | `76596ce` | 24 | not noted | 54,312,282 | 49,861,197 | 4 |
| 1.5.0 | 2026-12-28 | `a95cf60` | 23 | not noted | 65,720,560 | 60,200,229 | 5 |
| 1.6.0 | 2026-12-28 | `cb58dc4` | 23 | not noted | 66,648,520 | 61,082,672 | 5 |
| 1.7.0 | 2026-12-28 | `a65d1cb` | 23 | 2,908 | 66,769,618 | 61,153,185 | 5 |
| 1.9.0 | 2027-01-01 | `6a2db98` | 23 | 3,065 | 67,584,275 | 61,927,225 | 5 |

Until 2026-12-21 the versions carried other numbers, from 1.0.0 for 0.7.0 to 1.10.0 for 0.17.0, and the files of those
runs are named after them ([how the versions were renumbered](../../CHANGELOG.md#how-the-versions-were-renumbered)).

| What the runs taught | Since |
|---|---|
| A linker that dies with a bus error means a full disk: look at `df` first. Deleting a stale `target/debug` freed 24 GB | 0.9.0 |
| The notes of a version can exceed what a release page takes (210,266 bytes for 0.7.0), so the script writes a short file as well (#394) | 0.8.0 |
| The comparison of the tool contract also finds a release by its squash-merge subject (#427) | 0.12.1 |
| No bundle is packed for ARM, and the manifest says so in words | 0.16.0 |
| The ARM programs start under qemu and have not been run on ARM hardware | 0.15.0 |
| A first run of 1.6.0 stopped in the tests because the changelog's table lacked the version: the whole run started again | 1.6.0 |
| A first run of 1.9.0 passed the gate and was thrown away: two bundle descriptions did not name the new sources | 1.9.0 |

After the build, the programs are tried once more from the archive, unpacked in an empty folder.

| Version | Asked | Result |
|---|---|---|
| 1.2.0, 1.2.1, 1.3.0 | the official conformance suite, the MCP Inspector and the Python and TypeScript SDK clients | 1,575 and 1,368 checks, none failed outside the baseline ([conformance](../07-reference/OFFICIAL-CONFORMANCE-RUN.md), [clients](../07-reference/SECOND-CLIENT-RUN.md)) |
| 1.5.0 | every year and row of the six budget series | 5,040 values, none different from what a second reader finds in the ministry's files |
| 1.6.0 | the deficit of 2025, the taxes to the end of November 2025, article 18 of the finance law of 2027 | all three answered, the bulletin on the second try |
| 1.7.0 | the energy balance and trade to the end of October 2026, the yearly balance of 2025 | all three answered, the first in 4.5 seconds |
| 1.9.0 | wholesale prices, rain, water alerts, partner trade records, humanitarian datasets, the Central Bank | all answered but the Central Bank, which does not answer from abroad; the program says where it does |
