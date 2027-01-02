# INS fixtures

![The two origins of a test file. Recorded files are what a portal really sent, so they show what it does. Files built by hand follow the portal's documentation and what was recorded beside them. They keep the parser honest about shapes that no recording holds, and they do not prove that the portal sends them. A recording replaces a built one when somebody can reach the portal.](../../docs/assets/diagrams/fixture-origins.svg)

These files are the responses of the institute's data portal (`dataportal.ins.tn`) that the
offline tests of `tn-ins-client` replay. `crates/tn-ins-client/tests/record_fixtures.rs` recorded
them from the live portal, unless the file name ends `_handbuilt`. In that case the file was
written by hand, because no such response had been observed, and the file says so in a comment
at its top. The shape comes from the portal's documentation, except for the quarterly file,
whose row below names its source.

| File | Origin |
|---|---|
| `get_structure.xml`, `dimension_*.xml` (not `_handbuilt`), `getdata_series`, `getdata_empty`, `getdata_incorrect_request`, `getdataborders_range`, `getdataborders_none` (each with its `.request.xml`) | recorded |
| `getdata_monthly_handbuilt`, `getdataborders_monthly_handbuilt`, `getdataborders_monthly_years_handbuilt` | hand-built (#263) |
| `getdata_quarterly_handbuilt` (with its `.request.xml`) | hand-built 2026-12-22 (#504): quarters written `QUARTERS:n.yyyy`. Reconnaissance-required: not verified by this project. The form is assumed from the two forms this project recorded, `YEARS:yyyy` and `MONTHS:m.yyyy`; the rows here are invented. The request file is what this code builds for `frequency: quarterly` (no `Period`); no answer with data to a `GetData` request without a `Period` is recorded (the one recorded answer is the `IncorrectRequest` of 2026-12-21, when every request was refused) |
| `getdata_stratified_handbuilt` | hand-built 2026-12-19 (#276): a response to a request that leaves one dimension (`RDS_DICT_SEX_NSO`) open |
| `dimension_regions_arabic_handbuilt` | hand-built 2026-12-19 (#276): Arabic, apostrophe and accented names |
| calculated nodes | recorded: the root and the macro-regions of `dimension_regions.xml` carry a non-empty `ISCALCULATED` formula |
| `dimension_regions.xml` | recorded. The day was not written down: the file was added on 2026-12-19, and the portal's own `LastUpdated` inside it is 2024-02-26 |

A hand-built fixture encodes what its author believed the portal returns. It keeps the parser
honest about shapes the recordings do not contain, and it does not prove the portal sends them.

Replace a hand-built fixture with a recording when a maintainer can reach the portal. The steps
are in `CONTRIBUTING.md`, "Recording fixtures (opt-in)". The recorder writes to a scratch
directory unless `TN_RECORD_OVERWRITE_FIXTURES=1` is set.

## The catalogue shipped with the program

`get_structure.xml` is also compiled into the program, from
`crates/tn-ins-client/recorded/get_structure.xml`. A test,
`crates/tn-ins-client/tests/recorded_catalogue.rs`, keeps the two files the same. The server
answers from that copy when the portal will not serve its catalogue
([ADR-0017](../../docs/05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)).

After a fresh recording of `get_structure.xml`:

1. Copy it over `crates/tn-ins-client/recorded/get_structure.xml`.
2. Set `RECORDED_ON` and `RECORDED_AT_UNIX` in `crates/tn-ins-client/src/recorded.rs`.
