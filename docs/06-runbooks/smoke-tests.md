# Smoke Tests

## Purpose
Cheap live checks confirming each portal still behaves as documented. Run after deployment,
after a portal incident, and on a schedule — **never in required CI**, because several
portals are measurably flaky and would produce false failures.

Full evidence and the re-verification script live in `docs/07-reference/RECON-2026-08.md`.

## Prerequisite: the TLS bundle for `*.data.gov.tn`

```sh
curl -sS -o /tmp/inter.crt http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt
openssl x509 -inform DER -in /tmp/inter.crt -out /tmp/inter.pem
cat /etc/ssl/certs/ca-certificates.crt /tmp/inter.pem > /tmp/bundle-fixed.pem
```

## Per-portal checks

```sh
# MCP-01 — expect ckan_version 2.9.7 and count ~2897
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://catalog.data.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://catalog.data.gov.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-02 — expect ~1132
curl -sS "https://catalog.agridata.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-03 — expect "Method not allowed" on all four (no POST needed)
for op in GetData GetStructure GetDataBorders GetDimensionElements; do
  printf '%s: ' "$op"
  curl -sS "http://dataportal.ins.tn/WebApi/$op" | grep -o 'Method not allowed\|Endpoint not found'
done

# MCP-03 — expect 78 cubes
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>' \
| grep -c '<Source '

# MCP-04 — expect ~136
curl -sS "https://catalogue-data.transport.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-05 — expect 2.11.7 (2.5.3 until 2026), 328 (HTTP only — https resets)
curl -sS "http://www.openculture.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'

# MCP-06 — expect "sur 210" in the listing
curl -sS "https://opendata.interieur.gov.tn/fr/datas/index" | grep -o 'sur [0-9]*'

# MCP-07 — expect 7 distinct xlsx filenames
curl -sS "https://www.environnement.gov.tn/open-data" | grep -o 'inventaire_[A-Z]*\.xlsx' | sort -u

# MCP-08 — expect 500 (still dead)
curl -sS -o /dev/null -w '%{http_code}\n' "http://data.industrie.gov.tn/"

# MCP-09 — expect 6 cards
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees" | grep -c 'data__card"'
```

## Negative checks — these must keep failing

If any of these starts succeeding, a documented limitation has changed and the specs need
revisiting. That is a finding, not a fix.

`datastore_search_sql` **used to be the first check here**, asserting a 500. It was
removed on 2026-08-17 because it started passing in the wrong direction: the endpoint
answers HTTP 200 with `"success": true` now. There is nothing left to smoke-test — the
reason it is not implemented is that arbitrary SQL from a model is an injection surface,
which is a property of this project and not of the portal, and `read_only.rs` checks it
offline on every `cargo test`.

```sh
# www.agridata.tn must still be a CMS, not an API (returns 200 HTML, not JSON)
curl -sS "http://www.agridata.tn/api/3/action/status_show" | head -c 40

# these hosts must still be wrong
curl -sS -o /dev/null -w 'transport old host: %{http_code}\n' "http://data.transport.tn/api/3/action/status_show"
curl -sS -o /dev/null -w 'openculture apiaction: %{http_code}\n' "http://www.openculture.gov.tn/apiaction/status_show"
```

## MCP-level smoke test

For each stdio binary, via the MCP inspector or an `examples/` client config:

1. `tools/list` returns a deterministic, non-empty list.
2. One discovery call succeeds against the live portal.
3. **One call against a resource with `datastore_active: false`** returns the documented
   graceful degradation — a download link and a pointer to `read_tabular_resource` — not an
   error. This is the majority path on the national catalog and the easiest thing to
   regress.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
