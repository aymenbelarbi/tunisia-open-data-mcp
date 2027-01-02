# ADR-0033: One crate for geography, one program for its tools, and one small dependency

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Amended | 2027-01-02: the tool list passed the 25,000 bytes at which this record asked for a review, and the program stays one ([the review](#review-of-2027-01-02)) |
| Decision owner | Technical Lead |
| Questions | Q009 and Q010 of the audit of 2026-12-12, for geography |
| Decision issue | [#670](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/670), [#676](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/676) |

![Component view. The program tn-geo-mcp uses tn-geo-server, which holds the tools. That crate uses tn-geo for points, units, the list of sources and the plan, tn-geo-grid for reading a value out of a grid file, and tn-http for every request. The place tools of tn-ckan-server and the divisions of tn-html-crawl use tn-geo as well.](../../assets/diagrams/adr-0033-components.svg)

## Context and problem

Two crates had each written a reader of coordinates, and the extent of Tunisia stood in four places with four sets of
numbers. New tools need a home too: no program has more than 400 bytes left in the budget of its tool list, and a
tool costs between 3,500 and 5,500.

## Decision drivers

- The assistant reads the tool list of every program in each session.
- Code that decodes a file from the network must not sit in the crate that answers from memory.
- Each dependency is code that someone else can change.

## Options considered

| Option | Cost measured | Taken |
|---|---|---|
| A. A shared crate and no new tool | none, and no question about places is answered | no |
| B. The tools in a program that exists | every program is at its limit, and a higher one is paid by each of its users in every session | no |
| C. A program with everything inside | the two copies of today stay | no |
| D. A shared crate, used by the tools of today, and a program of its own for the new ones | 144 files for the last new program | **yes** |

## Decision

1. **`tn-geo`** has points, distance, extent, units, outlines, the list of sources, the plan and the comparison. It has no
   network, no clock, no disk and no protocol type.
2. **`tn-geo-grid`** reads values out of a grid file from bytes it is given. It makes no request.
3. **`tn-geo-server`** holds the tools and the adapters of publishers. Requests go through `tn-http`.
4. **`tn-geo-mcp`** is the program: a thin `main.rs`, its own budget, its own list of hosts.
5. **The tools, with verbs in use:** `find_administrative_areas`, `find_containing_areas`,
   `list_geographic_layers`, `find_geographic_features`, `read_grid_values`, `find_geographic_sources` and
   `get_geographic_evidence`. No tool is added per subject or per publisher: a new source is a row. The program also has
   the pair `search` and `fetch`, as every program of this project that answers from its own records does: an assistant that
   knows only that pair finds a unit by name and reads it.
6. **The three place tools stay where they are,** with their names.
7. **Two checks of the suite change.** A `find_*` tool has to point to the general search only where its program has that
   search; elsewhere its description says what it is not for. `openWorldHint` is recorded per tool: true when it reads a
   publisher, false when it answers from recorded data alone, true when it does both.
8. **One dependency is added to the programs: `geographiclib-rs` 0.2.7** (MIT), for the distance on the ellipsoid, with
   `accurate`, `ieee754` and `libm` behind it (MIT, or MIT or Apache-2.0).

What was resolved on 2026-12-25 with the toolchain and the rules of this repository:

| Set | Packages | Result |
|---|---|---|
| `geo` 0.33.1 with `rstar` 0.12.2 | 46 | refused: nine advisories on `heapless` 0.8.0 (RUSTSEC-2026-0574 to 0582) |
| `geo` 0.34.0 with `rstar` 0.14.0 | 47 | needs Rust 1.90; the minimum here is 1.89 |
| `geographiclib-rs` 0.2.7 | 4 new ones | passes |

The test whether a point is in an area is written here, in whole millionths of a degree, so that it is exact and needs no
library for rounding.

## Consequences and trade-offs

- A user who wants geography installs one more program.
- The distance is checked against values that GeographicLib's authors published and against its Python version.

### Review of 2027-01-02

`find_geographic_features` took the tool list from 21,333 to some 31,000 bytes
([#749](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/749)). The steps of
[ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) were taken in their order:

| Step | Result |
|---|---|
| Trim what is there | the 19 categories are listed once, in the input, and no longer in two outputs: 600 bytes |
| A program of its own | no. A question about a place takes two of these tools in turn, a name or a point first and what is there second. Two programs would each carry the list of sources and the envelope, which are half of every tool |
| Raise the budget | yes, tool by tool, each with its line in [`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md) |

`read_grid_values` ([#755](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/755)) took it to some 36,600 bytes
the same day. Its 19 layers are listed once, in the input. The two tools still to come were expected to take it to some
50,000 bytes.

They took it to 59,394 the same day ([#773](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/773) and [#774](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/774)), which is
606 bytes under the limit below. The list of 59 indicators stands in both, because a client checks an argument against the
schema of its own tool, and each answer names every field of the owner's schema. What could be trimmed was: descriptions in the
output schemas, a second list of themes, and fields that repeat another. The day of a check without an answer, 42 bytes for
[#761](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/761), left 564. The next tool or argument meets the limit, so it starts with
a review of this record and not with a raised budget.

## Review this decision when

- the tool list of `tn-geo-mcp` passes 60,000 bytes;
- `geo` builds at the minimum Rust version with a clean advisory check, and a question needs more than it replaces here.

## Related work

- [`geo-design.md`](../geo-design.md) has the design of the program: who does what, how a source is chosen and what an
  answer holds.
- It follows the growth order of [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) and the
  rule of one program per family of [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md).
