# MCP-15 — bct.gov.tn exchange rates, interest rates, external accounts

The Central Bank shows its statistics as pages with an export button. This page says which tables
`tn-publications-mcp` reads, what it answers and where it stops. It is written for the person who builds it or
reviews it.

| | |
|---|---|
| Status | **Built** ([#600](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/600)), in every release from 1.9.0 |
| Publisher | Banque Centrale de Tunisie, a public body |
| Site | <https://www.bct.gov.tn>, its own JSP site. Not a CKAN catalogue. The export is not documented |
| Tier | 2 |
| Program | `tn-publications-mcp` ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2027-01-01.md` § 3](../07-reference/RECON-2027-01-01.md#3-the-central-bank-wwwbctgovtn) |
| Recorded files | [`fixtures/publications/bct/`](../../fixtures/publications/README.md#the-sources-added-on-2027-01-01) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Base URLs and endpoint](#2-base-urls-and-endpoint)
- [3. How a table is read](#3-how-a-table-is-read)
- [4. Data model](#4-data-model)
- [5. Query patterns](#5-query-patterns)
- [6. Tools](#6-tools)
- [7. Access, pace and security](#7-access-pace-and-security)
- [8. Errors](#8-errors)
- [9. Code layout](#9-code-layout)
- [10. Tests](#10-tests)
- [11. Deployment](#11-deployment)
- [12. What is still open](#12-what-is-still-open)

## 1. Who asks what

| Question | Publication |
|---|---|
| What was the euro worth on 23 December 2026? | `bct/daily-rates` |
| What was the average dollar rate of November 2026, or of 2025? | `bct/monthly-rates`, `bct/yearly-rates` |
| What is the money market rate that my loan follows? | `bct/money-market-rate` |
| What is the policy rate, and since when? | `bct/policy-rate` |
| How many days of imports do the reserves cover? | `bct/external-payments` |
| How much does the country owe abroad, and who owes it? | `bct/external-debt` |

## 2. Base URLs and endpoint

Verified on 2027-01-01 from Tunis. From abroad every address answered HTTP 500 that day.

```
https://www.bct.gov.tn/bct/siteprod/tableau_statistique….jsp?params=PL<table>         the page, for people
https://www.bct.gov.tn/bct/siteprod/stat_mens_csv.jsp?pilote=PL<table>&cat='0','V<table>001',…&db=<yyyymmdd>&df=<yyyymmdd>&la=
```

| Publication | Table | A line of the export | From | Unit |
|---|---|---|---|---|
| `bct/daily-rates` | 203130 | a working day, 4 currencies | 2004-01-02 | TND for the units in the heading |
| `bct/monthly-rates` | 213010 | a month, 20 currencies | 2000-01 | the same |
| `bct/yearly-rates` | 212010 | a year, 20 currencies | 2000 | not printed in the table, and the answer says so |
| `bct/money-market-rate` | 203105 | a year of 12 months | 1987 | % a year |
| `bct/policy-rate` | 203260 | a year of 12 months | 1987 | % a year |
| `bct/savings-rate` | 203250 | a year of 12 months | 1987 | % a year |
| `bct/monetary-operations` | 203080 | a working day, 13 operations | 2000-01-01 | thousand TND |
| `bct/external-payments` | 237010 | a month, 11 indicators | 2018-01 | as each row states |
| `bct/external-debt` | 130200 | a quarter, 59 lines | 2018-03 | million TND, not printed in the table |

## 3. How a table is read

![The assistant names one of nine tables and a date. The program asks the bank's export for that table and period. The export must hold two tables and the number of cells its indicators ask for. If it does, dates become columns and indicators become rows. If it does not, the answer refuses. From abroad the site answers with an error, which the answer says.](../assets/diagrams/bank-export.svg)

| Point | Rule |
|---|---|
| The table is turned round | a date of the export becomes a column and an indicator a row, so that `find` picks a currency |
| It is checked | the two tables, and in each line the number of cells that the indicators ask for. For external payments and external debt the names of the lines are known: another name or another order is refused |
| A day without a line, such as a Sunday | gives the last day before it that has one, with a caveat that names both |
| External payments | count from January. The reserves are those at the end of the month |
| External debt | is the whole country's, companies included. The State's own is in `finances/…` |

## 4. Data model

![A class diagram. A PublicationTable belongs to a publication and an issue, and has a unit, a note, known faults and what was left out. It has columns, each with a label, a year, the months it covers, a status and its place in the file. It has rows, each with a label, a unit, the row it is a share of, its place, and values that stand under the label of their column.](../assets/diagrams/publication-table-type.svg)

`BankTable` says the code, the indicators, how often a line comes and how rows are named. An answer is the program's
`Series`: columns with a date, rows with a name, values or nothing.

## 5. Query patterns

`read_publication_table(publication="bct/daily-rates", issue="2026-12-23", find="Euro")`. `issue` is a day, a month or a
year; `first_year` asks for more years; without either, the newest lines. At most 366 days of daily lines and 1,500
values in one answer.

## 6. Tools

`read_publication_table`. Forbidden: converting an amount, a rate between two dates, a forecast.

## 7. Access, pace and security

Every answer carries the source, its address, when it was read and how old the copy is. Text of the source is cleaned
of hidden characters. Reading is anonymous, over HTTPS with the certificate checked, at most once a second. Two attempts are made and no more, because abroad each gets the same page of maintenance.

## 8. Errors

| Situation | Answer |
|---|---|
| The site does not answer, or answers 500 | `portal_unavailable`, which says that it answers inside Tunisia |
| The export has another shape | `upstream_rejected`, with what was expected |
| No line in the period | `not_found` |
| More values than an answer holds | `invalid_arguments`: give a later `first_year`, or `find` |

## 9. Code layout

`crates/tn-publications/src/bank.rs`, with the nine tables named in `registry.rs`.

## 10. Tests

`bank_tables.rs` holds 15 tests on recorded exports. The evidence document has the comparison with the site's own
pages and with the monthly averages. `publications_live.rs` asks the site itself.

## 11. Deployment

Part of `tn-publications-mcp`. To read this site, the program has to run in Tunisia.

## 12. What is still open

- 31 cells of the external debt of earlier quarters differ between the page and the export, loans and trade credit of
  banks and companies. Which one is newer is not stated.
- The reuse terms of the site are not known.
