# Changelog

## Unreleased

### Added
- `docs/07-reference/RECON-2026-08.md` — measured ground truth for all portals, with
  reproducible evidence and a re-verification script. This is now the source of truth for
  endpoint facts.
- `docs/02-server-specs/MCP-10-openbaladiati-10.md` — documents a municipal portal that
  supplies ~204 resources to the national catalog but appeared nowhere in the docs.
- Content for the nine previously empty runbook and reference stub files.
- An evidence rule in `Claude.md`: an endpoint may be labelled "Confirmed" or "Verified"
  only if backed by a live probe recorded in the reconnaissance document.

### Fixed — spec claims corrected against live probing
- **MCP-01** — platform is CKAN **2.9.7**, not "CKAN v3"; canonical base is
  `/api/3/action/` (the `/en/` locale 404s). Removed `datastore_search_sql` and the
  `sqlguard` crate: the endpoint returns HTTP 500 with an HTML body. Documented the broken
  TLS chain and the pinned-intermediate workaround, and the `ckanext-scheming` fields the
  data model was ignoring.
- **MCP-02** — removed `www.agridata.tn`, which is a CMS returning HTTP 200 HTML for every
  path rather than an API. Canonical base is `catalog.agridata.tn`; CKAN 2.10.4.
- **MCP-04** — the documented base returned 404; the API is on
  `catalogue-data.transport.tn`.
- **MCP-05** — `/apiaction/` does not exist (a typo for `/api/3/action/`). CKAN **2.5.3**,
  and the portal serves **no HTTPS at all**.
- **MCP-06** — backend confirmed: a custom CakePHP application with no API. 210 datasets.
- **MCP-07** — the documented file path 403s and is unused; the real path is
  `/fileadmin/Contenu/inventaire_donnees/`, holding exactly 7 xlsx files.
- **MCP-08** — **parked.** Drupal 7 with a failed database, HTTP 500 on every path; it was
  never CKAN. Its 280 datasets are served through the national catalog.
- **MCP-09** — backend is Django, not a CKAN-mirrored register. It holds 6 entries, 3 of
  them test records, and `?status=open` returns zero.
- `ENDPOINT-REFERENCE.md`, `PORTAL-MATRIX.md`, `KNOWN-LIMITATIONS.md` and
  `DATA-MODEL-REFERENCE.md` rewritten against measurements.
- Corrected the engineering handbook's claim that the Rust SDK is beta — `rmcp` 3.0.0
  shipped 2026-07-28 and 3.1.0 on 2026-07-31; both are stable.

### Notes
- Measured coverage: only **7.5%** of national-catalog resources are DataStore-queryable
  (agridata: 62%). The catalog is dominated by XLSX/CSV files, so tabular file reading is
  promoted from a Tier-3 concern to a core shared crate.
- The national catalog **harvests** the sector portals, which is what makes the dead and
  API-less portals parkable without losing their content.
