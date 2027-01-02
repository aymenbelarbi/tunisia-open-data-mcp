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
# a reader who downloaded the archive of version 0.4.0, unpacked it and opened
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
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
README="${2:-${ROOT}/README.md}"

die() {
  echo "readme-for-archive: $*" >&2
  exit 1
}

# Counted from the tree, not typed here.
#
# The first version of this block printed "Eight server programs, **twenty-five
# tools**, seven portals" as a literal — a hard-coded server count in a
# packaging file, written in the same change that removed one from
# `package-release.sh`. Neither documentation guard covers a shell script, so a
# ninth server would have produced an archive holding nine binaries whose own
# README said eight, with only the *repository* README failing the build.
#
# Digits rather than spelled numerals: `protocol.rs` already owns the one
# speller in this repo and its doc comment records the two ways it has been got
# wrong. A second one in awk is a divergence waiting to happen, and the count
# guards check digits as well as words.
SERVERS=$(find "${ROOT}/servers" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
TOOLS=$(grep -cvE '^[[:space:]]*(#|$)' "${ROOT}/tests/conformance/golden/tool-surface.txt")
[ "${SERVERS:-0}" -gt 0 ] || die "no server directories found — refusing to write a README claiming none"
[ "${TOOLS:-0}" -gt 0 ] || die "no tools found in tool-surface.txt"

for marker in release-status release-option-a launch-film; do
  grep -q "<!-- ${marker}:start -->" "$README" ||
    die "README.md has no '<!-- ${marker}:start -->' marker — the substitution would \
silently do nothing and ship the repository text"
  grep -q "<!-- ${marker}:end -->" "$README" ||
    die "README.md has no '<!-- ${marker}:end -->' marker"
done

# `awk` rather than `sed`: the replacement spans lines and contains characters
# (`&`, `/`, backslashes) that sed would interpret in the replacement text.
awk -v version="$VERSION" -v servers="$SERVERS" -v tools="$TOOLS" '
  /<!-- release-status:start -->/ {
    print "> **This is release v" version " of Tunisia Open Data MCP.**"
    print "> " servers " server programs, **" tools " tools**. You are reading the copy"
    print "> bundled with the archive, which names the release you are holding; the"
    print "> repository copy cannot know whether a release is published, and gives both"
    print "> ways to install."
    print ">"
    print "> **Verify what you downloaded** before installing it: see step 1, *Install*. Each"
    print "> archive carries every program listed under *Which program to install* and needs"
    print "> nothing else installed."
    print ">"
    print "> The archive carries `LICENSE`, `THIRD-PARTY-NOTICES.txt`, `DATA-NOTICES.txt`,"
    print "> `examples/` and `DEPLOYMENT.md` beside this file"
    print "> (this file links the last as `docs/04-ops-reference/DEPLOYMENT.md`). Every other"
    print "> link, into `docs/`, to `CHANGELOG.md` and to the Releases and issue pages, leads"
    print "> to the repository: <https://github.com/aymenbelarbi/tunisia-open-data-mcp>. For"
    print "> measured, dated evidence about every portal this talks to, see"
    print "> `docs/07-reference/RECON-2026-08.md` there."
    skipping = 1
    next
  }
  /<!-- release-status:end -->/ { skipping = 0; next }
  /<!-- release-option-a:start -->/ {
    print "### Option A — download a pre-built binary *(recommended)*"
    print ""
    print "You are holding the archive for one kind of machine. The archives for the others,"
    print "and `SHA256SUMS`, the file the check below reads, are on the"
    print "[**Releases page**](https://github.com/aymenbelarbi/tunisia-open-data-mcp/releases)."
    # The repository copy says the opposite -- that nothing is published and this path is
    # shut -- which is why the sentence lives here rather than being passed through. It was
    # passed through, three lines below a paragraph telling the reader to skip the section.
    #
    # And nothing else: the first version of this line said "all eight programs" as a
    # literal, the very mistake the header above records, in the file that records it. What
    # an archive holds is stated once, in the banner, from the tree.
    skipping = 1
    next
  }
  /<!-- release-option-a:end -->/ { skipping = 0; next }
  # Archive filenames name the release they belong to.
  #
  # Passed-through prose used to keep whatever version the repository copy happened to have
  # written down, so `readme-for-archive.sh 0.5.0` produced a banner saying "This is release
  # v0.5.0" above a download table listing the archives of 0.4.0 — a self-contradicting
  # document, in the one file this script exists to get right. The version belongs to the
  # build, so the build supplies it.
  # The launch film: the archive holds no film and no poster, so the block is dropped.
  /<!-- launch-film:start -->/ { skipping = 1; next }
  /<!-- launch-film:end -->/ { skipping = 0; next }
  # A still from the film, at the head of a section: the archive holds none either, so the
  # line is dropped with the blank line that follows it.
  !skipping && /\]\(docs\/assets\/launch\// { after_still = 1; next }
  after_still && /^[[:space:]]*$/ { after_still = 0; next }
  { after_still = 0 }
  !skipping {
    gsub(/tunisia-open-data-mcp-[0-9]+\.[0-9]+\.[0-9]+/, "tunisia-open-data-mcp-" version)
    print
  }
' "$README"
