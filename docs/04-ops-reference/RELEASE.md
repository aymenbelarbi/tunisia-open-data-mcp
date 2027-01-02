# Release Guide

This guide is for the person who cuts a release. It says what a release contains, how it is
built and checked, and how a user verifies a download.

A release is not built on GitHub Actions (owner decision of 2026-12-13). A maintainer
builds, checks and packages it on their own machine with
[`scripts/release-local.sh`](../../scripts/release-local.sh), after the local gate
([`../06-runbooks/local-gate.md`](../06-runbooks/local-gate.md)) has passed on the exact
commit. The runbook [`../06-runbooks/release-local.md`](../06-runbooks/release-local.md)
holds the prerequisites, the command, what to check in its output, the publishing step and
how to withdraw a release. Where this guide and the runbook disagree, the runbook decides
([precedence rule](../../CLAUDE.md#precedence-when-documents-disagree)).

Every version from 0.7.0 (2026-12-18) to 1.9.0 (2027-01-01) is cut and built this way. The
release workflow ([`.github/workflows/release.yml`](../../.github/workflows/release.yml)) and
the tag workflow ([`.github/workflows/tag.yml`](../../.github/workflows/tag.yml)) stay in the
repository for the day the owner moves releases to GitHub. They have never run and nothing
here depends on them; see [The workflow route](#the-workflow-route-never-run). The release
workflow has been disabled in the repository's Actions settings since 2026-12-21, so that a
pushed tag starts nothing; `gh workflow enable release.yml` turns it back on (not run here).

## Contents

- [Cutting a release](#cutting-a-release)
- [What a release produces](#what-a-release-produces)
- [Verifying a download](#verifying-a-download)
- [The workflow route (never run)](#the-workflow-route-never-run)
- [Versioning](#versioning)
- [Distribution order](#distribution-order)
- [Announcing](#announcing)
- [The MCP Registry](#the-mcp-registry)

## Cutting a release

![One commit puts the changelog's unreleased entries under the version and sets the version in Cargo.toml. The gate runs on that commit. The release script builds and checks the archives and publishes nothing. If its manifest says the run is releasable, a person tags the commit, pushes the tag and uploads the files by hand, which cannot be undone. If it does not, nothing is published.](../assets/diagrams/release-route.svg)

1. Move `## Unreleased` in `CHANGELOG.md` under a `## v<version> — <date>` heading and set
   `workspace.package.version` in `Cargo.toml` to the same version, in one commit. Rebuild the website in that commit,
   `python3 docs/site/source/build.py`: its pages name the version and its date.
2. Run the gate on that commit: `./scripts/ci-local.sh` ([local-gate.md](../06-runbooks/local-gate.md)).
3. Build and check the release: `./scripts/release-local.sh <version>`. It writes
   `dist/release-<version>/` and publishes nothing.
4. Read `release-manifest.txt` as the runbook says. Tag, push and upload by hand
   ([Publishing](../06-runbooks/release-local.md#publishing)).

To exercise packaging alone, without a release, run the script for one target:

```sh
./scripts/package-release.sh "$(rustc -vV | sed -n 's/host: //p')" 0.0.0-test /tmp/dist
```

Packaging that only runs inside a release gets its first test on the artifact users
download, so run it alone first. `package-release.sh` also calls
`scripts/readme-for-archive.sh` for the archive's `README.md`, so a README the generator
cannot rewrite fails here rather than at the release. After editing the README's fenced
sections, run `cargo test -p tn-conformance --test archive_readme`, which checks what the
fences are for.

## What a release produces

![The release folder holds five things. The archives folder has one archive per target with its checksum, one bundle per server and the list of all checksums. The sbom folder has the bill of materials. Beside them stand the release notes for the page and the manifest, which names the commit, the gate's result and the targets built or not built. Each archive holds every program, the licence, the notices, the deployment guide, the examples and a README.](../assets/diagrams/release-folder.svg)

What the local route produces for a version is listed, with what it does not produce, in
[release-local.md](../06-runbooks/release-local.md#what-this-route-produces-and-what-it-does-not).
In short, the route produces:

- one archive per target that was built and smoke-tested on the release machine;
- `SHA256SUMS`, with one `.sha256` per archive;
- a merged CycloneDX software bill of materials (`sbom/workspace.cdx.json`);
- the release notes and `release-manifest.txt`.

Versions up to 0.14.0 have one archive, Linux x86_64 (musl). 0.15.0 is the first with a Linux
ARM archive as well. The route builds the Linux ARM archive when `cargo-zigbuild` and a zig
are installed, and runs the programs under `qemu-user-static`. Without them it says on the
terminal and in the manifest that no ARM archive was built, and the run stays releasable
([how to get the tools](../06-runbooks/release-local.md#the-linux-arm-archive)). macOS and
Windows build from source. There are no build-provenance attestations and no container image.
From 0.13.0 the local route also packs each server as an MCP Bundle, one `.mcpb` file,
from the programs it has just smoke-tested ([BUNDLES.md](BUNDLES.md)).

| Artifact | Name | Route |
|---|---|---|
| Archive | `tunisia-open-data-mcp-<version>-<target>.tar.gz` (`.zip` for Windows) | local (Linux musl targets); workflow (all targets below) |
| MCP Bundle | `<server>-<version>-<platform>-<processor>.mcpb`, one per server, not signed | local only, Linux x86_64, from 0.13.0 |
| MCP Registry `server.json` | `server-json/<program>/server.json`, one per bundled program, validated offline, not submitted | local only |
| Checksums | `<archive>.sha256`, `<bundle>.sha256` and `SHA256SUMS` | both; bundle checksums local only |
| Software bill of materials | `*.cdx.json` (CycloneDX) | both |
| Container image | `ghcr.io/aymenbelarbi/tunisia-open-data-mcp`, remote mode only | workflow only; none so far |
| Attestations | build provenance, signed through the workflow's OIDC identity | workflow only; none so far |

The workflow builds `x86_64` and `aarch64` for Linux (musl) and macOS, and `x86_64` for
Windows. The local route builds the two Linux musl targets
(`DEFAULT_TARGETS` in `release-local.sh`).

Linux builds use musl and link statically. A static binary runs on whatever Linux the user
has, where a glibc build made on a newer machine refuses to start on an older one, and it lets
the container image be `FROM scratch`.

Each archive carries every server binary plus `LICENSE`, `THIRD-PARTY-NOTICES.txt` (the
notices for the script inside the [table preview](TABLE-PREVIEW.md) page), `DATA-NOTICES.txt`
(the publishers' data some programs hold, each set with its terms), `DEPLOYMENT.md`, the whole of `examples/`, and a `README.md`. `scripts/readme-for-archive.sh` generates that
`README.md` from the repository copy instead of copying it: it drops the sections that only
make sense with a checkout, replaces the install section with one that says what the archive
holds, computes the program list from the tree, and rewrites every archive filename to the
version being built. `tests/conformance/tests/archive_readme.rs` holds the generator to each
of those.

### The container image

The `Dockerfile` builds the remote-mode image from the binaries of a release. The image is
`FROM scratch` plus `LICENSE`, the two notice files and one file of trust anchors. The HTTP client verifies portal chains with the
platform verifier, which reads the system locations, so the `Dockerfile` copies
`/etc/ssl/certs/ca-certificates.crt` from a build stage (`alpine:3.22`, which holds Mozilla's
roots) and sets `SSL_CERT_FILE` to it. The bundle is whatever
that Alpine minor release packaged on the build day and ages with the image. Building a new
image, or bumping the Alpine tag, refreshes it. Certificate verification is never relaxed.

`scripts/smoke-image-trust.sh` checks that the bundle exists at that path, holds a real number
of certificates and is named by `SSL_CERT_FILE`. It does not perform a TLS handshake, because
the image has no client to run one. The workflow runs it before it pushes the image.
`release_image_has_a_trust_store_and_is_smoked_before_push` fails if the `Dockerfile` has no
certificate source, or if the workflow's smoke step is missing or runs after the push. No
image has been published.

On your own machine, `scripts/build-image.sh` builds the image for one or both architectures, from
the source or from the archives of a release, and refuses a program built for the other
architecture. `scripts/test-image.py` then starts it and checks it, documents included. To publish
an image with a local release, which is a step by hand that no script takes:

```sh
docker login ghcr.io --username YOUR-GITHUB-NAME
./scripts/build-image.sh --archives dist --arch amd64,arm64 \
  --image ghcr.io/aymenbelarbi/tunisia-open-data-mcp --version VERSION --push
```

`dist` must hold the two Linux archives of that release, so that the image carries the files the
checksums name. Then make the package public on GitHub, and write its digest into the release's
notes. [The container image](hosting/CONTAINER-IMAGE.md) has the details.

## Verifying a download

```sh
sha256sum -c --ignore-missing SHA256SUMS      # Linux
shasum -a 256 -c --ignore-missing SHA256SUMS  # macOS
```

`--ignore-missing` lets the check pass when you downloaded one archive: `SHA256SUMS` lists them all. The `shasum` line
was run with `shasum` 6.04 on Linux on 2026-12-19 and has not been run on a Mac.

| You have | It shows | It does not show |
|---|---|---|
| The checksum | the archive arrived intact | who built it |
| `release-manifest.txt` | the commit, the gate's result and the targets | a signature |
| The bill of materials | every crate of the tree the archives were built from | |
| An attestation, `gh attestation verify <archive> --repo aymenbelarbi/tunisia-open-data-mcp` | which workflow built it, from which commit | a release of the local route has none, and the command fails on it |

`release-local.sh` writes the bill of materials from the commit it builds. In the workflow every job after `verify`
checks out the ref that `verify` resolved (`every_release_checkout_uses_the_resolved_ref` fails if one omits it).

## The workflow route (never run)

Nothing in this section has been exercised: no runner has executed `tag.yml` or
`release.yml`. What is proven is that the guards hold and the YAML parses, not a real run.
Do a dry run first to find out whether the workflow still works. The release workflow is
disabled, so enable it for the run (`gh workflow enable release.yml`).
`workflow_dispatch` with `publish` left off takes a version and runs `verify`, `build` and
`sbom` while skipping `publish` and `image`. It is the only way to exercise a release build
without minting a release.

### Tagging

A tag is permanent the moment it exists: tags are never moved. `tag.yml`, dispatched with a
version (no leading `v`), creates and pushes the tag with `GITHUB_TOKEN`. It refuses a
version that does not match `Cargo.toml` and a tag that already exists. It does not start
`release.yml`, because GitHub does not run workflows for events that token creates. The next
step is a manual dispatch, which the last step of `tag.yml` prints:

```sh
gh workflow run release.yml -f version=1.0.0 -f publish=true
```

`version` takes no leading `v`. A tag pushed by hand from a maintainer's machine behaves
differently: that push uses the maintainer's credentials and does start `release.yml`. A
dispatch step at the end of `tag.yml`, or tagging inside `release.yml`, are not implemented.
If one is added, the conformance test `release_runbook_matches_the_tag_workflow` obliges this
paragraph to change with it.

### Publishing from a dispatch

`workflow_dispatch` takes `publish`, off by default. Turned on, it resolves the ref to
`v<version>` and checks that tag out, so what is verified, built, packaged and attested is the
tag's tree and not whatever the default branch holds. If the tag does not exist the checkout
fails, which is the existence check. The version, the tag name and the publish decision are
resolved once, in `verify`, and every job downstream reads that answer;
`tests/conformance/tests/release_tag.rs` fails if any job derives them elsewhere.

### Pushing a tag can be refused with HTTP 403

Some development environments refuse a tag push. Measured on 2026-08-20 by trying it:

| Operation | Result |
|---|---|
| push a commit to an existing branch | succeeds |
| create a new branch | succeeds |
| create a tag | 403 |
| delete a ref | 403 |

The same endpoint, method and credentials allow the first two and refuse the last two, so
something reads the refspec in the request and refuses tag creates and ref deletes. That
points at a tag-protection rule or a GitHub App permission, visible only in settings. Treat
the refusal as a deliberate guardrail on agent-created refs and do not route around it: push
the tag from a machine with ordinary git access, as the runbook says. `git push --dry-run`
is no evidence either way, because it never sends the request that carries the ref update.

### Action versions

The actions in `release.yml` were moved to their current major versions on 2026-12-19 on the
strength of their release notes alone. No runner executed the workflow with them.

| Action | From | To | What the release notes and the action's manifest say |
|---|---|---|---|
| `actions/attest-build-provenance` | v2 | v4 | The inputs used here (`subject-path`, `subject-name`, `subject-digest`, `push-to-registry`) are still there. From version 4 it is a wrapper around `actions/attest`. |
| `actions/attest-sbom` | v2 | v4 | `subject-path` and `sbom-path` are still there. Deprecated from version 4.0.0 in favour of `actions/attest`; it keeps working as a wrapper "for some period of time". |
| `docker/login-action` | v3 | v4 | `registry`, `username` and `password` are still there. Runs on Node 24 and needs Actions Runner v2.327.1 or later. |
| `docker/setup-buildx-action` | v3 | v4 | Version 4.0.0 removes deprecated inputs and outputs. This workflow passes it no input and reads none of its outputs. |
| `docker/setup-qemu-action` | v3 | v4 | No change marked as breaking. Node 24, same runner requirement. |
| `docker/build-push-action` | v6 | v7 | Version 7.0.0 removes the `DOCKER_BUILD_NO_SUMMARY` and `DOCKER_BUILD_EXPORT_RETENTION_DAYS` variables, which this workflow never set. |

Two things are left for the first real run:

- Check the attestations. `gh attestation verify` on one archive and on the image proves that
  the two wrapper actions still sign what this guide says they sign.
- Move the SBOM attestation to `actions/attest`. The release notes say its inputs are
  compatible; that has not been tried here.

## Versioning

Versions are semantic, and the tool surface is the public API: a rename or a newly required
input is breaking. The full table, including the case of adding an enum variant, is in
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md).

Breaking changes need a migration note in `CHANGELOG.md` giving the old name, the new name
and the argument mapping, and at least one minor release in which both work.

No version below 1.0.0 was published. `CHANGELOG.md` has a section for each of 0.7.0 to
0.17.0 and names 0.1.0 to 0.6.0 in its last section, `## Earlier versions`; their notes stay
readable in git history. The first published release is 1.0.0.

## Distribution order

| Order | Way | Why |
|---|---|---|
| 1 | Native binaries | local stdio with nothing else to install |
| 2 | Building from source with Rust | the platforms with no archive |
| 3 | A container image | remote mode only: between a desktop client and its server it adds a process and nothing else. None is published |
| 4 | Homebrew and Winget | only if adoption justifies the upkeep: a package two releases behind is worse than a link |

## Announcing

State support changes plainly when you announce a release: the protocol version, the platforms, and anything
removed. A user finds a target that a release drops without saying so by failing to upgrade.

## The MCP Registry

The release route writes a `server.json` for each bundled program and does not submit it
([BUNDLES.md](BUNDLES.md#the-mcp-registry-entry)). Listing is an owner action, after the
release is public:

1. Publish the release with the bundles attached, so that the addresses in each
   `server.json` exist. The repository is public since 2026-12-21.
2. Confirm the namespace `io.github.aymenbelarbi/` (it must be the owner's GitHub account).
3. Sign in to the registry with the registry's publisher tool using that GitHub account, and
   publish each `server.json`. Follow the registry's current documentation for the command.
