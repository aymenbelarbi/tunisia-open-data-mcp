#!/usr/bin/env bash
#
# Decide whether a version may be tagged, and print the tag message.
#
# A script rather than inline workflow steps, for the reason
# `package-release.sh` gives about packaging: logic that only ever executes
# inside a CI run is logic whose first execution is also its first test. These
# are the checks standing between a typo and a permanent tag, and they were
# written as YAML the day CI stopped allocating runners — so they could not be
# run at all. `tests/conformance/tests/release_tag.rs` drives this file.
#
#   ./scripts/check-release-tag.sh 0.3.0              # local checks only
#   ./scripts/check-release-tag.sh 0.3.0 --check-remote
#   ./scripts/check-release-tag.sh 0.3.0 --already-tagged
#
# Prints the tag message on stdout. Exits non-zero, with the reason on stderr,
# if the version may not be tagged.

set -euo pipefail

VERSION="${1:?usage: check-release-tag.sh <version> [--check-remote|--already-tagged]}"
MODE="${2:-}"

# `--already-tagged` is for `release.yml`, which runs *after* the tag is pushed.
# Everything above the tag-existence checks still applies there — the tag must
# name the version the workspace builds, and that version must have changelog
# notes — but "this tag does not exist yet" cannot, because the run was
# triggered by it existing. Wiring the plain form into that workflow would have
# produced a step that fails every time it runs.
case "$MODE" in
  ""|--check-remote|--already-tagged) ;;
  *) die() { echo "check-release-tag: $*" >&2; exit 1; }; die "unknown option '${MODE}'" ;;
esac

# Overridable so the tests can drive this against a fixture repository rather
# than against whatever tags happen to exist in the working tree. Without it the
# happy path is untestable here: `v0.3.0` already exists locally, so the
# "tags are not moved" check — correctly — refuses it.
ROOT="${TN_RELEASE_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"

die() {
  echo "check-release-tag: $*" >&2
  exit 1
}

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

# The workspace must build the version being tagged. A tag naming something the
# tree does not produce is wrong the moment it exists, and it is permanent.
ACTUAL="$(grep -m1 '^version = ' "${ROOT}/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')"
[ -n "$ACTUAL" ] || die "could not read the workspace version from Cargo.toml"
if [ "$VERSION" != "$ACTUAL" ]; then
  die "asked to tag ${VERSION}, but Cargo.toml builds ${ACTUAL} — bump the workspace first"
fi

# A version with no changelog section is a release whose page says nothing. The
# workflow's first draft only warned about this; failing is right, because the
# fix takes a minute before the tag and is impossible after it.
HEADING="$(grep -m1 "^## v${VERSION}" "${ROOT}/CHANGELOG.md" || true)"
[ -n "$HEADING" ] || die "CHANGELOG.md has no '## v${VERSION}' section — write the notes first"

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
