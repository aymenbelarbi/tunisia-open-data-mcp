#!/usr/bin/env bash
# Fail when a decision record does not state its status, its date and its owner.
#
# A record without them cannot be told apart from a proposal: a reader does not
# know whether the choice was taken, when, or who answers for it (#315). Each
# record opens with a two-column table; this checks three of its rows:
#
#   | Status | ACCEPTED |                 any non-empty value
#   | Date | 2026-12-12 |                 YYYY-MM-DD, or the word `unknown`
#   | Decision owner | Technical Lead |   any non-empty value
#
# Usage: scripts/check-decision-records.sh [directory]
#        (default: docs/05-architecture/decisions; checks every ADR-*.md in it)
set -euo pipefail

dir="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/docs/05-architecture/decisions}"
fail=0
found=0

# The value of the first `| <field> | <value> |` row, trimmed; empty when absent.
field() { # <file> <field name>
  awk -F'|' -v want="$2" '
    NF >= 4 {
      name = $2; value = $3
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", name)
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", value)
      if (name == want) { print value; exit }
    }' "$1"
}

for record in "$dir"/ADR-*.md; do
  [ -e "$record" ] || continue
  found=$((found + 1))
  name=$(basename "$record")

  status=$(field "$record" "Status")
  if [ -z "$status" ]; then
    echo "$name: no status (a '| Status | ... |' row with a value)" >&2
    fail=1
  fi

  date=$(field "$record" "Date")
  if [ -z "$date" ]; then
    echo "$name: no date (a '| Date | YYYY-MM-DD |' row, or 'unknown')" >&2
    fail=1
  elif ! printf '%s\n' "$date" | grep -qxE '[0-9]{4}-[0-9]{2}-[0-9]{2}|unknown'; then
    echo "$name: the date '$date' is neither YYYY-MM-DD nor 'unknown'" >&2
    fail=1
  fi

  owner=$(field "$record" "Decision owner")
  if [ -z "$owner" ]; then
    echo "$name: no owner (a '| Decision owner | <role> |' row with a value)" >&2
    fail=1
  fi
done

if [ "$found" -eq 0 ]; then
  echo "no decision record (ADR-*.md) found in $dir" >&2
  fail=1
fi

exit "$fail"
