# Data semantics: result families, nulls, numbers, dates, time zone, units

This page answers, for a developer reading a result, how each tool represents numbers, nulls,
dates and units: what the servers read, and what they leave exactly as the portal published it.
Values are carried verbatim; where a normalised value exists it sits beside the raw one. Nothing
here is a legal or statistical conclusion. The page leaves the states a missing value can take to
[value-states.md](value-states.md), and each tool's arguments and result fields to
[the tool reference](../04-ops-reference/TOOL-REFERENCE.md).

![One module reads all numbers. Arabic-Indic digits are read as the digits they stand for. Text that can be read in one way only becomes a number and its text stays beside it. Text that is empty, ambiguous such as 1,234, a percentage, a code such as 007, or not a number gets no number and keeps its text with the reason.](../assets/diagrams/text-to-number.svg)

## Contents

- [One grammar for numbers and dates](#one-grammar-for-numbers-and-dates-tn_mcp_commonnumber-tn_mcp_commondate)
- [Numbers in spreadsheet and CSV cells](#numbers-in-spreadsheet-and-csv-cells-tn-tabular)
- [Climate readings](#climate-readings)
- [Dates](#dates)
- [Time zone](#time-zone)
- [Units and currency](#units-and-currency)
- [How to read the rest of this page](#how-to-read-the-rest-of-this-page)
- [Result family, per tool](#result-family-per-tool)
- [The families](#the-families)
- [Field dictionary](#field-dictionary)
- [What is done when a file is parsed, at call time, and never](#what-is-done-when-a-file-is-parsed-at-call-time-and-never)
- [Not supported: per-client quotas, tenants and billing](#not-supported-per-client-quotas-tenants-and-billing)

## One grammar for numbers and dates (`tn_mcp_common::number`, `tn_mcp_common::date`)

One module decides whether text is a number, and one whether it is a date. Spreadsheet cells (`Cell::as_f64`, column type
inference), climate readings, INS values, place and Interior-capital coordinates and the Interior division counts all call it;
no other place converts text to a number. The text the source wrote is always kept beside any number read from it. Nothing is
converted, scaled or localised: `12%` is refused as `percent` rather than read as 12.

![A decision tree for the text of one cell. Empty text is null. A leading zero as in 007 makes it a code. A percent sign, an exponent or a word such as NaN makes it text. One separator followed by exactly three digits, as in 1,234, can be read in two ways and stays text with a caveat. Everything else, such as 12,5 or 4 069 681, is a number, and its text stays beside it.](../assets/diagrams/number-decision.svg)

| Reader | For | How it differs |
|---|---|---|
| `read_number` | a cell whose meaning is not known | the grammar of the next section |
| `read_decimal` | a field that is a decimal by its nature, such as a coordinate | a comma is the point (`36,123` is 36.123), a leading zero is allowed (`05` minutes), and grouping, an exponent and non-finite words are refused |
| `parse_count` | a whole count that is not negative | `24`, `05`, `1 234` |

| Written with | Read as |
|---|---|
| Arabic-Indic digits (U+0660-0669, U+06F0-06F9) | the digits they stand for: `٣٤` is 34 |
| The Arabic decimal separator (U+066B), thousands separator (U+066C) and percent sign (U+066A) | their ASCII equivalents, in both readers: `١٬٢٣٤` is ambiguous like `1,234` |

**What follows for each source**

| Source | Consequence |
|---|---|
| INS values | a comma decimal and grouped thousands are read. An ambiguous `1,234` and a percent cell keep their text with no value, and an exponent such as `1E3` is not read |
| A column of Arabic-Indic digits | it can be typed `integer` |
| A coordinate with a comma | a decimal, whatever follows the comma |
| Division counts | grouped thousands are accepted |

**Dates** are read by `read_date`.

| Rule | Detail |
|---|---|
| Shapes | `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, then optionally a space or `T` and `HH:MM` or `HH:MM:SS`. Fractional seconds are dropped and a trailing `Z` is accepted |
| Range checks | months, days (by month and leap year), hours, minutes and seconds |
| Time basis | the wall clock as published: no zone is applied or converted, and an explicit offset is not a shape this reader accepts |
| Bounds | a bound covers its whole period |

![How a short date is read as a bound. From 2019-02 starts on the first of February at midnight. To 2019-02 runs to the 28th of February at 23:59:59, the end of the month, and to the 29th in a leap year. A reading dated 2019-02-14 falls inside, and one of 1 March does not.](../assets/diagrams/date-bounds.svg)

## Numbers in spreadsheet and CSV cells (`tn-tabular`)

One grammar decides whether text is a number (`Cell::as_f64` and column type inference use
it): an optional sign, digits, at most one decimal separator (`.` or `,`), and optional
grouping of thousands with a space, a no-break space (U+00A0) or a narrow no-break space
(U+202F), in groups of exactly three digits.

| Text | Outcome |
|---|---|
| `30.5`, `12,5` | a number (30.5, 12.5) |
| `4 069 681` | the integer 4069681 |
| `1 234,5` | 1234.5 (the space group fixes the comma as the decimal separator) |
| `1,234` | text, with a caveat: it can be 1234 or 1.234, and the text does not say which |
| `1,234,567`, `1.234,5`, `1,234.5` | text, with the same caveat |
| `NaN`, `inf`, `1E3`, `12%` | text: not numbers (refused as `non_finite`, `not_a_number` and `percent`) |
| `01`, `007` | text: a code with a leading zero |

A CSV or TSV cell is never retyped: `2011`, `007` and `1,234` all come back as the text the file
holds, and only the column's type reflects them. The test
`crates/tn-tabular/tests/raw_columns.rs` generates cells with accents, Arabic script, quotes,
commas, line breaks, padding and hidden characters, reads them as CSV and as a workbook, and
checks that the only differences are the removal of control and invisible characters, whole
workbook numbers returned as integers, and empty cells returned as `null`.

A column holding any text that is not a number is typed `text`. Cells that are ambiguous are
counted and the result carries a `partial_coverage` caveat naming how many.

A workbook stores every number as a double. A whole number that an `i64` holds exactly comes
back as an integer, as CSV gives it (`2011`, not `2011.0`). The workbook's display format is
not consulted: a cell shown as `5.00` that holds 5 is returned as 5.

## Climate readings

`get_climate_observations` reads the portal's text `valeur` with the same grammar.

| The portal wrote | The answer has |
|---|---|
| `47,5` or `4 069 681` | the number in `value`, and the text in `raw_value` |
| `1,234` | no reading: it is counted among the unparseable values |
| no `unite` | `unit: null`. The literal `unknown` is not written, and `null` is not a claim that the reading is unitless |
| some rows of a measurement without a unit | in `list_climate_stations`, `unit_not_stated: true` and the units that were stated; no placeholder is listed |

## Dates

| Where the date is | What comes back |
|---|---|
| A workbook date cell | ISO 8601: `2023-03-15`, or `2023-03-15T23:59:59` when it has a time (`.mmm` is added when it has milliseconds) |
| A duration | `h:mm:ss` |
| A date-formatted cell whose number cannot be a date (negative, or past 9999-12-31) | `#INVALID_DATE:<the number>`, counted in a caveat. It is never clamped to a plausible date |
| A text cell or a portal field | as the portal wrote it. The recorded fixtures hold ISO 8601 (`2023-03-15`), and `DD/MM/YYYY hh:mm:ss` for the INS `TIMESTAMP`. No pattern is converted into another |
| An INS observation period | the label as sent in `period` (`2014`, `2.2014`, the two forms the portal documents), with `period_start` and `period_end` beside it: `2014-01-01` and `2014-12-31`; `2016-02-01` and `2016-02-29`. A label in any other form has no companion dates. The two fields are declared `transformed` in `field_classes` |

## Time zone

No server converts time zones. Times a portal publishes without a zone are returned without
one. Assumption to read them by: Tunisia is Africa/Tunis, UTC+1 all year with no daylight
saving since 2008 (IANA time zone database, <https://data.iana.org/time-zones/tzdb/>).

## Units and currency

Units and currency are returned as published. No value is converted, scaled or rounded.

| The source wrote | Fields beside it |
|---|---|
| INS unit exactly `Dt` or `DT` (both occur, neither is rewritten) | `unit_currency: "TND"` (ISO 4217) |
| INS unit `millime` or `millimes` | `unit_currency: "TND"` and `unit_is_subunit: true`. A millime is a thousandth of a dinar; it is only tagged, and never converted to dinars |
| Any other form (`Million de dinars`, `dinar`, `Hectare`) | neither: no unit is guessed to be money |

These fields are declared `transformed` in `field_classes`.

The Arabic sibling fields (`title_ar`, `notes_ar`) are returned as published, each with a label of its script
(`title_ar_script`, `notes_ar_script`) computed from the letters of the text. The interior server does the same for `title_ar`, and
`find_geographic_features` for `name_ar`. The two tools that list administrative units give `name_ar` without a label: those names are
a table inside the program, and a test checks that each is in Arabic script.

| Label | The text has |
|---|---|
| `arabic` | only Arabic letters: U+0600 to U+06FF, U+0750 to U+077F, U+FB50 to U+FDFF and U+FE70 to U+FEFF |
| `latin` | only ASCII letters and U+00C0 to U+024F |
| `mixed` | both |
| `other` | neither |

The label states the script, not the language. A field with no Arabic letter also draws a caveat.

## How to read the rest of this page

The sections above give the number grammar, the date forms, the time-zone assumption and the
unit rules in prose. The sections below state, for each family of results, every behaviour a
client has to know to compare two answers, and tie each statement to the code that does it and
the test that shows it. The statements describe the code as it is. Status is one of:

- **implemented**: the code does it, and the test column names a passing test that shows it,
  or says `untested`.
- **intended**: decided (the ADR is named) and not yet done.
- **unknown**: not established from the code or the recorded fixtures; the row says what is
  missing.

Code and test cells are `file#symbol`, a function, type or constant defined in that file, so
the citation does not drift with line numbers.
`tests/conformance/tests/data_semantics.rs` fails when a tool has no row in the first table,
when a family used there has no section, when a record dictionary names other fields than the
tool's schema, when a cited symbol is not defined in its file, or when the statement on quotas,
tenants and billing is missing.

## Result family, per tool

| Tool | Family |
|---|---|
| `describe_ins_cube` | `ins catalogue` |
| `fetch` on `tn-environnement-mcp` | `documents` |
| `fetch` on `tn-geo-mcp` | `documents` |
| `fetch` on `tn-ins-mcp` | `documents` |
| `fetch` on `tn-interieur-mcp` | `documents` |
| `fetch` on `tn-opendata-mcp` | `documents` |
| `fetch` on `tn-publications-mcp` | `documents` |
| `find_administrative_areas` | `administrative areas` |
| `find_agricultural_cooperatives` | `catalogue records` |
| `find_containing_areas` | `administrative areas` |
| `find_crop_production_data` | `catalogue records` |
| `find_cultural_events` | `places and lines` |
| `find_cultural_sites` | `places and lines` |
| `find_geographic_features` | `places and zones` |
| `find_geographic_sources` | `geographic evidence` |
| `find_taxi_lines` | `places and lines` |
| `find_transport_stops` | `places and lines` |
| `find_water_resource_data` | `catalogue records` |
| `get_administrative_divisions` | `crawled pages` |
| `get_climate_observations` | `climate readings` |
| `get_dataset_metadata` | `catalogue records` |
| `get_foreign_trade` | `lines of trade` |
| `get_geographic_evidence` | `geographic evidence` |
| `get_ins_observations` | `ins observations` |
| `get_interior_dataset` | `crawled pages` |
| `get_resource_schema` | `catalogue records` |
| `list_climate_stations` | `climate readings` |
| `list_environment_inventories` | `crawled pages` |
| `list_geographic_layers` | `administrative areas` |
| `list_ins_cubes` | `ins catalogue` |
| `list_organizations` | `catalogue records` |
| `list_portals` | `catalogue records` |
| `list_publication_issues` | `documents` |
| `list_publications` | `yearly series` |
| `list_themes` | `catalogue records` |
| `query_tabular_dataset` | `datastore rows` |
| `read_environment_inventory` | `spreadsheet tables` |
| `read_grid_values` | `values of a grid` |
| `read_pdf_resource` | `pdf text` |
| `read_publication_table` | `yearly series` |
| `read_publication_text` | `pdf text` |
| `read_tabular_resource` | `spreadsheet tables` |
| `search` on `tn-environnement-mcp` | `documents` |
| `search` on `tn-geo-mcp` | `documents` |
| `search` on `tn-ins-mcp` | `documents` |
| `search` on `tn-interieur-mcp` | `documents` |
| `search` on `tn-opendata-mcp` | `documents` |
| `search` on `tn-publications-mcp` | `documents` |
| `search_ins_indicators` | `ins catalogue` |
| `search_interior_datasets` | `crawled pages` |
| `search_public_procurement` | `procurement notices` |
| `search_tunisian_open_data` | `catalogue records` |

## The families

### `datastore rows`

`query_tabular_dataset`. Rows come from CKAN's DataStore, which has its own types.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A row is an object keyed by the DataStore column name; each column carries `datastore_type`, the portal's own word for its type. A cell is whatever JSON value the portal sent. | implemented | `crates/tn-ckan-server/src/rows.rs#query_rows` | `crates/tn-ckan-server/src/server.rs#a_datastore_row_keeps_nulls_empty_strings_and_numbers_as_sent` |
| Null and empty | A JSON null stays null and an empty string stays an empty string; the two are not merged. No cell carries a state; a column does, as a count ([detail](#datastore-rows-null-and-empty)). | implemented | `crates/tn-ckan-server/src/rows.rs#query_rows`, `crates/tn-ckan-server/src/rows.rs#datastore_column_states` | `crates/tn-ckan-server/src/server.rs#a_datastore_row_keeps_nulls_empty_strings_and_numbers_as_sent`, `crates/tn-ckan-server/src/partial_answers.rs#query_rows_summarises_value_states_per_column_and_never_per_cell` |
| Decimal and thousands | Nothing is read. A number the portal typed as a number is a number; `47,5` in a text column stays the text `47,5`. | implemented | `crates/tn-ckan-server/src/rows.rs#query_rows` | `crates/tn-ckan-server/src/server.rs#a_datastore_row_keeps_nulls_empty_strings_and_numbers_as_sent` |
| Precision and rounding | None applied: the digits the portal sent are the digits returned. | implemented | `crates/tn-ckan-server/src/rows.rs#query_rows` | `crates/tn-ckan-server/src/server.rs#a_datastore_row_keeps_nulls_empty_strings_and_numbers_as_sent` |
| Dates and periods | Returned as the portal typed them, text or timestamp; no format is parsed or converted and no time zone is assumed. | implemented | `crates/tn-ckan-server/src/rows.rs#query_rows` | untested |
| Unit and scale | The DataStore states none. A unit written in a column name or a cell is the portal's; nothing is converted or scaled. | implemented | none | untested |

#### DataStore rows: null and empty

A JSON null stays null and an empty string stays an empty string; the two are not merged. No
cell carries a state. Each column of the returned rows with a null, a blank or an unexplained
marker such as `n/a` carries `value_states`, a count of its returned cells in each state, and a
column with none carries nothing (ADR-0002 item 8; see [value-states.md](value-states.md)).

### `spreadsheet tables`

`read_tabular_resource`, `read_environment_inventory`. A CSV, XLSX or XLS file parsed when it is first read and held in a cache.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Each cell is null, an integer, a number, a boolean or text. Each column gets a type from its data, never from a declaration: `integer`, `float`, `boolean`, `text` or `empty` (`inferred_type`). | implemented | `crates/tn-tabular/src/table.rs#Cell`, `crates/tn-tabular/src/table.rs#infer_column_type` | `crates/tn-tabular/src/table.rs#column_types_are_inferred_from_data_not_declarations` |
| Null and empty | A blank CSV cell and an empty workbook cell are null. A workbook text cell holding only spaces is returned as text and counts as empty when the column is typed. Columns carry a count of their cells in each state ([detail](#spreadsheet-tables-null-and-empty)). | implemented | `crates/tn-tabular/src/parse.rs#parse_delimited`, `crates/tn-tabular/src/table.rs#is_null` | `crates/tn-tabular/src/table.rs#blank_text_counts_as_null`, `crates/tn-ckan-server/src/rows.rs#a_recorded_workbook_summarises_its_blank_cells_per_column_of_the_window` |
| Decimal and thousands | One grammar for text cells: sign, digits, one `.` or `,` decimal, optional space, no-break space or narrow no-break space grouping in threes. `1 234,5` is 1234.5; `1,234`, `1,234,567` and `1.234,5` are ambiguous, stay text and are counted in a caveat; `NaN`, `1E3`, `12%` and `007` are text. See [Numbers in spreadsheet and CSV cells](#numbers-in-spreadsheet-and-csv-cells-tn-tabular). | implemented | `crates/tn-mcp-common/src/number.rs#read_number`, `crates/tn-tabular/src/table.rs#as_f64` | `crates/tn-mcp-common/src/number.rs#each_shape_has_one_outcome`, `crates/tn-tabular/src/table.rs#the_numeric_grammar_has_one_documented_outcome_per_shape`, `crates/tn-tabular/src/table.rs#a_column_of_codes_or_ambiguous_numbers_is_not_typed_as_numbers` |
| Precision and rounding | A workbook double that an `i64` holds exactly is returned as an integer; any other is the parsed double. Nothing is rounded and the workbook's display format is not read. | implemented | `crates/tn-tabular/src/parse.rs#float_cell` | untested |
| Dates and periods | A workbook date cell is ISO 8601 text (`2023-03-15`, with `T` and time when it has one); a date-formatted number outside what a date can be is `#INVALID_DATE:<number>` and counted, never clamped. Dates written as text are returned as written. | implemented | `crates/tn-tabular/src/parse.rs#render_excel_datetime` | `crates/tn-tabular/src/parse.rs#a_date_cell_reads_as_a_date_and_not_as_a_day_count`, `crates/tn-tabular/src/parse.rs#a_serial_past_the_end_of_the_1904_system_is_marked_not_clamped` |
| Unit and scale | None stated or read. A unit in a header or a cell is text; nothing is converted or scaled. | implemented | none | untested |

#### Spreadsheet tables: null and empty

Each returned column with a blank cell or a marker such as `n/a` carries `value_states`, a
count of its returned cells in each state; a blank cell is `empty` there (see
[value-states.md](value-states.md)).

### `yearly series`

`read_publication_table`, and `list_publications`, which lists them. A finance ministry workbook or monthly bulletin read by the rules of [MCP-11](../02-server-specs/MCP-11-finances-gov-tn-11.md#3-how-a-workbook-is-read): one column for each year, months and status, one row for each label.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | `rows[].values` holds one number or `null` for each entry of `columns`, under the name `YEAR STATUS`, such as `2025 result`. A label, a note and a header are text. | implemented | `crates/tn-publications/src/table.rs#TableRow`, `crates/tn-publications/src/table.rs#key` | `crates/tn-publications/tests/publications_server.rs#one_call_gives_the_plan_and_the_result_of_2025_and_the_plan_of_2026` |
| Null and empty | An empty cell is `null`. A cell that holds something other than a number is `null` too, and `gaps` names it and why. A number no label explains is not served, and `left_out` says where it is. | implemented | `crates/tn-publications/src/finances.rs#read_series` | `crates/tn-publications/tests/finances_workbooks.rs#a_cell_that_is_not_a_number_is_a_gap_and_not_a_zero`, `crates/tn-publications/tests/finances_workbooks.rs#every_number_is_served_or_named_as_not_served` |
| Decimal and thousands | In a workbook only numeric cells are figures, and a number written as text is `unreadable`, never parsed. In a bulletin `22 545,8` is read as 22545.8, with a comma for decimals and spaces between thousands. A `-` fills its cell and gives `null`, because the page does not say whether it means zero. `rows[].printed` keeps the figures as the page has them. | implemented | `crates/tn-publications/src/finances.rs#figure`, `crates/tn-publications/src/bulletin.rs#read_bulletin` | `crates/tn-publications/tests/finances_workbooks.rs#a_cell_that_is_not_a_number_is_a_gap_and_not_a_zero`, `crates/tn-publications/tests/finances_bulletins.rs#figures_stand_under_their_row_and_column` |
| Precision and rounding | None applied: the double the workbook stores, not the rounded number it shows. The deficit of 2025 is `-9249.05999999999` where the sheet shows −9,249.06. | implemented | `crates/tn-publications/src/finances.rs#figure` | `crates/tn-publications/tests/finances_workbooks.rs#every_number_is_served_or_named_as_not_served` |
| Dates and periods | `columns[].year` is a calendar year read from the header, and `label` is the header as written. `status` says what the figure is: `budget_law`, `amended_budget_law`, `result`, `provisional` or `not_stated`. `months` names the months a bulletin's column covers, always from January, and is absent for a whole year. | implemented | `crates/tn-publications/src/finances.rs#read_columns` | `crates/tn-publications/tests/finances_workbooks.rs#sixty_three_columns_from_1986_to_the_budget_law_of_2026` |
| Unit and scale | `million TND`, `fraction of GDP` (`0.055` is 5.5%) or `fraction`, read from the sheet and written out in English. Nothing is converted or scaled. | implemented | `crates/tn-publications/src/finances.rs#unit_of` | `crates/tn-publications/tests/finances_workbooks.rs#units_come_from_the_sheet` |

### `lines of trade`

`get_foreign_trade`. What one source recorded of Tunisia's trade in one product: [MCP-14](../02-server-specs/MCP-14-ins-tn-14.md) for the institute's record, [MCP-20](../02-server-specs/MCP-20-partner-trade-records-20.md) for the partners'.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A line has a country and its number, a period, a quantity and a value. Both are numbers, and their units are stated once for the answer. | implemented | `crates/tn-publications/src/trade.rs#TradeLine` | `crates/tn-publications/tests/trade.rs#a_line_of_the_institute_is_given_as_it_stands` |
| Null and empty | A quantity or a value that the source leaves empty is `null`. A country without a line traded nothing that the source recorded, and no line of zero is made for it. | implemented | `crates/tn-publications/src/trade.rs#figure`, `crates/tn-publications/src/trade.rs#read_comtrade` | `crates/tn-publications/tests/trade.rs#a_line_that_is_not_there_is_not_found` |
| Decimal and thousands | The institute's file has a comma for decimals and no thousands: `1340600,405` is read as 1340600.405. The two others send JSON numbers. A figure written in another way makes the file one that changed, and no line of it is given. | implemented | `crates/tn-publications/src/trade.rs#figure` | `crates/tn-publications/tests/trade.rs#another_file_than_the_known_one_is_refused` |
| Precision and rounding | None applied. | implemented | `crates/tn-publications/src/trade.rs#TradeLine` | `crates/tn-publications/tests/trade.rs#a_hundred_lines_are_those_of_the_file` |
| Dates and periods | `period` is a month, `2026-01`, or a year, `2024`, written in one way whoever recorded it. | implemented | `crates/tn-publications/src/trade.rs#read_eurostat`, `crates/tn-publications/src/trade.rs#read_comtrade` | `crates/tn-publications/tests/trade.rs#comtrade_gives_a_year_or_a_month_of_one_country_or_all` |
| Unit and scale | `quantity_unit` and `value_unit`: kilograms and dinars for the institute, 100 kilograms and euros for Eurostat, kilograms and US dollars for UN Comtrade. Nothing is converted, so two records are not added up. | implemented | `crates/tn-publications/src/trade.rs#Records` | `crates/tn-publications/tests/trade.rs#a_member_state_s_record_is_given_with_why_it_differs` |

### `procurement notices`

`search_public_procurement`. Lines of the procurement portal's own lists, and the page of one award, read by the rules of [MCP-16](../02-server-specs/MCP-16-marchespublics-gov-tn-16.md).

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Every field of a notice is text, except `small_firms_only`, which is true or false. | implemented | `crates/tn-publications/src/procurement.rs#Notice` | `crates/tn-publications/tests/procurement.rs#every_notice_of_an_answer_is_given_as_it_stands` |
| Null and empty | What the site leaves empty is absent from the notice. What is left out on purpose is named in `award.withheld`. | implemented | `crates/tn-publications/src/procurement.rs#read_lines`, `crates/tn-publications/src/procurement.rs#read_award` | `crates/tn-publications/tests/procurement.rs#a_person_who_won_is_not_named` |
| Decimal and thousands | An amount is the text of the page and is not read as a number. | implemented | `crates/tn-publications/src/procurement.rs#read_award` | `crates/tn-publications/tests/procurement.rs#an_award_gives_its_amounts_and_its_firm` |
| Precision and rounding | None applied: no amount is calculated. | implemented | `crates/tn-publications/src/procurement.rs#read_award` | `crates/tn-publications/tests/procurement.rs#an_award_gives_its_amounts_and_its_firm` |
| Dates and periods | `published` and `closes` are as the site writes them. `published_from` and `published_to` take a day, a month or a year and go to the site. | implemented | `crates/tn-publications/src/procurement.rs#lines_at` | `crates/tn-publications/tests/procurement.rs#a_search_goes_to_the_site_with_its_words_and_days` |
| Unit and scale | The page states the currency beside the amount, and it stays there. | implemented | `crates/tn-publications/src/procurement.rs#read_award` | `crates/tn-publications/tests/procurement.rs#an_award_gives_its_amounts_and_its_firm` |

### `ins observations`

`get_ins_observations`. XML from the national statistics institute, grouped into series at call time.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A series has an indicator, its attribution, a unit, coordinates (dimension id to element key, with names beside them), a frequency and points. A point has `period` (text), `value` (number or null) and `raw_value` (text, only when the value is not a number). | implemented | `crates/tn-ins-client/src/observations.rs#Point`, `crates/tn-ins-client/src/observations.rs#build` | `crates/tn-ins-client/src/observations.rs#a_value_that_does_not_parse_keeps_what_the_portal_sent` |
| Null and empty | A cell the portal lists with no text is kept, with `value` null and `raw_value` empty: "listed and empty" is not "not mentioned". A text that is not a number is kept in `raw_value`, and a point with no value carries `value_state` ([detail](#ins-observations-null-and-empty)). | implemented | `crates/tn-ins-client/src/observations.rs#parse_series` | `crates/tn-ins-client/src/observations.rs#a_set_with_no_value_is_kept_rather_than_dropped`, `crates/tn-ins-client/src/observations.rs#a_non_numeric_value_is_reported_rather_than_dropped`, `crates/tn-ins-client/src/observations.rs#a_value_that_is_not_a_finite_number_keeps_its_text`, `crates/tn-ins-client/src/observations.rs#ins_values_read_under_the_shared_grammar`, `crates/tn-ins-client/src/observations.rs#a_point_with_no_value_carries_its_state` |
| Decimal and thousands | The value text is read with the shared grammar (`tn_mcp_common::number::parse_number`): a point or comma decimal and grouped thousands are read; an ambiguous `1,234` and any other text go to `raw_value`. No recorded INS fixture holds a comma decimal, so which forms the portal sends beyond the point decimal is not known. | unknown | `crates/tn-ins-client/src/observations.rs#parse_series` | `crates/tn-ins-client/src/observations.rs#a_value_that_does_not_parse_keeps_what_the_portal_sent` |
| Precision and rounding | No rounding. The portal's `9031580.0000000000` is read as 9031580 and the text is kept only when it does not parse, so the portal's trailing zeros are not returned. | implemented | `crates/tn-ins-client/src/observations.rs#parse_series` | `crates/tn-ins-client/src/observations.rs#values_are_parsed_but_the_portals_own_formatting_is_kept` |
| Dates and periods | `period` is the label as sent (`2014`, `2.2014`); a quarter, which INS was not observed to send, is written `yyyy-Qn`. A year, month or quarter also gets `period_start` and `period_end` as ISO 8601 dates; another label has none. Points are ordered oldest first when every label is one of those, otherwise in the portal's order. | implemented | `crates/tn-ins-client/src/observations.rs#period_bounds`, `crates/tn-ins-client/src/observations.rs#chronological` | `crates/tn-ins-client/src/observations.rs#a_period_keeps_its_label_and_gains_iso_bounds`, `crates/tn-ins-client/src/observations.rs#values_sent_newest_first_come_out_oldest_first`, `crates/tn-ins-client/src/observations.rs#a_series_with_an_unreadable_period_keeps_the_portals_order` |
| Unit and scale | `unit` is the portal's text. `Dt` or `DT` also gets `unit_currency: "TND"`, `millime` and `millimes` get it with `unit_is_subunit: true`. No value is converted to dinars and no scale word in a unit (`Millions de dinars`) is applied to the value: whether a number is already scaled is stated only by the unit text. | implemented | `crates/tn-ins-client/src/observations.rs#build` | `crates/tn-ins-client/src/observations.rs#a_dinar_unit_gets_a_currency_companion_and_a_millime_is_a_subunit` |

#### INS observations: null and empty

A cell the portal lists with no text is kept, with `value` null and `raw_value` empty: "listed
and empty" is not "not mentioned". A text that is not a number (`n/a`) is kept in `raw_value`.
A non-finite number is treated the same way, and so is a percent cell (`12%`).

The value is read with the shared grammar: `47,5` and `4 069 681` read, an ambiguous `1,234` is
no value.

A point with no value carries `value_state`: `empty` for a blank, `unknown` for a bare `n/a`,
`N/A`, `null` or `-`, none for other text. No marker is read as suppressed or not applicable,
because no source documents one (ADR-0002 item 8; see [value-states.md](value-states.md)).

### `climate readings`

`get_climate_observations`, `list_climate_stations`. Long-format DataStore rows (one per measurement per hour) whose `valeur` is typed text for every station.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A reading has `observed_at` (text), `measurement` (text), `unit` (text or null), `value` (number) and `raw_value` (the portal's text). | implemented | `crates/tn-ckan-server/src/climate.rs#observation_from_row` | `crates/tn-ckan-server/src/climate.rs#a_real_row_becomes_a_typed_observation` |
| Null and empty | A row with no unit has `unit: null`; the word `unknown` is never written. A row missing its date, measurement or value text is not reported, and a `valeur` that is not a number is counted in `unparseable_values` ([detail](#climate-readings-null-and-empty)). | implemented | `crates/tn-ckan-server/src/climate.rs#text`, `crates/tn-ckan-server/src/climate.rs#observation_from_row` | `crates/tn-ckan-server/src/climate.rs#a_missing_unit_is_absent_rather_than_a_placeholder`, `crates/tn-ckan-server/src/climate.rs#a_blank_or_marked_unit_cell_is_in_a_state_and_a_unit_is_not`, `crates/tn-ckan-server/src/climate.rs#a_row_missing_a_required_field_is_not_half_reported`, `crates/tn-ckan-server/src/climate.rs#a_missing_unit_in_the_vocabulary_is_flagged_and_not_listed`, `crates/tn-ckan-server/src/climate.rs#a_value_that_is_not_a_number_is_rejected_rather_than_coerced` |
| Decimal and thousands | The same grammar as spreadsheet cells: `47,5` and `4 069 681` read; an ambiguous `1,234` is no reading and is counted, not read as 1.234. | implemented | `crates/tn-ckan-server/src/climate.rs#observation_from_row` | `crates/tn-ckan-server/src/climate.rs#a_comma_decimal_is_read_as_a_number`, `crates/tn-ckan-server/src/climate.rs#a_reading_keeps_its_text_and_reads_the_shared_number_grammar` |
| Precision and rounding | No rounding; the number is the double read from `raw_value`, which is returned beside it. `NaN` and infinity are not readings. | implemented | `crates/tn-ckan-server/src/climate.rs#observation_from_row` | `crates/tn-ckan-server/src/climate.rs#a_non_finite_value_never_reaches_the_caller` |
| Dates and periods | `observed_at` is the portal's text (`YYYY-MM-DD HH:MM:SS`), compared as a date against `from` and `to`. A row whose date is not a readable shape is counted in `unreadable_dates`. No time zone is assumed or converted ([detail](#climate-readings-dates-and-periods)). | implemented | `crates/tn-ckan-server/src/climate.rs#within`, `crates/tn-ckan-server/src/climate.rs#bounds` | `crates/tn-ckan-server/src/climate.rs#a_bare_date_in_to_covers_the_whole_day`, `crates/tn-ckan-server/src/climate.rs#a_range_excludes_both_ends_correctly`, `crates/tn-ckan-server/src/climate.rs#an_inclusive_to_includes_the_last_moment_of_every_bound_shape`, `crates/tn-ckan-server/src/climate.rs#a_row_with_an_unexpected_date_shape_is_counted` |
| Unit and scale | `unit` is verbatim per reading, and a station's every unit for a measurement is listed (`°C` and `°c`; `hPa` and `mm/j` for one pressure name). Nothing is normalised, converted or scaled. | implemented | `crates/tn-ckan-server/src/climate.rs#measurements_from_pairs` | `crates/tn-ckan-server/src/climate.rs#a_vocabulary_is_one_entry_per_name_with_its_units_gathered` |

#### Climate readings: null and empty

A row with no unit has `unit: null`; the word `unknown` is never written. `value_states.unit`
counts the returned readings whose unit cell was null, blank or a marker such as `n/a`, and is
absent when none was.

A row missing its date, measurement or value text is not reported. A `valeur` that is not a
number is left out and counted in `unparseable_values`.

In `list_climate_stations` a measurement with unit-less rows has `unit_not_stated: true`.

#### Climate readings: dates and periods

`observed_at` is the portal's text (`YYYY-MM-DD HH:MM:SS`) and is compared as a date against
`from` and `to`, which accept `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`. A `to`
covers the whole of its year, month or day, and a `T` separator is the same moment as a space.

A row whose date is not one of those shapes is counted in `unreadable_dates`, left out when
`from` or `to` is given, and named in a caveat. No time zone is assumed or converted.

### `crawled pages`

`get_interior_dataset`, `search_interior_datasets`, `get_administrative_divisions`, `list_environment_inventories`. HTML pages of two ministries, parsed at call time.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Every value read from a page is text: metadata labels and values, table headers and cells, totals rows, links. The division join reads delegation, imada and governorate counts as integers. | implemented | `crates/tn-html-crawl/src/interieur.rs#parse_detail`, `crates/tn-html-crawl/src/divisions.rs#counts` | `crates/tn-html-crawl/src/interieur.rs#a_tables_header_and_rows_come_back_exactly_as_published` |
| Null and empty | A field the page does not state is `null` in a listing. How an empty table cell is returned is not covered by a test. A count cell in the division join that is not a plain integer drops its row from that dataset's figures; no test names the case. | unknown | `crates/tn-html-crawl/src/interieur.rs#parse_listing`, `crates/tn-html-crawl/src/divisions.rs#counts` | untested |
| Decimal and thousands | No cell is read as a number except the division counts (read with the shared count reader: digits, or thousands grouped by spaces; `1,234` and a decimal are no count) and the capitals' latitude and longitude (the shared decimal reader). | implemented | `crates/tn-html-crawl/src/divisions.rs#counts`, `crates/tn-html-crawl/src/divisions.rs#capitals_of`, `crates/tn-geo/src/reading.rs#read_pair` | `crates/tn-html-crawl/src/divisions.rs#counts_and_coordinates_read_through_the_shared_grammar` |
| Precision and rounding | None. Text is trimmed and runs of whitespace collapsed; nothing else changes. | implemented | `crates/tn-html-crawl/src/interieur.rs#collapse` | `crates/tn-html-crawl/src/interieur.rs#a_tables_header_and_rows_come_back_exactly_as_published` |
| Dates and periods | `published` and `temporal_coverage` are the catalogue's text. Most of the catalogue dates from 2013-2015 and the coverage is returned with every result. No pattern is converted. | implemented | `crates/tn-html-crawl/src/interieur.rs#parse_listing` | `crates/tn-html-crawl/src/interieur.rs#the_published_date_does_not_carry_the_breadcrumb_separator` |
| Unit and scale | None stated by the pages; none applied. `published_totals` are the ministry's printed totals, cell by cell, and are not checked against the data rows. | implemented | `crates/tn-html-crawl/src/interieur.rs#parse_detail` | `crates/tn-html-crawl/src/interieur.rs#the_totals_table_beside_the_data_is_returned_as_published` |

### `places and lines`

`find_cultural_sites`, `find_cultural_events`, `find_transport_stops`, `find_taxi_lines`. Built at call time from DataStore rows read through a pinned map or a resource title.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A place has `name`, `latitude` and `longitude` (numbers), `venue`, `category`, `source_dataset` and, with a point, `distance_km`. A line has the portal's `description` text and a governorate taken from the resource title. | implemented | `crates/tn-ckan-server/src/places.rs#place_from_row`, `crates/tn-ckan-server/src/taxi.rs#governorate_of` | `crates/tn-ckan-server/src/places.rs#a_row_maps_through_the_portals_own_column_names` |
| Null and empty | `venue` and `category` are absent when the mapped column is blank or unmapped. A row with no usable name or coordinates is dropped, and the caveat counts it with its reason; it is never named empty. Another caveat counts the places returned that share a point with two others or more. | implemented | `crates/tn-ckan-server/src/places.rs#place_from_row` | `crates/tn-ckan-server/src/places.rs#dropped_rows_are_counted_with_their_reasons`, `crates/tn-ckan-server/src/places.rs#a_row_with_no_name_is_skipped_rather_than_named_empty`, `crates/tn-ckan-server/src/places.rs#places_at_one_point_are_said_to_share_it` |
| Decimal and thousands | A coordinate sent as a string is read with the shared decimal reader (a comma is the point; `NaN` and `inf` are no place), including degrees-minutes-seconds with a hemisphere marker; a garbled component is refused instead of shifted. Coordinates outside Tunisia (latitude 29 to 38.5, longitude 6 to 13.7) are dropped and counted; an exchanged pair and metres of a projected grid are named as such and not converted. | implemented | `crates/tn-geo/src/reading.rs#read_pair`, `crates/tn-geo/src/extent.rs#TUNISIA` | `crates/tn-ckan-server/src/places.rs#a_coordinate_sent_as_a_string_still_parses`, `crates/tn-geo/src/reading.rs#every_form_the_portals_publish_is_read`, `crates/tn-geo/src/reading.rs#what_is_not_a_place_in_tunisia_says_why` |
| Precision and rounding | `distance_km` is the length of the shortest path on the WGS 84 ellipsoid, rounded to 0.01 km, the only number this product rounds. A coordinate is returned as read. | implemented | `crates/tn-geo/src/distance.rs#metres`, `crates/tn-geo/src/distance.rs#published_km` | `crates/tn-geo/src/distance.rs#distances_across_tunisia_are_the_geodesic`, `crates/tn-ckan-server/src/places.rs#a_distance_is_rounded_to_hundredths_of_a_kilometre` |
| Dates and periods | None: these listings carry no date except `map_validated_at`, the day the pinned map was last checked against the portal. | implemented | `crates/tn-ckan-server/src/resource_map.rs#MappedResource` | `crates/tn-ckan-server/src/places.rs#an_answer_says_when_its_map_was_last_checked` |
| Unit and scale | Distances are kilometres, in and out. The taxi description is free text and is not split into origin, destination or fare. | implemented | `crates/tn-geo/src/distance.rs#published_km` | `crates/tn-geo/src/distance.rs#a_published_distance_has_two_decimals` |

### `administrative areas`

`find_administrative_areas`, `find_containing_areas`, `list_geographic_layers`. The unit list of the 2024 census and the World Bank's outlines of delegations, both recorded inside the program ([ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md)).

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A code is text and never a number: two, four or six digits, each beginning with the code of the unit above. `iso_code` is a different code and its digits differ. | implemented | `crates/tn-geo/src/divisions.rs#Division`, `crates/tn-geo-server/src/areas.rs#AdministrativeArea` | `crates/tn-geo-server/src/areas.rs#an_iso_code_finds_its_governorate_and_not_the_one_with_those_digits` |
| Null and empty | No match is an empty list with a note, never an error. `created`, `census_name_fr`, `iso_code` and `district` are absent when they do not apply. A point in no delegation gets the closest one marked `nearest`, and not as `inside`. | implemented | `crates/tn-geo-server/src/areas.rs#find`, `crates/tn-geo-server/src/containing.rs#answer` | `crates/tn-geo-server/src/containing.rs#a_point_at_sea_gets_the_nearest_unit_and_is_not_put_in_it` |
| Decimal and thousands | A latitude and a longitude are JSON numbers in decimal degrees. A text is refused. | implemented | `crates/tn-geo-server/src/containing.rs#ContainingArgs` | `tests/conformance/tests/log_content.rs#a_coordinate_reaches_no_line_of_the_log` |
| Precision and rounding | `border_distance_km` is rounded to 0.01 km. It measures to an outline that is simplified, so it is not the distance to the legal limit. | implemented | `crates/tn-geo/src/distance.rs#published_km`, `crates/tn-geo/src/area.rs#metres_to_border` | `crates/tn-geo/src/distance.rs#a_published_distance_has_two_decimals` |
| Dates and periods | `edition` names the unit list an answer is from. `created.signed_on` is the day a decree was signed. Each source states the day it was read. | implemented | `crates/tn-geo/src/divisions.rs#EDITION`, `crates/tn-geo-server/src/sources.rs#SourceRecord` | `crates/tn-geo-server/src/containing.rs#every_answer_says_whose_outlines_these_are` |
| Unit and scale | Distances are kilometres. Positions are degrees on WGS 84. | implemented | `crates/tn-geo/src/distance.rs#published_km` | `crates/tn-geo/src/distance.rs#a_published_distance_has_two_decimals` |

### `places and zones`

`find_geographic_features`. Files and map services of ten publishers, read whole and kept for a day or an hour, and a table of the coast inside the program. The layers are in [`features.toml`](../../crates/tn-geo-server/resources/features.toml), and how good their positions are in [the quality report](GEO-LAYER-QUALITY-2027-01-02.md).

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A feature has a position (`latitude`, `longitude`), `point_kind`, `drawn_as`, `layer` and `source_id`; `details` holds what else the publisher says, under the names of the layer table. An outline is never returned. One place in two layers comes twice. | implemented | `crates/tn-geo-server/src/features/mod.rs#FeatureRecord`, `crates/tn-geo-server/src/features/table.rs#Category` | `crates/tn-geo-server/tests/feature_layers.rs#one_place_in_two_layers_comes_twice` |
| Null and empty | `name`, `name_ar`, `date` and each detail are absent when the publisher gives none. A record without a usable position is left out and counted in `left_out`, and so is one without a name in a layer that is of no use without. No match is an empty list with a note. A layer that could not be read is in `layers_unavailable`. | implemented | `crates/tn-geo-server/src/features/read.rs#LeftOut` | `crates/tn-geo-server/src/features/read.rs#a_position_that_is_not_one_is_left_out_and_counted_by_its_reason`, `crates/tn-geo-server/tests/feature_layers.rs#a_layer_that_cannot_be_read_is_named_and_the_others_answer` |
| Decimal and thousands | A position is read as for `places and lines`. A detail that the table calls a number is read with the shared decimal reader; what is not a number stays the publisher's text. | implemented | `crates/tn-geo/src/reading.rs#read_pair`, `crates/tn-geo-server/src/features/read.rs#value` | `crates/tn-geo-server/src/features/read.rs#a_position_that_is_not_one_is_left_out_and_counted_by_its_reason` |
| Precision and rounding | A point is returned as published. `point_kind` is `representative` for the one place that stands for a line or an area, and for a point that the publisher gives to three records or more. `distance_km` is to the nearest place on the feature, rounded to 0.01 km. `off_governorate_km` is there only when a place lies more than 5 km outside the governorate its publisher names for it. | implemented | `crates/tn-geo/src/shared.rs#SharedPoints`, `crates/tn-geo/src/shape.rs#Shape` | `crates/tn-geo-server/src/features/read.rs#a_position_given_to_three_records_is_marked_and_one_given_to_two_is_not`, `crates/tn-geo-server/src/features/read.rs#a_position_far_from_the_governorate_its_publisher_names_is_marked_and_kept`, `crates/tn-geo/src/shape.rs#the_distance_to_an_area_is_to_its_border_and_zero_inside` |
| Dates and periods | `date` of an event is UTC. A day in a detail is written `YYYY-MM-DD` when it is one in any order; any other text stays as published. | implemented | `crates/tn-geo/src/day.rs#written`, `crates/tn-geo/src/day.rs#of_milliseconds` | `crates/tn-geo/src/day.rs#a_day_is_read_in_either_order_and_a_remark_keeps_it_from_being_one` |
| Unit and scale | Distances are kilometres, positions degrees on WGS 84. The unit of a detail is at the end of its name (`_m3`, `_ha`, `_km2`). Nothing is converted. | implemented | `crates/tn-geo-server/src/features/table.rs#Detail` | untested |

### `values of a grid`

`read_grid_values`. Files and two services of 15 publishers, one cell at a time. The layers are in [`grids.toml`](../../crates/tn-geo-server/resources/grids.toml), and [the report](GEO-GRID-CHECK-2027-01-02.md) compares each number with another reader.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A cell has one record in `values` for each number of the layer and each month or year: `measure`, `period`, `value`, and `class` where the number is a code. What each number is and its unit stand once, in `measures`. | implemented | `crates/tn-geo-server/src/grids/mod.rs#CellValue`, `crates/tn-geo-server/src/grids/mod.rs#MeasureRecord` | `crates/tn-geo-server/tests/grid_values.rs#an_answer_describes_its_own_layer_and_no_other` |
| Null and empty | A cell without a number has no `value`, and `absent` says why: `no_data`, `outside`, `no_file` or `not_read`. The publisher's mark for an empty cell is never returned as a number. | implemented | `crates/tn-geo-server/src/grids/mod.rs#Absent` | `crates/tn-geo-grid/tests/against_gdal.rs#a_place_outside_and_a_cell_without_a_value_are_never_a_number`, `crates/tn-geo-server/tests/grid_values.rs#a_month_without_a_file_is_said_to_have_none` |
| Decimal and thousands | Numbers are read from the binary file and have no separators. One service writes its numbers as text with a point. | implemented | `crates/tn-geo-server/src/grids/mod.rs#pointed` | `crates/tn-geo-server/tests/grid_values.rs#every_value_is_the_one_that_another_reader_has` |
| Precision and rounding | The number of the cell that the point is in, after the scale and offset the file states. Nothing is worked out between cells. A number with a fraction is given with seven digits, which is what most of the files can hold. A whole number stays whole. | implemented | `crates/tn-geo-grid/src/header.rs#look_up` | `crates/tn-geo-grid/tests/against_gdal.rs#every_cell_reads_as_gdal_reads_it` |
| Dates and periods | `period` is a month, `2025-03`, or a year, `2025`. `data` says in words what time a map without periods is about. `file_date` is the day the publisher's file last changed, which is not the day of the data. | implemented | `crates/tn-geo/src/period.rs#Period` | `crates/tn-geo/src/period.rs#only_a_year_or_a_month_is_read` |
| Unit and scale | `unit` is absent for a class. `1` is a plain number. Nothing is converted. | implemented | `crates/tn-geo-server/src/grids/table.rs#Measure` | `crates/tn-geo-server/src/grids/table.rs#the_table_reads_and_each_layer_is_whole` |

### `geographic evidence`

`find_geographic_sources` and `get_geographic_evidence`. Values that the two families above read, each with its source, its time and how sure it is. What can be asked is in [`indicators.toml`](../../crates/tn-geo/data/indicators.toml), and how a source is chosen in [the design](../05-architecture/geo-design.md).

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A finding holds one of four things: a number in `value` with its `unit`, a word in `class`, a number of records in `count`, or a place with its `name` and `details`. `dataset_id` names its source, `method` how the value came about and `spatial_support` the ground it stands for. | implemented | `crates/tn-geo-server/src/evidence/findings.rs#Finding` | `tests/conformance/tests/geo_answer_shape.rs#every_field_that_was_asked_for_is_in_the_recorded_schema` |
| Null and empty | A finding without a value has `no_value_reason` ([the five words](value-states.md#a-place-or-a-month-without-a-value)), and the same in words stands in `gaps`. Nothing is filled from another source. | implemented | `crates/tn-geo/src/normalise.rs#NoValue` | `crates/tn-geo-server/tests/evidence.rs#when_nobody_answers_the_source_is_named_and_no_value_is_made_up` |
| Decimal and thousands | As in the family the value was read by. | implemented | `crates/tn-geo-server/src/evidence/findings.rs#of` | `crates/tn-geo-server/tests/evidence.rs#two_independent_heights_are_compared_and_neither_is_changed` |
| Precision and rounding | Two values are never averaged or joined. `comparisons` holds their difference and the tolerance, and both values stay as they were read. | implemented | `crates/tn-geo/src/compare.rs#compare` | `crates/tn-geo/src/compare.rs#nothing_is_given_that_is_not_an_input_or_a_difference` |
| Dates and periods | `observation_date` is the month, the year or the day that the value is about, and `observation_period` its first and last day. Both are absent for a list as it is today. A month is compared with the same month only. | implemented | `crates/tn-geo/src/normalise.rs#days`, `crates/tn-geo/src/compare.rs#same_time` | `crates/tn-geo/src/normalise.rs#a_time_is_written_with_its_first_and_last_day`, `crates/tn-geo/src/compare.rs#a_year_meets_its_months_and_a_month_meets_only_itself` |
| Unit and scale | A number is brought to the unit of its indicator by a rule that is written down. `native_value` and `native_unit` then hold the publisher's own. One rule exists: a share from 0 to 1 becomes per cent. | implemented | `crates/tn-geo/src/normalise.rs#convert` | `crates/tn-geo/src/normalise.rs#a_number_is_converted_by_a_rule_that_is_written_down_or_not_at_all` |

### `catalogue records`

`list_portals`, `list_themes`, `list_organizations`, `search_tunisian_open_data`, `get_dataset_metadata`, `get_resource_schema` and the three `find_*_data` tools. CKAN package, resource and field records.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Strings, string lists and counts. A count this product makes (`resource_count`, `queryable_resource_count`, `rows` in a table listing) is an integer; `size_bytes` is the portal's. | implemented | `crates/tn-ckan-server/src/catalog.rs#summarise`, `crates/tn-ckan-server/src/catalog.rs#summarise_resource` | untested |
| Null and empty | A value the record does not hold is `null` (never an empty string stood in for it): period and cadence on a resource, `title_ar`, `notes_ar`, `license`. A column `label` or `notes` the portal does not supply is absent. | implemented | `crates/tn-ckan-server/src/catalog.rs#summarise` | `crates/tn-ckan-server/src/server.rs#a_resource_states_the_period_and_cadence_of_its_dataset_or_null`, `crates/tn-ckan-server/src/server.rs#schema_fields_carry_the_portals_label_and_notes_verbatim` |
| Decimal and thousands | Nothing is read as a number. | implemented | none | untested |
| Precision and rounding | `dataset_count` on `list_portals` is a measurement with its own date (`dataset_count_measured`), not a live figure. | implemented | `crates/tn-ckan-server/src/server.rs#list_portals` | untested |
| Dates and periods | `created`, `last_modified` and the `temporal_*` fields are the portal's text, as published; `last_modified` and `created` are the metadata record's dates, never a date of the data. `retrieved_at` is RFC 3339 in UTC. | implemented | `crates/tn-ckan-server/src/catalog.rs#summarise` | untested |
| Unit and scale | None. | implemented | none | untested |

### `ins catalogue`

`list_ins_cubes`, `describe_ins_cube`, `search_ins_indicators`. XML structure and dimension documents, parsed once and cached.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Cubes, dimensions and indicators are text ids and names; a dimension's kind is one of indicator, region, calendar or other; `measurable` is a flag. | implemented | `crates/tn-ins-client/src/catalogue.rs#parse_structure`, `crates/tn-ins-client/src/elements.rs#parse_dimension_elements` | `crates/tn-ins-client/src/elements.rs#indicators_carry_the_attribution_the_family_requires` |
| Null and empty | `description` and `unit` are `null` when the portal states none; an indicator with no stated source says so in its attribution line instead of being left unattributed. | implemented | `crates/tn-ins-client/src/elements.rs#describe` | `crates/tn-ins-client/src/elements.rs#indicators_carry_the_attribution_the_family_requires` |
| Dates and periods | The edit time the portal prints as `dd/mm/yyyy hh:mm:ss` is written in the attribution sentence as ISO 8601 with its label. `last_updated` on a dimension is the portal's text. | implemented | `crates/tn-ins-client/src/elements.rs#metadata_edit_time` | `crates/tn-ins-client/src/elements.rs#the_attribution_labels_the_edit_time_and_writes_it_as_iso_8601` |
| Unit and scale | `unit` is the portal's text. Names and descriptions are returned as published, including the markup and encoding faults the portal has (see the limitations page). | implemented | none | untested |

### `pdf text`

`read_pdf_resource` and `read_publication_text`. The text layer of a PDF, extracted when the file is first read.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | Pages of text, numbered; a page with no text layer is named, a PDF that is an image is refused. | implemented | `crates/tn-tabular/src/pdf.rs#extract_pages`, `crates/tn-tabular/src/pdf.rs#reads_as_text` | `crates/tn-ckan-server/src/rows.rs#textless_pages_in_the_window_are_named` |
| Numbers, dates and units | Nothing in the text is read as a number, a date or a unit; a table in a PDF comes back as the text the extractor found. | implemented | `crates/tn-tabular/src/pdf.rs#extract_pages` | untested |

### `documents`

`search` and `fetch` on each server. Hits and rendered documents for clients that can only call these two.

| Topic | Statement | Status | Code | Test |
|---|---|---|---|---|
| Type model | A hit is an opaque id, a title, a text snippet, a url and `terms`; a document is the same with the whole text. The text is the result of a read tool rendered as text under a fixed notice that it is portal data. | implemented | `crates/tn-mcp-common/src/id.rs#DocumentId` | untested |
| Numbers, dates and units | As the tool the document renders: nothing is added. | implemented | none | untested |

## Field dictionary

The result envelope is described in [the tool reference](../04-ops-reference/TOOL-REFERENCE.md#what-every-result-carries)
(`data`, `source`, `caveats`, `warnings`, `field_classes`); its fields are all interface-owned.
The records below are the ones whose values clients compare. A field's presence is read from
the tool's output schema and checked against it by `tests/conformance/tests/data_semantics.rs`
(`the_record_dictionaries_name_the_fields_and_presence_of_the_schemas`): *always* is a field in
the schema's `required` list that is not nullable, *always, `null` when empty* is one that is
required and nullable, and *omitted when empty* is not required. The meaning column is prose.

### Climate reading: `get_climate_observations`, `data.observations[]`

| Field | Type | Presence | Meaning |
|---|---|---|---|
| `measurement` | text | always | The station's name for what was measured, as the portal writes it. Stations do not share a vocabulary. |
| `observed_at` | text | always | The portal's date and time text, `YYYY-MM-DD HH:MM:SS`, with no time zone. |
| `raw_value` | text | always | The reading as the portal wrote it. |
| `unit` | text | always, `null` when empty | The portal's unit text; `null` when the row states none, which is not a claim that the reading has no unit. |
| `value` | number | always | The number read from `raw_value` by the shared grammar; declared `transformed` in `field_classes`. |

### Taxi line: `find_taxi_lines`, `data.lines[]`

| Field | Type | Presence | Meaning |
|---|---|---|---|
| `description` | text | always | The portal's free-text description of one collective-taxi line, verbatim; not split into origin, destination or number. |
| `from_consumed_header` | boolean | always | `true` for the one line per resource that the portal stored as the column name because its header row was consumed. |
| `ins_code` | string | omitted when empty | The institute's code of the governorate the resource title names, from the gazetteer (`docs/07-reference/gazetteer.md`); declared `merged`. |
| `iso_code` | string | omitted when empty | The ISO 3166-2:TN code of the same governorate; declared `merged`. |
| `match_kind` | string | omitted when empty | How a `governorate` filter matched the line: `code`, `name`, `alias` or `words`; absent without a filter. |
| `governorate` | text | always, `null` when empty | The governorate the resource's title names; `null` when the title names none. |
| `source_resource` | text | always | The title of the resource the line was read from. |

### INS series: `get_ins_observations`, `data.series[]`

| Field | Type | Presence | Meaning |
|---|---|---|---|
| `attribution` | text | always | The source line the portal states for the indicator; a series is never returned without one. |
| `coordinate_labels` | object | omitted when empty | Dimension id to the element's name, for the coordinates whose names were read. |
| `coordinates` | object | omitted when empty | The other dimensions: dimension id to element key. |
| `frequency` | `annual`, `quarterly`, `monthly` or an object | always | The period frequency from the portal's period prefix; an unseen prefix is kept as `{ "other": <text> }`. |
| `indicator` | text | always | The indicator's name. |
| `indicator_key` | text | always | The indicator's numeric key as text. |
| `points` | list | always | The values, oldest first when every point has a `period_start` (a year, month or quarter); otherwise in the portal's order. |
| `unit` | text | omitted when empty | The portal's unit text; scale words in it are not applied to the values. |
| `unit_currency` | text | omitted when empty | `TND` when the unit is `Dt` or `DT`, or `millime` or `millimes`; declared `transformed`. |
| `unit_is_subunit` | boolean | omitted when empty | `true` for `millime` and `millimes`; declared `transformed`. |
| `region_ins_code` | string | omitted when empty | The gazetteer's institute code, when the `RDS_DICT_REGIONS_NSO` coordinate is one of the 24 governorates; declared `merged`. |
| `region_iso_code` | string | omitted when empty | The ISO 3166-2:TN code of the same governorate; declared `merged`. |

### INS point: `get_ins_observations`, `data.series[].points[]`

| Field | Type | Presence | Meaning |
|---|---|---|---|
| `period` | text | always | The period label as the portal sent it (`2014`, `2.2014`); a quarter is written `yyyy-Qn` and declared `transformed`. |
| `period_end` | text | omitted when empty | The last day of the period as an ISO 8601 date, for the two documented label forms; declared `transformed`. |
| `period_start` | text | omitted when empty | The first day, likewise. |
| `raw_value` | text | omitted when empty | The value's text, only when it is not a number. |
| `value_state` | text | omitted when empty | Why there is no `value`: `empty` for a blank, `unknown` for a bare `n/a`, `N/A`, `null` or `-`; absent for a number and for other text. |
| `value` | number | always, `null` when empty | The number read from the portal's text; `null` when there is none or it is not a finite number. |

## What is done when a file is parsed, at call time, and never

| When | What | Why |
|---|---|---|
| When a file is parsed (once, then cached with the parsed file) | CSV separator and character-set guess, header-row guess, cell typing, column type inference, workbook dates to ISO 8601, cell and row truncation, PDF text extraction; the INS cube list and the indicator dimension. | The parse is the expensive step and its result does not depend on the question asked, so it is done once and every window and filter reads the same table. |
| At call time | Windowing (`offset`, `limit`, `from_page`), filtering and text matching (ignoring case and accents), sorting, the number reading of climate readings, INS series grouping and period dates, the Interior division join, `distance_km`, caveats and the cleaning of portal text. | These depend on the arguments, or must reflect what the portal holds now. |
| Never | Converting a unit or a currency, scaling a value by a word in its unit, rounding a source value, aggregating or computing a statistic, converting a time zone, choosing a locale to read an ambiguous number, filling or imputing a missing value, removing duplicate rows, translating or splitting free text, linking records across sources by anything but the name the Interior join keys on. | ADR-0002 item 7: a normalised value appears beside the raw one only for a source form listed on this page, and the other conversions are out of scope because each would assert something the source did not. |

## Not supported: per-client quotas, tenants and billing

Per-client quotas, tenants and billing are not supported. One deployment serves one operator
and one trust domain; it records no usage per caller, has no customers, plans or entitlements,
and bills nothing ([ADR-0008](../05-architecture/decisions/ADR-0008-tenancy-entitlements-and-metering.md)).
The limits that exist are technical and global (per-portal outbound rate limits, per-call row
and byte budgets and the remote edge's request limiter), not an allowance per client; fairness
between callers is for the operator's proxy ([`TRANSPORTS.md`](../01-program/TRANSPORTS.md)).
This is the present position, not a promise of a later one.

Review: the Data Steward's review of these representations is not recorded yet. The
contract was drafted from the forms in the recorded fixtures and the ADR-0002 and ADR-0003
decisions, and stays open for that review.
The Technical Lead's review of this page, and the Data Steward's review of the unit and scale
statements, are likewise not recorded. Each status above is the author's reading of the code
and the recorded fixtures.
