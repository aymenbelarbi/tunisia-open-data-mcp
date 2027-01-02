#!/usr/bin/env bash
#
# Build and archive the release binaries for one target.
#
# A script rather than inline workflow steps, for one reason: this can be run
# locally. Packaging logic that only ever executes inside a tagged CI run is
# logic whose first execution is also its first test, on the artifact users
# download.
#
#   ./scripts/package-release.sh x86_64-unknown-linux-musl 0.1.0 dist
#
# Produces dist/tunisia-open-data-mcp-<version>-<target>.{tar.gz|zip} containing every
# server binary, and a matching .sha256.

set -euo pipefail

TARGET="${1:?usage: package-release.sh <target> <version> [outdir]}"
VERSION="${2:?usage: package-release.sh <target> <version> [outdir]}"
OUTDIR="${3:-dist}"

# Every server crate ships. Read from `servers/*/Cargo.toml` rather than from a
# list kept here by hand, and rather than from a glob over `target/release`.
#
# Both of the alternatives have bitten. Globbing build output picks up build
# scripts and test harnesses, and would ship whatever an earlier `cargo test`
# left lying around — which is why the list existed. But the hand-written list
# said seven for the whole of M5: `tn-interieur-mcp` was built, documented and
# merged, and would have been absent from every archive of every release, with
# nothing failing to say so. The archive would simply have been correct-looking
# and one server short.
#
# Reading the package names out of the source tree keeps the property that made
# the list right — only real server crates ship, never stray build artifacts —
# and removes the one that made it wrong.
mapfile -t BINARIES < <(
  for manifest in servers/*/Cargo.toml; do
    # First `name =` in the manifest is the package name; the `[[bin]]` sections,
    # if any, come later.
    sed -n 's/^name[[:space:]]*=[[:space:]]*"\(.*\)"/\1/p' "$manifest" | head -1
  done | sort
)

if (( ${#BINARIES[@]} == 0 )); then
  echo "error: no server crates found under servers/ — refusing to build an empty release" >&2
  exit 1
fi

# A server directory that yields no package name would silently drop a binary,
# which is the failure this whole block exists to prevent.
expected=$(find servers -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
if (( ${#BINARIES[@]} != expected )); then
  echo "error: ${expected} directories under servers/ but ${#BINARIES[@]} package names read" >&2
  printf 'error:   read: %s\n' "${BINARIES[*]}" >&2
  exit 1
fi

case "$TARGET" in
  *windows*) EXT=".exe" ;;
  *)         EXT="" ;;
esac

NAME="tunisia-open-data-mcp-${VERSION}-${TARGET}"
STAGE="${OUTDIR}/${NAME}"

# shellcheck source=zig-tools.sh
. "$(dirname "${BASH_SOURCE[0]}")/zig-tools.sh"
BUILD=(cargo build)
if needs_zig_build "$TARGET"; then
  # Linux ARM from another architecture: zig is the C compiler and linker.
  if zig_tools_check; then
    BUILD=(cargo zigbuild)
  else
    echo "error: ${TARGET} cannot be built on this machine: ${ZIG_TOOLS_MISSING} not found" >&2
    exit 1
  fi
fi

echo "==> Building ${#BINARIES[@]} binaries for ${TARGET} with: ${BUILD[*]}"
"${BUILD[@]}" --release --locked --target "$TARGET" \
  $(printf -- '--bin %s ' "${BINARIES[@]}")

echo "==> Staging"
rm -rf "$STAGE"
mkdir -p "$STAGE"

for binary in "${BINARIES[@]}"; do
  from="${CARGO_TARGET_DIR:-target}/${TARGET}/release/${binary}${EXT}"
  if [[ ! -f "$from" ]]; then
    # Fail loudly. A missing binary that produced a smaller archive would ship
    # and only be noticed by whoever tried to run the one that vanished.
    echo "error: ${from} was not produced" >&2
    exit 1
  fi
  cp "$from" "$STAGE/"
done

# Enough to install from the archive alone, without going back to the repo.
#
# The README is rewritten rather than copied. The repository copy tells the
# reader to check whether the release page is published yet — right where it is
# written, wrong everywhere it is read from inside an archive. See
# `readme-for-archive.sh` for what that cost and why a disclaimer was not enough.
cp LICENSE "$STAGE/"
# The table preview page holds one third-party script (ADR-0014); its notices travel with
# every copy of the programs.
cp crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt "$STAGE/"
# Some programs hold data of a publisher; its notices travel the same way.
cp DATA-NOTICES.txt "$STAGE/"
"$(dirname "${BASH_SOURCE[0]}")/readme-for-archive.sh" "$VERSION" > "$STAGE/README.md"
cp docs/04-ops-reference/DEPLOYMENT.md "$STAGE/"
# Only what Git tracks. A maintainer who tried a deployment from this folder has tokens in it,
# which Git ignores and a plain copy would ship.
git ls-files -z -- examples | tar --null -cf - -T - | tar -xf - -C "$STAGE"
# The archive README embeds these images by the path docs/assets/diagrams/<name>.svg.
mkdir -p "$STAGE/docs/assets/diagrams"
cp docs/assets/diagrams/*.svg "$STAGE/docs/assets/diagrams/"

echo "==> Archiving"
mkdir -p "$OUTDIR"
if [[ "$TARGET" == *windows* ]]; then
  ARCHIVE="${OUTDIR}/${NAME}.zip"
  rm -f "$ARCHIVE"
  # `-j` would flatten the tree; the directory prefix is what stops the archive
  # scattering every binary into whatever directory it is opened in.
  (cd "$OUTDIR" && 7z a -tzip "${NAME}.zip" "${NAME}" >/dev/null)
else
  ARCHIVE="${OUTDIR}/${NAME}.tar.gz"
  rm -f "$ARCHIVE"
  tar --create --gzip --file "$ARCHIVE" --directory "$OUTDIR" "$NAME"
fi

echo "==> Checksum"
# sha256sum on Linux, shasum on macOS. Written next to the archive with a bare
# filename inside, so `sha256sum -c` works from the download directory.
(
  cd "$OUTDIR"
  base="$(basename "$ARCHIVE")"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$base" > "${base}.sha256"
  else
    shasum -a 256 "$base" > "${base}.sha256"
  fi
)

rm -rf "$STAGE"
echo "==> ${ARCHIVE}"
ls -l "$ARCHIVE" "${ARCHIVE}.sha256"
