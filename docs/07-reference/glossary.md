# Glossary

This page defines the words that tool results use as values (`stale`, `answered`, `outside_range`
and the rest), so you can read a result without guessing what a word means. It also lists the
source words the product returns as written and does not translate.

A definition says what the product does with the word. None is a legal or statistical
definition. [ADR-0002](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md) item 5 adopts external standards by reference, so this
page defines only the interface's own vocabulary and marks a source word `source-only` where the
product passes it through and does not claim to know its meaning. Where two source words may name
the same thing, [`crosswalk.md`](crosswalk.md) says how they relate and never merges them.

`tests/conformance/tests/glossary.rs` collects every enumerated value in the output schemas of
all tools (`tests/conformance/golden/tool-schemas/`) and fails when one has no row in the first
table for its field or no row in the second table. Portal identifiers (the `portal` field and an
`id` in a portal list) are named in [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md)
and are not listed here.

![A word that the interface defines, such as stale or answered, has its meaning in the first table of the glossary. A word that comes from a source is passed on as written and listed as source only. When two source words may name the same thing, the crosswalk says how they relate. A test fails when an interface word has no entry.](../assets/diagrams/value-of-a-word.svg)

## Interface terms

`Field` is the output field the value appears in.
`Defined in` is the document that states the rule. `Authority` is `this project` for a word the
interface defines. `Retrieved` is the date the entry was written or last checked against the
schema. The same word can appear under two fields: `refused` is a `reachability` value and a
`status` value.

