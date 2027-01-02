# ADR-0032: Reference geography is recorded, compiled in and refreshed by a release

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Amended | 2027-01-02: a small grid of a finished study is recorded too ([decision 6](#decision)), and a publisher's own summary of a file too large to read ([decision 7](#decision)) |
| Decision owner | Technical Lead |
| Questions | Q023 and Q026 of the audit of 2026-12-12, for geography |
| Decision issue | [#669](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/669) |

![A maintainer downloads the publisher's file and runs the recording program, which checks it and writes a small table with a header. The table is committed, reviewed and compiled into the program. At run time the program reads the table and no network. Layers of places and grids are different: they are asked for at the publisher when a question comes.](../../assets/diagrams/adr-0032-recorded.svg)

## Context and problem

Finding the delegation of a point needs 279 outlines. They come as a 6 MB file from a service that can be down.
[ADR-0010](ADR-0010-caching-persistence-and-history.md) keeps no copy of any source;
[ADR-0017](ADR-0017-recorded-ins-catalogue.md) made one exception, for a catalogue that could not be read at all.

## Decision drivers

- Codes, names and outlines of units change by decree, some times in ten years.
- A point should get its delegation without a request, offline and in less than a millisecond.
- A number that moves, such as rain or population by year, must not be recorded: it would be out of date without a sign.

## Options considered

| Option | Taken |
|---|---|
| A. Ask the publisher each time. Slow, and no answer when it is down | no |
| B. Record the reference tables, compile them in, refresh by release | **yes** |
| C. A database or a spatial index beside the program. A second thing to install, and a full look is fast enough | no |

## Decision

| Class of data | Where it lives | Refreshed |
|---|---|---|
| Codes and names of units, outlines of units | a table in `crates/tn-geo/data/`, compiled in | by a release |
| The list of sources and indicators | the same | by a release |
| Places on a portal (stops, museums, schools) | on the portal, read for the question | each call, with the caches of today |
| Grids (height, rain, land cover) | at the publisher; only the blocks a point needs are read | each call |
| A grid of a finished study, under 100 KB in all | the publisher's own files in `crates/tn-geo-server/recorded/`, compiled in | by a release |
| A publisher's own summary of a file that is too large to read for a question | a table in `crates/tn-geo-server/recorded/`, compiled in | by a release |
| A community's extract of a whole country | nowhere | |

1. **A recorded table has a header** with the source's address, edition, retrieval date, licence statement, reference
   system, what was done to it, the checksum of the file it came from, and the version of the recording program.
2. **A maintainer records it** with a program under `crates/tn-geo/examples/`, which refuses a file that is not what it
   expects. No program downloads reference data at run time.
3. **The last good table stays** until a new one passes its tests. An answer states the edition and the retrieval date, and
   never calls recorded data live.
4. **Parsers of publishers' files are development dependencies** of `tn-geo`. No shipped program links them.
5. **No index.** A look at every unit is faster than a millisecond up to the size in
   [`PERFORMANCE.md`](../../04-ops-reference/PERFORMANCE.md#places-near-a-point-and-the-delegation-of-a-point). Above it
   this point is open again.

6. **A small grid of a finished study is carried as its publisher posted it** (added 2027-01-02). Three conditions: all its
   files together are under 100 KB, the study has an end, and its licence allows the copy. The first is the vulnerability
   map of the aquifer of Ras Jebel: six files, 64 KB, under a Creative Commons licence. The site it is on forbids
   programs except where a licence allows the use, and asks for ten seconds between two requests, so asking it six times
   for each question is neither welcome nor quick. The files are not converted, and their checksums are in a test.

7. **A publisher's own summary is recorded when its file cannot be read for a question** (added 2027-01-02,
   [#776](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/776)). Three conditions: the publisher made the summary and no
   number of it is changed; the numbers describe a closed period, so they do not go out of date without a sign; and the licence
   allows the copy. The first is the rate at which the coast moved from 2000 to 2025, one place for each kilometre: 3,782 rows,
   165 KB, out of a file of 2.3 GB. Reading one gulf out of that file by parts cost 209 to 552 requests
   ([GEO-RECON](../../07-reference/GEO-RECON-2027-01.md)). It is made by `scripts/record-shoreline.py` and not by a program of
   the crate: the file is a database of SQLite, which Python reads without a further package and Rust does not.

The tables have to fit the budgets for size, start-up and memory in
`tests/conformance/perf/release-budgets.json`, like all code.

## Consequences and trade-offs

- A new decree reaches users with the next release, not the same day.
- Every program that links the crate carries the tables. The outlines are 0.4 MB.
- A new version of the coast reaches users with the next release. Its publisher makes about one a year.

## Review this decision when

- a layer wanted as reference data is larger than 5 MB in its recorded form;
- a full look takes more than a millisecond.

## Related work

- It amends decisions 1 and 8 of [ADR-0010](ADR-0010-caching-persistence-and-history.md) for reference geography alone.
- [`geo-data.md`](../../06-runbooks/geo-data.md) is the procedure,
  [`state-and-cache-policy.md`](../state-and-cache-policy.md) the policy of state.
