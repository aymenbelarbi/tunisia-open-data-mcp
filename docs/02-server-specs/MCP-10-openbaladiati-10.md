# MCP-10 — openbaladiati.tn Municipal Open Data

`openbaladiati.tn` published the data of Tunisian municipalities. It no longer does: since 2026-08-17 at the
latest it is a blog that advertises shops. No program reads it. The national catalogue still describes its
datasets, and MCP-01 finds those descriptions, but the files are gone. This page says why, and what would reopen
the decision.

![The assistant finds a municipal dataset through tn-datagovtn-mcp in the national catalog, whose harvested metadata is normal CKAN metadata. The resource download URL points back at openbaladiati.tn or app.openbaladiati.tn. Neither host is on the allowlist, so no request is made and the resource is answered as unsupported, naming the dead host. The related municipal hosts www.commune-metouia.gov.tn and www.commune-jendouba.gov.tn stay on the allowlist.](../assets/diagrams/openbaladiati-access-path.svg)

| | |
|---|---|
| Portal | http://openbaladiati.tn and http://app.openbaladiati.tn |
| Platform | WordPress 7.0.4 on 2026-08-17, with its usual `wp/v2` API (§ 3) |
| Program | None |
| Dependency model | None: content is reached through MCP-01 |
| Status | Parked permanently. The domain no longer publishes municipal data |
| Endpoints verified | 2026-08-01; re-verified 2026-08-17, see `docs/07-reference/REVERIFY-2026-08-17.md` § 1.1 |

## Contents

- [1. Why this file exists](#1-why-this-file-exists)
- [2. What the name means](#2-what-the-name-means)
- [3. Why no server is built](#3-why-no-server-is-built)
- [4. Supported access path](#4-supported-access-path)
- [5. Re-check trigger](#5-re-check-trigger)
- [6. Known limitations](#6-known-limitations)

## 1. Why this file exists

A maintainer meets these two hosts all the time: many resources of the national catalogue point at them.

![One bar for the 1,194 resources of the national catalogue that pointed at the dead municipal hosts on 17 August 2026. 900 point at openbaladiati.tn, which is now an unrelated blog. 294 point at app.openbaladiati.tn, a name that no longer exists.](../assets/diagrams/openbaladiati-resources.svg)

The count covers the whole catalogue, on 2026-08-17. 689 of the files are CSV and 37 XLSX.

## 2. What the name means

"Baladiati" means "my municipality": budgets, services and administration, town by town. Two towns have hosts of
their own in the national catalogue: `www.commune-metouia.gov.tn` (9 resources in the sample of 2026-08-01) and
`www.commune-jendouba.gov.tn` (1).

## 3. Why no server is built

The site is a blog of sixteen posts on real estate, diggers, cosmetics and shoes, with links to `lamode.tn`,
`motors.tn` and `itrend.tn`. Its title is still `open baladiati`, so a quick look takes it for the portal.

| Asked on 2026-08-17 | Answer |
|---|---|
| `/wp-json/` | 5 namespaces and 129 routes, all of WordPress itself |
| Kinds of post | 11, all of WordPress. No `dataset` |
| Files | 16 pictures: 11 jpg, 2 jpeg, 2 png, 1 webp. No CSV, XLSX or PDF |
| Pages | 0 |
| Search for `baladia`, `municipal`, `commune` | 0, 0, 0 |
| `http://openbaladiati.tn/api/3/action/status_show` | 404: not CKAN |
| `app.openbaladiati.tn` | NXDOMAIN from the zone's own servers: no retry will change it |
| Where it is | `130.162.169.103`, with OVH's Tunisian name servers |

Its API works and anyone may read it. It holds nothing about municipalities.

## 4. Supported access path

| | Works? |
|---|---|
| Descriptions, through MCP-01 (`tn-datagovtn-mcp`) | yes: normal CKAN metadata |
| Files | no: twelve taken at random out of 1,194 (900 + 294) all answered 404. Neither host is on the allowlist (#209), so no request is made, and the `access` line of the resource says that it cannot be retrieved |
| Files of `www.commune-metouia.gov.tn` and `www.commune-jendouba.gov.tn` | yes: both are on the allowlist (`crates/tn-http/src/allowlist.rs`) |

The allowlist is the only control on an address that a portal supplies, so a host that now serves something else
must not be on it. Evidence: `docs/07-reference/REVERIFY-2026-08-17.md` § 1.2, and #59.

## 5. Re-check trigger

Look again if the municipalities publish data that a program can read.
`openbaladiati_still_publishes_no_dataset_interface` in `parked_live.rs` looks each week:

It fails when:

- CKAN (`/api/3/action/status_show`, which DKAN 7 answers too) or DKAN 2 answers JSON over HTTPS at `data.` or `catalog.`
- `/wp-json/` gains a route for datasets

A catalogue at another path, or with a certificate that is not trusted, would not make it fail. The log names any
new subdomain, for someone to look at.

## 6. Known limitations

| | |
|---|---|
| The domain | no data API, no export, no fixed identifiers |
| `app.openbaladiati.tn` | does not exist ([`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md)) |
| Files on the host that answers | every one tried returned 404 |
