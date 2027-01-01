# ADR-0017: A recorded catalogue answers when INS will not

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-21 |
| Decided | 2026-12-21. The repository owner asked that day for the statistics server to work again. The AI agent working on this repository, as Technical Lead, decided how, on the owner's standing instruction to decide such questions; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12. Reopens one point [ADR-0010](ADR-0010-caching-persistence-and-history.md) left to be reconsidered |
| Decision issue | [#502](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/502) |

![A catalogue read in the last 24 hours is used from the cache. Otherwise the institute's portal is asked and given 20 seconds. If it answers, the new catalogue is used. If it refuses, a catalogue read less than 36 hours ago is used. With none, the recording of 2 August 2026 inside the program is used, and the answer gives its date. Figures are never recorded.](../../assets/diagrams/adr-0017-recorded-catalogue.svg)

## Context and problem

`dataportal.ins.tn` served its API to GitHub's runners on 2026-12-07 and refused the
development network on 2026-12-11. On 2026-12-21 it refused its catalogue request from both.
From the development network it answered `IncorrectRequest` to everything tried that day: the
four operations, this project's request shapes, variations of them, a body
that is not XML, and no body at all. Its own web pages answered 403 and 404 where they
answered 200 in August. No network in Tunisia was tried. The probes are in
[`REVERIFY-2026-12-21.md`](../../07-reference/REVERIFY-2026-12-21.md#11-ins-asked-again-with-varied-requests).

Every tool of the statistics server reads the catalogue first. The catalogue cache keeps a
value 24 hours and serves it for 12 more when a refresh fails. Ten days after the first
refusal no cached copy is left, so all six tools answered `upstream_rejected`, including the
ones that only list and describe what INS publishes.

[ADR-0010](ADR-0010-caching-persistence-and-history.md) decided that nothing is stored
long-term, and named this case as the one to reconsider: a source that stays unreachable past
its grace period while people still need its data.

## Decision drivers

- A person who asks what INS publishes should get an answer during an outage of the portal.
- An answer must never pass for fresher than it is.
- Nothing is written to disk that was not written before, and no new setting is needed.
- The day the portal answers again, its own catalogue is used again without anyone acting.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Ship the recorded catalogue inside the program | The catalogue this project recorded from the portal on 2026-08-02 is compiled into the program. It is used only when the portal refuses or does not answer and no cached catalogue is left. Works on a fresh installation, writes nothing, and needs no setting. The catalogue is as old as the recording, and says so | **yes** |
| B. Keep the last catalogue on disk with no expiry | An installation that ran before the outage keeps answering. A fresh one does not, and the program would write to disk by default, which [ADR-0010](ADR-0010-caching-persistence-and-history.md) and the privacy page say it does not | no |
| C. Change nothing | Every tool fails until INS repairs the portal. The failure is honest and useless | no |

## Decision

Option A.

1. **What ships.** One file: the portal's `GetStructure` answer as
   `crates/tn-ins-client/tests/record_fixtures.rs` recorded it on 2026-08-02. It holds 78 cubes
   with their dimensions and declared periods, and no observation. It is
   `fixtures/ins/get_structure.xml` byte for byte, and a test keeps the two the same.
2. **When it is used.** With no catalogue in the cache, the portal is asked for one and
   given 20 seconds: the wait the cache gives any refresh that has a value to fall back on,
   which the recording is. The wait runs a quarter of a second past the cache's own, so a
   cached catalogue past its age is always served in preference to the recording. The
   recording is used when that request ends as
   `upstream_rejected` or `portal_unavailable`. An HTTP 404 on one of the four operations
   counts as a refusal: their addresses are fixed, so a 404 says the service is gone from
   there, not that the caller named something missing. The failure is remembered for 60
   seconds, and the recording answers at once in that time. A refusal this family makes
   itself (plaintext switched off, a host off the allowlist, a spent budget) is not the
   portal's state, and stays a failure.
3. **What an answer says.** `list_ins_cubes`, `describe_ins_cube` and `fetch` carry the date
   the recording was made as `retrieved_at`, the `stale` caveat with its age, and a
   `partial_coverage` caveat that names the recording and its date. `search` dates each hit
   the same way and says it in its `source_status` and `caveats` keys. `describe_ins_cube`
   reports the cube as not readable. A refusal decided from the recording, such as an
   unknown cube or dimension, says that the recording is what it was checked against. The
   recording's declared period turns no window of years away: the portal is asked.
4. **What does not ship.** Element lists and observations. `search_ins_indicators` needs
   an element list and `get_ins_observations` needs `GetData`, so both need the portal and
   fail when it refuses. An element list read in the last 36 hours is still cached and can
   answer a search. A failure says that INS is not serving its catalogue either, so that a
   caller does not read `IncorrectRequest` as a verdict on its arguments. When the portal
   stayed silent for its catalogue, these requests get the same 20 seconds.
5. **Keeping it current.** A maintainer who can reach the portal runs the recorder
   (`CONTRIBUTING.md`, "Recording fixtures"), copies the new fixture over
   `crates/tn-ins-client/recorded/get_structure.xml`, and sets the two date constants in
   `crates/tn-ins-client/src/recorded.rs`. The test fails until the copy is made.

The cache policy does not change: 24 hours, then 12 hours of grace. The recording is not a
cache entry and is never written to one.

## Consequences and trade-offs

- A fresh installation lists and describes 78 cubes during the outage. Checked against the
  live portal on 2026-12-21 at 23:26 UTC, and again at 23:56 UTC after the review changes.
- A cube INS added after 2026-08-02 is missing from such an answer, and one it changed is out
  of date. The caveat says so. Nobody could count how many: the portal has not served a
  catalogue to compare with since.
- During an outage the portal is asked for its catalogue at most once a minute. That
  request is how the program learns the portal is back.
- A portal that accepts a connection and never replies costs the first call 20 seconds, and
  the calls of the next minute nothing. Without the bound each call waited 270 seconds.
- The program grows by the size of the file, 67 KB.
- Indicator search and observations stay unavailable during an outage. Shipping the element
  lists was left out: the largest is 2.3 MB, and no complete recording made by this project
  exists.

## Review this decision when

Reconsider if:

- the portal answers again and its catalogue differs from the recording, in which case record
  it again;
- INS replaces the portal with another service, in which case the recording describes
  something that no longer exists and must go;
- people need indicator search during an outage, in which case decide whether a recorded
  element list is worth its size.

## Related work

- [ADR-0010](ADR-0010-caching-persistence-and-history.md): the cache policy this leaves as it is.
- [`MCP-03-ins-dataportal-3.md`](../../02-server-specs/MCP-03-ins-dataportal-3.md): the statistics server's specification.
- [`OWNER-ACTIONS.md`](../../01-program/OWNER-ACTIONS.md), OA-45: asking INS, or a network in Tunisia, what the portal now expects.
