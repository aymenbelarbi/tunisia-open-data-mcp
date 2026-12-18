# Smoke Tests

## Purpose
Cheap live checks confirming each portal still behaves as documented. Run after deployment,
after a portal incident, and on a schedule you keep — **never in the local gate
(`./scripts/ci-local.sh`)**, because several portals are measurably flaky and would produce
false failures. `.github/workflows/portal-drift.yml` schedules the Rust live suites weekly,
but GitHub Actions does not run on this account, so nothing runs them unless you do; see
[Running the live suites](#running-the-live-suites).

Full evidence and the re-verification script live in `docs/07-reference/RECON-2026-08.md`.
The expected values below are as of the last re-verification,
[`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md); counts drift upward
between them, so a figure a little above the one expected is not a finding.

## Prerequisite: the TLS bundle for `*.data.gov.tn`

```sh
curl -sS -o /tmp/inter.crt http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt
openssl x509 -inform DER -in /tmp/inter.crt -out /tmp/inter.pem
cat /etc/ssl/certs/ca-certificates.crt /tmp/inter.pem > /tmp/bundle-fixed.pem
```

## Per-portal checks

```sh
# MCP-01 — expect ckan_version 2.9.7 and count ~2946 (2026-12-11)
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://catalog.data.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://catalog.data.gov.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-02 — expect ~1164 (2026-12-11)
curl -sS "https://catalog.agridata.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-03 — expect "Method not allowed" on all four (no POST needed). On 2026-12-11 INS
# answered `IncorrectRequest` to every operation from the development network and 403 on
# its home page, while GitHub's runners had data on 2026-12-07: run these from more than
# one network before calling INS down (REVERIFY-2026-12-11 § 2).
for op in GetData GetStructure GetDataBorders GetDimensionElements; do
  printf '%s: ' "$op"
  curl -sS "http://dataportal.ins.tn/WebApi/$op" | grep -o 'Method not allowed\|Endpoint not found'
done

# MCP-03 — expect 78 cubes (2026-08-01)
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>' \
| grep -c '<Source '

# MCP-04 — EXPECTED TO FAIL since 2026-10-12: the TLS connection is reset after the
# ClientHello, and port 80 does not connect. It answered 136 on 2026-08-01. If this
# prints a count, the outage is over: see KNOWN-LIMITATIONS § "MCP-04 transport" and
# close #66.
curl -sS --max-time 30 "https://catalogue-data.transport.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-05 — expect 2.11.7 (2.5.3 until 2026), 328 (HTTP only — https resets)
curl -sS "http://www.openculture.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'

# MCP-06 — expect "sur 210" in the listing (2026-08-17)
curl -sS "https://opendata.interieur.gov.tn/fr/datas/index" | grep -o 'sur [0-9]*'

# MCP-07 — expect 7 distinct xlsx filenames (2026-08-01)
curl -sS "https://www.environnement.gov.tn/open-data" | grep -o 'inventaire_[A-Z]*\.xlsx' | sort -u

# MCP-08 — expect 503 on every path (since 2026-08-17; it was 500 before that)
curl -sS -o /dev/null -w '%{http_code}\n' "http://data.industrie.gov.tn/"

# MCP-09 — expect 6 cards (2026-08-17). Registre answers 502 about four times in five;
# a 502 is the portal being flaky, not a finding — try again.
curl -sS --cacert /tmp/bundle-fixed.pem \
  "https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees" | grep -c 'data__card"'
```

## Negative checks — these must keep failing

If any of these starts succeeding, a documented limitation has changed and the specs need
reconsidering. That is a finding, not a fix.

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

## Running the live suites

The `*_live.rs` test files exercise the real portals and are ignored by default; each
crate's `live-tests` feature enables them. The resource-map check, which tells you whether the
pinned resource ids still resolve, is:

```sh
cargo test --locked -p tn-ckan-server --features live-tests --test resource_map_live -- --ignored --nocapture
```

The other suites are in `crates/tn-ckan-server/tests/`, `crates/tn-html-crawl/tests/`,
`crates/tn-ins-client/tests/` and `tests/conformance/tests/`; the list the workflow ran is in
`.github/workflows/portal-drift.yml`. A failure from a portal that is down or flaky is a
finding about the portal, not a regression: run again before filing it.

## MCP-level smoke test

For each stdio binary, via the MCP inspector or an `examples/` client config. The release
route does the first step for you with no network: `scripts/release-local.sh` starts every
server binary, requires an `initialize` answer and a `tools/list`, and requires a clean
exit ([release-local.md](release-local.md)).

1. `tools/list` returns a deterministic, non-empty list.
2. One discovery call succeeds against the live portal.
3. **One call against a resource with `datastore_active: false`** returns the documented
   graceful degradation — a download link and a pointer to `read_tabular_resource` — not an
   error. This is the majority path on the national catalog and the easiest thing to
   regress.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
