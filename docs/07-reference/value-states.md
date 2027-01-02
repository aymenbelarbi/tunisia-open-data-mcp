# Value states: what a source writes when there is no value

What does a missing, empty or unknown value look like in each source? A value that is not ordinary carries
one of five states in `value_state`, beside its raw text
([ADR-0002](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md) item 8). An
ordinary value carries none. A state no fixture shows is `not observed` for that family and is never
assumed. Numbers, dates and units are in [value-conventions.md](value-conventions.md).

| State | Meaning | Emitted by the code |
|---|---|---|
| `missing` | No field, no row, or a JSON null. | the per-column summary of DataStore rows and of the climate `unit` column (a JSON null) |
| `empty` | Present and blank: a blank cell, blank text, an empty INS set. | `get_ins_observations` points whose text is blank; the per-column summary |
| `not_applicable` | The source documents the marker as not applicable. | never: no source documents one |
| `suppressed` | The source documents the marker as withheld. | never: no source documents one |
| `unknown` | A marker the source writes and does not explain: `n/a`, `N/A`, `null`, `-`. | `get_ins_observations` points whose text is such a marker; the per-column summary |

`tn_mcp_common::value_state` classifies (`classify_text`, `classify_json`, `classify_table_cell`). A bare
`n/a` is `unknown`, because no source documents what it means by it.

## How a cell's text becomes a value state

![A cell's text is trimmed; blank text is empty; the words n/a, null and a lone hyphen in any case are unknown; a JSON null is missing in a DataStore row and empty in a spreadsheet or CSV cell; anything else is an ordinary value with no state.](../assets/diagrams/value-states.svg)

The raw cell is never changed: the state is a count beside it, not a replacement for it.

## The per-column summary

Three tools count, for each column of the rows a call returns, how many cells are in a state. An entry
appears only when a returned cell has one.

| Tool | Where the counts are | Note |
|---|---|---|
| `query_tabular_dataset`, `read_tabular_resource` | `value_states` on the column | they cover the returned window, not the file |
| `get_climate_observations` | one `value_states` object by field name | only `unit` can have an entry: a blank or marked `valeur` is counted in `unparseable_values` |

A JSON null in a DataStore row is `missing`. A blank cell in a spreadsheet or CSV is `empty`, because it is
there and holds nothing. A tag on every cell is refused, because it would multiply the size of every row.
The counts are `calculated` in the field-class declaration.

## A place or a month without a value

A map has no cells with markers, so the tools of `tn-geo-mcp` do not use the five states. They say why there is no number,
in `absent` for `read_grid_values` and in `no_value_reason` for `get_geographic_evidence`:

| Word | Meaning | Ask again? |
|---|---|---|
| `no_data` | The map has a cell there, and its publisher left it empty: cloud, water, or nothing known. | no |
| `at_sea` | As above, and the point is in no delegation: at sea or abroad. `read_grid_values` says `no_data`. | no |
| `outside` | The map does not reach the place. | no |
| `no_file` | The publisher has no file for that place, month or year. A new month often comes weeks later. | next month |
| `not_read` | The publisher did not answer. | later |

Which grid has no value where is in [the data-quality page](GEO-DATA-QUALITY.md#grids).

None of them is zero. `not_comparable` is no absence: both values are there, and nobody has stated how far apart two
good ones may be, or they measure different things.

## Observation by family

Each cell is a recorded fixture and the text that shows the state in it (`path` then `::` then the
text), or `not observed`. `tests/conformance/tests/value_states.rs` opens each fixture and checks the
text is there. Hand-built fixtures are not used as evidence.

| Family | missing | empty | not_applicable | suppressed | unknown |
|---|---|---|---|---|---|
| CKAN DataStore rows | not observed | not observed | not observed | not observed | not observed |
| Spreadsheet and CSV cells | not observed | `fixtures/xlsx/inventaire_ANGED.xlsx` :: column `Titre en arabe` | not observed | not observed | not observed |
| Climate readings | not observed | not observed | not observed | not observed | not observed |
| INS statistical series | not observed | `fixtures/ins/getdata_empty.xml` :: `<Series State="Success"/>` | not observed | not observed | not observed |
| Interior ministry pages | not observed | not observed | not observed | not observed | not observed |
| Environment ministry pages | not observed | not observed | not observed | not observed | not observed |

Only recorded responses count as evidence. The DataStore rows in
`fixtures/offline/datastore_search_agridata_sample.json` are hand-built, and the two INS points with a
state (`""`, `n/a`) are written in unit tests. The recorded CSV and TSV files hold no blank cell and no marker.

**Still open:** whether any portal documents a marker for a suppressed or not applicable value, and what the
`not observed` cells stand for. Both need a recorded response or a published definition.
