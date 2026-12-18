# Release Guide

How a release is cut, what it produces, and how someone verifies it.

Implemented in [`.github/workflows/release.yml`](../../.github/workflows/release.yml)
and [`scripts/package-release.sh`](../../scripts/package-release.sh).

## The route of record: building a release locally

GitHub Actions is not counted on (owner decision of 2026-12-13), so a release is built, checked and
packaged on a maintainer's machine by `scripts/release-local.sh <version>`, which publishes nothing.
The runbook is [`../06-runbooks/release-local.md`](../06-runbooks/release-local.md): prerequisites,
the command, what to check in its output, the publishing step and how to withdraw a release. The
workflow route below stays in the repository for a day when runners are available; where the two
disagree, the runbook decides. What the local route does not produce, because it needs Actions, is
build-provenance attestations (the `gh attestation verify` lines in this guide apply only to a
release built by `release.yml`) and a container image.

## Cutting a release (the workflow route)

```sh
# 1. Version and changelog, in one commit.
$EDITOR CHANGELOG.md          # move Unreleased under a version heading
$EDITOR Cargo.toml            # workspace.package.version
cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings
git push origin main

# 2. Tag. The tag is what triggers everything.
git tag -a v0.4.0 -m "v0.4.0" && git push origin v0.4.0
```

Everything after the tag push is automatic.

### The tag-ref 403 — still there, and why a dry run says otherwise

**Measured 2026-08-20, by actually trying it.** Pushing `v0.5.0` was refused:

```
$ git push origin refs/tags/v0.5.0
error: RPC failed; HTTP 403 curl 22 The requested URL returned error: 403
fatal: the remote end hung up unexpectedly
```

Nothing landed — `git ls-remote --tags origin` is still empty. Branch pushes to `main`
continue to succeed.

**`git push --dry-run` is not evidence about this, and reporting it as such was a mistake
made earlier the same day.** The two paths issue different requests:

| | Requests | Result |
|---|---|---|
| `git push --dry-run origin refs/tags/v0.5.0` | `GET /info/refs?service=git-receive-pack` | **200 OK**, prints `[new tag]`, exits 0 |
| `git push origin refs/tags/v0.5.0` | the same `GET`, then `POST /git-receive-pack` | GET **200**, POST **403 Forbidden** |

A dry run performs the ref advertisement and then computes locally what *would* happen. It
**never sends the POST that carries the ref update** — which is the request that is
refused. So it reports success on a push that cannot happen, and it would do so no matter
how firmly the tag were protected.

Do not use `--dry-run` to test whether a ref may be pushed here. It answers a different
question.

**The ref-delete case was re-measured too, on 2026-08-20**, by deleting a branch that was
provably safe to lose — `tmp-ref-probe`, a leftover probe branch whose only commit is an
ancestor of `main`:

```
$ git push origin --delete tmp-ref-probe
error: RPC failed; HTTP 403 curl 22 The requested URL returned error: 403
```

So the whole 2026-08-16 measurement now stands re-confirmed, and the four cases together
are what makes the inference:

| Operation | Result |
|---|---|
| push a commit to an existing branch | **succeeds** |
| create a new branch | **succeeds** |
| create a tag | **403** |
| delete a ref | **403** |

A host- or network-level rule could not tell those apart — same endpoint, same method, same
credentials — so something reads the refspec inside the POST body and allows branch updates
while refusing tag creates and ref deletes. That points at a repository tag-protection rule
or a GitHub App `contents` permission, both visible only in settings. Treat it as a
deliberate guardrail on agent-created refs rather than a fault, and do not route around it.

Six versions have now been prepared without publishing: `v0.1.0`, `v0.2.0`, `v0.3.0`,
`v0.4.0`, `v0.5.0` and `v0.6.0`. **The remote has no tags at all.**

`v0.6.0` was cut on 2026-09-03 for the same reason as the five before it: the changelog's
`## Unreleased` section had grown to a release's worth of work — fifty-nine entries — and a
section that large stops being readable as a set of notes. Cutting it is a documentation act
here, not a shipping one. Nothing was tagged and nothing was built.

Only `v0.5.0` is still tagged locally; `v0.6.0` was never tagged at all. **Three** local tags were deleted on 2026-08-20 —
`v0.1.0`, `v0.3.0` and `v0.4.0`; `v0.2.0` was never tagged, so there was nothing to delete.
They named commits whose release notes no longer describe the tree, they were on no remote,
and their only remaining effect was to make `check-release-tag.sh` refuse those versions
under its "tags are not moved" rule. Nothing was lost — every commit they pointed at is an
ancestor of `main`, which is what was checked before deleting them.

If one of those versions ever needs to ship, tag it again from the commit rather than
treating the deleted local tag as a record.

