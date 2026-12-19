# Offline fixtures served by loopback portals (#306)

These files feed the offline tests of `tn-ckan-server` (`crates/tn-ckan-server/src/partial_answers.rs`).
None was recorded from a live portal: the audit environment could not reach any, and a recording run is
a deliberate, opt-in act. Each is built by hand from the documented CKAN 2.x response shape and the
column names the repository already records in `fixtures/ckan/`, and it says so here so that no test is
read as having checked the portal's real behaviour. The opt-in live tests stay the drift detector.

| File | What it is | Built | Method |
|---|---|---|---|
| `datastore_search_agridata_sample.json` | a `datastore_search` envelope: five columns of the agridata climate long format, three rows (one with a right-to-left override in a text cell, one with nulls and an empty string), `total` 25 | 2026-12-19, hand-built | JSON written by a script, shape from `fixtures/ckan/agridata_datastore_schemas.json` and CKAN's documented `datastore_search` result |
| `package_search_res_format_facets.json` | a `package_search` answer to `rows=0` with a `res_format` facet that stores both `CSV` and `csv` | 2026-12-19, hand-built | JSON written by a script, shape from the `search_facets` member of `fixtures/ckan/agridata/package_search_rows1.json`; counts echo the 2026-08-20 measurement quoted in `catalog.rs` |
| `deux_feuilles_synthetique.xlsx` | a two-sheet workbook (`Barrages`, `Lacs`) for sheet selection | 2026-12-19, hand-built | made with `openpyxl` 3.1; invented values, no personal data, no portal content |

The one-sheet workbook, the CSV and the PDF the same tests read are the recorded `fixtures/xlsx/inventaire_ANGED.xlsx`,
`fixtures/csv/agridata_sample.csv` and `fixtures/pdf/rapport_minimal_2026-12-18.pdf`.
