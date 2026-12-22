#!/usr/bin/env bash
#
# Fail when the tool contract changed since the last release in a way CHANGELOG.md does not
# explain (#202).
#
#   ./scripts/check-contract-change.sh                    # against the newest release in CHANGELOG.md
#   ./scripts/check-contract-change.sh --release 1.0.0    # a release being cut: against the one before it
#   ./scripts/check-contract-change.sh --skip-ok          # a skipped comparison exits 0 (the gate), still says SKIPPED
#
# It compares the golden contract record (`tests/conformance/golden/`: every tool object of the
# eight binaries and every `instructions` string) at the last release with the record now, and
# requires a `### Breaking` or `### Deprecated` entry in the changelog for each removed tool,
# removed or retyped argument or output field, newly required argument and newly deprecated
# tool. An argument whose type only gains `null` is listed and needs no entry: every call that
# was valid still is. The convention and the entry format are in docs/01-program/COMPATIBILITY.md
# (§ Deprecation convention); the comparison is `contract-diff`
# (tests/conformance/src/contract.rs), driven by tests/conformance/tests/contract_change.rs.
#
# "The last release" is read from the changelog's `## vX.Y.Z` headings, not from git tags: this
# repository's tags are the owner's step and none may exist. The commit of that release is the
# tag `vX.Y.Z` when there is one; else the commit that
# `tests/conformance/golden/release-history.txt` lists for the version, when this clone holds
# it (the versions renumbered on 2026-12-21 carry their old number in their commit subject);
# else the newest commit whose subject starts `Cut version X.Y.Z` (the branch's commit) or
# `Version X.Y.Z` (the squash merge that lands it on `main`, where the first subject does not
# exist). Only subjects are read, never message bodies. When none exists the comparison cannot
# be made, and the script says so:
#
#   exit 0  compared, nothing is owed
#   exit 1  compared, a change has no entry (the reasons are printed)
#   exit 2  usage or reading error
#   exit 3  SKIPPED: nothing to compare with (printed on stdout, with the reason); exit 0
#           instead when --skip-ok is given, as the CI gate does, so the first release and a
#           shallow clone are not failures. A skip is never reported as a pass.
#
# Overridable for the tests: TN_RELEASE_ROOT (the repository), TN_CONTRACT_DIFF (the
# `contract-diff` binary; default `cargo run -q -p tn-conformance --bin contract-diff --`).

set -euo pipefail

ROOT="${TN_RELEASE_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
RELEASE=""
SKIP_OK=0

die() { printf 'check-contract-change: %s\n' "$*" >&2; exit 2; }

while [ $# -gt 0 ]; do
  case "$1" in
    --release) shift; [ $# -gt 0 ] || die "--release needs a version"; RELEASE="$1" ;;
    --skip-ok) SKIP_OK=1 ;;
    -h|--help) sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option '$1' (see --help)" ;;
  esac
  shift
done

skipped() {
  printf 'check-contract-change: SKIPPED: %s\n' "$1"
  printf 'check-contract-change: the contract was NOT compared with a release; this is not a pass\n'
  if [ "$SKIP_OK" -eq 1 ]; then exit 0; fi
  exit 3
}

cd "$ROOT" || die "cannot enter $ROOT"
CHANGELOG="$ROOT/CHANGELOG.md"
HISTORY="$ROOT/tests/conformance/golden/release-history.txt"
[ -f "$CHANGELOG" ] || die "no CHANGELOG.md in $ROOT"

# The released versions, newest first, from the headings.
VERSIONS="$(sed -n 's/^## v\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)\([^0-9.].*\)\{0,1\}$/\1/p' "$CHANGELOG")"
[ -n "$VERSIONS" ] || skipped "CHANGELOG.md has no '## vX.Y.Z' heading, so there is no earlier release"

if [ -n "$RELEASE" ]; then
  grep -qx "$RELEASE" <<<"$VERSIONS" \
    || die "CHANGELOG.md has no '## v$RELEASE' heading: write the release's section first"
  BASELINE="$(printf '%s\n' "$VERSIONS" | awk -v v="$RELEASE" 'found { print; exit } $0 == v { found = 1 }')"
  [ -n "$BASELINE" ] || skipped "v$RELEASE is the first release in CHANGELOG.md; there is nothing before it"
