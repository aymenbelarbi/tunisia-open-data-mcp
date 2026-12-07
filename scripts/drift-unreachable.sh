#!/usr/bin/env bash
# Lists the portal hosts a portal-drift log shows as unreachable, one per line.
#
# Usage: scripts/drift-unreachable.sh drift.log
#
# A host is unreachable when a request to it failed in transport, which every
# client in this family reports as `transport failure contacting <host> after
# N attempt(s)` (tn_http::HttpError and tn_mcp_common's error). Nothing else
# counts.
#
# It used to be `(contacting|from) <host>` inline in portal-drift.yml, and the
# `from` half matched the *success* caveat `Fetched from <host> over plain
# HTTP`, which a portal serving no HTTPS earns on every answer. So
# www.openculture.gov.tn was reported unreachable on runs where all nine of its
# pinned resources validated, and #66 was opened on it (CI-04). Every other
# `from <host>` message in the tree also describes a host that answered: a
# response over the size cap, a page that was not UTF-8. It lives here so
# tests/conformance/tests/drift_report.rs can hold it to a fixture log.

set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 drift.log" >&2; exit 2; }
[ -r "$1" ] || { echo "drift-unreachable: cannot read $1" >&2; exit 2; }

grep -oE 'transport failure contacting [a-z0-9.-]+\.tn' "$1" \
  | awk '{ print $4 }' \
  | LC_ALL=C sort -u \
  || true
