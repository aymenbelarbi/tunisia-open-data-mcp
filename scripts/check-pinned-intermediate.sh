#!/usr/bin/env bash
# Is the pinned Sectigo intermediate still one a browser would accept? (SEC-29)
#
# Usage: scripts/check-pinned-intermediate.sh
#
# `*.data.gov.tn` serves its leaf without the intermediate that signed it, so tn-http
# adds that intermediate as a trust anchor (`crates/tn-http/assets/`). An anchor is
# trusted as it is: if Sectigo revoked it, or it expired, nothing in a TLS handshake
# would say so, and this client would go on accepting what it signs.
#
# So this checks it, weekly, from `security-scan.yml`:
#
#   1. it does not expire within 180 days;
#   2. it is signed by Sectigo Public Server Authentication Root R46 — identified by
#      the root's SHA-256 below, not by whatever the download names;
#   3. its serial is not on that root's CRL, and the CRL is signed by that root and,
#      when fetched, current.
#
# Exits 0 and prints one line when all hold, 1 naming the one that does not, 2 when
# the CRL or the issuer could not be fetched.
#
# For the tests (`tests/conformance/tests/pinned_intermediate.rs`), the inputs can be
# given instead of fetched: PIN_FILE, ROOT_SHA256, CRL_FILE (DER) and ISSUERS_FILE
# (PEM, one or more certificates). A CRL given as a file is not checked for freshness,
# because a recorded one is stale by the time anyone reads the test.

set -euo pipefail

cd "$(dirname "$0")/.."

PIN=${PIN_FILE:-crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem}
# Sectigo Public Server Authentication Root R46, self-signed. Checked on 2026-12-11
# against the copy in Debian's ca-certificates bundle (Mozilla's root store).
ROOT=${ROOT_SHA256:-7BB647A62AEEAC88BF257AA522D01FFEA395E0AB45C73F93F65654EC38F25A06}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() { echo "pinned intermediate: $*" >&2; exit 1; }
cannot() { echo "pinned intermediate: could not check: $*" >&2; exit 2; }

[ -r "$PIN" ] || cannot "no certificate at $PIN"
SERIAL=$(openssl x509 -in "$PIN" -noout -serial | cut -d= -f2 | tr '[:lower:]' '[:upper:]')
NOT_AFTER=$(openssl x509 -in "$PIN" -noout -enddate | cut -d= -f2)

# 1. Expiry. Long enough ahead to replace the pin in an ordinary release.
openssl x509 -in "$PIN" -noout -checkend $((180 * 86400)) >/dev/null \
  || fail "serial $SERIAL expires within 180 days ($NOT_AFTER); replace the pin"

# The CRL and the issuer, from the URLs the certificate itself names.
text=$(openssl x509 -in "$PIN" -noout -text)
if [ -n "${CRL_FILE:-}" ]; then
  cp "$CRL_FILE" "$work/crl"
  fresh=no
else
  url=$(printf '%s\n' "$text" | grep -oE 'URI:http[^ ]+\.crl' | head -1 | cut -c5-)
  [ -n "$url" ] || cannot "the certificate names no CRL"
  curl -fsS --max-time 60 -o "$work/crl" "$url" || cannot "CRL $url did not download"
  fresh=yes
fi
if [ -n "${ISSUERS_FILE:-}" ]; then
  cp "$ISSUERS_FILE" "$work/issuers.pem"
else
  url=$(printf '%s\n' "$text" | grep -oE 'CA Issuers - URI:http[^ ]+' | head -1 | sed 's/.*URI://')
  [ -n "$url" ] || cannot "the certificate names no issuer"
  curl -fsS --max-time 60 -o "$work/issuers.p7c" "$url" || cannot "issuer $url did not download"
  openssl pkcs7 -inform DER -in "$work/issuers.p7c" -print_certs -out "$work/issuers.pem" \
    || cannot "issuer $url is not a PKCS#7 bundle"
fi

# 2. The root, chosen by fingerprint among whatever the bundle holds.
awk -v dir="$work" '/BEGIN CERTIFICATE/ { n++ } n { print > (dir "/issuer" n ".pem") }' \
  "$work/issuers.pem"
root=""
for candidate in "$work"/issuer*.pem; do
  [ -e "$candidate" ] || continue
  fingerprint=$(openssl x509 -in "$candidate" -noout -fingerprint -sha256 | cut -d= -f2 | tr -d ':')
  if [ "$fingerprint" = "$ROOT" ]; then
    root=$candidate
  fi
done
[ -n "$root" ] || fail "the issuer bundle holds no certificate with SHA-256 $ROOT"
# Only that root may vouch: `openssl verify` and `openssl crl` also load the system trust
# store, where Sectigo's root sits, so an empty default store is pointed at instead —
# otherwise any bundle would pass, which is how this check's first version was wrong.
: > "$work/none"
only_root() { SSL_CERT_FILE="$work/none" SSL_CERT_DIR="$work/none.d" "$@"; }
only_root openssl verify -CAfile "$root" "$PIN" >/dev/null 2>&1 \
  || fail "serial $SERIAL is not signed by the root with SHA-256 $ROOT"

# 3. The CRL: signed by that root, current, and without our serial.
only_root openssl crl -inform DER -in "$work/crl" -CAfile "$root" -noout 2>&1 | grep -q 'verify OK' \
  || fail "the CRL is not signed by the root with SHA-256 $ROOT"
next=$(openssl crl -inform DER -in "$work/crl" -noout -nextupdate | cut -d= -f2)
if [ "$fresh" = yes ]; then
  next_epoch=$(date -u -d "$next" +%s 2>/dev/null || date -u -j -f '%b %e %T %Y %Z' "$next" +%s)
  [ "$next_epoch" -gt "$(date -u +%s)" ] || fail "the CRL expired at $next"
fi
# `|| true`: a CRL that revokes nothing has no serial for grep to find, and under
# pipefail that would end the script without a word.
revoked=$(openssl crl -inform DER -in "$work/crl" -noout -text \
  | { grep -oE 'Serial Number: [0-9A-Fa-f]+' || true; } | awk '{ print toupper($3) }')
if printf '%s\n' "$revoked" | grep -qx "$SERIAL"; then
  fail "serial $SERIAL is REVOKED by its root's CRL; remove the pin from tn-http now"
fi
entries=$(printf '%s\n' "$revoked" | grep -c . || true)

echo "pinned intermediate: serial $SERIAL not revoked (CRL of $entries entries, next update $next), expires $NOT_AFTER"
