#!/usr/bin/env bash
# Lists the hosts a portal-drift log shows as out of service, one per line.
#
# Usage: scripts/drift-unreachable.sh drift.log
#
# A host is out of service when nobody can read it: a request to it failed in
# transport, or its certificate has run out. The shared client says so in two
# wordings, `transport failure contacting <host> after N attempt(s)` and `the
# certificate of <host> has run out` (`tn_http::HttpError::is_outage`). Nothing
# else counts. The publishers of maps and grids are counted like the Tunisian
# portals, so any host name does, and an address in numbers does not.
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

grep -oE '(transport failure contacting|the certificate of) [a-z0-9.-]+\.[a-z]+( has run out)?' "$1" \
  | grep -E '^transport| has run out$' \
  | awk '{ print $4 }' \
  | LC_ALL=C sort -u \
  || true
