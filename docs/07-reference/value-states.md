# Value states: what a source writes when there is no value

ADR-0002 item 8 gives a value that is not ordinary one of five states, in a `value_state` field beside
the raw text. An ordinary value carries no state. This page says which states exist, which the code
emits, and for each source family which states a recorded fixture shows. A state no fixture shows is
`not observed` for that family: it is not assumed from another family or from the portal's
documentation.

| State | Meaning | Emitted by the code |
|---|---|---|
| `missing` | No field, no row, or a JSON null. | `classify_json` (a JSON null); no tool field carries it yet |
| `empty` | Present and blank: a blank cell, blank text, an empty INS set. | `get_ins_observations` points whose text is blank |
| `not_applicable` | The source documents the marker as not applicable. | never: no source documents one |
| `suppressed` | The source documents the marker as withheld. | never: no source documents one |
| `unknown` | A marker the source writes and does not explain: `n/a`, `N/A`, `null`, `-`. | `get_ins_observations` points whose text is such a marker |

The classifier is `tn_mcp_common::value_state` (`classify_text`, `classify_json`). A marker maps to
`not_applicable` or `suppressed` only when the source documents that meaning, and none does: a bare `n/a`
is `unknown`, never `not_applicable`. Climate readings and spreadsheet cells whose text is blank or a
marker are not returned as values (a reading is counted in `unparseable_values`; a cell stays `null` or
text as before), so those families carry no `value_state` field.

## Observation by family

Each cell is a recorded fixture and the text that shows the state in it (`path` then `::` then the
text), or `not observed`. `tests/conformance/tests/value_states.rs` opens each fixture and checks the
text is there. Hand-built fixtures are not used as evidence.

| Family | missing | empty | not_applicable | suppressed | unknown |
|---|---|---|---|---|---|
| CKAN DataStore rows | not observed | not observed | not observed | not observed | not observed |
| Spreadsheet and CSV cells | not observed | not observed | not observed | not observed | not observed |
| INS statistical series | not observed | `fixtures/ins/getdata_empty.xml` :: `<Series State="Success"/>` | not observed | not observed | not observed |
| Interior ministry pages | not observed | not observed | not observed | not observed | not observed |
| Environment ministry pages | not observed | not observed | not observed | not observed | not observed |

The only DataStore rows in the repository, `fixtures/offline/datastore_search_agridata_sample.json`, are
hand-built (its README says none was recorded), so they are not evidence and the CKAN row stays `not
observed` even though that file has a JSON null and a blank text. The two INS points that carry a state in
the tests (`""`, `n/a`) are written in the unit tests, not recorded, and are not counted here.

What this leaves open: whether any portal documents a suppression or not-applicable marker, and the
states the empty rows above stand for in the other families. Both need a recorded response or a
published definition, which this repository does not hold.
