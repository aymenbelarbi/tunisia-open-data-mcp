# Troubleshooting

## Purpose
Symptom-first guide to the failures this family actually produces. Measured behaviour is
recorded in `docs/07-reference/RECON-2026-08.md`.

---

## TLS: "unable to get local issuer certificate" on `*.data.gov.tn`

**Cause.** The portal ships the wrong intermediate. The leaf `CN=*.data.gov.tn` is issued
by `Sectigo Public Server Authentication CA DV R36`, but the server presents the unrelated
legacy `Sectigo RSA Domain Validation Secure Server CA`. The chain cannot build. Browsers
work only because they chase the AIA extension; **rustls does not**.

**Confirm it:**
```sh
echo | openssl s_client -connect catalog.data.gov.tn:443 -servername catalog.data.gov.tn 2>&1 \
  | grep -E 'verify error|Verification error'
```

**Fix.** Ensure the pinned intermediate is present and unexpired:
```sh
curl -sS -o /tmp/inter.crt http://crt.sectigo.com/SectigoPublicServerAuthenticationCADVR36.crt
openssl x509 -inform DER -in /tmp/inter.crt -noout -subject -dates
```
It should be `Sectigo Public Server Authentication CA DV R36`, valid to 2036-03-21.

**Never** set `danger_accept_invalid_certs` or pass `-k`. The `Safety guards` step of the
local gate (`./scripts/ci-local.sh`) greps for these and fails. If the pin has expired or the portal has fixed its chain, update the pin — do not
bypass verification.

Affects MCP-01 and MCP-09 (both are `*.data.gov.tn`).

---

## TLS errors that are your network, not the portal

Before treating any certificate failure as a portal defect, check whether something
between you and the portal is re-terminating TLS — a corporate middlebox, or the egress
proxy used by some CI sandboxes. Those substitute their own chain, so what you are
diagnosing is the middlebox.

The tell is a certificate error that **changes when proxy environment variables change**:

```sh
# same command, two results = interception, not a portal problem
cargo test -p tn-http --features live-tests --test live_tls
env -u HTTPS_PROXY -u https_proxy cargo test -p tn-http --features live-tests --test live_tls
```

Confirm what the peer actually presents:

```sh
echo | openssl s_client -connect catalog.agridata.tn:443 -servername catalog.agridata.tn 2>/dev/null \
  | grep -E '^( [0-9] s:| [0-9] i:|Verification)'
```

If the issuer is not the portal's real CA, the chain you are debugging is not the portal's.

### `NameConstraintViolation`, and why curl disagrees with the server

The specific failure an intercepting proxy produces most often here:

```
invalid peer certificate: Other(OtherError(NameConstraintViolation))
```

The middlebox's CA carries **name constraints** — a permitted-subtree list bounding which
domains it may issue for — and the portal you are reaching is outside it. rustls enforces
name constraints; OpenSSL historically does not apply them to the same extent, so **curl
succeeds against the same host that these servers reject**. That divergence is the
signature: if `curl` returns 200 and `list_portals` reports the portal unavailable, this is
almost certainly why.

Observed on 2026-08-03 in a sandbox whose egress gateway MITMs all outbound TLS:
`catalog.agridata.tn` and `catalogue-data.transport.tn` failed from the client while curl
fetched both. `catalog.data.gov.tn` kept working, because its pinned profile takes a
different verification path.

**Do not "fix" this by relaxing verification.** The name constraint is doing its job;
the CA is not authorised for that name. Either add the middlebox CA to the system trust
store with constraints that cover the portals, or route these hosts around the proxy.
The local gate fails if a verification bypass appears anywhere in the tree.

`list_portals` reports the full cause chain, so the certificate error is visible without
attaching a debugger:

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_portals","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | tn-opendata-mcp 2>/dev/null
```

It did not always. Until `describe_with_causes` landed, the reason was the outermost
message alone — *"transport failure contacting catalog.agridata.tn after 5 attempt(s)"* —
which restates the question. `thiserror`'s `Display` prints one level, and the
`e.to_string()` that built the diagnostic discarded the rest.

**Observed example.** `catalog.agridata.tn` and `catalogue-data.transport.tn` fail with
`InvalidCertificate(Other(OtherError(NameConstraintViolation)))` behind an intercepting
proxy, and succeed on the same machine with proxy variables unset. Their own chains
(TunTrust) are fine. This is why `agridata_needs_no_pin` is `#[ignore]`d by default.

Note this is the *opposite* of the `*.data.gov.tn` case below, which is a genuine portal
defect and reproduces everywhere.

**How to tell them apart in thirty seconds.** `curl` uses OpenSSL and the system CA bundle;
`tn-http` uses `rustls-platform-verifier`, which reads the same store but enforces name
constraints more strictly. So:

```sh
curl -sS -o /dev/null -w '%{http_code}\n' https://catalog.agridata.tn/api/3/action/status_show
```

- **`200` from curl but `NameConstraintViolation` from the server** → the proxy's CA, not
  the portal. Nothing to fix in this repository.
- **Both fail** → the portal, or the network path to it. Keep going down this runbook.

