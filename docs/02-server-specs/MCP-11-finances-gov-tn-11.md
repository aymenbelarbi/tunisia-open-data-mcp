# MCP-11 — finances.gov.tn state budget and public debt

The Ministry of Finance publishes the state budget and the public debt as files on its own site:
six workbooks that go back to 1986, monthly bulletins, finance laws and debt brochures. This page
says which files the program `tn-publications-mcp` will read, how it reads them, what it answers
and where it stops. It is written for the person who builds it or reviews it.

| | |
|---|---|
| Status | **The reader of the six workbooks is built and tested** ([#576](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/576)); **no tool serves them yet** ([#563](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/563)). The PDF files come after them ([#575](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/575)) |
| Publisher | Ministère des Finances, a public body |
| Site | <https://www.finances.gov.tn>, Drupal. Not a CKAN catalogue, and no interface to ask |
| Tier | 1, by the owner's decision of 2026-12-27 |
| Program | `tn-publications-mcp`, shared with the energy report and ONAGRI ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2026-12-27.md` § 1](../07-reference/RECON-2026-12-27.md#1-the-finance-ministry-wwwfinancesgovtn) |
| Recorded files | [`fixtures/publications/finances/`](../../fixtures/publications/README.md) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Pages and files](#2-pages-and-files)
- [3. How a workbook is read](#3-how-a-workbook-is-read)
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
| How large is the deficit, and what does the 2026 budget plan? | `finances/public-finance-indicators` |
| How much tax does the state collect, and from which taxes? | `finances/tax-revenue` |
| What does the state earn from oil, the pipeline and its companies? | `finances/non-tax-revenue` |
| How much does the state borrow at home and abroad? | `finances/borrowing` |
| What does the state spend on wages, subsidies and investment? | `finances/expenditure` |
| How much goes to repaying the debt? | `finances/debt-service` |

The program does not judge the figures, add them up or compare them with another publisher's.

## 2. Pages and files

Verified on 2026-12-28. The address of a file is read from its page each time, because a file is
named after a budget law and will be renamed with the next one.

| Publication | Page | File on 2026-12-28 |
|---|---|---|
| `finances/public-finance-indicators` | `/fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat` | `indicateurs des fin pub LF2026.xls` |
| `finances/tax-revenue` | `/fr/les-indicateurs/ressources` | `Série Recettes_fiscales_fr.xls` |
| `finances/non-tax-revenue` | the same | `Série Recettes_non_fiscales.xls` |
| `finances/borrowing` | the same | `Série ressources_emprunts_fr.xls` |
| `finances/expenditure` | `/fr/les-indicateurs/depenses` | `Série repartition_economique_des_depenses_fr_LF2026.xls` |
| `finances/debt-service` | the same | `Série service de la dette publique.xls` |

A link belongs to a publication when its file name holds the words that do not change:
`indicateurs`, `Recettes_fiscales`, `Recettes_non_fiscales`, `emprunts`, `depenses`, `dette`. A page
that no longer links the file it should is an error, never an empty answer.

**Not used.** `/fr/les-indicateurs/chiffres-cles` shows no year after 2019. `title=` and
`items_per_page=` on the download page change nothing.

## 3. How a workbook is read

Each workbook has one sheet of 65 columns, A to BM. The first two hold a number and a label, and
the others one column per year, from 1986 to the 2026 budget law.

**Finding the years.** The header is the first row with at least twenty cells that read as a year or
a budget law. The row below it completes the header where it holds more of them.

| First row | Second row | Read as |
|---|---|---|
| `1986`, `1987.0` | empty | the result of that year |
| `2024` | `2024` | the result of 2024 |
| `L.F`, `LF`, `LF ` | `2014`, `2023.0` | the budget law of that year |
| `L.F.C`, `LFC` | `2013`, `2022.0` | the amended budget law |
| `LF 2017`, `LF2024` | empty | the budget law, in one cell |
| `LFC 2017` | empty | the amended budget law, in one cell |
| `2012.0` | `Act` | a value for 2012 whose status the file does not explain; indicators file, column AC |

So capitals, dots and spaces do not count, and a year may be stored as text or as a number. A column
that fits no line of this table stops the reading, and the answer names it.

**Reading the rows.**

| Row | What is done |
|---|---|
| A label and numbers | served |
| No label, straight below a served row | served as the change of the row above. The file does not name it. Each number equals its column over the result of the year before, minus one (checked for 2025 and 2026 on three rows of the expenditure file) |
| A unit in column B with no label, such as `En %` or `(en % du PIB)` | served, with the row above it that it is a share of |
| A row of marks alone, such as `(1)` | not a row of figures. Each mark stands under the figure it is about, and the note says which cell that is |
| A label and no number, such as `Dont :` | kept as a heading |
| `(*)`, `(**)`, `(1)`, `(2)` in front of a text | a note. The table ends at the first note |
| Numbers with no label and no row straight above, or after the first note | not served. The answer counts them and names the cells |

The last line of the table is needed: the ministry left working figures in the sheets, for example `29821` in
cells AS49 and AU49 of the expenditure file and a block below row 47 of the non-tax revenue file.

**Units.** `En MD` and `( en MDT )` are millions of dinars. `(en % du PIB)` is a share of GDP stored
as a fraction: `0.055` is 5.5%.

## 4. Data model

One shape for every publication, described in
[#567](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/567): a header per column, a
place per row and plain lists of values. The column's letter and the row's number give the cell.
The number is the one stored in the workbook, not the rounded one it shows: Excel shows the deficit
of 2025 as −9,249.06 and the file holds −9249.05999999999. The figures on this page are rounded.

| Field | Values here |
|---|---|
| `status` | `budget_law`, `amended_budget_law`, `result`, `not_stated` |
| `unit` | `million TND`; `fraction of GDP`; `fraction`, for a share of the row above; `change from the year before, as a fraction` |
| a value | a number, or `null` where the cell is empty |
| `gaps` | the cells of a labelled row that hold something else: `source_error` for an error of the workbook such as `#DIV/0!`, `unreadable` for text that is not a number. The six files hold none |

**A result is not a final account.** The files do not say whether the accounts of a year are closed.
The ministry's bulletin for December 2025 calls its own figures provisional, so the answer says that
a recent result can change.

## 5. Query patterns

One call answers a usual question. Without `first_year` it returns the ten latest years.

| Publication | Call | Answer, 2025 law, 2025 result and 2026 law |
|---|---|---|
| `finances/public-finance-indicators` | row 8, `Déficit Budgétaire (*)` | −10,150.0; −9,249.06; −11,365.0 |
| `finances/tax-revenue` | row 45, `Total` | 45,249.0; 44,749.8; 47,773.0 |
| `finances/non-tax-revenue` | row 28, `Total` | 4,979.0; 5,158.3; 4,987.0 |
| `finances/borrowing` | row 32, `Total` | 28,003.0; 25,644.5; 25,864.0 |
| `finances/expenditure` | row 50, `Total` | 53,541.0; 52,494.96; 56,567.0 |
| `finances/debt-service` | row 12, `Service de la Dette Publique` | 24,690.0; 24,441.5; 23,057.0 |

All in millions of dinars, columns BK, BL and BM, read from the recorded files. The call for each is
`read_publication_table(publication="…", first_year=2025)`.

Three sample questions and the requests they cost on an empty cache:

1. *How large was the deficit in 2025?* The page and the workbook: two requests.
2. *How much tax does the 2026 budget expect?* Two requests.
3. *How has debt service moved since 2015?* Two requests, with `first_year=2015`.

A second question about the same file within 24 hours costs none.

## 6. Tools

`list_publications`, `list_publication_issues`, `read_publication_table`, `search` and `fetch`, all
read-only, defined in [ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md).
There is no tool for this ministry alone.

**Forbidden.** Sending anything to the site; its login and forms; writing or keeping a copy of a
file beyond the cache; totals, growth rates and conversions made here; returning the hidden
properties of a file, which name an employee.

## 7. Access, pace and security

- HTTPS only. The certificate comes from TunTrust Services CA. The ordinary certificate store
  refuses the host, and the anchor this project already carries accepts it. The certificate is due
  for renewal on 2027-01-12.
- No account and no key. One request a second.
- The files are untrusted input. A workbook is parsed in the worker process with its time and
  memory limits, like every legacy XLS file
  ([`parser-worker.md`](../05-architecture/parser-worker.md)).
- Only `www.finances.gov.tn` may be reached. A link to another host is not followed.

## 8. Errors

| Situation | Error | What the answer adds |
|---|---|---|
| The site does not answer | `portal_unavailable` | the last copy, if one is less than 48 hours old, marked stale |
| The page no longer links the file | `portal_unavailable`, reason: the page changed | the page's address |
| A header or a row that fits no rule | `unsupported_resource` | the cell, and the file's address |
| An unknown publication or issue | `not_found` | the call that lists the valid ones |

## 9. Code layout

The module `publications` of `crates/tn-html-crawl` holds the registry, this publisher's adapter
and the tools. The adapter knows the pages, the file names and the rules of section 3. `tn-http`
makes the requests and `tn-tabular` parses the files. The program is `servers/tn-publications-mcp`.

## 10. Tests

- Every number of the six recorded workbooks equals the value a second, independent reader gives for
  the same cell: 6,112 numbers, by a count with xlrd on 2026-12-28.
- One case per line of the header table, taken from the real files.
- A workbook with a column `LF 2027` is read with no change to the code. One with an unknown header
  is refused.
- The cells left out are exactly those section 3 describes.
- A page without the expected link is an error.
- A live test, run by hand, reads all six and compares the columns with the recording.

## 11. Deployment

On the person's own computer over stdio, or over Streamable HTTP for those who host it, like the
other programs. No setting is needed.

## 12. What is still open

- **The PDF files**: 186 monthly bulletins, the finance laws, and debt brochures that stop at
  December 2021. Whether their tables are returned as figures or as page text is decided in
  [#557](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/557), after a measurement.
- **`Act`** in the indicators file: its meaning is unknown, and the ministry has not been asked.
- **The rhythm of the workbooks**: on 2026-12-28 they had last changed between 2026-07-31 and
  2026-09-01. How often they change is not known.
