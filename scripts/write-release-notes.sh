#!/usr/bin/env bash
#
# Write the release notes for a version into a folder, in a size a release page accepts.
#
#   ./scripts/write-release-notes.sh <version> <outdir> [commit]
#
# A GitHub release page takes at most 125,000 characters; `gh release create --notes-file`
# refuses more (#394: the 0.7.0 changelog section alone was 210,266 bytes). So:
#
#   release-notes.md       the file for the release page. The changelog section and the
#                          preamble for a local release when together they fit; otherwise a
#                          short file: what the release is, the files, how it was checked,
#                          and where the full changes are.
#   release-notes-full.md  written only when the short file is used: the whole changelog
#                          section and the preamble. Attach it to the release as a file.
#
# The script fails if the file for the page is still over the limit.

set -euo pipefail

VERSION="${1:?usage: write-release-notes.sh <version> <outdir> [commit]}"
OUT="${2:?usage: write-release-notes.sh <version> <outdir> [commit]}"
COMMIT="${3:-}"
LIMIT=125000

ROOT="${TN_RELEASE_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREAMBLE="$ROOT/.github/release-notes-preamble-local.md"

mkdir -p "$OUT"
BODY="$("$HERE/check-release-tag.sh" "$VERSION" --notes)" || exit 1
FULL="$OUT/release-notes-full.md"
PAGE="$OUT/release-notes.md"

# A full file left by an earlier run into the same folder must not outlive this run.
rm -f "$FULL"

{
  printf '%s\n\n' "$BODY"
  cat "$PREAMBLE"
} > "$PAGE"

chars() { LC_ALL=C.UTF-8 wc -m < "$1" | tr -d ' '; }

if [ "$(chars "$PAGE")" -gt "$LIMIT" ]; then
  FULL_CHARS="$(chars "$PAGE")"
  mv "$PAGE" "$FULL"
  {
    echo "Release v$VERSION of Tunisia Open Data MCP: read-only MCP servers over Tunisian public-data portals."
    echo
    echo "The full list of changes of this version is too long for a release page"
    echo "(${FULL_CHARS} characters; a page takes ${LIMIT}). It is attached as"
    echo "\`release-notes-full.md\`, and it is the \`## v$VERSION\` section of \`CHANGELOG.md\` in the"
    echo "repository at the tag."
    echo
    echo "## The files"
    echo
    echo "- \`tunisia-open-data-mcp-$VERSION-<target>.tar.gz\`: the eight servers for one platform, one archive"
    echo "  per target built and smoke-tested on the release machine (see \`release-manifest.txt\`)."
    echo "- \`SHA256SUMS\` and one \`.sha256\` per archive."
    echo "- \`workspace.cdx.json\` and the per-crate \`*.cdx.json\`: the software bill of materials."
    echo "- \`release-manifest.txt\`: the commit${COMMIT:+ ($COMMIT)}, the gate result, and which targets were built and which were not."
    echo "- \`release-notes-full.md\`: the full notes."
    echo
    echo "## How it was checked"
    echo
    echo "The release was built by \`scripts/release-local.sh\` on a maintainer's machine, after the local gate"
    echo "(\`scripts/ci-local.sh\`) passed on the commit. Every server in each archive was started with no"
    echo "network, answered \`initialize\` and \`tools/list\`, and exited when its input closed."
    echo "\`sha256sum -c --ignore-missing SHA256SUMS\` checks the download (\`shasum -a 256\` in its place on macOS). There is no build-provenance attestation."
    echo
    echo "## Installing"
    echo
    echo "Unpack and put the binaries on \`PATH\`. No runtime dependencies and no API keys. Start with"
    echo "\`tn-opendata-mcp\`. Client configuration is in \`examples/\` and the README. A platform with no"
    echo "archive in this release builds from source: see the README."
  } > "$PAGE"
fi

PAGE_CHARS="$(chars "$PAGE")"
[ "$PAGE_CHARS" -le "$LIMIT" ] || { echo "write-release-notes: $PAGE is $PAGE_CHARS characters, over $LIMIT" >&2; exit 1; }
echo "write-release-notes: $PAGE is $PAGE_CHARS characters (limit $LIMIT)" >&2
