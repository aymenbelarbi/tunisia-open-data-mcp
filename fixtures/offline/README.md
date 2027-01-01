# Offline fixtures served by loopback portals (#306)

![The two origins of a test file. Recorded files are what a portal really sent, so they show what it does. Files built by hand follow the portal's documentation and what was recorded beside them. They keep the parser honest about shapes that no recording holds, and they do not prove that the portal sends them. A recording replaces a built one when somebody can reach the portal.](../../docs/assets/diagrams/fixture-origins.svg)

These files feed the offline tests of `tn-ckan-server`
(`crates/tn-ckan-server/src/partial_answers.rs`). None was recorded from a live portal: the
audit environment could not reach any, and a recording run is a deliberate, opt-in act. Each
file is built by hand from the documented CKAN 2.x response shape and the column names the
repository already records in `fixtures/ckan/`. This page says so, so that no test is read as
having checked the portal's real behaviour. The opt-in live tests stay the drift detector.

| File | What it is | Built | Method |
|---|---|---|---|
| `datastore_search_agridata_sample.json` | a `datastore_search` envelope: five columns of the agridata climate long format, three rows (one with a right-to-left override in a text cell, one with nulls and an empty string), `total` 25 | 2026-12-19, hand-built | JSON written by a script, shape from `fixtures/ckan/agridata_datastore_schemas.json` and CKAN's documented `datastore_search` result |
| `package_search_res_format_facets.json` | a `package_search` answer to `rows=0` with a `res_format` facet that stores both `CSV` and `csv` | 2026-12-19, hand-built | JSON written by a script, shape from the `search_facets` member of `fixtures/ckan/agridata/package_search_rows1.json`; counts echo the 2026-08-20 measurement quoted in `catalog.rs` |
| `deux_feuilles_synthetique.xlsx` | a two-sheet workbook (`Barrages`, `Lacs`) for sheet selection | 2026-12-19, hand-built | made with `openpyxl` 3.1; invented values, no personal data, no portal content |

The one-sheet workbook, the CSV and the PDF the same tests read are the recorded `fixtures/xlsx/inventaire_ANGED.xlsx`,
`fixtures/csv/agridata_sample.csv` and `fixtures/pdf/rapport_minimal_2026-12-18.pdf`.

## Current-version openculture fixtures (#276), under `fixtures/ckan/openculture/`

`status_show_2_11_7_handbuilt.json` and `package_search_rows1_2_11_7_handbuilt.json` stand
beside the recorded 2016-era pair (`status_show.json`, `package_search_rows1.json`, CKAN 2.5.3),
which stays as the legacy case. They are **hand-built and not recorded**: no live portal could
be reached when they were made (2026-12-19).

The version string `2.11.7` is the one recorded by the 2026-12-11 re-verification
(`docs/02-server-specs/MCP-05-openculture-gov-tn-5.md`). The extension list is a minimal
stand-in for what a 2.11 portal reports. The dataset is the old recorded one with the members
CKAN dropped by 2.9 removed (`revision_id`, the cache and webstore resource members) and the
2.11 shape added (HTTPS resource URLs, `url_type` and `resource_type` null).

To replace them with a recording, a maintainer runs these two commands from a network that
reaches the portal, keeps the response bodies unchanged, and notes the date here:

```sh
curl -sS https://www.openculture.gov.tn/api/3/action/status_show
curl -sS 'https://www.openculture.gov.tn/api/3/action/package_search?rows=1'
```
