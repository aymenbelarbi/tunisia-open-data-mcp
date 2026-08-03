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
# Produces dist/tn-gov-data-mcp-<version>-<target>.{tar.gz|zip} containing every
# server binary, and a matching .sha256.

set -euo pipefail

TARGET="${1:?usage: package-release.sh <target> <version> [outdir]}"
VERSION="${2:?usage: package-release.sh <target> <version> [outdir]}"
OUTDIR="${3:-dist}"

# The seven binaries. Listed rather than globbed: a glob over target/release
# picks up build scripts and test harnesses, and would silently ship whatever
# happened to be lying there from an earlier `cargo test`.
BINARIES=(
  tn-opendata-mcp
  tn-datagovtn-mcp
  tn-agridata-mcp
  tn-openculture-mcp
  tn-transport-mcp
  tn-ins-mcp
  tn-environnement-mcp
)

case "$TARGET" in
  *windows*) EXT=".exe" ;;
  *)         EXT="" ;;
esac

NAME="tn-gov-data-mcp-${VERSION}-${TARGET}"
STAGE="${OUTDIR}/${NAME}"

echo "==> Building ${#BINARIES[@]} binaries for ${TARGET}"
cargo build --release --locked --target "$TARGET" \
  $(printf -- '--bin %s ' "${BINARIES[@]}")

echo "==> Staging"
rm -rf "$STAGE"
mkdir -p "$STAGE"

for binary in "${BINARIES[@]}"; do
  from="target/${TARGET}/release/${binary}${EXT}"
  if [[ ! -f "$from" ]]; then
    # Fail loudly. A missing binary that produced a smaller archive would ship
    # and only be noticed by whoever tried to run the one that vanished.
    echo "error: ${from} was not produced" >&2
    exit 1
  fi
  cp "$from" "$STAGE/"
done

# Enough to install from the archive alone, without going back to the repo.
cp LICENSE README.md "$STAGE/"
cp docs/04-ops-reference/DEPLOYMENT.md "$STAGE/"
cp -r examples "$STAGE/examples"

echo "==> Archiving"
mkdir -p "$OUTDIR"
if [[ "$TARGET" == *windows* ]]; then
  ARCHIVE="${OUTDIR}/${NAME}.zip"
  rm -f "$ARCHIVE"
  # `-j` would flatten the tree; the directory prefix is what stops the archive
  # scattering seven binaries into whatever directory it is opened in.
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