| Term | Field | Meaning | Defined in | Authority | Retrieved |
|---|---|---|---|---|---|
| `stale` | `caveat` | Served from the cache because the portal did not answer a refresh in time. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `truncated` | `caveat` | More rows exist upstream than were returned. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `uncertain_header` | `caveat` | The header row of a spreadsheet could not be identified with confidence. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `partial_coverage` | `caveat` | Something is missing from the answer; the caveat's `detail` says what. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `plaintext_transport` | `caveat` | The host serves no HTTPS, so the content was not authenticated in transit. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `transformed_text` | `caveat` | Text in the answer is not letter for letter what the file holds; the caveat's `detail` says what was done. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-28 |
| `portal_sourced_text` | `caveat` | The answer carries free text the portal wrote. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `direct` | `route` | The program asked the source itself. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `relay` | `route` | A relay in Tunisia asked the source, because it did not answer the program. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `copy` | `route` | The source did not answer, and a dated copy inside the program was read. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `unencrypted` | `transport` | A site that serves no HTTPS was read, so the content can have been changed on its way. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `source` | `class` | A field value the portal published, passed through. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `transformed` | `class` | A field value read from the portal's text by this product, the text kept beside it. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `calculated` | `class` | A field value this product computed. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `merged` | `class` | A field value this product joined from more than one source. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `data` | `outcome` | An INS selection answered with values. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `rows` | `outcome` | A DataStore query answered with rows. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `not_queryable` | `outcome` | The resource is not in the DataStore; the answer carries its download link. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `outside_range` | `outcome` | The selection has data, but not for the years asked; the answer says which years have it. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `no_such_selection` | `outcome` | The selection has no data at all: a wrong element, a grouping node or a missing cube. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `connecting` | `reachability` | A portal's first check has not finished. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `available` | `reachability` | The portal answered its last check. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `unavailable` | `reachability` | The portal did not answer its last check. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `refused` | `reachability` | The portal is not contacted: it serves no HTTPS and this deployment refuses plaintext. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `answered` | `status` | A source answered with data. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `no_data` | `status` | A source answered and had nothing for the question. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `failed` | `status` | A source ended with an error. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `timed_out` | `status` | A source ran out of time. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `refused` | `status` | A source refused the request. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `budget_law` | `status` | A figure of the budget as voted before the year, `LF` in the file. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `amended_budget_law` | `status` | A figure of the budget as changed during the year, `LFC` in the file. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `result` | `status` | What was collected or spent, as opposed to planned. It does not say that the accounts are closed. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `provisional` | `status` | A figure the ministry calls provisional: from January to the end of a month, or of a whole year. A later bulletin can correct it. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `not_stated` | `status` | The file marks the column in a way it does not explain. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `yearly` | `how_often` | A publication that is one file with a column for each year, which the ministry replaces, or one with a file for each year, such as the finance laws. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `monthly` | `how_often` | A publication with one file for each month. `list_publication_issues` lists them. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `daily` | `how_often` | A publication with one file for most days, such as the rainfall reports. `list_publication_issues` lists those of one year at a time. | `docs/02-server-specs/MCP-13-onagri-nat-tn-13.md` | this project | 2026-12-28 |
| `half_yearly` | `how_often` | A publication with one file for June and one for December. `list_publication_issues` lists them. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `quarterly` | `how_often` | A publication with one line for the end of each quarter, such as the external debt. | `docs/02-server-specs/MCP-15-bct-gov-tn-15.md` | this project | 2027-01-01 |
| `once` | `how_often` | A census or a survey, whose files are not replaced by newer ones. `list_publication_issues` lists them by name. | `docs/02-server-specs/MCP-14-ins-tn-14.md` | this project | 2027-01-01 |
| `from_tunisia` | `flow` | Goods that Tunisia sold: its exports. In the record of another country these are its imports from Tunisia, and the answer still says `from_tunisia`. | `docs/02-server-specs/MCP-14-ins-tn-14.md` | this project | 2027-01-01 |
| `to_tunisia` | `flow` | Goods that Tunisia bought: its imports, and the other country's exports, whoever recorded them. | `docs/02-server-specs/MCP-14-ins-tn-14.md` | this project | 2027-01-01 |
| `source_error` | `reason` | A cell of a yearly series that holds a spreadsheet error, such as `#DIV/0!`. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `unreadable` | `reason` | A cell of a yearly series that holds text where a number should be. | `docs/02-server-specs/MCP-11-finances-gov-tn-11.md` | this project | 2026-12-28 |
| `annual` | `frequency` | An INS series with one value per year. | `docs/07-reference/value-conventions.md` | this project | 2026-12-19 |
| `quarterly` | `frequency` | An INS series with one value per quarter. The portal form it is read from was not observed by this project. | `docs/07-reference/value-conventions.md` | this project | 2026-12-22 |
| `monthly` | `frequency` | An INS series with one value per month. | `docs/07-reference/value-conventions.md` | this project | 2026-12-19 |
| `measured` | `kind` | A DataStore coverage figure that was counted, with its date. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `account_needed` | `kind` | The portal answers row queries to account holders only, so none is made. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-01 |
| `unsampled` | `kind` | A DataStore coverage figure that was never measured; no figure is guessed. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2026-12-19 |
| `governorate` | `level` | `ولاية`, the first level of the administrative division: 24 in the 2024 census. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `delegation` | `level` | `معتمدية`, the part of a governorate. An appointed official heads it, and it is not a municipality. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `sector` | `level` | `عمادة`, the smallest unit, part of a delegation. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `units` | `kind` | A layer of units with codes and names, and no shape. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `outlines` | `kind` | A layer of outlines of units. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `inside` | `relation` | The point is in this unit. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `on_border` | `relation` | The point is exactly on the border of this unit. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `beside` | `relation` | The point is outside this unit and within 1 km of its border. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `nearest` | `relation` | The point is in no unit and beside none. This is the closest one, and it does not hold the point. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `national` | `authority` | A Tunisian public body answers for the content, wherever it is hosted. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `external` | `authority` | Somebody else does, such as an international body, a university or a foreign agency. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `administrative_record` | `evidence` | What a body registers or decides, such as a list of schools or a permit. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `direct_measurement` | `evidence` | What an instrument measured at the place, such as an earthquake. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `satellite_observation` | `evidence` | Seen from a satellite, such as a burnt area or the height of the ground. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `interpolated` | `evidence` | Worked out between measurements, such as the monthly rain between gauges. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `model` | `evidence` | The result of a model, such as the faults of a seismic hazard model. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `derived_product` | `evidence` | Made from other data, such as the outlines of delegations. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `features` | `kind` | A layer of places and zones, each with a position. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `grids` | `kind` | A map cut into cells, each with a number or a class. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `no_data` | `absent` | The map has a cell at this place, and its publisher left it empty. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `outside` | `absent` | The map does not reach this place. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `no_file` | `absent` | The publisher has no file for this month, year or place. A new month is often published weeks later. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `not_read` | `absent` | The publisher did not answer, or its file could not be read. Asking again later can give the value. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `published` | `point_kind` | The position is the one the publisher gives. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `representative` | `point_kind` | The position stands for a line, an area or several places. The publisher does not give it, or gives the same one to several records. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `point` | `drawn_as` | The publisher draws the record as a point. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `line` | `drawn_as` | The publisher draws it as a line, such as a street. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `area` | `drawn_as` | The publisher draws it as an area, such as a permit. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `publisher` | `read_from` | The layer was read from its publisher, now or within the time it is kept. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `copy` | `read_from` | The publisher did not answer, and the layer is from the dated copy inside the program. | `docs/04-ops-reference/TOOL-REFERENCE.md` | this project | 2027-01-02 |
| `unit` | `kind` | Of a place asked about: a governorate or a delegation. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `point` | `kind` | Of a place asked about: a pair of coordinates. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `country` | `kind` | Of a place asked about: no place was given, so Tunisia and its waters. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `asked` | `point_kind` | The position is the one in the question. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `primary` | `role` | The source gives the answer. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `corroborating` | `role` | The source was made from something else and checks the answer. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `contextual` | `role` | The source helps to understand the answer, and is no check of it. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `fixed_reference` | `access_method` | Read from a table or a map inside the program. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `live_features` | `access_method` | Read from the publisher's file or service of places and zones. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `grid_values` | `access_method` | Read from one cell of the publisher's grid. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `area` | `gate` | Left out: the source does not cover the place. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `time` | `gate` | Left out: it has nothing of that time. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `resolution` | `gate` | Left out: its cells are too large for the place, or larger than the caller allows. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `purpose` | `gate` | Left out: it cannot serve what the answer is for, such as a trend from one date. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `cost` | `gate` | Left out: it needs more reads than are left. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `adds_nothing` | `gate` | Left out: it fits, and another source already answers. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `not_wanted` | `second_source` | No second source is needed. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `read` | `second_source` | A second source is read. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `missing` | `second_source` | One is needed, and none that was made from something else can be read. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `read` | `national_source` | A source of a Tunisian public body is read. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `linked` | `national_source` | A Tunisian public body has one that this server does not read. `links` names it. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `refused` | `national_source` | A Tunisian public body has one, and it was not chosen. `rejected_sources` says why. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `none` | `national_source` | This server knows of no source of a Tunisian public body that may be read. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `agree` | `cross_source_agreement` | An independent source gives the same, within the stated tolerance. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `differ` | `cross_source_agreement` | An independent source gives something else. Both values are in the answer. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `not_comparable` | `cross_source_agreement` | There is an independent source, and its values cannot be set against these. `discrepancies` and `comparisons` say why. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `single_source` | `cross_source_agreement` | No independent source has a value. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `agree` | `result` | The two values are at most `tolerance` apart. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `differ` | `result` | They are further apart. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `not_comparable` | `result` | They cannot be compared. `reasons` says why. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `high` | `confidence` | It can be relied on for what it is. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `medium` | `confidence` | Say it with its source. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `low` | `confidence` | Say it with its reason, or not at all. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `high` | `overall_confidence` | Of the whole answer: the lowest of its first source's findings. It can be relied on for what it is. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `medium` | `overall_confidence` | Of the whole answer: the lowest of its first source's findings. Say it with its source. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `low` | `overall_confidence` | Of the whole answer: the lowest of its first source's findings. Say it with its reason, or not at all. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `administrative_record` | `method` | A body's own register, list or map. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `direct_measurement` | `method` | Measured by an instrument. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `satellite_observation` | `method` | Seen from a satellite. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `interpolated` | `method` | Worked out between measurements, such as rain between gauges. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `model` | `method` | Computed by a model. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `derived_product` | `method` | Made from other data. | `docs/05-architecture/geo-design.md` | this project | 2027-01-02 |
| `no_data` | `no_value_reason` | The publisher left the cell empty: cloud, water, or nothing known. | `docs/07-reference/value-states.md` | this project | 2027-01-02 |
| `at_sea` | `no_value_reason` | The cell is empty and the point is in no delegation: at sea or abroad. | `docs/07-reference/value-states.md` | this project | 2027-01-02 |
| `outside` | `no_value_reason` | The layer does not reach the place. | `docs/07-reference/value-states.md` | this project | 2027-01-02 |
| `no_file` | `no_value_reason` | The publisher has no file for the place or the time. | `docs/07-reference/value-states.md` | this project | 2027-01-02 |
| `not_read` | `no_value_reason` | The publisher did not answer. Ask again later. | `docs/07-reference/value-states.md` | this project | 2027-01-02 |
| `missing` | `value_state` | No field, no row, or a JSON null. | `docs/07-reference/value-states.md` | this project | 2026-12-19 |
| `empty` | `value_state` | Present and blank. | `docs/07-reference/value-states.md` | this project | 2026-12-19 |
| `not_applicable` | `value_state` | The source documents the marker as not applicable. Not emitted yet. | `docs/07-reference/value-states.md` | this project | 2026-12-19 |
| `suppressed` | `value_state` | The source documents the marker as withheld. Not emitted yet. | `docs/07-reference/value-states.md` | this project | 2026-12-19 |
| `unknown` | `value_state` | A marker the source writes and does not explain (`n/a`, `-`). | `docs/07-reference/value-states.md` | this project | 2026-12-19 |

## Source-only terms

Each term is a source word the product returns as written. Its meaning is the source
institution's. No definition for it was found in this repository, and none is assumed.

| Term | Where it appears | Source | Definition reference | Retrieved |
|---|---|---|---|---|
| `Température` | `observations[].measurement` of the stations that label in French | agridata climate stations (`nom_fr`) | none published with the data | 2026-12-19 |
| `HC Air temperature` | `observations[].measurement` of the stations that label in English | agridata climate stations (`nom_fr`) | none published with the data | 2026-12-19 |
| `délégation` | the Interior ministry's administrative-division datasets | Interior ministry open-data portal | decree 96-543 of 1 April 1996 and its amendments, which name the delegations of each governorate and define none | 2027-01-02 |
