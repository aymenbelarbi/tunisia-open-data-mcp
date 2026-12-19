# The governorate gazetteer

The reference list behind every governorate code a result carries. It is one committed file,
read at compile time, with its source, edition and the institute's stated terms in its
header. It makes no legal reading of those terms.

- File: `crates/tn-mcp-common/data/gazetteer-governorates.tsv`
- Loader and lookups: `crates/tn-mcp-common/src/governorates.rs` (`governorates`, `governorate`,
  `governorate_by_ins_code`)
- Decision: [ADR-0003](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md)

## What a row holds

One row per governorate, 24 in all, in the institute's code order (`11` Tunis to `63` Kébili).
That is not the order of the ISO codes, which end with `TN-83` Tataouine: the two numbering
systems are two fields, `ins_code` and `iso_code`, and a result never shows a bare code.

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

The institute's data portal region dimension `RDS_DICT_REGIONS_NSO`, recorded in
`fixtures/ins/dimension_regions.xml`. Its `KEY` is the `ins_code` and its `ISO` attribute the
`iso_code`. Two things were not done: the institute's 2012 national classification text was not
read, and the ISO codes were not compared with the ISO maintenance agency's list, which was not
reachable. The institute's terms of use were read on 2026-12-19 at
<https://www.ins.tn/conditions-utilisation> and are quoted verbatim in the file's header.

## What is out of scope

Delegations, sectors, municipalities and boundaries. The interior ministry publishes two
delegation lists that disagree (264 and 274), `get_administrative_divisions` returns both, and
no figure is called current. No delegation code was found in a source this repository holds,
and none is written from memory. The legally current delegation count needs qualified legal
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

`tn_mcp_common::resolve_place` returns one of three results: a match (the record and its
kind), an ambiguous result listing every candidate with its validity dates, or none. The
kinds are `code` (`34`, `TN-61`), `name`, `alias` and `words`. A name that two records share
is ambiguous and nothing is picked. When either side of a comparison is a governorate, both
must be the same one; when neither is, every word of the needle must be a whole word of the
text, which is the `words` kind. Containment inside a word never matches (`Tunisie` is not
`Tunis`, `Arous` is not `Ben Arous`, `Sfax Sud` is not `Sfax`), and there is no fuzzy mode.
Callers that relied on partial names get no match and, from `find_taxi_lines`, a caveat
that lists the governorates the resource titles do name.

## Updating it

1. Read the institute's region dimension again and compare it with the file. The drift check
   does this against the recorded copy: `cargo test -p tn-conformance --test gazetteer_drift -- --nocapture`
   prints every difference between the gazetteer, the dimension and the four interior pages,
   each dated by the recorded file it came from.
2. A change is a new row. Set `valid_from`, `valid_to` and `replaced_by` on the rows it
   affects; never edit a row in place.
3. Record the new edition and the page the terms were read on in the file's header.
4. The owner approves the change. There is no automatic refresh.
