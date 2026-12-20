# MCP-10 — openbaladiati.tn Municipal Open Data

No program reads openbaladiati.tn: no server is built, and the parking is permanent, because the
domain no longer publishes municipal data. The probes of 2026-08-17 found a sixteen-post
affiliate blog. The harvested copies of its datasets stay reachable as metadata through MCP-01
(`tn-datagovtn-mcp`), but their resource downloads point at the dead hosts and are not attempted.
This page tells a reviewer or contributor what the domain is, why nothing is built, and what
would reopen the decision.

![The assistant finds a municipal dataset through tn-datagovtn-mcp in the national catalog, whose harvested metadata is normal CKAN metadata. The resource download URL points back at openbaladiati.tn or app.openbaladiati.tn. Neither host is on the allowlist, so no request is made and the resource is answered as unsupported, naming the dead host. The related municipal hosts www.commune-metouia.gov.tn and www.commune-jendouba.gov.tn stay on the allowlist.](../assets/diagrams/openbaladiati-access-path.svg)

| | |
|---|---|
| Portal | http://openbaladiati.tn and http://app.openbaladiati.tn |
| Platform | WordPress (7.0.2 at first probe, 7.0.4 on 2026-08-17). It serves the stock `wp/v2` REST API (see § 3) |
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

The portal appears nowhere in the original documentation set, yet it carries a meaningful share
of the national catalog. Sampling resource URLs across `catalog.data.gov.tn` found about 204 of the sampled resources
(a sample; the full census on 2026-08-17 found 1,194) served from `openbaladiati.tn` (143) and
`app.openbaladiati.tn` (61). That is more than `data.transport.tn`
(65) and comparable to `www.openculture.gov.tn` (163).

A portal supplying that much of the national catalog should not be invisible to maintainers.
This file records what it is and why nothing is built against it directly.

## 2. What the name means

"Baladiati" means "my municipality". The portal is municipal open data: commune-level
administrative, budgetary and service data. Related municipal hosts also appear in the national
catalog's resource URLs, for example `www.commune-metouia.gov.tn` (9) and
`www.commune-jendouba.gov.tn` (1).

## 3. Why no server is built

The domain has been repurposed. It is now a sixteen-post affiliate blog on real estate,
excavators, cosmetics and footwear, linking out to `lamode.tn`, `motors.tn` and `itrend.tn`,
served from `130.162.169.103` behind OVH's Tunisian nameservers. The WordPress site title is
still `open baladiati`, which is why a shallow check still reads as the portal.

| Probe, 2026-08-17 | Result |
|---|---|
| `/wp-json/` namespaces | 5, all stock WordPress; 129 routes; no custom namespace |
| Registered post types | 11, all stock. No `dataset` type |
| Media library | 16 items: 11 jpg, 2 jpeg, 2 png, 1 webp. No CSV, XLSX or PDF |
| Pages | 0 |
| Search `baladia` / `municipal` / `commune` | 0 / 0 / 0 hits |
| `app.openbaladiati.tn` | NXDOMAIN, returned with the zone's own authoritative SOA |

The portal does have an API: `wp/v2` is enabled, anonymous-readable, on both schemes, with
working pagination. That changes nothing, because there is nothing municipal in it to serve.

`app.openbaladiati.tn` returns NXDOMAIN from the authoritative nameservers. That is not a
transport hiccup, and no retry will change it.

`http://openbaladiati.tn/api/3/action/status_show` answers 404, so the portal is still not CKAN.

## 4. Supported access path

This access path does not work for resources, measured 2026-08-17. The metadata is reachable;
the resources are not. A full census, not a sample, found 1,194 resources in the national
catalog pointing at these hosts (900 + 294), including 689 CSV and 37 XLSX. A random sample of
twelve returned HTTP 404, twelve out of twelve. Both hosts were therefore taken off the resource
allowlist and the transport-security table in #209, and a resource on either is answered as an
unsupported resource that names the dead host, with no request made. See
`docs/07-reference/REVERIFY-2026-08-17.md` § 1.2 and issue #59.

Use MCP-01 (`tn-datagovtn-mcp`). The harvested copies in `catalog.data.gov.tn` carry normal CKAN
metadata; only the resource download URLs point back at `openbaladiati.tn`. Those downloads are
not attempted: since #209 neither host is on the allowlist, because `openbaladiati.tn` now
serves an unrelated blog and an allowlisted name is the only control on a portal-supplied
resource URL. The `access` hint on such a resource says it cannot be retrieved.
`www.commune-metouia.gov.tn` and `www.commune-jendouba.gov.tn`, the related municipal hosts in
§ 2, stay on the allowlist (`crates/tn-http/src/allowlist.rs`).

## 5. Re-check trigger

Reconsider only if the municipality publishes a machine-readable interface. The signals worth
watching are a CKAN or DKAN instance appearing at a `data.` or `catalog.` subdomain, or a
`/wp-json/` REST route exposing structured dataset records rather than page content.

`openbaladiati_still_publishes_no_dataset_interface` in `parked_live.rs` checks it weekly. It
fails when CKAN's action API (`/api/3/action/status_show`, which DKAN 7 also serves) or DKAN 2's
metastore answers JSON over HTTPS at `data.` or `catalog.`, or when the REST index gains a
dataset route. A catalogue at another path, or behind a certificate the standard trust store
rejects, would not fail it: the log names any subdomain that starts resolving, for someone to
look at.

## 6. Known limitations

- The domain has no dataset API, no bulk export and no stable resource identifiers of its own.
- `app.openbaladiati.tn` is NXDOMAIN from the zone's own authoritative nameservers, so it can
  never be reached and no longer wait would help. See
  [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md).
- A full census of every resource URL on the national catalog, 2026-08-17, found 1,194 resources
  across the two hosts (900 on `openbaladiati.tn`, 294 on `app.openbaladiati.tn`). The earlier
  sample of about 204 undercounted by three to six times. Every sampled download on the
  reachable host returned HTTP 404.
