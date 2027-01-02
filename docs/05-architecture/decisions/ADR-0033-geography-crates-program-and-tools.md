# ADR-0033: One crate for geography, one program for its tools, and one small dependency

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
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

## Review this decision when

- the tool list of `tn-geo-mcp` passes 25,000 bytes;
- `geo` builds at the minimum Rust version with a clean advisory check, and a question needs more than it replaces here.

## Related work

- It follows the growth order of [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) and the
  rule of one program per family of [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md).
