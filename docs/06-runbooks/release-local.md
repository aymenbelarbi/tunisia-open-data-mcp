# Releasing without GitHub Actions

Version 1.0.0 is the first published release. It is built and checked on a maintainer's
machine by one script, `scripts/release-local.sh`. The script publishes nothing: the tag, the
GitHub release and the upload are a separate step, below. `release.yml` and `tag.yml` stay in
the repository for a day when runners are available, but they are not the route of record
(owner decision of 2026-12-13; the gate for ordinary changes is in
[`local-gate.md`](local-gate.md)).

## What this route produces, and what it does not

| Produced | Not produced |
| --- | --- |
| One archive per target that was built **and** smoke-tested on the release machine | An archive for any target that was not both (the manifest lists each, with the reason) |
| `SHA256SUMS` and one `.sha256` per archive | Build-provenance attestations: they need Actions |
| `sbom/workspace.cdx.json`, the merged software bill of materials of the commit, and one document per workspace member | A container image, unless it can be built, run and pushed from this machine; for 1.0.0 none is provided |
| `release-notes.md`, from the version's section of `CHANGELOG.md` | |
| `release-manifest.txt`: commit, gate result, targets built and not built, and whether the run is releasable | |

Platforms: Linux x86_64 (musl, static) is the archive this route builds and can test on a
Linux x86_64 host. Linux ARM (aarch64 musl) is built too, but a plain x86_64 machine cannot
run its binaries, so it is attached only when the release machine can run ARM binaries (for
example with `qemu-user` and binfmt). macOS and Windows have no pre-built archive: they build
from source, and the README says so. No archive is claimed that was not built and smoke-tested.

## Prerequisites

- A clean checkout of the commit to release, with `CHANGELOG.md` holding a `## v<version>`
  section and the workspace `version` in `Cargo.toml` equal to it. The script refuses
  otherwise (`scripts/check-release-tag.sh`).
- Everything `./scripts/ci-local.sh` needs, including `cargo-audit`, `cargo-deny` and
  `cargo-cyclonedx` (`cargo install cargo-cyclonedx --version 0.5.9 --locked`).
- For each target: `rustup target add <target>` and a C compiler for it, because the TLS
  library compiles C. For `x86_64-unknown-linux-musl`, `musl-gcc` (Debian and Ubuntu:
  `musl-tools`); for `aarch64-unknown-linux-musl`, an aarch64 musl cross compiler. A missing
  compiler does not stop the run: that target is recorded as not built, with the compiler
  Cargo could not find.
- `unshare` (util-linux) for the smoke test, which runs with no network. Without it the
  script falls back to a proxy address that refuses every connection and says so.

## The command

```sh
./scripts/release-local.sh 1.0.0                  # writes dist/release-1.0.0/
./scripts/release-local.sh 1.0.0 /path/to/outdir  # the folder must be new or empty
```

In order, each step stopping the run when it fails: the tree is clean; the version matches the
workspace and the changelog; `ci-local.sh` passes every step; each target is built with
`--locked` by `scripts/package-release.sh`; every server binary in each archive starts,
answers `initialize` and `tools/list` over stdio and exits when its input closes (with no
network, so no portal is contacted); `SHA256SUMS` is written and verified; the SBOM is
written; the release notes are written; the manifest is written. It never pushes, tags or
uploads.

Two flags exist for rehearsals: `--skip-gate` and `--targets a,b`. Either makes the manifest
say `releasable: no`. A release is cut from a run without them.

## What to check in the output

Open `release-manifest.txt` in the output folder.

1. `gate:` says `PASSED on <the commit>`, and the commit is the one to be tagged.
2. `releasable:` says `yes`. A real run that came out short exits 1 and says why.
3. `built and smoke-tested:` lists the targets that will be attached, and `not built:` lists
   the rest with the reason. The README's platform table must match the first list.
4. `archives/` holds only the archives of the first list, `SHA256SUMS`, and the checksums.
5. `release-notes.md` begins with the changelog section for the version.

## Publishing

This is the step that cannot be undone, so it is separate and by hand. Tags are never moved.

```sh
git tag -a v1.0.0 -m "v1.0.0 — <date>"     # on the commit the manifest names
git push origin v1.0.0
gh release create v1.0.0 --title v1.0.0 --notes-file dist/release-1.0.0/release-notes.md \
  dist/release-1.0.0/archives/*.tar.gz dist/release-1.0.0/archives/*.sha256 \
  dist/release-1.0.0/archives/SHA256SUMS dist/release-1.0.0/sbom/*.cdx.json \
  dist/release-1.0.0/release-manifest.txt
```

Pushing a tag from some development environments is refused with HTTP 403 (see
`docs/04-ops-reference/RELEASE.md`); push it from a machine with ordinary git access. A tag
pushed while `release.yml` can run will start that workflow as well; it builds a second set of
archives and attestations beside these. If that is not wanted, create the release first and
the tag with it (`gh release create` can create the tag), or disable the workflow for the
push.

## Withdrawing a release

A published tag is never moved or deleted, because someone may already have fetched it. To
withdraw a bad release: mark it a pre-release or delete the GitHub release and its assets
(`gh release delete v1.0.0` keeps the tag), say why in the issue tracker, fix the cause, and
publish the next patch version through this same route. Do not re-upload different files under
the same tag.
