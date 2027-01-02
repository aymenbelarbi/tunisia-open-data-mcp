#!/usr/bin/env bash
# Does the certificate of a publisher of files or maps run out within two weeks? (#573)
#
#   ./scripts/check-publisher-certificates.sh [host]...
#
# The programs refuse a site whose certificate has lapsed, and rightly so. This tells a
# maintainer beforehand, every Monday from .github/workflows/portal-drift.yml, which hosts to
# write to. With no argument it asks every publisher of files and every map service. It needs
# bash, curl 7.88 or later and openssl. Certificates are always checked.
#
# Prints one line for each host. Exits 1 when a certificate has less than 14 days left or is
# refused, otherwise 2 when a host did not answer, and 0 when all is well.

set -euo pipefail

cd "$(dirname "$0")/.."

DAYS=14
HOSTS=(www.finances.gov.tn www.energiemines.gov.tn www.onagri.nat.tn www.bct.gov.tn
  www.marchespublics.gov.tn www.ins.tn ec.europa.eu comtradeapi.un.org
  www.watchwater.tn
  services-eu1.arcgis.com services5.arcgis.com earthquake.usgs.gov geo.vliz.be
  ggis.un-igrac.org services.seismofaults.eu maps.effis.emergency.copernicus.eu
  copernicus-dem-30m.s3.eu-central-1.amazonaws.com deafrica-input-datasets.s3.af-south-1.amazonaws.com
  deafrica-services.s3.af-south-1.amazonaws.com opentopography.s3.sdsc.edu
  esa-worldcover.s3.eu-central-1.amazonaws.com io-10m-annual-lulc.s3.amazonaws.com
  isdasoil.s3.amazonaws.com storage.googleapis.com
  s3.waw4-1.cloudferro.com cdn.proj.org
  dmsdata.cr.usgs.gov data.worldpop.org rest.emodnet-bathymetry.eu
  gis.ngdc.noaa.gov)
[ $# -gt 0 ] && HOSTS=("$@")

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# The system's certificates and the two intermediates this project carries, as in
# scripts/probe-publications.sh.
TRUST=()
for system in "${SSL_CERT_FILE:-}" /etc/ssl/certs/ca-certificates.crt \
  /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/cert.pem; do
  if [ -n "$system" ] && [ -r "$system" ]; then
    cat "$system" crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem \
      crates/tn-http/assets/tuntrust-services-ca.pem > "$WORK/bundle.pem"
    TRUST=(--cacert "$WORK/bundle.pem")
    break
  fi
done

soon=0
unknown=0
for host in "${HOSTS[@]}"; do
  code=0
  curl -sS -A tunisia-open-data-mcp/probe --max-time 60 -o /dev/null -w '%{certs}' \
    ${TRUST[@]+"${TRUST[@]}"} "https://$host/robots.txt" \
    > "$WORK/certs" 2> "$WORK/error" || code=$?
  said=$(head -n 1 "$WORK/error" | tr -d '\r')
  # The first certificate printed is the host's own.
  if [ "$code" = 60 ]; then
    echo "$host: refused. $said"
    soon=1
  elif ! until=$(openssl x509 -noout -enddate < "$WORK/certs" 2> /dev/null); then
    echo "$host: not known. ${said:-curl printed no certificate}"
    unknown=1
  elif openssl x509 -noout -checkend $((DAYS * 86400)) < "$WORK/certs" > /dev/null; then
    echo "$host: good until $(tr -d '\r' <<< "${until#notAfter=}")"
  else
    echo "$host: runs out within $DAYS days, on $(tr -d '\r' <<< "${until#notAfter=}")"
    soon=1
  fi
done

[ "$soon" = 0 ] || exit 1
[ "$unknown" = 0 ] || exit 2
