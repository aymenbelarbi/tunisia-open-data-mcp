# Value states: what a source writes when there is no value

This page answers what a missing, empty or unknown value looks like in each source family. A
value that is not ordinary carries one of five states in a `value_state` field beside its raw
text ([ADR-0002](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md)
item 8); an ordinary value carries none. The page lists the states, says which the code emits,
and shows for each source family which states a recorded fixture demonstrates. A state no fixture shows is
`not observed` for that family: it is not assumed from another family or from the portal's
documentation. How numbers, dates and units are represented is left to
[value-conventions.md](value-conventions.md).

| State | Meaning | Emitted by the code |
|---|---|---|
| `missing` | No field, no row, or a JSON null. | the per-column summary of DataStore rows and of the climate `unit` column (a JSON null) |
| `empty` | Present and blank: a blank cell, blank text, an empty INS set. | `get_ins_observations` points whose text is blank; the per-column summary |
| `not_applicable` | The source documents the marker as not applicable. | never: no source documents one |
| `suppressed` | The source documents the marker as withheld. | never: no source documents one |
| `unknown` | A marker the source writes and does not explain: `n/a`, `N/A`, `null`, `-`. | `get_ins_observations` points whose text is such a marker; the per-column summary |

The classifier is `tn_mcp_common::value_state` (`classify_text`, `classify_json`,
`classify_table_cell`). A marker maps to `not_applicable` or `suppressed` only when the source
documents that meaning, and none does: a bare `n/a` is `unknown`, never `not_applicable`. The
two states stay unproduced until a source documents a marker, and this page does not guess one.

## How a cell's text becomes a value state

![A cell's text is trimmed; blank text is empty; the words n/a, null and a lone hyphen in any case are unknown; a JSON null is missing in a DataStore row and empty in a spreadsheet or CSV cell; anything else is an ordinary value with no state.](../assets/diagrams/value-states.svg)

The raw cell is never changed: the state is a count beside it, not a replacement for it.

## The per-column summary

DataStore rows (`query_tabular_dataset`), spreadsheet and CSV rows (`read_tabular_resource`) and
climate readings (`get_climate_observations`) state, for each column of the rows a call returns,
how many of the returned cells are in each state the classifier can tell from the cell text alone.
An entry is present only when at least one returned cell is in such a state, so a call whose cells
are all ordinary carries nothing extra.

- `query_tabular_dataset` and `read_tabular_resource` put the counts in `value_states` on the
  column entry they already return. The counts cover the returned window only, not the file.
- `get_climate_observations` has no column list, so it returns one small `value_states` object keyed
  by the name of the returned field. Only `unit` can have an entry today: a reading is returned only
  when its `valeur` is a number, and a blank or marked `valeur` is counted in `unparseable_values`
  as before.
- A DataStore row has a JSON null where a spreadsheet or CSV has a blank cell. The first is
  `missing` and the second `empty`, because a blank cell is there and holds nothing.

A tag on every cell is refused: it would multiply the size of every row, and a model reads the
counts to decide whether to look at the rows. The result is computed by this product from the
returned cells (class `calculated` in the field-class declaration).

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

A cell of the spreadsheet row names a recorded column: the test reads the file as the tool does and
finds a blank cell in that column. The recorded CSV and TSV files hold no blank cell and no marker. No
recorded response holds DataStore rows: the only DataStore rows in the repository,
`fixtures/offline/datastore_search_agridata_sample.json`, are hand-built (its README says none was
recorded), so they are not evidence even though that file has a JSON null and a blank text. Climate
readings are DataStore rows of the agridata stations, and no recorded station row has a blank unit.
The two INS points that carry a state in the tests (`""`, `n/a`) are written in the unit tests, not
recorded, and are not counted here.

What this leaves open: whether any portal documents a suppression or not-applicable marker, and the
states the `not observed` cells above stand for. Both need a recorded response or a published
definition, which this repository does not hold.
