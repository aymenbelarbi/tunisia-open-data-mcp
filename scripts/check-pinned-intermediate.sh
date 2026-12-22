#!/usr/bin/env bash
# Is each pinned intermediate still one a browser would accept? (SEC-29)
#
# Usage: scripts/check-pinned-intermediate.sh [sectigo|tuntrust]...
#
# tn-http trusts two intermediates as anchors (`crates/tn-http/assets/`):
#
#   sectigo   Sectigo Public Server Authentication CA DV R36. `*.data.gov.tn` serves its
#             leaf without it, so it is added to the ordinary trust store.
#   tuntrust  TunTrust Services CA. The only anchor for catalog.agridata.tn and
#             catalogue-data.transport.tn, whose chains the platform store rejects over
#             its critical Name Constraints.
#
# An anchor is trusted as it is: if its root revoked it, or it expired, nothing in a TLS
# handshake would say so, and this client would go on accepting what it signs. So this
# checks each one, weekly, from `security-scan.yml`:
#
#   1. it does not expire within 180 days;
#   2. it is signed by its root — identified by the root's SHA-256 below, not by whatever
#      the download names;
#   3. its serial is not on that root's CRL, and the CRL is signed by that root and,
#      when fetched, current.
#
# With no argument every anchor is checked. Each prints one line. Exits 0 when all hold,
# 1 when any anchor fails a check (naming which), and otherwise 2 when a CRL or an issuer
# could not be fetched.
#
# For the tests (`tests/conformance/tests/pinned_intermediate.rs`), the inputs can be
# given instead of fetched, for one named anchor: PIN_FILE, ROOT_SHA256, CRL_FILE (DER)
# and ISSUERS_FILE (PEM or DER; one certificate or several). A CRL given as a file is not
# checked for freshness, because a recorded one is stale by the time anyone reads the
# test, unless CHECK_FRESHNESS=1; NOW_EPOCH then stands in for the clock.

set -euo pipefail

cd "$(dirname "$0")/.."

ANCHORS=(sectigo tuntrust)

# Every value read from openssl goes through this: a Windows openssl writes CRLF to a
# pipe, and a fingerprint ending in `\r` never equals the one below (review CODE-09).
crlf() { tr -d '\r'; }

