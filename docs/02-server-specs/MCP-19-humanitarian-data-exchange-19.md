# MCP-19 — data.humdata.org, Tunisian datasets

The Humanitarian Data Exchange (HDX) is where the United Nations and other international organisations
publish data on countries. This page says which part of it `tn-opendata-mcp` reads, what it answers and
where it stops. It is written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **Built** ([#611](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/611)), in every release from 1.9.0 |
| Publisher | UN Office for the Coordination of Humanitarian Affairs, for contributors named per dataset: an `international_body` ([ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)) |
| Site | <https://data.humdata.org/group/tun>, a CKAN 2.11.7 catalogue |
| Tier | 2: it completes the government's catalogues, it does not replace them |
| Program | `tn-opendata-mcp`, portal id `hdx`. It has no program of its own |
| Why it is read here | It has no server of its own for its data ([ADR-0027](../05-architecture/decisions/ADR-0027-international-sources-link-or-read.md)) |
| Evidence | [`RECON-2027-01-01.md` § 2](../07-reference/RECON-2027-01-01.md#2-the-humanitarian-data-exchange-datahumdataorg) |
| Recorded answers | `fixtures/ckan/hdx/` |

![A search in English goes to the Humanitarian Data Exchange with a fixed filter, the group of Tunisia. A dataset outside that filter is answered as not found. Inside it, a file marked as records of persons or held back by the exchange is not opened. A CSV, Excel or PDF file is read. Maps and images are named with their address.](../assets/diagrams/hdx-scope.svg)

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Addresses](#2-addresses)
- [3. What differs from the government's catalogues](#3-what-differs-from-the-governments-catalogues)
- [4. Data model](#4-data-model)
- [5. Query patterns](#5-query-patterns)
- [6. Tools](#6-tools)
- [7. Access, pace and security](#7-access-pace-and-security)
- [8. Errors](#8-errors)
- [9. Code layout](#9-code-layout)
- [10. Tests](#10-tests)
- [11. Deployment](#11-deployment)
- [12. What is not read](#12-what-is-not-read)

## 1. Who asks what

| Question | Dataset |
|---|---|
| How many refugees live in Tunisia, year by year? | `unhcr-population-data-for-tun` |
| How much rain has each region had in the last ten days? | `tun-rainfall-subnational` |
| How many ships called at Rades this month? | `tunisia-daily-port-activity-data-and-shipment-estimates` |
| Which health facilities are mapped? | `tunisia-healthsites`, `hotosm_tun_health_facilities` |

Contributors counted on 2027-01-01 include the World Bank (23 datasets), the African Development Bank
(14), Meta (12), the Humanitarian OpenStreetMap Team (12), ACMAD (7) and WorldPop (7).

## 2. Addresses

Verified on 2027-01-01, all `GET` under `https://data.humdata.org/api/3/action/`:

| Action | Used for |
|---|---|
| `status_show` | the capabilities, once |
| `package_search` | searches; also the lists of publishers and topics, through facets |
| `package_show` | one dataset |
| `resource_show` | one file |

Not used: `organization_list` and `group_list`, which would list the publishers of every country;
`datastore_search` and `datastore_search_sql`, which need an account; every action that writes.

Downloads start at `data.humdata.org` and are redirected to `s3.us-east-1.amazonaws.com`, path
`/hdx-production-filestore/`. That host is open for that path only. Two further hosts hold CSV files of
Tunisian datasets: `firms.modaps.eosdis.nasa.gov` and `hot.storage.heigit.org`.

## 3. What differs from the government's catalogues

| Point | The government's catalogues | HDX |
|---|---|---|
| What is read | all of it | the datasets tagged Tunisia, `groups:"tun"`: 161 on 2027-01-01 |
| Language | French and Arabic | English. `refugees` finds 11, `réfugiés` none; `water` 23, `مياه` none |
| Theme | CKAN group | topic, field `vocab_Topics`. The groups are countries |
| Tag | field `tags` | the same topics. `tags:"health"` finds none, `vocab_Topics:"health"` 30 |
| Place and frequency filters | `spatial_name`, `spatial_level`, `temporal_frequency` | refused: the records have no such fields |
| Table queries | where the DataStore holds the file | none: they need an account |
| Period and frequency | `temporal_startDate` and so on | `dataset_date` as `[start TO end]` and `data_update_frequency` in days |

**63 of the 161 datasets cover other countries too.** `get_dataset_metadata` then says how many and that
the rows of Tunisia must be taken before a figure is quoted as Tunisian.

## 4. Data model

![An entity-relationship diagram. An Organization publishes many Packages, which are the datasets. A Package has many Resources, and any number of Groups and Tags. A Resource may have one DataStore table, which has many fields and rows.](../assets/diagrams/ckan-records.svg)

No type of its own. `PortalProfile` of `PortalId::Hdx` sets two values of `CkanClientConfig`:

| Field | Value | Effect |
|---|---|---|
| `scope` | `CatalogueScope::group("tun")` | Every search carries the filter as its own clause. A dataset or file outside it is answered as not found here |
| `rows_need_account` | `true` | `datastore_active` is shown as false and no row query is made |

`DatasetDetail` has two fields for it, left out where a record has nothing: `stated_source`, who collected
the data, and `stated_caveats`, what the contributor says limits it. `source.terms.publisher_kind` is
`international_body`.

## 5. Query patterns

1. `search_tunisian_open_data` with `portal: "hdx"` and an English query, or a `theme` from `list_themes`.
2. `get_dataset_metadata` for the files, the licence, the period and the caveats.
3. `read_tabular_resource` for a CSV or Excel file, `read_pdf_resource` for a PDF.

`search` and `fetch` cover it with the other portals. The answer names the source `hdx`, and the figures
stand beside the government's. No difference between the two is computed.

## 6. Tools

The tools of `tn-opendata-mcp` that take `portal`. None was added. See
[`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md).

## 7. Access, pace and security

- No account, no key, no cookie.
- One request a second with bursts of four. The documentation states a limit of 60 calls a minute
  without an account (`docs.humdata.org`, read 2027-01-01).
- A file marked `microdata` (records of persons) or `in_quarantine` (held back by HDX) is not opened. On
  2027-01-01 no Tunisian file was marked the first way and one the second.
- Contact names and addresses in a record are not returned.

## 8. Errors

| Case | Answer |
|---|---|
| A dataset of another country | not found: "outside what this server reads" |
| A file marked as above | unsupported resource, with the reason |
| `spatial_name`, `spatial_level` or `temporal_frequency` | invalid argument, before any request |
| No match | empty, with the advice to search in English |

## 9. Code layout

`crates/tn-ckan-client/src/client.rs` holds the scope, `crates/tn-ckan-server/src/profile.rs` the profile,
`crates/tn-ckan-server/src/catalog.rs` the topics, the period and the two marks.

## 10. Tests

- `crates/tn-ckan-client/tests/scoped_catalogue.rs`: no request leaves the scope.
- `crates/tn-ckan-server/src/server/exchange.rs`: each row of section 3, over recorded answers.
- `crates/tn-ckan-server/tests/exchange_live.rs`: the scope and a file from each host, live.

## 11. Deployment

Nothing to configure. A deployment that filters outgoing traffic adds the four hosts of section 2.

## 12. What is not read

| Not read | How many | What is given instead |
|---|---|---|
| Maps and images: GeoTIFF, shapefiles, GeoPackage, GeoJSON | 417 of the 1,082 files are GeoTIFF | the dataset's page and the file's address |
| Files on other hosts | `data.worldpop.org` 300, images; `production-raw-data-api.s3.amazonaws.com` 92, map data | the same |
| HDX's own query service, HAPI | | nothing: it needs an identifier for each application |
