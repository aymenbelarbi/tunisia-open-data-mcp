# ADR-0029: Lines of trade are found by exact keys in the institute's own file, with no total

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner told the AI agent working on this repository to ship the remaining issues of the plan together. The agent, as Technical Lead, decided from the measurements of the same day; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | Q061 and Q065 of the audit of 2026-12-12, for this one source |
| Decision issue | [#593](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/593) |

![The assistant gives a product of six digits and a direction, and may give a country and a month. All are matched exactly. Lines that have the keys are given as they stand, without a total. A key the file does not have is refused with what it has nearby.](../../assets/diagrams/adr-0029-exact-keys.svg)

## Context and problem

The statistics institute puts its trade figures on its site as one CSV file a year: some 300,000 lines and 10 MB, by
product, country, direction and month. An assistant cannot read such a file, and a window of its first rows answers
nothing. [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) decided that this family passes filters to the
source and computes nothing itself. This source has no filter: it is a file.

## Decision drivers

- A question about trade names a product, a country, a direction and a month.
- The file prints no total. A sum made here would look like the institute's.
- The same question to Eurostat and UN Comtrade must take the same words, or the two records cannot be set side by side.
- The program runs on a person's computer.

## Options considered

| Option | Taken |
|---|---|
| A. A window of rows, like every other table. No new rule. Useless for 300,000 rows | no |
| B. Read the file once and find lines by exact keys. One small filter, no total | **yes** |
| C. A local query engine. Groups and sums, a large dependency, and figures that no publisher printed | no |

## Decision

Option B, which amends [ADR-0005](ADR-0005-query-and-analytical-execution-model.md) for this source alone.

1. **Four keys, all exact:** the six digits of the product, the country, the direction and the month. Country and month
   can be left out: then every line that has the others is given, a window at a time.
2. **Nothing is added up,** and the answer says so. Totals that a publisher prints are in `bct/external-payments`.
3. **What the file does not have is refused** with what it has nearby: the products that begin with the same digits, or
   whose French name has the words.
4. **A year is kept in memory as numbers,** under the limit of all parsed files together (256 MB). A year takes some
   15 MB.
5. **One tool, `get_foreign_trade`, for three records:** the institute's, Eurostat's and UN Comtrade's. Each answer names
   whose record it is, with its own units and currency, and the reasons why two records differ. No difference is
   computed ([ADR-0027](ADR-0027-international-sources-link-or-read.md)).
6. **Workbooks whose layout nobody here has seen are given as text,** not as tables: the census of 2024 and the
   household survey of 2021. Archives of raw answers are listed and not opened.

## Consequences and trade-offs

- The first question about a year downloads 10 MB. Later ones cost nothing.
- "How much did Tunisia export to Italy in all" has no answer here.
- The census files can be quoted, but the program cannot say that it checked a figure of them.

## Review this decision when

- the institute opens an interface for these files;
- someone opens the workbooks in Tunisia and records them: then they can be read as tables, like those of the finance
  ministry.

## Related work

- [#595](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/595) and
  [#612](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/612) build the lookup,
  [#594](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/594) and
  [#596](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/596) the files as text.
- [MCP-14](../../02-server-specs/MCP-14-ins-tn-14.md) and [MCP-20](../../02-server-specs/MCP-20-partner-trade-records-20.md)
  have the rules in full.
