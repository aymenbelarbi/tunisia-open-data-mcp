# Gazetteer: administrative units and their codes

Which governorate `34` is, how it relates to `TN-61`, and why one official list has 264 delegations and another 279.
This page gives the levels, their codes and the editions they come from. It makes no legal reading of any of them.

## Contents

- [The levels](#the-levels)
- [Why the counts of delegations differ](#why-the-counts-of-delegations-differ)
- [Why the counts of sectors differ](#why-the-counts-of-sectors-differ)
- [Governorates: two codes](#governorates-two-codes)
- [Municipalities](#municipalities)
- [Where a result carries the codes](#where-a-result-carries-the-codes)
- [How a place name is matched](#how-a-place-name-is-matched)
- [Updating the files](#updating-the-files)

## The levels

| Level | Arabic | Units | Code | Example |
|---|---|---|---|---|
| District | إقليم | 5 | one digit, kept as an attribute of the governorate | `3` |
| Governorate | ولاية | 24 | two digits | `31` Sousse |
| Delegation | معتمدية | 279 | four digits, and the first two are its governorate | `3154` Sousse Sidi Abdelhamid |
| Sector | عمادة | 2,082 | six digits, and the first four are its delegation | `315451` |

The codes and names of the last three are those of the statistics institute's census of 2024. A district is a group of
governorates that decree 2023-589 set. Many names belong to several units, such as a delegation and one of its sectors. A
code belongs to one.

| What | Where |
|---|---|
| Delegations and sectors, with names and population | `crates/tn-geo/data/divisions.tsv` |
| Decrees, origins and full names | `crates/tn-geo/data/divisions-notes.tsv` |
| Governorates with the spellings that portals use | `crates/tn-mcp-common/data/gazetteer-governorates.tsv` |
| Decisions | [ADR-0003](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md) for names, [ADR-0031](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md) for levels and editions |
| Evidence | [`GEO-RECON-2027-01.md`](GEO-RECON-2027-01.md#13-acts-and-lists-behind-the-administrative-units) |

## Why the counts of delegations differ

![A timeline of the number of delegations. End of 2012: 264. Decrees of 2015 and 2016 add nine, and one of 2017 adds one more. 2017: 274. The decree of June 2020 adds five. 2020: 279. The census of 2024 counts the 279, and is the edition used here.](../assets/diagrams/adr-0031-editions.svg)

Each count is right for its date. Seven decrees created 15 delegations after the list of 2012:

| Decree | Date | Delegations it creates | Count after it |
|---|---|---|---|
| | 2012-12-31 | | 264 |
| 2015-220 | 2015-05-21 | Essaida (4363) | 265 |
| 2015-240 | 2015-06-01 | Sidi Boubaker (6162), Zanouche (6163) | 267 |
| 2015-1517 | 2015-10-20 | Dkhilet Toujane (5161), Rjim Maatoug (6357) | 269 |
| 2016-487 | 2016-04-11 | Ain Jeloula (4162), Menzel M'hiri (4163), Hammat Ejrid (6256) | 272 |
| 2016-1103 | 2016-08-23 | Etouiref (2362) | 273 |
| 2017-822 | 2017-07-18 | Beni Mhira (5358) | 274 |
| 2020-367 | 2020-06-16 | Rejiche (3362), El Bradaa (3363), El Hichria (4364), Ouedhref (5162), El Hamma Ouest (5163) | 279 |

The Interior ministry publishes a list of 264 and another of 274. The institute's data portal still has 264.
`get_administrative_divisions` returns both figures of the ministry, and `find_administrative_areas` answers from the
census and names its edition. Neither tool says which count is legally in force: that is a question for a qualified
reviewer.

## Why the counts of sectors differ

The ministry names 2,085 sectors and the census workbook has 2,082. The three that the census lacks are Galite island
in Bizerte Nord, Borj El Khadra in Remada and Ain Ouled El Ghrissi in Hazoua. All other sectors are in both, some under
another spelling. Why the census left them out is not stated anywhere that was read.

## Governorates: two codes

![The region dimension of the statistics institute gives each of 24 governorates two codes. Sfax is 34 for the institute and TN-61 in the ISO list. They are kept in one file that is read when the program is built. An answer gives both codes, each under its own name, and never a bare code.](../assets/diagrams/gazetteer-two-codes.svg)

`tn_mcp_common` loads the governorates (`governorates`, `governorate`, `governorate_by_ins_code` in
`crates/tn-mcp-common/src/governorates.rs`).

### What a row holds

One row per governorate, 24 in all, in the institute's code order (`11` Tunis to `63` Kébili). The ISO
codes run in another order and end with `TN-83` Tataouine.

| Column | Meaning |
|---|---|
| `ins_code` | The institute's key for the governorate in its region dimension. |
| `iso_code` | The ISO 3166-2:TN code as the institute's dimension states it in its `ISO` attribute. It differs from `ins_code` for 17 of the 24 governorates: Sfax is `34` and `TN-61`, Tunis `11` and `TN-11`. |
| `french`, `arabic` | The official French and Arabic names. The French name is the Latin-script name. |
| `also` | Other spellings a caller may write, used only to recognise a name. |
| `published` | The national catalogue's own spellings held on 2026-12-11, the ones an exact-match filter has to send. |
| `valid_from`, `valid_to` | When the governorate began and ended, or `not established`. No source read states either, so none is filled in. `not established` in `valid_to` does not say the governorate is current. |
| `replaced_by` | The `ins_code` of the row that replaces this one. Empty: no source read records a replacement. |
| `edition`, `source` | The institute's own date for the dimension the codes come from (2024-02-26), and the dimension (`ins:RDS_DICT_REGIONS_NSO`). |

### Where the codes come from

The codes come from the region dimension `RDS_DICT_REGIONS_NSO` of the institute's data portal, recorded
in `fixtures/ins/dimension_regions.xml`. Its `KEY` is the `ins_code` and its `ISO` attribute the `iso_code`.

| Check | State |
|---|---|
| The institute's 2012 classification text | not read |
| The ISO codes against the ISO maintenance agency's list | not compared: the list was not reachable |
| The institute's terms of use | read on 2026-12-19 at <https://www.ins.tn/conditions-utilisation>, quoted in the file's header |

## Municipalities

A municipality is an elected body. A delegation is a division of the State, and its borders are not those of a
municipality. Both have a four-digit code that begins with the governorate's: municipalities count from 11 and delegations
from 51, so no code belongs to both.

No tool answers with municipalities. The ministry's list of 350 states no terms beyond "Public" and does not say which
delegations each one covers ([evidence](GEO-RECON-2027-01.md#municipalities)). They can be added as names and codes once
the ministry answers the letter of [OWNER-ACTIONS](../01-program/OWNER-ACTIONS.md).

## Where a result carries the codes

| Tool | Field | How the governorate is found |
|---|---|---|
| `get_administrative_divisions` | `governorates[].ins_code`, `iso_code` | the name the join chose, through the gazetteer |
| `find_taxi_lines` | `lines[].ins_code`, `iso_code` | the governorate the resource title names |
| `search_ins_indicators` | `matches[].ins_code`, `iso_code` | a region element whose key and `ISO` attribute the gazetteer confirms |
| `get_ins_observations` | `series[].region_ins_code`, `region_iso_code` | the key of the `RDS_DICT_REGIONS_NSO` coordinate |
| `find_administrative_areas` | `areas[].code`, `iso_code` | the code or name asked for, at all three levels |
| `find_containing_areas` | `areas[].code` | the outline that holds the point |

The climate and cultural-places tools name no governorate in their results, so they carry no
code.

## How a place name is matched

`tn_mcp_common::resolve_place` returns a match, an ambiguous result with every candidate and its validity
dates, or none. There is no fuzzy mode.

| Kind of match | Example |
|---|---|
| `code` | `34`, `TN-61` |
| `name`, `alias` | a listed name or another listed form. A name that two records share is ambiguous |
| `words` | every word asked for is a whole word of the text. It is used only when neither side is a governorate |
| none | `Tunisie` is not `Tunis`, `Arous` is not `Ben Arous`, `Sfax Sud` is not `Sfax` |

When a partial name finds nothing, `find_taxi_lines` lists the governorates that the titles do name.

`find_administrative_areas` uses `tn_geo::divisions::resolve`, which follows the same order for delegations and sectors:
a code, a published name, another recorded spelling, then a name that has every word of the question. It returns every
unit of the first kind that finds one, because many names belong to several units. The other spellings are the full names
that the workbook cuts short and the names in the World Bank's layer.

| The caller writes | The census writes | Code |
|---|---|---|
| R’gim Maàtoug, as the World Bank does | Rjim maatoug | `6357` |
| Hammet Jrid, as the World Bank does | Hammat ejrid | `6256` |
| Sousse Sidi Abdelhamid, in full | Sousse sidi abdelham | `3154` |

## Updating the files

Delegations and sectors: [`geo-data.md`](../06-runbooks/geo-data.md). Governorates:

1. Read the institute's region dimension again and compare it with the file. The drift check
   does this against the recorded copy:
   `cargo test -p tn-conformance --test gazetteer_drift -- --nocapture` prints every difference
   between the gazetteer, the dimension and the four interior pages, each dated by the recorded
   file it came from.
2. Add a new row for a change. Set `valid_from`, `valid_to` and `replaced_by` on the rows it
   affects, and never edit a row in place.
3. Record the new edition and the page the terms were read on in the file's header.
4. The owner approves the change. There is no automatic refresh.
