# MCP-12 — energiemines.gov.tn monthly energy report and yearly balances

The energy ministry publishes the national energy balance as files on its own site: a monthly report of
some 39 pages, and a balance for each year since 2010. This page says which files the program
`tn-publications-mcp` reads, what it answers and where it stops. It is written for the person who changes
it or reviews it.

| | |
|---|---|
| Status | **Built: the list and the text of the monthly reports and of the yearly balances** ([#581](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/581)), **the eight tables of the report that can be read cell by cell** ([#582](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/582)), **and the figures of the yearly balances** ([#583](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/583)). All of it is in every release from version 1.7.0 |
| Publisher | Ministère de l'Industrie, des Mines et de l'Energie, a public body. The report is written by its Observatoire National de l'Energie et des Mines |
| Site | <https://www.energiemines.gov.tn>, TYPO3. Not a CKAN catalogue, and no interface to ask |
| Tier | 1, by the owner's decision of 2026-12-27 |
| Program | `tn-publications-mcp`, shared with the finance ministry ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)) |
| Evidence | [`RECON-2026-12-27.md` § 2](../07-reference/RECON-2026-12-27.md#2-the-energy-ministry-wwwenergieminesgovtn) and [§ 6](../07-reference/RECON-2026-12-27.md#6-the-tables-in-the-pdf-reports-can-be-read-exactly) |
| Recorded files | [`fixtures/publications/energiemines/`](../../fixtures/publications/README.md) |

![One page of the ministry links the files. The link text says whether a file is a monthly report or a yearly balance, and for which period. A monthly report gives eight tables whose figures are checked against the page's own sums, and its text. A yearly balance gives one table whose every figure stands in two sums, and its text. A report on a balance gives text. The other files are not offered.](../assets/diagrams/energy-files.svg)

## Contents

- [1. Who asks what](#1-who-asks-what)
- [2. The page and its files](#2-the-page-and-its-files)
- [3. What a report holds](#3-what-a-report-holds)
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
| How large is the energy deficit this year, compared with last year? | `energiemines/monthly-report` |
| How much oil and gas did each field produce? | `energiemines/monthly-report` |
| How much electricity comes from the sun and the wind? | `energiemines/monthly-report` |
| What does the country pay for its energy imports? | `energiemines/monthly-report` |
| How much energy did industry, transport and homes use in 2025? | `energiemines/annual-balance` |

**Older series are elsewhere.** The ministry files its electricity, gas, oil and demand series in the
national catalogue, and `tn-opendata-mcp` reads them
([user guide](../04-ops-reference/USER-GUIDE.md#energy-figures)). The catalogue also has the balances of 2010 to
2013, 2015 and 2016, all PDF files: the first four are pictures in one file, and the other two are earlier editions
([§ 3](#the-yearly-balance)).

## 2. The page and its files

Verified on 2026-12-28. Everything is linked from one page:

```
https://www.energiemines.gov.tn/fr/tc/publications/
```

It links 127 PDF files. The program reads two groups of them, by their link text:

| Publication | Link text that counts | `issue` | On the page, 2026-12-28 |
|---|---|---|---|
| `energiemines/monthly-report` | starts with `Conjoncture énergétique` | the last month it covers, `2026-10` | 86 |
| `energiemines/annual-balance` | `Bilan National de l'Energie 2025`, `Bilan National de 2013` | the year, `2025` | 16, one for each year from 2010 to 2025 |
| the same | `Rapport Bilan Energétique 2025` | `2025-report` | 5: 2020 to 2023, and 2025 |
| the same | `Evolution du Bilan Energétique - 2010-2019` | `2010-2019` | 1 |

**The period** comes from the link text and never from the file name, which changes its style:
`__octobre_2026.pdf`, `__Août__2026.pdf`, `__fin_juillet_2026.pdf`. Every report counts from 1 January,
whatever its title says:

| Title | Period |
|---|---|
| `Conjoncture énergétique à fin octobre 2026` | January to October 2026 |
| `Conjoncture énergétique mai 2023` | January to May 2023 |
| `Conjoncture énergétique janvier 2026` | January 2026 |
| `Conjoncture énergétique à fin 2024` | the year 2024 |

**Months that are missing.** Every month from February 2020 to October 2026 is there. Before that the page has
September to December 2017 and December 2019, and nothing of 2018.

**The other 19 files are not offered**: the yearly key figures, four bulletins on the pandemic, the strategy
for 2035, one issue of a review, guides on renewable energy, and the
[note on how a balance is made](https://www.energiemines.gov.tn/fileadmin/docs-u1/Note_Methodologique_sur_le_bilan_%C3%A9nerg%C3%A9tque.pdf).
An issue is found by the year in its title, and that note has none. What it says about the figures is in the answer.

**The links** are relative, and the page sets `<base href="/">`. They are resolved against the root of the
site; resolved against the page they answer 404. The 34 reports measured were downloaded through such links.

**Fewer files than expected.** A page with fewer than 80 monthly reports or fewer than 20 balance files has
changed. The program says so and gives no list.

## 3. What a report holds

The 86 reports were read on 2026-12-28. The 82 from December 2019 on have the same chapters: the energy
balance and its trade, prices, oil and gas production, demand, exploration, electricity and renewable energy.
In the four of 2017 the balance stands on page 19 or 20, after production and demand.

These are the tables of the October 2026 report, of 39 pages:

| Page | Table | Unit | Columns |
|---|---|---|---|
| 5 | Primary energy balance: resources, demand, deficit | ktep-pci | 2025; January to October of 2015, 2025 and 2026; two growth rates |
| 8 | Exports and imports of energy | kt, ktep-PCI and million dinars | January to October of 2025 and 2026 and a growth rate, for each unit |
| 14 and 15 | Prices of crude oil, fuels, gas and electricity | several | differ from table to table |
| 17 | Production of crude oil by field | kt, with totals in ktep | 2025; January to October of 2025 and 2026; a growth rate |
| 20 | Gas: production by field, royalty and purchases | ktep-pci, then ktep-pcs | as on page 5 |
| 24 | Refining | ktep | January to October of 2025 and 2026; a growth rate |
| 25 | Demand for petroleum products | ktep | as on page 5 |
| 27 | Demand for gas | ktep-pci, then ktep-pcs | as on page 5 |
| 29 | Exploration permits and wells | a count | 2025; October and January to October of 2025 and 2026 |
| 32 | Production of electricity | GWh | as on page 5 |
| 35 | Sales of electricity | GWh | as on page 5 |

`ktep` is a thousand tonnes of oil equivalent. `pci` and `pcs` are the lower and the higher heating value of
gas: the same gas is a larger number in `pcs`. In October 2026 the demand for gas is 4,307 ktep-pci and 4,785
ktep-pcs, so two figures compare only in one of them.

Eight of these tables can be read cell by cell: balance, trade, crude oil, gas, products, gas demand,
electricity and sales. That was measured on 34 reports
([evidence](../07-reference/RECON-2026-12-27.md#6-the-tables-in-the-pdf-reports-can-be-read-exactly)), and
[ADR-0026](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md) allows it. They were added one by one
([#582](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/582)):

| `table` | Table | Unit | Issues read | Rows |
|---|---|---|---|---|
| `balance` | Primary energy balance | ktep-pci | all 86 | 13 |
| `trade-value` | Energy exports and imports by product | million TND | 85. The table of April 2023 has no heading in letters | 23 to 26 |
| `trade-energy` | The same, in oil equivalent | ktep-pci | 85 | 20 to 26 |
| `trade-tonnes` | The same, in tonnes, without gas and without the two totals | kt | 85 | 16 to 20 |
| `crude-oil` | Crude oil by field, and with condensate and primary LPG | kt, each total also in ktep | all 86 | 22 to 25 |
| `gas` | Natural gas by field, royalty and purchases | ktep-pci | 84. November and December 2017 lack the name of a row | 10 to 12 |
| `petroleum-products` | Use of each product, final consumption | ktep | 82. The four of 2017 have no such heading | 18 |
| `gas-demand` | Natural gas for making electricity and for everything else, by pressure | ktep-pci | 75. Nine have years in the head that were not brought up to date, one a row twice, one no heading | 5 |
| `electricity` | Production by producer and source, trade with Algeria and Libya, what was available to the local market | GWh | all 86 | 8 in 2017, up to 15 since December 2023 |
| `electricity-sales` | Sales at high, medium and low voltage | GWh | 79. Seven have no such heading: the four of 2017, and February, September and December 2020 | 4 |

The others stay text, and so do the charts, whose numbers stand on the page without their axis.

**How a table is read.** Its head is the same in every issue and, but for crude oil, in every table: last year as a whole, then January to the month
of the report for a year long ago (2010 until 2024, 2015 since), for last year and for this one, then two growth
rates. The program refuses the table, and says why, when

- the heading, the unit, a row or a word of the head is not one of those pinned;
- the years are not last year, an earlier one, last year and this one, or the month is not that of the title;
- a year does not stand over a column of figures;
- most growth rates of a column do not fit the years they compare, which is what two exchanged years look like;
- more than one figure in ten disagrees with the figures around it.

Otherwise each figure is held against the page's own arithmetic:

| Total | Is the sum of |
|---|---|
| resources | oil, LPG, gas and primary electricity |
| gas | production and royalty |
| demand | its three parts |
| balance | resources less demand |
| the national company's electricity | its five sources |
| the national production of electricity | that of the producers |
| the electricity that was available | the national production, with the trade added |

Each sum may be off by what rounding allows. A figure that fails is left out and named in `left_out`. Poppler, a
program that shares no code with this one, finds every row that is given on the same page.

| `table` | Rows given, in all reports | Figures that fail |
|---|---|---|
| `balance` | 1,118 | none |
| `trade-value` | 2,090 | 21, the exports of petroleum products from June to December 2025 |
| `trade-energy` | 1,973 | 8, the same and one total |
| `trade-tonnes` | 1,502 | 7, the same |
| `crude-oil` | 2,052 | none |
| `gas` | 944 | none |
| `petroleum-products` | 1,474 | none |
| `gas-demand` | 375 | none |
| `electricity` | 1,100 | 45, all in the last row, what was available to the local market |
| `electricity-sales` | 316 | none |

Crude oil and gas are the sums of their fields, gas with the royalty, and each product with kinds is the sum of them.
The table of crude oil has no year long ago and one growth rate, and its fields come in an order that changes, so they
are known by name. The page gives both tables of gas a second time by the higher heating value; only the first, in the
unit of the balance, is read.

**What the ministry prints wrong.** Each of these was seen on the image of the page:

- What was available in 2023, 21,809 GWh, stands again for 2024 in the reports of 2025 and for 2025 in those of 2026.
- The heading of the sales stands over the production in five reports, that of May 2026 among them. The table is
  read by its rows, and a note says so.
- November 2022 has the line of what was available twice, with two figures for 2021. That line and the three of the
  trade between them are left out.
- From June to December 2025 the exports of kerosene are 11, in tonnes, in oil equivalent and in dinars alike, and the
  totals do not count them.
- From January to August 2023 the head of the demand for gas still says 2021 and 2022. The table is refused.
- March 2024 has no line for the national production. Eight reports of 2025 and 2026 have none for the independent
  producers' gas, which was not nothing in 2015. Totals are not held against a line that is missing.

**What a reader gets wrong.** The answer's note, or this page, says each of these:

| | |
|---|---|
| A month is a running total | The figure under October 2026 is January to October. The report does not print October alone. |
| The deficit is printed twice | The gas that Algeria leaves as a royalty for its pipeline counts as a national resource in one line and not in the other: −5,923 and −6,474 ktep at the end of October 2026. |
| The balance is not the whole of energy | Its notes say that it leaves out biomass, the fields' own use and the compression stations of the pipeline. Demand for petroleum products leaves out lubricants, bitumen and white spirit. |
| Electricity for the producers' own use | Counts in the national production from January 2024 on. The totals of 2022 and 2023 leave it out, though the line is there. A note in the answer says so. |
| The last month is provisional | The report marks figures with `(*)`, and calls the last month's demand for products and half of the sales at low voltage an estimate. The column of this year has the status `provisional` when a note under the table says so, and `result` otherwise, as in 2017. |
| Trade is not the customs' trade | It is built from what the companies declare, as its note (1) says. |

### The yearly balance

`read_publication_table(publication="energiemines/annual-balance", issue="2025")` returns the whole balance of a
year in `ktep`: a row for each use and a column for each form of energy, 5,161 figures in the 16 years. The files
were examined on 2026-12-28:

| Files | Read as | Where the table is |
|---|---|---|
| Balances of 2010 to 2014 | table | page 1, in French |
| Balances of 2015 to 2025 | table | page 2, in French. The same table follows in English and in Arabic |
| Reports on the balances of 2020 to 2023 and 2025, and the review of 2010 to 2019 | text | many tables and charts, one for each chapter |

The rows are the same 45 in most years, and the columns 22 to 25. Coke stands in 2011 and 2012, geothermal energy from
2010 to 2012 and in 2016, other fuels in 2010, and refinery gas in 2010 and from 2016. The liquids drawn from
natural gas are headed `GPL primaire` until 2015 and `Liquides de gaz` since.

| Step | Rule |
|---|---|
| Find the column | The headings are drawn in pieces on three lines and stand in the middle of their columns; the figures stand at the right. A figure belongs to the last heading whose middle lies left of its right edge |
| Turn the page | The balance of 2021 is drawn along the side of its page, so the program turns it first |
| Refuse the table, with the reason | A heading is unknown or missing, the unit is not `ktep`, the year over the table is not that of the title, or one of the 13 main rows is gone |
| Check across | The forms of energy add up to all energy |
| Check down | The gross consumption is production, imports and stock changes less exports and bunkers, and so on to the statistical difference |
| Leave out | A row or a figure that fails is left out and named |

On 2026-12-28 every one of these sums held in all 16 years, and Poppler found all 716 rows.

**What a reader gets wrong.** The answer says the first three:

| | |
|---|---|
| Some of it is an estimate | By the ministry's note on method, biomass is a projection from a survey of 1997. Diesel, LPG, kerosene and fuel oil are shared among the sectors by keys drawn from the sales. Gas and electricity by sector come from the national company. |
| The royalty in gas is an import here | In the first deficit of the monthly report it is a national resource. The balance also has biomass and the fields' own use, which the monthly report leaves out. The two do not compare. |
| A balance is corrected for years | Page 1 names the edition since 2015, and `notes` repeats it: that of 2025 is `Version 2 : Novembre 2026`. All years from 2010 to 2022 were changed in 2023, when solar power was estimated anew. |
| The copies in the national catalogue are older | Of the 314 figures of 2015, 275 are the same there and 39 differ, by 8 ktep at most. |
| An empty cell is not listed | The page leaves it empty, and does not say whether it means nothing or not known. |

## 4. Data model

![A class diagram. A PublicationTable belongs to a publication and an issue, and has a unit, a note, known faults and what was left out. It has columns, each with a label, a year, the months it covers, a status and its place in the file. It has rows, each with a label, a unit, the row it is a share of, its place, and values that stand under the label of their column.](../assets/diagrams/publication-table-type.svg)

![A class diagram. A PublicationText has the publication, the issue, the pages where the words were found, how many pages the file has and the next page to ask for. It has one or more PageText: the number of the page in the file, and its text.](../assets/diagrams/publication-text-type.svg)

The same as in [MCP-11](MCP-11-finances-gov-tn-11.md#4-data-model). An issue has `issue`, `title`, `period_start`,
`period_end` and `file`. In a text nothing is added to the ministry's words, and no figure is taken out.

A yearly balance has columns with a `name`, such as `natural gas`, and each value stands under it. Its `note` says
what is not measured.

A table of the monthly report has the fields of a table of the budget bulletin:

| Field | What it holds |
|---|---|
| columns | from the oldest: `January-October 2015 result`, `2025 result`, `January-October 2025 result`, `January-October 2026 provisional` |
| `at` | the place on the page, where the whole year stands first |
| `of` | the row a row is part of |
| `notes` | the footnotes |
| `printed` | the row as it stands on the page, with its two growth rates, which belong to no year and have no value of their own |
| labels | the ministry's, spelled out, with their meaning in English |

The text of a page is the text of the PDF, line by line. A row of a table is one line, and its numbers stand
in the order of the columns. Two things are lost, so a figure must be checked on the page the source address
opens, and the note of each publication says so:

| | |
|---|---|
| An empty cell leaves no trace | In the trade table the total of the imports in tonnes is not printed, and the row starts with the next unit. In the text of a yearly balance nothing tells which form of energy a number belongs to: read its table. |
| The heading can come after the table | As on page 17. |

## 5. Query patterns

One page holds both lists, so any issue costs two requests on an empty cache: the page and the file. The page
is kept for 12 hours and a text for 24.

| Question | Call | On the page |
|---|---|---|
| How large is the energy deficit so far this year, compared with last year? | `read_publication_table(publication="energiemines/monthly-report", table="balance")` | page 5: −5,923 ktep from January to October 2026, against −5,283 a year earlier. With the royalty left out, −6,474 and −5,950 |
| What does the country pay for its energy imports? | `read_publication_table(publication="energiemines/monthly-report", table="trade-value")` | page 8: 15,581 million dinars from January to October 2026, against 11,121 a year earlier |
| How much crude oil was produced from January to October 2026? | `read_publication_table(publication="energiemines/monthly-report", table="crude-oil")` | page 17: 996 kt, against 1,005 |
| How much electricity did independent solar producers make? | `read_publication_table(publication="energiemines/monthly-report", table="electricity")` | page 32: 523 GWh from January to October 2026, against 60 a year earlier |
| How much energy did industry, transport and homes use in 2025? | `read_publication_table(publication="energiemines/annual-balance", issue="2025")` | page 2: 1,877 ktep, 2,806 and 1,826, of 7,846 |
| What share of electricity came from renewables? | the same with `find="mix de la production électrique"` | page 33: 9% of national production |

Read from the October 2026 report and the balance of 2025 on 2026-12-28.

## 6. Tools

`list_publications`, `list_publication_issues`, `read_publication_table`, `read_publication_text`, `search` and
`fetch`, all read-only, described in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#tn-publications-mcp--public-figures-from-publishers-own-sites-8-tools).
There is no tool for this ministry alone. `read_publication_table` reads the tables of § 3. For a
report on a balance it names `read_publication_text`.

`fetch` ids are `energiemines:sheet:monthly-report_balance` for a table, by its name in § 3, and
`energiemines:sheet:annual-balance_balance` for the newest yearly balance. `energiemines:sheet:monthly-report` and
`energiemines:sheet:annual-balance` give the first ten pages of the newest document.

**Forbidden.** Sending anything to the site; its search and forms; keeping a copy of a file beyond the cache;
subtracting two reports to give the figure of one month; converting between units; returning the hidden
properties of a file, which name an employee.

## 7. Access, pace and security

| Subject | Rule |
|---|---|
| Transport | HTTPS only, through the ordinary certificate store. The certificate is due for renewal on 2027-06-23 |
| Access | no account, no key |
| Pace | one request a second |
| Time | a report is up to 5 MB and came in two to three seconds at best. On 2026-12-28 some were not complete after 120 seconds, the longest the program waits |
| Files | not trusted: a PDF is read in the worker process, with limits of time and memory ([`parser-worker.md`](../05-architecture/parser-worker.md)) |
| Hosts | `www.energiemines.gov.tn` only. A link to another host is not followed |

## 8. Errors

| Situation | Error | What the answer adds |
|---|---|---|
| The site does not answer | `portal_unavailable` | the last copy, up to 24 hours after its page was read, marked stale |
| The page has fewer reports or balances than expected | `upstream_rejected` | the page's address, and how many it found |
| A month or a year without a document | `not_found` | the newest one, or those of that year |
| A page after the last | `invalid_arguments` | how many there are |
| A report on a balance asked for as a table, or a table that is not one of § 3 | `invalid_arguments` | that `read_publication_text` reads it |
| A table whose layout changed, or whose figures disagree | `unsupported_resource` | what does not fit, the page, and that its text can be read |

## 9. Code layout

| File in `crates/tn-publications` | What it does |
|---|---|
| `energy.rs` | reads the page |
| `issues.rs` | turns a link text into an issue and a period |
| `publisher.rs` | holds the address of each ministry |
| `registry.rs` | the two publications, with the words that find them |
| `energy_layouts.rs` | pins the heading, the rows and the sums of each table |
| `energy_report.rs` | reads the head and the rows of a table |
| `energy_balance.rs` | reads the yearly balance |
| `report_table.rs` | the checks and the answer, shared with the budget bulletin |
| `server.rs` | the tools, which know no ministry |

## 10. Tests

In `crates/tn-publications/tests/energy_reports.rs`, against the page recorded on 2026-12-28:

- The 86 months are those counted by hand, and every report counts from January.
- The 16 balances, the five reports on them and the review of ten years are listed.
- A month of 2018, January 2020 and November 2026 are said to be missing.
- One request serves both lists.
- A page that lost its reports or its balances is refused.
- Page 5 of the October 2026 report is recorded, and its table stands in the text.
- Questions in French, English and Arabic find the report.

In `energy_tables.rs`, on the table pages of the reports of October 2026, March 2024 and September 2017:

- Every figure of October 2026 is that typed from the image of the page, in all tables but the trade in oil equivalent
  and in tonnes, where a few are.
- Every row of the three reports recorded is a line that Poppler finds (`second-reader-energy.tsv`).
- Eleven changes to the head, the unit or a row are each refused: another year, month or unit, a
  word nobody pinned, a missing row.
- Two exchanged years are refused, though every sum still holds.
- A wrong total is left out and named, and the rest of the table stays.
- A total is not held against a line that the ministry left out, and may leave out what producers make for
  their own use.
- The production under the heading of the sales is read, and the answer says so.

In `energy_balances.rs`, on the balances of 2025, 2021 and 2010:

- Figures typed from the image of the page stand in their row and column, in all three years.
- Every row is a line that Poppler finds (`second-reader-balances.tsv`), and the English page of 2025 has the same figures.
- An unknown or missing heading, another unit, another year or a missing main row is refused.
- A row that does not add up across is left out and named, and the rest of the table stays.
- Without a year the newest balance is read, not the report on it. The whole table fits one answer.

## 11. Deployment

On the person's own computer over stdio, or over Streamable HTTP for those who host it, like the other
programs. No setting is needed.

## 12. What is still open

- **Reuse.** The site states no terms.