check_anchor() {
  local name=$1 PIN ROOT
  case $name in
    sectigo)
      PIN=${PIN_FILE:-crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem}
      # Sectigo Public Server Authentication Root R46, self-signed. Checked on 2026-12-11
      # against the copy in Debian's ca-certificates bundle (Mozilla's root store).
      ROOT=${ROOT_SHA256:-7BB647A62AEEAC88BF257AA522D01FFEA395E0AB45C73F93F65654EC38F25A06}
      ;;
    tuntrust)
      PIN=${PIN_FILE:-crates/tn-http/assets/tuntrust-services-ca.pem}
      # TunTrust Root CA, self-signed. Checked on 2026-12-11 against the copy in Debian's
      # ca-certificates bundle (Mozilla's root store).
      ROOT=${ROOT_SHA256:-2E44102AB58CB85419451C8E19D9ACF3662CAFBC614B6A53960A30F7D0E2EB41}
      ;;
    *)
      echo "pinned $name: no such anchor; expected one of: ${ANCHORS[*]}" >&2
      return 2
      ;;
  esac

  local work
  work=$(mktemp -d)
  # The check runs in a subshell, so this trap cleans up after it alone. Expanded now:
  # `work` is local, and gone by the time a normal return reaches the trap.
  # shellcheck disable=SC2064
  trap "rm -rf '$work'" EXIT

  fail() { echo "pinned $name: $*" >&2; exit 1; }
  cannot() { echo "pinned $name: could not check: $*" >&2; exit 2; }

  [ -r "$PIN" ] || cannot "no certificate at $PIN"
  local SERIAL NOT_AFTER
  SERIAL=$(openssl x509 -in "$PIN" -noout -serial | crlf | cut -d= -f2 | tr '[:lower:]' '[:upper:]')
  NOT_AFTER=$(openssl x509 -in "$PIN" -noout -enddate | crlf | cut -d= -f2)

  # 1. Expiry. Long enough ahead to replace the pin in an ordinary release.
  openssl x509 -in "$PIN" -noout -checkend $((180 * 86400)) >/dev/null \
    || fail "serial $SERIAL expires within 180 days ($NOT_AFTER); replace the pin"

  # The CRL and the issuer, from the URLs the certificate itself names.
  local text url fresh
  text=$(openssl x509 -in "$PIN" -noout -text | crlf)
  if [ -n "${CRL_FILE:-}" ]; then
    cp "$CRL_FILE" "$work/crl"
    fresh=${CHECK_FRESHNESS:+yes}
  else
    url=$(printf '%s\n' "$text" | grep -oE 'URI:http[^ ]+\.crl' | head -1 | cut -c5-)
    [ -n "$url" ] || cannot "the certificate names no CRL"
    curl -fsS --max-time 60 -o "$work/crl" "$url" || cannot "CRL $url did not download"
    fresh=yes
  fi
  if [ -n "${ISSUERS_FILE:-}" ]; then
    cp "$ISSUERS_FILE" "$work/issuers.download"
    url=$ISSUERS_FILE
  else
    url=$(printf '%s\n' "$text" | grep -oE 'CA Issuers - URI:http[^ ]+' | head -1 | sed 's/.*URI://')
    [ -n "$url" ] || cannot "the certificate names no issuer"
    curl -fsS --max-time 60 -o "$work/issuers.download" "$url" || cannot "issuer $url did not download"
  fi
  # Sectigo publishes a PKCS#7 bundle, TunTrust a bare DER certificate; a recorded copy
  # is PEM.
  openssl pkcs7 -inform DER -in "$work/issuers.download" -print_certs -out "$work/issuers.pem" 2>/dev/null \
    || openssl x509 -inform DER -in "$work/issuers.download" -out "$work/issuers.pem" 2>/dev/null \
    || { grep -q 'BEGIN CERTIFICATE' "$work/issuers.download" && cp "$work/issuers.download" "$work/issuers.pem"; } \
    || cannot "issuer $url is neither a PKCS#7 bundle nor a certificate"

  # 2. The root, chosen by fingerprint among whatever the download holds.
  awk -v dir="$work" '/BEGIN CERTIFICATE/ { n++ } n { print > (dir "/issuer" n ".pem") }' \
    "$work/issuers.pem"
  local root="" candidate fingerprint
  for candidate in "$work"/issuer*.pem; do
    [ -e "$candidate" ] || continue
    fingerprint=$(openssl x509 -in "$candidate" -noout -fingerprint -sha256 | crlf | cut -d= -f2 | tr -d ':')
    if [ "$fingerprint" = "$ROOT" ]; then
      root=$candidate
    fi
  done
  [ -n "$root" ] || fail "the issuer download holds no certificate with SHA-256 $ROOT"
  # Only that root may vouch: `openssl verify` and `openssl crl` also load the system
  # trust store, where both roots sit, so an empty default store is pointed at instead —
  # otherwise any bundle would pass, which is how this check's first version was wrong.
  : > "$work/none"
  only_root() { SSL_CERT_FILE="$work/none" SSL_CERT_DIR="$work/none.d" "$@"; }
  only_root openssl verify -CAfile "$root" "$PIN" >/dev/null 2>&1 \
    || fail "serial $SERIAL is not signed by the root with SHA-256 $ROOT"

  # 3. The CRL: signed by that root, current, and without our serial.
  # Captured, then searched: a `grep -q` on the pipe could leave before openssl has finished
  # writing, and under pipefail that reads as "not found" (#506).
  local signed
  signed=$(only_root openssl crl -inform DER -in "$work/crl" -CAfile "$root" -noout 2>&1 || true)
  grep -q 'verify OK' <<<"$signed" \
    || fail "the CRL is not signed by the root with SHA-256 $ROOT"
  local next next_epoch now
  next=$(openssl crl -inform DER -in "$work/crl" -noout -nextupdate | crlf | cut -d= -f2)
  if [ "$fresh" = yes ]; then
    # GNU date, then BSD date. A date neither can read is reported as unreadable, not
    # as an expired CRL (review DOC-14).
    next_epoch=$(date -u -d "$next" +%s 2>/dev/null \
      || date -u -j -f '%b %e %T %Y %Z' "$next" +%s 2>/dev/null || true)
    [ -n "$next_epoch" ] || cannot "the CRL's next update, '$next', is not a date this shell reads"
    now=${NOW_EPOCH:-$(date -u +%s)}
    [ "$next_epoch" -gt "$now" ] || fail "the CRL expired at $next"
  fi
  # `|| true`: a CRL that revokes nothing has no serial for grep to find, and under
  # pipefail that would end the script without a word.
  local revoked entries
  revoked=$(openssl crl -inform DER -in "$work/crl" -noout -text | crlf \
    | { grep -oE 'Serial Number: [0-9A-Fa-f]+' || true; } | awk '{ print toupper($3) }')
  if grep -qx "$SERIAL" <<<"$revoked"; then
    fail "serial $SERIAL is REVOKED by its root's CRL; remove the pin from tn-http now"
  fi
  entries=$(printf '%s\n' "$revoked" | grep -c . || true)

  echo "pinned $name: serial $SERIAL not revoked (CRL of $entries entries, next update $next), expires $NOT_AFTER"
}

if [ $# -eq 0 ]; then
  set -- "${ANCHORS[@]}"
fi
# Inputs given as files describe one certificate, so they apply to one named anchor.
if [ -n "${PIN_FILE:-}${ROOT_SHA256:-}${CRL_FILE:-}${ISSUERS_FILE:-}" ] && [ $# -ne 1 ]; then
  echo "pinned: inputs given as files apply to one anchor; name it (${ANCHORS[*]})" >&2
  exit 2
fi

worst=0
for anchor in "$@"; do
  # Not `( … ) || status=$?`: bash turns `set -e` off inside a command whose failure
  # is tested, so a step without its own `|| fail` would go on as though it had worked.
  set +e
  ( set -e; check_anchor "$anchor" )
  status=$?
  set -e
  # A failed check outranks one that could not be made.
  if [ "$status" -eq 1 ] || { [ "$status" -ne 0 ] && [ "$worst" -eq 0 ]; }; then
    worst=$status
  fi
done
exit "$worst"
