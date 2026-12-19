# Limitation Log

> **This document has moved.** Limitations are maintained in one place.

- **Canonical limitations list:** [`docs/04-ops-reference/KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)
- **Measured evidence:** [`RECON-2026-08.md`](./RECON-2026-08.md)

## Dated log of limitations as they were discovered

| Date | Limitation | Status |
|---|---|---|
| 2026-08-01 | `*.data.gov.tn` ships the wrong TLS intermediate; chain will not build without a pin | Open — workaround in place; report upstream |
| 2026-08-01 | `datastore_search_sql` returns HTTP 500 with an HTML body on data.gov.tn | **Closed 2026-08-17 — not a limitation.** Re-tested: HTTP 200, `"success": true`. The endpoint is still not implemented, by design rather than necessity |
| 2026-08-01 | Only 3.7% of national-catalog resources are DataStore-queryable (192 of 5,157; re-measured 2026-08-17 by full enumeration, superseding a 7.5% sample) | Open — mitigated by `tabular` file reading |
| 2026-08-01 | `www.openculture.gov.tn` and `dataportal.ins.tn` serve no HTTPS | Open — plaintext declared explicitly |
| 2026-08-01 | `www.agridata.tn` returns HTTP 200 HTML for every path | Open — host excluded from allowlist |
| 2026-08-01 | `national_theme` polluted with UUIDs and `ntheme_test` (151 datasets) | Open — use `group_list` |
| 2026-08-01 | Transport `taxis-collectifs` header row consumed as a column name | Open — upstream defect |
| 2026-08-01 | data.industrie.gov.tn — Drupal 7 with a failed database, HTTP 500 everywhere | Open — portal parked. **2026-08-17: now 503 everywhere, no Drupal fingerprint; cause no longer observable** |
| 2026-08-01 | registre.data.gov.tn holds 6 entries, 3 test records, 0 open | Open — deprioritised |
| 2026-08-01 | Three CKAN versions in play; two portals omit `ckan_version` | Open — runtime capability detection |
| 2026-08-01 | INS `GetData` response schema unmapped | **Resolved 2026-08-03** — schema published at `http://dataportal.ins.tn/en/Api`; `get_ins_observations` ships |
| 2026-08-03 | A file harvested onto the HTTPS national catalog can still download over plain HTTP from a sector portal; the plaintext caveat keyed off the portal, not the fetched host | **Resolved 2026-08-03** — `rows::finish` takes the answer's `Source` (`Source::Download(url)` for a file), so the caveat follows the fetched host; `transport_caveat_live` covers the wiring |
| 2026-08-03 | INS drops an unrecognised `<Dimension Id>` filter instead of rejecting it, returning the whole cube with `State="Success"` — 251,141 observations / 29 MB on `C_NSO` | Mitigated — indicator and region dimensions come from the cube; ids a caller passes in `filters` are checked against the cube's declared dimensions (`Selection::validate_against`) and an unknown one is refused before the request |
| 2026-10-12 | `catalogue-data.transport.tn` stops answering: the TLS connection is reset after the ClientHello for any server name, and port 80 does not connect. Last answered 2026-10-05 | Open — the tools say there is no other portal to try; the drift run counts the weeks in #66 and escalates. A dead service and a filter on foreign addresses look the same from outside |
| 2026-12-11 | INS answers `IncorrectRequest` to every operation, and 403 on its home page, from the development network; GitHub's runners had data on 2026-12-07 | Open — not acted on; the weekly drift run tells whether INS changed or refuses some networks |
| 2026-08-17 | `openbaladiati.tn` is a sixteen-post affiliate blog with no municipal data, `app.openbaladiati.tn` does not resolve, and the 1,194 national-catalogue resources that point at them were dead (12 of 12 sampled answered 404; REVERIFY-2026-08-17 § 1.1–1.2) | Open — portal parked; both names left the download allowlist in #209 |
| 2026-08-01 | Interior portal detail-page URL pattern undetermined | **Closed 2026-08-15.** It is `https://{host}/{locale}/catalog/{slug}`; `tn-html-crawl` crawls all 210 detail pages and `interieur_live.rs` re-checks the census |

Add a dated row whenever a new limitation is discovered, and update the Status column when
one is resolved or an upstream fix lands. A limitation that disappears is itself a finding
— record it rather than deleting the row.
