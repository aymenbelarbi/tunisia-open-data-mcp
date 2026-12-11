#!/usr/bin/env bash
# Re-check a pinned resource map against its live portal, and date it if it holds. (TOOL-26)
#
# Usage: scripts/stamp-resource-map.sh openculture|transport [YYYY-MM-DD]
#
# `find_cultural_*` and `find_transport_stops` read the resources pinned in
# `crates/tn-ckan-server/resources/<portal>.toml`, and every answer carries the map's
# `validated` date as `map_validated_at`. Past 30 days, answers also say how old it is.
#
# This runs that portal's `resource_map_live` test. Only when it passes — every pinned
# resource answered with the columns the map names — is `validated` set, to today's UTC
# date or the one given. A failing or unreachable portal leaves the date as it was: an
# old date is the truth about a map nobody could check. Commit the change it makes.

set -euo pipefail

portal="${1:-}"
case "$portal" in
  openculture) test_name=the_committed_map_still_matches_the_portal ;;
  transport) test_name=the_transport_map_still_matches_the_portal ;;
  *)
    echo "usage: $0 openculture|transport [YYYY-MM-DD]" >&2
    exit 2
    ;;
esac
today="$(date -u +%Y-%m-%d)"
date="${2:-$today}"
if ! [[ "$date" =~ ^20[0-9]{2}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$ ]]; then
  echo "not a YYYY-MM-DD date: $date" >&2
  exit 2
fi
# A real day of that month: 2026-02-30 matches the pattern, and a map stamped with it fails
# to load, which no one would see until the server started (review API-13). Arithmetic
# rather than `date -d`, which macOS's date does not take.
year=$((10#${date:0:4}))
month=$((10#${date:5:2}))
day=$((10#${date:8:2}))
case "$month" in
  4 | 6 | 9 | 11) last=30 ;;
  2) if (( (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 )); then last=29; else last=28; fi ;;
  *) last=31 ;;
esac
if ((day > last)); then
  echo "$date is not a day: month $month of $year has $last days" >&2
  exit 2
fi
# A date the map has not reached yet would read as "checked today" for as long as it stays
# in the future. The servers treat one as unchecked; this refuses to write one.
if [[ "$date" > "$today" ]]; then
  echo "$date is after today ($today, UTC); a map cannot have been validated then" >&2
  exit 2
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
map="$root/crates/tn-ckan-server/resources/$portal.toml"

log="$(mktemp)"
trap 'rm -f "$log"' EXIT
if ! (cd "$root" && cargo test -q -p tn-ckan-server --features live-tests \
  --test resource_map_live "$test_name" -- --ignored --exact --nocapture) >"$log" 2>&1; then
  tail -n 30 "$log" >&2
  echo "the $portal map did not validate; \`validated\` left as it was" >&2
  exit 1
fi
# The live test returns early, passing, when the portal does not answer. That is not a
# validation, so a run that skipped is not stamped.
if grep -qF 'cannot revalidate' "$log"; then
  tail -n 30 "$log" >&2
  echo "the $portal portal could not be checked; \`validated\` left as it was" >&2
  exit 1
fi
# And a run in which no test ran passes too: cargo exits 0 on "0 passed; 1 filtered out"
# when the name no longer matches a test. Exactly one test must have passed, and it must
# have printed its tally with every resource intact (review TEST-01, CORR-09).
if ! grep -qE 'test result: ok\. 1 passed' "$log" ||
  ! grep -qE '^([0-9]+) of \1 intact$' "$log"; then
  tail -n 30 "$log" >&2
  echo "the $portal check did not run to the end; \`validated\` left as it was" >&2
  exit 1
fi

if ! grep -qE '^validated = "[0-9-]+"$' "$map"; then
  echo "$map has no \`validated = \"YYYY-MM-DD\"\` line to update" >&2
  exit 1
fi
tmp="$(mktemp)"
sed -E "s/^validated = \"[0-9-]+\"$/validated = \"$date\"/" "$map" >"$tmp"
mv "$tmp" "$map"
echo "$portal map validated $date"