`.github/workflows/tag.yml` exists for that case: dispatch it with the version (no leading
`v`) and it creates and pushes the tag with `GITHUB_TOKEN`, which the refusing path is not
in front of.

**It has never executed.** It needs an Actions runner, and runner availability has changed
four times: absent from 2026-08-06, back for 2026-09-03 to 2026-09-07, absent again by
2026-09-14, and allocated every week since 2026-10-05 (#49, closed 2026-11-27). The
workflow was not dispatched in either window that had runners, so it is untested for a
reason that is nobody's shortage. Which state holds today is in the Actions tab, not here;
this file stopped carrying a date for it after the last one stayed false for seven weeks.

The workflow refuses two things, both because a tag is permanent the moment it exists:

- a version that does not match `Cargo.toml`, since the archive names, container
  tag and release title all derive from it;
- a tag that already exists, because moving one leaves anyone who already pulled
  its artifacts holding something the tag no longer points at.

It creates the tag and stops. **It does not start `release.yml`.** The push is made
with the job's `GITHUB_TOKEN`, and GitHub does not run workflows for events that token
creates, so a tag made this way builds nothing by itself. The next step is the manual
dispatch described under "When the tag exists but its run never happened" below:

```sh
gh workflow run release.yml -f version=1.0.0 -f publish=true
```

(`version` without the leading `v`; the same input the tag workflow took.) The last
step of `tag.yml` prints this command. A tag pushed by hand from a maintainer's machine
is different: that push is made with the maintainer's credentials and does start
`release.yml` on its own.

This two-step route is the cautious choice while the owner has not decided otherwise
(owner decision 7 in #68). The alternatives are a dispatch step at the end of `tag.yml`
(needs `actions: write` on the tag job, and a failure there leaves a tag with no build),
or folding tagging into `release.yml`. Neither is implemented. If a dispatch step is
added later, the conformance test `release_runbook_matches_the_tag_workflow` obliges
this paragraph to change with it.

**Untested as of 2026-08-15.** Its first dispatch never reached a runner —
`runner_id: 0`, zero billable milliseconds, and every other workflow on the
repository failing the same way within five seconds. That is Actions refusing to
allocate at the account level, not a fault in the workflow, but it does mean the
design has not been exercised. Check billing before assuming otherwise.

**Still untested on 2026-12-07.** Runners were allocated between 2026-09-03 and
2026-09-07, and every week since 2026-10-05, and nobody has dispatched this workflow, so the
gap is not attributable to a shortage. The first release, 1.0.0, was cut on 2026-12-18 by
the local route in [`release-local.md`](../06-runbooks/release-local.md) and not by this
workflow, which stays unexercised.

**Dry run first if the workflow itself changed.** `workflow_dispatch` with
`publish` left off takes a version and runs `verify`, `build` and `sbom` while
skipping `publish` and `image`. That is the only way to exercise a release build
without minting a release, and a tag is permanent in a way a failed run is not.

### When the tag exists but its run never happened

`publish` and `image` used to fire on a tag ref and nothing else. That is right
while runners exist and a trap while they do not: the tag's one push-triggered
run dies within seconds, GitHub's only recovery is re-running that run, and
re-run eligibility expires. The tag is permanent and tags are never moved, so
the release became unreachable by any route — which is the state three prepared
versions are in.

So `workflow_dispatch` also takes **`publish`**, off by default. Turned on, it
publishes for real:

```sh
# In the Actions tab: Release → Run workflow → version 0.5.0, publish ✔
```

It resolves the ref to `v<version>` and **checks that tag out**, so what is
verified, built, packaged and attested is the tag's tree rather than whatever
the default branch holds. If the tag does not exist the checkout fails, which is
the existence check — there is no separate one to fall out of step with it.

The version, the tag name and the publish decision are resolved **once**, in
`verify`, and every job downstream reads that answer. `GITHUB_REF_NAME` is not
consulted below that point, because on a dispatch it names the branch: a job
still deriving the version from it would have asked `gh release create main` and
pushed `ghcr.io/…:main`, on the one path that only ever runs when something has
already gone wrong. `tests/conformance/tests/release_tag.rs` fails if any of
that is undone.

**Not yet exercised.** Like everything else in this file, this path needs a runner and a
tag, and no tag exists yet. What is proven is that the guards hold and the YAML parses; what
is not proven is a real run.

## What a release produces

| Artifact | Notes |
|---|---|
| `tn-gov-data-mcp-<version>-<target>.tar.gz` | Linux and macOS, every binary the workspace builds |
| `tn-gov-data-mcp-<version>-<target>.zip` | Windows |
| `<archive>.sha256` and `SHA256SUMS` | Per-archive and combined |
| `*.cdx.json` | CycloneDX SBOM |
| `ghcr.io/aymenbelarbi/tn-gov-data-mcp` | Multi-arch image, remote mode only |

Targets: `x86_64` and `aarch64` for Linux (musl) and macOS, `x86_64` for
Windows.

**Linux builds are musl, not glibc.** A statically linked binary runs on
whatever Linux the user has; a glibc build made on the runner refuses to start
on anything older than the runner, which defeats the point of shipping a binary
at all. It is also what lets the container image be `FROM scratch`.

**The image carries a trust store.** `FROM scratch` has no certificates, and the HTTP
client verifies portal chains with the platform verifier, which reads the system
locations. The `Dockerfile` therefore copies `/etc/ssl/certs/ca-certificates.crt` from a
build stage (`alpine:3.22` with `ca-certificates`, Mozilla's roots) and sets
`SSL_CERT_FILE` to it. Provenance: the bundle is whatever that Alpine minor release
packaged on the build day, so it is part of the attested image and ages with it; it is
refreshed by cutting a new release (or bumping the Alpine tag). Certificate verification
is never relaxed. Before the push, the `image` job builds the image for the runner,
loads it and runs `scripts/smoke-image-trust.sh`, which checks that the bundle exists
at that path, holds a real number of certificates and is named by `SSL_CERT_FILE`. It
does not perform a TLS handshake: the image has no client to run one, and no portal is
contacted. `release_image_has_a_trust_store_and_is_smoked_before_push` fails if the
`Dockerfile` has no certificate source or the smoke step is missing or after the push.

Each archive carries the binaries plus `LICENSE`, `DEPLOYMENT.md`, the whole of
`examples/`, and a `README.md` that `scripts/readme-for-archive.sh` generates from the
repository copy rather than copies: the sections that only make sense with a checkout
are dropped, the install section is replaced by one that says what the archive holds, the
program list is computed from the tree rather than typed, and every archive filename is
rewritten to the version being built. `tests/conformance/tests/archive_readme.rs` holds
the generator to each of those. So the archive is installable without going back to the
repository — and without being told, by its own README, that it does not exist.

## Signing and provenance

Keyless, through the workflow's OIDC identity — there is no signing key for us
to lose, leak or rotate.

```sh
gh attestation verify <archive> --repo aymenbelarbi/tn-gov-data-mcp
sha256sum -c SHA256SUMS
```

Both are published because they answer different questions. Provenance says
*which workflow, from which commit* built this. The checksum says *this arrived
intact*. Neither substitutes for the other.

The SBOM is attested against the archives too, so "what is in this binary" is
answerable without trusting a separate download.

Every job after `verify` checks out the ref that `verify` resolved (the tag on a
publishing run, the default branch on a dry run), the `sbom` job included, so the
SBOM describes the tree the archives were built from. A conformance test
(`every_release_checkout_uses_the_resolved_ref`) fails if a checkout in
`release.yml` omits it.

## Versioning

Semantic, with **the tool surface treated as the public API** — a rename or a
newly required input is breaking. The full table, including the awkward case of
adding an enum variant, is in [`COMPATIBILITY.md`](COMPATIBILITY.md).

Breaking changes need a migration note in `CHANGELOG.md` giving the old name,
the new name and the argument mapping, and at least one minor release in which
both work.

## Distribution order

1. **Native binaries** — first, because they make local stdio trivial and remove
   every runtime dependency.
2. **`cargo install`** — for people who already have a Rust toolchain.
3. **OCI image** — for remote mode. Not useful locally: a container between a
   desktop client and its stdio server adds a process boundary for nothing.
4. **Homebrew and Winget** — only if adoption justifies the maintenance. A
   package that lags two releases behind is worse than a download link.

## Before tagging

The workflow re-runs everything anyway — a tag can point at a commit that never
went through a pull request, so "CI passed on main" is not the same statement as
"this artifact came from a green tree". Locally:

```sh
cargo test --workspace
cargo test --workspace --doc
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
./scripts/check-docs.sh
./scripts/package-release.sh "$(rustc -vV | sed -n 's/host: //p')" 0.0.0-test /tmp/dist
```

The last line matters. Packaging that only ever runs inside a tagged release is
packaging whose first execution is also its first test, on the artifact users
download.

It is also where `scripts/readme-for-archive.sh` runs — `package-release.sh` calls it
for the archive's `README.md` — so a README the generator cannot rewrite fails here
rather than on the tag. The `cargo test --workspace` line already covers
`tests/conformance/tests/archive_readme.rs`, which checks the generator's output against
the repository copy; after editing the README's fenced sections, run
`cargo test -p tn-conformance --test archive_readme` on its own, since that is the suite
that knows what the fences are for.

## Announcing

State support changes plainly: which protocol version, which platforms, and
anything removed. A release that quietly drops a target is a release someone
discovers by failing to upgrade.
