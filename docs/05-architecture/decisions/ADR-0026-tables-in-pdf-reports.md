# ADR-0026: Tables in PDF reports are read by position, checked, or refused

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-28 |
| Decided | 2026-12-28. The owner told the AI agent working on this repository to go ahead with the plan for publishers of files. The agent, as Technical Lead, decided from the measurements of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#557](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/557) |

![Numbers are placed in the column they stand in. A page whose title, columns or rows are not the ones recorded is refused. What the publisher prints is checked against itself: a figure that fails is left out and named. When more than one in ten fails, the whole table is refused. A refusal gives the page, the file's address and the way to read the text instead.](../../assets/diagrams/adr-0026-table-or-text.svg)

## Context and problem

The monthly budget bulletins, the monthly energy report and the rainfall reports are PDF files. A PDF
has no rows or columns: it says which character stands where. A figure taken from the wrong column
looks as good as the right one. [ADR-0018](ADR-0018-energy-figures-from-the-national-catalogue.md)
left these files out because nobody had measured how often that happens.

It is measured now
([`RECON-2026-12-27.md` § 6](../../07-reference/RECON-2026-12-27.md#6-the-tables-in-the-pdf-reports-can-be-read-exactly)).
On 102 files two separate readers agree on all 152,109 values. The few that fail are caught by the
arithmetic the publisher prints, or by two numbers falling into one column.

## Decision drivers

- A wrong figure costs more than a missing one.
- The person who asks has to be able to find the figure on the page.
- Layouts change. A change must stop the reading, not bend it.
- The parser already runs in a separate process with limits on time and memory. That stays so.

## Options considered

| Option | What can be answered | Risk of a wrong figure |
|---|---|---|
| A. Page text only | Every readable file | The assistant decides which number belongs to which year |
| **B. Positions, checks, refusal (chosen)** | The tables of the three publications, on nearly every page measured | Low, and a failure is visible |
| C. Ship figures this project extracted | Everything extracted so far | Old copies with no publisher behind them |

## Decision

1. **A number belongs to the column it stands in.** Columns come from the positions on the page. A line
   of text is never cut by guessing where a number ends.
2. **Positions come from pdf-extract, inside the worker, after four corrections**: character widths given
   as ranges, blocks with an origin of their own, fonts told apart block by block, characters drawn
   twice. No second PDF library is added. Poppler, the reader used for comparison, never ships.
3. **Each layout is pinned.** An adapter names the title of the table, its columns and its rows. A page
   that does not match is refused as an unknown layout. There is no general reader for any PDF.
4. **An empty cell stays empty.** It is returned as null, and the numbers beside it do not move. A row
   with two numbers in one column, or a number outside every column, is left out.
5. **What the publisher prints is checked against itself.** Shares, differences, growth rates and
   totals are compared with their parts, within the range that rounding allows. A growth rate may be one
   unit off in its last digit, because the energy ministry cuts it instead of rounding it.
   - A check inside a row that fails leaves the row out.
   - A total or an average that does not match its parts is left out alone. Its parts stay.
   - When more than one row in ten is left out, the whole table is refused.

   What is left out is named in the answer, with the page and the reason. Nothing is repaired, and the
   result of a check is never served as a figure.

   The monthly bulletin, the first publication read this way (#577), made three points more exact:
   - A sum confirms the figures in it. A growth rate is not held against a confirmed figure, because
     the ministry leaves rates of an earlier month under amounts it has corrected.
   - A doubtful figure is left out alone, and the other figures of its row stay. One figure in ten is
     the limit for a table, not one row in ten. A column where most sums fail ends the reading too.
   - Two exchanged years pass every sum. A growth rate that compares a year with a later one shows
     them, and the table is refused.
6. **Each value keeps the text as printed** beside the number read from it, with its page.
7. **The text of a page is built from the same separated pieces.** A table that was refused must not come
   back with its numbers glued together.
8. **A refusal says what to do next.** It names the page, gives the file's address opened
   on it, and offers `read_publication_text` with that page (#578).

### The refusals

All use the kind `unsupported_resource`.

| Reason | When | What the answer says |
|---|---|---|
| Unknown layout | The title, the columns or the rows are not those pinned | "Page 25 of this issue does not have the layout this server reads. Its text: `read_publication_text`, page 25." |
| Failed checks | More than one row in ten is left out | "The figures on page 25 do not agree with each other, so they are not returned as a table. Its text: …" |
| Unreadable page | The page is a picture, or the parser fails on it | "Page 7 of this issue cannot be read by this server. The file itself has it: …" with the file's address |

### What is served, by publication

| Publication | As a table | As text only |
|---|---|---|
| Monthly budget bulletin | Its table pages, issues from 2018 | The half-yearly reports and other documents of the same page |
| Monthly energy report | Eight tables: energy balance, trade, crude oil, gas supply, products, gas demand, electricity, sales. Issues from March 2020 | Everything else, and the issues of 2017 |
| Rainfall | The table of stations, and that of the regions | The short list of the last 24 hours |

An issue or a page outside this list is not forbidden for ever. It needs the same three tests first.
The energy balance and the production of electricity of 2017 passed them on 2026-12-28 and are served
([MCP-12](../../02-server-specs/MCP-12-energiemines-gov-tn-12.md#3-what-a-report-holds)).

## Consequences and trade-offs

- A question about a month of the budget, of energy or of rain gets the figure, its unit and its page.
- Some correct figures are withheld, because a check cannot tell a misprint from a misreading. On the
  102 files this is a handful of rows, and most of the region averages of last season in four rainfall
  reports.
- Each layout is work: titles, columns, units and checks are written and tested one table at a time.
- A new layout stops the reading of that table until someone pins it. The weekly drift check has to
  look at the newest issue of each publication.
- The measurement covers numbers and their place. It does not cover headings, units and periods. Those
  are tested table by table when each adapter is written.

## Review this decision when

- a wrong figure is reported in a table that was served;
- a publisher begins to publish the same table as a workbook or a CSV;
- pdf-extract corrects the faults of decision 2 itself, or is replaced.

## Related work

- [ADR-0025](ADR-0025-one-program-for-publishers-of-files.md): the program that serves these tables. Its
  decision 6 says that a figure is refused rather than guessed; this record says how.
- [ADR-0009](ADR-0009-handling-untrusted-portal-content.md): how a hostile file is contained.
- [`parser-worker.md`](../parser-worker.md): the process that reads the file.
- [#568](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/568): the reader.
