#!/usr/bin/env bash
#
# Rewrite README.md for the copy that ships *inside* a release archive.
#
#   ./scripts/readme-for-archive.sh 0.4.0 > README.md
#
# # Why this exists
#
# `package-release.sh` copies the repository README into every archive, and the
# repository README describes a repository where **no release has been
# published**. That is true where it is written and false everywhere it is read:
# a reader who downloaded `tn-gov-data-mcp-0.4.0-…tar.gz`, unpacked it and opened
# the README was told that the version was still awaiting its tag, that the
# Releases page was empty, and that building from source was the way in.
#
# An earlier attempt to fix this added one sentence to the status block — "if you
# are reading this inside a downloaded archive, the tag was pushed from
# elsewhere". It hedged the paragraph it sat in and nothing else, leaving the
# status line, the "Releases page is empty" sentence and the Option A heading
# contradicting the artifact with no qualification at all. A disclaimer is the
# wrong shape for this: the statements are not uncertain, they are conditional on
# something the packaging step already knows.
#
# So the packaging step substitutes them. The regions are delimited by HTML
# comments in README.md rather than matched as prose, because prose gets
# reworded and a substitution that silently stops matching would restore the
# original defect without failing.
#
# `tests/conformance/tests/archive_readme.rs` drives this file and asserts the
# result carries none of the repository-only claims.

set -euo pipefail

VERSION="${1:?usage: readme-for-archive.sh <version> [readme-path]}"
README="${2:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/README.md}"

die() {
  echo "readme-for-archive: $*" >&2
  exit 1
}

for marker in release-status release-option-a; do
  grep -q "<!-- ${marker}:start -->" "$README" ||
    die "README.md has no '<!-- ${marker}:start -->' marker — the substitution would \
silently do nothing and ship the repository text"
  grep -q "<!-- ${marker}:end -->" "$README" ||
    die "README.md has no '<!-- ${marker}:end -->' marker"
done

# `awk` rather than `sed`: the replacement spans lines and contains characters
# (`&`, `/`, backslashes) that sed would interpret in the replacement text.
awk -v version="$VERSION" '
  /<!-- release-status:start -->/ {
    print "> **This is release v" version " of the Tunisia government open-data MCP servers.**"
    print "> Eight server programs, **twenty-five tools**, seven portals. You are reading the"
    print "> README bundled with the archive; the repository version of this file describes"
    print "> the state of development instead."
    print ">"
    print "> **Verify what you downloaded** before installing it — see § 2. Each archive"
    print "> carries every binary listed in § 3 and needs nothing else installed."
    print ">"
    print "> For measured, dated evidence about every portal this talks to, see"
    print "> `docs/07-reference/RECON-2026-08.md` in the repository."
    skipping = 1
    next
  }
  /<!-- release-status:end -->/ { skipping = 0; next }
  /<!-- release-option-a:start -->/ {
    print "### Option A — download a pre-built binary *(recommended)*"
    skipping = 1
    next
  }
  /<!-- release-option-a:end -->/ { skipping = 0; next }
  !skipping { print }
' "$README"
