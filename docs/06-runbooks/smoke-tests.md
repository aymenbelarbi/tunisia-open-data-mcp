# Smoke Tests

This runbook gives an operator the cheap live checks that confirm each portal still behaves as
documented, and the steps to run them. Run them after a deployment, after a portal incident and
on a schedule you keep. Never run them in the local gate (`./scripts/ci-local.sh`): several
portals are measurably flaky and would produce false failures. `.github/workflows/portal-drift.yml`
schedules the Rust live suites every Monday, and they run then only in the weeks GitHub starts
the job. To run them yourself, see [Running the live suites](#running-the-live-suites).

Full evidence and the re-verification script are in `docs/07-reference/RECON-2026-08.md`. The
expected values below are as of the last re-verification,
[`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md). Counts drift upward between
re-verifications, so a figure a little above the one expected is not a finding.

![Run the live checks after a deployment, after a portal incident or on a schedule you keep. First install the TLS bundle for the data.gov.tn hosts. Then ask each portal and compare with what it should answer, run the negative checks that must keep failing, run the live test suites, and test each program through MCP. When a check fails, run it again before filing it, because a portal that is down or flaky is a finding about the portal and not a regression.](../assets/diagrams/smoke-test-order.svg)

## Prerequisite: the TLS bundle for `*.data.gov.tn`

`catalog.data.gov.tn` and `registre.data.gov.tn` do not send the certificate that issued theirs,
so `curl` needs it added to its trust bundle. Take it from this repository and not from the
network. Run these from the repository root:

```sh
PIN=crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem
openssl x509 -in "$PIN" -noout -fingerprint -sha256
BUNDLE="$(mktemp)"
cat /etc/ssl/certs/ca-certificates.crt "$PIN" > "$BUNDLE"
```

The second command must print this SHA-256 fingerprint, the one of the vendored file as
computed on 2026-12-19. Stop if it prints anything else:

```text
sha256 Fingerprint=8C:54:C3:34:B6:6B:A4:E4:26:77:2A:F4:A3:F9:13:6C:19:A1:AE:C7:29:FD:B2:8C:53:5C:07:A5:A4:EF:22:E0
```

`scripts/check-runbook-trust-anchors.sh` holds every runbook to two rules:

- No certificate is fetched over plain HTTP. Anyone on the path could supply another one.
- The bundle is a new private file from `mktemp`, and not a fixed name under `/tmp` that
  another local user could create first. Remove it when you are done: `rm "$BUNDLE"`.

`/etc/ssl/certs/ca-certificates.crt` is the Debian and Ubuntu path of the system bundle; use
your system's own file elsewhere.

## What each portal should answer

Run these in the shell where you set `$BUNDLE`. The comment above each command says what
it should print and, where known, the date it was measured.

```sh
# MCP-01: expect ckan_version 2.9.7 and count ~2953 (2026-12-21)
curl -sS --cacert "$BUNDLE" \
  "https://catalog.data.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'
curl -sS --cacert "$BUNDLE" \
  "https://catalog.data.gov.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-02: expect ~1167 (2026-12-21)
curl -sS "https://catalog.agridata.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-03: expect "Method not allowed" on all four (no POST needed). On 2026-12-11 and
# again on 2026-12-21 INS answered `IncorrectRequest` to every request made from the
# development network and 403 on its home page, while GitHub's runners had data on
# 2026-12-07. Later on 2026-12-21 GitHub's runners and requests of any shape were refused
# too (REVERIFY-2026-12-21 § 2, § 10 and § 11). In Tunis its pages answered 200 on
# 2027-01-01; no POST was tried there (REVERIFY-2027-01-01 § 4).
for op in GetData GetStructure GetDataBorders GetDimensionElements; do
  printf '%s: ' "$op"
  curl -sS "http://dataportal.ins.tn/WebApi/$op" | grep -o 'Method not allowed\|Endpoint not found'
done

# MCP-03: expect 78 cubes (2026-08-01). EXPECTED TO PRINT 0 while INS refuses, as it did on
# 2026-12-21. `list_ins_cubes` still answering is not a sign the portal is back: it then
# uses the catalogue recorded on 2026-08-02 and says so.
curl -sS -X POST "http://dataportal.ins.tn/WebApi/GetStructure" \
  -H 'Content-Type: text/xml; charset=UTF-8' --data '<QueryMessage></QueryMessage>' \
| grep -c '<Source '

# MCP-04: EXPECTED TO FAIL since 2026-10-12: the TLS connection is reset after the
# ClientHello, and port 80 does not connect. It answered 136 on 2026-08-01. If this
# prints a count, the outage is over: update KNOWN-LIMITATIONS § "MCP-04 transport" and
# remove item OA-22 from docs/01-program/OWNER-ACTIONS.md.
curl -sS --max-time 30 "https://catalogue-data.transport.tn/api/3/action/package_search?rows=0" | jq -r '.result.count'

# MCP-05: expect 2.11.7 (2.5.3 until 2026), 328 (HTTP only — https resets)
curl -sS "http://www.openculture.gov.tn/api/3/action/status_show" | jq -r '.result.ckan_version'

# MCP-06: expect "sur 210" in the listing (2026-08-17)
curl -sS "https://opendata.interieur.gov.tn/fr/datas/index" | grep -o 'sur [0-9]*'

# MCP-07: expect 7 distinct xlsx filenames (2026-08-01)
curl -sS "https://www.environnement.gov.tn/open-data" | grep -o 'inventaire_[A-Z]*\.xlsx' | sort -u

# MCP-08: expect 503 on every path (since 2026-08-17; it was 500 before that)
curl -sS -o /dev/null -w '%{http_code}\n' "http://data.industrie.gov.tn/"

# MCP-09: expect 6 cards (2026-08-17). Registre answers 502 about four times in five;
# a 502 is the portal being flaky and not a finding: try again.
curl -sS --cacert "$BUNDLE" \
  "https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees" | grep -c 'data__card"'
```

## Negative checks: these must keep failing

If any of these starts succeeding, a documented limitation has changed and the specs need
reconsidering. That is a finding and not a fix.

There is no check for `datastore_search_sql`. As of 2026-08-17 the endpoint answers HTTP 200
with `"success": true`, so a smoke test would only record that the portal allows it. The tool
is not implemented because arbitrary SQL from a model is an injection surface, which is a
property of this project and not of the portal, and `read_only.rs` checks that offline on every
`cargo test`.

```sh
# www.agridata.tn must still be a CMS, not an API (returns 200 HTML, not JSON)
curl -sS "http://www.agridata.tn/api/3/action/status_show" | head -c 40

# these hosts must still be wrong
curl -sS -o /dev/null -w 'transport old host: %{http_code}\n' "http://data.transport.tn/api/3/action/status_show"
curl -sS -o /dev/null -w 'openculture apiaction: %{http_code}\n' "http://www.openculture.gov.tn/apiaction/status_show"
```

## Maps and grids

Every layer and every grid that `tn-geo-mcp` reads has a live check. The weekly workflow runs it, no gate does, and this
runs it by hand:

```sh
cargo test --locked -p tn-geo-server --features live-tests --test geo_live -- --ignored --nocapture
```

| It looks at | It asks for | The layer is as it was when | It costs the publishers |
|---|---|---|---|
| the 21 layers of places and zones | the whole layer, as the tool reads it, past the cache and the dated copy | the columns are there, and the number of records is within 10% of the one in `features.toml`. A layer of events may have more | at most 27 requests, in 41 s on 2027-01-02 |
| the 19 grids | one cell near Ras Jebel, for the month or the year that was compared with another reader | the number is the one in `fixtures/geo/grid-parts/compared.tsv` | at most 71 requests, in 31 s on 2027-01-02 |
| the dated copies | nothing | none is older than 366 days | none |

The file of the coast has 2.3 GB. Only its first 16 bytes are asked for, and its length tells whether it is still the file
that was summarised.

Each layer prints one line.

| The line says | What happened | What to do |
|---|---|---|
| `same` | the layer is as it was | set `looked_on` of the layer to the day of the run, and remove its `no_answer_on` |
| `skip` | the publisher did not answer, or its certificate has run out | set `no_answer_on` of the layer to the day of the run. The issue labelled `portal-unreachable` counts the host ([how](incident-response.md#upstream-outage)) |
| the test fails and names the layer | a column has another name, records are gone, a number moved, or a copy is old | open the address of the layer in `features.toml` or `grids.toml` and compare. [A layer of places](geo-data.md) and [a layer of a grid](resource-map.md#a-layer-of-a-grid) say how to take over a new edition |

Both days are in the answer of `list_geographic_layers`, as `checked_on` and `no_answer_on`.

On 2027-01-02, 18 of the 21 layers and all 19 grids were as they were. The schools did not answer, and the hill lakes and
the rainfall stations are on a site whose certificate has run out.

Two more programs ask these hosts, and neither is part of a gate:

```sh
./scripts/check-publisher-certificates.sh
cargo run --locked --release -p tn-geo-server --example grid_values
```

The first says which certificate runs out next. The second reads each of the 19 grids at eight places
and prints one line for each number. A line with `"absent": "not_read"`, or one that begins with `#` and a reason, is a
publisher that did not answer: try again before you look further. To know whether a number is right, give the output to
`scripts/check-grids.py` ([how](resource-map.md#a-layer-of-a-grid)).

## Running the live suites

The `*_live.rs` test files exercise the real portals and are ignored by default. Each crate's
`live-tests` feature enables them. This command checks the resource map, which tells you
whether the pinned resource ids still resolve:

```sh
cargo test --locked -p tn-ckan-server --features live-tests --test resource_map_live -- --ignored --nocapture
```

The other suites are in `crates/tn-ckan-server/tests/`, `crates/tn-html-crawl/tests/`,
`crates/tn-ins-client/tests/`, `crates/tn-geo-server/tests/` and `tests/conformance/tests/`. The list the workflow ran is in
`.github/workflows/portal-drift.yml`.

A suite skips when nobody can read the site: there is no connection, or its certificate has run out. Every other answer is
judged, and a failure from a portal that is flaky is a finding about the portal and not a regression: run again before
filing it.

### Publishers of files

The files of the three publishers can change in ways a portal does not. Two commands look for
such changes, and the weekly workflow runs both:

```sh
cargo test --locked -p tn-publications --features live-tests --test publications_live -- --ignored --nocapture
./scripts/check-publisher-certificates.sh
```

The first reads the six workbooks and the seven tables of the newest bulletin: 14 requests, one a second, in
22 seconds on 2026-12-28. It then opens five documents of the energy ministry, which is slow on some days,
and reads the tables of its newest report and its newest yearly balance: eight requests. Last it reads three months of the
agriculture observatory's wholesale prices: seven requests, in 7 seconds on 2026-12-28; and four of its rainfall
reports, found by their day, and the newest table of stations: ten requests, in
11 seconds on 2026-12-28. It prints how many figures and rows of that table were left out, and fails when a row was. The second makes three.

| It prints | It means | Do this |
|---|---|---|
| `ChangedPage` | The page no longer links the file, links two that fit, or no longer lists the bulletins | Open the page. If the file was renamed, correct the word its name is found by, in `crates/tn-publications/src/registry.rs` |
| `NewLayout` | The file is there, and a header, a unit, a row or its length is new | Withhold the publication, record the new file, then correct the rule and its test ([the rules](../02-server-specs/MCP-11-finances-gov-tn-11.md#3-how-a-workbook-is-read)) |
| `TotalOff` | A total is not the sum of its parts, or the two ratios to GDP disagree | Open the file at the column named. If the program misread it, withhold the publication. If the ministry's own figures disagree, add the year to `known_faults` in the registry, so that the answer says so |
| `information` | No budget law for this year yet | Nothing. It is the ministry's calendar |
| `skip` | The site did not answer | Run again later. The workflow counts the weeks |
| `runs out within 14 days`, or `refused` | The programs will refuse the site, or do already | Write to the publisher. Never turn the certificate check off |

To withhold a publication, set `withheld` to the reason in the registry, and release. Its tools then
give the reason and the ministry's page, and the other publications still answer.

## From abroad

Which sites answer depends on where the program runs, so the same calls are made from several places and compared (#702):

```sh
cargo build --release --locked
python3 scripts/check-routes.py target/release > here.tsv
```

It makes 15 calls, at least one with every program, and prints for each the route, the time and a checksum of the data. The
environment is passed on, so run it three times:

| Run | Settings | What to expect abroad | In Tunisia |
|---|---|---|---|
| 1 | none | `portal_unavailable` for sites closed that day, `copy` for the cubes and the schools | no error but for a site that is down |
| 2 | `TN_RELAY_URL` and its token | `relay` where run 1 failed, except for the sites a relay does not carry | `direct` everywhere |
| 3 | the same, with the relay stopped | as run 1 | `direct` everywhere |

Then compare two places: `python3 scripts/check-routes.py --compare tunis.tsv here.tsv` names each call whose data differ. Make
both runs within the hour. The weekly workflow makes run 1 from GitHub's network, which is abroad, and puts the table in its
summary.

On 2027-01-02, from a data centre abroad and with no relay, 6 of the 15 calls had data and 9 failed. Two of the six came from a dated copy.
Nobody has made the runs in Tunisia yet ([OA-59](../01-program/OWNER-ACTIONS.md#oa-59-run-the-relay-and-the-programs-on-a-machine-in-tunisia)).

## MCP-level smoke test

Run this for each stdio binary, with the MCP inspector or an `examples/` client config. The
release route does the first step for you with no network: `scripts/release-local.sh` starts
every server binary, requires an `initialize` answer and a `tools/list`, and requires a clean
exit ([release-local.md](release-local.md)).

1. `tools/list` returns a deterministic, non-empty list.
2. One discovery call succeeds against the live portal.
3. One call against a resource with `datastore_active: false` returns the documented graceful
   degradation, a download link and a pointer to `read_tabular_resource`, and not an error.
   This is the majority path on the national catalog and the easiest thing to regress.

<!-- refuted-endpoint-documented: this file references endpoints that live probing
     proved wrong, and explains why. See docs/07-reference/RECON-2026-08.md. -->
