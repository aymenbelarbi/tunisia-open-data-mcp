# MCP-11 — finances.gov.tn state budget and public debt

The Ministry of Finance publishes the state budget and the public debt as files on its own site:
six workbooks that go back to 1986, monthly bulletins, finance laws, half-yearly reports and debt
brochures. This page
says which files the program `tn-publications-mcp` reads, how it reads them, what it answers and
where it stops. It is written for the person who changes it or reviews it.

| | |
|---|---|
| Status | **Built: the six workbooks and the monthly bulletins as tables, the finance laws, half-yearly reports and debt brochures as text, served by six tools** ([#576](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/576), [#571](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/571), [#577](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/577), [#578](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/578)). The workbooks are in every release from version 1.5.0, the rest from 1.6.0 |
| Publisher | Ministère des Finances, a public body |
| Site | <https://www.finances.gov.tn>, Drupal. Not a CKAN catalogue, and no interface to ask |
| Tier | 1, by the owner's decision of 2026-12-27 |
| Program | `tn-publications-mcp`, shared with the energy report and ONAGRI ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2026-12-27.md` § 1](../07-reference/RECON-2026-12-27.md#1-the-finance-ministry-wwwfinancesgovtn) |

![The ministry's pages link three kinds of file. A yearly workbook is read cell by cell and gives rows with a year and a status. A monthly bulletin is read as seven tables whose sums are checked first. A law, a half-yearly report or a debt brochure is read as text, page by page.](../assets/diagrams/finance-files.svg)

| Recorded files | [`fixtures/publications/finances/`](../../fixtures/publications/README.md) |

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. Pages and files](#2-pages-and-files)
- [3. How a workbook is read](#3-how-a-workbook-is-read)
- [How a bulletin is found and read](#how-a-bulletin-is-found-and-read)
- [How a law, a report or a brochure is found and read](#how-a-law-a-report-or-a-brochure-is-found-and-read)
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
| How much has the state collected, spent and borrowed since January? | `finances/monthly-budget` |
| What does the finance law change in a tax? | `finances/finance-laws` |
| How does the ministry explain the half-year's spending? | `finances/budget-reports` |
| To whom did the state owe its debt in 2021, and in which currency? | `finances/debt-brochures` |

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
| `finances/monthly-budget` | `/fr/telechargement?field_secteur_et_domaines_target_id=75`, 19 pages | one PDF a month; the newest runs to December 2025 |
| `finances/budget-reports` | the same list | one PDF for June and one for December; the newest is of December 2024 |
| `finances/finance-laws` | the same address with `80`, 11 pages | one PDF a law; the newest is of 2027 |
| `finances/debt-brochures` | the same address with `76`, 16 pages | one PDF a month; the newest is of December 2021 |

A workbook belongs to a publication when its file name holds the words that do not change:
`indicateurs`, `Recettes_fiscales`, `Recettes_non_fiscales`, `emprunts`, `depenses`, `dette`. A page
that no longer links the file it should is an error, never an empty answer.

**Not used.** `/fr/les-indicateurs/chiffres-cles` shows no year after 2019. `title=` and
`items_per_page=` on the download page change nothing, so the list is read page by page, from the
newest on.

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

Capitals, dots and spaces do not count, and a year may be stored as text or as a number. A column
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

**Why those rows are not served.** Of the 6,112 numbers, these stand without a label:

| Numbers | What they are | Why no label is written here |
|---|---|---|
| 1,344 | the change from the year before | the sheets do not say so, and the next line looks the same |
| 344 | a comparison with the amended budget of the year before, the budget of the same year, or a result two years old | a label would be wrong for one number in five |
| 11 | working figures the ministry left in the sheets, such as `29821` in cells AS49 and AU49 of the expenditure file and a block below row 47 of the non-tax revenue file | they belong to no row |

The figures they are worked out from are all served.

**Units.** `En MD` and `( en MDT )` are millions of dinars. `(en % du PIB)` is a share of GDP stored
as a fraction: `0.055` is 5.5%.

## How a bulletin is found and read

| Question | Rule |
|---|---|
| Which documents are bulletins? | Those whose title names the provisional results of the execution of the budget: 143 of the 186 on the list on 2026-12-28. The others are half-yearly reports, notes and citizen budgets |
| How is the list read? | Ten documents a page, the latest upload first: a title, and a link whose text is only `Télécharger`. A page with fewer than ten that is not the last, or a full page that links no other, is an error |
| Which month? | From the title, never from the file's name or its date of upload. `à fin Novembre 2025` is January to November 2025, `à fin Avril et Mai 2018` runs to May, `à fin 2019` is the year |
| What if a title gives no month? | No title lacks one today. Such a bulletin would not be offered, and every answer that could miss it would say so and give its address |
| What if two cover one period? | The later upload is read and the other is marked `replaced`: March, April and May 2017 are there twice |
| Which months are there? | Every month from January 2022 to December 2025. Before that some are missing, mostly January |

**The tables.** The seven tables stand one a page, on pages 5 to 11 of the bulletins measured. The
program looks at pages 5 to 12.

| `table` | Heading on the page | Rows, December 2025 |
|---|---|---|
| `balance` | Equilibre du Budget de l'Etat | 29 |
| `tax-revenue` | Recettes Fiscales | 17 |
| `non-tax-revenue` | Recettes Non Fiscales | 8 |
| `expenditure` | Dépenses du Budget de l'Etat | 16 |
| `treasury-operations` | Opérations de trésorerie | 14 |
| `borrowing` | Ressources d'emprunt | 24 |
| `public-debt` | Dette publique | 15 |

Two forms are pinned: the one used since the bulletin of December 2021, when the budget took the
presentation of the organic budget law, and the one before it. `treasury-operations` exists only in
the first. The rows of a form, their labels, their totals and their units are in `bulletin_layouts.rs`.

**The columns.** A column is known by what stands over its year, in French or English and in Arabic:

| Over the year | Read as |
|---|---|
| `LF` | the budget law |
| `LFR`, `LFC` | the amended budget law |
| `Prov` | the provisional figure of a whole year |
| `End November`, over two years | January to November, provisional, of that year and the one before |
| `January`, over two years | January, provisional |
| nothing | the result of a whole year |

The reading stops at

- a mark nobody pinned, or two marks that contradict each other;
- a month over two years that do not follow each other, or years without a mark that do not;
- a page where no column ends in the month of the title.

**The rows.** A number belongs to the column it stands in ([ADR-0026](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md)).
A row is named by the ministry's French words. The lines of growth rates are read, used as a check and
not served. A label of ours spells out what the page abbreviates or repeats: `Dette Intérieure`
stands twice in `balance`, once under the interest and once under the principal.

**The checks.**

![A table of a monthly bulletin passes four gates. Its column marks must be known and agree with the title. Most sums of each column must hold. No year may be compared with a later one. At most one figure in ten may be left out. A table that fails one gate is refused. A single figure that fails its sum is left out and named.](../assets/diagrams/bulletin-checks.svg)

| Check | When it fails |
|---|---|
| A total is the sum of its parts, within rounding | the total is left out. When another sum confirms the total, the parts that nothing confirms are left out |
| Most sums of a column hold | the table is refused |
| A growth rate fits the two figures it compares | the figure is left out, unless a sum confirms it: the ministry leaves rates of an earlier month under amounts that changed |
| No year is compared with a later one | the table is refused: two years stand under each other's heading |
| No more than one figure in ten is left out | the table is refused |

**What was measured.** On 2026-12-28 the reader was run on 35 bulletins, from February 2018 to December
2025. It read 222 of 245 tables, 4,060 rows and 30,723 figures. Poppler, which shares no code with it,
finds every one of those rows on its page, with the same numbers in the same order and the same
French words. In 11 tables a figure or a row is left out, and the answer names it.

| Not read | Why |
|---|---|
| July 2021, all seven tables | the pages are pictures |
| `non-tax-revenue` of February and September 2018 | the parser fails on the page |
| `treasury-operations` of February 2025 | the page heads two columns `January 2024` |
| `public-debt` of March 2020 | the page heads two columns with the same year |
| `treasury-operations` before December 2021 | the bulletin has no such table |

The bulletins before 2018 are listed and not read as tables. Their pages have not been examined.

## How a law, a report or a brochure is found and read

**Which documents.** Each of the three publications is a rule on the title. Everything else on the page
stays out: drafts, presentations and annexes of a law, notes, citizen budgets, and the results of bond auctions.

| Publication | Title that counts | `issue` | On the list, 2026-12-28 |
|---|---|---|---|
| `finances/finance-laws` | `Loi des finances pour l'année 2027`, `Loi de finances complémentaire 2021` | the year of the budget, `2027`; `2021-amending` for a law that changes one | 32 laws, 2001 to 2027 |
| `finances/budget-reports` | `Rapport semestriel de l'exécution du budget` with a month | `2024-12`: the year to the end of June or December | 20, June 2015 to December 2024 |
| `finances/debt-brochures` | `Brochure` with a month | `2021-12`: the debt at the end of that month | 82, May 2012 to December 2021 |

A second program reads the same issue in each of the 261 titles of the three lists. Two uploads with one
title are one document: the later file is read and the other address stands in `also_at`.

![A class diagram. A PublicationText has the publication, the issue, the pages where the words were found, how many pages the file has and the next page to ask for. It has one or more PageText: the number of the page in the file, and its text.](../assets/diagrams/publication-text-type.svg)

**The text.** The worker process extracts it page by page. Arabic is put in the order it is read, and a
number keeps its columns apart. There is no OCR. What cannot be read is refused with the file's address:

| Document | Why |
|---|---|
| Laws of 2001 to 2007, 2009 to 2011, 2014, 2016, 2017 and 2019 | their fonts name the wrong letters or none |
| The law that amends the one of 2013, and the report of June 2021 | a scan |

**The page.** `from_page` counts the pages of the file. The source address opens the PDF on it.

**The words.** With `find`, only the pages that have the words are returned:

| Rule | Why |
|---|---|
| Accents, vowel signs and spaces do not count | these files break some words in two |
| A number is compared whole | `الفصل 18` must not be found in `2018` |
| When no page has the words side by side, the pages that have each of them are taken | |

## 4. Data model

![A class diagram. A PublicationTable belongs to a publication and an issue, and has a unit, a note, known faults and what was left out. It has columns, each with a label, a year, the months it covers, a status and its place in the file. It has rows, each with a label, a unit, the row it is a share of, its place, and values that stand under the label of their column.](../assets/diagrams/publication-table-type.svg)

One shape serves every publication ([#567](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/567)). A
value stands under its year and status, such as `"2025 result": -9249.05999999999`, and the column's letter with
the row's number gives its cell.

| Choice | Why |
|---|---|
| Each value names its year | An assistant that counts along a plain list takes the wrong year or status: 8 of 3,580 cells when it was measured ([the measurement](../07-reference/ASSISTANT-QUESTIONS.md#why-each-value-names-its-year)) |
| The stored number, not the rounded one | Excel shows the deficit of 2025 as −9,249.06 and the file holds −9249.05999999999. The figures on this page are rounded |

| Field | Values here |
|---|---|
| `status` | `budget_law`, `amended_budget_law`, `result`, `provisional`, `not_stated` |
| `months` | on a column of a bulletin that is not a whole year: `January-November`. The value then stands under `January-November 2025 provisional` |
| `unit` | `million TND`; `fraction of GDP`; `fraction`, for a share of the row that `of` names |
| a value | a number, or `null` where the cell is empty or the figure is left out |
| `printed` | on a row of a bulletin, the figures as the page prints them, from its left to its right |
| `issue`, `table` | which bulletin and which of its tables. `sheet` is then the page, and the source address opens on it |
| `gaps` | the cells of a labelled row that hold something else: `source_error` for an error of the workbook such as `#DIV/0!`, `unreadable` for text that is not a number. The six files hold none |
| `left_out` | in a workbook, the numbers no label explains: `unlabelled_rows`, by row, and `cells`, one by one. In a bulletin, `rows` and `values` that failed a check, each with its reason |
| `known_faults` | what is known to be wrong in the ministry's own figures, when the year it is in is shown (section 12) |

**How to read a figure**

| It is | It is not |
|---|---|
| a result, as the ministry last published it. The ministry's bulletin for December 2025 calls its own figures provisional, so the answer says that a recent result can change | a final account: the files do not say whether the accounts of a year are closed |
| in a bulletin, January to the end of a month | the month alone. The difference between two bulletins is not the month either when the ministry corrected the earlier one: of 6,663 figures that several of the 35 bulletins hold, 5,376 are the same in all |

## 5. Query patterns

![A sequence between an assistant, tn-publications-mcp, its worker process and a publisher's site. The assistant asks for a table of an issue. The program reads the page that lists the files, then downloads the one it needs. The worker reads the file under limits of time and memory. The program checks the sums. If they hold it answers with the rows, the unit and the source. If they do not it refuses the table and gives the address of the file. A second question about the same file costs no request.](../assets/diagrams/publication-question.svg)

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

What a question costs on an empty cache:

| Question | Call | Requests |
|---|---|---|
| How large was the deficit in 2025? | the yearly file | 2: the page and the workbook |
| How much tax does the 2026 budget expect? | the yearly file | 2 |
| How has debt service moved since 2015? | the same, with `first_year=2015` | 2 |
| How much tax came in by November 2025? | `read_publication_table(publication="finances/monthly-budget", issue="2025-11", table="tax-revenue")` | 2 for the newest bulletin; an older month one more for each page of the list before it, up to 31 |
| What do the first pages of the 2027 law say? | `read_publication_text(publication="finances/finance-laws", issue="2027")` | 2 for the first three pages; an older law one more for each page of the list before it, up to 12 |
| Which pages name article 18? | the same, with `find="الفصل 18"` | the same |

A second question about the same file within 24 hours costs none, and neither do the other tables of a bulletin or
the next pages of a law already read. Without `issue` a bulletin is the newest one, without `table` it is the `balance`.

## 6. Tools

`list_publications`, `list_publication_issues`, `read_publication_table`, `read_publication_text`, `search`
and `fetch`, all read-only, defined in
[ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md) and
described in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#tn-publications-mcp--public-figures-from-publishers-own-sites-8-tools).
There is no tool for this ministry alone. The six yearly publications are one file each, which the
ministry replaces, so they have no issue to choose. `list_publication_issues` lists the documents of the
others, with the bulletins before 2018.

`fetch` ids are `finances:sheet:<series>`, such as `finances:sheet:tax-revenue`, and for a table of the
newest bulletin `finances:sheet:monthly-budget_<table>`. For a text, such as `finances:sheet:finance-laws`,
it is the first ten pages of the newest document.

**Forbidden.** Sending anything to the site; its login and forms; writing or keeping a copy of a
file beyond the cache; totals, growth rates and conversions made here; returning the hidden
properties of a file, which name an employee.

## 7. Access, pace and security

| Subject | Rule |
|---|---|
| Transport | HTTPS only. The certificate comes from TunTrust Services CA, which the ordinary store refuses and the anchor this project carries accepts. It is due for renewal on 2027-01-12 |
| Access | no account, no key |
| Pace | one request a second |
| Files | not trusted: workbooks and bulletins are read in the worker process, with limits of time and memory ([`parser-worker.md`](../05-architecture/parser-worker.md)) |
| Hosts | `www.finances.gov.tn` only. A link to another host is not followed |

## 8. Errors

| Situation | Error | What the answer adds |
|---|---|---|
| The site does not answer | `portal_unavailable` | the last copy, up to 24 hours after its page was read, marked stale |
| The page no longer links the file, or links two that fit | `upstream_rejected` | the page's address, and the two names |
| A header or a row that fits no rule | `unsupported_resource` | the cell, and the file's address |
| A table of a bulletin with an unknown layout, failed checks or a page that is a picture | `unsupported_resource` | the page, the reason, and the file's address with that page |
| A month that has no bulletin | `not_found` | the newest month, or the months of that year that have one |
| A table of a month before 2018 | `unsupported_resource` | that `read_publication_text` returns its pages as text |
| A document that is a scan, or whose fonts name the wrong letters | `unsupported_resource` | which of the two, and the file's address |
| A page after the last | `invalid_arguments` | how many there are |
| An unknown publication or table, a first year after the last column, or an argument of the other kind of publication | `invalid_arguments` | the valid ones |
| A publication that is withheld | `unsupported_resource` | why, and the ministry's page |

## 9. Code layout

| File in `crates/tn-publications` | What it does |
|---|---|
| `registry.rs` | names the publications |
| `finances.rs` | this publisher's adapter: the pages, the file names and the rules of section 3 |
| `issues.rs` | reads the list and the titles |
| `bulletin.rs`, `bulletin_layouts.rs` | read a bulletin, and hold what is pinned |
| `server.rs` | the tools |

`tn-http` makes the requests and `tn-tabular` parses the files. The program is `servers/tn-publications-mcp`.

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
- Questions to a real assistant, at each release
  ([record](../07-reference/ASSISTANT-QUESTIONS.md)).
- Hidden characters planted in the page, the file's name, the sheet's name and every label reach no
  answer.
- The ministry's own totals: in 373 of 378 columns the parts add up to the total within a million
  dinars, or the two ratios imply the same GDP within 4%. Section 12 has the other five.
- **The bulletins.** Two are recorded, December 2025 and March 2019, one of each form. Every row read
  from them is a line that Poppler finds on the page. Their budget laws and results equal the yearly
  workbooks in 24 cells, within a tenth of a million dinars. Changed pages show each check failing
  once: a total, a part, a column, two years exchanged, a mark lost or unknown, a missing row, a picture.
- **The list.** Four of its pages are recorded. All 183 different titles have the period a second program
  reads in them, and every month of 2024 and 2025 is there.
- **The texts.** Four pages of the finance law of 2027 are recorded. Ten passages of page 4, typed from its image,
  stand in the text the tool returns. All 261 titles of the three lists have the issue the second program gives.
- **Live**, every Monday and by hand: `publications_live.rs` reads the six workbooks and the newest
  bulletin from the site and checks the same totals. On 2026-12-28 it found nothing in 14 requests and
  22 seconds.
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

| | |
|---|---|
| The laws that cannot be read | 15 of 32. Reading them needs OCR, which this project does not do. |
| The bulletins before 2018 | They are read as text, and the layouts of their tables have not been looked at. |
| `Act` | The second header of 2012 in the indicators file: the file does not explain it. The debt under it, 31,420.3 million dinars, is the result of 2012 in the debt file, so it probably marks a result. The answer keeps `not_stated`, and the ministry has not been asked. |
| The rhythm of the workbooks | On 2026-12-28 they had last changed between 2026-07-31 and 2026-09-01. How often they change is not known. |
