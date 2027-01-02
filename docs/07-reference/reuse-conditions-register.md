# Reuse-conditions register

What does each publisher state about reuse of its data, and where was that read? The register answers
this for a reviewer. It does not say what is permitted, and no legal conclusion is drawn here or in the
code. Every entry is `unreviewed`; the review is item OA-07 of
[`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md#oa-07-qualified-review-of-each-sources-reuse-terms-then-the-instruments-table).

![The register holds what each publisher states about reuse, and no entry has had a legal review. For the interior and environment ministries, whose terms hold for the whole site, the answer takes producer and licence from the register. For a catalogue it takes them from the record. For the statistics institute it gives the producer and a null licence, because its terms page was not read.](../assets/diagrams/terms-in-an-answer.svg)

## What each source states

Copied from the recorded answers and from the pages of the sources, on the day given in each row. The licence
identifiers that each catalogue reported live on 2026-12-21 are counted in
[`REVERIFY-2026-12-21.md`](REVERIFY-2026-12-21.md#6-licence-identifiers-the-catalogues-state). This is not legal advice,
and no lawyer has reviewed it.

| Source | Licence value observed | Where it was read | Observation date | Terms |
|---|---|---|---|---|
| `data-gov-tn` | `licence-nationale-de-données-publiques-ouvertes` on a sample record; `other-open` on a harvested record | `fixtures/ckan/data-gov-tn/` | not recorded; the sample has been in the repository since 2026-12-08, the harvested record since 2026-12-11 | [national licence (PDF)](https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf) |
| `agridata` | `licence-nationale-de-données-publiques-ouvertes` on a sample record | `fixtures/ckan/agridata/` | not recorded; in the repository since 2026-12-08 | [national licence (PDF)](https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf) |
| `transport` | `other-at` ("Other (Attribution)") on a sample record | `fixtures/ckan/transport/` | not recorded; in the repository since 2026-12-08 | none read |
| `openculture` | the address `http://fr.data.gov.tn/38-les-licences.htm` on all 330 records; `other-open` ("Autre (Ouvert)") on an older sample record | the catalogue's list, `crates/tn-ckan-client/recorded/`; `fixtures/ckan/openculture/` | 2027-01-02; the sample has been in the repository since 2026-12-08 | none read |
| `interieur` | "licence Creative Commons Attribution 3.0 non transposé", "sauf mention contraire" (unless stated otherwise) | page footer, `crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html` | 2026-08-15 | [CC BY 3.0](http://creativecommons.org/licenses/by/3.0/deed.fr) |
| `environnement` | "Tous droits réservés" (all rights reserved); no reuse licence stated | page footer, `fixtures/html/environnement_open_data.html` | not recorded; in the repository since 2026-12-08 | [open-data page](https://www.environnement.gov.tn/open-data) |
| `ins` | reuse allowed, commercial or not, when the institute, the source and the date of the last update are named; whether this covers the data portal is not established | the institute's website | 2026-12-19 | [conditions of use](https://www.ins.tn/conditions-utilisation) |
| `finances` | not stated: no licence and no terms page was found | the ministry's site; `/fr/mentions-legales` answers 404 | 2026-12-27 | none |
| `energiemines` | not stated: no licence and no terms page was found | the ministry's site | 2026-12-27 | none |
| `onagri` | not stated: no licence and no terms page was found | the observatory's site | 2026-12-27 | none |
| `bct` | not stated: none was found on the pages read | the bank's site, from a network in Tunisia | 2027-01-01 | none |
| `marchespublics` | not stated: none was found on the pages read | the portal, from a network in Tunisia | 2027-01-01 | none |
| `eurostat` | `cc-by-4.0`, unless stated otherwise | Eurostat's copyright notice | 2027-01-01 | [terms](https://ec.europa.eu/eurostat/help/copyright-notice) |
| `comtrade` | none: internal use, and no passing on without permission | UN Comtrade's policy on the use of its data | 2027-01-01 | [terms](https://uncomtrade.org/docs/policy-on-comtrade-data-use/) |
| `watchwater` | not stated: none was found on the pages read | the observatory's site | 2027-01-01 | none |
| `worldbank-boundaries` | `cc-by-4.0` | the World Bank's catalogue entry of the boundaries | 2027-01-01 | [dataset page](https://datacatalog.worldbank.org/search/dataset/0038272/world-bank-official-boundaries) |
| `etap` | not stated: none was found on the map service | the company's map service | 2027-01-01 | none |
| `commune-sousse` | not stated: none was found on the map service | the city's map service | 2027-01-01 | none |
| `usgs-earthquakes` | `public-domain` | the survey's page on copyrights | 2027-01-01 | [copyrights and credits](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) |
| `marine-regions` | `cc-by-4.0`; not for legal, economic or navigational use | the institute's disclaimer | 2027-01-01 | [disclaimer](https://www.marineregions.org/disclaimer.php) |
| `igrac` | not stated: none was found on the map service | the centre's map service | 2027-01-01 | none |
| `efsm20` | `cc-by-4.0` | the page of the fault model | 2027-01-01 | [EFSM20](https://seismofaults.eu/efsm20) |
| `effis` | `cc-by-4.0` | the data licence of EFFIS | 2027-01-01 | [data licence](https://forest-fire.emergency.copernicus.eu/about-effis/data-license) |
| `copernicus-dem` | free of charge, under the data's own licence | the page of the data | 2027-01-02 | [terms](https://copernicus-dem-30m.s3.amazonaws.com/readme.html) |
| `srtm` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://docs.digitalearthafrica.org/en/latest/data_specs/SRTM_DEM_specs.html) |
| `aw3d30` | free of charge, no licence named | the page of the data | 2027-01-02 | [terms](https://portal.opentopography.org/raster?opentopoID=OTALOS.112016.4326.2) |
| `egm2008` | `public-domain` | the page of the data | 2027-01-02 | [terms](https://cdn.proj.org/us_nga_README.txt) |
| `emodnet-bathymetry` | no fee and no constraint on access, as its map service declares | the page of the data | 2027-01-02 | [terms](https://emodnet.ec.europa.eu/en/terms-use) |
| `esa-worldcover` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://esa-worldcover.org/en/data-access) |
| `io-land-cover` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://registry.opendata.aws/io-lulc/) |
| `global-forest-change` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://storage.googleapis.com/earthenginepartners-hansen/GFC-2025-v1.13/download.html) |
| `digital-earth-africa` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://docs.digitalearthafrica.org/en/latest/data_specs/NDVI_Anomaly_specs.html) |
| `global-surface-water` | free of charge, no licence named | the page of the data | 2027-01-02 | [terms](https://global-surface-water.appspot.com/download) |
| `chirps` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://www.chc.ucsb.edu/data/chirps3) |
| `fao-wapor` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://www.fao.org/contact-us/terms/db-terms-of-use/en/) |
| `ras-jebel-aquifer` | `cc-by-sa` | the page of the data | 2027-01-02 | [terms](https://ihp-wins.unesco.org/dataset/vulnerability-map-of-the-ras-jebel-aquifer) |
| `worldpop` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://hub.worldpop.org/data/licence.txt) |
| `isdasoil` | `cc-by-4.0` | the page of the data | 2027-01-02 | [terms](https://registry.opendata.aws/isdasoil/) |
| `emag2` | not stated: none was found on the pages read | the page of the data and its map service | 2027-01-02 | none |
| `hdx` | `cc-by-igo` on a sample record; one per dataset, `cc-by` on 83 of the 161 | `fixtures/ckan/hdx/` | 2027-01-01 | [terms of service](https://docs.humdata.org/about/hdx-terms-of-service) |

## Where the register lives

| What | Where |
|---|---|
| File | [`crates/tn-mcp-common/data/reuse-conditions.json`](../../crates/tn-mcp-common/data/reuse-conditions.json), compiled in and read through `tn_mcp_common::terms::register()` |
| Owner | the Product Owner ([ADR-0004](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md)). Reviewer-owned fields stay free text |
| Test | `tests/conformance/tests/terms_register.rs` |

## What an entry holds

| Field | Meaning |
|---|---|
| `id` | Stable id. A source uses its portal id: `data-gov-tn`, `agridata`, `transport`, `openculture`, `ins`, `interieur`, `environnement`, `finances`, `energiemines`, `onagri`, `hdx`, `bct`, `marchespublics`, `eurostat`, `comtrade`, `watchwater`, `worldbank-boundaries`, `etap`, `commune-sousse`, `usgs-earthquakes`, `marine-regions`, `igrac`, `efsm20`, `effis`, `copernicus-dem`, `srtm`, `aw3d30`, `egm2008`, `emodnet-bathymetry`, `esa-worldcover`, `io-land-cover`, `global-forest-change`, `digital-earth-africa`, `global-surface-water`, `chirps`, `fao-wapor`, `ras-jebel-aquifer`, `worldpop`, `isdasoil`, `emag2`. A host entry is `host:<name>`. Ids are not renamed, because results refer to them. |
| `kind` | `source`, `resource_host` (contacted only to download a resource) or `other_allowlisted_host`. |
| `name`, `publisher` | A human name, and the publisher as the source names it (`null` where not established). |
| `publisher_kind` | For a source: `public_body`, `international_body`, `research`, `company`, `civil_society` or `citizen_reports`, as explained in point 2 of [ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md). Every result carries it. |
| `hosts` | The hosts the entry covers. |
| `source` | For a host entry, the source whose data it carries, where known. |
| `licence_id`, `licence_title`, `licence_url` | As the source publishes them, or `null`. |
| `licence_scope` | `source` when the licence fields describe everything the source serves (results then carry them), `per_record` when each record states its own (the fields are one sampled record and results read the licence from the record), `none` otherwise. |
| `terms_page_url`, `stated_terms`, `stated_restrictions` | The publisher's text, verbatim where short; `not established` where no statement was read. The project's own attribution wording is not written here. |
| `observed_in`, `observed_on` | Where the statement was read (a recorded fixture or a document; for a host entry that has no statement, the allowlist that names it) and the date, where known. The entries of the first sources rest on recorded answers; those of publishers of files and maps name the page and the day it was read. |
| `notes` | Free text. Never a legal conclusion. |
| `review_status` | `unreviewed`, `cleared` or `blocked`. Only `unreviewed` is used. |
| `reviewer_role`, `reviewed_on` | Required when the status is `cleared` or `blocked`. |
| `updated_on` | When the entry was last written. |

## What the test checks

`terms_register.rs` fails in these cases:

- A served source (the five CKAN portals, INS, Interior, Environment and the publishers of files) or a host in
  an allowlist (`tn_http::api_hosts`, `tn_http::resource_hosts`, `tn_http::publisher_hosts`, `tn_http::geo_hosts`) has no
  entry.
- An entry names a source that is not served, as its id or in `source`.
- An id appears twice, or a `kind` is not one of the three.
- A source has no `publisher_kind`, or one that is not in the list above.
- An entry covers no host, has no ISO date in `updated_on`, or has empty `stated_terms` or
  `observed_in`.
- An entry is `cleared` or `blocked` without a reviewer role and date.

A second test fails while any entry is not `unreviewed`, so the first review has to change it on
purpose.

## Keeping the register current

| When | Do |
|---|---|
| A terms page or a record's licence changes | edit the entry, set `updated_on`, say in `observed_in` where it was read |
| A host joins an allowlist | add its entry in the same change, or the test fails |
| A legal review concludes | record status, role and date in the entry, and the conclusion in the legal decision record |

## What the register does not establish

- **The spread of licences across datasets.** It is built from one sample record per portal and from page footers.
- **Whether the institute's terms cover its data portal.** The conditions on `www.ins.tn`, read on 2026-12-19, allow
  reuse when the institute, the source and the date of the last update are named. They do not name
  `dataportal.ins.tn`, and `tn-ins-mcp` ships the catalogue recorded on 2026-08-02: cubes, dimensions and declared periods, no observation
  ([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).
- **Transport today.** The portal has been unreachable since 2026-10-12, so the entry rests on a recorded sample.
- **The download hosts.** None has its terms read: transport, the municipal and procurement hosts, `registre.data.gov.tn`.

## Data inside the programs

[`DATA-NOTICES.txt`](../../DATA-NOTICES.txt) lists each publisher's data set that a program holds: publisher, edition,
terms, attribution and changes. It goes into every archive, every bundle and the container image. A recorded file
without an entry fails `cargo test -p tn-conformance --test data_notices`.

## How results use the register

`tn_mcp_common::terms::SourceTerms::for_portal` reads the entry whose id is the portal id and puts its id
and review status into `source.terms` of every result, every `search` hit and the metadata of `fetch`. A
result that merges sources lists every entry in `terms_refs` and sets `derived` when this product joined,
reshaped or calculated it.

| `licence_scope` of the entry | The result also carries |
|---|---|
| `source` (Interior, Environment) | producer and licence as the register holds them; `stated: false` for Environment, whose footer is a copyright notice that names no licence |
| `none` (INS, the finance and energy ministries, the agriculture observatory, the Central Bank, the procurement portal, the water observatory, the city of Sousse, the state oil company, the groundwater centre, the magnetic map) | the producer and a `null` licence: "no licence stated" would claim something nobody established |
| `per_record` (catalogues) | producer, licence and update date read from the record |

See [COMPATIBILITY.md](../01-program/COMPATIBILITY.md).
