# INS fixtures

These files are the responses of the institute's data portal (`dataportal.ins.tn`) that the
offline tests of `tn-ins-client` replay. `crates/tn-ins-client/tests/record_fixtures.rs` recorded
them from the live portal, unless the file name ends `_handbuilt`. In that case the file was
written by hand from the portal's documented response shape, because no such response
had been observed, and the file says so in a comment at its top.

| File | Origin |
|---|---|
| `get_structure.xml`, `dimension_*.xml` (not `_handbuilt`), `getdata_series`, `getdata_empty`, `getdata_incorrect_request`, `getdataborders_range`, `getdataborders_none` (each with its `.request.xml`) | recorded |
| `getdata_monthly_handbuilt`, `getdataborders_monthly_handbuilt`, `getdataborders_monthly_years_handbuilt` | hand-built (#263) |
| `getdata_stratified_handbuilt` | hand-built 2026-12-19 (#276): a response to a request that leaves one dimension (`RDS_DICT_SEX_NSO`) open |
| `dimension_regions_arabic_handbuilt` | hand-built 2026-12-19 (#276): Arabic, apostrophe and accented names |
| calculated nodes | recorded: the root and the macro-regions of `dimension_regions.xml` carry a non-empty `ISCALCULATED` formula |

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
