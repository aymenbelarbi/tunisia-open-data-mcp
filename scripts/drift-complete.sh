#!/usr/bin/env bash
# Whether a portal-drift run finished every suite it set out to run. Prints `true` or
# `false`.
#
# Usage: scripts/drift-complete.sh drift.log suites.txt
#
# A host missing from the run's unreachable list counts as having answered only when the
# run actually reached the suites that would have contacted it, so this decides from
# positive evidence: every suite named in suites.txt has a `suite <name> finished` line in
# the log. A suite that was cut short by its timeout, a step that was cancelled, or a build
# that failed leaves that line out or says so, and the run is not complete.
#
# The log is read with its colour codes removed. The workflow sets CARGO_TERM_COLOR=always,
# so cargo's `error: could not compile` arrives with escape sequences between the words,
# and the first version of this check, a plain grep, never matched it (review DRIFT-04).
# Held to fixture logs by tests/conformance/tests/drift_report.rs.

set -euo pipefail

[ $# -eq 2 ] || { echo "usage: $0 drift.log suites.txt" >&2; exit 2; }
log=$1
suites=$2

if [ ! -r "$log" ] || [ ! -r "$suites" ]; then
  echo false
  exit 0
fi

# A file rather than a pipe: under pipefail, `printf | grep -q` can fail with SIGPIPE when
# grep stops early, which would read as "not found".
plain=$(mktemp)
trap 'rm -f "$plain"' EXIT
esc=$(printf '\033')
sed "s/${esc}\[[0-9;]*[A-Za-z]//g" "$log" > "$plain"

if grep -q -e 'SUITE TIMED OUT' -e 'error: could not compile' "$plain"; then
  echo false
  exit 0
fi

expected=0
while IFS= read -r suite || [ -n "$suite" ]; do
  suite=$(printf '%s' "$suite" | tr -d '\r[:space:]')
  [ -n "$suite" ] || continue
  expected=$((expected + 1))
  if ! grep -q "^suite ${suite} finished" "$plain"; then
    echo false
    exit 0
  fi
done < "$suites"

if [ "$expected" -eq 0 ]; then
  echo false
else
  echo true
fi
