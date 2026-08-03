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

# 2. Tag. The tag is what triggers everything.
git tag -a v0.2.0 -m "v0.2.0"
git push origin main v0.2.0
```

Everything after the tag push is automatic.

**Dry run first if the workflow itself changed.** `workflow_dispatch` takes a
version and runs `verify`, `build` and `sbom` while skipping `publish` and
`image`. That is the only way to exercise a release build without minting a
release, and a tag is permanent in a way a failed run is not.

## What a release produces

| Artifact | Notes |
|---|---|
| `tn-gov-data-mcp-<version>-<target>.tar.gz` | Linux and macOS, all seven binaries |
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
