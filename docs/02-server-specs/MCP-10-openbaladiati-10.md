# MCP-10 — openbaladiati.tn Municipal Open Data

## 0. Document control
- **MCP name:** *(none — no server is built)*
- **Tier:** parked
- **Source portal:** http://openbaladiati.tn and http://app.openbaladiati.tn
- **Underlying platform:** **WordPress 7.0.2**. No API of any kind.
- **Target language:** n/a
- **Dependency model:** none — content is reached through MCP-01.
- **Spec status:** **PARKED — documented for discoverability, not for implementation.**
- **Endpoints verified:** 2026-08-01 — see `docs/07-reference/RECON-2026-08.md`

## 1. Why this file exists

This portal appears nowhere in the original documentation set, yet it carries a
meaningful share of the national catalog. It was discovered by sampling resource URLs
across `catalog.data.gov.tn`: **~204 of the sampled resources** are served from
`openbaladiati.tn` (143) and `app.openbaladiati.tn` (61) — more than `data.transport.tn`
(65) and comparable to `www.openculture.gov.tn` (163).

A portal supplying that much of the national catalog should not be invisible to
maintainers. This file records what it is and why nothing is built against it directly.

## 2. Domain

Municipal ("baladiati" — *my municipality*) open data: commune-level administrative,
budgetary and service data. Related municipal hosts also appear in the national catalog's
resource URLs, e.g. `www.commune-metouia.gov.tn` (9) and `www.commune-jendouba.gov.tn` (1).

## 3. Why no server is built

- `http://openbaladiati.tn/` → 200 `text/html`, `<meta name="generator" content="WordPress 7.0.2">`,
  title "open baladiati".
- `http://openbaladiati.tn/api/3/action/status_show` → **404**. It is not CKAN.
- `http://app.openbaladiati.tn/` did not complete a connection during probing.

There is no machine-readable interface to integrate with. Building a WordPress scraper
would duplicate content that is already available, in structured CKAN form, through the
national catalog.

## 4. Supported access path

Use MCP-01 (`tn-datagovtn-mcp`). The harvested copies in `catalog.data.gov.tn` carry
normal CKAN metadata; only the resource download URLs point back at
`openbaladiati.tn`. This matters for the **host allowlist**: the shared HTTP client must
permit `openbaladiati.tn` and `app.openbaladiati.tn` as resource-download hosts, or
`readtabularresource` will refuse a large slice of legitimate municipal data.

## 5. Re-check trigger

Revisit only if the municipality publishes a machine-readable interface. Signals worth
watching: a CKAN or DKAN instance appearing at a `data.` or `catalog.` subdomain, or a
`/wp-json/` REST route exposing structured dataset records rather than page content.

## 6. Known limitations

- No API; no bulk export; no stable resource identifiers of its own.
- `app.openbaladiati.tn` reachability is UNKNOWN — it failed to connect during
  reconnaissance and was not retried across a longer window.
- The ~204 figure is from a sample of the national catalog, not a full census of this
  portal's holdings.
