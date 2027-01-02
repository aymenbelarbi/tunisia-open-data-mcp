# ADR-0036: A geographic answer may compare two values, and never blends them

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Amended | 2027-01-02, decision 6: what a request and a read are, and how many months one call reads ([why](#amendment-of-2027-01-02)). The same day, decisions 3 and 4: a fifth test, and a month only with itself ([why](#second-amendment-of-2027-01-02)) |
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
3. **Two values are comparable when five tests pass:** the same quantity; the same unit after conversion; the same period by
   the rule of that quantity; places of similar size, which means cells within a factor of ten, or features
   with the same codes; and a tolerance that someone has stated (added 2027-01-02). Otherwise the answer says `not_comparable` and names the test that failed.
4. **The word is `agree` or `differ`.** It is `agree` when the absolute difference is at most the tolerance: the larger of
   the uncertainties the publishers state and the default of that quantity. A difference is never a reason to change which
   source comes first or to drop one.
5. **A fixed choice of source is not a query planner.** The program picks sources with a pure function over a table in
   the code. It runs no query language, learns nothing and keeps no index, which is what ADR-0005 rules out. The answer
   lists the sources it did not use, with the reason.
6. **Ceilings.** A *read* is one layer of places, or one cell of one file. A tool that brings several sources together
   makes at most 24 reads in a call, of which at most 16 are cells. `read_grid_values` reads one layer at one point, for at
   most 12 months or years, and sends at most 120 requests. The most requests of each tool are in
   [`request-ceilings.txt`](../../../tests/conformance/golden/request-ceilings.txt). The cost is worked out before the first
   request. A list of months that is too long is cut, and the answer says where to go on. Any other call over the ceiling is
   not started.
7. **Every computed value is marked** as ADR-0005 asks: it has its own field, and the field's description says that the
   server computed it.

This record amends, for geographic answers only, decision 3 of ADR-0005, decision 5 of ADR-0025 and decision 3 of
ADR-0027. Figures of trade, budgets and statistics stay side by side with no difference computed.

## Consequences and trade-offs

- An answer about one quantity can carry two values and the word `differ`. That is more honest and harder to quote.
- "Average rainfall of the governorate" gets no single number here. The answer names a publisher that computes one where
  there is one.
- The one tolerance is this project's own choice, and its reason is written beside it. Most answers with two sources say
  `not_comparable`, which leaves the judgement to the reader.

### Amendment of 2027-01-02

Decision 6 said "at most 24 requests". It was written before a grid had been read.
[#757](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/757) then measured what one value costs: a file of a
publisher is read in parts, its header first, then its index, then the block with the cell, so one value takes one to six
requests. Under the old words a year of months would be refused although it is a small question.

| Series of 12 at one place | Requests | Megabytes | Seconds |
|---|---:|---:|---:|
| rain, by month | 12 to 36 | 0.2 to 0.8 | 2 to 6 |
| water used by plants, by month | 36 to 60 | 3 | 9 to 14 |
| open water, by year | 48 | 1.5 to 2.9 | 14 to 15 |
| greenness, by month, three numbers | 72 | 51 to 52 | 29 to 30 |

Twelve was taken because it is a year of months, and because the slowest of these series then stays under a minute: an
assistant waits four minutes at most for a tool. 60 months of greenness took 154 seconds and 256 MB. 120 requests is what
twelve years of the layer with the most parts can need. All figures are in
[the report](../../07-reference/GEO-GRID-CHECK-2027-01-02.md#6-what-a-series-costs).

### Second amendment of 2027-01-02

Building the comparison ([#771](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/771)) showed two gaps.

**A tolerance has to exist.** Decision 4 falls back on "the default of that quantity". For 58 of the 59 indicators neither a
publisher nor a study states how far apart two good values may be. A default made up here would turn into the word `agree` or
`differ` in an answer, and nobody could trace it. So a pair without a stated tolerance is `not_comparable`, both values are
shown, and the answer names this as the reason. Only the height of the ground has a tolerance: 10 metres, with its reason in
[`indicators.toml`](../../../crates/tn-geo/data/indicators.toml).

**A month is compared with the same month only.** "Periods that overlap" would have let a month of rain stand against the rain
of its year. The rule is now a property of each indicator: the same month, the same year, or any time for what does not change,
such as height.

## Review this decision when

- a publisher or a study states a tolerance for another indicator;
- a publisher offers values over administrative areas that can be relayed as published;
- recorded runs show that assistants misread `differ`;
- the measured cost of a grid read changes by a factor of two.

## Related work

- [#771](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/771) and
  [#774](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/774) build the comparison and the tool.
