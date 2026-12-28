# MCP-11 — finances.gov.tn state budget and public debt

The Ministry of Finance publishes the state budget and the public debt as files on its own site:
six workbooks that go back to 1986, monthly bulletins, finance laws and debt brochures. This page
says which files the program `tn-publications-mcp` reads, how it reads them, what it answers and
where it stops. It is written for the person who changes it or reviews it.

| | |
|---|---|
| Status | **Built: the six workbooks, served by four tools** ([#576](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/576), [#571](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/571)). In no release yet. The PDF files come after them ([#575](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/575)) |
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
| Numbers with no label, straight below a served row | not served. The answer lists the row's number. See below |
| A unit in column B with no label, such as `En %` or `(en % du PIB)` | served, with the row above it that it is a share of |
| A row of marks alone, such as `(1)` | not a row of figures. Each mark stands under the figure it is about, and the note says which cell that is |
| A label and no number, such as `Dont :` | kept as a heading |
| `(*)`, `(**)`, `(1)`, `(2)` in front of a text | a note. The table ends at the first note |
| Numbers with no label and no row straight above, or after the first note | not served. The answer counts them and names the cells |

**Rows without a label.** 1,688 of the 6,112 numbers stand in such rows. They look like the change
from the year before, and 1,344 of them are. The other 344 compare with something else: the
amended budget of the year before, the budget of the same year, or a result two years old. The
sheets do not say which, so a label written here would be wrong for one number in five. The figures
they are worked out from are all served.

**Working figures.** The last line of the table is needed: the ministry left some in the sheets, for
example `29821` in cells AS49 and AU49 of the expenditure file and a block below row 47 of the
non-tax revenue file. There are 11 such numbers.

**Units.** `En MD` and `( en MDT )` are millions of dinars. `(en % du PIB)` is a share of GDP stored
as a fraction: `0.055` is 5.5%.

## 4. Data model

One shape for every publication, described in
[#567](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/567): a header per column, a
place per row, and each value under its year and status, such as `"2025 result": -9249.05999999999`.
The column's letter and the row's number give the cell. The values were a plain list at first, and
an assistant counting along it took the wrong year or status in 8 of 3,580 cells
([the measurement](../07-reference/ASSISTANT-QUESTIONS.md#why-each-value-names-its-year)).
The number is the one stored in the workbook, not the rounded one it shows: Excel shows the deficit
of 2025 as −9,249.06 and the file holds −9249.05999999999. The figures on this page are rounded.

| Field | Values here |
|---|---|
| `status` | `budget_law`, `amended_budget_law`, `result`, `not_stated` |
| `unit` | `million TND`; `fraction of GDP`; `fraction`, for a share of the row that `of` names |
| a value | a number, or `null` where the cell is empty |
| `gaps` | the cells of a labelled row that hold something else: `source_error` for an error of the workbook such as `#DIV/0!`, `unreadable` for text that is not a number. The six files hold none |
| `left_out` | the numbers no label explains: `unlabelled_rows`, by row, and `cells`, one by one |
| `known_faults` | what is known to be wrong in the ministry's own figures, when the year it is in is shown (section 12) |

**A result is not a final account.** The files do not say whether the accounts of a year are closed.
The ministry's bulletin for December 2025 calls its own figures provisional, so the answer says that
a recent result can change.

## 5. Query patterns

One call answers a usual question. Without `first_year` it returns the five latest years.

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

`list_publications`, `read_publication_table`, `search` and `fetch`, all read-only, defined in
[ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md) and
described in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#tn-publications-mcp--state-budget-and-public-debt-4-tools).
There is no tool for this ministry alone. Each of these six publications is one file that the
ministry replaces, so there is no issue to choose; `list_publication_issues` joins with the monthly
bulletins.

`fetch` ids are `finances:sheet:<series>`, such as `finances:sheet:tax-revenue`.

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
| The site does not answer | `portal_unavailable` | the last copy, up to 24 hours after its page was read, marked stale |
| The page no longer links the file, or links two that fit | `upstream_rejected` | the page's address, and the two names |
| A header or a row that fits no rule | `unsupported_resource` | the cell, and the file's address |
| An unknown publication, or a first year after the last column | `invalid_arguments` | the valid ones |
| A publication that is withheld | `unsupported_resource` | why, and the ministry's page |

## 9. Code layout

The module `publications` of `crates/tn-html-crawl` holds the registry (`registry.rs`), this
publisher's adapter (`finances.rs`) and the tools (`server.rs`). The adapter knows the pages, the file names and the rules of section 3. `tn-http`
makes the requests and `tn-tabular` parses the files. The program is `servers/tn-publications-mcp`.

## 10. Tests

- Every number of the six recorded workbooks equals the value a second, independent reader gives for
  the same cell: 6,112 numbers, by a count with xlrd on 2026-12-28.
- One case per line of the header table, taken from the real files.
- A workbook with a column `LF 2027` is read with no change to the code. One with an unknown header
  is refused.
- Every number is accounted for: 4,318 are served, 1,688 stand in rows without a label, 11 are
  working figures, and the last 95 are the years of the headers and the numbers of the rows.
- A page without the expected link is an error, and so is a page with two.
- One call makes two requests, a second one none, and two at once share the download.
- A site that stops answering, a layout that changed and a publication that is withheld.
- A workbook cut short or with changed bytes is an error or a table. The fuzz target `finances_workbook`
  ran for ten minutes on 2026-12-28 without a crash
  ([record](../../fuzz/README.md#run-record)). On that day the tests ran 93% of the module's lines.
- Forty questions to a real assistant, at each release
  ([record](../07-reference/ASSISTANT-QUESTIONS.md)).
- Hidden characters planted in the page, the file's name, the sheet's name and every label reach no
  answer.
- The ministry's own totals: in 373 of 378 columns the parts add up to the total within a million
  dinars, or the two ratios imply the same GDP within 4%. Section 12 has the other five.
- **Live**, every Monday and by hand: `publications_live.rs` reads all six from the site and checks
  the same totals. On 2026-12-28 it found nothing in 12 requests and 12 seconds.
  [What to do about a finding](../06-runbooks/smoke-tests.md#publishers-of-files).

## 11. Deployment

On the person's own computer over stdio, or over Streamable HTTP for those who host it, like the
other programs. No setting is needed.

## 12. What is still open

**In the ministry's own figures.** Read in the recorded files, and served as they are:

- The 2014 budget law, column AF of the indicators file, contradicts itself. Its deficit is
  5,851.98 million dinars and its deficit ratio 5.7% of GDP, but the debt and the debt ratio of the
  same column imply a GDP that makes the deficit 6.9%. The answer says so when 2014 is shown.
- In the budget laws of 2014 and 2015 and their amendments, foreign borrowing (row 22, columns AF,
  AG, AI and AJ of the borrowing file) leaves out the line `Autres` below it, 200 to 825 million
  dinars, which the total counts. The answer says so when one of those years is shown.
- In the results of 2002 to 2004 the deficit's share of GDP and the debt's imply GDPs 2.1% to 3.2%
  apart. In every other year but 2014 they are within 1.4%. The tools do not point it out.
- The tax burden of the results from 2010 to 2018 is a share of a smaller GDP than the deficit and
  the debt are: 105,618 against 112,985 million dinars in 2018. The file does not say why, and the
  tools do not point it out.

**In this specification.**

- **The PDF files**: 186 monthly bulletins, the finance laws, and debt brochures that stop at
  December 2021. Whether their tables are returned as figures or as page text is decided in
  [#557](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/557), after a measurement.
- **`Act`**, the second header of 2012 in the indicators file: the file does not explain it. The debt
  under it, 31,420.3 million dinars, is the result of 2012 in the debt file, so it probably marks a
  result. The answer keeps `not_stated`, and the ministry has not been asked.
- **The rhythm of the workbooks**: on 2026-12-28 they had last changed between 2026-07-31 and
  2026-09-01. How often they change is not known.
