#!/usr/bin/env bash
# Do the three publishers of files answer, how fast, and with how many files? (#553)
#
#   ./scripts/probe-publications.sh            prints a Markdown table; changes nothing
#
# The finance ministry, the energy ministry and the agriculture observatory (ONAGRI) publish
# their figures as files on their own sites, with no interface to ask. This asks each site
# for the pages that list those files and for the headers of one file, and prints what it got:
# the status, the seconds, the size and the number of files linked. The evidence document,
# docs/07-reference/RECON-2026-12-27.md, quotes its output.
#
# Anyone can run it. A run from a network in Tunisia is worth most, because the project
# measures from abroad: add the table to issue #553 and say which provider you used. It reads
# public pages only, waits a second between two requests, sends nothing about you, and needs
# bash and curl. Certificates are always checked.
#
# Exits 0 when every request got an answer of 200, and 1 otherwise.

set -euo pipefail

cd "$(dirname "$0")/.."

AGENT="tunisia-open-data-mcp/probe"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# The system's certificates and the two intermediates this project carries: the finance
# ministry's authority (TunTrust) is one of them.
BUNDLE="$WORK/bundle.pem"
for system in "${SSL_CERT_FILE:-}" /etc/ssl/certs/ca-certificates.crt \
  /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/cert.pem; do
  if [ -n "$system" ] && [ -r "$system" ]; then
    cat "$system" crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem \
      crates/tn-http/assets/tuntrust-services-ca.pem > "$BUNDLE"
    break
  fi
done
TRUST=()
[ -s "$BUNDLE" ] && TRUST=(--cacert "$BUNDLE")

FINANCE=https://www.finances.gov.tn
ENERGY=https://www.energiemines.gov.tn
ONAGRI=https://www.onagri.nat.tn
failed=0

# ask <what> <how: GET or HEAD> <pattern of the files to count, or -> <url>
ask() {
  local what=$1 how=$2 pattern=$3 url=$4 seen status seconds bytes count="" note=""
  local options=(-sS -A "$AGENT" --max-time 60 -o "$WORK/body" -D "$WORK/head"
    -w '%{http_code} %{time_total} %{size_download}')
  [ "$how" = HEAD ] && options+=(-I)
  : > "$WORK/body"
  : > "$WORK/head"
  if seen=$(curl "${options[@]}" ${TRUST[@]+"${TRUST[@]}"} "$url" 2> "$WORK/error"); then
    read -r status seconds bytes <<< "$seen"
  else
    status="no answer" seconds="-" bytes="-"
    note=$(tr -d '|\r\n' < "$WORK/error" | cut -c1-120)
  fi
  [ "$status" = 200 ] || failed=1
  if [ "$how" = HEAD ]; then
    bytes=$(header content-length)
    note="${note}last changed: $(header last-modified); ETag: $(header etag)"
  elif [ "$pattern" != - ]; then
    count=$({ grep -oiE "href=\"[^\"]*\.($pattern)[^\"]*\"" "$WORK/body" || true; } | sort -u | wc -l | tr -d ' ')
  fi
  printf '| %s | %s | %s | %s | %s | %s |\n' "$what" "$status" "$seconds" "$bytes" "$count" "$note"
  sleep 1
}

# header <name>: its value in the last answer, or "none"
header() {
  local value
  value=$({ grep -i "^$1:" "$WORK/head" || true; } | tail -1 | cut -d: -f2- | tr -d '\r|' | sed 's/^ *//')
  echo "${value:-none}"
}

printf 'Asked on %s, with %s.\n\n' "$(date -u '+%Y-%m-%d %H:%M UTC')" "$(curl --version | head -1 | cut -d' ' -f1,2)"
printf '| Address | Status | Seconds | Bytes | Files linked | Headers or error |\n|---|---|---|---|---|---|\n'

ask "Finance: results of the budget" GET xls "$FINANCE/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat"
ask "Finance: revenue" GET xls "$FINANCE/fr/les-indicateurs/ressources"
ask "Finance: spending" GET xls "$FINANCE/fr/les-indicateurs/depenses"
ask "Finance: one workbook" HEAD - "$FINANCE/sites/default/files/users/user93/S%C3%A9rie%20service%20de%20la%20dette%20publique.xls"
ask "Energy: publications" GET pdf "$ENERGY/fr/tc/publications/"
ask "ONAGRI: daily rainfall, newest 100" GET pdf "$ONAGRI/Pluviometrie-journaliere/fr/181?limit=100&page=1"
ask "ONAGRI: wholesale market prices" GET 'html?' "$ONAGRI/Marche-de-gros-bir-el-kasaa/fr/62"
ask "ONAGRI: dams" GET pdf "$ONAGRI/Situation-des-barrages/fr/19"

exit "$failed"
