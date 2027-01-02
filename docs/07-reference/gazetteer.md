# The governorate gazetteer

The gazetteer gives every governorate code in a result its meaning: which governorate `34` is, and how
it relates to `TN-61`. It makes no legal reading of the institute's terms.

![The region dimension of the statistics institute gives each of 24 governorates two codes. Sfax is 34 for the institute and TN-61 in the ISO list. They are kept in one file that is read when the program is built. An answer gives both codes, each under its own name, and never a bare code.](../assets/diagrams/gazetteer-two-codes.svg)

| What | Where |
|---|---|
| File | `crates/tn-mcp-common/data/gazetteer-governorates.tsv` |
| Loader and lookups | `crates/tn-mcp-common/src/governorates.rs` (`governorates`, `governorate`, `governorate_by_ins_code`) |
| Decision | [ADR-0003](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md) |

## What a row holds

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

## Where the codes come from

The codes come from the region dimension `RDS_DICT_REGIONS_NSO` of the institute's data portal, recorded
in `fixtures/ins/dimension_regions.xml`. Its `KEY` is the `ins_code` and its `ISO` attribute the `iso_code`.

| Check | State |
|---|---|
| The institute's 2012 classification text | not read |
| The ISO codes against the ISO maintenance agency's list | not compared: the list was not reachable |
| The institute's terms of use | read on 2026-12-19 at <https://www.ins.tn/conditions-utilisation>, quoted in the file's header |

## What the gazetteer leaves out

It holds no delegations, sectors, municipalities or boundaries. Delegations and sectors, with the codes of the
census of 2024, are in `crates/tn-geo/data/divisions.tsv`
([ADR-0031](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md)).

The repository holds an older list of codes too. `fixtures/ins/dimension_regions.xml`, recorded from the
institute's data portal on 2026-08-16, has 24 governorates, 264 delegations and 2,079 sectors. It is a test fixture,
and no tool answers from it.

The interior ministry publishes two delegation lists that disagree (264 and 274):
`get_administrative_divisions` returns both and calls neither current, because the legal count needs a qualified
review.

## Where a result carries the codes

| Tool | Field | How the governorate is found |
|---|---|---|
| `get_administrative_divisions` | `governorates[].ins_code`, `iso_code` | the name the join chose, through the gazetteer |
| `find_taxi_lines` | `lines[].ins_code`, `iso_code` | the governorate the resource title names |
| `search_ins_indicators` | `matches[].ins_code`, `iso_code` | a region element whose key and `ISO` attribute the gazetteer confirms |
| `get_ins_observations` | `series[].region_ins_code`, `region_iso_code` | the key of the `RDS_DICT_REGIONS_NSO` coordinate |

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

## Updating the gazetteer

1. Read the institute's region dimension again and compare it with the file. The drift check
   does this against the recorded copy:
   `cargo test -p tn-conformance --test gazetteer_drift -- --nocapture` prints every difference
   between the gazetteer, the dimension and the four interior pages, each dated by the recorded
   file it came from.
2. Add a new row for a change. Set `valid_from`, `valid_to` and `replaced_by` on the rows it
   affects, and never edit a row in place.
3. Record the new edition and the page the terms were read on in the file's header.
4. The owner approves the change. There is no automatic refresh.
