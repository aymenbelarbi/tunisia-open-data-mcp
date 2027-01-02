# ADR-0034: Distance on the ellipsoid, one extent of Tunisia, and what is said near a border

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | Q073 of the audit of 2026-12-12, for geography |
| Decision issue | [#671](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/671) |

![A point between two delegations. A point well inside one has one answer. A point within one kilometre of the border has both delegations, each with the distance to the border. A point on the border has both as on the border. A point at sea has none, and the nearest one is named as the nearest.](../../assets/diagrams/adr-0034-near-a-border.svg)

## Context and problem

The distance of the place tools was measured on a sphere. It was up to 0.3 % off: 2,005 m from the north of the country
to the south, 820 m from west to east, some 50 m at 25 km. The code's comment said a few metres. The extent of Tunisia was
written four times with four sets of numbers. No rule existed for a point near a border.

## Decision drivers

- A figure that says two decimals of a kilometre should be right to two decimals.
- Published outlines are drawn for maps. Two good sets disagree on the governorate of 5.8 % of the points within a
  kilometre of a border.
- A caller who exchanges latitude and longitude should be told, and not be given an empty list.

## Options considered

| Option | Taken |
|---|---|
| A. Keep the sphere and correct the comment | no |
| B. The geodesic on WGS 84, from a library whose results are published | **yes** |
| C. One delegation for every point, whatever the distance to the border | no |
| D. Every unit that holds the point or lies within a stated distance of it | **yes** |

## Decision

1. **Distance** is the length of the shortest path on the WGS 84 ellipsoid, rounded to 0.01 km. The method is good to
   15 nanometres, so the coordinates decide how good the figure is.
2. **Order** is by the rounded distance, then by a key of the record that does not change between calls.
3. **The extent** is latitude 29 to 38.5 and longitude 6 to 13.7. It holds the land, the islands and the offshore
   petroleum blocks, which reach 13.64 east and 38.40 north. It is a check against mistakes and not a border: it holds
   parts of Algeria, Libya and Italy.
4. **A published row outside the extent** is left out and counted in a caveat.
5. **A caller's point outside it:** the three place tools answer with an empty list and a caveat. The new tools refuse it.
   Both name an exchanged pair, and neither exchanges it.
6. **A radius** is at most 1,000 km. A larger one is brought down and a caveat says so.
7. **Near a border:** every unit that holds the point, lies on it, or lies within 1,000 m of it is listed, each with its
   relation (`inside`, `on_border`, `beside`) and its distance to the border. None is put forward.
8. **A point in no unit** and near none gets the nearest one, named as the nearest and not as its unit.

How each change to a published tool is classed by
[`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md#semantic-versioning-with-tools-as-api):

| Change | Class |
|---|---|
| `distance_km` changes by up to 0.3 % | minor: a correction of values, the field stays |
| A caveat on a point outside Tunisia | minor: an existing kind of caveat |
| A radius above 1,000 km is brought down | minor: the call is still answered. A `maximum` in the schema would be major, because the server then refuses the value, and waits for a major version |

## Consequences and trade-offs

- An assistant that wants one name for a point near a border has to ask, or to say both.
- Two readers of the same place can get different units from two publishers' outlines. The edition and the publisher are in
  the answer.

## Review this decision when

- outlines with a stated accuracy are published by a Tunisian body;
- an offshore block or an island is published outside the extent.

## Related work

- [`value-conventions.md`](../../07-reference/value-conventions.md) states the method and the rounding once.
- [#712](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/712),
  [#713](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/713),
  [#715](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/715) and
  [#716](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/716) apply it to the place tools.
