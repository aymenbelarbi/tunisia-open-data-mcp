# Release Guide

How a release is cut, what it produces, and how someone verifies it.

Implemented in [`.github/workflows/release.yml`](../../.github/workflows/release.yml)
and [`scripts/package-release.sh`](../../scripts/package-release.sh).

## Cutting a release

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

### The tag-ref 403, and its state today

**Re-measured 2026-08-20: the transport-level block is gone.**

```
$ git push --dry-run --porcelain origin refs/tags/v0.4.0
*	refs/tags/v0.4.0:refs/tags/v0.4.0	[new tag]        # exit 0
```

Stated precisely, because the precision is the whole value of the measurement.
A dry run completes the `git-receive-pack` handshake and reports what the
server said it would do with the ref. That handshake is **exactly where the 403
used to land** — at the transport layer, before any ref negotiation — so its
completing is real evidence that the block has lifted. What a dry run cannot
tell you is whether a server-side tag-protection rule would reject the actual
update, because those run on the real receive. And the *delete* case recorded
below was not re-measured, because deleting a ref is destructive.

What was measured on **2026-08-16**, and is kept because it is what three
prepared versions were held back by: pushing a commit to an existing branch
succeeded, creating a new branch succeeded, creating a tag returned **HTTP
403**, and deleting any ref returned 403 too. A host- or network-level rule
could not tell those apart — same request, same endpoint — so something read
the refspec.

Four versions were prepared without publishing: `v0.1.0`, `v0.2.0`, `v0.3.0`
and `v0.4.0`. `v0.2.0` was never tagged even locally.

`.github/workflows/tag.yml` was written for that case, and it is now the *more*
blocked of the two routes: it needs an Actions runner, and none has been
allocated to this repository since 2026-08-06. Pushing the tag directly is
worth trying first. Dispatch it with the version
(no leading `v`) and it creates and pushes the tag with `GITHUB_TOKEN`, which
the proxy is not in the path of. It refuses two things, both because a tag is
permanent the moment it exists:

- a version that does not match `Cargo.toml`, since the archive names, container
  tag and release title all derive from it;
- a tag that already exists, because moving one leaves anyone who already pulled
  its artifacts holding something the tag no longer points at.

It creates the tag and stops. `release.yml` takes over from the push, exactly as
it would for a tag pushed by hand.

**Untested as of 2026-08-15.** Its first dispatch never reached a runner —
`runner_id: 0`, zero billable milliseconds, and every other workflow on the
repository failing the same way within five seconds. That is Actions refusing to
allocate at the account level, not a fault in the workflow, but it does mean the
design has not been exercised. Check billing before assuming otherwise.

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

**Not yet exercised.** Like everything else in this file, this path needs a
runner, and none has been allocated since 2026-08-06. What is proven is that the
guards hold and the YAML parses; what is not proven is a real run.

## What a release produces

| Artifact | Notes |
|---|---|
| `tn-gov-data-mcp-<version>-<target>.tar.gz` | Linux and macOS, all eight binaries |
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

Each archive carries the binaries plus `LICENSE`, `README.md`, `DEPLOYMENT.md`
and the whole of `examples/`, so it is installable without going back to the
repository.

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

## Announcing

State support changes plainly: which protocol version, which platforms, and
anything removed. A release that quietly drops a target is a release someone
discovers by failing to upgrade.