else
  BASELINE="$(printf '%s\n' "$VERSIONS" | head -n 1)"
  # The newest heading can be a version that is cut and not built yet: the release history
  # lists it as pending. Its contract is the working tree, so the comparison is with the
  # release before it, as `--release` would make it.
  if [ -f "$HISTORY" ] && [ -n "$(awk -v v="$BASELINE" '!/^#/ && $1 == v && $4 == "pending"' "$HISTORY")" ]; then
    PENDING="$BASELINE"
    BASELINE="$(printf '%s\n' "$VERSIONS" | sed -n 2p)"
    [ -n "$BASELINE" ] || skipped "v$PENDING is not built yet and is the first release in CHANGELOG.md; there is nothing before it"
  fi
fi

COMMIT=""
if git rev-parse -q --verify "refs/tags/v$BASELINE^{commit}" >/dev/null 2>&1; then
  COMMIT="$(git rev-parse "refs/tags/v$BASELINE^{commit}")"
fi
if [ -z "$COMMIT" ] && [ -f "$HISTORY" ]; then
  # A version renumbered on 2026-12-21 has a commit whose subject names its old number, so the
  # table of versions and commits is asked before the subjects are. A commit this clone does
  # not hold (a shallow clone) is no baseline: the subject search, then the skip, follow.
  LISTED="$(awk -v v="$BASELINE" '!/^#/ && $1 == v { print $4; exit }' "$HISTORY")"
  if [ -n "$LISTED" ] && git cat-file -e "$LISTED^{commit}" 2>/dev/null; then
    COMMIT="$LISTED"
  fi
fi
if [ -z "$COMMIT" ]; then
  BASELINE_RE="$(printf '%s' "$BASELINE" | sed 's/\./\\./g')"
  # A commit the table lists under another version carried this number before the
  # renumbering. Its subject matches, and it is not this release.
  FORMERLY=""
  if [ -f "$HISTORY" ]; then
    FORMERLY="$(awk -v v="$BASELINE" '!/^#/ && $2 == v && $1 != v { print $4 }' "$HISTORY")"
  fi
  while read -r CANDIDATE _; do
    [ -n "$CANDIDATE" ] || continue
    if [ -n "$FORMERLY" ] && grep -qx "$CANDIDATE" <<<"$FORMERLY"; then continue; fi
    COMMIT="$CANDIDATE"
    break
  done <<<"$(git log --format='%H %s' 2>/dev/null |
    grep -E "^[0-9a-f]+ (Cut version|Version) $BASELINE_RE([ :]|\$)" || true)"
fi
[ -n "$COMMIT" ] || skipped "no tag v$BASELINE, no commit listed for it in release-history.txt that this clone holds, and no commit whose subject starts 'Cut version $BASELINE' or 'Version $BASELINE'"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/contract-change.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
git archive "$COMMIT" tests/conformance/golden 2>/dev/null | tar -x -C "$WORK" \
  || skipped "the commit of v$BASELINE ($COMMIT) holds no tests/conformance/golden record"

# What the changelog says since that release: everything above its heading.
awk -v v="$BASELINE" '$0 ~ "^## v" v "([^0-9.]|$)" { exit } { print }' "$CHANGELOG" > "$WORK/newer.md"

if [ -n "${TN_CONTRACT_DIFF:-}" ]; then
  DIFF=("$TN_CONTRACT_DIFF")
else
  DIFF=(cargo run -q -p tn-conformance --bin contract-diff --)
fi

printf 'check-contract-change: v%s (%s) against the working tree\n' "$BASELINE" "$COMMIT"
rc=0
"${DIFF[@]}" --baseline "$WORK/tests/conformance/golden" --current "$ROOT/tests/conformance/golden" \
  --changelog "$WORK/newer.md" --baseline-version "v$BASELINE" || rc=$?
exit "$rc"
