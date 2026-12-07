#!/usr/bin/env bash
#
# Answer what release.yml asks about a version: taggable, its notes, its kind.
#
# A script rather than inline workflow steps, for the reason
# `package-release.sh` gives about packaging: logic that only ever executes
# inside a CI run is logic whose first execution is also its first test. These
# are the checks standing between a typo and a permanent tag, and they were
# written as YAML the day CI stopped allocating runners — so they could not be
# run at all. `tests/conformance/tests/release_tag.rs` drives this file.
#
#   ./scripts/check-release-tag.sh 0.3.0                  # local checks only
#   ./scripts/check-release-tag.sh 0.3.0 --check-remote
#   ./scripts/check-release-tag.sh 0.3.0 --already-tagged
#   ./scripts/check-release-tag.sh 0.3.0 --notes          # the changelog section
#   ./scripts/check-release-tag.sh 0.3.0 --is-stable      # exit 0 if not a pre-release
#
# The first three print the tag message on stdout and exit non-zero, with the
# reason on stderr, if the version may not be tagged.

set -euo pipefail

VERSION="${1:?usage: check-release-tag.sh <version> [--check-remote|--already-tagged|--notes|--is-stable]}"
MODE="${2:-}"

die() {
  echo "check-release-tag: $*" >&2
  exit 1
}

# `--already-tagged` is for `release.yml`, which runs *after* the tag is pushed.
# Everything above the tag-existence checks still applies there — the tag must
# name the version the workspace builds, and that version must have changelog
# notes — but "this tag does not exist yet" cannot, because the run was
# triggered by it existing. Wiring the plain form into that workflow would have
# produced a step that fails every time it runs.
#
# `--notes` and `--is-stable` are queries rather than gates: they answer a
# question about the version and deliberately skip the tag-existence and
# workspace-version checks, so a caller does not have to stack flags to ask one.
case "$MODE" in
  ""|--check-remote|--already-tagged|--notes|--is-stable) ;;
  *) die "unknown option '${MODE}'" ;;
esac

# Overridable so the tests can drive this against a fixture repository rather
# than against whatever tags happen to exist in the working tree. Without it the
# happy path is untestable here: `v0.3.0` already exists locally, so the
# "tags are not moved" check — correctly — refuses it.
ROOT="${TN_RELEASE_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"

# A leading `v` is the mistake this catches most often: the tag is `v0.3.0` and
# the version is `0.3.0`, and passing the tag name produces `vv0.3.0`.
case "$VERSION" in
  v*) die "pass the version without a leading 'v' — got '${VERSION}', meaning '${VERSION#v}'" ;;
esac

# Anything that is not `major.minor.patch` with optional pre-release. Archive
# names, the container tag and the release title all derive from this string.
if ! printf '%s' "$VERSION" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
  die "'${VERSION}' is not a semantic version"
fi

# Phrased positively — "is this stable" rather than "is this a pre-release" —
# because both callers use it to decide whether to do the *dangerous* thing:
# publish as the current release, and move `:latest`. A script that fails for
# any reason then declines to do them, which is the safe direction. The inverse
# spelling would make every failure mode publish a candidate as stable.
if [ "$MODE" = "--is-stable" ]; then
  case "$VERSION" in
    *-*) exit 1 ;;
    *) exit 0 ;;
  esac
fi

# `.` is a regex metacharacter and a version is mostly dots, so an unescaped
# `0.4.0` also matches a heading for `0X4X0`.
ESCAPED_VERSION="${VERSION//./\\.}"
# The trailing class stops `v0.4.0` matching `## v0.4.01`. The old check was a
# bare prefix grep and had exactly that hole.
SECTION_RE="^## v${ESCAPED_VERSION}([^0-9A-Za-z.-]|\$)"

# This version's changelog section: its heading, then everything up to the next
# `## `. One extraction rather than two, because the guard below and the release
# page it exists to protect must agree on where the section ends.
changelog_section() {
  # Through the environment, not `-v`: a `-v` value is escape-processed, and the
  # BWK awk macOS ships turns `\.` into `.`, so the dots in the version became
  # wildcards there and `0.7.0` matched a `## v0x7x0` heading. ENVIRON is read
  # verbatim by every POSIX awk.
  TN_SECTION_RE="$SECTION_RE" awk '
    BEGIN { re = ENVIRON["TN_SECTION_RE"] }
    !found && $0 ~ re { found = 1; print; next }
    found && /^## / { exit }
    found { print }
  ' "${ROOT}/CHANGELOG.md"
}

SECTION="$(changelog_section)"
# Split on the first newline with parameter expansion rather than `| head -n 1`
# and `| tail -n +2`.
#
# Not a style preference. Under `set -euo pipefail`, `printf "$SECTION" | head
# -n 1` dies of SIGPIPE once the section is large enough that `head` exits
# before `printf` has finished writing: the pipeline reports 141, `set -e`
# aborts, and the script prints **nothing at all**. It was found cutting v0.5.0,
# whose section is roughly 1,500 lines; every release before it was small enough
# to get away with. A guard that stands between a typo and a permanent tag, and
# fails silently on a big release, is worse than no guard.
HEADING="${SECTION%%$'\n'*}"
if [ "$HEADING" = "$SECTION" ]; then
  BODY=""
else
  BODY="${SECTION#*$'\n'}"
fi

# A version with no changelog section is a release whose page says nothing. The
# workflow's first draft only warned about this; failing is right, because the
# fix takes a minute before the tag and is impossible after it.
[ -n "$HEADING" ] || die "CHANGELOG.md has no '## v${VERSION}' section — write the notes first"

# And a section with nothing under it is the same release page, reached by a
# different route. The check used to grep for the heading alone, so `## v0.5.0`
# followed immediately by the next heading satisfied the guard that exists to
# stop exactly that page.
if [ -z "$(printf '%s' "$BODY" | tr -d '[:space:]')" ]; then
  die "CHANGELOG.md's '## v${VERSION}' section is empty — a heading is not release notes"
fi

# `--notes` is what `release.yml` puts on the release page. Without it the page
# is built from a preamble identical for every release plus a list of commit
# subjects, and the section the guard above forced someone to write never
# reaches the page it was written for.
if [ "$MODE" = "--notes" ]; then
  printf '%s\n' "$BODY"
  exit 0
fi

# The workspace must build the version being tagged. A tag naming something the
# tree does not produce is wrong the moment it exists, and it is permanent.
ACTUAL="$(grep -m1 '^version = ' "${ROOT}/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"
[ -n "$ACTUAL" ] || die "could not read the workspace version from Cargo.toml"
if [ "$VERSION" != "$ACTUAL" ]; then
  die "asked to tag ${VERSION}, but Cargo.toml builds ${ACTUAL} — bump the workspace first"
fi

# Tags are never moved. Anyone who already pulled the artifacts of an existing
# tag would be left holding something it no longer points at.
if [ "$MODE" != "--already-tagged" ] &&
   git -C "$ROOT" rev-parse -q --verify "refs/tags/v${VERSION}" >/dev/null 2>&1; then
  die "v${VERSION} already exists locally; tags are not moved"
fi

if [ "$MODE" = "--check-remote" ]; then
  if git -C "$ROOT" ls-remote --exit-code --tags origin "refs/tags/v${VERSION}" >/dev/null 2>&1; then
    die "v${VERSION} already exists on the remote; tags are not moved"
  fi
fi

printf '%s\n' "${HEADING#\#\# }"
