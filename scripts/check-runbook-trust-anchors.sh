#!/usr/bin/env bash
# Fail when a runbook fetches a certificate over plain HTTP or keeps a CA
# bundle at a fixed path under /tmp.
#
# A runbook used to download the intermediate certificate with
# `curl http://crt.sectigo.com/…`, convert it and add it to a CA bundle at
# `/tmp/bundle-fixed.pem`. Anyone on the path could replace the download, and
# any local user could replace the bundle; every later `curl --cacert` then
# trusted what they chose (#254). The certificate is vendored in
# crates/tn-http/assets/, with its fingerprint in the smoke-test runbook.
#
# Usage: scripts/check-runbook-trust-anchors.sh [directory]   (default: docs/06-runbooks)
set -euo pipefail

dir="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/docs/06-runbooks}"
fail=0

# A certificate fetched over plain HTTP: the host that serves issuer
# certificates, or any http:// address ending in a certificate extension.
if grep -rInE --include='*.md' \
     -e 'http://crt\.' \
     -e 'http://[^[:space:]"`)]+\.(crt|cer|der|pem|p7b|p7c)([[:space:]"`)]|$)' "$dir"; then
  echo "A runbook fetches a certificate over plain HTTP." >&2
  echo "Use the vendored file in crates/tn-http/assets/ and check its fingerprint: docs/06-runbooks/smoke-tests.md" >&2
  fail=1
fi

# A CA bundle or a certificate written to, or read from, a fixed name under /tmp.
if grep -rInE --include='*.md' \
     -e '/tmp/[A-Za-z0-9._-]*\.(pem|crt|cer|der)([[:space:]"`)]|$)' "$dir"; then
  echo "A runbook keeps a certificate or a CA bundle at a fixed path under /tmp." >&2
  echo "Create the file with mktemp, as docs/06-runbooks/smoke-tests.md does." >&2
  fail=1
fi

exit "$fail"
