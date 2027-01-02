# ADR-0036: A geographic answer may compare two values, and never blends them

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q065 and Q067 of the audit of 2026-12-12, for geography |
| Decision issue | [#677](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/677) |

![Flowchart. Two values from two publishers are compared only when they describe the same quantity, in the same unit after conversion, for the same period, and for places of similar size. If one test fails, the answer says they cannot be compared and names the test. If all pass, the answer says whether the difference is within the tolerance. Both values are always shown, and neither is changed.](../../assets/diagrams/adr-0036-two-values.svg)

## Context and problem

Three accepted records say that the servers compute nothing. [ADR-0005](ADR-0005-query-and-analytical-execution-model.md)
rules out a planner and a query engine. [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md) rules out totals and
comparisons between publishers of files. [ADR-0027](ADR-0027-international-sources-link-or-read.md), decision 3, says that
no difference between two sources is computed.

A question such as "how high is this place, and how sure is that?" has several open answers: two or three elevation grids
made from different satellites. An assistant that gets the numbers alone has to know their units, dates and cell sizes to
say whether they agree. It often does not, and then it averages them.

## Decision drivers

- The owner's rule: "Select the best evidence for the question, combine sources only when they add value, and make every
  conclusion traceable to its original data."
- A computed value must show what it was computed from.
- The cost of one call has to be known before its first request.

## Options considered

| Option | Taken |
|---|---|
| A. Keep "nothing is computed": values side by side, with no word on whether they agree | no |
| B. Blend: an average, or a value filled in from a second source. It gives one number that no publisher published | no |
| C. Four small computations, each with its inputs in the answer | **yes** |

## Decision

1. **A geographic answer may compute four things and nothing else.**

   | Computation | Where its inputs are in the answer |
   |---|---|
   | Conversion of a unit or a coordinate | the publisher's own value and unit, beside the converted one |
   | The difference between two values that pass decision 3 | both values, each with its source |
   | Whether that difference is within a tolerance | the tolerance and where it comes from |
   | A count of features | the filter that selected them |

2. **Five things are refused:** an average or any other blend of sources; filling a missing value from another source; a
   fitted trend; resampling a grid; a value that stands for a whole area, such as a mean over a delegation. Every value is
   a value at a point or of a feature. Issue
   [#758](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/758) asked for a summary over an area and is closed
   by this.
3. **Two values are comparable when four tests pass:** the same quantity; the same unit after conversion; periods that
   overlap by the rule of that quantity; and places of similar size, which means cells within a factor of ten, or features
   with the same codes. Otherwise the answer says `not_comparable` and names the test that failed.
4. **The word is `agree` or `differ`.** It is `agree` when the absolute difference is at most the tolerance: the larger of
   the uncertainties the publishers state and the default of that quantity. A difference is never a reason to change which
   source comes first or to drop one.
5. **A fixed choice of source is not a query planner.** The program picks sources with a pure function over a table in
   the code. It runs no query language, learns nothing and keeps no index, which is what ADR-0005 rules out. The answer
   lists the sources it did not use, with the reason.
6. **Ceilings.** One call sends at most 24 requests to publishers and reads at most 16 points of a grid. Both are in
   [`request-ceilings.txt`](../../../tests/conformance/golden/request-ceilings.txt) for each tool, and the cost is worked
   out before the first request. A call over the ceiling is not started.
7. **Every computed value is marked** as ADR-0005 asks: it has its own field, and the field's description says that the
   server computed it.

This record amends, for geographic answers only, decision 3 of ADR-0005, decision 5 of ADR-0025 and decision 3 of
ADR-0027. Figures of trade, budgets and statistics stay side by side with no difference computed.

## Consequences and trade-offs

- An answer about one quantity can carry two values and the word `differ`. That is more honest and harder to quote.
- "Average rainfall of the governorate" gets no single number here. The answer names a publisher that computes one where
  there is one.
- The default tolerances are this project's own choice. Each is written beside its quantity with its reason.

## Review this decision when

- a publisher offers values over administrative areas that can be relayed as published;
- recorded runs show that assistants misread `differ`;
- the measured cost of a grid read changes by a factor of two.

## Related work

- [#757](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/757) measures the cost of grid reads.
- [#771](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/771) and
  [#774](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/774) build the comparison and the tool.
