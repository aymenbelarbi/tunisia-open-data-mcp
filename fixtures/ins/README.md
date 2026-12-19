# INS fixtures

Recorded from the live portal (`dataportal.ins.tn`) by `crates/tn-ins-client/tests/record_fixtures.rs`, unless the
file name ends `_handbuilt`, in which case it was written by hand from the portal's documented response shape
because no such response had been observed, and it says so in a comment at its top.

| File | Origin |
|---|---|
| `get_structure.xml`, `dimension_*.xml` (not `_handbuilt`), `getdata_series`, `getdata_empty`, `getdata_incorrect_request`, `getdataborders_range`, `getdataborders_none` (each with its `.request.xml`) | recorded |
| `getdata_monthly_handbuilt`, `getdataborders_monthly_handbuilt`, `getdataborders_monthly_years_handbuilt` | hand-built (#263) |
| `getdata_stratified_handbuilt` | hand-built 2026-12-19 (#276): a response to a request that leaves one dimension (`RDS_DICT_SEX_NSO`) open |
| `dimension_regions_arabic_handbuilt` | hand-built 2026-12-19 (#276): Arabic, apostrophe and accented names |
| calculated nodes | recorded: the root and the macro-regions of `dimension_regions.xml` carry a non-empty `ISCALCULATED` formula |

A hand-built fixture encodes what its author believed the portal returns. They keep the parser honest about shapes
the recordings do not contain; they do not prove the portal sends them. Replace one with a recording when a
maintainer can reach the portal (`CONTRIBUTING.md`, "Recording fixtures (opt-in)"; the recorder writes to a scratch directory unless `TN_RECORD_OVERWRITE_FIXTURES=1`).