Do **not** "fix" this by switching the client to `tls_certs_only` with `webpki-roots`. It
looks appealing — identical trust on every platform — but it excludes the system store
entirely, so behind a proxy *every* host would fail, including the ones that work today.
The verifier choice in `tn_http::tls::build_client` records this decision; see its doc
comment for how reqwest 0.13 actually selects a verifier (it is `tls_certs_only` that
decides, **not** `tls_backend_rustls`).

---

## Portal returns HTTP 200 but the body is HTML, not JSON

**Cause.** Almost certainly pointed at `www.agridata.tn`, which is a marketing CMS that
answers **every path** with 200 HTML — including nonexistent ones. This is worse than a
404 because naive error handling treats it as success.

**Fix.** Use `https://catalog.agridata.tn/api/3/action/`. Keep `www.agridata.tn` off the
host allowlist entirely.

**Generalise:** always validate `Content-Type` and the CKAN `success` field, not just the
status code.

---

## HTTP 404 from a CKAN action that should exist

Check in order:

1. **Wrong host.** transport's API is `catalogue-data.transport.tn`, not
   `data.transport.tn`. openculture's prefix is `/api/3/action/`, not `/apiaction/`.
2. **`/en/` locale.** data.gov.tn and agridata serve only `fr` and `ar`; `/en/api/3/action/`
   returns 404. Use the bare `/api/3/action/`.
3. **openculture's CKAN changed under us.** It ran 2016-era 2.5.3, which lacks parts of the
   modern Action API, and reported 2.11.7 on 2026-12-11. Check the detected capability
   rather than assuming either.

---

## Connection reset on port 443

**Expected** for `www.openculture.gov.tn` and `dataportal.ins.tn` — neither serves HTTPS at
all. This is not a TLS trust failure; the port is closed.

Plaintext for these two hosts is declared in the compiled portal profiles
(`TlsProfile::for_host`), not in runtime configuration, and the first client built for each
logs it once. If a code change forced HTTPS on them, this is the symptom. A deployment that
must not use plaintext sets `TN_REFUSE_PLAINTEXT=1`, and these portals are then refused
rather than reset.

`agridata.tn` (apex, no `www.`) fails differently — its certificate covers `www.` only.

---

## Intermittent connection failures

| Portal | Behaviour | Handling |
|---|---|---|
| registre.data.gov.tn | 502 branded error page, seen on ~10 consecutive attempts | Retry with backoff; do not declare it down after one failure |
| opendata.interieur.gov.tn | DNS round-robins 3 IPs; intermittent TCP resets | Retry; **use GET, never HEAD** — HEAD is reset |
| dataportal.ins.tn | Transient `503 DNS resolution failure` | Retry; succeeded immediately on second attempt during recon |

If retries are exhausted, return a clear source-unavailable error. Do not serve stale rows
as if they were live.

---

## `datastore_search_sql` is not available in any tool

**Expected, and deliberate.** Arbitrary SQL composed by a model is an injection surface;
nothing in this family exposes one. Use `datastore_search` filters. If code is calling the
endpoint, that code is wrong and `read_only.rs` fails the build for it.

**If you are here because you found a 500:** that was true on 2026-08-01 and is not any
more. Re-tested 2026-08-17, the endpoint answers HTTP 200 with `"success": true`. A 500
today is a portal problem worth reporting, not the documented state.

---

## "Resource is not queryable"

**This is the majority case, not a bug.** Only 3.7% of national-catalog resources are
`datastore_active` (agridata is 62%; both measured 2026-08-17). The correct behaviour is to return the download link
and point at `read_tabular_resource`.

If the tool returns an *error* instead of that structured response, the degradation path
has regressed.

---

## Row data looks wrong: one column containing whole lines

**Known upstream defect.** Transport's `taxis-collectifs` table consumed its header row as
a column name — the field id is the literal string
`"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`.

Not fixable from our side. The parser should flag low header confidence rather than
presenting the dump as tidy data.

---

## Numbers arriving as strings

**Expected** on agridata: its climate tables are long-format with **every value typed
`text`**, including `valeur`. Parse numerically from the string; do not trust the declared
DataStore type.

---

## Field name lookups failing on openculture

At least one field id contains a stray space — `Nombre_de _emprunteurs`. Field ids must be
used verbatim as returned by the schema call, never reconstructed or normalised.

---

## INS: garbled text in cube names or descriptions

**Expected.** Cube names contain literal `&#x9;` tab entities and descriptions contain
mojibake — a stray Arabic combining mark inside the French word `Cِette`. Normalise
whitespace for display; never let a decoding failure drop the whole response.

---

## Theme list is full of UUIDs and `ntheme_test`

The code is reading `national_theme`, which is polluted with raw UUIDs and test data
(`ntheme_test` on 151 datasets). Switch to `group_list`, which returns clean slugs.

---

## industrie portal returns HTTP 503 on everything

**Expected as of 2026-08-17**, when it was last re-measured: 503 on every path, eleven
consecutive times, with a 798-byte generic maintenance page. The portal is parked — the
datasets are reachable through MCP-01, where `ministere-industrie` holds 221. See
`docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md`.

**A 500 here is now a change worth recording, not the documented state.** This section said
*"HTTP 500 on everything … Drupal 7 with a failed database; Apache is healthy but the
application is not"*, recorded 2026-08-01. Both halves were refuted on 2026-08-17: it is
503, and `/robots.txt` returns 503 too, so nothing supports the "only the database"
diagnosis. The cause is not observable from outside.
