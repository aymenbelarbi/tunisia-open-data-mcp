# Response sizes

This page gives the size in bytes of each tool's answer, split by the parts of the result
envelope and measured on the recorded fixtures. It is for the operator sizing a client or a
network link, and it is the table a per-tool response budget (ADR-0006, #121) has to start
from. It sets no budget itself.

![An answer has a structured part and a text copy of it. The structured part holds the data, which grows with the rows asked for, and three parts that cost about the same on every call, which are the source, the caveats and the warnings.](../assets/diagrams/parts-of-an-answer.svg)

## How the sizes are measured

Every measured tool is called once through a real client over the in-memory pipe, against a
loopback portal that serves the recorded bytes (`fixtures/`, `crates/tn-html-crawl/fixtures/`).
The result is serialised as the client receives it, and each part is counted in bytes of
compact JSON. The columns are:

| Column | What it is |
|---|---|
| whole result | the entire tool result as it crosses the wire (`content` and `structuredContent`) |
| text mirror | the text in `content`, which every result carries so a client that cannot read structured output still reads the answer |
| structured | the whole `structuredContent` object |
| data | `structuredContent.data`, the tool's answer proper |
| source | `structuredContent.source`, the provenance block |
| caveats | `structuredContent.caveats` |
| warnings | `structuredContent.warnings` |
| other | every other member of `structuredContent` (the generic `search` tool answers in `results`, not `data`) |

The address of the loopback portal and the retrieval time are written as fixed-width text
before counting, so the numbers are the same on every run and every machine. A paged tool is
measured at its smallest window, a middle one and the largest the recorded answer has.

The table measures recorded answers. Real portals answer with more rows, longer text and more
caveats than a single recorded page, so the table shows how the parts relate and not what a
live call costs. The text mirror is a second copy of the structured content, and `source`,
`caveats` and `warnings` are a fixed cost per call. Tools without a recorded fixture are not
in it; `PERFORMANCE.md` lists them under "Tools the harness cannot drive".

## How to regenerate the table

Run this command to measure again:

```
cargo test -p tn-conformance --test perf_harness -- --ignored write_response_sizes
```

It rewrites `tests/conformance/perf/response-sizes.json` and the table below. The test
`the_response_size_table_is_current` fails when either differs from a fresh measurement, so a
change to a caveat, a field or a fixture that moves a size shows up as a failing test and a
diff to review.

## The table

<!-- response-sizes:begin -->
| family | tool | window | whole result | text mirror | structured | data | source | caveats | warnings | other |
|---|---|---|---|---|---|---|---|---|---|---|
| ckan | `search_tunisian_open_data` | recorded answer | 6094 | 2915 | 2915 | 1854 | 391 | 286 | 342 | 0 |
| ckan | `get_dataset_metadata` | recorded answer | 9256 | 4468 | 4468 | 2547 | 519 | 659 | 701 | 0 |
| ckan | `list_themes` | recorded answer | 2762 | 1287 | 1287 | 719 | 387 | 34 | 105 | 0 |
| ckan | `search` | recorded answer | 3546 | 1686 | 1686 | 0 | 0 | 215 | 0 | 1431 |
| ckan | `list_portals` | recorded answer | 2422 | 1130 | 1130 | 900 | 211 | 0 | 0 | 0 |
| ins | `list_ins_cubes` | recorded answer | 40518 | 19240 | 19240 | 18476 | 395 | 94 | 233 | 0 |
| ins | `describe_ins_cube` | recorded answer | 3074 | 1426 | 1426 | 662 | 395 | 94 | 233 | 0 |
| ins | `search_ins_indicators` | recorded answer | 3886 | 1851 | 1851 | 106 | 395 | 599 | 709 | 0 |
| ins | `get_ins_observations` | limit 1 | 4488 | 2084 | 2084 | 704 | 394 | 140 | 297 | 490 |
| ins | `get_ins_observations` | limit 5 | 5264 | 2444 | 2444 | 1064 | 394 | 140 | 297 | 490 |
| ins | `get_ins_observations` | limit 15 | 6944 | 3220 | 3220 | 1950 | 394 | 94 | 233 | 490 |
| ins | `search` | recorded answer | 12204 | 5766 | 5766 | 0 | 0 | 0 | 0 | 5754 |
| environment | `list_environment_inventories` | recorded answer | 4576 | 2156 | 2156 | 1518 | 457 | 34 | 105 | 0 |
| environment | `read_environment_inventory` | limit 1 | 4072 | 1913 | 1913 | 1212 | 457 | 34 | 105 | 46 |
| environment | `read_environment_inventory` | limit 10 | 14770 | 7170 | 7170 | 6469 | 457 | 34 | 105 | 46 |
| environment | `read_environment_inventory` | limit 63 | 75981 | 37246 | 37246 | 36545 | 457 | 34 | 105 | 46 |
| environment | `search` | recorded answer | 1520 | 688 | 688 | 0 | 0 | 0 | 0 | 676 |
| interior | `search_interior_datasets` | limit 1 | 2914 | 1355 | 1355 | 597 | 577 | 34 | 105 | 0 |
| interior | `search_interior_datasets` | limit 5 | 5432 | 2560 | 2560 | 1802 | 577 | 34 | 105 | 0 |
| interior | `search_interior_datasets` | limit 10 | 8804 | 4179 | 4179 | 3421 | 577 | 34 | 105 | 0 |
| interior | `get_interior_dataset` | recorded answer | 119116 | 58320 | 58320 | 56106 | 625 | 748 | 799 | 0 |
| interior | `get_administrative_divisions` | recorded answer | 27914 | 13137 | 13137 | 10997 | 610 | 693 | 734 | 44 |
| interior | `search` | recorded answer | 840 | 374 | 374 | 0 | 0 | 349 | 0 | 2 |
| publications | `list_publications` | recorded answer | 51876 | 25151 | 25151 | 24918 | 214 | 0 | 0 | 0 |
| publications | `list_publication_issues` | recorded answer | 10776 | 5164 | 5164 | 4336 | 473 | 34 | 105 | 157 |
| publications | `read_publication_table` | first_year 2026 | 6108 | 2825 | 2825 | 1916 | 487 | 34 | 105 | 224 |
| publications | `read_publication_table` | first_year 2016 | 36216 | 17204 | 17204 | 16295 | 487 | 34 | 105 | 224 |
| publications | `read_publication_table` | first_year 1986 | 71828 | 34138 | 34138 | 33229 | 487 | 34 | 105 | 224 |
| publications | `read_publication_text` | recorded answer | 30327 | 14976 | 14976 | 13814 | 466 | 219 | 270 | 148 |
| publications | `get_foreign_trade` | recorded answer | 2862 | 1326 | 1326 | 542 | 434 | 34 | 105 | 152 |
| publications | `search_public_procurement` | recorded answer | 7780 | 3693 | 3693 | 2880 | 467 | 34 | 105 | 148 |
| publications | `search` | recorded answer | 9776 | 4651 | 4651 | 0 | 0 | 0 | 0 | 4639 |
| geography | `find_administrative_areas` | recorded answer | 3778 | 1752 | 1762 | 1097 | 445 | 0 | 0 | 184 |
| geography | `find_containing_areas` | recorded answer | 8512 | 4011 | 4031 | 2945 | 637 | 0 | 0 | 413 |
| geography | `list_geographic_layers` | recorded answer | 72612 | 34588 | 34898 | 34674 | 205 | 0 | 0 | 0 |
| geography | `find_geographic_features` | recorded answer | 47462 | 22233 | 22243 | 20862 | 528 | 179 | 236 | 379 |
| geography | `read_grid_values` | recorded answer | 4586 | 2151 | 2151 | 1360 | 606 | 0 | 0 | 149 |
| geography | `find_geographic_sources` | recorded answer | 8954 | 4221 | 4241 | 3826 | 205 | 0 | 0 | 174 |
| geography | `get_geographic_evidence` | recorded answer | 16196 | 7707 | 7707 | 6284 | 540 | 0 | 0 | 847 |
| geography | `search` | recorded answer | 1360 | 612 | 612 | 0 | 0 | 0 | 0 | 600 |
<!-- response-sizes:end -->
