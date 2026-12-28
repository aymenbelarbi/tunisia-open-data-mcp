# Response sizes

This page gives the size in bytes of each tool's answer, split by the parts of the result
envelope and measured on the recorded fixtures. It is for the operator sizing a client or a
network link, and it is the table a per-tool response budget (ADR-0006, #121) has to start
from. It sets no budget itself.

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
| ckan | `search_tunisian_open_data` | recorded answer | 5962 | 2853 | 2853 | 1823 | 360 | 286 | 342 | 0 |
| ckan | `get_dataset_metadata` | recorded answer | 9190 | 4437 | 4437 | 2547 | 488 | 659 | 701 | 0 |
| ckan | `list_themes` | recorded answer | 2696 | 1256 | 1256 | 719 | 356 | 34 | 105 | 0 |
| ckan | `search` | recorded answer | 3480 | 1655 | 1655 | 0 | 0 | 215 | 0 | 1400 |
| ckan | `list_portals` | recorded answer | 2422 | 1130 | 1130 | 900 | 211 | 0 | 0 | 0 |
| ins | `list_ins_cubes` | recorded answer | 40396 | 19183 | 19183 | 18476 | 338 | 94 | 233 | 0 |
| ins | `describe_ins_cube` | recorded answer | 2952 | 1369 | 1369 | 662 | 338 | 94 | 233 | 0 |
| ins | `search_ins_indicators` | recorded answer | 3764 | 1794 | 1794 | 106 | 338 | 599 | 709 | 0 |
| ins | `get_ins_observations` | limit 1 | 4366 | 2027 | 2027 | 704 | 337 | 140 | 297 | 490 |
| ins | `get_ins_observations` | limit 5 | 5142 | 2387 | 2387 | 1064 | 337 | 140 | 297 | 490 |
| ins | `get_ins_observations` | limit 15 | 6822 | 3163 | 3163 | 1950 | 337 | 94 | 233 | 490 |
| ins | `search` | recorded answer | 11478 | 5425 | 5425 | 0 | 0 | 0 | 0 | 5413 |
| environment | `list_environment_inventories` | recorded answer | 4510 | 2125 | 2125 | 1518 | 426 | 34 | 105 | 0 |
| environment | `read_environment_inventory` | limit 1 | 4006 | 1882 | 1882 | 1212 | 426 | 34 | 105 | 46 |
| environment | `read_environment_inventory` | limit 10 | 14704 | 7139 | 7139 | 6469 | 426 | 34 | 105 | 46 |
| environment | `read_environment_inventory` | limit 63 | 75915 | 37215 | 37215 | 36545 | 426 | 34 | 105 | 46 |
| environment | `search` | recorded answer | 1454 | 657 | 657 | 0 | 0 | 0 | 0 | 645 |
| interior | `search_interior_datasets` | limit 1 | 2848 | 1324 | 1324 | 597 | 546 | 34 | 105 | 0 |
| interior | `search_interior_datasets` | limit 5 | 5366 | 2529 | 2529 | 1802 | 546 | 34 | 105 | 0 |
| interior | `search_interior_datasets` | limit 10 | 8738 | 4148 | 4148 | 3421 | 546 | 34 | 105 | 0 |
| interior | `get_interior_dataset` | recorded answer | 119050 | 58289 | 58289 | 56106 | 594 | 748 | 799 | 0 |
| interior | `get_administrative_divisions` | recorded answer | 27876 | 13120 | 13120 | 10997 | 579 | 700 | 741 | 44 |
| interior | `search` | recorded answer | 840 | 374 | 374 | 0 | 0 | 349 | 0 | 2 |
| publications | `list_publications` | recorded answer | 22546 | 10880 | 10880 | 10647 | 214 | 0 | 0 | 0 |
| publications | `list_publication_issues` | recorded answer | 10710 | 5133 | 5133 | 4336 | 442 | 34 | 105 | 157 |
| publications | `read_publication_table` | first_year 2026 | 6042 | 2794 | 2794 | 1916 | 456 | 34 | 105 | 224 |
| publications | `read_publication_table` | first_year 2016 | 36150 | 17173 | 17173 | 16295 | 456 | 34 | 105 | 224 |
| publications | `read_publication_table` | first_year 1986 | 71762 | 34107 | 34107 | 33229 | 456 | 34 | 105 | 224 |
| publications | `read_publication_text` | recorded answer | 30261 | 14945 | 14945 | 13814 | 435 | 219 | 270 | 148 |
| publications | `search` | recorded answer | 6188 | 2931 | 2931 | 0 | 0 | 0 | 0 | 2919 |
<!-- response-sizes:end -->
