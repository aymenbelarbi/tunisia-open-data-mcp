# ADR-0030: Which geographic questions are answered, and what happens to a caller's position

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q065 of the audit of 2026-12-12, for geography |
| Decision issue | [#667](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/667), [#672](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/672) |

![A place name or code finds its administrative unit. A point finds the units that hold it, the places near it and the values of a grid at it. A street address, a route, the owner of a parcel and a shape drawn by the caller are refused.](../../assets/diagrams/adr-0030-questions.svg)

## Context and problem

Tunisian public data names places in many ways: a governorate in French, a delegation by its code, a bus stop by its
latitude. An assistant could measure from a point and could not say in which delegation the point is, or what the land
is like there. [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) admits one geographic operation, the
radius search of the place tools.

## Decision drivers

- Most official figures are published by governorate or delegation, so a place has to be tied to one.
- A wrong place is worse than none: an address found in the wrong town looks as sure as a right one.
- Open data on Tunisian addresses does not exist. Of the 12.7 million objects in the OpenStreetMap extract of
  2026-12-05, 6,430 have a house number.
- A position a caller sends can be where the caller stands.

## Options considered

| Option | Taken |
|---|---|
| A. Radius search only, as today. No figure can be tied to a place | no |
| B. Radius search, the hierarchy of administrative units, the units that hold a point, and values read at a point | **yes** |
| C. Option B with addresses, routes and maps. Needs data nobody publishes, or a paid service | no |

## Decision

| Question | Answer | Reopened when |
|---|---|---|
| Distance from a point, places within a radius | admitted | |
| The unit of a name or code, its parents and children | admitted | |
| The units that hold a point | admitted, from an admitted boundary set ([ADR-0038](ADR-0038-boundaries-of-delegations.md)) | |
| The value of a published grid at a point | admitted ([ADR-0036](ADR-0036-what-a-geographic-answer-computes.md)) | |
| Features of several layers in one answer | admitted as separate records, each with its source; never merged | |
| The point of an address, or the address of a point | refused | a public body publishes an address register under open terms |
| A route, a travel time | deferred | a public body publishes a road network for routing |
| Cadastral parcels and owners | refused | the law and the land registry allow it in writing |
| A value summed or averaged over an area | deferred | a question from a user that a value at points cannot answer |
| A map or a picture | refused: the assistant draws | |
| A shape drawn by the caller | refused: it has no size limit that is safe and no question that needed it | a user's question needs one |
| Places outside Tunisia | refused | never, by the definition of the product |
| A hosted service that finds addresses | refused as a requirement | never, by the same rule |

**The caller's position** has three rules, in every tool that takes one:

1. It is in no log line. A refusal quotes it to the caller, and the log line of that refusal has `…` in its place.
2. It is in no cache key.
3. It goes to a publisher only where the question cannot be answered without it, as with a service that lists features
   in a box. Then the tool's description says so, and the plan that `find_geographic_sources` returns marks the step.

`TN_LOG_UNTRUSTED=1` lifts rule 1 for the lines of the protocol library, which then hold whole requests. An operator sets
it for a diagnosis and decides where those lines go.

Whether a position is personal data is a question for a lawyer, in the register of owner actions. The rules do not wait
for the answer.

## Consequences and trade-offs

- "The nearest bus stop to 12 rue de Marseille" has no answer until someone gives the coordinates.
- An answer that lists features of two publishers can show the same place twice.
- `a_coordinate_reaches_no_line_of_the_log` in the conformance suite sends a distinctive point to every tool that takes
  one, and fails when a line holds it.

## Review this decision when

- one of the conditions in the last column of the table is met.

## Related work

- It amends decision 1 of [ADR-0005](ADR-0005-query-and-analytical-execution-model.md), which admitted the radius search
  alone, and decision 9 of [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md) for the one tool that reads
  several geographic layers.
- [#747](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/747) and
  [#749](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/749) build the tools,
  [#718](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/718) the log rule.
