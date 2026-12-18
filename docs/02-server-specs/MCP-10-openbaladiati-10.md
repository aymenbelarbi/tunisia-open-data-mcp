# MCP-10 — openbaladiati.tn Municipal Open Data

## 0. Document control
- **MCP name:** *(none — no server is built)*
- **Tier:** parked
- **Source portal:** http://openbaladiati.tn and http://app.openbaladiati.tn
- **Underlying platform:** WordPress (7.0.2 at first probe, 7.0.4 on 2026-08-17). It **does**
  serve the stock `wp/v2` REST API — see § 3.
- **Target language:** n/a
- **Dependency model:** none — content is reached through MCP-01.
- **Spec status:** **PARKED — permanently. The domain no longer publishes municipal data.**
- **Endpoints verified:** 2026-08-01; **re-verified 2026-08-17** — see
  `docs/07-reference/REVERIFY-2026-08-17.md` § 1.1

## 1. Why this file exists

This portal appears nowhere in the original documentation set, yet it carries a
meaningful share of the national catalog. It was discovered by sampling resource URLs
across `catalog.data.gov.tn`: **~204 of the sampled resources** (a sample; the full census on 2026-08-17 found **1,194**) are served from
`openbaladiati.tn` (143) and `app.openbaladiati.tn` (61) — more than `data.transport.tn`
(65) and comparable to `www.openculture.gov.tn` (163).

A portal supplying that much of the national catalog should not be invisible to
maintainers. This file records what it is and why nothing is built against it directly.

## 2. Domain

Municipal ("baladiati" — *my municipality*) open data: commune-level administrative,
budgetary and service data. Related municipal hosts also appear in the national catalog's
resource URLs, e.g. `www.commune-metouia.gov.tn` (9) and `www.commune-jendouba.gov.tn` (1).

## 3. Why no server is built

> **Rewritten 2026-08-17.** The original reason — "no API of any kind" — was **false**, and
> the true reason is worse. Both are recorded, because a reader who checks the old reason
> will find an API and conclude the parking was a mistake.

**The domain has been repurposed.** It is now a sixteen-post affiliate blog on real
estate, excavators, cosmetics and footwear, linking out to `lamode.tn`, `motors.tn` and
`itrend.tn`, served from `130.162.169.103` behind OVH's Tunisian nameservers. The
WordPress *site title* is still `open baladiati`, which is why a shallow check still reads
as the portal.

| Probe, 2026-08-17 | Result |
|---|---|
| `/wp-json/` namespaces | 5, **all stock WordPress**; 129 routes; no custom namespace |
| Registered post types | 11, all stock. No `dataset` type |
| Media library | **16 items — 11 jpg, 2 jpeg, 2 png, 1 webp.** No CSV, XLSX or PDF |
| Pages | **0** |
| Search `baladia` / `municipal` / `commune` | **0 / 0 / 0 hits** |
| `app.openbaladiati.tn` | **NXDOMAIN**, returned with the zone's own authoritative SOA |

**The API question is settled the other way and it does not matter.** `wp/v2` is enabled,
anonymous-readable, on both schemes, with working pagination. The original claim was
asserted without testing `/wp-json/`. It changes nothing: there is nothing municipal in
it to serve.

`app.openbaladiati.tn` returning NXDOMAIN **from the authoritative nameservers** is not a
transport hiccup, which is how § 6 recorded it. No retry will change it.

`http://openbaladiati.tn/api/3/action/status_show` → **404**, still not CKAN. Confirmed.

## 4. Supported access path

> **This access path does not work, measured 2026-08-17.** The metadata is reachable; the
> resources are not. A full census — not a sample — found **1,194** resources in the
> national catalog pointing at these hosts (900 + 294), including **689 CSV and 37 XLSX**.
> A random sample of twelve returned **HTTP 404, twelve out of twelve**. Both hosts were
> therefore taken off the resource allowlist and the transport-security table in #209, and a
> resource on either is answered as an unsupported resource that names the dead host, with no
> request made. See `docs/07-reference/REVERIFY-2026-08-17.md` § 1.2 and issue #59.

Use MCP-01 (`tn-datagovtn-mcp`). The harvested copies in `catalog.data.gov.tn` carry
normal CKAN metadata; only the resource download URLs point back at
`openbaladiati.tn`. Those downloads are not attempted: since #209 neither host is on the
allowlist, because `openbaladiati.tn` now serves an unrelated blog and an allowlisted name
is the only control on a portal-supplied resource URL. The `access` hint on such a resource
says it cannot be retrieved. `www.commune-metouia.gov.tn` and `www.commune-jendouba.gov.tn`,
the related municipal hosts in § 2, stay on the allowlist (`crates/tn-http/src/allowlist.rs`).

## 5. Re-check trigger

Revisit only if the municipality publishes a machine-readable interface. Signals worth
watching: a CKAN or DKAN instance appearing at a `data.` or `catalog.` subdomain, or a
`/wp-json/` REST route exposing structured dataset records rather than page content.
Checked weekly by `openbaladiati_still_publishes_no_dataset_interface` in `parked_live.rs`.
It fails when CKAN's action API (`/api/3/action/status_show`, which DKAN 7 also serves) or
DKAN 2's metastore answers JSON over HTTPS at `data.` or `catalog.`, or when the REST index
gains a dataset route. A catalogue at another path, or behind a certificate the standard
trust store rejects, would not fail it: the log names any subdomain that starts resolving,
for someone to look at.

## 6. Known limitations

- No API; no bulk export; no stable resource identifiers of its own.
- ~~`app.openbaladiati.tn` reachability is UNKNOWN~~ — **resolved 2026-08-17.** It is
  **NXDOMAIN from the zone's own authoritative nameservers**, so it can never be reached
  and no longer window would have helped. See
  [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md).
- ~~The ~204 figure is from a sample~~ — **superseded 2026-08-17** by a full census of
  every resource URL on the national catalog: **1,194 resources** across the two
  openbaladiati hosts (900 on `openbaladiati.tn`, 294 on `app.openbaladiati.tn`). The
  sample undercounted by three to six times. Every sampled download on the reachable host
  returned HTTP 404.
